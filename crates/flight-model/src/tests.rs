use super::*;
use phoenix_protocol::{EdgeBehaviour, Maze, TerrainParams, Water};

const DT: f64 = 1.0 / 120.0;

fn map(gravity: f64, water: Option<Water>) -> MapDef {
    MapDef {
        size: [2000.0, 600.0, 2000.0],
        edge: EdgeBehaviour::Wall,
        gravity,
        water,
        terrain: TerrainParams { seed: 0, cell_size: 8.0, amplitude: 0.0, feature_size: 100.0 },
        maze: None,
    }
}

fn run(
    mut s: ShipState,
    c: Controls,
    map: &MapDef,
    ground: f64,
    seconds: f64,
) -> (ShipState, Vec<Impact>) {
    let tuning = Tuning::default();
    let ground = FlatGround(ground);
    let env = Env { map, ground: &ground, tuning: &tuning };
    let mut impacts = Vec::new();
    for _ in 0..(seconds / DT).round() as usize {
        let (next, report) = step(&s, &c, &env, DT);
        impacts.extend(report.impacts);
        s = next;
    }
    (s, impacts)
}

fn ship_at(y: f64, speed: f64) -> ShipState {
    let mut s = ShipState::new(DVec3::new(0.0, y, 0.0), 0.0, &Tuning::default(), 7);
    s.speed = speed;
    s
}

fn gas() -> Controls {
    Controls { gas: true, ..Controls::NEUTRAL }
}

#[test]
fn neutral_controls_in_level_flight_stay_level_for_10s() {
    let m = map(0.0, None);
    let start = ship_at(300.0, 50.0);
    let (end, impacts) = run(start, Controls::NEUTRAL, &m, 0.0, 10.0);
    assert!(impacts.is_empty());
    assert!(end.forward().dot(start.forward()) > 0.9999);
    assert!((end.position.y - 300.0).abs() < 0.01);
    assert!((end.velocity().length() - 50.0).abs() < 1e-6, "speed is kept");
}

#[test]
fn without_gas_the_ship_falls_under_gravity() {
    let m = map(1.0, None);
    let (end, _) = run(ship_at(300.0, 0.0), Controls::NEUTRAL, &m, 0.0, 2.0);
    // About g t² / 2 = 19.6 m.
    assert!((300.0 - end.position.y - 19.6).abs() < 0.5, "fell {}", 300.0 - end.position.y);
}

#[test]
fn half_gravity_falls_half_as_far() {
    let m = map(0.5, None);
    let (end, _) = run(ship_at(300.0, 0.0), Controls::NEUTRAL, &m, 0.0, 2.0);
    assert!((300.0 - end.position.y - 9.8).abs() < 0.5);
}

#[test]
fn gas_with_nose_up_beats_gravity() {
    let m = map(1.0, None);
    let mut s = ship_at(100.0, 0.0);
    s.orientation = DQuat::from_rotation_x(std::f64::consts::FRAC_PI_2);
    let (end, _) = run(s, gas(), &m, 0.0, 3.0);
    assert!(end.position.y > 130.0, "climbed to {}", end.position.y);
}

#[test]
fn gas_and_brake_burn_fuel_and_coasting_does_not() {
    let m = map(0.0, None);
    let (coast, _) = run(ship_at(300.0, 20.0), Controls::NEUTRAL, &m, 0.0, 5.0);
    assert_eq!(coast.fuel, Tuning::default().fuel_capacity);
    let (burn, _) = run(ship_at(300.0, 20.0), gas(), &m, 0.0, 5.0);
    assert!(burn.fuel < coast.fuel);
}

#[test]
fn empty_tank_means_no_thrust() {
    let m = map(0.0, None);
    let mut s = ship_at(300.0, 10.0);
    s.fuel = 0.0;
    let (end, _) = run(s, gas(), &m, 0.0, 3.0);
    assert!((end.velocity().length() - 10.0).abs() < 1e-6);
}

#[test]
fn brake_stops_then_reverses_up_to_the_limit() {
    let m = map(0.0, None);
    let brake = Controls { brake: true, ..Controls::NEUTRAL };
    let (end, _) = run(ship_at(300.0, 30.0), brake, &m, 0.0, 10.0);
    let t = Tuning::default();
    assert!((end.forward_speed() + t.max_reverse).abs() < 1e-6);
}

#[test]
fn speed_is_capped() {
    let m = map(0.0, None);
    let (end, _) = run(ship_at(300.0, 0.0), gas(), &m, 0.0, 20.0);
    assert!(end.velocity().length() <= Tuning::default().max_speed + 1e-9);
}

