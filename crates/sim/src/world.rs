use std::collections::BTreeMap;

use glam::{DQuat, DVec3};
use phoenix_flight_model::{self as fm, Env, Ground, MazeGeometry, ShipState, Tuning};
use phoenix_protocol::{
    Controls, GameEvent, Goal, Outcome, PlayerId, ScenarioDef, SeatKind, SeatRef, ShipId,
    ShipSnapshot, ShipType,
};
use phoenix_terrain_gen::Terrain;

use crate::TICK_DT;
use crate::sonar::{self, ContactKind, SonarObject, SonarScan};

/// `terrain-gen` seen through the flight model's `Ground` trait.
pub struct TerrainGround<'a>(pub &'a Terrain);

impl Ground for TerrainGround<'_> {
    fn height(&self, x: f64, z: f64) -> f64 {
        self.0.height_at(x, z)
    }
    fn normal(&self, x: f64, z: f64) -> DVec3 {
        DVec3::from_array(self.0.normal_at(x, z))
    }
}

#[derive(Debug, Clone)]
pub struct Seat {
    pub kind: SeatKind,
    pub occupant: Option<PlayerId>,
    pub controls: Controls,
}

#[derive(Debug, Clone)]
pub struct Ship {
    pub id: ShipId,
    /// Index into the roster (`crate::roster`).
    pub ship_type: ShipType,
    /// Handling for this ship type with its loadout.
    pub tuning: Tuning,
    pub state: ShipState,
    pub seats: Vec<Seat>,
    pub spawned_at_tick: u64,
    pub finished: bool,
    /// Engine acceleration on the last tick, for the thrust instrument.
    pub thrust: DVec3,
}

impl Ship {
    pub fn snapshot(&self) -> ShipSnapshot {
        let s = &self.state;
        let tuning = &self.tuning;
        ShipSnapshot {
            id: self.id,
            ship_type: self.ship_type,
            position: s.position.to_array(),
            velocity: s.velocity().to_array(),
            rotation: s.orientation.to_array(),
            fuel: s.fuel / tuning.fuel_capacity,
            health: s.health,
            drifting: s.drift.active,
            drift_cooldown: s.drift.cooldown,
            underwater: s.underwater,
            destroyed: s.destroyed,
            thrust: self.thrust.to_array(),
        }
    }

    /// The controls that fly the ship come from its pilot seat.
    fn pilot_controls(&self) -> Controls {
        self.seats
            .iter()
            .find(|s| s.kind == SeatKind::Pilot)
            .map(|s| s.controls)
            .unwrap_or(Controls::NEUTRAL)
    }
}

pub struct World {
    pub scenario: ScenarioDef,
    pub terrain: Terrain,
    /// Handling of the default ship, for code that has no ship at hand.
    pub tuning: Tuning,
    pub ships: BTreeMap<ShipId, Ship>,
    pub tick: u64,
    pub target: DVec3,
    next_ship: ShipId,
}

impl World {
    pub fn new(scenario: ScenarioDef) -> World {
        let terrain = Terrain::new(scenario.map.terrain);
        let target = match scenario.goal {
            Goal::ReachTarget { x, z, y, hover, .. } => {
                DVec3::new(x, y.unwrap_or_else(|| terrain.height_at(x, z) + hover), z)
            }
        };
        World {
            scenario,
            terrain,
            tuning: Tuning::for_ship(crate::ship_spec(crate::ship_type(None))),
            ships: BTreeMap::new(),
            tick: 0,
            target,
            next_ship: 1,
        }
    }

    /// Add a ship of the given type with its seats from the roster, placed
    /// at the spawn point (spread sideways when several ships spawn),
    /// `spawn[2]` metres above the highest ground within 300 m.
    pub fn spawn_ship(&mut self, ship_type: ShipType) -> ShipId {
        let id = self.next_ship;
        self.next_ship += 1;
        let spec = crate::ship_spec(ship_type);
        let ship_type = crate::valid_ship_type(ship_type);
        let tuning = Tuning::for_ship(spec);
        let state = self.spawn_state(id, &tuning);
        let seats = spec
            .seats
            .iter()
            .map(|seat| Seat { kind: seat.kind, occupant: None, controls: Controls::NEUTRAL })
            .collect();
        self.ships.insert(
            id,
            Ship {
                id,
                ship_type,
                tuning,
                state,
                seats,
                spawned_at_tick: self.tick,
                finished: false,
                thrust: DVec3::ZERO,
            },
        );
        id
    }

