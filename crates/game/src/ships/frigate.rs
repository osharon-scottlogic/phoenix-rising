//! Frigates and bombers: pilot plus top, bottom and back gunners, about
//! 40 m long.

use bevy::prelude::*;

use super::kit::*;

/// The three gunner seats every frigate has.
fn turrets(b: &mut Build, top: Vec3, bottom: Vec3, back: Vec3, r: f32) {
    b.turret("turret_top", top, Vec3::Y, r);
    b.turret("turret_bottom", bottom, Vec3::NEG_Y, r);
    b.turret("turret_back", back, Vec3::Z, r * 0.8);
}

/// Gunship: stepped armoured bridge, stub wings with outrigger missile
/// pods, shoulder thrusters, a chin cannon and a tail stinger turret.
pub fn gunhawk() -> Build {
    let mut b = Build::default();
    let sec = |z: f32, y: f32, w: f32, h: f32| (v(0.0, y, z), rect(w, h, 0.4));
    b.hull.loft_poly(&[
        (v(0.0, -0.5, -19.5), rect(0.8, 0.6, 0.4)),
        sec(-16.0, 0.0, 2.6, 2.2),
        sec(-8.0, 0.4, 3.6, 3.0),
        sec(6.0, 0.4, 3.4, 2.8),
        sec(10.0, 0.6, 1.6, 1.4),
    ]);
    // Tail boom to the stinger.
    b.paint.loft(&[(v(0.0, 0.8, 9.0), 1.4, 1.2), (v(0.0, 1.0, 18.5), 0.7, 0.6)], 8);
    b.paint.fin([p(14.0, 1.2), p(17.0, 7.0), p(19.5, 7.0), p(19.0, 1.2)], 0.0, 0.4, 0.0);
    b.hull.wing([p(-0.6, 16.0), p(-5.0, 16.5), p(-5.0, 18.0), p(-0.6, 18.4)], 1.0, 0.3, 0.0);
    b.hull.wing([p(0.6, 16.0), p(5.0, 16.5), p(5.0, 18.0), p(0.6, 18.4)], 1.0, 0.3, 0.0);
    // Stepped tandem bridge: two canopies, one above and behind the other.
    b.canopy(
        &[
            (v(0.0, 1.4, -17.0), 0.0, 0.0),
            (v(0.0, 1.8, -15.4), 1.6, 1.0),
            (v(0.0, 2.0, -13.0), 1.7, 1.0),
            (v(0.0, 2.0, -12.2), 0.0, 0.0),
        ],
        6,
    );
    b.hull.block(v(0.0, 2.4, -10.4), Vec3::new(2.0, 0.8, 1.8), 0.4);
    b.canopy(
        &[
            (v(0.0, 3.0, -12.2), 0.0, 0.0),
            (v(0.0, 3.4, -11.0), 1.6, 0.8),
            (v(0.0, 3.6, -9.0), 1.7, 0.8),
            (v(0.0, 3.4, -8.2), 0.0, 0.0),
        ],
        6,
    );
    // Chin cannon on a gimbal.
    b.hull.loft(&[(v(0.0, -2.4, -15.0), 0.9, 0.9), (v(0.0, -2.4, -13.0), 0.9, 0.9)], 8);
    b.gun(v(0.0, -2.4, -19.0), 4.0, 0.3);
    b.sym(|b, s| {
        b.paint.wing(
            [p(s * 3.4, -3.0), p(s * 11.0, -1.0), p(s * 11.0, 3.0), p(s * 3.4, 4.0)],
            0.0,
            0.6,
            0.05,
        );
        // Outrigger missile pods.
        for x in [7.0, 10.6] {
            b.hull.block(v(s * x, -1.0, 1.0), Vec3::new(0.9, 0.9, 2.6), 0.4);
            b.dark.cuboid(v(s * x, -1.0, -1.65), Vec3::new(0.6, 0.6, 0.05));
        }
        // Shoulder thrusters.
        b.nacelle(v(s * 3.8, 3.4, 8.0), 1.6, 9.0, 10);
        b.gun(v(s * 2.0, -2.0, -17.5), 2.4, 0.18);
        b.light(v(s * 11.0, 0.6, 1.0), 0.25);
        b.dark.block(v(s * 3.6, 0.6, -6.0), Vec3::new(0.1, 1.4, 2.0), 0.3);
    });
    turrets(&mut b, v(0.0, 3.2, 1.0), v(0.0, -2.4, 2.0), v(0.0, 1.0, 19.0), 1.6);
    b.port_at(v(0.0, -2.42, -6.0), Vec3::NEG_Y, Vec2::new(1.2, 1.8));
    b
}

