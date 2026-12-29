//! Talking to the authoritative server.
//!
//! Single-player runs the real `sim::Server` in-process ([`LocalLink`]), behind
//! the same message API a remote server uses. There is no separate
//! single-player code path. A WebSocket link joins later.

use std::collections::HashMap;

use bevy::math::{DQuat, DVec3};
use bevy::prelude::*;
use phoenix_protocol::{
    ClientMsg, GameEvent, Outcome, PROTOCOL_VERSION, ScenarioDef, SeatRef, ServerMsg, ShipId,
    ShipSnapshot,
};
use phoenix_sim::flight_model::Tuning;
use phoenix_sim::{ClientId, Server};

use crate::bridge::{Bridge, ScenarioInfo, ShellEvent, ShipInfo};
use crate::input::LocalControls;
use crate::state::{AppState, LoadScenario, RestartFlight};

/// A connection to a server, whatever carries it.
pub trait Link: Send + Sync + 'static {
    fn send(&mut self, msg: ClientMsg);
    fn poll(&mut self) -> Vec<ServerMsg>;
    /// Called once per fixed tick. The in-process server ticks here.
    fn tick(&mut self) {}
}

/// The authoritative server running in this process (single-player).
pub struct LocalLink {
    server: Server,
    client: ClientId,
}

impl LocalLink {
    pub fn new(scenario: ScenarioDef) -> LocalLink {
        // Snapshot every tick: there is no network in between.
        let mut server = Server::new(scenario, 1);
        let client = server.connect();
        LocalLink { server, client }
    }
}

impl Link for LocalLink {
    fn send(&mut self, msg: ClientMsg) {
        self.server.handle(self.client, msg);
    }
    fn poll(&mut self) -> Vec<ServerMsg> {
        self.server.take_outbox(self.client)
    }
    fn tick(&mut self) {
        self.server.tick();
    }
}

/// One ship's last two snapshots, for interpolation between fixed ticks.
#[derive(Debug, Clone, Copy)]
pub struct ShipTrack {
    pub prev: ShipSnapshot,
    pub curr: ShipSnapshot,
}

impl ShipTrack {
    pub fn position(&self, alpha: f64) -> DVec3 {
        DVec3::from_array(self.prev.position).lerp(DVec3::from_array(self.curr.position), alpha)
    }
    pub fn rotation(&self, alpha: f64) -> DQuat {
        DQuat::from_array(self.prev.rotation).slerp(DQuat::from_array(self.curr.rotation), alpha)
    }
}

#[derive(Resource)]
pub struct Net {
    pub link: Box<dyn Link>,
    pub seat: Option<SeatRef>,
    /// Which bundled scenario the in-process server runs.
    pub scenario_id: String,
    pub scenario: ScenarioDef,
    /// The ship picked in the menu, by roster id. Sent on join and restart.
    pub ship: Option<String>,
    pub target: DVec3,
    pub tracks: HashMap<ShipId, ShipTrack>,
    pub input_tick: u64,
    pub finished: Option<Outcome>,
    /// Damage from the most recent impact, for camera shake.
    pub last_impact: f32,
    /// Recent hits on the local ship, newest last, for the thrust sphere.
    pub hits: Vec<Hit>,
}

/// One hit on the local ship, as the server reported it.
#[derive(Debug, Clone, Copy)]
pub struct Hit {
    /// World-space unit vector from the ship towards what hit it.
    pub from: DVec3,
    pub damage: f64,
    /// Seconds since the hit; the instrument ages and drops it.
    pub age: f32,
}

impl Net {
    /// A single-player link to a fresh in-process server running a bundled
    /// scenario. Not joined yet: that happens on the first restart.
    pub fn local(id: &str) -> Option<Net> {
        let scenario = phoenix_sim::scenario(id)?;
        let target = phoenix_sim::World::new(scenario.clone()).target;
        Some(Net {
            link: Box::new(LocalLink::new(scenario.clone())),
            seat: None,
            scenario_id: id.to_string(),
            scenario,
            ship: None,
            target,
            tracks: HashMap::new(),
            input_tick: 0,
            finished: None,
            last_impact: 0.0,
            hits: Vec::new(),
        })
    }

    pub fn local_ship(&self) -> Option<&ShipTrack> {
        self.seat.and_then(|s| self.tracks.get(&s.ship))
    }

    /// Handling of the local ship's type (the picked one before joining).
    pub fn local_tuning(&self) -> Tuning {
        let t = match self.local_ship() {
            Some(track) => track.curr.ship_type,
            None => phoenix_sim::ship_type(self.ship.as_deref()),
        };
        Tuning::for_ship(phoenix_sim::ship_spec(t))
    }
}

pub struct NetPlugin;

