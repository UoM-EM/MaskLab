//! Preparing a library for a Raith e-beam writer (plain GDSII), plus
//! a read-back check of the exported file.

use crate::boolean::{self, Region};
use crate::geom::*;
use crate::model::*;
use std::collections::BTreeMap;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq)]
pub struct ExportOptions {
    /// Merge overlapping shapes on the same layer (prevents double exposure).
    pub merge_overlaps: bool,
    /// Flatten each top cell (merging then also works across cell references).
    pub flatten: bool,
    /// Split shapes with holes into hole-free pieces (instead of keyhole cuts).
    pub split_holes: bool,
    /// Replace rotated / mirrored / skewed arrays by individual references.
    pub expand_rotated_arrays: bool,
    /// Split polygons with more vertices than this.
    pub max_vertices: usize,
    /// Export only this cell and what it references (None = whole library).
    pub only_cell: Option<String>,
}

impl Default for ExportOptions {
    fn default() -> Self {
        ExportOptions {
            merge_overlaps: true,
            flatten: false,
            split_holes: true,
            expand_rotated_arrays: true,
            max_vertices: 199,
            only_cell: None,
        }
    }
}

#[derive(Default, Debug)]
pub struct Report {
    pub warnings: Vec<String>,
    pub notes: Vec<String>,
}

fn safe_name(n: &str) -> bool {
    !n.is_empty() && n.len() <= 32 && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$' || c == '?')
}

/// Cells reachable from `root` (inclusive).
fn reachable(lib: &Library, root: usize) -> Vec<usize> {
    let map = lib.cell_map();
    let mut seen = vec![false; lib.cells.len()];
    let mut stack = vec![root];
    let mut out = vec![];
    while let Some(c) = stack.pop() {
        if seen[c] {
            continue;
        }
        seen[c] = true;
        out.push(c);
        for r in &lib.cells[c].refs {
            if let Some(&i) = map.get(&r.cell) {
                stack.push(i);
            }
        }
    }
    out
}

fn array_is_plain(r: &CellRef) -> bool {
    let rot_ok = r.rot.rem_euclid(360.0).abs() < 1e-9;
    rot_ok && !r.mirror && (r.mag - 1.0).abs() < 1e-12 && r.col_pitch.y.abs() < 1e-12 && r.row_pitch.x.abs() < 1e-12
}

/// Split a polygon into pieces with at most `max` vertices (vertical cuts).
fn split_large(poly: Vec<P>, max: usize, out: &mut Vec<Vec<P>>, depth: u32) {
    if poly.len() <= max || depth > 24 {
        out.push(poly);
        return;
    }
    let bb = BBox::from_pts(&poly);
    let (cut_x, horiz) = if bb.w() >= bb.h() { ((bb.min.x + bb.max.x) / 2.0, false) } else { ((bb.min.y + bb.max.y) / 2.0, true) };
    let c = (cut_x / boolean::GRID).round() * boolean::GRID;
    let m = 1.0 + bb.w() + bb.h();
    let (a, b) = if !horiz {
        (
            vec![p(bb.min.x - m, bb.min.y - m), p(c, bb.min.y - m), p(c, bb.max.y + m), p(bb.min.x - m, bb.max.y + m)],
            vec![p(c, bb.min.y - m), p(bb.max.x + m, bb.min.y - m), p(bb.max.x + m, bb.max.y + m), p(c, bb.max.y + m)],
        )
    } else {
        (
            vec![p(bb.min.x - m, bb.min.y - m), p(bb.max.x + m, bb.min.y - m), p(bb.max.x + m, c), p(bb.min.x - m, c)],
            vec![p(bb.min.x - m, c), p(bb.max.x + m, c), p(bb.max.x + m, bb.max.y + m), p(bb.min.x - m, bb.max.y + m)],
        )
    };
    for half in [a, b] {
        let rs = boolean::boolean_regions(&[poly.clone()], &[half], boolean::BoolOp::Intersect);
        for piece in boolean::hole_free_pieces(&rs) {
            split_large(piece, max, out, depth + 1);
        }
    }
}

