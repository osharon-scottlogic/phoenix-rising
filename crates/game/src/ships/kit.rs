//! The modelling kit the ship models are built from: flat-shaded triangle
//! soups and a few low-poly primitives (lofted tubes, slabs, ducts), plus a
//! [`Build`] that collects a ship's material slots and attachment points.
//!
//! Conventions (`SHIPS.md` section 8): 1 unit = 1 m, +Y up, nose along -Z,
//! origin near the centre of mass.

use bevy::prelude::*;
use std::f32::consts::TAU;

/// Flat-shaded triangle soup. Each triangle is wound to face away from a
/// reference point inside its (convex) part, so normals always point out.
#[derive(Default, Clone)]
pub struct Soup(pub Vec<[Vec3; 3]>);

impl Soup {
    pub fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, inside: Vec3) {
        let n = (b - a).cross(c - a);
        // Corners that meet (square rects in a bevelled loft) leave slivers.
        if n.length_squared() < 1e-12 {
            return;
        }
        let out = (a + b + c) / 3.0 - inside;
        if n.dot(out) >= 0.0 {
            self.0.push([a, b, c]);
        } else {
            self.0.push([a, c, b]);
        }
    }

    pub fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, inside: Vec3) {
        self.tri(a, b, c, inside);
        self.tri(a, c, d, inside);
    }

    /// Loft a solid through cross-sections. Each section is a centre and a
    /// polygon of offsets on the XY plane; all polygons have the same number
    /// of points. A section whose points are all at its centre closes the
    /// solid to a point. Open ends are capped.
    pub fn loft_poly(&mut self, sections: &[(Vec3, Vec<Vec2>)]) {
        let pts: Vec<Vec<Vec3>> = sections
            .iter()
            .map(|(c, poly)| poly.iter().map(|p| *c + p.extend(0.0)).collect())
            .collect();
        let n = pts[0].len();
        for (k, pair) in pts.windows(2).enumerate() {
            let inside = (sections[k].0 + sections[k + 1].0) / 2.0;
            for i in 0..n {
                let j = (i + 1) % n;
                let (a, b, c, d) = (pair[0][i], pair[0][j], pair[1][j], pair[1][i]);
                let top = a.distance(b) < 1e-5;
                let bottom = c.distance(d) < 1e-5;
                if top && bottom {
                    continue;
                } else if top {
                    self.tri(a, c, d, inside);
                } else if bottom {
                    self.tri(a, b, c, inside);
                } else {
                    self.quad(a, b, c, d, inside);
                }
            }
        }
        let last = sections.len() - 1;
        for (r, next) in [(0, 1), (last, last - 1)] {
            let p = &pts[r];
            if p.iter().all(|q| q.distance(sections[r].0) < 1e-5) {
                continue;
            }
            let inside = sections[r].0.lerp(sections[next].0, 0.5);
            for i in 1..n - 1 {
                self.tri(p[0], p[i], p[i + 1], inside);
            }
        }
    }

    /// Loft a tube through elliptical cross-sections: `(centre, half width,
    /// half height)`, `sides` points per ring.
    pub fn loft(&mut self, rings: &[(Vec3, f32, f32)], sides: usize) {
        let sections: Vec<(Vec3, Vec<Vec2>)> =
            rings.iter().map(|&(c, w, h)| (c, ellipse(w, h, sides))).collect();
        self.loft_poly(&sections);
    }

    /// A planar convex polygon given a thickness along its normal: wings,
    /// fins, plates.
    pub fn slab(&mut self, poly: &[Vec3], thickness: f32) {
        let n = poly.len();
        let centre = poly.iter().copied().sum::<Vec3>() / n as f32;
        let mut normal = Vec3::ZERO;
        for i in 0..n {
            normal += (poly[i] - centre).cross(poly[(i + 1) % n] - centre);
        }
        let off = normal.normalize_or(Vec3::Y) * thickness / 2.0;
        let top: Vec<Vec3> = poly.iter().map(|&p| p + off).collect();
        let bot: Vec<Vec3> = poly.iter().map(|&p| p - off).collect();
        for i in 1..n - 1 {
            self.tri(top[0], top[i], top[i + 1], centre);
            self.tri(bot[0], bot[i], bot[i + 1], centre);
        }
        for i in 0..n {
            let j = (i + 1) % n;
            self.quad(top[i], top[j], bot[j], bot[i], centre);
        }
    }

    /// A thin wing from its planform `[root_front, tip_front, tip_back,
    /// root_back]` (x, z), with thickness and dihedral (radians, negative
    /// for anhedral), the root at height `y`.
    pub fn wing(&mut self, plan: [Vec2; 4], y: f32, thickness: f32, dihedral: f32) {
        let root_x = plan[0].x.abs();
        let lift = |p: Vec2| y + (p.x.abs() - root_x) * dihedral.tan();
        let poly = plan.map(|p| Vec3::new(p.x, lift(p), p.y));
        self.slab(&poly, thickness);
    }

    /// A vertical fin from its side profile `[root_front, tip_front,
    /// tip_back, root_back]` (z, y) at `x`, canted outwards by `cant`
    /// radians (positive leans away from the centre line).
    pub fn fin(&mut self, profile: [Vec2; 4], x: f32, thickness: f32, cant: f32) {
        let root_y = profile[0].y;
        let side = if x < 0.0 { -1.0 } else { 1.0 };
        let poly = profile.map(|p| Vec3::new(x + side * (p.y - root_y) * cant.tan(), p.y, p.x));
        self.slab(&poly, thickness);
    }

    /// A strip of thick panels along a path of `(leading, trailing)` edge
    /// points: curved wings and arms.
    pub fn ribbon(&mut self, path: &[(Vec3, Vec3)], thickness: f32) {
        for w in path.windows(2) {
            let (a, b) = w[0];
            let (c, d) = w[1];
            self.slab(&[a, c, d, b], thickness);
        }
    }

    /// An axis-aligned box.
    pub fn cuboid(&mut self, centre: Vec3, half: Vec3) {
        self.block(centre, half, 0.0);
    }

    /// A box along Z with its long edges chamfered by `bevel` (0..1 of the
    /// smaller half size): the chunky panel look.
    pub fn block(&mut self, centre: Vec3, half: Vec3, bevel: f32) {
        self.taper(centre, half, half, bevel);
    }

    /// A box along Z whose front (-Z) and back cross-sections differ.
    /// `front` and `back` are half sizes (x, y); z comes from `front.z`.
    pub fn taper(&mut self, centre: Vec3, front: Vec3, back: Vec3, bevel: f32) {
        let hz = front.z;
        self.loft_poly(&[
            (centre - Vec3::Z * hz, rect(front.x, front.y, bevel)),
            (centre + Vec3::Z * hz, rect(back.x, back.y, bevel)),
        ]);
    }

    /// A cylinder along Z.
    pub fn cylinder(&mut self, centre: Vec3, radius: f32, half_len: f32, sides: usize) {
        self.loft(
            &[
                (centre - Vec3::Z * half_len, radius, radius),
                (centre + Vec3::Z * half_len, radius, radius),
            ],
            sides,
        );
    }

    /// A hollow ring (duct) along Z: outer and inner walls and both rims.
    pub fn duct(&mut self, centre: Vec3, r_out: f32, r_in: f32, half_len: f32, sides: usize) {
        let mid = (r_out + r_in) / 2.0;
        let at = |r: f32, i: usize, z: f32| {
            let a = TAU * (i as f32 + 0.5) / sides as f32;
            centre + Vec3::new(a.cos() * r, a.sin() * r, z)
        };
        for i in 0..sides {
            let j = (i + 1) % sides;
            let a = TAU * (i as f32 + 1.0) / sides as f32;
            let inside = centre + Vec3::new(a.cos() * mid, a.sin() * mid, 0.0);
            let (f, b) = (-half_len, half_len);
            self.quad(at(r_out, i, f), at(r_out, j, f), at(r_out, j, b), at(r_out, i, b), inside);
            self.quad(at(r_in, i, f), at(r_in, j, f), at(r_in, j, b), at(r_in, i, b), inside);
            self.quad(at(r_out, i, f), at(r_out, j, f), at(r_in, j, f), at(r_in, i, f), inside);
            self.quad(at(r_out, i, b), at(r_out, j, b), at(r_in, j, b), at(r_in, i, b), inside);
        }
    }

    /// Append another soup moved by `m`. Mirroring transforms flip the
    /// winding back so faces still point out.
    pub fn add(&mut self, other: &Soup, m: Mat4) {
        let flip = m.determinant() < 0.0;
        for t in &other.0 {
            let [a, b, c] = t.map(|p| m.transform_point3(p));
            self.0.push(if flip { [a, c, b] } else { [a, b, c] });
        }
    }

    /// This soup mirrored across the centre line (x -> -x).
    pub fn mirrored(&self) -> Soup {
        let mut s = Soup::default();
        s.add(self, Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0)));
        s
    }

    pub fn tris(&self) -> usize {
        self.0.len()
    }

    pub fn positions(&self) -> Vec<[f32; 3]> {
        self.0.iter().flat_map(|t| t.map(|p| p.to_array())).collect()
    }
}

