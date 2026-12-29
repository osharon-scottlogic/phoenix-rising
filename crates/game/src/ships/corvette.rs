//! Corvettes: pilot plus a top gunner, about 20 m long.

use bevy::prelude::*;

use super::kit::*;

/// Patrol corvette: twin armoured hull blocks, a tandem two-seat bridge on
/// the spine, a quad engine block and a ventral missile launcher.
pub fn sentinel() -> Build {
    let mut b = Build::default();
    b.sym(|b, s| {
        let x = s * 1.8;
        let sec = |z: f32, w: f32, h: f32| (v(x, 0.0, z), rect(w, h, 0.4));
        b.paint.loft_poly(&[
            sec(-9.8, 0.5, 0.45),
            sec(-8.6, 1.3, 1.0),
            sec(5.5, 1.3, 1.05),
            sec(6.5, 1.2, 1.0),
        ]);
        b.dark.block(v(x, -0.1, -9.85), Vec3::new(0.35, 0.3, 0.05), 0.3);
        // Side armour strake.
        b.hull.block(v(s * 3.15, -0.2, -1.0), Vec3::new(0.08, 0.5, 4.5), 0.3);
        // Quad engine block: two drums per side.
        for y in [-0.75, 0.75] {
            let d = |z: f32, k: f32| (v(s * 2.2, y, z), 1.05 * k, 1.05 * k);
            b.hull.loft(&[d(6.0, 0.8), d(6.4, 1.0), d(9.6, 1.0), d(9.8, 0.85)], 8);
            b.paint.loft(&[d(7.2, 1.04), d(7.8, 1.04)], 8);
            b.nozzle(v(s * 2.2, y, 9.8), 0.8, 8);
        }
        b.gun(v(x, -0.5, -9.9), 1.6, 0.1);
        b.light(v(s * 3.25, 0.6, -6.0), 0.12);
    });
    // Centre spine and tandem bridge.
    b.hull.block(v(0.0, 0.2, -1.0), Vec3::new(0.8, 0.8, 6.5), 0.3);
    let br = |z: f32, w: f32, h: f32| (v(0.0, 1.1, z), hex(w, h, w * 0.7, w, 0.0));
    b.hull.loft_poly(&[
        br(-6.6, 0.3, 0.2),
        br(-5.6, 0.8, 0.5),
        br(-1.0, 0.85, 0.55),
        br(0.4, 0.6, 0.4),
    ]);
    b.canopy(
        &[
            (v(0.0, 1.5, -6.0), 0.0, 0.0),
            (v(0.0, 1.55, -5.2), 0.6, 0.3),
            (v(0.0, 1.62, -2.6), 0.62, 0.3),
            (v(0.0, 1.55, -1.8), 0.0, 0.0),
        ],
        6,
    );
    b.turret("turret_top", v(0.0, 1.62, 1.2), Vec3::Y, 0.7);
    // Ventral missile launcher.
    b.hull.block(v(0.0, -1.0, -1.5), Vec3::new(0.6, 0.35, 2.4), 0.3);
    for x in [-0.3, 0.3] {
        b.missile(v(x, -1.35, -2.0), 2.4, 0.18, 0.22);
    }
    b.port_at(v(0.0, -1.36, 1.8), Vec3::NEG_Y, Vec2::new(0.5, 0.7));
    b
}

