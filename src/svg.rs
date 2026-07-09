use crate::brick::Brick;
use crate::palette;
use std::fmt::Write;

const CELL: usize = 24; // px per stud
const MARGIN: usize = 20;

/// Real palette color if the model is colored, otherwise size-coded.
fn fill(b: &Brick) -> String {
    if b.color != palette::NONE {
        return palette::hex(b.color);
    }
    size_color(b.size()).to_string()
}

fn size_color(size: (usize, usize)) -> &'static str {
    match size {
        (2, 4) => "#c4281c", // red
        (2, 3) => "#e8760d", // orange
        (2, 2) => "#f5cd2f", // yellow
        (1, 4) => "#1e5aa8", // blue
        (1, 3) => "#00852b", // green
        (1, 2) => "#069d9f", // teal
        _ => "#9c9c9c",      // grey
    }
}

/// One instruction page: the previous layer as grey ghosts, the current
/// layer as colored bricks with studs.
pub fn layer_svg(
    bricks: &[Brick],
    below: &[Brick],
    nx: usize,
    ny: usize,
    layer_no: usize,
    total: usize,
) -> String {
    let width = nx * CELL + 2 * MARGIN;
    let height = ny * CELL + 2 * MARGIN + 30;
    let mut s = String::new();
    write!(
        s,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" viewBox=\"0 0 {width} {height}\">\n\
         <rect width=\"{width}\" height=\"{height}\" fill=\"white\"/>\n\
         <text x=\"{MARGIN}\" y=\"22\" font-family=\"sans-serif\" font-size=\"16\" fill=\"#333\">Layer {layer_no}/{total}</text>\n"
    )
    .unwrap();

    for b in below {
        write!(
            s,
            "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" fill=\"#eee\" stroke=\"#ccc\"/>\n",
            MARGIN + b.x * CELL,
            MARGIN + 30 + b.y * CELL,
            b.w * CELL,
            b.l * CELL
        )
        .unwrap();
    }

    for b in bricks {
        let (px, py) = (MARGIN + b.x * CELL, MARGIN + 30 + b.y * CELL);
        write!(
            s,
            "<rect x=\"{px}\" y=\"{py}\" width=\"{}\" height=\"{}\" fill=\"{}\" stroke=\"#222\" stroke-width=\"1.5\"/>\n",
            b.w * CELL,
            b.l * CELL,
            fill(b)
        )
        .unwrap();
        for sj in 0..b.l {
            for si in 0..b.w {
                write!(
                    s,
                    "<circle cx=\"{}\" cy=\"{}\" r=\"{}\" fill=\"none\" stroke=\"#222\" stroke-opacity=\"0.45\"/>\n",
                    px + si * CELL + CELL / 2,
                    py + sj * CELL + CELL / 2,
                    CELL * 3 / 10
                )
                .unwrap();
            }
        }
    }

    s.push_str("</svg>\n");
    s
}
