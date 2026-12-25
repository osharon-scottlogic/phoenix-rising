//! The flight model, as one pure function: [`step`].
//!
//! Rules: no Bevy, no I/O, no global state. The simulation calls `step` once
//! per fixed tick (120 Hz) for every ship; Bevy systems are glue only.
//!
//! Axes follow Bevy: +Y is up, a ship's nose points along its local -Z, its
//! right wing along local +X. World positions are `f64` so precision holds far
//! from the origin.
//!
//! Every number in [`Tuning::default`] is a first guess, to be tuned in play.
//!
//! ## How velocity works
//!
//! A ship's velocity has two parts:
//!
//! - `speed`: metres per second **along the nose**. Gas and brake change it;
//!   nothing else does. Because it is measured along the nose, turning the nose
//!   turns this motion with it ("velocity follows the nose"), and coasting
//!   keeps it ("speed is kept").
//! - `free`: a world-space velocity that does **not** turn with the nose.
//!   Gravity accumulates here, bounces land here, and a drift moves all motion
//!   here so the ship keeps its trajectory while the nose turns. Only thrust
//!   pointed against it cancels it, so staying up under gravity takes gas with
//!   the nose raised.

use glam::{DQuat, DVec3};
pub use phoenix_protocol::{Controls, MapDef};

pub mod maze;
pub use maze::MazeGeometry;

/// Standard gravity at map gravity 1.0, in m/s².
pub const G: f64 = 9.81;

/// Ship handling numbers. All of them are first guesses (TUNING).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tuning {
    /// Nose up/down rate at full stick, rad/s.
    pub pitch_rate: f64,
    /// Roll rate at full stick, rad/s. Fast, so turns are bank and pull.
    pub roll_rate: f64,
    /// Forward acceleration from gas, m/s². Must beat G to hover.
    pub thrust: f64,
    /// Deceleration from brake, m/s².
    pub brake: f64,
    /// Top speed, m/s. Also caps falls (terminal speed).
    pub max_speed: f64,
    /// Top reverse speed, m/s.
    pub max_reverse: f64,
    /// Fraction of top speed where navigation starts to get jittery.
    pub jitter_start: f64,
    /// Random rotation rate at top speed, rad/s.
    pub jitter_rate: f64,
    /// Fuel carried at start, litres.
    pub fuel_capacity: f64,
    /// Litres per second while gas or brake is held.
    pub fuel_burn: f64,
    /// Seconds before drift can be used again.
    pub drift_cooldown: f64,
    /// Seconds over which velocity turns back to the nose after a drift.
    pub drift_blend: f64,
    /// Collision sphere radius, metres.
    pub hull_radius: f64,
    /// Overall length of the hull, metres (`SHIPS.md` section 8). Sensors
    /// scale with it: the sonar reaches 10 lengths.
    pub length: f64,
    /// Impacts slower than this (m/s into the surface) do no damage.
    pub safe_impact_speed: f64,
    /// Health lost per m/s of impact above the safe speed (health is 0..1).
    pub impact_damage_per_mps: f64,
    /// Water entry uses the impact rule scaled by this.
    pub water_impact_multiplier: f64,
    /// Exponential drag underwater, 1/s.
    pub water_drag: f64,
    /// Health per second underwater at acidity 1.
    pub acid_damage_per_second: f64,
    /// Below this normal speed a contact stops instead of bouncing.
    pub rest_speed: f64,
    /// Fraction of the impact speed that bounces back. The mechanics doc says
    /// "equal force" (1.0), but with gravity that bounces a ship forever, so
    /// the first guess keeps a little less.
    pub restitution: f64,
    /// Exponential slow-down while touching the ground, 1/s.
    pub ground_friction: f64,
}

