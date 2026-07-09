mod brick;
mod obj;
mod palette;
mod stl;
mod svg;
mod voxel;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::exit;

fn usage() -> ! {
    eprintln!("usage: lego-izer <model.stl|model.obj> [--height LAYERS] [--hollow] [--out DIR]");
    exit(1);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut path: Option<String> = None;
    let mut height = 20usize;
    let mut hollow = false;
    let mut out: Option<String> = None;

    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--height" => {
                height = it
                    .next()
                    .and_then(|v| v.parse().ok())
                    .filter(|&h| h > 0)
                    .unwrap_or_else(|| usage());
            }
            "--hollow" => hollow = true,
            "--out" => out = Some(it.next().unwrap_or_else(|| usage())),
            _ if path.is_none() && !arg.starts_with("--") => path = Some(arg),
            _ => usage(),
        }
    }
    let path = path.unwrap_or_else(|| usage());

    let loader = if path.to_lowercase().ends_with(".obj") { obj::load } else { stl::load };
    let tris = loader(&path).unwrap_or_else(|e| {
        eprintln!("error reading {path}: {e}");
        exit(1);
    });
    let mut grid = voxel::voxelize(&tris, height).unwrap_or_else(|e| {
        eprintln!("error: {e}");
        exit(1);
    });
    println!(
        "Voxelized: {} layers, {}x{} studs, {} voxels",
        grid.nz,
        grid.nx,
        grid.ny,
        grid.filled()
    );
    if hollow {
        let before = grid.filled();
        grid.hollow();
        println!("Hollowed: {} voxels kept, {} removed", grid.filled(), before - grid.filled());
    }

    let mut layers: Vec<Vec<brick::Brick>> = Vec::with_capacity(grid.nz);
    for k in 0..grid.nz {
        let below = layers.last().map_or(&[][..], |l| l.as_slice());
        layers.push(brick::place_layer(&grid, k, below));
    }
    let total: usize = layers.iter().map(|l| l.len()).sum();
    println!("Bricks placed: {total}\n");

    let mut parts: BTreeMap<((usize, usize), u8), usize> = BTreeMap::new();
    for b in layers.iter().flatten() {
        *parts.entry((b.size(), b.color)).or_insert(0) += 1;
    }
    println!("Parts list:");
    let mut sorted: Vec<_> = parts.into_iter().collect();
    sorted.sort_by_key(|&(((w, l), c), _)| (std::cmp::Reverse(w * l), (w, l), c));
    for (((w, l), c), n) in sorted {
        if c == palette::NONE {
            println!("  {w}x{l} brick  {n:>5}");
        } else {
            println!("  {w}x{l} brick  {n:>5}  {}", palette::name(c));
        }
    }

    let out_dir = out.unwrap_or_else(|| {
        let stem = Path::new(&path)
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "model".into());
        format!("{stem}_instructions")
    });
    fs::create_dir_all(&out_dir).unwrap_or_else(|e| {
        eprintln!("error creating {out_dir}: {e}");
        exit(1);
    });
    let digits = grid.nz.to_string().len();
    for (k, bricks) in layers.iter().enumerate() {
        let below = if k > 0 { &layers[k - 1][..] } else { &[] };
        let svg = svg::layer_svg(bricks, below, grid.nx, grid.ny, k + 1, grid.nz);
        let file = format!("{out_dir}/layer_{:0digits$}.svg", k + 1);
        fs::write(&file, svg).unwrap_or_else(|e| {
            eprintln!("error writing {file}: {e}");
            exit(1);
        });
    }
    println!("\nInstructions: {out_dir}/");
}
