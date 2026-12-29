//! Interceptors: one pilot, about 8 m long, lightest and fastest.

use bevy::prelude::*;

use super::kit::*;

/// Twin outrigger hulls either side of a short central cockpit pod, joined
/// by a stubby wing. Guns in the hull noses, an engine at each hull's tail.
pub fn catamaran() -> Build {
    let mut b = Build::default();
    // Central pod with the cockpit.
    let pod = |z: f32, w: f32, h: f32| (v(0.0, 0.0, z), hex(w, h, w * 0.6, w * 0.5, 0.0));
    b.hull.loft_poly(&[
        (v(0.0, -0.05, -3.0), point(6)),
        pod(-2.4, 0.38, 0.32),
        pod(-1.2, 0.55, 0.45),
        pod(1.2, 0.5, 0.42),
        pod(2.2, 0.3, 0.3),
    ]);
    b.canopy(
        &[
            (v(0.0, 0.3, -2.3), 0.0, 0.0),
            (v(0.0, 0.32, -1.6), 0.32, 0.3),
            (v(0.0, 0.34, -0.4), 0.34, 0.32),
            (v(0.0, 0.3, 0.4), 0.0, 0.0),
        ],
        6,
    );
    b.nozzle(v(0.0, 0.0, 2.2), 0.22, 6);
    b.sym(|b, s| {
        let x = s * 1.75;
        let hull = |z: f32, w: f32, h: f32| (v(x, -0.1, z), hex(w, h, w * 0.55, w * 0.7, 0.05));
        b.paint.loft_poly(&[
            (v(x, -0.15, -4.25), point(6)),
            hull(-3.2, 0.32, 0.3),
            hull(-1.5, 0.48, 0.42),
            hull(2.6, 0.48, 0.42),
            hull(3.6, 0.4, 0.36),
        ]);
        b.nozzle(v(x, -0.1, 3.6), 0.3, 6);
        // Connecting wing and a dorsal fin on each hull.
        b.hull.wing([p(s * 0.45, -0.6), p(x, -1.0), p(x, 1.6), p(s * 0.45, 1.0)], 0.0, 0.12, 0.0);
        b.paint.fin([p(1.4, 0.3), p(2.9, 1.3), p(3.5, 1.3), p(3.4, 0.3)], x, 0.08, 0.15);
        b.gun(v(x - s * 0.2, -0.3, -4.0), 1.2, 0.05);
        b.light(v(x, 1.3, 3.2), 0.06);
    });
    b.port_at(v(0.0, -0.45, 0.2), Vec3::NEG_Y, Vec2::new(0.25, 0.35));
    b
}

/// Inverted Y: two wings sloping down from a slim fuselage and one tall
/// dorsal fin. Gun pods at the wingtips and under the nose.
pub fn vector_y() -> Build {
    let mut b = Build::default();
    let body = |z: f32, y: f32, w: f32, h: f32| (v(0.0, y, z), hex(w, h, w * 0.5, w * 0.6, 0.0));
    b.hull.loft_poly(&[
        (v(0.0, -0.05, -4.0), point(6)),
        body(-3.0, 0.0, 0.3, 0.28),
        body(-1.5, 0.05, 0.5, 0.45),
        body(1.0, 0.05, 0.55, 0.5),
        body(2.9, 0.0, 0.42, 0.4),
        body(3.4, 0.0, 0.36, 0.34),
    ]);
    b.canopy(
        &[
            (v(0.0, 0.25, -2.6), 0.0, 0.0),
            (v(0.0, 0.32, -1.9), 0.26, 0.26),
            (v(0.0, 0.36, -0.9), 0.28, 0.28),
            (v(0.0, 0.3, 0.0), 0.0, 0.0),
        ],
        6,
    );
    b.nozzle(v(0.0, 0.0, 3.4), 0.3, 6);
    // High dorsal tail.
    b.paint.fin([p(0.3, 0.4), p(2.6, 2.6), p(3.4, 2.6), p(3.3, 0.4)], 0.0, 0.1, 0.0);
    b.sym(|b, s| {
        // Wings slope down at about 30 degrees.
        b.paint.wing(
            [p(s * 0.45, -0.4), p(s * 3.7, 0.9), p(s * 3.75, 1.5), p(s * 0.45, 1.9)],
            -0.05,
            0.1,
            -0.5,
        );
        let tip = v(s * 3.75, -0.05 - 3.3 * 0.5_f32.tan(), 1.2);
        b.hull.loft(
            &[
                (tip + Vec3::Z * -1.1, 0.0, 0.0),
                (tip + Vec3::Z * -0.6, 0.1, 0.1),
                (tip + Vec3::Z * 0.6, 0.1, 0.1),
            ],
            5,
        );
        b.gun(tip - Vec3::Z * 1.1, 0.6, 0.04);
        b.gun(v(s * 0.3, -0.35, -2.6), 0.9, 0.05);
        // Intakes on the fuselage flanks.
        b.dark.block(v(s * 0.5, 0.05, -0.6), Vec3::new(0.08, 0.2, 0.4), 0.3);
    });
    b.light(v(0.0, 2.62, 3.1), 0.06);
    b.port_at(v(0.0, -0.5, 0.3), Vec3::NEG_Y, Vec2::new(0.22, 0.35));
    b
}

