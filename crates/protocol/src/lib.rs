//! Every message that crosses the client/server boundary, plus the shared data
//! types those messages carry (controls, map and scenario definitions).
//!
//! Rules: no Bevy, no wasm-bindgen/web-sys, no I/O. Serialisation only.
//! Bump [`PROTOCOL_VERSION`] whenever a message changes shape.

use serde::{Deserialize, Serialize};

/// Checked on connect. Client and server are released together, so a mismatch
/// means a stale build and the connection is refused.
pub const PROTOCOL_VERSION: u32 = 2;

pub type PlayerId = u32;
pub type ShipId = u32;

/// Per-tick input for one seat. Produced by the client's input plugin, consumed
/// by the authoritative simulation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Controls {
    /// Nose up (+1) / down (-1).
    pub pitch: f32,
    /// Roll right (+1) / left (-1).
    pub roll: f32,
    /// Gas and brake are separate on purpose: both held means drift.
    pub gas: bool,
    pub brake: bool,
    pub fire: bool,
    pub switch_weapon: bool,
}

impl Controls {
    pub const NEUTRAL: Controls = Controls {
        pitch: 0.0,
        roll: 0.0,
        gas: false,
        brake: false,
        fire: false,
        switch_weapon: false,
    };

    /// Clamp analog axes into range and replace non-finite values, so a
    /// misbehaving client cannot push the simulation outside its envelope.
    pub fn sanitised(self) -> Controls {
        let clamp = |v: f32| if v.is_finite() { v.clamp(-1.0, 1.0) } else { 0.0 };
        Controls { pitch: clamp(self.pitch), roll: clamp(self.roll), ..self }
    }
}

/// What happens at the side walls of the map.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EdgeBehaviour {
    /// Solid wall: ships bounce off it and take impact damage. First build.
    #[default]
    Wall,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Water {
    /// World height of the water surface, in metres.
    pub height: f64,
    /// 0..1, damage per second while submerged (scaled by the sim).
    pub acidity: f64,
    /// 0..1, how far you can see into the water. Visual only.
    pub transparency: f64,
}

/// Parameters of the procedural terrain. The same values on client and server
/// generate the same ground.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TerrainParams {
    pub seed: u64,
    /// Distance between height samples, in metres.
    pub cell_size: f64,
    /// Height of the highest possible peak above zero, in metres.
    pub amplitude: f64,
    /// Horizontal size of the largest features, in metres.
    pub feature_size: f64,
}

/// A map: playable volume, edges, gravity, water and terrain.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MapDef {
    /// Playable volume in metres: x and z are centred on 0, y runs from 0 up
    /// to `size[1]`, which is the ceiling.
    pub size: [f64; 3],
    pub edge: EdgeBehaviour,
    /// 0 is pure space, 1 is full gravity.
    pub gravity: f64,
    pub water: Option<Water>,
    pub terrain: TerrainParams,
}

/// One seat in a ship. Players control seats, never ships.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SeatKind {
    Pilot,
    Gunner,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SeatRef {
    pub ship: ShipId,
    pub index: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Goal {
    /// Fly within `radius` metres of `position`. If `position[1]` is `None`,
    /// the target hovers `hover` metres above the ground at that point.
    ReachTarget { x: f64, z: f64, y: Option<f64>, hover: f64, radius: f64 },
}

/// A scenario is a map plus a goal, loaded from a data file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ScenarioDef {
    pub name: String,
    pub map: MapDef,
    pub goal: Goal,
    /// Where ships start: x, z and height above the highest ground nearby.
    pub spawn: [f64; 3],
    /// Heading at spawn, in degrees. 0 faces -z (north).
    pub spawn_heading_deg: f64,
    /// Forward speed at spawn, m/s, so a new ship isn't dropping like a stone.
    #[serde(default)]
    pub spawn_speed: f64,
}

impl ScenarioDef {
    pub fn from_json(s: &str) -> Result<ScenarioDef, serde_json::Error> {
        serde_json::from_str(s)
    }
}

/// Position and orientation in world space. `f64` so the server never loses
/// precision far from the origin.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ShipSnapshot {
    pub id: ShipId,
    pub position: [f64; 3],
    pub velocity: [f64; 3],
    /// Quaternion x, y, z, w.
    pub rotation: [f64; 4],
    /// 0..1
    pub fuel: f64,
    /// 0..1, shown as shield.
    pub health: f64,
    pub drifting: bool,
    /// Seconds until drift can be used again.
    pub drift_cooldown: f64,
    pub underwater: bool,
    pub destroyed: bool,
    /// World-space acceleration from the engines on the last tick, m/s².
    /// Zero when coasting, drifting or out of fuel.
    pub thrust: [f64; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Outcome {
    TargetReached { ship: ShipId, seconds: f64 },
    Destroyed { ship: ShipId },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum GameEvent {
    /// `from` is a world-space unit vector pointing from the ship towards
    /// whatever hit it.
    Impact {
        ship: ShipId,
        damage: f64,
        water: bool,
        from: [f64; 3],
    },
    Outcome(Outcome),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMsg {
    Hello {
        protocol: u32,
        name: String,
    },
    /// `tick` is the client's input sequence number, echoed for reconciliation.
    Controls {
        tick: u64,
        seat: SeatRef,
        controls: Controls,
    },
    Restart,
    Leave,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMsg {
    Welcome {
        protocol: u32,
        player: PlayerId,
        seat: SeatRef,
        seat_kind: SeatKind,
        scenario: Box<ScenarioDef>,
        /// Resolved target position (world space).
        target: [f64; 3],
        tick_hz: u32,
    },
    Refused {
        reason: String,
    },
    Snapshot {
        tick: u64,
        ships: Vec<ShipSnapshot>,
    },
    Event(GameEvent),
}

pub fn encode<T: Serialize>(msg: &T) -> String {
    serde_json::to_string(msg).expect("protocol messages always serialise")
}

pub fn decode<'a, T: Deserialize<'a>>(s: &'a str) -> Result<T, serde_json::Error> {
    serde_json::from_str(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_round_trip() {
        let msg = ClientMsg::Controls {
            tick: 7,
            seat: SeatRef { ship: 1, index: 0 },
            controls: Controls { pitch: 0.5, gas: true, ..Controls::NEUTRAL },
        };
        let back: ClientMsg = decode(&encode(&msg)).unwrap();
        assert_eq!(back, msg);

        let event =
            ServerMsg::Event(GameEvent::Outcome(Outcome::TargetReached { ship: 2, seconds: 3.5 }));
        let back: ServerMsg = decode(&encode(&event)).unwrap();
        assert_eq!(back, event);
    }

    #[test]
    fn sanitise_clamps_and_drops_nan() {
        let c = Controls { pitch: f32::NAN, roll: 4.0, ..Controls::NEUTRAL }.sanitised();
        assert_eq!(c.pitch, 0.0);
        assert_eq!(c.roll, 1.0);
    }
}