fn poly_geom(pts: Vec<P>) -> Geom {
    crate::gds::as_rect(&pts).unwrap_or(Geom::Polygon { pts })
}

/// Build the library that will actually be written, and a report.
pub fn prepare(src: &Library, opts: &ExportOptions) -> (Library, Report) {
    let mut rep = Report::default();
    let mut lib = src.clone();

    // 1. Restrict to one cell's hierarchy if requested.
    if let Some(name) = &opts.only_cell {
        if let Some(root) = lib.cell_index(name) {
            let keep = reachable(&lib, root);
            lib.cells = keep.iter().map(|&i| lib.cells[i].clone()).collect();
            rep.notes.push(format!("Exporting cell '{}' and the {} cell(s) it uses", name, keep.len() - 1));
        }
    }

    // 2. Flatten top cells.
    if opts.flatten {
        let tops = lib.top_cells();
        let mut cells = vec![];
        for t in tops {
            let mut shapes = vec![];
            lib.flatten_into(t, &Xf::ID, 0, &mut shapes);
            let mut c = Cell::new(&lib.cells[t].name);
            c.shapes = shapes;
            cells.push(Arc::new(c));
        }
        lib.cells = cells;
        rep.notes.push("Hierarchy flattened".into());
    }

    // 3. Arrays that Raith may interpret differently are expanded.
    if opts.expand_rotated_arrays {
        let mut n = 0;
        for ci in 0..lib.cells.len() {
            if !lib.cells[ci].refs.iter().any(|r| r.is_array() && !array_is_plain(r)) {
                continue;
            }
            let cell = lib.cell_mut(ci);
            let mut new_refs = vec![];
            for r in cell.refs.drain(..) {
                if r.is_array() && !array_is_plain(&r) {
                    n += 1;
                    for ix in r.instance_xfs() {
                        let (o, rot, mir, mag) = ix.decompose();
                        let mut s = CellRef::new(&r.cell, o);
                        s.rot = rot;
                        s.mirror = mir;
                        s.mag = mag;
                        new_refs.push(s);
                    }
                } else {
                    new_refs.push(r);
                }
            }
            cell.refs = new_refs;
        }
        if n > 0 {
            rep.notes.push(format!("{} rotated/mirrored array(s) expanded into single references", n));
        }
    }

    // 4. Geometry clean-up per cell and layer.
    let (mut merged_from, mut merged_to, mut split_holes, mut split_big, mut removed) = (0usize, 0usize, 0usize, 0usize, 0usize);
    for ci in 0..lib.cells.len() {
        let cell = lib.cell_mut(ci);
        let mut by_layer: BTreeMap<(u16, u16), Vec<Vec<P>>> = BTreeMap::new();
        let mut keep: Vec<Shape> = vec![];
        for s in cell.shapes.drain(..) {
            match &s.g {
                Geom::Text { .. } => keep.push(s),
                Geom::Path { width, .. } if *width <= 0.0 => keep.push(s), // single-pixel line
                g => match boolean::geom_contour(g) {
                    Some(c) => by_layer.entry((s.layer, s.dt)).or_default().push(c),
                    None => removed += 1,
                },
            }
        }
        for ((layer, dt), polys) in by_layer {
            let regions: Vec<Region> = if opts.merge_overlaps {
                merged_from += polys.len();
                let r = boolean::union_regions(&polys);
                merged_to += r.len();
                r
            } else {
                // Clean each polygon on its own (also fixes self-intersections).
                polys.iter().flat_map(|p| boolean::union_regions(&[p.clone()])).collect()
            };
            let with_holes = regions.iter().filter(|r| r.len() > 1).count();
            let pieces = if opts.split_holes {
                split_holes += with_holes;
                boolean::hole_free_pieces(&regions)
            } else {
                boolean::regions_to_polys(&regions)
            };
            for pc in pieces {
                let pc = boolean::clean(&pc);
                if pc.len() < 3 || signed_area(&pc).abs() < 1e-9 {
                    removed += 1;
                    continue;
                }
                let mut parts = vec![];
                split_large(pc, opts.max_vertices.max(4), &mut parts, 0);
                if parts.len() > 1 {
                    split_big += 1;
                }
                for part in parts {
                    keep.push(Shape { layer, dt, g: poly_geom(part) });
                }
            }
        }
        cell.shapes = keep;
    }
    if opts.merge_overlaps && merged_from != merged_to {
        rep.notes.push(format!("Overlapping shapes merged: {} shapes became {}", merged_from, merged_to));
    }
    if split_holes > 0 {
        rep.notes.push(format!("{} shape(s) with holes split into hole-free pieces", split_holes));
    }
    if split_big > 0 {
        rep.notes.push(format!("{} polygon(s) split to stay under {} vertices", split_big, opts.max_vertices));
    }
    if removed > 0 {
        rep.notes.push(format!("{} empty or degenerate shape(s) removed", removed));
    }

    // 5. Checks that need attention from the user.
    let mut layers: Vec<(u16, u16)> = lib.cells.iter().flat_map(|c| c.shapes.iter().map(|s| (s.layer, s.dt))).collect();
    layers.sort();
    layers.dedup();
    let big: Vec<String> = layers.iter().filter(|(l, d)| *l > 63 || *d > 63).map(|(l, d)| format!("{}/{}", l, d)).collect();
    if !big.is_empty() {
        rep.warnings.push(format!("Layer/datatype above 63 ({}); some writers only accept 0–63", big.join(", ")));
    }
    let bad: Vec<String> = lib.cells.iter().filter(|c| !safe_name(&c.name)).map(|c| c.name.clone()).collect();
    if !bad.is_empty() {
        rep.warnings.push(format!(
            "Cell names longer than 32 characters or with characters other than A–Z, 0–9, _ : {}",
            bad.join(", ")
        ));
    }
    let texts: usize = lib.cells.iter().map(|c| c.shapes.iter().filter(|s| matches!(s.g, Geom::Text { .. })).count()).sum();
    if texts > 0 {
        rep.warnings.push(format!(
            "{} GDS text label(s) are annotations only and will NOT be exposed (use the Text tool's 'as polygons')",
            texts
        ));
    }
    let spl: usize = lib.cells.iter().map(|c| c.shapes.iter().filter(|s| matches!(s.g, Geom::Path { width, .. } if width <= 0.0)).count()).sum();
    if spl > 0 {
        rep.notes.push(format!("{} zero-width path(s) exported as paths — exposed as single-pixel lines (SPL) on Raith", spl));
    }
    let mags: usize = lib.cells.iter().map(|c| c.refs.iter().filter(|r| (r.mag - 1.0).abs() > 1e-12).count()).sum();
    if mags > 0 {
        rep.warnings.push(format!("{} magnified reference(s); check they look right in the Raith software, or flatten", mags));
    }
    if !opts.flatten && opts.merge_overlaps && lib.cells.iter().any(|c| !c.refs.is_empty()) {
        rep.notes.push("Overlaps are merged inside each cell; overlaps between different cell references are not (tick 'Flatten' to merge those too)".into());
    }
    let empty: Vec<String> = lib.cells.iter().filter(|c| c.shapes.is_empty() && c.refs.is_empty()).map(|c| c.name.clone()).collect();
    if !empty.is_empty() {
        rep.warnings.push(format!("Empty cell(s): {}", empty.join(", ")));
    }
    (lib, rep)
}

