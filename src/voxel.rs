use crate::palette;
use crate::stl::Triangle;

// A 1x1 brick footprint is 8mm x 8mm, a brick is 9.6mm tall,
// so voxels are 1.2x taller than wide.
const HEIGHT_RATIO: f32 = 1.2;

pub struct Grid {
    pub nx: usize,
    pub ny: usize,
    pub nz: usize,
    cells: Vec<bool>,
    colors: Vec<u8>,
}

impl Grid {
    pub fn get(&self, i: usize, j: usize, k: usize) -> bool {
        self.cells[i + j * self.nx + k * self.nx * self.ny]
    }

    /// Palette index of the voxel, or palette::NONE for colorless input.
    pub fn color(&self, i: usize, j: usize, k: usize) -> u8 {
        self.colors[i + j * self.nx + k * self.nx * self.ny]
    }

    fn set(&mut self, i: usize, j: usize, k: usize) {
        self.cells[i + j * self.nx + k * self.nx * self.ny] = true;
    }

    pub fn filled(&self) -> usize {
        self.cells.iter().filter(|&&c| c).count()
    }

    /// Remove interior voxels, keeping a SHELL-thick wall plus 2x2 support
    /// pillars on a PILLAR_SPACING grid so top faces have something to rest on.
    pub fn hollow(&mut self) {
        let mut interior = self.cells.clone();
        for _ in 0..SHELL {
            interior = erode(&interior, self.nx, self.ny, self.nz);
        }
        for (idx, &inside) in interior.iter().enumerate() {
            let i = idx % self.nx;
            let j = (idx / self.nx) % self.ny;
            let pillar = i % PILLAR_SPACING < 2 && j % PILLAR_SPACING < 2;
            if inside && !pillar {
                self.cells[idx] = false;
            }
        }
    }
}

const SHELL: usize = 2; // wall thickness in voxels
const PILLAR_SPACING: usize = 6; // support pillar grid pitch in studs

/// One step of 6-neighbor erosion: a voxel survives only if it and all six
/// neighbors are filled (out of bounds counts as empty).
fn erode(cells: &[bool], nx: usize, ny: usize, nz: usize) -> Vec<bool> {
    let idx = |i: usize, j: usize, k: usize| i + j * nx + k * nx * ny;
    let mut out = vec![false; cells.len()];
    for k in 0..nz {
        for j in 0..ny {
            for i in 0..nx {
                out[idx(i, j, k)] = cells[idx(i, j, k)]
                    && i > 0
                    && cells[idx(i - 1, j, k)]
                    && i + 1 < nx
                    && cells[idx(i + 1, j, k)]
                    && j > 0
                    && cells[idx(i, j - 1, k)]
                    && j + 1 < ny
                    && cells[idx(i, j + 1, k)]
                    && k > 0
                    && cells[idx(i, j, k - 1)]
                    && k + 1 < nz
                    && cells[idx(i, j, k + 1)];
            }
        }
    }
    out
}

