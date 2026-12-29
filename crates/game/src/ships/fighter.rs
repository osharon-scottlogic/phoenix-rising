//! Fighters: one pilot, about 12 m long. The all-rounders.

use bevy::prelude::*;

use super::kit::*;

/// Classic dogfighter: armoured cockpit, swept wings with missile pylons,
/// twin engine nacelles with canted fins, rotary guns in the nose.
pub fn vanguard() -> Build {
    let mut b = Build::default();
    let body = |z: f32, y: f32, w: f32, h: f32| (v(0.0, y, z), hex(w, h, w * 0.55, w * 0.6, 0.0));
    b.hull.loft_poly(&[
        (v(0.0, -0.1, -6.0), point(6)),
        body(-5.0, -0.05, 0.35, 0.3),
        body(-3.4, 0.0, 0.7, 0.6),
        body(-1.0, 0.05, 0.85, 0.65),
        body(3.0, 0.05, 0.75, 0.55),
        body(5.0, 0.05, 0.45, 0.4),
    ]);
    b.canopy(
        &[
            (v(0.0, 0.4, -4.3), 0.0, 0.0),
            (v(0.0, 0.5, -3.4), 0.42, 0.38),
            (v(0.0, 0.58, -2.0), 0.46, 0.42),
            (v(0.0, 0.5, -0.9), 0.0, 0.0),
        ],
        6,
    );
    // Armour frame across the canopy.
    b.paint.block(v(0.0, 0.62, -2.7), Vec3::new(0.48, 0.38, 0.08), 0.5);
    b.sym(|b, s| {
        b.paint.wing(
            [p(s * 0.8, -1.4), p(s * 5.6, 2.2), p(s * 5.6, 3.0), p(s * 0.8, 3.3)],
            0.0,
            0.16,
            0.04,
        );
        b.hull.wing(
            [p(s * 0.6, -4.2), p(s * 1.5, -3.4), p(s * 1.5, -3.0), p(s * 0.6, -2.8)],
            -0.05,
            0.08,
            0.0,
        );
        // Engine nacelle beside the rear fuselage.
        b.nacelle(v(s * 1.1, 0.25, 5.6), 0.55, 6.0, 8);
        b.paint.fin([p(3.0, 0.7), p(4.9, 2.6), p(5.6, 2.6), p(5.6, 0.7)], s * 1.2, 0.1, 0.3);
        // Missiles under the wings.
        for x in [2.6, 4.0] {
            b.missile(v(s * x, -0.08, 1.4 + (x - 2.6) * 0.5), 1.8, 0.12, 0.3);
        }
        b.rotary(v(s * 0.45, -0.35, -5.6), 1.4, 0.07);
        b.light(v(s * 5.6, 0.25, 2.6), 0.08);
    });
    b.port_at(v(0.0, -0.66, 0.6), Vec3::NEG_Y, Vec2::new(0.35, 0.6));
    b
}

/// Crescent wings curving forward from the tail to either side of the
/// nose, a fixed dorsal laser and missile pylons.
pub fn scimitar() -> Build {
    let mut b = Build::default();
    let body = |z: f32, y: f32, w: f32, h: f32| (v(0.0, y, z), hex(w, h, w * 0.5, w * 0.6, 0.0));
    b.hull.loft_poly(&[
        (v(0.0, -0.05, -5.6), point(6)),
        body(-4.4, 0.0, 0.35, 0.32),
        body(-2.6, 0.05, 0.75, 0.6),
        body(1.0, 0.05, 0.85, 0.6),
        body(4.2, 0.0, 0.6, 0.45),
        body(5.0, 0.0, 0.5, 0.4),
    ]);
    b.canopy(
        &[
            (v(0.0, 0.4, -3.8), 0.0, 0.0),
            (v(0.0, 0.5, -3.0), 0.4, 0.35),
            (v(0.0, 0.55, -1.6), 0.42, 0.38),
            (v(0.0, 0.45, -0.6), 0.0, 0.0),
        ],
        6,
    );
    b.nozzle(v(0.0, 0.0, 5.0), 0.42, 8);
    // Dorsal laser: fixed, fired by the pilot.
    b.hull.block(v(0.0, 0.75, 0.6), Vec3::new(0.35, 0.18, 0.7), 0.4);
    b.gun(v(0.0, 0.8, -1.4), 1.4, 0.07);
    b.sym(|b, s| {
        // The crescent: an arc from the tail round to beside the nose,
        // widest at mid length.
        let mut path = Vec::new();
        for k in 0..=9 {
            let t = k as f32 / 9.0;
            let a = std::f32::consts::PI * (0.12 + 0.88 * t);
            let (x, z) = (s * (0.7 + 5.2 * a.sin()), 3.2 * a.cos() + 0.4);
            let chord = 0.3 + 1.6 * t;
            let mid = v(x, 0.0, -z);
            let inward = v(-s * a.sin(), 0.0, a.cos()).normalize() * chord * 0.5;
            path.push((mid - inward, mid + inward));
        }
        b.paint.ribbon(&path, 0.14);
        // Wing roots.
        b.hull.wing(
            [p(s * 0.7, 1.0), p(s * 1.6, 1.6), p(s * 1.6, 3.6), p(s * 0.7, 4.0)],
            0.0,
            0.2,
            0.0,
        );
        b.hull.fin([p(3.4, 0.5), p(4.6, 1.6), p(5.1, 1.6), p(5.0, 0.5)], s * 0.4, 0.08, 0.35);
        b.missile(v(s * 1.2, -0.12, 2.0), 1.6, 0.12, 0.3);
        b.gun(v(s * 0.5, -0.3, -4.4), 1.0, 0.06);
        b.light(v(s * 2.62, 0.0, -3.62), 0.08);
    });
    b.port_at(v(0.0, -0.6, 1.0), Vec3::NEG_Y, Vec2::new(0.35, 0.55));
    b
}