/// Long-range assault frigate: a long pointed hull with a spinal slug
/// cannon, swept mid wings with missile racks and a rear tail turret.
pub fn retribution() -> Build {
    let mut b = Build::default();
    let body = |z: f32, y: f32, w: f32, h: f32| (v(0.0, y, z), hex(w, h, w * 0.5, w * 0.6, 0.0));
    b.hull.loft_poly(&[
        (v(0.0, -0.3, -21.0), point(6)),
        body(-16.0, 0.0, 1.8, 1.4),
        body(-8.0, 0.2, 3.2, 2.4),
        body(8.0, 0.2, 3.2, 2.4),
        body(17.0, 0.2, 2.4, 1.8),
        body(19.0, 0.2, 2.0, 1.6),
    ]);
    b.canopy(
        &[
            (v(0.0, 1.0, -15.0), 0.0, 0.0),
            (v(0.0, 1.5, -13.0), 1.3, 0.9),
            (v(0.0, 1.9, -9.0), 1.4, 1.0),
            (v(0.0, 1.8, -7.0), 0.0, 0.0),
        ],
        6,
    );
    // Spinal slug cannon along the top.
    b.paint.block(v(0.0, 2.6, -4.0), Vec3::new(0.9, 0.6, 9.0), 0.4);
    b.gun(v(0.0, 2.6, -20.0), 7.0, 0.35);
    b.nozzle(v(0.0, 0.2, 19.0), 1.4, 8);
    b.sym(|b, s| {
        b.paint.wing(
            [p(s * 2.8, -2.0), p(s * 15.0, 6.0), p(s * 15.0, 9.0), p(s * 2.8, 11.0)],
            0.0,
            0.6,
            0.03,
        );
        b.hull.wing(
            [p(s * 1.6, -14.0), p(s * 5.0, -11.0), p(s * 5.0, -10.0), p(s * 1.6, -9.0)],
            0.0,
            0.3,
            0.0,
        );
        b.hull.fin([p(10.0, 2.0), p(15.0, 7.5), p(18.5, 7.5), p(18.5, 2.0)], s * 2.0, 0.35, 0.3);
        b.nacelle(v(s * 3.6, -0.4, 18.0), 1.4, 9.0, 10);
        // Missile racks under the wings.
        for x in [7.0, 11.0] {
            b.missile(v(s * x, -0.3, 4.5 + x * 0.25), 3.6, 0.35, 0.7);
            b.missile(v(s * (x + 1.2), -0.3, 4.8 + x * 0.25), 3.6, 0.35, 0.7);
        }
        b.gun(v(s * 1.4, -1.0, -17.5), 2.4, 0.18);
        b.light(v(s * 15.0, 0.6, 8.0), 0.25);
    });
    turrets(&mut b, v(0.0, 2.6, 6.0), v(0.0, -2.4, 2.0), v(0.0, 0.2, 20.6), 1.5);
    b.port_at(v(0.0, -2.42, -6.0), Vec3::NEG_Y, Vec2::new(1.2, 1.8));
    b
}

