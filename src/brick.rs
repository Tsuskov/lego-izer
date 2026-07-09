use crate::voxel::Grid;

/// A brick placed in one layer: cell position and footprint in studs.
/// `w` extends along x, `l` along y.
pub struct Brick {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub l: usize,
    /// Palette index, or palette::NONE for colorless input.
    pub color: u8,
}

impl Brick {
    /// Canonical size for the parts list, e.g. (1, 2) or (2, 4).
    pub fn size(&self) -> (usize, usize) {
        (self.w.min(self.l), self.w.max(self.l))
    }
}

// (long side, short side), largest area first.
const SIZES: &[(usize, usize)] = &[(4, 2), (3, 2), (2, 2), (4, 1), (3, 1), (2, 1), (1, 1)];

// Studs of area a candidate may sacrifice per extra brick of the layer
// below that it ties together (score = area + weight * interlock).
const INTERLOCK_WEIGHT: usize = 3;

/// Greedily cover the occupied cells of layer `k` with bricks. Candidates
/// are scored by area + INTERLOCK_WEIGHT * interlock, so a slightly smaller
/// brick that ties several bricks of `below` together can beat a bigger one
/// stacking exactly on a single brick, and seams don't line up across
/// layers. On ties, even layers prefer bricks along x, odd layers along y.
pub fn place_layer(grid: &Grid, k: usize, below: &[Brick]) -> Vec<Brick> {
    let (nx, ny) = (grid.nx, grid.ny);
    let mut owner = vec![usize::MAX; nx * ny];
    for (n, b) in below.iter().enumerate() {
        for jj in b.y..b.y + b.l {
            for ii in b.x..b.x + b.w {
                owner[ii + jj * nx] = n;
            }
        }
    }

    let mut used = vec![false; nx * ny];
    let mut bricks = Vec::new();
    for j in 0..ny {
        for i in 0..nx {
            if !grid.get(i, j, k) || used[i + j * nx] {
                continue;
            }
            let color = grid.color(i, j, k);
            let (w, l) = best_fit(grid, &used, &owner, i, j, k, color);
            for jj in j..j + l {
                for ii in i..i + w {
                    used[ii + jj * nx] = true;
                }
            }
            bricks.push(Brick { x: i, y: j, w, l, color });
        }
    }
    bricks
}

fn best_fit(
    grid: &Grid,
    used: &[bool],
    owner: &[usize],
    i: usize,
    j: usize,
    k: usize,
    color: u8,
) -> (usize, usize) {
    let mut best: Option<(usize, (usize, usize))> = None;
    for &(long, short) in SIZES {
        let orients = if k % 2 == 0 {
            [(long, short), (short, long)]
        } else {
            [(short, long), (long, short)]
        };
        for (w, l) in orients {
            if !fits(grid, used, i, j, w, l, k, color) {
                continue;
            }
            let score = w * l + INTERLOCK_WEIGHT * interlock(owner, grid.nx, i, j, w, l);
            if best.map_or(true, |(s, _)| score > s) {
                best = Some((score, (w, l)));
            }
        }
    }
    best.expect("(1,1) always fits on an occupied cell").1
}

/// How many distinct bricks of the layer below the footprint rests on.
fn interlock(owner: &[usize], nx: usize, i: usize, j: usize, w: usize, l: usize) -> usize {
    let mut seen = [usize::MAX; 8];
    let mut n = 0;
    for jj in j..j + l {
        for ii in i..i + w {
            let o = owner[ii + jj * nx];
            if o != usize::MAX && !seen[..n].contains(&o) {
                seen[n] = o;
                n += 1;
            }
        }
    }
    n
}