    /// Respawn a ship, switching it to `ship_type` if given. Seats keep
    /// their occupants where the new type still has them.
    pub fn respawn(&mut self, id: ShipId, ship_type: Option<ShipType>) {
        let tick = self.tick;
        let Some(current) = self.ships.get(&id).map(|s| s.ship_type) else { return };
        let ship_type = crate::valid_ship_type(ship_type.unwrap_or(current));
        let spec = crate::ship_spec(ship_type);
        let tuning = Tuning::for_ship(spec);
        let state = self.spawn_state(id, &tuning);
        if let Some(ship) = self.ships.get_mut(&id) {
            if ship.ship_type != ship_type {
                let old = std::mem::take(&mut ship.seats);
                ship.seats = spec
                    .seats
                    .iter()
                    .enumerate()
                    .map(|(i, seat)| Seat {
                        kind: seat.kind,
                        occupant: old.get(i).and_then(|s| s.occupant),
                        controls: Controls::NEUTRAL,
                    })
                    .collect();
                ship.ship_type = ship_type;
            }
            ship.tuning = tuning;
            ship.state = state;
            ship.spawned_at_tick = tick;
            ship.finished = false;
            ship.thrust = DVec3::ZERO;
            for seat in &mut ship.seats {
                seat.controls = Controls::NEUTRAL;
            }
        }
    }

    pub fn remove_ship(&mut self, id: ShipId) {
        self.ships.remove(&id);
    }

    fn spawn_state(&self, id: ShipId, tuning: &Tuning) -> ShipState {
        let [sx, sz, above] = self.scenario.spawn;
        let heading = self.scenario.spawn_heading_deg.to_radians();
        // Spread extra ships along the line perpendicular to the heading.
        let slot = (id as f64 - 1.0) * 25.0;
        let side = DQuat::from_rotation_y(-heading) * DVec3::X;
        let (mut x, mut z) = (sx + side.x * slot, sz + side.z * slot);
        // In a maze, a ship that would start inside the rock starts at the
        // spawn point itself instead.
        if let Some(maze) = MazeGeometry::of(&self.scenario.map) {
            let y = self.terrain.height_at(x, z).max(self.water_height()) + above;
            if maze.sphere_contact(DVec3::new(x, y, z), tuning.hull_radius).is_some() {
                (x, z) = (sx, sz);
            }
        }
        // Clear the highest ground nearby, so nobody spawns facing a ridge.
        let mut ground = self.terrain.height_at(x, z);
        for ring in 1..=4 {
            let r = ring as f64 * 75.0;
            for k in 0..12 {
                let a = k as f64 * std::f64::consts::TAU / 12.0;
                ground = ground.max(self.terrain.height_at(x + r * a.cos(), z + r * a.sin()));
            }
        }
        // Big ships start higher, so their hull clears the ground too.
        let y = ground.max(self.water_height()) + above + (tuning.hull_radius - 3.0).max(0.0);
        let mut state = ShipState::new(DVec3::new(x, y, z), heading, tuning, 0x5eed ^ id as u64);
        state.speed = self.scenario.spawn_speed;
        state
    }

    fn water_height(&self) -> f64 {
        self.scenario.map.water.map(|w| w.height).unwrap_or(f64::MIN)
    }

    pub fn set_controls(&mut self, seat: SeatRef, player: PlayerId, controls: Controls) -> bool {
        let Some(ship) = self.ships.get_mut(&seat.ship) else { return false };
        let Some(s) = ship.seats.get_mut(seat.index as usize) else { return false };
        if s.occupant != Some(player) {
            return false;
        }
        s.controls = controls.sanitised();
        true
    }

    /// Advance every ship by one fixed tick.
    pub fn step(&mut self) -> Vec<GameEvent> {
        self.tick += 1;
        let ground = TerrainGround(&self.terrain);
        let Goal::ReachTarget { radius, .. } = self.scenario.goal;
        let mut events = Vec::new();
        for ship in self.ships.values_mut() {
            let controls = ship.pilot_controls();
            let env = Env { map: &self.scenario.map, ground: &ground, tuning: &ship.tuning };
            let (next, report) = fm::step(&ship.state, &controls, &env, TICK_DT);
            ship.state = next;
            ship.thrust = report.thrust;
            for impact in report.impacts {
                events.push(GameEvent::Impact {
                    ship: ship.id,
                    damage: impact.damage,
                    water: impact.water,
                    from: impact.from.to_array(),
                });
            }
            if report.destroyed_now && !ship.finished {
                ship.finished = true;
                events.push(GameEvent::Outcome(Outcome::Destroyed { ship: ship.id }));
            }
            if !ship.finished && ship.state.position.distance(self.target) <= radius {
                ship.finished = true;
                let seconds = (self.tick - ship.spawned_at_tick) as f64 * TICK_DT;
                events.push(GameEvent::Outcome(Outcome::TargetReached { ship: ship.id, seconds }));
            }
        }
        events
    }

    /// What a ship's sonar picks up right now: other ships within range and
    /// in line of sight, and echoes from the ground, walls and ceiling.
    pub fn sonar(&self, id: ShipId) -> Option<SonarScan> {
        let ship = self.ships.get(&id)?;
        let others = self
            .ships
            .values()
            .filter(|s| s.id != id && !s.state.destroyed)
            .map(|s| SonarObject { kind: ContactKind::Ship, id: s.id, position: s.state.position });
        Some(sonar::scan(
            &self.scenario.map,
            &TerrainGround(&self.terrain),
            ship.state.position,
            sonar::range(&ship.tuning),
            others,
        ))
    }

    pub fn snapshots(&self) -> Vec<ShipSnapshot> {
        self.ships.values().map(|s| s.snapshot()).collect()
    }
}