/// `sides` points round an ellipse, starting half a step off the X axis so
/// four sides make a box with flat top and sides.
pub fn ellipse(w: f32, h: f32, sides: usize) -> Vec<Vec2> {
    (0..sides)
        .map(|i| {
            let a = TAU * (i as f32 + 0.5) / sides as f32;
            Vec2::new(a.cos() * w, a.sin() * h)
        })
        .collect()
}

/// A rectangle (8 points, so lofts between rects and bevelled rects line
/// up) with its corners cut by `bevel` (0..1 of the smaller half size).
pub fn rect(w: f32, h: f32, bevel: f32) -> Vec<Vec2> {
    let c = bevel.clamp(0.0, 0.99) * w.min(h);
    vec![
        Vec2::new(w, h - c),
        Vec2::new(w - c, h),
        Vec2::new(-w + c, h),
        Vec2::new(-w, h - c),
        Vec2::new(-w, -h + c),
        Vec2::new(-w + c, -h),
        Vec2::new(w - c, -h),
        Vec2::new(w, -h + c),
    ]
}

/// A hexagonal hull section: flat top and bottom of half widths `top` and
/// `bottom`, widest (`w`) at height `mid`. Six points.
pub fn hex(w: f32, h: f32, top: f32, bottom: f32, mid: f32) -> Vec<Vec2> {
    vec![
        Vec2::new(w, mid),
        Vec2::new(top, h),
        Vec2::new(-top, h),
        Vec2::new(-w, mid),
        Vec2::new(-bottom, -h),
        Vec2::new(bottom, -h),
    ]
}