impl Plugin for NetPlugin {
    fn build(&self, app: &mut App) {
        let (first, _) = phoenix_sim::SCENARIOS[0];
        app.insert_resource(Net::local(first).expect("bundled scenario"))
            .add_systems(Startup, (announce_scenarios, announce_ships))
            .add_systems(Update, load_scenario.in_set(SwapScenario))
            .add_systems(Update, restart.run_if(on_message::<RestartFlight>))
            .add_systems(
                FixedUpdate,
                (send_controls, tick_link, receive).chain().run_if(in_state(AppState::Flying)),
            );
    }
}

/// Systems that swap the scenario; anything rebuilding for the new one runs
/// after them.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub struct SwapScenario;

fn announce_scenarios(bridge: Res<Bridge>, net: Res<Net>) {
    let scenarios = phoenix_sim::SCENARIOS
        .iter()
        .filter_map(|(id, _)| {
            let s = phoenix_sim::scenario(id)?;
            Some(ScenarioInfo { id: id.to_string(), name: s.name, description: s.description })
        })
        .collect();
    bridge.emit(ShellEvent::Scenarios { scenarios, loaded: net.scenario_id.clone() });
}

fn announce_ships(bridge: Res<Bridge>) {
    let ships = phoenix_sim::roster()
        .iter()
        .map(|(id, s)| ShipInfo {
            id: id.to_string(),
            name: s.name.clone(),
            class: s.class,
            description: s.description.clone(),
            crew: s.seats.len() as u32,
            length: s.length,
            mass: s.mass,
            max_speed: s.max_speed,
            max_acceleration: s.max_acceleration,
            shield: s.shield,
            cost: s.cost,
        })
        .collect();
    bridge.emit(ShellEvent::Ships { ships, default: phoenix_sim::DEFAULT_SHIP.to_string() });
}

/// Replace the in-process server with one running the requested scenario.
fn load_scenario(mut net: ResMut<Net>, mut load: MessageReader<LoadScenario>) {
    for msg in load.read() {
        if let Some(mut fresh) = Net::local(&msg.id) {
            fresh.ship = net.ship.clone();
            *net = fresh;
        }
    }
}

fn restart(mut net: ResMut<Net>) {
    if net.seat.is_none() {
        let ship = net.ship.clone();
        net.link.send(ClientMsg::Hello { protocol: PROTOCOL_VERSION, name: "pilot".into(), ship });
    } else {
        let ship = net.ship.clone();
        net.link.send(ClientMsg::Restart { ship });
    }
    net.finished = None;
    net.hits.clear();
    // Pick up the Welcome / fresh state straight away.
    let msgs = net.link.poll();
    apply(&mut net, msgs, None);
    // Restarting must not interpolate from the crash site.
    for track in net.tracks.values_mut() {
        track.prev = track.curr;
    }
}

fn send_controls(mut net: ResMut<Net>, controls: Res<LocalControls>) {
    let Some(seat) = net.seat else { return };
    net.input_tick += 1;
    let tick = net.input_tick;
    net.link.send(ClientMsg::Controls { tick, seat, controls: controls.0 });
}

fn tick_link(mut net: ResMut<Net>) {
    net.link.tick();
}

fn receive(mut net: ResMut<Net>, bridge: Res<Bridge>) {
    let msgs = net.link.poll();
    apply(&mut net, msgs, Some(&bridge));
}

fn apply(net: &mut Net, msgs: Vec<ServerMsg>, bridge: Option<&Bridge>) {
    let me = net.seat.map(|s| s.ship);
    for msg in msgs {
        match msg {
            ServerMsg::Welcome { seat, scenario, target, .. } => {
                net.seat = Some(seat);
                net.scenario = *scenario;
                net.target = DVec3::from_array(target);
            }
            ServerMsg::Refused { reason } => {
                if let Some(b) = bridge {
                    b.emit(ShellEvent::Error { message: reason });
                }
            }
            ServerMsg::Snapshot { ships, .. } => {
                let seen: Vec<ShipId> = ships.iter().map(|s| s.id).collect();
                for s in ships {
                    net.tracks
                        .entry(s.id)
                        .and_modify(|t| {
                            t.prev = t.curr;
                            t.curr = s;
                        })
                        .or_insert(ShipTrack { prev: s, curr: s });
                }
                net.tracks.retain(|id, _| seen.contains(id));
            }
            ServerMsg::Event(GameEvent::Impact { ship, damage, from, .. }) if Some(ship) == me => {
                net.last_impact = net.last_impact.max(damage as f32);
                net.hits.push(Hit { from: DVec3::from_array(from), damage, age: 0.0 });
            }
            ServerMsg::Event(GameEvent::Outcome(outcome)) => {
                let (Outcome::TargetReached { ship, .. } | Outcome::Destroyed { ship }) = outcome;
                if Some(ship) == me && net.finished.is_none() {
                    net.finished = Some(outcome);
                    if let Some(b) = bridge {
                        b.emit(match outcome {
                            Outcome::TargetReached { seconds, .. } => {
                                ShellEvent::TargetReached { seconds }
                            }
                            Outcome::Destroyed { .. } => ShellEvent::Destroyed,
                        });
                    }
                }
            }
            ServerMsg::Event(_) => {}
        }
    }
}