/// Read the written GDSII bytes back and compare with what was meant to be written.
pub fn verify(expected: &Library, bytes: &[u8]) -> Result<String, String> {
    let back = crate::gds::read_any(bytes).map_err(|e| format!("Re-reading the file failed: {}", e))?;
    compare(expected, &back)
}

/// Compare a library with one read back from a file: cells, shape and reference
/// counts, and extents (text labels excluded, since not all formats keep their size).
pub fn compare(expected: &Library, back: &Library) -> Result<String, String> {
    if back.cells.len() != expected.cells.len() {
        return Err(format!("Cell count differs: wrote {}, read back {}", expected.cells.len(), back.cells.len()));
    }
    let strip = |l: &Library| {
        let mut l = l.clone();
        for i in 0..l.cells.len() {
            if l.cells[i].shapes.iter().any(|s| matches!(s.g, Geom::Text { .. })) {
                l.cell_mut(i).shapes.retain(|s| !matches!(s.g, Geom::Text { .. }));
            }
        }
        l
    };
    let (es, bs) = (strip(expected), strip(back));
    let eb = es.cell_bboxes();
    let bb = bs.cell_bboxes();
    let mut shapes = 0;
    for (i, c) in expected.cells.iter().enumerate() {
        let Some(j) = back.cell_index(&c.name) else {
            return Err(format!("Cell '{}' missing after re-reading", c.name));
        };
        let d = &back.cells[j];
        if d.shapes.len() != c.shapes.len() || d.refs.len() != c.refs.len() {
            return Err(format!(
                "Cell '{}': wrote {} shapes / {} refs, read back {} / {}",
                c.name,
                c.shapes.len(),
                c.refs.len(),
                d.shapes.len(),
                d.refs.len()
            ));
        }
        shapes += c.shapes.len();
        let (a, b) = (eb[i], bb[j]);
        if !a.is_empty() && ((a.min - b.min).len() > 0.003 || (a.max - b.max).len() > 0.003) {
            return Err(format!("Cell '{}' extent changed after re-reading", c.name));
        }
    }
    Ok(format!("Verified: file re-read OK ({} cells, {} shapes, extents match to 1 nm)", back.cells.len(), shapes))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overlaps_merged_and_holes_split() {
        let mut lib = Library::new();
        let c = lib.cell_mut(0);
        c.shapes.push(Shape { layer: 1, dt: 0, g: Geom::Rect { min: p(0., 0.), max: p(10., 10.) } });
        c.shapes.push(Shape { layer: 1, dt: 0, g: Geom::Rect { min: p(5., 5.), max: p(15., 15.) } });
        c.shapes.push(Shape { layer: 2, dt: 0, g: Geom::Circle { c: p(50., 0.), r: 10.0, segs: 400 } });
        c.shapes.push(Shape { layer: 3, dt: 0, g: Geom::Path { pts: vec![p(0., 0.), p(5., 0.)], width: 0.0 } });
        let (out, rep) = prepare(&lib, &ExportOptions::default());
        let s = &out.cells[0].shapes;
        assert_eq!(s.iter().filter(|x| x.layer == 1).count(), 1, "{:?}", rep);
        let circ: Vec<_> = s.iter().filter(|x| x.layer == 2).collect();
        assert!(circ.len() >= 2, "400-gon split under 199 vertices");
        assert!(circ.iter().all(|x| x.g.outline().len() <= 199));
        assert_eq!(s.iter().filter(|x| x.layer == 3).count(), 1);
        let bytes = crate::gds::write(&out).unwrap();
        verify(&out, &bytes).unwrap();
    }
    #[test]
    fn demo_file_round_trip() {
        let lib = crate::cif::read(include_str!("../../examples/demo.cif")).unwrap();
        for flatten in [false, true] {
            let opts = ExportOptions { flatten, ..Default::default() };
            let (out, _) = prepare(&lib, &opts);
            let bytes = crate::gds::write(&out).unwrap();
            verify(&out, &bytes).unwrap();
        }
    }
    #[test]
    fn rotated_array_expanded() {
        let mut lib = Library::new();
        let i = lib.add_cell(Cell::new("A"));
        lib.cell_mut(i).shapes.push(Shape { layer: 1, dt: 0, g: Geom::Rect { min: p(0., 0.), max: p(1., 1.) } });
        let mut r = CellRef::new("A", p(0., 0.));
        r.rot = 90.0;
        r.cols = 3;
        r.rows = 2;
        lib.cell_mut(0).refs.push(r);
        let (out, _) = prepare(&lib, &ExportOptions::default());
        assert_eq!(out.cells[0].refs.len(), 6);
    }
}
