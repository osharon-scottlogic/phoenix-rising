//! The first scenario is sane and its goal fires.

use glam::DVec3;
use phoenix_protocol::{ClientMsg, GameEvent, Outcome, PROTOCOL_VERSION, ServerMsg};
use phoenix_sim::{Server, first_flight};

fn joined() -> (Server, u32) {
    let mut server = Server::new(first_flight(), 1);
    let c = server.connect();
    server.handle(c, ClientMsg::Hello { protocol: PROTOCOL_VERSION, name: "p".into(), ship: None });
    server.take_outbox(c);
    (server, c)
}

#[test]
fn spawn_and_target_sit_inside_the_map_above_ground_and_water() {
    let (server, _) = joined();
    let w = &server.world;
    let map = &w.scenario.map;
    let water = map.water.map(|w| w.height).unwrap_or(0.0);
    for p in [w.ships[&1].state.position, w.target] {
        assert!(p.x.abs() < map.size[0] / 2.0 && p.z.abs() < map.size[2] / 2.0);
        assert!(p.y > w.terrain.height_at(p.x, p.z) + 10.0, "{p} is too close to the ground");
        assert!(p.y > water && p.y < map.size[1]);
    }
    assert!(w.ships[&1].state.position.distance(w.target) > 1000.0, "target is a real flight away");
}

#[test]
fn flying_into_the_target_wins_and_restart_resets() {
    let (mut server, c) = joined();
    let target = server.world.target;
    {
        let ship = &mut server.world.ships.get_mut(&1).unwrap().state;
        ship.position = target + DVec3::new(0.0, 0.0, 60.0);
        ship.orientation = glam::DQuat::IDENTITY; // nose toward -z, at the target
        ship.speed = 50.0;
        ship.free = DVec3::ZERO;
    }
    let mut won = None;
    for _ in 0..240 {
        server.tick();
        for msg in server.take_outbox(c) {
            if let ServerMsg::Event(GameEvent::Outcome(Outcome::TargetReached {
                seconds, ..
            })) = msg
            {
                won = Some(seconds);
            }
        }
    }
    assert!(won.is_some(), "reaching the target must win");

    server.handle(c, ClientMsg::Restart { ship: None });
    let ship = &server.world.ships[&1];
    assert!(!ship.finished);
    assert!(ship.state.position.distance(target) > 1000.0, "back at the spawn");
}

#[test]
fn ships_side_by_side_see_each_other_on_sonar() {
    let (mut server, _) = joined();
    let c2 = server.connect();
    server
        .handle(c2, ClientMsg::Hello { protocol: PROTOCOL_VERSION, name: "q".into(), ship: None });
    let w = &server.world;
    // The second ship spawns 25 m to the side, well inside 120 m.
    let scan = w.sonar(1).expect("ship 1 exists");
    assert_eq!(scan.contacts.iter().map(|c| c.id).collect::<Vec<_>>(), vec![2]);
    assert!(w.sonar(99).is_none());
}