#[test]
fn turning_the_nose_turns_the_motion() {
    let m = map(0.0, None);
    let pull = Controls { pitch: 1.0, ..Controls::NEUTRAL };
    let (end, _) = run(ship_at(300.0, 40.0), pull, &m, 0.0, 0.5);
    let dir = end.velocity().normalize();
    assert!(dir.dot(end.forward()) > 0.999);
    assert!(end.velocity().y > 10.0);
}

#[test]
fn drift_keeps_trajectory_while_the_nose_turns() {
    let m = map(0.0, None);
    let drift_pull = Controls { gas: true, brake: true, pitch: 1.0, ..Controls::NEUTRAL };
    let start = ship_at(300.0, 40.0);
    let (end, _) = run(start, drift_pull, &m, 0.0, 0.5);
    assert!(end.drift.active);
    assert!((end.velocity() - start.velocity()).length() < 1e-9);
    assert!(end.forward().dot(start.forward()) < 0.9);
    assert_eq!(end.fuel, start.fuel, "drifting burns no fuel");

    // Release: velocity blends back to the nose and a cooldown starts.
    let (after, _) = run(end, Controls::NEUTRAL, &m, 0.0, 0.6);
    assert!(!after.drift.active);
    assert!(after.velocity().normalize().dot(after.forward()) > 0.999);
    assert!((after.velocity().length() - 40.0).abs() < 1e-6, "speed is kept");
    assert!(after.drift.cooldown > 0.0);

    // During cooldown both pedals do not drift.
    let (again, _) = run(after, drift_pull, &m, 0.0, 0.1);
    assert!(!again.drift.active);
}

#[test]
fn hard_ground_impact_damages_and_bounces() {
    let m = map(0.0, None);
    let mut s = ship_at(20.0, 0.0);
    s.set_velocity(DVec3::new(0.0, -40.0, 0.0));
    let (end, impacts) = run(s, Controls::NEUTRAL, &m, 0.0, 0.5);
    assert_eq!(impacts.len(), 1);
    let expected = impact_damage(40.0, &Tuning::default());
    assert!((impacts[0].damage - expected).abs() < 1e-9);
    assert!(end.velocity().y > 0.0, "bounced");
    assert!((end.health - (1.0 - expected / Tuning::default().shield)).abs() < 1e-9);
}

#[test]
fn gentle_touchdown_does_no_damage() {
    let m = map(1.0, None);
    let s = ship_at(4.0, 0.0);
    let (end, _) = run(s, Controls::NEUTRAL, &m, 0.0, 3.0);
    assert_eq!(end.health, 1.0);
    assert!((end.position.y - Tuning::default().hull_radius).abs() < 0.1);
}

#[test]
fn walls_reflect_the_ship() {
    let m = map(0.0, None);
    // Nose east (+x), flying into the east wall.
    let mut s =
        ShipState::new(DVec3::new(990.0, 300.0, 0.0), 90f64.to_radians(), &Tuning::default(), 7);
    s.speed = 60.0;
    let (end, impacts) = run(s, Controls::NEUTRAL, &m, 0.0, 1.0);
    assert_eq!(impacts.len(), 1);
    assert!(end.velocity().x < 0.0);
    assert!(end.speed < 0.0, "the bounce is reverse speed along the nose");
    assert!(end.position.x < 1000.0);
}

#[test]
fn bouncing_off_a_wall_at_an_angle_leaves_no_sideways_slide() {
    let m = map(0.0, None);
    // Nose 30 degrees off the wall's normal.
    let mut s =
        ShipState::new(DVec3::new(990.0, 300.0, 0.0), 60f64.to_radians(), &Tuning::default(), 7);
    s.speed = 60.0;
    let (end, impacts) = run(s, Controls::NEUTRAL, &m, 0.0, 0.5);
    assert_eq!(impacts.len(), 1);
    let v = end.velocity();
    assert!(v.normalize().dot(end.forward()).abs() > 0.999, "moves along the nose: {v}");
}

#[test]
fn turning_after_a_fall_does_not_slide_sideways() {
    let m = map(1.0, None);
    // Coast and fall for 2 s, then bank and pull hard for a second.
    let (fallen, _) = run(ship_at(400.0, 40.0), Controls::NEUTRAL, &m, 0.0, 2.0);
    assert!(fallen.free.y < -15.0);
    let turn = Controls { roll: 1.0, pitch: 1.0, ..Controls::NEUTRAL };
    let (end, _) = run(fallen, turn, &m, 0.0, 1.0);
    assert_eq!(end.free.x, 0.0);
    assert_eq!(end.free.z, 0.0);
    // Remove gravity's share: what is left points along the nose.
    let v = end.velocity() - end.free;
    assert!(v.normalize().dot(end.forward()) > 0.999);
}

