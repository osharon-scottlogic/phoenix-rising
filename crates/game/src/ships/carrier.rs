//! Carriers: pilot plus five gunners, about 150 m long, with a deck that
//! smaller ships land on.

use bevy::prelude::*;

use super::kit::*;

/// Five gunner seats: two on top, one each side, one below.
fn turrets(b: &mut Build, top_front: Vec3, top_back: Vec3, side: Vec3, bottom: Vec3, r: f32) {
    b.turret("turret_top_front", top_front, Vec3::Y, r);
    b.turret("turret_top_back", top_back, Vec3::Y, r);
    b.turret("turret_left", v(-side.x, side.y, side.z), v(-1.0, 0.6, 0.0), r);
    b.turret("turret_right", side, v(1.0, 0.6, 0.0), r);
    b.turret("turret_bottom", bottom, Vec3::NEG_Y, r);
}

/// Runway lights down both edges of a deck.
fn runway(b: &mut Build, centre: Vec3, half: Vec2, n: usize) {
    for k in 0..n {
        let z = centre.z - half.y + 2.0 * half.y * k as f32 / (n - 1) as f32;
        for s in [-1.0, 1.0] {
            b.light(v(centre.x + s * (half.x - 1.0), centre.y + 0.3, z), 0.5);
        }
    }
}

/// Two hulls carrying one long open flight deck, with the command island
/// on the right and refuelling gantries along the edges.
pub fn catamaran_deck() -> Build {
    let mut b = Build::default();
    b.sym(|b, s| {
        let x = s * 17.0;
        let sec = |z: f32, w: f32, h: f32, y: f32| (v(x, y, z), hex(w, h, w * 0.9, w * 0.55, 0.0));
        b.paint.loft_poly(&[
            (v(x, -2.0, -76.0), hex(2.0, 4.0, 1.8, 1.0, 0.0)),
            sec(-66.0, 8.0, 9.0, 0.0),
            sec(60.0, 8.0, 9.0, 0.0),
            sec(70.0, 7.0, 8.0, 0.0),
        ]);
        for y in [-3.0, 3.0] {
            b.nozzle(v(x, y, 70.0), 3.2, 8);
        }
        b.gun(v(x, -4.0, -76.0), 8.0, 0.8);
        // Refuelling gantries on the deck edge.
        for z in [-30.0, 10.0] {
            b.hull.block(v(s * 21.0, 13.0, z), Vec3::new(1.0, 4.0, 1.0), 0.3);
            b.hull.block(v(s * 17.5, 16.5, z), Vec3::new(4.5, 0.6, 0.8), 0.3);
        }
        b.dark.block(v(s * 24.6, 0.0, -20.0), Vec3::new(0.2, 3.0, 20.0), 0.2);
    });
    // The deck spanning both hulls.
    b.hull.block(v(0.0, 9.5, -4.0), Vec3::new(25.0, 1.2, 70.0), 0.3);
    b.dark.block(v(0.0, 10.75, -6.0), Vec3::new(9.0, 0.05, 62.0), 0.0);
    runway(&mut b, v(0.0, 10.75, -6.0), Vec2::new(10.0, 60.0), 9);
    b.deck = Some((v(0.0, 10.8, -6.0), Vec2::new(9.0, 62.0)));
    // Command island on the right edge.
    b.hull.block(v(21.0, 18.0, 30.0), Vec3::new(3.0, 7.0, 9.0), 0.3);
    b.hull.block(v(21.0, 26.5, 31.0), Vec3::new(2.0, 1.6, 5.0), 0.3);
    b.canopy(&[(v(21.0, 23.0, 20.9), 2.6, 1.0), (v(21.0, 23.0, 21.1), 2.6, 1.0)], 4);
    b.hull.cylinder(v(21.0, 31.0, 31.0), 0.3, 3.0, 4);
    b.light(v(21.0, 34.0, 31.0), 0.6);
    turrets(
        &mut b,
        v(-21.0, 10.7, 50.0),
        v(-21.0, 10.7, -50.0),
        v(25.0, 2.0, -40.0),
        v(0.0, 8.3, 20.0),
        3.0,
    );
    b.port_at(v(0.0, 8.29, -40.0), Vec3::NEG_Y, Vec2::new(4.0, 6.0));
    b
}

