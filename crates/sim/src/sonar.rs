//! The sonar: what a ship senses around itself.
//!
//! The rule (`GAME_MECHANICS.md` section 11): a ship's sonar reaches
//! [`RANGE_IN_LENGTHS`] times the ship's length. It picks up other ships and
//! projectiles inside that range, and echoes from the ground, the map walls,
//! the ceiling and the water surface. It cannot see through anything solid:
//! a contact behind a ridge or past a wall is not reported.
//!
//! [`scan`] is a pure function of the map, the ground and the positions it is
//! given, so the server and the client's instrument use the same rule.

use glam::DVec3;
use phoenix_flight_model::{Ground, MazeGeometry, Tuning};
use phoenix_protocol::MapDef;

/// Sonar range as a multiple of the ship's length.
pub const RANGE_IN_LENGTHS: f64 = 10.0;

/// Number of rays cast for surface echoes, spread evenly over the sphere.
pub const RAYS: usize = 320;

/// Shortest ray-march step, metres, taken near the ground. Smaller than a
/// terrain cell, so ridges are not skipped.
const STEP: f64 = 2.0;

/// Longest ray-march step, metres, taken high above the ground.
const MAX_STEP: f64 = 16.0;

/// How far a ship of this hull can sense, metres.
pub fn range(tuning: &Tuning) -> f64 {
    tuning.length * RANGE_IN_LENGTHS
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContactKind {
    Ship,
    /// Bullets and other projectiles, once weapons exist
    /// (`GAME_MECHANICS.md` build step 2).
    Projectile,
}

/// Something that might show up on sonar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SonarObject {
    pub kind: ContactKind,
    pub id: u32,
    pub position: DVec3,
}