/// Wide armoured fortress: a broad slab hull with side sponsons, short
/// swept wings, a ventral bomb bay and three turrets.
pub fn typhoon() -> Build {
    let mut b = Build::default();
    let sec = |z: f32, w: f32, h: f32| (v(0.0, 0.0, z), rect(w, h, 0.4));
    b.hull.loft_poly(&[
        (v(0.0, -0.6, -19.0), rect(2.0, 1.0, 0.4)),
        sec(-15.0, 4.6, 2.4),
        sec(-6.0, 6.0, 3.0),
        sec(14.0, 6.0, 3.0),
        sec(18.5, 5.2, 2.6),
    ]);
    // Bridge step at the front.
    b.hull.taper(v(0.0, 3.2, -9.0), v(2.4, 0.6, 4.0), v(3.0, 1.0, 4.0), 0.5);
    b.canopy(
        &[
            (v(0.0, 2.8, -15.0), 0.0, 0.0),
            (v(0.0, 3.0, -13.4), 2.4, 0.9),
            (v(0.0, 3.4, -11.6), 2.5, 0.9),
            (v(0.0, 3.6, -11.0), 0.0, 0.0),
        ],
        6,
    );
    b.sym(|b, s| {
        // Side sponsons with armour plates.
        b.paint.block(v(s * 6.6, -0.4, 1.0), Vec3::new(1.6, 2.0, 10.0), 0.4);
        b.dark.block(v(s * 8.25, -0.4, -2.0), Vec3::new(0.05, 1.0, 3.0), 0.2);
        b.paint.wing(
            [p(s * 8.2, -2.0), p(s * 17.0, 4.0), p(s * 17.0, 7.0), p(s * 8.2, 9.0)],
            0.0,
            0.7,
            0.0,
        );
        for y in [-1.2, 1.2] {
            b.nozzle_box(v(s * 6.6, y - 0.4, 11.0), Vec2::new(1.3, 0.8));
            b.nozzle_box(v(s * 2.6, y * 0.9, 18.5), Vec2::new(1.6, 0.9));
        }
        b.missile(v(s * 13.0, -0.35, 4.0), 3.4, 0.4, 0.8);
        b.missile(v(s * 15.0, -0.35, 5.0), 3.4, 0.4, 0.8);
        b.gun(v(s * 6.6, -1.0, -10.0), 2.4, 0.22);
        b.gun(v(s * 1.6, -1.6, -19.0), 3.0, 0.2);
        b.light(v(s * 17.0, 0.5, 6.0), 0.25);
    });
    // Ventral bomb bay doors.
    b.dark.block(v(0.0, -3.05, 2.0), Vec3::new(2.4, 0.05, 5.0), 0.0);
    turrets(&mut b, v(0.0, 3.0, 2.0), v(0.0, -3.0, -6.0), v(0.0, 1.0, 18.5), 2.0);
    b.port_at(v(0.0, -3.06, 10.0), Vec3::NEG_Y, Vec2::new(1.4, 1.6));
    b
}

/// Heavy twin-boom bomber: a central command pod, two engine booms joined
/// at the back by a tail bridge with twin fins, and a ventral bomb bay.
pub fn twin_boom() -> Build {
    let mut b = Build::default();
    let pod = |z: f32, y: f32, w: f32, h: f32| (v(0.0, y, z), rect(w, h, 0.45));
    b.hull.loft_poly(&[
        (v(0.0, -0.5, -19.5), rect(0.8, 0.6, 0.45)),
        pod(-16.0, 0.0, 2.6, 2.2),
        pod(-8.0, 0.3, 3.4, 2.8),
        pod(4.0, 0.3, 3.2, 2.6),
        pod(8.0, 0.3, 2.2, 1.8),
    ]);
    b.canopy(
        &[
            (v(0.0, 1.0, -16.5), 0.0, 0.0),
            (v(0.0, 1.6, -15.0), 1.8, 1.0),
            (v(0.0, 2.1, -12.0), 1.9, 1.0),
            (v(0.0, 2.2, -10.5), 0.0, 0.0),
        ],
        6,
    );
    b.nozzle(v(0.0, 0.3, 8.0), 1.2, 8);
    b.sym(|b, s| {
        let x = s * 7.5;
        b.paint.wing(
            [p(s * 3.2, -5.0), p(s * 16.0, -3.0), p(s * 16.0, 1.0), p(s * 3.2, 2.0)],
            0.0,
            0.6,
            0.0,
        );
        let boom = |z: f32, r: f32| (v(x, 0.2, z), r, r * 0.9);
        b.hull.loft(&[boom(-11.0, 0.0), boom(-9.0, 1.6), boom(5.0, 1.8), boom(19.0, 1.0)], 8);
        b.paint.fin([p(13.0, 1.0), p(16.5, 8.0), p(19.5, 8.0), p(19.5, 1.0)], x, 0.4, 0.0);
        // Engine pods under the booms.
        b.nacelle(v(x, -1.6, 8.0), 1.3, 7.0, 10);
        b.gun(v(s * 2.0, -1.8, -18.0), 2.4, 0.2);
        b.light(v(s * 16.0, 0.4, -1.0), 0.25);
    });
    // Tail bridge joining the booms.
    b.hull.wing([p(-7.5, 15.5), p(7.5, 15.5), p(7.5, 18.5), p(-7.5, 18.5)], 1.6, 0.5, 0.0);
    // Ventral heavy bomb bay.
    b.hull.block(v(0.0, -2.8, -2.0), Vec3::new(2.4, 0.6, 6.0), 0.4);
    b.dark.block(v(0.0, -3.45, -2.0), Vec3::new(2.0, 0.05, 5.4), 0.0);
    turrets(&mut b, v(0.0, 3.1, -3.0), v(0.0, -3.4, 5.0), v(0.0, 1.9, 18.6), 1.5);
    b.port_at(v(0.0, -2.51, 6.0), Vec3::NEG_Y, Vec2::new(1.2, 1.4));
    b
}