/// Enclosed carrier: an armoured octagonal hangar with a single landing
/// bay door at the bow, a ramp below it and a raised bridge on top.
pub fn gateway() -> Build {
    let mut b = Build::default();
    let sec = |z: f32, w: f32, h: f32| (v(0.0, 0.0, z), rect(w, h, 0.4));
    // Hangar mouth: walls around the opening, then the solid hull.
    b.paint.loft_poly(&[
        sec(-75.0, 20.0, 13.0),
        sec(-66.0, 22.0, 15.0),
        sec(50.0, 22.0, 15.0),
        sec(66.0, 17.0, 12.0),
    ]);
    b.dark.block(v(0.0, -1.0, -75.1), Vec3::new(13.0, 8.0, 0.2), 0.3);
    b.hull.block(v(0.0, -9.0, -73.0), Vec3::new(12.0, 0.6, 5.0), 0.0);
    b.cockpit.block(v(0.0, -1.0, -75.3), Vec3::new(13.5, 0.3, 0.2), 0.0);
    b.deck = Some((v(0.0, -8.9, -50.0), Vec2::new(12.0, 24.0)));
    runway(&mut b, v(0.0, -9.4, -60.0), Vec2::new(13.0, 12.0), 4);
    // Armour panels and the raised bridge.
    b.sym(|b, s| {
        for z in [-40.0, -5.0, 30.0] {
            b.hull.block(v(s * 22.3, 0.0, z), Vec3::new(0.6, 9.0, 14.0), 0.3);
        }
        for y in [-6.0, 6.0] {
            b.nozzle_box(v(s * 8.0, y, 66.0), Vec2::new(6.0, 4.0));
        }
        b.gun(v(s * 16.0, -10.0, -76.0), 8.0, 0.8);
        b.light(v(s * 22.0, 15.5, -66.0), 0.6);
    });
    b.hull.taper(v(0.0, 18.0, 20.0), v(7.0, 3.0, 12.0), v(9.0, 3.0, 12.0), 0.4);
    b.canopy(&[(v(0.0, 18.5, 7.9), 6.0, 1.2), (v(0.0, 18.5, 8.1), 6.0, 1.2)], 4);
    turrets(
        &mut b,
        v(0.0, 21.0, 38.0),
        v(0.0, 15.0, -40.0),
        v(22.9, 8.0, 0.0),
        v(0.0, -15.0, 20.0),
        3.0,
    );
    b.port_at(v(0.0, -15.02, -20.0), Vec3::NEG_Y, Vec2::new(4.0, 6.0));
    b
}

/// A ribbed cylindrical station hull with a landing bay door at the bow,
/// an internal refuelling deck, stub fins and a cluster of engines aft.
pub fn ringhold() -> Build {
    let mut b = Build::default();
    // Open bow: a duct with the dark bay inside.
    b.hull.duct(v(0.0, 0.0, -66.0), 16.0, 11.0, 8.0, 12);
    b.dark.cylinder(v(0.0, 0.0, -57.0), 11.0, 1.0, 12);
    b.cockpit.duct(v(0.0, 0.0, -74.2), 12.0, 11.0, 0.3, 12);
    // Main drum and ribs.
    b.paint.cylinder(v(0.0, 0.0, -2.0), 14.0, 56.0, 12);
    for k in 0..7 {
        let z = -50.0 + k as f32 * 15.0;
        b.hull.duct(v(0.0, 0.0, z), 16.0, 13.8, 2.5, 12);
    }
    // Engine cluster.
    b.hull.loft(&[(v(0.0, 0.0, 54.0), 13.0, 13.0), (v(0.0, 0.0, 60.0), 9.0, 9.0)], 12);
    for k in 0..6 {
        let a = std::f32::consts::TAU * k as f32 / 6.0;
        let at = v(a.cos() * 8.0, a.sin() * 8.0, 74.0);
        b.nacelle(at, 3.2, 18.0, 8);
    }
    // Stub fins with lights.
    b.sym(|b, s| {
        b.hull.wing(
            [p(s * 15.0, -10.0), p(s * 34.0, -4.0), p(s * 34.0, 0.0), p(s * 15.0, 4.0)],
            0.0,
            1.0,
            0.0,
        );
        b.light(v(s * 34.0, 0.6, -2.0), 0.6);
        b.gun(v(s * 12.0, -12.0, -75.0), 6.0, 0.8);
    });
    b.hull.block(v(0.0, 17.0, 30.0), Vec3::new(4.0, 3.0, 10.0), 0.4);
    b.canopy(&[(v(0.0, 18.0, 19.9), 3.4, 1.0), (v(0.0, 18.0, 20.1), 3.4, 1.0)], 4);
    b.deck = Some((v(0.0, -9.5, -50.0), Vec2::new(8.0, 14.0)));
    b.hull.block(v(0.0, -10.0, -52.0), Vec3::new(9.0, 0.5, 13.0), 0.0);
    turrets(
        &mut b,
        v(0.0, 17.0, 0.0),
        v(0.0, 17.0, -30.0),
        v(16.5, 0.0, 15.0),
        v(0.0, -16.5, 0.0),
        3.0,
    );
    b.port_at(v(0.0, -14.02, 40.0), Vec3::NEG_Y, Vec2::new(4.0, 6.0));
    b
}

