//! The sonar sphere's miniature: a coarse, solid model of the area around
//! the ship, cut off at the sonar range.
//!
//! Each builder returns a mesh in metres relative to the scan origin, with
//! flat colours baked into the vertices like the main view (see `toon`).
//! `spheres` places the meshes in the sphere every frame, so they turn with
//! the heading and slide with the ship between scans.
//!
//! - [`ground_mesh`]: the real terrain on a polar grid around the ship, each
//!   spoke running out to where the ground leaves the range sphere, so the
//!   edge lies cleanly on the sphere.
//! - [`surface_mesh`]: water, map walls and ceiling where they cross the
//!   range sphere, see-through.
//! - [`tunnel_mesh`]: in a maze, the tunnel faces the sonar reached.

use bevy::asset::RenderAssetUsages;
use bevy::math::DVec3;
use bevy::mesh::PrimitiveTopology;
use bevy::prelude::*;
use phoenix_sim::flight_model::{Ground, MazeGeometry};
use phoenix_sim::protocol::MapDef;
use phoenix_sim::sonar::{Echo, Surface};

use crate::toon::{self, palette};

/// Spokes around the ship in the ground grid.
pub const SPOKES: usize = 40;
/// Rings along each spoke.
pub const RINGS: usize = 12;
/// Samples per spoke when finding where the ground is in range.
const SAMPLES: usize = 48;
/// Columns across each map wall.
const WALL_COLUMNS: usize = 16;
/// Tiles per maze face side.
const TUNNEL_TILES: usize = 4;

/// Collects flat-coloured triangles.
#[derive(Default)]
struct Tris {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    colours: Vec<[f32; 4]>,
}

impl Tris {
    /// Add triangle `p q r`, wound to face `facing` (or upward when `None`,
    /// for ground), in `colour` (linear), lit by the sun when `lit`.
    fn push(&mut self, [p, q, r]: [Vec3; 3], facing: Option<Vec3>, colour: LinearRgba, lit: bool) {
        let n = (q - p).cross(r - p);
        if n.length_squared() < 1e-6 {
            return;
        }
        let mut n = n.normalize();
        let want = facing.unwrap_or(Vec3::Y);
        let (q, r) = if n.dot(want) < 0.0 {
            n = -n;
            (r, q)
        } else {
            (q, r)
        };
        let k = if lit { toon::band(n, toon::sun()) } else { 1.0 };
        let c = [colour.red * k, colour.green * k, colour.blue * k, colour.alpha];
        for v in [p, q, r] {
            self.positions.push(v.to_array());
            self.normals.push(n.to_array());
            self.colours.push(c);
        }
    }

    fn quad(
        &mut self,
        [a, b, c, d]: [Vec3; 4],
        facing: Option<Vec3>,
        colour: LinearRgba,
        lit: bool,
    ) {
        self.push([a, b, c], facing, colour, lit);
        self.push([a, c, d], facing, colour, lit);
    }

    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colours)
    }
}

/// Darker towards the edge of the range, so depth reads in a small picture.
fn fade(colour: Color, distance: f64, range: f64) -> LinearRgba {
    let k = 1.0 - 0.35 * (distance / range).clamp(0.0, 1.0) as f32;
    let c = LinearRgba::from(colour);
    LinearRgba::new(c.red * k, c.green * k, c.blue * k, c.alpha)
}

/// The ground within `range` of `origin`, inside the map walls.
pub fn ground_mesh(ground: &dyn Ground, map: &MapDef, origin: DVec3, range: f64) -> Mesh {
    let water = map.water.map(|w| w.height).unwrap_or(f64::MIN);
    let amplitude = map.terrain.amplitude.max(1.0);
    // Each spoke's run of ground in range, as world points from the inside
    // out; `None` where the spoke never meets the ground in range.
    let spokes: Vec<Option<Vec<DVec3>>> = (0..SPOKES)
        .map(|i| {
            let angle = i as f64 / SPOKES as f64 * std::f64::consts::TAU;
            let dir = DVec3::new(angle.cos(), 0.0, angle.sin());
            let reach = range.min(to_wall(map, origin, dir));
            let (a, b) = in_range(ground, origin, dir, reach, range)?;
            Some(
                (0..=RINGS)
                    .map(|k| {
                        let t = a + (b - a) * k as f64 / RINGS as f64;
                        let (x, z) = (origin.x + dir.x * t, origin.z + dir.z * t);
                        DVec3::new(x, ground.height(x, z), z)
                    })
                    .collect(),
            )
        })
        .collect();

    let mut tris = Tris::default();
    let local = |p: DVec3| (p - origin).as_vec3();
    for i in 0..SPOKES {
        let (Some(s0), Some(s1)) = (&spokes[i], &spokes[(i + 1) % SPOKES]) else { continue };
        for k in 0..RINGS {
            let (a, b, c, d) = (s0[k], s1[k], s1[k + 1], s0[k + 1]);
            for tri in [[a, b, c], [a, c, d]] {
                let centre = (tri[0] + tri[1] + tri[2]) / 3.0;
                let pts = tri.map(local);
                let up = (pts[1] - pts[0]).cross(pts[2] - pts[0]).normalize_or_zero().y.abs();
                let base = crate::terrain::ground_colour(centre.y, up, water, amplitude);
                tris.push(pts, None, fade(base, centre.distance(origin), range), true);
            }
        }
    }
    tris.mesh()
}

