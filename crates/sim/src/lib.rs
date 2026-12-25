//! The authoritative simulation.
//!
//! [`World`] holds the map, the terrain and every ship, and advances them one
//! fixed tick at a time. [`Server`] wraps a world behind the message API from
//! `protocol`: clients send [`ClientMsg`]s and receive [`ServerMsg`]s. The
//! native server binary puts WebSockets in front of it; single-player runs the
//! very same `Server` in-process inside the WASM build.

pub mod bot;
mod server;
pub mod sonar;
mod world;

pub use server::{ClientId, Server};
pub use world::{Ship, TerrainGround, World};

pub use phoenix_flight_model as flight_model;
pub use phoenix_protocol as protocol;
pub use phoenix_terrain_gen as terrain_gen;

/// Fixed simulation rate.
pub const TICK_HZ: u32 = 120;
pub const TICK_DT: f64 = 1.0 / TICK_HZ as f64;

/// The scenarios bundled with the game, as `(id, JSON)` in menu order. The id
/// is the file name in `assets/scenarios` without `.json`.
pub const SCENARIOS: &[(&str, &str)] = &[
    ("first-flight", include_str!("../../../assets/scenarios/first-flight.json")),
    ("hollow-core", include_str!("../../../assets/scenarios/hollow-core.json")),
];

/// A bundled scenario by id.
pub fn scenario(id: &str) -> Option<protocol::ScenarioDef> {
    SCENARIOS
        .iter()
        .find(|(i, _)| *i == id)
        .map(|(_, json)| protocol::ScenarioDef::from_json(json).expect("bundled scenario is valid"))
}

/// The first playable scenario: reach a target over open terrain.
pub fn first_flight() -> protocol::ScenarioDef {
    scenario("first-flight").expect("first-flight is bundled")
}