impl Default for Tuning {
    fn default() -> Self {
        Tuning {
            pitch_rate: 1.8,
            roll_rate: 3.5,
            thrust: 24.0,
            brake: 30.0,
            max_speed: 110.0,
            max_reverse: 25.0,
            jitter_start: 0.85,
            jitter_rate: 0.6,
            fuel_capacity: 100.0,
            fuel_burn: 1.6,
            drift_cooldown: 1.5,
            drift_blend: 0.4,
            hull_radius: 3.0,
            length: 12.0,
            safe_impact_speed: 5.0,
            impact_damage_per_mps: 0.012,
            water_impact_multiplier: 0.15,
            water_drag: 0.8,
            acid_damage_per_second: 0.08,
            rest_speed: 3.0,
            restitution: 0.8,
            ground_friction: 0.6,
        }
    }
}

/// The ground under the ship. Implemented by the simulation over `terrain-gen`
/// so this crate stays independent of how terrain is made.
pub trait Ground {
    fn height(&self, x: f64, z: f64) -> f64;
    /// Upward unit normal.
    fn normal(&self, x: f64, z: f64) -> DVec3;
}

/// Flat ground at a fixed height. Handy for tests.
pub struct FlatGround(pub f64);

impl Ground for FlatGround {
    fn height(&self, _x: f64, _z: f64) -> f64 {
        self.0
    }
    fn normal(&self, _x: f64, _z: f64) -> DVec3 {
        DVec3::Y
    }
}

/// Everything about the world a step needs, apart from the ship itself.
pub struct Env<'a> {
    pub map: &'a MapDef,
    pub ground: &'a dyn Ground,
    pub tuning: &'a Tuning,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Drift {
    pub active: bool,
    /// Seconds until drift can start again.
    pub cooldown: f64,
    /// Seconds left of turning velocity back to the nose.
    pub blend: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShipState {
    pub position: DVec3,
    /// Speed along the nose, m/s (negative when reversing).
    pub speed: f64,
    /// World-space velocity that doesn't turn with the nose (gravity, bounces,
    /// drift), m/s.
    pub free: DVec3,
    pub orientation: DQuat,
    /// Litres.
    pub fuel: f64,
    /// 0..1, shown as shield.
    pub health: f64,
    pub drift: Drift,
    pub underwater: bool,
    pub destroyed: bool,
    /// Seed for speed jitter. Part of the state so `step` stays pure.
    pub rng: u64,
}

impl ShipState {
    pub fn new(position: DVec3, heading_rad: f64, tuning: &Tuning, rng: u64) -> ShipState {
        ShipState {
            position,
            speed: 0.0,
            free: DVec3::ZERO,
            orientation: DQuat::from_rotation_y(-heading_rad),
            fuel: tuning.fuel_capacity,
            health: 1.0,
            drift: Drift::default(),
            underwater: false,
            destroyed: false,
            rng: rng | 1,
        }
    }

    pub fn forward(&self) -> DVec3 {
        self.orientation * DVec3::NEG_Z
    }

    pub fn up(&self) -> DVec3 {
        self.orientation * DVec3::Y
    }

    /// Total velocity in world space.
    pub fn velocity(&self) -> DVec3 {
        self.forward() * self.speed + self.free
    }

    /// Set the total velocity: the part along the nose becomes `speed`, the
    /// rest `free`.
    pub fn set_velocity(&mut self, v: DVec3) {
        let fwd = self.forward();
        self.speed = v.dot(fwd);
        self.free = v - fwd * self.speed;
    }

    /// Signed speed along the nose of the total velocity.
    pub fn forward_speed(&self) -> f64 {
        self.velocity().dot(self.forward())
    }
}

/// What happened during a step, for events and effects.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Impact {
    pub damage: f64,
    pub speed: f64,
    pub water: bool,
    /// World-space unit vector from the ship towards what it hit.
    pub from: DVec3,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StepReport {
    pub impacts: Vec<Impact>,
    pub destroyed_now: bool,
    /// World-space acceleration the engines applied this step, m/s². Zero
    /// when coasting, drifting or out of fuel.
    pub thrust: DVec3,
}