/// A section closed to a point, with `n` points.
pub fn point(n: usize) -> Vec<Vec2> {
    vec![Vec2::ZERO; n]
}

/// Rotation that turns a part built along Z to point along `dir`.
pub fn aim(dir: Vec3) -> Quat {
    Quat::from_rotation_arc(Vec3::NEG_Z, dir.normalize())
}

/// Where a turret sits and which way its base faces.
#[derive(Debug, Clone, PartialEq)]
pub struct TurretMount {
    /// Node name (`SHIPS.md` section 8): `turret_top`, `turret_bottom`, ...
    pub name: String,
    pub position: Vec3,
    /// Unit vector out of the hull through the turret base.
    pub up: Vec3,
}

/// A ship under construction: one soup per material slot plus the named
/// attachment points.
#[derive(Default)]
pub struct Build {
    /// Bare hull.
    pub hull: Soup,
    /// The `paint` slot, tinted per player.
    pub paint: Soup,
    /// Emissive cockpit glass and running lights.
    pub cockpit: Soup,
    /// Emissive engine nozzles.
    pub glow: Soup,
    /// Dark detail: intakes, vents, gun barrels, the extension port.
    pub dark: Soup,
    /// `engine_*` nodes: nozzle centre and radius. Exhaust points out of the
    /// tail (+Z).
    pub engines: Vec<(Vec3, f32)>,
    /// `muzzle_*` nodes: tips of the pilot's forward guns.
    pub muzzles: Vec<Vec3>,
    pub turrets: Vec<TurretMount>,
    /// The empty extension port, where carried gear will attach.
    pub port: Vec3,
    /// Carriers: the `deck` node, the centre of the landing surface, and
    /// its half size (x, z).
    pub deck: Option<(Vec3, Vec2)>,
}

impl Build {
    /// An engine nacelle ending at `nozzle` (the centre of its glowing
    /// back), `radius` wide and `len` long, with `sides` facets.
    pub fn nacelle(&mut self, nozzle: Vec3, radius: f32, len: f32, sides: usize) {
        let r = |z: f32, k: f32| (nozzle + Vec3::Z * z, radius * k, radius * k);
        self.hull.loft(
            &[r(-len, 0.55), r(-len + len * 0.2, 0.95), r(-len * 0.15, 1.0), r(-0.02, 0.9)],
            sides,
        );
        self.dark.loft(&[r(-len - 0.01, 0.0), r(-len + 0.01, 0.4)], sides);
        self.nozzle(nozzle, radius * 0.8, sides);
    }

    /// A glowing nozzle disc at the back of an engine.
    pub fn nozzle(&mut self, at: Vec3, radius: f32, sides: usize) {
        let r = |z: f32| (at + Vec3::Z * z, radius, radius);
        self.glow.loft(&[r(-0.03), r(radius * 0.25)], sides);
        self.engines.push((at + Vec3::Z * radius * 0.25, radius));
    }

    /// A rectangular nozzle (block engines): glow plate of half size
    /// `half` at `at`.
    pub fn nozzle_box(&mut self, at: Vec3, half: Vec2) {
        let d = half.min_element() * 0.3;
        self.glow.cuboid(at + Vec3::Z * d / 2.0, half.extend(d / 2.0 + 0.02));
        self.engines.push((at + Vec3::Z * d, half.min_element()));
    }