/// Distance along the level `dir` from `origin` to the map wall.
fn to_wall(map: &MapDef, origin: DVec3, dir: DVec3) -> f64 {
    let axis = |p: f64, d: f64, half: f64| {
        if d > 1e-9 {
            (half - p) / d
        } else if d < -1e-9 {
            (-half - p) / d
        } else {
            f64::INFINITY
        }
    };
    axis(origin.x, dir.x, map.size[0] / 2.0).min(axis(origin.z, dir.z, map.size[2] / 2.0)).max(0.0)
}

/// The stretch `[a, b]` of horizontal distance along `dir`, up to `reach`,
/// where the ground lies within `range` of `origin`: from the first point in
/// range to the last one before it leaves again.
fn in_range(
    ground: &dyn Ground,
    origin: DVec3,
    dir: DVec3,
    reach: f64,
    range: f64,
) -> Option<(f64, f64)> {
    let inside = |t: f64| {
        let (x, z) = (origin.x + dir.x * t, origin.z + dir.z * t);
        let dy = ground.height(x, z) - origin.y;
        t * t + dy * dy <= range * range
    };
    let at = |i: usize| reach * i as f64 / SAMPLES as f64;
    let first = (0..=SAMPLES).find(|&i| inside(at(i)))?;
    let last = (first..=SAMPLES).take_while(|&i| inside(at(i))).last()?;
    // Narrow both ends down between samples.
    let edge = |mut lo: f64, mut hi: f64, lo_inside: bool| {
        for _ in 0..8 {
            let mid = (lo + hi) / 2.0;
            if inside(mid) == lo_inside {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        if lo_inside { lo } else { hi }
    };
    let a = if first == 0 { 0.0 } else { edge(at(first - 1), at(first), false) };
    let b = if last == SAMPLES { reach } else { edge(at(last), at(last + 1), true) };
    (b - a > 1e-3).then_some((a, b))
}

/// Water, map walls and ceiling where they cross the range sphere.
pub fn surface_mesh(ground: &dyn Ground, map: &MapDef, origin: DVec3, range: f64) -> Mesh {
    let mut tris = Tris::default();
    let [sx, sy, sz] = map.size;
    let local = |p: DVec3| (p - origin).as_vec3();

    // Level discs: the water surface and the ceiling.
    let mut discs = Vec::new();
    if let Some(w) = map.water {
        discs.push((w.height, palette::WATER.with_alpha(0.55), Vec3::Y));
    }
    if map.maze.is_none() {
        discs.push((sy, Color::srgba(1.0, 0.55, 0.3, 0.3), Vec3::NEG_Y));
    }
    for (height, colour, facing) in discs {
        let dy = height - origin.y;
        if dy.abs() >= range {
            continue;
        }
        let radius = (range * range - dy * dy).sqrt();
        let centre = DVec3::new(origin.x, height, origin.z);
        // A polar grid, so cells with the ground above them (dry land, for
        // water) can be left out.
        let at = |i: usize, k: usize| {
            let angle = i as f64 / SPOKES as f64 * std::f64::consts::TAU;
            let dir = DVec3::new(angle.cos(), 0.0, angle.sin());
            centre + dir * (radius.min(to_wall(map, centre, dir)) * k as f64 / RINGS as f64)
        };
        let c = LinearRgba::from(colour);
        for i in 0..SPOKES {
            for k in 0..RINGS {
                let quad = [at(i, k), at(i + 1, k), at(i + 1, k + 1), at(i, k + 1)];
                let mid = quad.iter().sum::<DVec3>() / 4.0;
                if ground.height(mid.x, mid.z) >= height {
                    continue;
                }
                tris.quad(quad.map(local), Some(facing), c, false);
            }
        }
    }

    // Map walls, from the ground up to the ceiling.
    if map.maze.is_none() {
        let colour = LinearRgba::from(Color::srgba(1.0, 0.45, 0.25, 0.35));
        // (axis across the wall, its coordinate, axis along it, half length)
        let walls = [
            (0, sx / 2.0, 2, sz / 2.0),
            (0, -sx / 2.0, 2, sz / 2.0),
            (2, sz / 2.0, 0, sx / 2.0),
            (2, -sz / 2.0, 0, sx / 2.0),
        ];
        for (across, at, along, half) in walls {
            let d = (at - origin[across]).abs();
            if d >= range {
                continue;
            }
            let radius = (range * range - d * d).sqrt();
            let from = (origin[along] - radius).max(-half);
            let to = (origin[along] + radius).min(half);
            let column = |u: f64| {
                let mut p = DVec3::ZERO;
                p[across] = at;
                p[along] = u;
                let off = u - origin[along];
                let h = (radius * radius - off * off).max(0.0).sqrt();
                let bottom = (origin.y - h).max(ground.height(p.x, p.z));
                let top = (origin.y + h).min(sy);
                (bottom < top).then(|| {
                    (local(DVec3::new(p.x, bottom, p.z)), local(DVec3::new(p.x, top, p.z)))
                })
            };
            let mut facing = Vec3::ZERO;
            facing[across] = -(at.signum() as f32);
            for i in 0..WALL_COLUMNS {
                let u0 = from + (to - from) * i as f64 / WALL_COLUMNS as f64;
                let u1 = from + (to - from) * (i + 1) as f64 / WALL_COLUMNS as f64;
                let (Some((b0, t0)), Some((b1, t1))) = (column(u0), column(u1)) else { continue };
                tris.quad([b0, b1, t1, t0], Some(facing), colour, false);
            }
        }
    }
    tris.mesh()
}

/// In a maze, every rock face an echo landed on, split into tiles with the
/// ones beyond the range left out. Faces point into the open cell, so from
/// outside the sphere the walls nearest the camera are culled and the tunnel
/// is seen from inside.
pub fn tunnel_mesh(maze: &MazeGeometry, echoes: &[Echo], origin: DVec3, range: f64) -> Mesh {
    let s = maze.maze.cell_size;
    let mut faces: Vec<([i64; 3], usize, bool)> = Vec::new();
    for echo in echoes.iter().filter(|e| e.surface != Surface::Water) {
        let n = echo.normal;
        let Some(axis) = (0..3).find(|&i| n[i].abs() > 0.99) else { continue };
        // The rock cell just behind the echo owns the face.
        let face = (maze.cell(echo.position - n * 0.05), axis, n[axis] > 0.0);
        if !faces.contains(&face) {
            faces.push(face);
        }
    }
    let mut tris = Tris::default();
    for (cell, axis, positive) in faces {
        let min = maze.origin + DVec3::new(cell[0] as f64, cell[1] as f64, cell[2] as f64) * s;
        let mut normal = DVec3::ZERO;
        normal[axis] = if positive { 1.0 } else { -1.0 };
        let mut base = min;
        if positive {
            base[axis] += s;
        }
        // Out of the open cell into the rock, and the open cell's layer.
        let into_rock = (-normal).as_i64vec3().to_array();
        let layer = cell[1] - into_rock[1];
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let tile = s / TUNNEL_TILES as f64;
        let (mut du, mut dv) = (DVec3::ZERO, DVec3::ZERO);
        du[u] = tile;
        dv[v] = tile;
        for i in 0..TUNNEL_TILES {
            for j in 0..TUNNEL_TILES {
                let p0 = base + du * i as f64 + dv * j as f64;
                let centre = p0 + (du + dv) / 2.0;
                let distance = centre.distance(origin);
                if distance > range {
                    continue;
                }
                let [r, g, b, _] = crate::maze::face_colour(into_rock, layer, (i + j) % 2 == 0);
                // `face_colour` gives linear values.
                let base_colour = Color::LinearRgba(LinearRgba::new(r, g, b, 1.0));
                let corners = [p0, p0 + du, p0 + du + dv, p0 + dv].map(|p| (p - origin).as_vec3());
                tris.quad(
                    corners,
                    Some(normal.as_vec3()),
                    fade(base_colour, distance, range),
                    false,
                );
            }
        }
    }
    tris.mesh()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::mesh::VertexAttributeValues;
    use phoenix_sim::flight_model::FlatGround;
    use phoenix_sim::protocol::{EdgeBehaviour, Maze, TerrainParams, Water};

    fn map() -> MapDef {
        MapDef {
            size: [2000.0, 600.0, 2000.0],
            edge: EdgeBehaviour::Wall,
            gravity: 1.0,
            water: None,
            terrain: TerrainParams { seed: 0, cell_size: 8.0, amplitude: 0.0, feature_size: 100.0 },
            maze: None,
        }
    }

    fn positions(mesh: &Mesh) -> Vec<Vec3> {
        match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
            Some(VertexAttributeValues::Float32x3(p)) => p.iter().map(|&v| Vec3::from(v)).collect(),
            _ => Vec::new(),
        }
    }

    #[test]
    fn ground_fills_the_disc_where_the_range_meets_it() {
        // 60 m up with a 100 m range: the ground is a disc of radius 80 m.
        let m = ground_mesh(&FlatGround(0.0), &map(), DVec3::new(0.0, 60.0, 0.0), 100.0);
        let p = positions(&m);
        assert_eq!(
            p.len(),
            SPOKES * RINGS * 2 * 3 - SPOKES * 3,
            "one triangle per spoke at the centre"
        );
        for v in &p {
            assert!((v.y + 60.0).abs() < 1e-3, "on the ground: {v}");
            assert!(v.length() <= 100.0 + 0.5, "within range: {v}");
        }
        let widest = p.iter().map(|v| v.xz().length()).fold(0.0, f32::max);
        assert!((widest - 80.0).abs() < 0.5, "reaches the edge of the range: {widest}");
    }

    #[test]
    fn no_ground_when_it_is_out_of_range() {
        let m = ground_mesh(&FlatGround(0.0), &map(), DVec3::new(0.0, 150.0, 0.0), 100.0);
        assert!(positions(&m).is_empty());
    }

    #[test]
    fn ground_stops_at_the_map_wall() {
        let m = ground_mesh(&FlatGround(0.0), &map(), DVec3::new(980.0, 10.0, 0.0), 100.0);
        assert!(positions(&m).iter().all(|v| v.x <= 20.0 + 1e-3));
    }

    #[test]
    fn surfaces_show_water_and_a_nearby_wall() {
        let mut m = map();
        m.water = Some(Water { height: 20.0, acidity: 0.0, transparency: 1.0 });
        let origin = DVec3::new(950.0, 50.0, 0.0);
        let p = positions(&surface_mesh(&FlatGround(0.0), &m, origin, 100.0));
        assert!(p.iter().any(|v| (v.y + 30.0).abs() < 1e-3), "water 30 m below");
        assert!(p.iter().any(|v| (v.x - 50.0).abs() < 1e-3), "wall 50 m east");
        // The ceiling (550 m up) is out of range, and so is nothing else.
        assert!(p.iter().all(|v| v.length() <= 100.0 + 1e-2), "{p:?}");
    }

    #[test]
    fn no_water_under_dry_land() {
        let mut m = map();
        m.water = Some(Water { height: 20.0, acidity: 0.0, transparency: 1.0 });
        let origin = DVec3::new(0.0, 50.0, 0.0);
        let p = positions(&surface_mesh(&FlatGround(30.0), &m, origin, 100.0));
        assert!(p.iter().all(|v| (v.y + 30.0).abs() > 1e-3), "water hidden under the ground");
    }

    #[test]
    fn tunnel_faces_point_into_the_room() {
        use phoenix_sim::sonar;
        let rock = || vec!["###".to_string(), "###".into(), "###".into()];
        let mut m = map();
        m.size = [120.0, 120.0, 120.0];
        m.maze = Some(Maze {
            cell_size: 40.0,
            layers: vec![rock(), vec!["###".into(), "#.#".into(), "###".into()], rock()],
        });
        let maze = MazeGeometry::of(&m).expect("maze");
        let origin = DVec3::new(0.0, 60.0, 0.0);
        let scan = sonar::scan(&m, &FlatGround(-1000.0), origin, 120.0, []);
        let mesh = tunnel_mesh(&maze, &scan.echoes, origin, 120.0);
        let p = positions(&mesh);
        // All six faces of the room, every tile in range.
        assert_eq!(p.len(), 6 * TUNNEL_TILES * TUNNEL_TILES * 6);
        let Some(VertexAttributeValues::Float32x3(n)) = mesh.attribute(Mesh::ATTRIBUTE_NORMAL)
        else {
            panic!("normals")
        };
        for (v, n) in p.iter().zip(n) {
            assert!(Vec3::from(*n).dot(-*v) > 0.0, "{v} faces the centre");
        }
    }
}
