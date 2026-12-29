//! The bundled ship roster: every spec loads, flies, and spawns with its seats.

use phoenix_sim::flight_model::{G, Tuning};
use phoenix_sim::protocol::{ClientMsg, PROTOCOL_VERSION, SeatKind, ServerMsg, ShipClass};
use phoenix_sim::{Server, first_flight, roster, ship_spec, ship_type};

#[test]
fn roster_is_five_of_each_class_smallest_first() {
    let r = roster();
    assert_eq!(r.len(), 25);
    let classes = [
        ShipClass::Interceptor,
        ShipClass::Fighter,
        ShipClass::Corvette,
        ShipClass::Frigate,
        ShipClass::Carrier,
    ];
    for (i, (id, spec)) in r.iter().enumerate() {
        assert_eq!(spec.class, classes[i / 5], "{id}");
        let gunners = spec.seats.iter().filter(|s| s.kind == SeatKind::Gunner).count();
        assert_eq!(gunners, [0, 0, 1, 3, 5][i / 5], "{id}: gunners");
        assert_eq!(spec.seats[0].kind, SeatKind::Pilot, "{id}: pilot first");
        assert_eq!(spec.carrier.is_some(), spec.class == ShipClass::Carrier, "{id}");
        assert_eq!(spec.can_land_on_carrier, spec.class <= ShipClass::Corvette, "{id}");
    }
}

#[test]
fn every_ship_can_hover_at_full_gravity_with_full_load() {
    for (id, spec) in roster() {
        let t = Tuning::for_ship(spec);
        assert!(t.thrust > G * 1.2, "{id}: {} m/s² can't fight gravity", t.thrust);
        assert!(t.max_speed > 0.0 && t.shield > 0.0, "{id}");
    }
}

#[test]
fn bigger_classes_are_heavier_slower_and_tougher() {
    let mean = |class: ShipClass, f: fn(&phoenix_sim::protocol::ShipSpec) -> f64| {
        let ships: Vec<_> = roster().iter().filter(|(_, s)| s.class == class).collect();
        ships.iter().map(|(_, s)| f(s)).sum::<f64>() / ships.len() as f64
    };
    let classes = [
        ShipClass::Interceptor,
        ShipClass::Fighter,
        ShipClass::Corvette,
        ShipClass::Frigate,
        ShipClass::Carrier,
    ];
    for w in classes.windows(2) {
        assert!(mean(w[0], |s| s.mass) < mean(w[1], |s| s.mass));
        assert!(mean(w[0], |s| s.max_speed) > mean(w[1], |s| s.max_speed));
        assert!(mean(w[0], |s| s.shield) < mean(w[1], |s| s.shield));
        assert!(mean(w[0], |s| s.cost as f64) < mean(w[1], |s| s.cost as f64));
    }
}

#[test]
fn the_picked_ship_spawns_with_its_seats_and_can_be_swapped_on_restart() {
    let mut server = Server::new(first_flight(), 1);
    let c = server.connect();
    let hello = ClientMsg::Hello {
        protocol: PROTOCOL_VERSION,
        name: "p".into(),
        ship: Some("talon-claw".into()),
    };
    server.handle(c, hello);
    let seat = server
        .take_outbox(c)
        .into_iter()
        .find_map(|m| match m {
            ServerMsg::Welcome { seat, .. } => Some(seat),
            _ => None,
        })
        .expect("welcome");
    let ship = &server.world.ships[&seat.ship];
    assert_eq!(ship.ship_type, ship_type(Some("talon-claw")));
    assert_eq!(ship.seats.len(), 6);
    assert_eq!(ship.tuning.length, ship_spec(ship.ship_type).length);

    server.handle(c, ClientMsg::Restart { ship: Some("dragonfly".into()) });
    let ship = &server.world.ships[&seat.ship];
    assert_eq!(ship.ship_type, ship_type(Some("dragonfly")));
    assert_eq!(ship.seats.len(), 1);
    assert!(ship.seats[0].occupant.is_some(), "the pilot stays in the pilot seat");
    let swapped = ship.ship_type;
    server.tick();
    assert_eq!(server.world.snapshots()[0].ship_type, swapped);

    // Unknown ships fall back to the default.
    server.handle(c, ClientMsg::Restart { ship: Some("no-such-ship".into()) });
    assert_eq!(server.world.ships[&seat.ship].ship_type, ship_type(None));
}
