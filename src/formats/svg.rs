//! SVG export of a cell (flattened), for figures and documentation.

use crate::geom::*;
use crate::model::*;
use std::fmt::Write;

pub fn write(lib: &Library, cell: usize, only_visible: bool) -> String {
    let mut shapes = vec![];
    lib.flatten_into(cell, &Xf::ID, 0, &mut shapes);
    let mut bb = BBox::empty();
    for s in &shapes {
        bb.union(&s.g.bbox());
    }
    if bb.is_empty() {
        bb = BBox { min: p(0.0, 0.0), max: p(1.0, 1.0) };
    }
    let m = 0.03 * bb.w().max(bb.h()).max(1e-3);
    let vb = bb.expand(m);
    let mut out = String::new();
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{:.4} {:.4} {:.4} {:.4}" width="{:.3}mm" height="{:.3}mm">"#,
        vb.min.x,
        -vb.max.y,
        vb.w(),
        vb.h(),
        (vb.w() / 1000.0).max(10.0) * if vb.w() < 10000.0 { 10.0 } else { 1.0 },
        (vb.h() / 1000.0).max(10.0 * vb.h() / vb.w().max(1e-9)) * if vb.w() < 10000.0 { 10.0 } else { 1.0 }
    );
    let _ = writeln!(out, "<!-- MaskLab export of cell '{}' (units: µm, y up) -->", lib.cells[cell].name);
    let stroke = (vb.w().max(vb.h()) / 1500.0).max(1e-4);
    for l in &lib.layers {
        if only_visible && !l.visible {
            continue;
        }
        let these: Vec<&Shape> = shapes.iter().filter(|s| s.layer == l.num && s.dt == l.dt).collect();
        if these.is_empty() {
            continue;
        }
        let col = format!("#{:02x}{:02x}{:02x}", l.color[0], l.color[1], l.color[2]);
        let _ = writeln!(
            out,
            r#"<g id="layer_{}_{}" fill="{}" fill-opacity="0.45" stroke="{}" stroke-width="{:.5}"><title>{}</title>"#,
            l.num, l.dt, col, col, stroke, l.label()
        );
        for s in these {
            match &s.g {
                Geom::Text { pos, text, height } => {
                    let t = text.replace('&', "&amp;").replace('<', "&lt;");
                    let _ = writeln!(out, r#"<text x="{:.4}" y="{:.4}" font-size="{:.4}" stroke="none" fill-opacity="1">{}</text>"#, pos.x, -pos.y, height, t);
                }
                Geom::Path { pts, width } if *width <= 0.0 => {
                    let d: Vec<String> = pts.iter().map(|q| format!("{:.4},{:.4}", q.x, -q.y)).collect();
                    let _ = writeln!(out, r#"<polyline points="{}" fill="none"/>"#, d.join(" "));
                }
                g => {
                    let d: Vec<String> = g.outline().iter().map(|q| format!("{:.4},{:.4}", q.x, -q.y)).collect();
                    if d.len() >= 3 {
                        let _ = writeln!(out, r#"<polygon points="{}" fill-rule="evenodd"/>"#, d.join(" "));
                    }
                }
            }
        }
        out.push_str("</g>\n");
    }
    out.push_str("</svg>\n");
    out
}