#[test]
fn after_a_drift_any_sideways_motion_is_gone() {
    let m = map(0.0, None);
    let drift_pull = Controls { gas: true, brake: true, pitch: 1.0, ..Controls::NEUTRAL };
    let (drifted, _) = run(ship_at(300.0, 40.0), drift_pull, &m, 0.0, 0.5);
    let (end, _) = run(drifted, Controls::NEUTRAL, &m, 0.0, 1.0);
    assert!(end.free.length() < 1e-9);
    assert!(end.velocity().normalize().dot(end.forward()) > 0.999);
}

#[test]
fn ceiling_is_a_wall() {
    let m = map(0.0, None);
    let mut s = ship_at(590.0, 0.0);
    s.set_velocity(DVec3::new(0.0, 30.0, 0.0));
    let (end, impacts) = run(s, Controls::NEUTRAL, &m, 0.0, 1.0);
    assert_eq!(impacts.len(), 1);
    assert!(end.velocity().y < 0.0);
}

#[test]
fn a_hit_at_zero_shield_destroys_the_ship() {
    let m = map(0.0, None);
    // A crash hard enough to take the whole shield leaves the ship flying
    // on nothing.
    let mut s = ship_at(20.0, 0.0);
    s.set_velocity(DVec3::new(0.0, -110.0, 0.0));
    let (end, _) = run(s, Controls::NEUTRAL, &m, 0.0, 0.5);
    assert!(!end.destroyed);
    assert_eq!(end.health, 0.0);
    // Any further hit, even a light one, destroys it.
    let mut again = end;
    again.position.y = 10.0;
    again.set_velocity(DVec3::new(0.0, -12.0, 0.0));
    let (dead, _) = run(again, Controls::NEUTRAL, &m, 0.0, 0.5);
    assert!(dead.destroyed);
    assert_eq!(dead.health, 0.0);
}

#[test]
fn cargo_slows_acceleration_and_turning_but_not_top_speed() {
    let spec = ShipSpec {
        name: "Test".into(),
        class: phoenix_protocol::ShipClass::Fighter,
        description: String::new(),
        pilot_rank: phoenix_protocol::Rank::Cadet,
        cost: 0,
        length: 12.0,
        hull_radius: 3.0,
        mass: 10.0,
        max_cargo: 5.0,
        max_speed: 100.0,
        max_reverse: 20.0,
        max_acceleration: 20.0,
        brake: 25.0,
        pitch_rate: 90.0,
        roll_rate: 180.0,
        shield: 100.0,
        fuel_capacity: 1250.0,
        fuel_burn: 1.0,
        ammo_capacity: 0,
        gear: phoenix_protocol::GearRule::None,
        seats: vec![],
        can_land_on_carrier: true,
        carrier: None,
    };
    // 1250 L of fuel is 1 t, so the ship is 10/11 as nimble.
    let t = Tuning::for_ship(&spec);
    let k = 10.0 / 11.0;
    assert!((t.thrust - 20.0 * k).abs() < 1e-9);
    assert!((t.pitch_rate - 90f64.to_radians() * k).abs() < 1e-9);
    assert_eq!(t.max_speed, 100.0);
}

#[test]
fn water_entry_is_gentler_than_ground_and_acid_hurts() {
    let water = Water { height: 50.0, acidity: 1.0, transparency: 0.5 };
    let m = map(0.0, Some(water));
    let mut s = ship_at(60.0, 0.0);
    s.set_velocity(DVec3::new(0.0, -40.0, 0.0));
    let (end, impacts) = run(s, Controls::NEUTRAL, &m, 0.0, 0.5);
    assert_eq!(impacts.len(), 1);
    assert!(impacts[0].water);
    let t = Tuning::default();
    assert!(impacts[0].damage < impact_damage(40.0, &t) * 0.5);
    assert!(end.underwater);
    assert!(end.velocity().length() < 40.0, "water drag");
    // Acid keeps eating health while submerged.
    let (later, _) = run(end, Controls::NEUTRAL, &m, 0.0, 1.0);
    assert!(later.health < end.health - 0.05);
}