/// A flat stealth arrowhead with a ring-fan thruster set into each wing and
/// a razor canopy down the spine.
pub fn ghost_dart() -> Build {
    let mut b = Build::default();
    // Centre body: low and faceted.
    let body = |z: f32, w: f32, h: f32| (v(0.0, 0.0, z), hex(w, h, w * 0.35, w * 0.6, 0.0));
    b.hull.loft_poly(&[
        (v(0.0, 0.0, -3.9), point(6)),
        body(-2.4, 0.5, 0.25),
        body(0.0, 0.9, 0.4),
        body(2.6, 0.8, 0.3),
        body(3.2, 0.5, 0.2),
    ]);
    // Razor canopy: a thin faceted blade.
    b.canopy(
        &[
            (v(0.0, 0.22, -2.6), 0.0, 0.0),
            (v(0.0, 0.3, -1.6), 0.25, 0.22),
            (v(0.0, 0.36, -0.3), 0.22, 0.2),
            (v(0.0, 0.25, 0.7), 0.0, 0.0),
        ],
        4,
    );
    b.sym(|b, s| {
        // Delta wing with a notched trailing edge, in two convex panels.
        b.paint.slab(
            &[
                v(s * 0.5, 0.0, -2.6),
                v(s * 3.6, -0.05, 1.6),
                v(s * 3.4, -0.05, 2.4),
                v(s * 0.5, 0.0, 2.2),
            ],
            0.14,
        );
        b.paint.slab(
            &[
                v(s * 0.5, 0.0, 2.2),
                v(s * 2.0, -0.02, 2.3),
                v(s * 1.4, -0.02, 3.4),
                v(s * 0.5, 0.0, 3.3),
            ],
            0.12,
        );
        // Ring-fan thruster in the wing: a horizontal duct with three
        // spokes and a glowing hub.
        let c = v(s * 1.9, 0.0, 0.9);
        let mut fan = Soup::default();
        fan.duct(Vec3::ZERO, 0.75, 0.6, 0.12, 10);
        let lay =
            Mat4::from_rotation_translation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2), c);
        b.hull.add(&fan, lay);
        for k in 0..3 {
            let a = std::f32::consts::TAU * k as f32 / 3.0;
            let dir = Vec3::new(a.cos(), 0.0, a.sin());
            let mut spoke = Soup::default();
            spoke.block(Vec3::new(0.0, 0.0, -0.3), Vec3::new(0.06, 0.04, 0.3), 0.0);
            b.dark.add(&spoke, Mat4::from_rotation_translation(aim(dir), c));
        }
        b.glow.cylinder(c, 0.14, 0.06, 6);
        b.nozzle_box(v(s * 0.45, 0.0, 3.2), Vec2::new(0.25, 0.12));
        b.gun(v(s * 0.55, -0.12, -2.2), 0.7, 0.04);
    });
    b.light(v(0.0, 0.25, 3.0), 0.06);
    b.port_at(v(0.0, -0.32, 0.4), Vec3::NEG_Y, Vec2::new(0.3, 0.4));
    b
}

