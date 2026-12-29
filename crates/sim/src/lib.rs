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

/// The ships bundled with the game, as `(id, JSON)` in menu order: classes
/// smallest first, five designs each. The id is the file name in
/// `assets/ships` without `.json`. A ship's [`protocol::ShipType`] is its
/// index here.
pub const SHIPS: &[(&str, &str)] = &[
    ("catamaran", include_str!("../../../assets/ships/catamaran.json")),
    ("vector-y", include_str!("../../../assets/ships/vector-y.json")),
    ("ghost-dart", include_str!("../../../assets/ships/ghost-dart.json")),
    ("dragonfly", include_str!("../../../assets/ships/dragonfly.json")),
    ("apex-strider", include_str!("../../../assets/ships/apex-strider.json")),
    ("vanguard", include_str!("../../../assets/ships/vanguard.json")),
    ("scimitar", include_str!("../../../assets/ships/scimitar.json")),
    ("chariot", include_str!("../../../assets/ships/chariot.json")),
    ("raptor-strike", include_str!("../../../assets/ships/raptor-strike.json")),
    ("broadsword", include_str!("../../../assets/ships/broadsword.json")),
    ("sentinel", include_str!("../../../assets/ships/sentinel.json")),
    ("split-wing", include_str!("../../../assets/ships/split-wing.json")),
    ("stryker", include_str!("../../../assets/ships/stryker.json")),
    ("prowler", include_str!("../../../assets/ships/prowler.json")),
    ("quadstar", include_str!("../../../assets/ships/quadstar.json")),
    ("gunhawk", include_str!("../../../assets/ships/gunhawk.json")),
    ("retribution", include_str!("../../../assets/ships/retribution.json")),
    ("typhoon", include_str!("../../../assets/ships/typhoon.json")),
    ("twin-boom", include_str!("../../../assets/ships/twin-boom.json")),
    ("duskwing", include_str!("../../../assets/ships/duskwing.json")),
    ("catamaran-deck", include_str!("../../../assets/ships/catamaran-deck.json")),
    ("gateway", include_str!("../../../assets/ships/gateway.json")),
    ("ringhold", include_str!("../../../assets/ships/ringhold.json")),
    ("talon-claw", include_str!("../../../assets/ships/talon-claw.json")),
    ("aft-bay", include_str!("../../../assets/ships/aft-bay.json")),
];

/// The ship flown when none (or an unknown one) is picked.
pub const DEFAULT_SHIP: &str = "vanguard";

/// Every bundled ship, parsed once, in [`SHIPS`] order.
pub fn roster() -> &'static [(&'static str, protocol::ShipSpec)] {
    static ROSTER: std::sync::OnceLock<Vec<(&'static str, protocol::ShipSpec)>> =
        std::sync::OnceLock::new();
    ROSTER.get_or_init(|| {
        SHIPS
            .iter()
            .map(|(id, json)| {
                let spec = protocol::ShipSpec::from_json(json)
                    .unwrap_or_else(|e| panic!("bundled ship {id} is invalid: {e}"));
                (*id, spec)
            })
            .collect()
    })
}

/// A ship type by id, falling back to [`DEFAULT_SHIP`].
pub fn ship_type(id: Option<&str>) -> protocol::ShipType {
    let find = |id: &str| roster().iter().position(|(i, _)| *i == id);
    id.and_then(find).or_else(|| find(DEFAULT_SHIP)).expect("default ship is bundled")
        as protocol::ShipType
}

/// The spec of a ship type. Unknown types get the default ship.
pub fn ship_spec(t: protocol::ShipType) -> &'static protocol::ShipSpec {
    let r = roster();
    &r.get(t as usize).unwrap_or(&r[ship_type(None) as usize]).1
}

/// `t` if it is in the roster, otherwise the default ship.
pub fn valid_ship_type(t: protocol::ShipType) -> protocol::ShipType {
    if (t as usize) < roster().len() { t } else { ship_type(None) }
}