// A brick must be one color: it may only cover cells matching its anchor.
fn fits(
    grid: &Grid,
    used: &[bool],
    i: usize,
    j: usize,
    w: usize,
    l: usize,
    k: usize,
    color: u8,
) -> bool {
    if i + w > grid.nx || j + l > grid.ny {
        return false;
    }
    for jj in j..j + l {
        for ii in i..i + w {
            if !grid.get(ii, jj, k) || used[ii + jj * grid.nx] || grid.color(ii, jj, k) != color {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette;
    use crate::stl::Triangle;
    use crate::voxel::voxelize;

    /// Full 8x4 stud slab, one layer high.
    fn slab() -> Grid {
        let (sx, sy, sz) = (64.0, 32.0, 9.6);
        let v = |x: f32, y: f32, z: f32| [x, y, z];
        let mut tris = Vec::new();
        for z in [0.0, sz] {
            tris.push(Triangle { v: [v(0., 0., z), v(sx, 0., z), v(sx, sy, z)], color: None });
            tris.push(Triangle { v: [v(0., 0., z), v(sx, sy, z), v(0., sy, z)], color: None });
        }
        voxelize(&tris, 1).unwrap()
    }

    #[test]
    fn full_slab_uses_only_2x4_bricks() {
        let grid = slab();
        assert_eq!((grid.nx, grid.ny), (8, 4));
        let bricks = place_layer(&grid, 0, &[]);
        assert_eq!(bricks.len(), 4);
        assert!(bricks.iter().all(|b| b.size() == (2, 4)));
    }

    #[test]
    fn every_occupied_cell_is_covered_exactly_once() {
        let grid = slab();
        let bricks = place_layer(&grid, 0, &[]);
        let covered: usize = bricks.iter().map(|b| b.w * b.l).sum();
        assert_eq!(covered, grid.filled());
    }

    #[test]
    fn interlock_score_overrides_orientation_preference() {
        // 4x4 studs, 2 layers. The layer below holds two vertical 2x4s;
        // layer 1's parity would also prefer vertical (perfect stack, no
        // interlock), but the score must pick horizontal bricks, each
        // resting on both bricks below.
        let (sx, sy, sz) = (32.0, 32.0, 19.2);
        let v = |x: f32, y: f32, z: f32| [x, y, z];
        let mut tris = Vec::new();
        for z in [0.0, sz] {
            tris.push(Triangle { v: [v(0., 0., z), v(sx, 0., z), v(sx, sy, z)], color: None });
            tris.push(Triangle { v: [v(0., 0., z), v(sx, sy, z), v(0., sy, z)], color: None });
        }
        let grid = voxelize(&tris, 2).unwrap();
        assert_eq!((grid.nx, grid.ny), (4, 4));

        let below = vec![
            Brick { x: 0, y: 0, w: 2, l: 4, color: palette::NONE },
            Brick { x: 2, y: 0, w: 2, l: 4, color: palette::NONE },
        ];
        let bricks = place_layer(&grid, 1, &below);
        assert_eq!(bricks.len(), 2);
        assert!(
            bricks.iter().all(|b| b.w == 4 && b.l == 2),
            "layer 1 bricks must run crosswise to the layer below"
        );
    }

    #[test]
    fn bricks_never_span_a_color_boundary() {
        // Two 4x4-stud slabs side by side: left red, right blue. Without the
        // color check the greedy would lay 2x4s across the x=4 boundary.
        let v = |x: f32, y: f32, z: f32| [x, y, z];
        let mut tris = Vec::new();
        for (x0, x1, color) in [(0.0, 32.0, [0.769, 0.157, 0.11]), (32.0, 64.0, [0.12, 0.35, 0.66])] {
            for z in [0.0, 9.6] {
                tris.push(Triangle { v: [v(x0, 0., z), v(x1, 0., z), v(x1, 32., z)], color: Some(color) });
                tris.push(Triangle { v: [v(x0, 0., z), v(x1, 32., z), v(x0, 32., z)], color: Some(color) });
            }
        }
        let grid = voxelize(&tris, 1).unwrap();
        assert_eq!((grid.nx, grid.ny), (8, 4));

        let bricks = place_layer(&grid, 0, &[]);
        let covered: usize = bricks.iter().map(|b| b.w * b.l).sum();
        assert_eq!(covered, 32, "every cell still covered");
        for b in &bricks {
            assert!(
                b.x + b.w <= 4 || b.x >= 4,
                "brick at ({}, {}) size {}x{} spans the color boundary",
                b.x, b.y, b.w, b.l
            );
        }
        assert!(bricks.iter().any(|b| palette::name(b.color) == "Red"));
        assert!(bricks.iter().any(|b| palette::name(b.color) == "Blue"));
    }
}
