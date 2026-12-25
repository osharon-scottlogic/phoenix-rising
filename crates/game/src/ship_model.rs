//! Procedural low-poly ship models.
//!
//! Stand-in until each ship gets its own `.glb` (SHIPS.md section 8). The
//! meshes follow the same conventions: 1 unit = 1 m, +Y up, nose along -Z,
//! origin near the centre of mass, flat-shaded, one mesh per material slot.

use bevy::asset::RenderAssetUsages;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;

/// A ship's meshes, split by material slot.
pub struct ShipModel {
    /// Bare hull: body and engine pods.
    pub hull: Mesh,
    /// The `paint` slot, tinted per player.
    pub paint: Mesh,
    /// Emissive cockpit and wingtip lights.
    pub cockpit: Mesh,
    /// Emissive engine nozzles and tail light.
    pub glow: Mesh,
    /// Where exhaust flames attach, pointing out of the tail (+Z).
    pub exhausts: Vec<Vec3>,
}

/// Flat-shaded triangle soup. Each triangle is wound to face away from a
/// reference point inside its (convex) part, so normals always point out.
#[derive(Default)]
struct Soup(Vec<[f32; 3]>);

impl Soup {
    fn tri(&mut self, a: Vec3, b: Vec3, c: Vec3, inside: Vec3) {
        let n = (b - a).cross(c - a);
        let out = (a + b + c) / 3.0 - inside;
        if n.dot(out) >= 0.0 {
            self.0.extend([a.to_array(), b.to_array(), c.to_array()]);
        } else {
            self.0.extend([a.to_array(), c.to_array(), b.to_array()]);
        }
    }

    fn quad(&mut self, a: Vec3, b: Vec3, c: Vec3, d: Vec3, inside: Vec3) {
        self.tri(a, b, c, inside);
        self.tri(a, c, d, inside);
    }

    /// Loft a tube through cross-sections. Each ring is `(centre, half
    /// width, half height)` on the XY plane; `sides` points per ring.
    /// A zero-size ring closes the tube to a point.
    fn loft(&mut self, rings: &[(Vec3, f32, f32)], sides: usize) {
        let ring = |&(c, w, h): &(Vec3, f32, f32)| -> Vec<Vec3> {
            (0..sides)
                .map(|i| {
                    let a = std::f32::consts::TAU * (i as f32 + 0.5) / sides as f32;
                    c + Vec3::new(a.cos() * w, a.sin() * h, 0.0)
                })
                .collect()
        };
        let pts: Vec<Vec<Vec3>> = rings.iter().map(ring).collect();
        for (k, pair) in pts.windows(2).enumerate() {
            let inside = (rings[k].0 + rings[k + 1].0) / 2.0;
            for i in 0..sides {
                let j = (i + 1) % sides;
                let (a, b, c, d) = (pair[0][i], pair[0][j], pair[1][j], pair[1][i]);
                if a.distance(b) < 1e-5 {
                    self.tri(a, c, d, inside);
                } else if c.distance(d) < 1e-5 {
                    self.tri(a, b, c, inside);
                } else {
                    self.quad(a, b, c, d, inside);
                }
            }
        }
        // Cap open ends with a fan from the first point.
        for (r, p, next) in [
            (0, &pts[0], rings[1].0),
            (rings.len() - 1, &pts[pts.len() - 1], rings[rings.len() - 2].0),
        ] {
            let (c, w, h) = rings[r];
            if w < 1e-5 && h < 1e-5 {
                continue;
            }
            let inside = c.lerp(next, 0.5);
            for i in 1..sides - 1 {
                self.tri(p[0], p[i], p[i + 1], inside);
            }
        }
    }

    /// A thin wing slab from its planform `[root_front, tip_front, tip_back,
    /// root_back]` (x, z), with thickness and dihedral (radians), the root
    /// at height `y`.
    fn wing(&mut self, plan: [Vec2; 4], y: f32, thickness: f32, dihedral: f32) {
        let root_x = plan[0].x.abs();
        let lift = |p: Vec2| y + (p.x.abs() - root_x) * dihedral.tan();
        let top: Vec<Vec3> =
            plan.iter().map(|&p| Vec3::new(p.x, lift(p) + thickness / 2.0, p.y)).collect();
        let bot: Vec<Vec3> =
            plan.iter().map(|&p| Vec3::new(p.x, lift(p) - thickness / 2.0, p.y)).collect();
        let inside = top.iter().chain(&bot).copied().sum::<Vec3>() / 8.0;
        self.quad(top[0], top[1], top[2], top[3], inside);
        self.quad(bot[0], bot[1], bot[2], bot[3], inside);
        for i in 0..4 {
            let j = (i + 1) % 4;
            self.quad(top[i], top[j], bot[j], bot[i], inside);
        }
    }

    /// An axis-aligned box.
    fn cuboid(&mut self, centre: Vec3, half: Vec3) {
        let ring = |z: f32| {
            (
                centre + Vec3::Z * z,
                half.x * std::f32::consts::SQRT_2,
                half.y * std::f32::consts::SQRT_2,
            )
        };
        self.loft(&[ring(-half.z), ring(half.z)], 4);
    }

    fn mesh(self) -> Mesh {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.0);
        mesh.compute_flat_normals();
        mesh
    }
}

/// Mirror a left-side planform (negative x) to the right.
fn mirror(plan: [Vec2; 4]) -> [Vec2; 4] {
    plan.map(|p| Vec2::new(-p.x, p.y))
}