/// Sleek hull with engine nacelles at mid-wing; outboard of the nacelles
/// each wing splits into an upper and a lower blade.
pub fn split_wing() -> Build {
    let mut b = Build::default();
    let body = |z: f32, y: f32, w: f32, h: f32| (v(0.0, y, z), hex(w, h, w * 0.55, w * 0.65, 0.0));
    b.hull.loft_poly(&[
        (v(0.0, -0.2, -10.0), point(6)),
        body(-8.2, -0.1, 0.7, 0.6),
        body(-5.0, 0.0, 1.4, 1.1),
        body(2.0, 0.1, 1.5, 1.2),
        body(7.0, 0.1, 1.1, 0.9),
        body(9.0, 0.1, 0.8, 0.7),
    ]);
    b.nozzle(v(0.0, 0.1, 9.0), 0.6, 8);
    b.canopy(
        &[
            (v(0.0, 0.7, -7.2), 0.0, 0.0),
            (v(0.0, 0.85, -6.0), 0.7, 0.55),
            (v(0.0, 1.0, -3.4), 0.75, 0.6),
            (v(0.0, 0.9, -2.0), 0.0, 0.0),
        ],
        6,
    );
    b.turret("turret_top", v(0.0, 1.22, -0.6), Vec3::Y, 0.7);
    b.paint.fin([p(4.5, 1.0), p(7.4, 3.6), p(8.8, 3.6), p(8.8, 1.0)], 0.0, 0.15, 0.0);
    b.sym(|b, s| {
        // Inner wing to the nacelle.
        b.paint.wing(
            [p(s * 1.3, -1.0), p(s * 4.6, 0.6), p(s * 4.6, 3.2), p(s * 1.3, 4.0)],
            0.0,
            0.25,
            0.0,
        );
        b.nacelle(v(s * 4.8, 0.0, 3.6), 1.0, 5.2, 10);
        // Split outer blades: one angled up, one down.
        for k in [1.0, -1.0] {
            let y = 0.1 * k;
            let lift = k * 0.65;
            b.hull.wing(
                [p(s * 5.6, 0.2), p(s * 9.2, 2.2), p(s * 9.4, 3.2), p(s * 5.6, 3.0)],
                y,
                0.14,
                lift,
            );
            let tip_y = y + 3.6 * lift.tan();
            b.light(v(s * 9.4, tip_y, 2.8), 0.12);
        }
        b.gun(v(s * 0.9, -0.6, -8.4), 1.6, 0.1);
        b.gun(v(s * 4.8, -0.6, -2.0), 1.2, 0.09);
    });
    b.port_at(v(0.0, -1.21, 1.0), Vec3::NEG_Y, Vec2::new(0.5, 0.8));
    b
}

/// Modular swept corvette: spine with a spinal slug cannon, a heavy raised
/// top turret, swept wings with missile pods and underwing engines.
pub fn stryker() -> Build {
    let mut b = Build::default();
    let body = |z: f32, y: f32, w: f32, h: f32| (v(0.0, y, z), rect(w, h, 0.45));
    b.hull.loft_poly(&[
        (v(0.0, -0.1, -9.6), rect(0.3, 0.25, 0.45)),
        body(-7.6, 0.0, 0.9, 0.7),
        body(-4.6, 0.1, 1.3, 1.0),
        body(4.0, 0.1, 1.2, 1.0),
        body(8.6, 0.1, 0.9, 0.8),
    ]);
    b.canopy(
        &[
            (v(0.0, 0.7, -7.5), 0.0, 0.0),
            (v(0.0, 0.85, -6.4), 0.75, 0.5),
            (v(0.0, 0.95, -4.2), 0.8, 0.5),
            (v(0.0, 0.85, -3.2), 0.0, 0.0),
        ],
        6,
    );
    // Modules along the spine.
    for z in [-1.2, 1.4] {
        b.paint.block(v(0.0, 1.2, z), Vec3::new(0.9, 0.25, 1.1), 0.4);
    }
    // Raised top turret on a pedestal.
    b.hull.block(v(0.0, 1.75, 3.4), Vec3::new(0.6, 0.35, 0.8), 0.4);
    b.turret("turret_top", v(0.0, 2.1, 3.4), Vec3::Y, 0.8);
    // Spinal slug cannon under the nose.
    b.hull.block(v(0.0, -1.1, -4.0), Vec3::new(0.35, 0.3, 3.5), 0.4);
    b.gun(v(0.0, -1.1, -9.8), 2.4, 0.16);
    b.sym(|b, s| {
        b.paint.wing(
            [p(s * 1.2, -1.8), p(s * 8.6, 4.2), p(s * 8.6, 5.6), p(s * 1.2, 6.0)],
            0.0,
            0.25,
            0.04,
        );
        b.hull.wing(
            [p(s * 0.9, -6.6), p(s * 3.0, -5.0), p(s * 3.0, -4.4), p(s * 0.9, -4.0)],
            0.0,
            0.12,
            0.0,
        );
        b.hull.fin([p(4.8, 1.0), p(7.0, 3.4), p(8.4, 3.4), p(8.4, 1.0)], s * 1.0, 0.14, 0.3);
        b.nacelle(v(s * 4.2, -0.8, 5.4), 0.7, 4.6, 8);
        b.nozzle(v(s * 0.55, 0.1, 8.6), 0.45, 8);
        // Missile pod at the wingtip.
        b.hull.cylinder(v(s * 8.6, 0.3, 4.4), 0.3, 1.6, 6);
        b.gun(v(s * 8.6, 0.3, 2.4), 0.8, 0.1);
        b.gun(v(s * 1.3, -0.5, -8.0), 1.4, 0.09);
        b.light(v(s * 8.6, 0.7, 5.4), 0.12);
    });
    b.port_at(v(0.0, -1.11, 2.6), Vec3::NEG_Y, Vec2::new(0.6, 0.8));
    b
}

