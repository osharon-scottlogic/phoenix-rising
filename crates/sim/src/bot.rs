//! Scripted pilots. For now they only exist to exercise the server in tests;
//! real enemy bots come later and will send the same per-seat controls.

use glam::{DQuat, DVec3};
use phoenix_protocol::{Controls, ShipSnapshot};

/// Height the bot tries to keep above the highest ground ahead, metres.
const CLEARANCE: f64 = 70.0;
/// Bots don't push into the jittery zone near top speed.
const CRUISE_SPEED: f64 = 55.0;

/// Fly toward `goal` over terrain `ground(x, z)`, with a personal wobble so a
/// dozen bots don't fly in formation.
pub fn steer(
    ship: &ShipSnapshot,
    goal: DVec3,
    ground: impl Fn(f64, f64) -> f64,
    tick: u64,
    personality: u32,
) -> Controls {
    let pos = DVec3::from_array(ship.position);
    let vel = DVec3::from_array(ship.velocity);
    let rot = DQuat::from_array(ship.rotation);
    let fwd = rot * DVec3::NEG_Z;
    let right = rot * DVec3::X;
    let up = rot * DVec3::Y;

    // Look along the way to the goal for the highest ground.
    let flat = DVec3::new(goal.x - pos.x, 0.0, goal.z - pos.z);
    let dist = flat.length();
    let heading = flat.normalize_or_zero();
    let mut highest = ground(pos.x, pos.z);
    for i in 1..=8 {
        let p = pos + heading * (i as f64 * 40.0).min(dist);
        highest = highest.max(ground(p.x, p.z));
    }
    let cruise_y = highest + CLEARANCE;
    let want_y = if dist < 250.0 { goal.y.max(highest + 20.0) } else { cruise_y };

    // Vertical: aim for a climb rate that closes the height gap, and set the
    // nose angle to get it (thrust has to hold the ship up).
    let want_vy = ((want_y - pos.y) * 0.5).clamp(-8.0, 12.0);
    let want_fwd_y = (0.2 + (want_vy - vel.y) * 0.04).clamp(-0.35, 0.8);

    // Horizontal: bank toward the goal, then pull.
    let flat_fwd = DVec3::new(fwd.x, 0.0, fwd.z).normalize_or_zero();
    let cross = flat_fwd.x * heading.z - flat_fwd.z * heading.x;
    let err = cross.atan2(flat_fwd.dot(heading));
    let wobble = ((tick as f64 / 150.0) + personality as f64).sin() * 0.1;
    let want_bank = (err * 1.2 + wobble).clamp(-0.7, 0.7);
    let bank = (-right.y).clamp(-1.0, 1.0).asin();
    let roll = ((want_bank - bank) * 3.0).clamp(-1.0, 1.0);
    // Pull harder the further off course, once the bank is in.
    let turn = err.abs().min(1.0) * (bank.abs() / 0.7).min(1.0) * 1.2;
    let pitch = ((want_fwd_y - fwd.y) * 4.0 * up.y.max(0.2) + turn).clamp(-1.0, 1.0);

    let speed = vel.length();
    let along = vel.dot(fwd);
    // Thrust is the only thing holding the ship up, so gas whenever it's
    // sinking faster than wanted, not just when it's slow.
    let gas = vel.y < want_vy || along < CRUISE_SPEED;
    let brake = !gas && speed > CRUISE_SPEED + 15.0;
    Controls {
        pitch: pitch as f32,
        roll: roll as f32,
        gas,
        brake,
        fire: false,
        switch_weapon: false,
    }
}