/// Advance one ship by `dt` seconds.
pub fn step(state: &ShipState, controls: &Controls, env: &Env, dt: f64) -> (ShipState, StepReport) {
    let t = env.tuning;
    let map = env.map;
    let mut s = *state;
    let mut report = StepReport::default();
    if s.destroyed {
        return (s, report);
    }
    let c = controls.sanitised();

    // 1. Drift: both pedals held keeps the trajectory while the nose turns.
    let both = c.gas && c.brake;
    s.drift.cooldown = (s.drift.cooldown - dt).max(0.0);
    if s.drift.active {
        if !both {
            s.drift.active = false;
            s.drift.cooldown = t.drift_cooldown;
            s.drift.blend = t.drift_blend;
        }
    } else if both && s.drift.cooldown <= 0.0 {
        // All motion stops following the nose.
        s.free += s.forward() * s.speed;
        s.speed = 0.0;
        s.drift.active = true;
        s.drift.blend = 0.0;
    }

    // 2. Rotate. No yaw: turning is bank and pull. `speed` turns with the nose
    //    automatically because it is measured along it.
    let mut pitch_rate = c.pitch as f64 * t.pitch_rate;
    let mut roll_rate = c.roll as f64 * t.roll_rate;
    let speed_ratio = s.velocity().length() / t.max_speed;
    if speed_ratio > t.jitter_start {
        let k = ((speed_ratio - t.jitter_start) / (1.0 - t.jitter_start)).min(1.0);
        pitch_rate += next_signed(&mut s.rng) * k * t.jitter_rate;
        roll_rate += next_signed(&mut s.rng) * k * t.jitter_rate;
    }
    s.orientation = (s.orientation
        * DQuat::from_rotation_x(pitch_rate * dt)
        * DQuat::from_rotation_z(-roll_rate * dt))
    .normalize();
    let fwd = s.forward();

    // 3. After a drift, hand the free motion back to the nose over a short
    //    time, keeping the speed (kinder to netcode than snapping).
    if !s.drift.active && s.drift.blend > 0.0 {
        let k = (dt / s.drift.blend).min(1.0);
        let moved = s.free * k;
        s.free -= moved;
        let sign = if moved.dot(fwd) >= 0.0 { 1.0 } else { -1.0 };
        s.speed += sign * moved.length();
        s.drift.blend = (s.drift.blend - dt).max(0.0);
    }

    // 4. Gravity, scaled by the map.
    s.free.y -= G * map.gravity * dt;

    // 5. Thrust. Gas and brake burn fuel; coasting and drifting do not.
    //    Thrust pointed against the free motion also cancels it.
    if !both && s.fuel > 0.0 && (c.gas || c.brake) {
        let (dir, accel) = if c.gas { (fwd, t.thrust) } else { (-fwd, t.brake) };
        report.thrust = dir * accel;
        if c.gas {
            s.speed += t.thrust * dt;
        } else {
            s.speed = (s.speed - t.brake * dt).max((-t.max_reverse).min(s.speed));
        }
        let free_len = s.free.length();
        if free_len > 1e-9 {
            let against = -dir.dot(s.free / free_len);
            if against > 0.0 {
                let cancel = (accel * against * dt).min(free_len);
                s.free *= 1.0 - cancel / free_len;
            }
        }
        s.fuel = (s.fuel - t.fuel_burn * dt).max(0.0);
    }

    // 6. Speed limits: top forward and reverse speed along the nose, and a
    //    terminal speed overall.
    s.speed = s.speed.clamp(-t.max_reverse, t.max_speed);
    let total = s.velocity();
    let total_len = total.length();
    if total_len > t.max_speed {
        s.set_velocity(total * (t.max_speed / total_len));
    }

    // 7. Water: drag and acid below the surface.
    let was_underwater = s.underwater;
    if let Some(w) = &map.water
        && s.underwater
    {
        let drag = (-t.water_drag * dt).exp();
        s.speed *= drag;
        s.free *= drag;
        s.health -= w.acidity * t.acid_damage_per_second * dt;
    }

    // 8. Move.
    s.position += s.velocity() * dt;

    // 9. Water entry: the impact rule with a much smaller multiplier.
    if let Some(w) = &map.water {
        s.underwater = s.position.y < w.height;
        let vy = s.velocity().y;
        if s.underwater && !was_underwater && vy < 0.0 {
            let damage = impact_damage(-vy, t) * t.water_impact_multiplier;
            s.health -= damage;
            report.impacts.push(Impact { damage, speed: -vy, water: true, from: DVec3::NEG_Y });
        }
    } else {
        s.underwater = false;
    }

    // 10. Collisions with the ground, the maze rock, the side walls and the
    //     ceiling.
    let r = t.hull_radius;
    let ground_h = env.ground.height(s.position.x, s.position.z);
    if s.position.y - r < ground_h {
        s.position.y = ground_h + r;
        let n = env.ground.normal(s.position.x, s.position.z);
        let mut v = s.velocity();
        let bounced = collide(&mut v, &mut s.health, n, t, &mut report);
        let tangential = v - n * v.dot(n);
        v -= tangential * (1.0 - (-t.ground_friction * dt).exp());
        apply_contact(&mut s, v, bounced);
    }
    if let Some(maze) = MazeGeometry::of(map) {
        // A few passes settle the ship into a corner, one surface at a time.
        for _ in 0..4 {
            let Some((n, depth)) = maze.sphere_contact(s.position, r) else { break };
            s.position += n * depth;
            let mut v = s.velocity();
            let bounced = collide(&mut v, &mut s.health, n, t, &mut report);
            apply_contact(&mut s, v, bounced);
        }
    }
    let half_x = map.size[0] / 2.0;
    let half_z = map.size[2] / 2.0;
    let walls = [
        (s.position.x + r - half_x, DVec3::NEG_X),
        (-half_x - (s.position.x - r), DVec3::X),
        (s.position.z + r - half_z, DVec3::NEG_Z),
        (-half_z - (s.position.z - r), DVec3::Z),
        (s.position.y + r - map.size[1], DVec3::NEG_Y),
    ];
    for (penetration, n) in walls {
        if penetration > 0.0 {
            s.position += n * penetration;
            let mut v = s.velocity();
            let bounced = collide(&mut v, &mut s.health, n, t, &mut report);
            apply_contact(&mut s, v, bounced);
        }
    }

    if s.health <= 0.0 {
        s.health = 0.0;
        s.destroyed = true;
        s.speed = 0.0;
        s.free = DVec3::ZERO;
        report.destroyed_now = true;
    }
    (s, report)
}

