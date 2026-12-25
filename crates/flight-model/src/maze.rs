//! A map's [`Maze`] as solid geometry: which points are rock, and where a
//! ship's collision sphere touches it. Pure functions of the map data, used by
//! [`crate::step`] for collisions and by the sonar for line of sight.

use glam::DVec3;
use phoenix_protocol::{MapDef, Maze};

/// A maze placed in its map: the grid fills the map, with its west, bottom,
/// north corner at `(-size_x / 2, 0, -size_z / 2)`.
#[derive(Debug, Clone, Copy)]
pub struct MazeGeometry<'a> {
    pub maze: &'a Maze,
    /// World position of the corner of cell (0, 0, 0).
    pub origin: DVec3,
}

impl<'a> MazeGeometry<'a> {
    /// The map's maze, if it has one.
    pub fn of(map: &'a MapDef) -> Option<MazeGeometry<'a>> {
        let maze = map.maze.as_ref()?;
        Some(MazeGeometry { maze, origin: DVec3::new(-map.size[0] / 2.0, 0.0, -map.size[2] / 2.0) })
    }

    /// The cell a world point lies in.
    pub fn cell(&self, p: DVec3) -> [i64; 3] {
        let c = ((p - self.origin) / self.maze.cell_size).floor();
        [c.x as i64, c.y as i64, c.z as i64]
    }

    /// World position of the centre of a cell.
    pub fn centre(&self, cell: [i64; 3]) -> DVec3 {
        let c = DVec3::new(cell[0] as f64, cell[1] as f64, cell[2] as f64);
        self.origin + (c + 0.5) * self.maze.cell_size
    }

    pub fn is_rock(&self, p: DVec3) -> bool {
        let [x, y, z] = self.cell(p);
        !self.maze.open(x, y, z)
    }

    /// The deepest overlap between a sphere and the rock, as the unit normal
    /// pointing out of the rock and the depth to push the sphere along it.
    pub fn sphere_contact(&self, centre: DVec3, radius: f64) -> Option<(DVec3, f64)> {
        let s = self.maze.cell_size;
        let lo = self.cell(centre - DVec3::splat(radius));
        let hi = self.cell(centre + DVec3::splat(radius));
        let mut best: Option<(DVec3, f64)> = None;
        for y in lo[1]..=hi[1] {
            for z in lo[2]..=hi[2] {
                for x in lo[0]..=hi[0] {
                    if self.maze.open(x, y, z) {
                        continue;
                    }
                    let min = self.origin + DVec3::new(x as f64, y as f64, z as f64) * s;
                    let max = min + DVec3::splat(s);
                    let closest = centre.clamp(min, max);
                    let d = centre - closest;
                    let dist = d.length();
                    let contact = if dist > 1e-9 {
                        (dist < radius).then(|| (d / dist, radius - dist))
                    } else {
                        // The centre is inside the block: leave by the
                        // nearest face.
                        Some(nearest_face(centre, min, max, radius))
                    };
                    if let Some(c) = contact
                        && best.is_none_or(|b| c.1 > b.1)
                    {
                        best = Some(c);
                    }
                }
            }
        }
        best
    }
}

fn nearest_face(p: DVec3, min: DVec3, max: DVec3, radius: f64) -> (DVec3, f64) {
    let faces = [
        (p.x - min.x, DVec3::NEG_X),
        (max.x - p.x, DVec3::X),
        (p.y - min.y, DVec3::NEG_Y),
        (max.y - p.y, DVec3::Y),
        (p.z - min.z, DVec3::NEG_Z),
        (max.z - p.z, DVec3::Z),
    ];
    let (depth, n) = faces.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)).expect("six faces");
    (n, depth + radius)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 3 x 1 x 3 grid with one open cell in the middle, cells 10 m.
    fn room() -> Maze {
        Maze { cell_size: 10.0, layers: vec![vec!["###".into(), "#.#".into(), "###".into()]] }
    }

    fn geo(maze: &Maze) -> MazeGeometry<'_> {
        MazeGeometry { maze, origin: DVec3::new(-15.0, 0.0, -15.0) }
    }

    #[test]
    fn rock_and_open_cells() {
        let m = room();
        let g = geo(&m);
        assert!(!g.is_rock(DVec3::new(0.0, 5.0, 0.0)));
        assert!(g.is_rock(DVec3::new(8.0, 5.0, 0.0)));
        assert!(g.is_rock(DVec3::new(0.0, 12.0, 0.0)), "above the grid is rock");
        assert!(g.is_rock(DVec3::new(0.0, -1.0, 0.0)), "below the grid is rock");
        assert_eq!(g.centre([1, 0, 1]), DVec3::new(0.0, 5.0, 0.0));
    }

    #[test]
    fn free_in_the_middle_touching_near_a_wall() {
        let m = room();
        let g = geo(&m);
        assert!(g.sphere_contact(DVec3::new(0.0, 5.0, 0.0), 3.0).is_none());
        let (n, depth) = g.sphere_contact(DVec3::new(3.0, 5.0, 0.0), 3.0).unwrap();
        assert!(n.abs_diff_eq(DVec3::NEG_X, 1e-9), "{n}");
        assert!((depth - 1.0).abs() < 1e-9);
        let (n, _) = g.sphere_contact(DVec3::new(0.0, 1.0, 0.0), 3.0).unwrap();
        assert!(n.abs_diff_eq(DVec3::Y, 1e-9), "floor pushes up: {n}");
    }

    #[test]
    fn centre_inside_rock_leaves_by_the_nearest_face() {
        let m = room();
        let g = geo(&m);
        let (n, depth) = g.sphere_contact(DVec3::new(6.0, 5.0, 0.0), 3.0).unwrap();
        assert!(n.abs_diff_eq(DVec3::NEG_X, 1e-9), "{n}");
        assert!((depth - 4.0).abs() < 1e-9);
    }
}