/// Voxelize a mesh into `layers` brick layers (z is up). Each grid column is
/// sampled with a vertical ray; interior spans are found by even-odd parity.
pub fn voxelize(tris: &[Triangle], layers: usize) -> Result<Grid, String> {
    let mut min = [f32::MAX; 3];
    let mut max = [f32::MIN; 3];
    for t in tris {
        for v in &t.v {
            for c in 0..3 {
                min[c] = min[c].min(v[c]);
                max[c] = max[c].max(v[c]);
            }
        }
    }
    if max[2] - min[2] <= 0.0 {
        return Err("model has zero height".into());
    }

    let dz = (max[2] - min[2]) / layers as f32;
    let dxy = dz / HEIGHT_RATIO;
    // The -1e-4 keeps float noise from adding a phantom row when the
    // extent is an exact multiple of the voxel size.
    let nx = ((((max[0] - min[0]) / dxy) - 1e-4).ceil() as usize).max(1);
    let ny = ((((max[1] - min[1]) / dxy) - 1e-4).ceil() as usize).max(1);

    let mut grid = Grid {
        nx,
        ny,
        nz: layers,
        cells: vec![false; nx * ny * layers],
        colors: vec![palette::NONE; nx * ny * layers],
    };

    for j in 0..ny {
        for i in 0..nx {
            let x = min[0] + (i as f32 + 0.5) * dxy;
            let y = min[1] + (j as f32 + 0.5) * dxy;
            let mut hits = column_hits(tris, x, y, dz);
            if hits.len() % 2 == 1 {
                // Ray grazed an edge or vertex; nudge the sample and retry.
                hits = column_hits(tris, x + 0.013 * dxy, y + 0.007 * dxy, dz);
            }
            if hits.len() % 2 == 1 {
                continue;
            }
            for span in hits.chunks(2) {
                for k in 0..layers {
                    let z = min[2] + (k as f32 + 0.5) * dz;
                    if z >= span[0] && z <= span[1] {
                        grid.set(i, j, k);
                    }
                }
            }
        }
    }

    if tris.iter().any(|t| t.color.is_some()) {
        // Snap each triangle's color to the Lego palette once, then give
        // every filled voxel the color of its nearest triangle.
        let tri_pal: Vec<u8> = tris
            .iter()
            .map(|t| t.color.map_or(palette::NONE, palette::nearest))
            .collect();
        for k in 0..layers {
            for j in 0..ny {
                for i in 0..nx {
                    if !grid.get(i, j, k) {
                        continue;
                    }
                    let p = [
                        min[0] + (i as f32 + 0.5) * dxy,
                        min[1] + (j as f32 + 0.5) * dxy,
                        min[2] + (k as f32 + 0.5) * dz,
                    ];
                    let mut best = palette::NONE;
                    let mut best_d = f32::MAX;
                    for (t, &pal) in tris.iter().zip(&tri_pal) {
                        let d = point_tri_dist2(p, t);
                        if d < best_d {
                            best_d = d;
                            best = pal;
                        }
                    }
                    grid.colors[i + j * nx + k * nx * ny] = best;
                }
            }
        }
    }
    Ok(grid)
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn scale(a: [f32; 3], s: f32) -> [f32; 3] {
    [a[0] * s, a[1] * s, a[2] * s]
}

/// Squared distance from point to triangle (Ericson, "Real-Time Collision
/// Detection" 5.1.5). Degenerate triangles yield NaN, which callers must
/// treat as "not closer".
fn point_tri_dist2(p: [f32; 3], t: &Triangle) -> f32 {
    let [a, b, c] = t.v;
    let ab = sub(b, a);
    let ac = sub(c, a);
    let ap = sub(p, a);
    let d1 = dot(ab, ap);
    let d2 = dot(ac, ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return dot(ap, ap);
    }
    let bp = sub(p, b);
    let d3 = dot(ab, bp);
    let d4 = dot(ac, bp);
    if d3 >= 0.0 && d4 <= d3 {
        return dot(bp, bp);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        let e = sub(ap, scale(ab, v));
        return dot(e, e);
    }
    let cp = sub(p, c);
    let d5 = dot(ab, cp);
    let d6 = dot(ac, cp);
    if d6 >= 0.0 && d5 <= d6 {
        return dot(cp, cp);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        let e = sub(ap, scale(ac, w));
        return dot(e, e);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        let e = sub(bp, scale(sub(c, b), w));
        return dot(e, e);
    }
    let denom = 1.0 / (va + vb + vc);
    let v = vb * denom;
    let w = vc * denom;
    let e = sub(sub(ap, scale(ab, v)), scale(ac, w));
    dot(e, e)
}

/// Z-values where the vertical ray through (x, y) crosses the surface,
/// sorted, with near-duplicate hits (shared edges) collapsed.
fn column_hits(tris: &[Triangle], x: f32, y: f32, dz: f32) -> Vec<f32> {
    let mut hits = Vec::new();
    for t in tris {
        let [v0, v1, v2] = t.v;
        let d = (v1[1] - v2[1]) * (v0[0] - v2[0]) + (v2[0] - v1[0]) * (v0[1] - v2[1]);
        if d.abs() < 1e-12 {
            continue; // triangle is vertical, projects to a line
        }
        let a = ((v1[1] - v2[1]) * (x - v2[0]) + (v2[0] - v1[0]) * (y - v2[1])) / d;
        let b = ((v2[1] - v0[1]) * (x - v2[0]) + (v0[0] - v2[0]) * (y - v2[1])) / d;
        let c = 1.0 - a - b;
        if a >= 0.0 && b >= 0.0 && c >= 0.0 {
            hits.push(a * v0[2] + b * v1[2] + c * v2[2]);
        }
    }
    hits.sort_by(|p, q| p.partial_cmp(q).unwrap());
    let eps = dz * 1e-4;
    hits.dedup_by(|p, q| (*p - *q).abs() < eps);
    hits
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad(a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]) -> Vec<Triangle> {
        vec![
            Triangle { v: [a, b, c], color: None },
            Triangle { v: [a, c, d], color: None },
        ]
    }

    /// Axis-aligned box as 12 triangles.
    fn cube(sx: f32, sy: f32, sz: f32) -> Vec<Triangle> {
        let mut t = Vec::new();
        t.extend(quad([0., 0., 0.], [sx, 0., 0.], [sx, sy, 0.], [0., sy, 0.])); // bottom
        t.extend(quad([0., 0., sz], [sx, 0., sz], [sx, sy, sz], [0., sy, sz])); // top
        t.extend(quad([0., 0., 0.], [sx, 0., 0.], [sx, 0., sz], [0., 0., sz]));
        t.extend(quad([0., sy, 0.], [sx, sy, 0.], [sx, sy, sz], [0., sy, sz]));
        t.extend(quad([0., 0., 0.], [0., sy, 0.], [0., sy, sz], [0., 0., sz]));
        t.extend(quad([sx, 0., 0.], [sx, sy, 0.], [sx, sy, sz], [sx, 0., sz]));
        t
    }

    #[test]
    fn cube_fills_grid_completely() {
        // 16mm x 16mm x 19.2mm cube at 2 layers -> voxels are 8mm x 8mm x 9.6mm,
        // so the grid is exactly 2x2x2 and every voxel is inside.
        let grid = voxelize(&cube(16.0, 16.0, 19.2), 2).unwrap();
        assert_eq!((grid.nx, grid.ny, grid.nz), (2, 2, 2));
        assert_eq!(grid.filled(), 8);
    }

    #[test]
    fn hollow_keeps_shell_and_pillars() {
        // 12x12 studs, 6 layers, fully solid.
        let mut grid = voxelize(&cube(96.0, 96.0, 57.6), 6).unwrap();
        assert_eq!((grid.nx, grid.ny, grid.nz), (12, 12, 6));
        let before = grid.filled();
        grid.hollow();
        assert!(grid.filled() < before);
        assert!(grid.get(1, 1, 1), "shell voxel must survive");
        assert!(!grid.get(4, 4, 3), "interior voxel must be removed");
        assert!(grid.get(6, 6, 3), "pillar voxel must survive");
        assert!(grid.get(7, 7, 3), "pillar is 2x2");
    }

    #[test]
    fn zero_height_is_an_error() {
        let flat = quad([0., 0., 0.], [1., 0., 0.], [1., 1., 0.], [0., 1., 0.]);
        assert!(voxelize(&flat, 4).is_err());
    }
}