/// Stealth flying-wing bomber: a faceted arrowhead with a sawtooth
/// trailing edge, dorsal engine cowlings and internal bomb bays.
pub fn duskwing() -> Build {
    let mut b = Build::default();
    let sec = |z: f32, w: f32, h: f32| (v(0.0, 0.0, z), hex(w, h, w * 0.35, w * 0.5, -h * 0.3));
    b.hull.loft_poly(&[
        (v(0.0, -0.2, -20.0), point(6)),
        sec(-12.0, 3.4, 1.8),
        sec(0.0, 5.0, 2.6),
        sec(10.0, 4.4, 2.0),
        sec(13.0, 3.0, 1.2),
    ]);
    b.canopy(
        &[
            (v(0.0, 0.8, -15.5), 0.0, 0.0),
            (v(0.0, 1.3, -13.5), 1.4, 0.8),
            (v(0.0, 1.8, -10.0), 1.5, 0.8),
            (v(0.0, 1.8, -8.5), 0.0, 0.0),
        ],
        4,
    );
    b.sym(|b, s| {
        // Arrowhead wing, then a sawtooth trailing edge.
        b.paint.slab(
            &[
                v(s * 3.0, -0.4, -14.0),
                v(s * 22.0, -0.8, 9.0),
                v(s * 21.0, -0.8, 11.0),
                v(s * 3.0, -0.4, 10.0),
            ],
            0.6,
        );
        b.paint.slab(
            &[
                v(s * 3.0, -0.4, 10.0),
                v(s * 12.0, -0.6, 10.5),
                v(s * 8.0, -0.6, 16.0),
                v(s * 3.0, -0.4, 16.0),
            ],
            0.5,
        );
        b.paint.slab(
            &[v(s * 12.0, -0.6, 10.5), v(s * 21.0, -0.8, 11.0), v(s * 17.0, -0.7, 14.0)],
            0.4,
        );
        // Dorsal engine cowlings.
        let c = |z: f32, w: f32, h: f32| (v(s * 4.2, 1.2, z), rect(w, h, 0.5));
        b.hull.loft_poly(&[
            (v(s * 4.2, 0.6, -4.0), rect(0.6, 0.2, 0.5)),
            c(0.0, 1.6, 0.9),
            c(8.0, 1.6, 0.9),
            c(11.0, 1.4, 0.6),
        ]);
        b.dark.block(v(s * 4.2, 1.2, -1.8), Vec3::new(1.2, 0.45, 0.05), 0.4);
        b.nozzle_box(v(s * 4.2, 1.2, 11.0), Vec2::new(1.2, 0.4));
        b.gun(v(s * 2.0, -1.4, -14.0), 2.0, 0.18);
        b.light(v(s * 21.5, -0.8, 10.0), 0.25);
        // Internal bomb bay doors.
        b.dark.block(v(s * 1.6, -2.62, 0.0), Vec3::new(1.2, 0.05, 4.0), 0.0);
    });
    turrets(&mut b, v(0.0, 2.6, 3.0), v(0.0, -2.6, 7.0), v(0.0, 0.6, 15.0), 1.4);
    b.port_at(v(0.0, -2.62, -7.0), Vec3::NEG_Y, Vec2::new(1.0, 1.4));
    b
}