/// Bounce off a surface with normal `n`: damage from the speed into it, and
/// what survives is reflected. Returns true for a real bounce (as opposed to
/// settling onto the surface).
fn collide(v: &mut DVec3, health: &mut f64, n: DVec3, t: &Tuning, report: &mut StepReport) -> bool {
    let vn = v.dot(n);
    if vn >= 0.0 {
        return false;
    }
    let into = -vn;
    if into < t.rest_speed {
        // Settle on the surface instead of bouncing forever.
        *v -= n * vn;
        return false;
    }
    let damage = impact_damage(into, t);
    *health -= damage;
    *v -= n * ((1.0 + t.restitution) * vn);
    report.impacts.push(Impact { damage, speed: into, water: false, from: -n });
    true
}

/// A bounce throws the ship: all of its motion becomes free motion until the
/// pilot thrusts against it. Settling just loses the motion into the surface.
fn apply_contact(s: &mut ShipState, v: DVec3, bounced: bool) {
    if bounced {
        s.speed = 0.0;
        s.free = v;
    } else {
        s.set_velocity(v);
    }
}

/// Health lost for hitting a surface at `into` m/s along its normal.
pub fn impact_damage(into: f64, t: &Tuning) -> f64 {
    (into - t.safe_impact_speed).max(0.0) * t.impact_damage_per_mps
}

/// Xorshift64, mapped to -1..1.
fn next_signed(rng: &mut u64) -> f64 {
    let mut x = *rng;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *rng = x;
    (x >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
}

#[cfg(test)]
mod tests;