/// Stealth corvette: a flat faceted wedge, tandem cockpit, a retractable
/// top turret and canted fins.
pub fn prowler() -> Build {
    let mut b = Build::default();
    // Faceted wedge body.
    let sec = |z: f32, w: f32, h: f32| (v(0.0, 0.0, z), hex(w, h, w * 0.3, w * 0.55, -h * 0.2));
    b.hull.loft_poly(&[
        (v(0.0, -0.1, -10.2), point(6)),
        sec(-6.5, 1.5, 0.75),
        sec(0.0, 2.6, 1.15),
        sec(6.0, 2.4, 1.0),
        sec(8.0, 1.8, 0.75),
    ]);
    b.canopy(
        &[
            (v(0.0, 0.5, -7.6), 0.0, 0.0),
            (v(0.0, 0.75, -5.8), 0.55, 0.45),
            (v(0.0, 0.9, -2.8), 0.55, 0.45),
            (v(0.0, 0.8, -1.4), 0.0, 0.0),
        ],
        4,
    );
    b.turret("turret_top", v(0.0, 1.15, 1.8), Vec3::Y, 0.6);
    b.sym(|b, s| {
        b.paint.slab(
            &[
                v(s * 1.6, -0.2, -5.4),
                v(s * 9.8, -0.4, 6.0),
                v(s * 9.0, -0.4, 7.4),
                v(s * 2.2, -0.2, 7.0),
            ],
            0.2,
        );
        b.paint.fin([p(3.2, 1.0), p(6.2, 3.6), p(7.6, 3.6), p(7.4, 1.0)], s * 1.7, 0.14, 0.45);
        b.nozzle_box(v(s * 0.9, 0.0, 8.0), Vec2::new(0.7, 0.3));
        b.dark.block(v(s * 1.8, 0.35, -3.0), Vec3::new(0.35, 0.15, 0.8), 0.3);
        b.gun(v(s * 1.2, -0.45, -6.2), 1.2, 0.09);
        b.light(v(s * 9.6, -0.4, 6.8), 0.12);
    });
    b.port_at(v(0.0, -1.16, 1.6), Vec3::NEG_Y, Vec2::new(0.6, 0.8));
    b
}

/// Compact cockpit pod with four engine booms in an X, a pair swept
/// forward and a pair swept back, each ending in a big engine.
pub fn quadstar() -> Build {
    let mut b = Build::default();
    let pod = |z: f32, w: f32, h: f32| (v(0.0, 0.0, z), rect(w, h, 0.5));
    b.hull.loft_poly(&[
        (v(0.0, -0.2, -8.6), rect(0.4, 0.35, 0.5)),
        pod(-7.0, 1.2, 1.0),
        pod(-2.5, 1.7, 1.4),
        pod(3.5, 1.6, 1.3),
        pod(6.0, 1.1, 0.9),
    ]);
    b.canopy(
        &[
            (v(0.0, 0.5, -8.0), 0.0, 0.0),
            (v(0.0, 0.7, -7.0), 0.9, 0.6),
            (v(0.0, 0.95, -4.4), 0.95, 0.6),
            (v(0.0, 0.9, -3.2), 0.0, 0.0),
        ],
        6,
    );
    b.turret("turret_top", v(0.0, 1.4, -0.4), Vec3::Y, 0.7);
    b.nozzle(v(0.0, 0.0, 6.0), 0.6, 8);
    b.sym(|b, s| {
        for (k, z0, z1) in [(1.0, -1.0, -7.4), (-1.0, 2.0, 7.9)] {
            // Boom from the pod out to the engine, up (k=1) or down.
            let root = v(s * 1.4, 0.35 * k, z0);
            let tip = v(s * 8.0, 3.0 * k, z1);
            let mut boom = Soup::default();
            let len = root.distance(tip);
            boom.taper(
                Vec3::new(0.0, 0.0, -len / 2.0),
                Vec3::new(0.35, 0.22, len / 2.0),
                Vec3::new(0.55, 0.3, 0.0),
                0.4,
            );
            b.paint.add(&boom, Mat4::from_rotation_translation(aim(tip - root), root));
            b.nacelle(tip + Vec3::Z * 1.7, 0.95, 4.0, 8);
            b.light(tip + v(s * 0.95, 0.0, 0.0), 0.12);
        }
        b.gun(v(s * 1.0, -0.7, -8.3), 1.6, 0.1);
    });
    b.port_at(v(0.0, -1.31, 1.0), Vec3::NEG_Y, Vec2::new(0.6, 0.8));
    b
}