/// A chariot: a massive engine block up front pulls the pilot's pod behind
/// it on two harness booms, with curved gun outriggers at the back.
pub fn chariot() -> Build {
    let mut b = Build::default();
    // Engine module: three big drums side by side.
    for x in [-1.3, 0.0, 1.3] {
        let r = if x == 0.0 { 0.85 } else { 0.75 };
        let d = |z: f32, k: f32| (v(x, 0.0, z), r * k, r * k);
        b.hull.loft(&[d(-5.9, 0.75), d(-5.6, 1.0), d(-2.6, 1.0), d(-2.3, 0.85)], 8);
        b.dark.loft(&[d(-5.95, 0.0), d(-5.9, 0.6)], 8);
        b.paint.loft(&[d(-4.6, 1.05), d(-3.8, 1.05)], 8);
        b.nozzle(v(x, 0.0, -2.3), r * 0.7, 8);
    }
    // Harness booms to the pod.
    b.sym(|b, s| {
        let boom = |z: f32| (v(s * 0.9, 0.1, z), 0.16, 0.16);
        b.hull.loft(&[boom(-2.6), boom(2.4)], 6);
        // Curved outrigger at the back carrying a forward gun.
        let mut path = Vec::new();
        for k in 0..=6 {
            let t = k as f32 / 6.0;
            let a = std::f32::consts::FRAC_PI_2 * t;
            let mid = v(s * (1.0 + 3.6 * a.sin()), -0.1, 2.0 - 2.8 * (1.0 - a.cos()));
            path.push((mid + v(0.0, 0.0, -0.35), mid + v(0.0, 0.0, 0.35)));
        }
        b.paint.ribbon(&path, 0.16);
        b.hull.cylinder(v(s * 4.6, -0.1, -0.5), 0.2, 0.6, 6);
        b.gun(v(s * 4.6, -0.1, -2.0), 1.0, 0.07);
        b.gun(v(s * 1.6, -0.6, -6.0), 1.0, 0.07);
        b.light(v(s * 4.6, 0.15, -0.8), 0.08);
    });
    // Rear pilot pod.
    let pod = |z: f32, w: f32, h: f32| (v(0.0, 0.2, z), hex(w, h, w * 0.6, w * 0.6, 0.0));
    b.hull.loft_poly(&[
        (v(0.0, 0.2, 1.0), point(6)),
        pod(1.6, 0.6, 0.55),
        pod(3.5, 0.8, 0.7),
        pod(5.6, 0.55, 0.5),
        (v(0.0, 0.2, 6.1), point(6)),
    ]);
    b.canopy(
        &[
            (v(0.0, 0.6, 1.6), 0.0, 0.0),
            (v(0.0, 0.75, 2.4), 0.45, 0.4),
            (v(0.0, 0.8, 3.6), 0.48, 0.4),
            (v(0.0, 0.6, 4.4), 0.0, 0.0),
        ],
        6,
    );
    b.port_at(v(0.0, -0.45, 3.6), Vec3::NEG_Y, Vec2::new(0.3, 0.5));
    b
}

