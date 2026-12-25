//! Deterministic terrain: the same seed and coordinates always give the same
//! heights, on the client (to draw) and on the server (to collide).
//!
//! Rules: pure functions only. No Bevy, no I/O, no global state. That keeps
//! generation movable into a Web Worker later without redesign.
//!
//! The ground is a height field sampled on a square grid of `cell_size`
//! metres. Between samples it is made of two triangles per cell, split along
//! the (x+1, z) to (x, z+1) diagonal. [`Terrain::height_at`] and the mesh built
//! from [`Chunk`] use exactly the same triangles, so what you see is what you
//! hit.

pub use phoenix_protocol::TerrainParams;

/// Number of fBm octaves.
const OCTAVES: u32 = 5;

/// Stateless terrain sampler for one set of parameters.
#[derive(Debug, Clone, Copy)]
pub struct Terrain {
    pub params: TerrainParams,
}

/// Heights for a square block of the grid, ready to turn into a mesh.
#[derive(Debug, Clone, PartialEq)]
pub struct Chunk {
    pub cx: i32,
    pub cz: i32,
    /// Cells per side. The chunk has `(cells + 1)^2` height samples.
    pub cells: u32,
    pub cell_size: f64,
    /// World x and z of sample (0, 0).
    pub origin: [f64; 2],
    /// Row-major by z then x: `heights[iz * (cells + 1) + ix]`.
    pub heights: Vec<f64>,
}

impl Chunk {
    pub fn side(&self) -> usize {
        self.cells as usize + 1
    }

    pub fn height(&self, ix: usize, iz: usize) -> f64 {
        self.heights[iz * self.side() + ix]
    }
}

impl Terrain {
    pub fn new(params: TerrainParams) -> Terrain {
        Terrain { params }
    }

    /// Height of the grid sample at integer grid coordinates.
    pub fn sample(&self, ix: i64, iz: i64) -> f64 {
        let p = &self.params;
        let x = ix as f64 * p.cell_size / p.feature_size;
        let z = iz as f64 * p.cell_size / p.feature_size;

        let mut sum = 0.0;
        let mut amp = 1.0;
        let mut freq = 1.0;
        let mut norm = 0.0;
        for octave in 0..OCTAVES {
            let n = gradient_noise(p.seed.wrapping_add(octave as u64 * 0x9E37), x * freq, z * freq);
            // Ridged on the lower octaves gives mountain-like crests.
            let n = if octave < 2 { 1.0 - 2.0 * n.abs() } else { n };
            sum += n * amp;
            norm += amp;
            amp *= 0.5;
            freq *= 2.03;
        }
        let n = (sum / norm).clamp(-1.0, 1.0); // -1..1
        let t = 0.5 + 0.5 * n; // 0..1
        // Flatten lowlands (lakes, plains) and keep peaks sharp.
        p.amplitude * t * t
    }

    /// Ground height at any world point, interpolated across the same two
    /// triangles per cell that the mesh uses.
    pub fn height_at(&self, x: f64, z: f64) -> f64 {
        let (ix, iz, u, v) = self.cell_coords(x, z);
        let a = self.sample(ix, iz);
        let b = self.sample(ix + 1, iz);
        let c = self.sample(ix, iz + 1);
        let d = self.sample(ix + 1, iz + 1);
        if u + v <= 1.0 {
            a + (b - a) * u + (c - a) * v
        } else {
            d + (c - d) * (1.0 - u) + (b - d) * (1.0 - v)
        }
    }

    /// Upward unit normal of the ground triangle under a world point.
    pub fn normal_at(&self, x: f64, z: f64) -> [f64; 3] {
        let (ix, iz, u, v) = self.cell_coords(x, z);
        let s = self.params.cell_size;
        let a = self.sample(ix, iz);
        let b = self.sample(ix + 1, iz);
        let c = self.sample(ix, iz + 1);
        let d = self.sample(ix + 1, iz + 1);
        // Slopes dh/dx and dh/dz of the triangle.
        let (dx, dz) = if u + v <= 1.0 { (b - a, c - a) } else { (d - c, d - b) };
        let n = [-dx / s, 1.0, -dz / s];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        [n[0] / len, n[1] / len, n[2] / len]
    }

