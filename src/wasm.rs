//! C-ABI surface for the browser build — no wasm-bindgen, the JS glue in
//! web/app.js talks to these three functions directly.
//!
//! Result buffer layout (little-endian u32):
//!   [payload_len][status][payload...]
//! status 0: payload = nx, ny, nz, nbricks, npalette,
//!           npalette x 0x00RRGGBB,
//!           nbricks x (layer, x, y, w, l, color)
//! status 1: payload = UTF-8 error message.
//! The caller frees the buffer with wasm_free(ptr, 8 + payload_len).

use crate::{brick, obj, palette, stl, voxel};
use std::alloc::{Layout, alloc, dealloc};
use std::collections::HashMap;

fn layout(len: usize) -> Layout {
    // Align 4 so JS can read the buffer as Uint32Array.
    Layout::from_size_align(len.max(1).next_multiple_of(4), 4).unwrap()
}

#[unsafe(no_mangle)]
pub extern "C" fn wasm_alloc(len: usize) -> *mut u8 {
    unsafe { alloc(layout(len)) }
}

/// # Safety
/// `ptr` must come from wasm_alloc/legoize with the same `len`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn wasm_free(ptr: *mut u8, len: usize) {
    unsafe { dealloc(ptr, layout(len)) }
}

/// fmt: 0 = STL (bytes), 1 = OBJ (UTF-8 text, optional MTL text).
///
/// # Safety
/// `data`/`mtl` must point to `data_len`/`mtl_len` readable bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn legoize(
    fmt: u32,
    data: *const u8,
    data_len: usize,
    mtl: *const u8,
    mtl_len: usize,
    height: u32,
    hollow: u32,
) -> *mut u8 {
    let data = unsafe { std::slice::from_raw_parts(data, data_len) };
    let mtl = if mtl_len == 0 {
        &[][..]
    } else {
        unsafe { std::slice::from_raw_parts(mtl, mtl_len) }
    };

    let (status, payload) = match run(fmt, data, mtl, height, hollow != 0) {
        Ok(p) => (0u32, p),
        Err(e) => (1u32, e.into_bytes()),
    };

    let total = 8 + payload.len();
    let ptr = unsafe { alloc(layout(total)) };
    unsafe {
        std::ptr::copy_nonoverlapping((payload.len() as u32).to_le_bytes().as_ptr(), ptr, 4);
        std::ptr::copy_nonoverlapping(status.to_le_bytes().as_ptr(), ptr.add(4), 4);
        std::ptr::copy_nonoverlapping(payload.as_ptr(), ptr.add(8), payload.len());
    }
    ptr
}

fn run(fmt: u32, data: &[u8], mtl: &[u8], height: u32, hollow: bool) -> Result<Vec<u8>, String> {
    let height = height.clamp(2, 200) as usize;
    let tris = match fmt {
        0 => stl::parse(data).map_err(|e| e.to_string())?,
        1 => {
            let text = std::str::from_utf8(data).map_err(|_| "OBJ ist kein UTF-8")?;
            let mut mats = HashMap::new();
            if !mtl.is_empty() {
                obj::parse_mtl(&String::from_utf8_lossy(mtl), &mut mats);
            }
            obj::parse(text, &mats).map_err(|e| e.to_string())?
        }
        _ => return Err("unbekanntes Format".into()),
    };

    let mut grid = voxel::voxelize(&tris, height)?;
    if hollow {
        grid.hollow();
    }

    let mut out: Vec<u32> = vec![grid.nx as u32, grid.ny as u32, grid.nz as u32, 0, palette::len() as u32];
    for idx in 0..palette::len() {
        let [r, g, b] = palette::rgb(idx as u8);
        out.push(((r as u32) << 16) | ((g as u32) << 8) | b as u32);
    }

    let mut nbricks = 0u32;
    let mut below: Vec<brick::Brick> = Vec::new();
    for k in 0..grid.nz {
        let bricks = brick::place_layer(&grid, k, &below);
        for b in &bricks {
            out.extend([k as u32, b.x as u32, b.y as u32, b.w as u32, b.l as u32, b.color as u32]);
            nbricks += 1;
        }
        below = bricks;
    }
    out[3] = nbricks;

    Ok(out.iter().flat_map(|v| v.to_le_bytes()).collect())
}
