use crate::stl::Triangle;
use std::collections::HashMap;
use std::fs;
use std::io;
use std::path::Path;

fn invalid(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}

/// Load a Wavefront OBJ from disk, resolving mtllib references next to the
/// file. Face colors come from the diffuse color (Kd) of the material active
/// at the face (usemtl). Textures are ignored.
pub fn load(path: &str) -> io::Result<Vec<Triangle>> {
    let text = fs::read_to_string(path)?;
    let dir = Path::new(path).parent().unwrap_or(Path::new(".")).to_path_buf();
    let mut mats: HashMap<String, [f32; 3]> = HashMap::new();
    for line in text.lines() {
        let mut tok = line.split_whitespace();
        if tok.next() == Some("mtllib") {
            for name in tok {
                if let Ok(t) = fs::read_to_string(dir.join(name)) {
                    parse_mtl(&t, &mut mats);
                }
            }
        }
    }
    parse(&text, &mats)
}

/// Parse OBJ text with already-loaded materials (the browser build has no
/// filesystem, so mtllib lines are ignored here).
pub fn parse(text: &str, mats: &HashMap<String, [f32; 3]>) -> io::Result<Vec<Triangle>> {
    let mut verts: Vec<[f32; 3]> = Vec::new();
    let mut tris: Vec<Triangle> = Vec::new();
    let mut current: Option<[f32; 3]> = None;

    for line in text.lines() {
        let mut tok = line.split_whitespace();
        match tok.next() {
            Some("v") => {
                let mut v = [0f32; 3];
                for c in v.iter_mut() {
                    *c = tok
                        .next()
                        .and_then(|s| s.parse().ok())
                        .ok_or_else(|| invalid("bad vertex"))?;
                }
                verts.push(v);
            }
            Some("usemtl") => current = tok.next().and_then(|n| mats.get(n).copied()),
            Some("f") => {
                let mut idx = Vec::new();
                for t in tok {
                    let s = t.split('/').next().unwrap_or("");
                    let n: i64 = s.parse().map_err(|_| invalid("bad face index"))?;
                    let i = if n < 0 { verts.len() as i64 + n } else { n - 1 };
                    if i < 0 || i as usize >= verts.len() {
                        return Err(invalid("face index out of range"));
                    }
                    idx.push(i as usize);
                }
                for i in 1..idx.len().saturating_sub(1) {
                    tris.push(Triangle {
                        v: [verts[idx[0]], verts[idx[i]], verts[idx[i + 1]]],
                        color: current,
                    });
                }
            }
            _ => {}
        }
    }
    if tris.is_empty() {
        return Err(invalid("no faces found"));
    }
    Ok(tris)
}

pub fn parse_mtl(text: &str, mats: &mut HashMap<String, [f32; 3]>) {
    let mut current: Option<String> = None;
    for line in text.lines() {
        let mut tok = line.split_whitespace();
        match tok.next() {
            Some("newmtl") => current = tok.next().map(str::to_string),
            Some("Kd") => {
                if let Some(name) = &current {
                    let mut kd = [0f32; 3];
                    let mut ok = true;
                    for c in kd.iter_mut() {
                        match tok.next().and_then(|s| s.parse().ok()) {
                            Some(v) => *c = v,
                            None => ok = false,
                        }
                    }
                    if ok {
                        mats.insert(name.clone(), kd);
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_obj_with_mtl_colors() {
        let dir = std::env::temp_dir().join(format!("lego-izer-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("m.mtl"), "newmtl red\nKd 0.8 0.1 0.1\n").unwrap();
        fs::write(
            dir.join("q.obj"),
            "mtllib m.mtl\nv 0 0 0\nv 1 0 0\nv 1 1 0\nv 0 1 0\nusemtl red\nf 1 2 3 4\n",
        )
        .unwrap();

        let tris = load(dir.join("q.obj").to_str().unwrap()).unwrap();
        fs::remove_dir_all(&dir).ok();

        assert_eq!(tris.len(), 2, "quad triangulates into two faces");
        assert_eq!(tris[0].color, Some([0.8, 0.1, 0.1]));
        assert_eq!(tris[1].v[1], [1.0, 1.0, 0.0]);
    }
}