/// The Pixie "Dragonfly": bubble cockpit, slim body, two pairs of thin wings,
/// twin engine pods and a long tail boom. About 8 m long.
pub fn dragonfly() -> ShipModel {
    let mut hull = Soup::default();
    let mut paint = Soup::default();
    let mut cockpit = Soup::default();
    let mut glow = Soup::default();

    // Bubble cockpit: a low-poly ball at the nose.
    let bubble = |z: f32, r: f32| (Vec3::new(0.0, 0.12, z), r, r * 0.9);
    cockpit.loft(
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

    // Body: tapers from behind the cockpit to the boom.
    let body = |z: f32, w: f32, h: f32| (Vec3::new(0.0, 0.0, z), w, h);
    hull.loft(
        &[
            body(-2.7, 0.32, 0.36),
            body(-2.2, 0.42, 0.42),
            body(-0.6, 0.36, 0.36),
            body(0.4, 0.2, 0.24),
        ],
        6,
    );

    // Tail boom, in paint, ending in a tail light.
    let boom = |z: f32, r: f32| (Vec3::new(0.0, 0.04, z), r, r);
    paint.loft(&[boom(0.3, 0.14), boom(2.0, 0.1), boom(3.75, 0.06)], 6);
    glow.cuboid(Vec3::new(0.0, 0.04, 3.85), Vec3::new(0.08, 0.08, 0.1));

    // Front wings: long and slim, swept back.
    let front = [
        Vec2::new(-0.35, -1.9),
        Vec2::new(-4.2, -2.75),
        Vec2::new(-4.45, -2.35),
        Vec2::new(-0.35, -1.2),
    ];
    // Rear wings: shorter, nearly straight.
    let rear =
        [Vec2::new(-0.3, -0.7), Vec2::new(-3.4, -0.1), Vec2::new(-3.5, 0.3), Vec2::new(-0.3, -0.2)];
    for plan in [front, mirror(front)] {
        paint.wing(plan, 0.12, 0.08, 0.14);
    }
    for plan in [rear, mirror(rear)] {
        paint.wing(plan, 0.06, 0.07, 0.08);
    }
    // Wingtip lights.
    let front_tip = 0.12 + (4.3 - 0.35) * 0.14_f32.tan();
    let rear_tip = 0.06 + (3.45 - 0.3) * 0.08_f32.tan();
    for side in [-1.0, 1.0] {
        cockpit.cuboid(Vec3::new(side * 4.36, front_tip, -2.55), Vec3::new(0.1, 0.06, 0.18));
        cockpit.cuboid(Vec3::new(side * 3.47, rear_tip, 0.1), Vec3::new(0.08, 0.05, 0.16));
    }

    // Twin engine pods under the wing roots, with glowing nozzles.
    let mut exhausts = Vec::new();
    for side in [-1.0, 1.0] {
        let x = side * 0.62;
        let pod = |z: f32, r: f32| (Vec3::new(x, -0.18, z), r, r);
        hull.loft(&[pod(-1.0, 0.1), pod(-0.8, 0.2), pod(0.3, 0.2), pod(0.45, 0.17)], 6);
        glow.loft(&[pod(0.45, 0.15), pod(0.55, 0.15)], 6);
        exhausts.push(Vec3::new(x, -0.18, 0.55));
    }

    ShipModel {
        hull: hull.mesh(),
        paint: paint.mesh(),
        cockpit: cockpit.mesh(),
        glow: glow.mesh(),
        exhausts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;

    fn positions(mesh: &Mesh) -> &[[f32; 3]] {
        match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
            Some(VertexAttributeValues::Float32x3(p)) => p,
            _ => panic!("no positions"),
        }
    }

    fn all(model: &ShipModel) -> Vec<Vec3> {
        [&model.hull, &model.paint, &model.cockpit, &model.glow]
            .into_iter()
            .flat_map(|m| positions(m).iter().map(|&p| Vec3::from(p)))
            .collect()
    }

    #[test]
    fn dragonfly_is_about_eight_metres_nose_forward() {
        let pts = all(&dragonfly());
        let min = pts.iter().copied().reduce(Vec3::min).unwrap();
        let max = pts.iter().copied().reduce(Vec3::max).unwrap();
        let length = max.z - min.z;
        assert!((7.5..8.5).contains(&length), "length {length}");
        // Cockpit bubble is the nose, along -Z.
        assert!(min.z < -3.8 && max.z < 4.1);
        // Symmetric about the centre line.
        assert!((min.x + max.x).abs() < 1e-3);
    }

    #[test]
    fn dragonfly_fits_triangle_budget() {
        let tris = all(&dragonfly()).len() / 3;
        assert!(tris <= 1500, "{tris} triangles");
    }

    #[test]
    fn normals_face_outwards() {
        // A box's normals should all point away from its centre.
        let mut s = Soup::default();
        s.cuboid(Vec3::ZERO, Vec3::splat(1.0));
        let mesh = s.mesh();
        let Some(VertexAttributeValues::Float32x3(normals)) =
            mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
        else {
            panic!("no normals")
        };
        for (p, n) in positions(&mesh).iter().zip(normals) {
            assert!(Vec3::from(*p).dot(Vec3::from(*n)) > 0.0);
        }
        assert_eq!(positions(&mesh).len(), 12 * 3);
    }
}