    /// A forward gun barrel ending at `tip`.
    pub fn gun(&mut self, tip: Vec3, len: f32, radius: f32) {
        let r = |z: f32, k: f32| (tip + Vec3::Z * z, radius * k, radius * k);
        self.dark.loft(&[r(0.0, 0.8), r(len * 0.15, 1.0), r(len, 1.0)], 5);
        self.hull.loft(&[r(len * 0.8, 1.7), r(len * 1.1, 1.7)], 6);
        self.muzzles.push(tip);
    }

    /// A rotary gun: three barrels round a hub.
    pub fn rotary(&mut self, tip: Vec3, len: f32, radius: f32) {
        for k in 0..3 {
            let a = TAU * k as f32 / 3.0 + 0.5;
            let off = Vec3::new(a.cos(), a.sin(), 0.0) * radius * 1.3;
            let r = |z: f32| (tip + off + Vec3::Z * z, radius * 0.6, radius * 0.6);
            self.dark.loft(&[r(0.0), r(len)], 4);
        }
        let hub = |z: f32, k: f32| (tip + Vec3::Z * z, radius * k, radius * k);
        self.hull.loft(&[hub(len * 0.7, 2.6), hub(len * 1.15, 2.6)], 6);
        self.muzzles.push(tip);
    }

    /// A missile on a pylon: body hanging `drop` below `at`.
    pub fn missile(&mut self, at: Vec3, len: f32, radius: f32, drop: f32) {
        let c = at - Vec3::Y * drop;
        let r = |z: f32, k: f32| (c + Vec3::Z * z, radius * k, radius * k);
        self.paint.loft(&[r(-len / 2.0, 0.0), r(-len * 0.35, 1.0), r(len / 2.0, 1.0)], 5);
        self.dark
            .cuboid(at - Vec3::Y * drop / 2.0, Vec3::new(radius * 0.25, drop / 2.0, len * 0.25));
    }

    /// A turret ring on the hull. The turret itself is a separate node
    /// (spawned by the client) so it can rotate.
    pub fn turret(&mut self, name: &str, at: Vec3, up: Vec3, radius: f32) {
        let up = up.normalize();
        let mut ring = Soup::default();
        ring.loft(&[(Vec3::ZERO, radius, radius), (Vec3::Z * radius * 0.3, radius, radius)], 8);
        let m = Mat4::from_rotation_translation(Quat::from_rotation_arc(Vec3::Z, up), at);
        self.dark.add(&ring, m);
        self.turrets.push(TurretMount {
            name: name.to_string(),
            position: at + up * radius * 0.3,
            up,
        });
    }

    /// The empty extension port: a dark recessed hatch on the hull with
    /// its outward face at `at`, facing `up`.
    pub fn port_at(&mut self, at: Vec3, up: Vec3, half: Vec2) {
        let up = up.normalize();
        let mut hatch = Soup::default();
        hatch.block(Vec3::new(0.0, 0.0, 0.0), Vec3::new(half.x, half.y, 0.03), 0.3);
        let m = Mat4::from_rotation_translation(Quat::from_rotation_arc(Vec3::Z, up), at);
        self.dark.add(&hatch, m);
        self.port = at;
    }

    /// Glass canopy: a lofted bubble along Z.
    pub fn canopy(&mut self, rings: &[(Vec3, f32, f32)], sides: usize) {
        self.cockpit.loft(rings, sides);
    }

    /// A small running light.
    pub fn light(&mut self, at: Vec3, size: f32) {
        self.cockpit.cuboid(at, Vec3::splat(size));
    }

    /// Run `f` for the left side and again mirrored for the right, so
    /// symmetric parts are written once (`s` is -1 then +1).
    pub fn sym(&mut self, mut f: impl FnMut(&mut Build, f32)) {
        f(self, -1.0);
        f(self, 1.0);
    }

    /// Every slot, for tests and measuring.
    pub fn slots(&self) -> [&Soup; 5] {
        [&self.hull, &self.paint, &self.cockpit, &self.glow, &self.dark]
    }

    pub fn tris(&self) -> usize {
        self.slots().iter().map(|s| s.tris()).sum()
    }
}

/// Left (x < 0) planform helpers: `p(x, z)` and `v(x, y, z)`.
pub fn p(x: f32, z: f32) -> Vec2 {
    Vec2::new(x, z)
}

pub fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// Mirror a planform to the other side.
pub fn flip(plan: [Vec2; 4]) -> [Vec2; 4] {
    plan.map(|q| Vec2::new(-q.x, q.y))
}