    /// Heights for chunk (cx, cz), each chunk being `cells` cells wide.
    pub fn chunk(&self, cx: i32, cz: i32, cells: u32) -> Chunk {
        let side = cells as i64 + 1;
        let base_x = cx as i64 * cells as i64;
        let base_z = cz as i64 * cells as i64;
        let mut heights = Vec::with_capacity((side * side) as usize);
        for iz in 0..side {
            for ix in 0..side {
                heights.push(self.sample(base_x + ix, base_z + iz));
            }
        }
        Chunk {
            cx,
            cz,
            cells,
            cell_size: self.params.cell_size,
            origin: [base_x as f64 * self.params.cell_size, base_z as f64 * self.params.cell_size],
            heights,
        }
    }

    fn cell_coords(&self, x: f64, z: f64) -> (i64, i64, f64, f64) {
        let gx = x / self.params.cell_size;
        let gz = z / self.params.cell_size;
        let fx = gx.floor();
        let fz = gz.floor();
        (fx as i64, fz as i64, gx - fx, gz - fz)
    }
}

/// Integer hash (SplitMix64 finaliser). Platform independent.
fn hash(seed: u64, x: i64, z: i64) -> u64 {
    let mut h = seed
        ^ (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ (z as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    h = (h ^ (h >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h = (h ^ (h >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^ (h >> 31)
}

/// 2D gradient noise in roughly -1..1. Uses only +, *, floor so results match
/// across native and WASM.
fn gradient_noise(seed: u64, x: f64, z: f64) -> f64 {
    let x0 = x.floor();
    let z0 = z.floor();
    let (ix, iz) = (x0 as i64, z0 as i64);
    let (fx, fz) = (x - x0, z - z0);

    let grad = |gx: i64, gz: i64, dx: f64, dz: f64| -> f64 {
        // 8 fixed gradient directions, chosen by hash.
        const R: f64 = std::f64::consts::FRAC_1_SQRT_2;
        const G: [(f64, f64); 8] =
            [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (R, R), (-R, R), (R, -R), (-R, -R)];
        let (gx_, gz_) = G[(hash(seed, gx, gz) & 7) as usize];
        gx_ * dx + gz_ * dz
    };
    let fade = |t: f64| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);

    let n00 = grad(ix, iz, fx, fz);
    let n10 = grad(ix + 1, iz, fx - 1.0, fz);
    let n01 = grad(ix, iz + 1, fx, fz - 1.0);
    let n11 = grad(ix + 1, iz + 1, fx - 1.0, fz - 1.0);
    let u = fade(fx);
    let v = fade(fz);
    let nx0 = n00 + (n10 - n00) * u;
    let nx1 = n01 + (n11 - n01) * u;
    (nx0 + (nx1 - nx0) * v) * 1.414
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params(seed: u64) -> TerrainParams {
        TerrainParams { seed, cell_size: 8.0, amplitude: 300.0, feature_size: 900.0 }
    }

    #[test]
    fn chunks_are_deterministic_for_a_seed() {
        let a = Terrain::new(params(42)).chunk(3, -2, 32);
        let b = Terrain::new(params(42)).chunk(3, -2, 32);
        assert_eq!(a, b);
    }

    #[test]
    fn different_seeds_give_different_ground() {
        let a = Terrain::new(params(1)).chunk(0, 0, 16);
        let b = Terrain::new(params(2)).chunk(0, 0, 16);
        assert_ne!(a.heights, b.heights);
    }

    #[test]
    fn neighbouring_chunks_share_their_edge() {
        let t = Terrain::new(params(9));
        let left = t.chunk(0, 0, 16);
        let right = t.chunk(1, 0, 16);
        for iz in 0..=16 {
            assert_eq!(left.height(16, iz), right.height(0, iz));
        }
    }

    #[test]
    fn height_at_matches_samples_on_grid_points() {
        let t = Terrain::new(params(5));
        for (ix, iz) in [(0, 0), (3, 7), (-4, 11)] {
            let h = t.height_at(ix as f64 * 8.0, iz as f64 * 8.0);
            assert!((h - t.sample(ix, iz)).abs() < 1e-9);
        }
    }

    #[test]
    fn heights_stay_within_amplitude() {
        let t = Terrain::new(params(77));
        let c = t.chunk(-1, 2, 64);
        assert!(c.heights.iter().all(|h| (0.0..=300.0).contains(h)));
    }

    #[test]
    fn normals_point_up() {
        let t = Terrain::new(params(3));
        for i in 0..50 {
            let n = t.normal_at(i as f64 * 13.7, i as f64 * -5.3);
            assert!(n[1] > 0.0);
            let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
            assert!((len - 1.0).abs() < 1e-9);
        }
    }
}
