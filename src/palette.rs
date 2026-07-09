/// Sentinel for "no color" (plain STL input).
pub const NONE: u8 = u8::MAX;

// Classic solid Lego colors: BrickLink name, approximate sRGB.
const COLORS: &[(&str, [u8; 3])] = &[
    ("White", [0xF4, 0xF4, 0xF4]),
    ("Black", [0x1B, 0x1B, 0x1B]),
    ("Red", [0xC4, 0x28, 0x1C]),
    ("Blue", [0x1E, 0x5A, 0xA8]),
    ("Yellow", [0xF5, 0xCD, 0x2F]),
    ("Green", [0x00, 0x85, 0x2B]),
    ("Orange", [0xE8, 0x76, 0x0D]),
    ("Tan", [0xDE, 0xC6, 0x9C]),
    ("Reddish Brown", [0x5F, 0x31, 0x09]),
    ("Light Bluish Gray", [0xA3, 0xA2, 0xA4]),
    ("Dark Bluish Gray", [0x63, 0x5F, 0x61]),
    ("Dark Red", [0x7F, 0x13, 0x1B]),
    ("Dark Blue", [0x14, 0x30, 0x44]),
    ("Dark Green", [0x18, 0x46, 0x32]),
    ("Lime", [0xA5, 0xCA, 0x18]),
    ("Medium Azure", [0x36, 0xAE, 0xBF]),
];

/// Index of the palette color closest to a linear 0..1 RGB triple.
pub fn nearest(rgb: [f32; 3]) -> u8 {
    let mut best = 0u8;
    let mut best_d = f32::MAX;
    for (idx, (_, c)) in COLORS.iter().enumerate() {
        let d: f32 = (0..3)
            .map(|i| (rgb[i] * 255.0 - c[i] as f32).powi(2))
            .sum();
        if d < best_d {
            best_d = d;
            best = idx as u8;
        }
    }
    best
}

pub fn name(idx: u8) -> &'static str {
    COLORS[idx as usize].0
}

pub fn rgb(idx: u8) -> [u8; 3] {
    COLORS[idx as usize].1
}

pub fn len() -> usize {
    COLORS.len()
}

pub fn hex(idx: u8) -> String {
    let c = COLORS[idx as usize].1;
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snaps_to_nearest_lego_color() {
        assert_eq!(name(nearest([0.769, 0.157, 0.11])), "Red");
        assert_eq!(name(nearest([0.99, 0.99, 0.99])), "White");
        assert_eq!(name(nearest([0.12, 0.35, 0.66])), "Blue");
    }
}