#[test]
fn jitter_kicks_in_near_top_speed_only() {
    let m = map(0.0, None);
    let slow = ship_at(300.0, 50.0);
    let (slow_end, _) = run(slow, Controls::NEUTRAL, &m, 0.0, 2.0);
    assert!(slow_end.forward().dot(slow.forward()) > 0.99999);

    let fast = ship_at(300.0, 110.0);
    let (fast_end, _) = run(fast, Controls::NEUTRAL, &m, 0.0, 2.0);
    assert!(fast_end.forward().dot(fast.forward()) < 0.99999);
}

#[test]
fn impacts_report_the_direction_they_came_from() {
    let m = map(1.0, None);
    // Dive into flat ground: the hit comes from below.
    let mut s = ship_at(10.0, 0.0);
    s.free = DVec3::new(0.0, -40.0, 0.0);
    let (_, impacts) = run(s, Controls::NEUTRAL, &m, 0.0, 0.5);
    assert!(!impacts.is_empty());
    assert!(impacts[0].from.dot(DVec3::NEG_Y) > 0.999, "from {:?}", impacts[0].from);

    // Fly nose-first into the +x wall: the hit comes from +x.
    let mut s =
        ShipState::new(DVec3::new(990.0, 300.0, 0.0), 90f64.to_radians(), &Tuning::default(), 7);
    s.speed = 60.0;
    let (_, impacts) = run(s, Controls::NEUTRAL, &map(0.0, None), 0.0, 0.5);
    assert!(impacts[0].from.dot(DVec3::X) > 0.999, "from {:?}", impacts[0].from);
}

#[test]
fn thrust_is_reported_along_the_nose() {
    let m = map(1.0, None);
    let tuning = Tuning::default();
    let env = Env { map: &m, ground: &FlatGround(0.0), tuning: &tuning };
    let s = ship_at(300.0, 20.0);
    let (_, report) = step(&s, &gas(), &env, DT);
    assert!((report.thrust - s.forward() * tuning.thrust).length() < 1e-9);
    let brake = Controls { brake: true, ..Controls::NEUTRAL };
    let (_, report) = step(&s, &brake, &env, DT);
    assert!((report.thrust + s.forward() * tuning.brake).length() < 1e-9);
    let (_, report) = step(&s, &Controls::NEUTRAL, &env, DT);
    assert_eq!(report.thrust, DVec3::ZERO);
    let drift = Controls { gas: true, brake: true, ..Controls::NEUTRAL };
    let (_, report) = step(&s, &drift, &env, DT);
    assert_eq!(report.thrust, DVec3::ZERO, "drifting is not thrusting");
}

/// A straight tunnel along z through rock: 3 x 3 cells of 40 m, open only in
/// the middle column.
fn tunnel_map() -> MapDef {
    let layer = |open: bool| -> Vec<String> {
        (0..3).map(|_| if open { "#.#" } else { "###" }.to_string()).collect()
    };
    MapDef {
        size: [120.0, 120.0, 120.0],
        gravity: 0.0,
        maze: Some(Maze { cell_size: 40.0, layers: vec![layer(false), layer(true), layer(false)] }),
        ..map(0.0, None)
    }
}

#[test]
fn maze_walls_bounce_the_ship_back_into_the_tunnel() {
    let m = tunnel_map();
    // Centre of the tunnel, flying east (+x) into its side wall.
    let mut s =
        ShipState::new(DVec3::new(0.0, 60.0, 0.0), 90f64.to_radians(), &Tuning::default(), 7);
    s.speed = 40.0;
    // 17 m to the wall at 40 m/s; stop before the bounce reaches the far wall.
    let (end, impacts) = run(s, Controls::NEUTRAL, &m, 0.0, 0.8);
    assert!(!impacts.is_empty(), "hit the wall");
    assert!(impacts[0].from.dot(DVec3::X) > 0.999, "from {:?}", impacts[0].from);
    let r = Tuning::default().hull_radius;
    assert!(end.position.x.abs() <= 20.0 - r + 1e-6, "still in the tunnel: {}", end.position);
    assert!(end.velocity().x < 0.0, "bounced back west");
}

#[test]
fn maze_tunnel_lets_the_ship_through() {
    let m = tunnel_map();
    // Heading 180 faces +z, straight down the tunnel.
    let mut s =
        ShipState::new(DVec3::new(0.0, 60.0, -50.0), 180f64.to_radians(), &Tuning::default(), 7);
    s.speed = 40.0;
    let (end, impacts) = run(s, Controls::NEUTRAL, &m, 0.0, 2.0);
    assert!(impacts.is_empty(), "{impacts:?}");
    assert!(end.position.z > 30.0, "flew along the tunnel: {}", end.position);
}