/// Twin-boom strike fighter: central pod, straight wing, two tail booms
/// joined by a tailplane, canards and multi-barrel wingtip guns.
pub fn raptor_strike() -> Build {
    let mut b = Build::default();
    let body = |z: f32, y: f32, w: f32, h: f32| (v(0.0, y, z), hex(w, h, w * 0.55, w * 0.6, 0.0));
    b.hull.loft_poly(&[
        (v(0.0, -0.05, -6.0), point(6)),
        body(-4.8, 0.0, 0.4, 0.35),
        body(-2.8, 0.05, 0.75, 0.6),
        body(0.5, 0.05, 0.8, 0.62),
        body(2.0, 0.0, 0.65, 0.5),
    ]);
    b.nozzle(v(0.0, 0.0, 2.0), 0.45, 8);
    b.canopy(
        &[
            (v(0.0, 0.4, -4.2), 0.0, 0.0),
            (v(0.0, 0.5, -3.3), 0.42, 0.36),
            (v(0.0, 0.56, -2.0), 0.45, 0.38),
            (v(0.0, 0.45, -1.0), 0.0, 0.0),
        ],
        6,
    );
    b.sym(|b, s| {
        b.paint.wing(
            [p(s * 0.8, -1.0), p(s * 5.6, -0.4), p(s * 5.6, 0.8), p(s * 0.8, 1.2)],
            0.0,
            0.16,
            0.0,
        );
        b.hull.wing(
            [p(s * 0.5, -4.6), p(s * 1.5, -3.9), p(s * 1.5, -3.6), p(s * 0.5, -3.5)],
            0.0,
            0.07,
            0.0,
        );
        // Boom with engine and fin.
        let x = s * 2.2;
        let boom = |z: f32, r: f32| (v(x, 0.0, z), r, r);
        b.paint.loft(&[boom(-2.2, 0.0), boom(-1.6, 0.42), boom(1.5, 0.45), boom(5.5, 0.25)], 8);
        b.nozzle(v(x, -0.35, 1.2), 0.25, 6);
        b.hull.fin([p(3.6, 0.2), p(4.9, 1.9), p(5.6, 1.9), p(5.6, 0.2)], x, 0.1, 0.0);
        // Wingtip gun pod with several barrels.
        b.hull.cylinder(v(s * 5.7, 0.0, -0.4), 0.16, 0.9, 6);
        b.rotary(v(s * 5.7, 0.0, -2.0), 0.7, 0.05);
        b.missile(v(s * 3.6, -0.1, 0.3), 1.6, 0.12, 0.3);
        b.light(v(s * 5.7, 0.2, 0.4), 0.08);
    });
    // Tailplane joining the booms.
    b.paint.wing([p(-2.2, 4.2), p(2.2, 4.2), p(2.2, 5.3), p(-2.2, 5.3)], 1.6, 0.1, 0.0);
    b.port_at(v(0.0, -0.63, -0.8), Vec3::NEG_Y, Vec2::new(0.35, 0.55));
    b
}

/// Heavy armoured fighter: a wide slab-sided hull, armour plating, short
/// wings with gun pods, a fixed dorsal gun and a bank of four thrusters.
pub fn broadsword() -> Build {
    let mut b = Build::default();
    let sec = |z: f32, w: f32, h: f32| (v(0.0, 0.0, z), rect(w, h, 0.45));
    b.hull.loft_poly(&[
        (v(0.0, -0.1, -5.9), rect(0.2, 0.15, 0.45)),
        sec(-4.6, 0.7, 0.45),
        sec(-2.6, 1.4, 0.75),
        sec(3.2, 1.6, 0.8),
        sec(5.2, 1.5, 0.75),
    ]);
    b.canopy(
        &[
            (v(0.0, 0.6, -4.2), 0.0, 0.0),
            (v(0.0, 0.75, -3.4), 0.5, 0.35),
            (v(0.0, 0.85, -2.0), 0.52, 0.36),
            (v(0.0, 0.75, -1.2), 0.0, 0.0),
        ],
        6,
    );
    // Armour plates over the shoulders.
    b.sym(|b, s| {
        b.paint.taper(v(s * 1.25, 0.65, 0.4), v(0.45, 0.25, 2.6), v(0.55, 0.3, 2.6), 0.4);
        b.hull.wing(
            [p(s * 1.5, -0.6), p(s * 5.0, 1.0), p(s * 5.0, 2.2), p(s * 1.5, 3.2)],
            -0.1,
            0.22,
            -0.05,
        );
        b.hull.cylinder(v(s * 5.0, -0.27, 1.0), 0.22, 1.2, 6);
        b.gun(v(s * 5.0, -0.27, -0.9), 0.8, 0.08);
        b.gun(v(s * 1.0, -0.45, -5.2), 1.2, 0.08);
        b.dark.block(v(s * 1.55, 0.0, -2.0), Vec3::new(0.05, 0.4, 0.6), 0.2);
        b.light(v(s * 5.0, 0.0, 2.2), 0.08);
        for y in [-0.35, 0.35] {
            b.nozzle_box(v(s * 0.75, y, 5.2), Vec2::new(0.55, 0.28));
        }
    });
    // Fixed dorsal gun.
    b.hull.block(v(0.0, 1.0, 0.8), Vec3::new(0.45, 0.25, 0.6), 0.4);
    b.gun(v(0.0, 1.05, -0.8), 1.0, 0.08);
    b.port_at(v(0.0, -0.8, 0.8), Vec3::NEG_Y, Vec2::new(0.45, 0.6));
    b
}
