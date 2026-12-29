use std::collections::BTreeMap;

use phoenix_protocol::{
    ClientMsg, GameEvent, PROTOCOL_VERSION, PlayerId, ScenarioDef, SeatRef, ServerMsg,
};

use crate::TICK_HZ;
use crate::world::World;

pub type ClientId = u32;

struct Client {
    player: Option<PlayerId>,
    seat: Option<SeatRef>,
    outbox: Vec<ServerMsg>,
}

/// The authoritative server: a [`World`] behind the protocol's message API.
/// Transport-agnostic; the caller moves messages in and out.
pub struct Server {
    pub world: World,
    clients: BTreeMap<ClientId, Client>,
    next_client: ClientId,
    next_player: PlayerId,
    /// Send a snapshot every this many ticks.
    snapshot_interval: u64,
    max_players: usize,
}

impl Server {
    pub fn new(scenario: ScenarioDef, snapshot_interval: u64) -> Server {
        Server {
            world: World::new(scenario),
            clients: BTreeMap::new(),
            next_client: 1,
            next_player: 1,
            snapshot_interval: snapshot_interval.max(1),
            max_players: 12,
        }
    }

    pub fn connect(&mut self) -> ClientId {
        let id = self.next_client;
        self.next_client += 1;
        self.clients.insert(id, Client { player: None, seat: None, outbox: Vec::new() });
        id
    }

    pub fn disconnect(&mut self, id: ClientId) {
        if let Some(client) = self.clients.remove(&id)
            && let Some(seat) = client.seat
        {
            self.world.remove_ship(seat.ship);
        }
    }

    pub fn handle(&mut self, id: ClientId, msg: ClientMsg) {
        let players = self.clients.values().filter(|c| c.player.is_some()).count();
        let Some(client) = self.clients.get_mut(&id) else { return };
        match msg {
            ClientMsg::Hello { protocol, name: _, ship } => {
                if client.player.is_some() {
                    return;
                }
                if protocol != PROTOCOL_VERSION {
                    client.outbox.push(ServerMsg::Refused {
                        reason: format!(
                            "This game version speaks protocol {protocol}, the server speaks {PROTOCOL_VERSION}. Reload the page to update."
                        ),
                    });
                    return;
                }
                if players >= self.max_players {
                    client.outbox.push(ServerMsg::Refused {
                        reason: format!("The server is full ({} players).", self.max_players),
                    });
                    return;
                }
                let player = self.next_player;
                self.next_player += 1;
                let ship = self.world.spawn_ship(crate::ship_type(ship.as_deref()));
                let seat = SeatRef { ship, index: 0 };
                let w = &mut self.world;
                let ship_ref = w.ships.get_mut(&ship).expect("just spawned");
                ship_ref.seats[0].occupant = Some(player);
                let seat_kind = ship_ref.seats[0].kind;
                client.player = Some(player);
                client.seat = Some(seat);
                client.outbox.push(ServerMsg::Welcome {
                    protocol: PROTOCOL_VERSION,
                    player,
                    seat,
                    seat_kind,
                    scenario: Box::new(w.scenario.clone()),
                    target: w.target.to_array(),
                    tick_hz: TICK_HZ,
                });
                client.outbox.push(ServerMsg::Snapshot { tick: w.tick, ships: w.snapshots() });
            }
            ClientMsg::Controls { tick: _, seat, controls } => {
                if let (Some(player), Some(own)) = (client.player, client.seat)
                    && own == seat
                {
                    self.world.set_controls(seat, player, controls);
                }
            }
            ClientMsg::Restart { ship } => {
                if let Some(seat) = client.seat {
                    let ship_type = ship.as_deref().map(|id| crate::ship_type(Some(id)));
                    self.world.respawn(seat.ship, ship_type);
                }
            }
            ClientMsg::Leave => self.disconnect(id),
        }
    }

    /// Advance the world one fixed tick and queue events and snapshots.
    pub fn tick(&mut self) {
        let events = self.world.step();
        for event in events {
            self.broadcast(ServerMsg::Event(event));
        }
        if self.world.tick.is_multiple_of(self.snapshot_interval) {
            let msg = ServerMsg::Snapshot { tick: self.world.tick, ships: self.world.snapshots() };
            self.broadcast(msg);
        }
    }

    fn broadcast(&mut self, msg: ServerMsg) {
        for client in self.clients.values_mut().filter(|c| c.player.is_some()) {
            client.outbox.push(msg.clone());
        }
    }

    pub fn take_outbox(&mut self, id: ClientId) -> Vec<ServerMsg> {
        self.clients.get_mut(&id).map(|c| std::mem::take(&mut c.outbox)).unwrap_or_default()
    }

    pub fn client_ids(&self) -> Vec<ClientId> {
        self.clients.keys().copied().collect()
    }

    pub fn player_count(&self) -> usize {
        self.clients.values().filter(|c| c.player.is_some()).count()
    }

    /// Helper for events that only concern one ship.
    pub fn events_for(msgs: &[ServerMsg]) -> impl Iterator<Item = &GameEvent> {
        msgs.iter().filter_map(|m| match m {
            ServerMsg::Event(e) => Some(e),
            _ => None,
        })
    }
}

impl Server {
    /// Lowest point a ship should fly over: the water surface, if any.
    pub fn scenario_floor(&self) -> f64 {
        self.world.scenario.map.water.map(|w| w.height).unwrap_or(0.0)
    }
}
