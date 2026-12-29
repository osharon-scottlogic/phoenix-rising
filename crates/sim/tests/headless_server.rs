//! Merge-bar test 2: scripted bot inputs fly 12 ships for a simulated minute
//! through the full message API (JSON-encoded both ways) with no errors or
//! desyncs.

use std::collections::BTreeMap;

use glam::DVec3;
use phoenix_protocol::{
    ClientMsg, Controls, PROTOCOL_VERSION, SeatRef, ServerMsg, ShipSnapshot, decode, encode,
};
use phoenix_sim::{Server, TICK_HZ, bot, first_flight};

struct Bot {
    id: u32,
    seat: Option<SeatRef>,
    latest: BTreeMap<u32, ShipSnapshot>,
    last_tick: u64,
}

/// Push every message through the real wire encoding.
fn wire<T: serde::Serialize + serde::de::DeserializeOwned>(msg: &T) -> T {
    decode(&encode(msg)).expect("message decodes")
}

#[test]
fn twelve_bots_fly_for_a_simulated_minute() {
    let mut server = Server::new(first_flight(), 4);
    let mut bots: Vec<Bot> = (0..12)
        .map(|_| Bot { id: server.connect(), seat: None, latest: BTreeMap::new(), last_tick: 0 })
        .collect();
    for b in &bots {
        server.handle(
            b.id,
            wire(&ClientMsg::Hello { protocol: PROTOCOL_VERSION, name: "bot".into(), ship: None }),
        );
    }
    assert_eq!(server.player_count(), 12);

    let goal = server.world.target;
    let terrain = server.world.terrain;
    let floor = server.scenario_floor();
    let ground = |x: f64, z: f64| terrain.height_at(x, z).max(floor);
    let ticks = 60 * TICK_HZ as u64;
    for tick in 0..ticks {
        for (i, b) in bots.iter_mut().enumerate() {
            for msg in server.take_outbox(b.id) {
                match wire(&msg) {
                    ServerMsg::Welcome { seat, .. } => b.seat = Some(seat),
                    ServerMsg::Snapshot { tick, ships } => {
                        assert!(tick >= b.last_tick, "snapshots arrive in order");
                        b.last_tick = tick;
                        for s in ships {
                            assert_finite(&s);
                            b.latest.insert(s.id, s);
                        }
                    }
                    ServerMsg::Refused { reason } => panic!("refused: {reason}"),
                    ServerMsg::Event(_) => {}
                }
            }
            let seat = b.seat.expect("welcomed");
            let controls = match b.latest.get(&seat.ship) {
                Some(me) => bot::steer(me, goal, ground, tick, i as u32),
                None => Controls::NEUTRAL,
            };
            server.handle(b.id, wire(&ClientMsg::Controls { tick, seat, controls }));
        }
        server.tick();
    }

    // Final snapshot: every client's view matches the authoritative world.
    for b in &mut bots {
        for msg in server.take_outbox(b.id) {
            if let ServerMsg::Snapshot { ships, .. } = wire(&msg) {
                for s in ships {
                    b.latest.insert(s.id, s);
                }
            }
        }
    }
    let truth = server.world.snapshots();
    assert_eq!(truth.len(), 12);
    for b in &bots {
        for s in &truth {
            assert_eq!(b.latest.get(&s.id), Some(s), "client {} desynced on ship {}", b.id, s.id);
        }
    }
    // The bots actually flew somewhere (crashing counts: the scripted pilots
    // are crude, the point is exercising the server).
    let moved = truth
        .iter()
        .filter(|s| DVec3::from_array(s.position).distance(DVec3::new(0.0, 0.0, 800.0)) > 200.0)
        .count();
    assert!(moved >= 6, "only {moved} bots got anywhere");
}

#[test]
fn stale_clients_are_refused() {
    let mut server = Server::new(first_flight(), 1);
    let c = server.connect();
    server.handle(
        c,
        ClientMsg::Hello { protocol: PROTOCOL_VERSION + 1, name: "old".into(), ship: None },
    );
    let out = server.take_outbox(c);
    assert!(matches!(out.as_slice(), [ServerMsg::Refused { .. }]));
    assert_eq!(server.player_count(), 0);
}

#[test]
fn a_thirteenth_player_is_refused() {
    let mut server = Server::new(first_flight(), 1);
    for _ in 0..12 {
        let c = server.connect();
        server.handle(
            c,
            ClientMsg::Hello { protocol: PROTOCOL_VERSION, name: "p".into(), ship: None },
        );
    }
    let late = server.connect();
    server.handle(
        late,
        ClientMsg::Hello { protocol: PROTOCOL_VERSION, name: "late".into(), ship: None },
    );
    assert!(matches!(server.take_outbox(late).as_slice(), [ServerMsg::Refused { .. }]));
}

#[test]
fn players_cannot_fly_someone_elses_ship() {
    let mut server = Server::new(first_flight(), 1);
    let a = server.connect();
    let b = server.connect();
    for c in [a, b] {
        server.handle(
            c,
            ClientMsg::Hello { protocol: PROTOCOL_VERSION, name: "p".into(), ship: None },
        );
    }
    let a_seat = SeatRef { ship: 1, index: 0 };
    let gas = Controls { gas: true, ..Controls::NEUTRAL };
    server.handle(b, ClientMsg::Controls { tick: 0, seat: a_seat, controls: gas });
    assert_eq!(server.world.ships[&1].seats[0].controls, Controls::NEUTRAL);
}

fn assert_finite(s: &ShipSnapshot) {
    let all = s.position.iter().chain(&s.velocity).chain(&s.rotation).chain([&s.fuel, &s.health]);
    for v in all {
        assert!(v.is_finite(), "non-finite value in {s:?}");
    }
}