/// Claw carrier: two curved pincer arms reach forward round a central
/// docking channel; the bridge and engines sit on the spine at the back.
pub fn talon_claw() -> Build {
    let mut b = Build::default();
    // Spine body.
    let sec = |z: f32, y: f32, w: f32, h: f32| (v(0.0, y, z), hex(w, h, w * 0.5, w * 0.6, 0.0));
    b.hull.loft_poly(&[
        (v(0.0, 0.0, -30.0), hex(4.0, 3.0, 2.0, 2.4, 0.0)),
        sec(-15.0, 1.0, 12.0, 8.0),
        sec(40.0, 2.0, 13.0, 9.0),
        sec(66.0, 2.0, 9.0, 6.0),
    ]);
    b.hull.taper(v(0.0, 12.0, 42.0), v(5.0, 2.5, 10.0), v(7.0, 3.0, 10.0), 0.4);
    b.canopy(&[(v(0.0, 12.5, 31.9), 4.4, 1.0), (v(0.0, 12.5, 32.1), 4.4, 1.0)], 4);
    for x in [-5.0, 5.0] {
        b.nozzle(v(x, 2.0, 66.0), 3.6, 8);
    }
    b.sym(|b, s| {
        // Pincer arm: curves out from the spine and back in to a point.
        let mut path = Vec::new();
        for k in 0..=10 {
            let t = k as f32 / 10.0;
            let a = std::f32::consts::PI * t;
            let x = s * (9.0 + 22.0 * a.sin() * (1.0 - 0.35 * t));
            let z = 10.0 - 85.0 * t;
            let w = 7.0 * (1.0 - 0.8 * t);
            path.push((v(x - s * w, 0.0, z), v(x + s * w * 0.3, 0.0, z + 3.0)));
        }
        for (i, w) in path.windows(2).enumerate() {
            let th = 10.0 * (1.0 - 0.7 * i as f32 / 10.0);
            b.paint.slab(&[w[0].0, w[1].0, w[1].1, w[0].1], th);
        }
        b.nacelle(v(s * 16.0, 1.0, 30.0), 3.0, 18.0, 8);
        // Refuelling umbilical arm into the channel.
        b.hull.block(v(s * 9.5, 0.0, -20.0), Vec3::new(3.5, 0.8, 1.0), 0.3);
        b.gun(v(s * 4.0, -4.0, -32.0), 6.0, 0.7);
        b.light(v(s * 11.0, 1.0, -74.0), 0.6);
    });
    b.dark.block(v(0.0, -1.0, -28.0), Vec3::new(8.0, 0.4, 14.0), 0.0);
    b.deck = Some((v(0.0, -0.5, -28.0), Vec2::new(8.0, 14.0)));
    runway(&mut b, v(0.0, -0.8, -28.0), Vec2::new(9.0, 14.0), 4);
    turrets(
        &mut b,
        v(0.0, 10.0, 20.0),
        v(0.0, 10.5, 58.0),
        v(19.0, 3.0, 40.0),
        v(0.0, -8.0, 30.0),
        3.0,
    );
    b.port_at(v(0.0, -8.02, 10.0), Vec3::NEG_Y, Vec2::new(4.0, 6.0));
    b
}

/// Armoured wedge bow, with the landing bay at the stern between the two
/// engine blocks: small craft land by flying in from behind.
pub fn aft_bay() -> Build {
    let mut b = Build::default();
    let sec =
        |z: f32, y: f32, w: f32, h: f32| (v(0.0, y, z), hex(w, h, w * 0.6, w * 0.7, -h * 0.2));
    b.paint.loft_poly(&[
        (v(0.0, -2.0, -78.0), point(6)),
        sec(-40.0, 0.0, 16.0, 9.0),
        sec(20.0, 0.0, 22.0, 13.0),
        sec(50.0, 0.0, 22.0, 13.0),
    ]);
    // Stern hangar around the bay mouth.
    b.hull.block(v(0.0, 0.0, 61.0), Vec3::new(14.0, 12.0, 11.0), 0.3);
    b.dark.block(v(0.0, -1.0, 72.05), Vec3::new(10.0, 7.0, 0.1), 0.3);
    b.cockpit.block(v(0.0, -8.2, 72.2), Vec3::new(10.5, 0.3, 0.2), 0.0);
    b.deck = Some((v(0.0, -7.6, 58.0), Vec2::new(9.0, 13.0)));
    b.sym(|b, s| {
        // Engine blocks either side of the bay.
        b.hull.block(v(s * 20.0, 0.0, 52.0), Vec3::new(6.0, 8.0, 18.0), 0.4);
        b.nozzle(v(s * 20.0, 3.5, 70.0), 3.6, 8);
        b.nozzle(v(s * 20.0, -3.5, 70.0), 3.6, 8);
        b.dark.block(v(s * 15.0, 4.0, -20.0), Vec3::new(0.2, 2.0, 14.0), 0.2);
        b.gun(v(s * 10.0, -6.0, -55.0), 8.0, 0.8);
        b.light(v(s * 26.0, 8.5, 34.0), 0.6);
    });
    // Bridge and top turret deck.
    b.hull.taper(v(0.0, 15.0, 10.0), v(6.0, 2.5, 14.0), v(8.0, 3.0, 14.0), 0.4);
    b.canopy(&[(v(0.0, 15.5, -4.1), 5.4, 1.0), (v(0.0, 15.5, -3.9), 5.4, 1.0)], 4);
    turrets(
        &mut b,
        v(0.0, 18.0, 16.0),
        v(0.0, 13.0, 40.0),
        v(22.0, 4.0, 10.0),
        v(0.0, -13.0, 0.0),
        3.0,
    );
    b.port_at(v(0.0, -13.02, -20.0), Vec3::NEG_Y, Vec2::new(4.0, 6.0));
    b
}