/// What an echo bounced off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    Ground,
    Wall,
    Ceiling,
    /// Seen, but does not block: sonar carries on below the surface.
    Water,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Echo {
    pub surface: Surface,
    /// Which ray found it, so neighbouring echoes can be joined into a surface
    /// (see [`ray_neighbours`]).
    pub ray: usize,
    /// World position of the echo.
    pub position: DVec3,
    /// Unit normal of the surface at the echo, pointing out of it. Echoes
    /// are only joined to neighbours on the same face, so tunnel walls, floors
    /// and corners stay crisp.
    pub normal: DVec3,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SonarScan {
    /// Objects in range and in line of sight.
    pub contacts: Vec<SonarObject>,
    pub echoes: Vec<Echo>,
}

/// Scan around `origin` out to `range` metres.
pub fn scan(
    map: &MapDef,
    ground: &dyn Ground,
    origin: DVec3,
    range: f64,
    objects: impl IntoIterator<Item = SonarObject>,
) -> SonarScan {
    let contacts = objects
        .into_iter()
        .filter(|o| {
            o.position.distance(origin) <= range && line_of_sight(map, ground, origin, o.position)
        })
        .collect();
    let mut echoes = Vec::new();
    for (ray, dir) in sphere_directions(RAYS).enumerate() {
        cast(map, ground, origin, ray, dir, range, &mut echoes);
    }
    SonarScan { contacts, echoes }
}

/// True when nothing solid lies between `a` and `b`.
pub fn line_of_sight(map: &MapDef, ground: &dyn Ground, a: DVec3, b: DVec3) -> bool {
    let d = b - a;
    let len = d.length();
    // Skip the last metre: a ship resting on a slope must not hide itself.
    let steps = ((len - 1.0) / STEP).floor().max(0.0) as usize;
    (1..=steps).all(|i| solid(map, ground, a + d * (i as f64 * STEP / len)).is_none())
}

/// What is solid at `p`, if anything.
fn solid(map: &MapDef, ground: &dyn Ground, p: DVec3) -> Option<Surface> {
    if p.x.abs() > map.size[0] / 2.0 || p.z.abs() > map.size[2] / 2.0 {
        Some(Surface::Wall)
    } else if p.y > map.size[1] {
        Some(Surface::Ceiling)
    } else if p.y < ground.height(p.x, p.z) {
        Some(Surface::Ground)
    } else if MazeGeometry::of(map).is_some_and(|m| m.is_rock(p)) {
        Some(Surface::Wall)
    } else {
        None
    }
}

/// March one ray; push the water surface (if crossed) and the first solid
/// surface it meets.
fn cast(
    map: &MapDef,
    ground: &dyn Ground,
    origin: DVec3,
    ray: usize,
    dir: DVec3,
    range: f64,
    echoes: &mut Vec<Echo>,
) {
    let water = map.water.map(|w| w.height);
    let mut prev = 0.0;
    let mut t = 0.0;
    while t < range {
        // Step by half the height above the ground, so open sky is crossed in
        // a few long steps and only slopes steeper than about 60 degrees could
        // be skipped.
        let p = origin + dir * t;
        let clearance = p.y - ground.height(p.x, p.z);
        // Tunnel walls can be anywhere, so a maze is marched in short steps.
        let max_step = if map.maze.is_some() { STEP * 2.0 } else { MAX_STEP };
        t = (t + (clearance * 0.5).clamp(STEP, max_step)).min(range);
        let p = origin + dir * t;
        if let Some(h) = water {
            let y0 = origin.y + dir.y * prev;
            if (y0 - h) * (p.y - h) < 0.0 {
                let tw = (h - origin.y) / dir.y;
                echoes.push(Echo {
                    surface: Surface::Water,
                    ray,
                    position: origin + dir * tw,
                    normal: DVec3::Y,
                });
            }
        }
        if let Some(surface) = solid(map, ground, p) {
            // Narrow down where the ray went in.
            let (mut lo, mut hi) = (prev, t);
            for _ in 0..8 {
                let mid = (lo + hi) / 2.0;
                if solid(map, ground, origin + dir * mid).is_some() {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            let (outside, inside) = (origin + dir * lo, origin + dir * hi);
            let normal = surface_normal(map, ground, surface, outside, inside, dir);
            echoes.push(Echo { surface, ray, position: outside, normal });
            return;
        }
        prev = t;
    }
}

/// The normal of the face a ray entered between `outside` and `inside` (a
/// few millimetres apart after bisection).
fn surface_normal(
    map: &MapDef,
    ground: &dyn Ground,
    surface: Surface,
    outside: DVec3,
    inside: DVec3,
    dir: DVec3,
) -> DVec3 {
    let axis_normal = |axis: usize| {
        let mut n = DVec3::ZERO;
        n[axis] = -dir[axis].signum();
        n
    };
    match surface {
        Surface::Ground => ground.normal(outside.x, outside.z),
        Surface::Ceiling => DVec3::NEG_Y,
        Surface::Water => DVec3::Y,
        Surface::Wall => {
            if inside.x.abs() > map.size[0] / 2.0 {
                axis_normal(0)
            } else if inside.z.abs() > map.size[2] / 2.0 {
                axis_normal(2)
            } else if let Some(maze) = MazeGeometry::of(map) {
                // The axis on which the ray changed cell is the face it hit;
                // at an exact edge, take the axis it was moving along most.
                let (a, b) = (maze.cell(outside), maze.cell(inside));
                (0..3)
                    .filter(|&i| a[i] != b[i])
                    .max_by(|&i, &j| dir[i].abs().total_cmp(&dir[j].abs()))
                    .map(axis_normal)
                    .unwrap_or(-dir)
            } else {
                -dir
            }
        }
    }
}

/// For each ray, the higher-numbered rays next to it on the sphere. Joining
/// each echo to the echoes of these rays draws the surfaces as a wire mesh,
/// with every edge listed once.
pub fn ray_neighbours() -> Vec<Vec<usize>> {
    let dirs: Vec<DVec3> = sphere_directions(RAYS).collect();
    // Mean spacing between rays, as an angle's chord; neighbours sit within
    // about 1.6 spacings on a Fibonacci lattice.
    let spacing = (4.0 * std::f64::consts::PI / RAYS as f64).sqrt();
    dirs.iter()
        .enumerate()
        .map(|(i, a)| (i + 1..RAYS).filter(|&j| a.distance(dirs[j]) < spacing * 1.6).collect())
        .collect()
}

/// `n` unit vectors spread evenly over the sphere (Fibonacci lattice).
fn sphere_directions(n: usize) -> impl Iterator<Item = DVec3> {
    let golden = std::f64::consts::PI * (3.0 - 5f64.sqrt());
    (0..n).map(move |i| {
        let y = 1.0 - 2.0 * (i as f64 + 0.5) / n as f64;
        let r = (1.0 - y * y).sqrt();
        let a = golden * i as f64;
        DVec3::new(r * a.cos(), y, r * a.sin())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use phoenix_flight_model::FlatGround;
    use phoenix_protocol::{EdgeBehaviour, TerrainParams, Water};

    fn map(water: Option<Water>) -> MapDef {
        MapDef {
            size: [2000.0, 600.0, 2000.0],
            edge: EdgeBehaviour::Wall,
            gravity: 1.0,
            water,
            terrain: TerrainParams { seed: 0, cell_size: 8.0, amplitude: 0.0, feature_size: 100.0 },
            maze: None,
        }
    }

    /// Flat ground at 0 with a 100 m high wall-like ridge across x = 50..60.
    struct Ridge;
    impl Ground for Ridge {
        fn height(&self, x: f64, _z: f64) -> f64 {
            if (50.0..60.0).contains(&x) { 100.0 } else { 0.0 }
        }
        fn normal(&self, _x: f64, _z: f64) -> DVec3 {
            DVec3::Y
        }
    }

    fn ship(id: u32, x: f64, y: f64, z: f64) -> SonarObject {
        SonarObject { kind: ContactKind::Ship, id, position: DVec3::new(x, y, z) }
    }

    #[test]
    fn range_is_ten_ship_lengths() {
        let t = Tuning::default();
        assert_eq!(range(&t), t.length * 10.0);
    }

    #[test]
    fn sees_ships_in_range_only() {
        let m = map(None);
        let me = DVec3::new(0.0, 50.0, 0.0);
        let s = scan(
            &m,
            &FlatGround(0.0),
            me,
            120.0,
            [ship(2, 0.0, 50.0, -100.0), ship(3, 0.0, 50.0, -130.0)],
        );
        let ids: Vec<u32> = s.contacts.iter().map(|c| c.id).collect();
        assert_eq!(ids, vec![2]);
    }

    #[test]
    fn cannot_see_past_a_ridge() {
        let m = map(None);
        let me = DVec3::new(0.0, 20.0, 0.0);
        let s = scan(&m, &Ridge, me, 120.0, [ship(2, 100.0, 20.0, 0.0), ship(3, 40.0, 20.0, 0.0)]);
        let ids: Vec<u32> = s.contacts.iter().map(|c| c.id).collect();
        assert_eq!(ids, vec![3], "the ship behind the ridge is hidden");
        // The ridge itself echoes at its near face.
        assert!(
            s.echoes
                .iter()
                .any(|e| e.surface == Surface::Ground && (e.position.x - 50.0).abs() < 0.5)
        );
        // ...and nothing echoes from beyond it.
        assert!(s.echoes.iter().all(|e| e.position.x < 50.5));
    }

    #[test]
    fn cannot_see_past_the_map_wall() {
        let m = map(None);
        let me = DVec3::new(950.0, 300.0, 0.0);
        let s = scan(&m, &FlatGround(0.0), me, 120.0, []);
        let walls: Vec<_> = s.echoes.iter().filter(|e| e.surface == Surface::Wall).collect();
        assert!(!walls.is_empty());
        assert!(walls.iter().all(|e| (e.position.x - 1000.0).abs() < 0.5));
        assert!(s.echoes.iter().all(|e| e.position.x <= 1000.0));
    }

    #[test]
    fn ground_echoes_lie_on_the_ground_within_range() {
        let m = map(None);
        let me = DVec3::new(0.0, 30.0, 0.0);
        let s = scan(&m, &FlatGround(0.0), me, 120.0, []);
        let ground: Vec<_> = s.echoes.iter().filter(|e| e.surface == Surface::Ground).collect();
        // Roughly the share of rays pointing far enough down to reach.
        assert!(ground.len() > RAYS / 3, "{} ground echoes", ground.len());
        for e in ground {
            assert!(e.position.y.abs() < 0.1);
            assert!(e.position.distance(me) <= 120.0 + 1e-9);
        }
    }

    #[test]
    fn echoes_carry_the_normal_of_the_face_they_hit() {
        let m = map(None);
        let s = scan(&m, &FlatGround(0.0), DVec3::new(950.0, 50.0, 0.0), 120.0, []);
        for e in &s.echoes {
            let want = match e.surface {
                Surface::Ground => DVec3::Y,
                Surface::Wall => DVec3::NEG_X,
                other => panic!("unexpected {other:?}"),
            };
            assert!(e.normal.abs_diff_eq(want, 1e-9), "{e:?}");
        }
    }

    #[test]
    fn maze_echoes_know_which_tunnel_face_they_hit() {
        use phoenix_protocol::Maze;
        // One open 40 m cell in the middle of a 3 x 3 x 3 block of rock.
        let rock = || vec!["###".to_string(), "###".into(), "###".into()];
        let mut m = map(None);
        m.size = [120.0, 120.0, 120.0];
        m.maze = Some(Maze {
            cell_size: 40.0,
            layers: vec![rock(), vec!["###".into(), "#.#".into(), "###".into()], rock()],
        });
        let s = scan(&m, &FlatGround(-1000.0), DVec3::new(0.0, 60.0, 0.0), 120.0, []);
        assert_eq!(s.echoes.len(), RAYS, "every ray hits the room");
        for e in &s.echoes {
            // The normal points back into the room, along one axis, and the
            // echo lies on that face (20 m from the centre).
            let to_centre = DVec3::new(0.0, 60.0, 0.0) - e.position;
            assert!(e.normal.dot(to_centre) > 0.0, "{e:?}");
            assert!((e.normal.abs().max_element() - 1.0).abs() < 1e-9, "{e:?}");
            assert!((e.normal.dot(to_centre) - 20.0).abs() < 0.1, "{e:?}");
        }
    }

    #[test]
    fn every_ray_has_a_few_neighbours() {
        let n = ray_neighbours();
        let mut degree = vec![0; RAYS];
        for (i, list) in n.iter().enumerate() {
            for &j in list {
                assert!(j > i);
                degree[i] += 1;
                degree[j] += 1;
            }
        }
        assert!(degree.iter().all(|&d| (4..=10).contains(&d)), "{degree:?}");
    }

    #[test]
    fn water_surface_echoes_but_does_not_block() {
        let water = Water { height: 10.0, acidity: 0.0, transparency: 1.0 };
        let m = map(Some(water));
        let me = DVec3::new(0.0, 30.0, 0.0);
        let s = scan(&m, &FlatGround(0.0), me, 120.0, [ship(2, 0.0, 5.0, -20.0)]);
        assert_eq!(s.contacts.len(), 1, "a submerged ship is still seen");
        assert!(s.echoes.iter().any(|e| e.surface == Surface::Water));
        assert!(s.echoes.iter().any(|e| e.surface == Surface::Ground));
    }
}
