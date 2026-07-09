use std::fs;
use std::io;

pub struct Triangle {
    pub v: [[f32; 3]; 3],
    /// Diffuse RGB (0..1) from the material, if the format carries one.
    pub color: Option<[f32; 3]>,
}

pub fn load(path: &str) -> io::Result<Vec<Triangle>> {
    parse(&fs::read(path)?)
}

pub fn parse(data: &[u8]) -> io::Result<Vec<Triangle>> {
    if is_binary(data) {
        parse_binary(data)
    } else {
        parse_ascii(data)
    }
}

fn is_binary(data: &[u8]) -> bool {
    if data.len() < 84 {
        return false;
    }
    let count = u32::from_le_bytes([data[80], data[81], data[82], data[83]]) as usize;
    data.len() == 84 + count * 50
}

fn parse_binary(data: &[u8]) -> io::Result<Vec<Triangle>> {
    let count = u32::from_le_bytes([data[80], data[81], data[82], data[83]]) as usize;
    let mut tris = Vec::with_capacity(count);
    for t in 0..count {
        let base = 84 + t * 50 + 12; // skip normal
        let mut v = [[0f32; 3]; 3];
        for (i, vert) in v.iter_mut().enumerate() {
            for (c, coord) in vert.iter_mut().enumerate() {
                let o = base + (i * 3 + c) * 4;
                *coord = f32::from_le_bytes([data[o], data[o + 1], data[o + 2], data[o + 3]]);
            }
        }
        tris.push(Triangle { v, color: None });
    }
    Ok(tris)
}

fn parse_ascii(data: &[u8]) -> io::Result<Vec<Triangle>> {
    let text = String::from_utf8_lossy(data);
    let mut tris = Vec::new();
    let mut verts: Vec<[f32; 3]> = Vec::with_capacity(3);
    let mut tokens = text.split_whitespace();
    while let Some(tok) = tokens.next() {
        if tok == "vertex" {
            let mut v = [0f32; 3];
            for coord in v.iter_mut() {
                let s = tokens.next().ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidData, "truncated vertex")
                })?;
                *coord = s.parse().map_err(|_| {
                    io::Error::new(io::ErrorKind::InvalidData, "bad vertex coordinate")
                })?;
            }
            verts.push(v);
            if verts.len() == 3 {
                tris.push(Triangle {
                    v: [verts[0], verts[1], verts[2]],
                    color: None,
                });
                verts.clear();
            }
        }
    }
    if tris.is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "no triangles found"));
    }
    Ok(tris)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ascii_triangle() {
        let src = b"solid t\n facet normal 0 0 1\n  outer loop\n   vertex 0 0 0\n   vertex 1 0 0\n   vertex 0 1 0\n  endloop\n endfacet\nendsolid t\n";
        let tris = parse_ascii(src).unwrap();
        assert_eq!(tris.len(), 1);
        assert_eq!(tris[0].v[1], [1.0, 0.0, 0.0]);
    }
}