/// Bubble cockpit, slim body, two pairs of long thin wings, twin engine
/// pods and a long articulated tail with a small fin.
pub fn dragonfly() -> Build {
    let mut b = Build::default();
    let bubble = |z: f32, r: f32| (v(0.0, 0.12, z), r, r * 0.9);
    b.canopy(
        &[
            bubble(-3.9, 0.0),
            bubble(-3.75, 0.42),
            bubble(-3.45, 0.68),
            bubble(-3.1, 0.72),
            bubble(-2.8, 0.55),
            bubble(-2.6, 0.3),
        ],
        8,
    );
    let body = |z: f32, w: f32, h: f32| (v(0.0, 0.0, z), w, h);
    b.hull.loft(
        &[
            body(-2.7, 0.32, 0.36),
            body(-2.2, 0.42, 0.42),
            body(-0.6, 0.36, 0.36),
            body(0.4, 0.2, 0.24),
        ],
        6,
    );
    // Tail in segments, ending in a small fin and a tail light.
    for (k, z) in [0.3, 1.5, 2.6].into_iter().enumerate() {
        let r = 0.14 - k as f32 * 0.025;
        let seg = |z: f32, r: f32| (v(0.0, 0.04, z), r, r);
        b.paint.loft(&[seg(z, r), seg(z + 1.05, r * 0.85)], 6);
    }
    b.hull.fin([p(3.1, 0.06), p(3.55, 0.6), p(3.8, 0.6), p(3.75, 0.06)], 0.0, 0.05, 0.0);
    b.light(v(0.0, 0.04, 3.82), 0.08);
    let front = [p(-0.35, -1.9), p(-4.2, -2.75), p(-4.45, -2.35), p(-0.35, -1.2)];
    let rear = [p(-0.3, -0.7), p(-3.4, -0.1), p(-3.5, 0.3), p(-0.3, -0.2)];
    for plan in [front, flip(front)] {
        b.paint.wing(plan, 0.12, 0.08, 0.14);
    }
    for plan in [rear, flip(rear)] {
        b.paint.wing(plan, 0.06, 0.07, 0.08);
    }
    let front_tip = 0.12 + (4.3 - 0.35) * 0.14_f32.tan();
    let rear_tip = 0.06 + (3.45 - 0.3) * 0.08_f32.tan();
    b.sym(|b, s| {
        b.light(v(s * 4.36, front_tip, -2.55), 0.08);
        b.light(v(s * 3.47, rear_tip, 0.1), 0.07);
        let x = s * 0.62;
        let pod = |z: f32, r: f32| (v(x, -0.18, z), r, r);
        b.hull.loft(&[pod(-1.0, 0.1), pod(-0.8, 0.2), pod(0.3, 0.2), pod(0.45, 0.17)], 6);
        b.nozzle(v(x, -0.18, 0.45), 0.15, 6);
        b.gun(v(s * 0.22, -0.4, -3.3), 0.8, 0.04);
    });
    b.port_at(v(0.0, -0.37, -1.4), Vec3::NEG_Y, Vec2::new(0.18, 0.3));
    b
}

/// Needle nose, swept wings with turned-down winglets, twin canted fins and
/// vectoring nozzles.
pub fn apex_strider() -> Build {
    let mut b = Build::default();
    let body = |z: f32, y: f32, w: f32, h: f32| (v(0.0, y, z), hex(w, h, w * 0.55, w * 0.55, 0.0));
    b.hull.loft_poly(&[
        (v(0.0, 0.0, -4.4), point(6)),
        body(-3.2, 0.0, 0.14, 0.14),
        body(-2.2, 0.02, 0.35, 0.32),
        body(-0.6, 0.05, 0.55, 0.45),
        body(2.4, 0.05, 0.7, 0.42),
        body(3.5, 0.05, 0.62, 0.36),
    ]);
    b.canopy(
        &[
            (v(0.0, 0.25, -2.4), 0.0, 0.0),
            (v(0.0, 0.33, -1.6), 0.26, 0.25),
            (v(0.0, 0.4, -0.6), 0.3, 0.28),
            (v(0.0, 0.35, 0.4), 0.0, 0.0),
        ],
        6,
    );
    b.sym(|b, s| {
        b.paint.wing(
            [p(s * 0.6, -0.2), p(s * 3.5, 2.0), p(s * 3.5, 2.6), p(s * 0.6, 2.5)],
            0.0,
            0.1,
            0.03,
        );
        // Turned-down winglet.
        let tip = 0.0 + 2.9 * 0.03_f32.tan();
        b.paint.slab(
            &[
                v(s * 3.5, tip, 1.9),
                v(s * 3.5, tip, 2.65),
                v(s * 3.85, tip - 0.75, 2.9),
                v(s * 3.8, tip - 0.75, 2.4),
            ],
            0.06,
        );
        // Canted tail fins.
        b.hull.fin([p(1.9, 0.4), p(3.1, 1.6), p(3.6, 1.6), p(3.6, 0.4)], s * 0.45, 0.07, 0.35);
        // Small canard near the cockpit.
        b.hull.wing(
            [p(s * 0.3, -2.0), p(s * 1.0, -1.6), p(s * 1.0, -1.4), p(s * 0.3, -1.3)],
            0.0,
            0.05,
            0.0,
        );
        // Vectoring nozzles.
        let n = v(s * 0.35, 0.05, 3.5);
        b.hull.loft(&[(n + Vec3::Z * -0.1, 0.25, 0.25), (n + Vec3::Z * 0.35, 0.2, 0.2)], 6);
        b.nozzle(n + Vec3::Z * 0.35, 0.17, 6);
        b.gun(v(s * 0.3, -0.2, -2.8), 0.9, 0.04);
        b.light(v(s * 3.86, tip - 0.75, 2.6), 0.06);
    });
    b.port_at(v(0.0, -0.4, 0.8), Vec3::NEG_Y, Vec2::new(0.25, 0.4));
    b
}
