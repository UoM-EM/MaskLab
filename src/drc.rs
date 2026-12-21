//! Design-rule check: minimum width, minimum spacing, tiny shapes, sharp angles,
//! self-intersections, vertex counts, write-field boundary crossings.

use crate::boolean::{self, Region};
use crate::geom::*;
use crate::model::*;
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct DrcParams {
    pub min_width: f64,
    pub min_space: f64,
    pub min_angle_deg: f64,
    pub max_vertices: usize,
    pub write_field: Option<(f64, P)>,
}

impl Default for DrcParams {
    fn default() -> Self {
        DrcParams { min_width: 0.05, min_space: 0.05, min_angle_deg: 30.0, max_vertices: 199, write_field: None }
    }
}

#[derive(Clone, Debug)]
pub struct Issue {
    pub kind: &'static str,
    pub layer: (u16, u16),
    pub at: BBox,
    pub detail: String,
}

/// Check the flattened geometry of `cell`. Stops after `limit` issues.
pub fn run(lib: &Library, cell: usize, prm: &DrcParams, limit: usize) -> Vec<Issue> {
    let mut shapes = vec![];
    lib.flatten_into(cell, &Xf::ID, 0, &mut shapes);
    let mut issues: Vec<Issue> = vec![];
    let push = |i: Issue, issues: &mut Vec<Issue>| {
        if issues.len() < limit {
            issues.push(i);
        }
    };
    let mut by_layer: BTreeMap<(u16, u16), Vec<Vec<P>>> = BTreeMap::new();
    for s in &shapes {
        let key = (s.layer, s.dt);
        if let Geom::Polygon { pts } = &s.g {
            if boolean::self_intersects(pts) {
                push(Issue { kind: "Self-intersecting polygon", layer: key, at: s.g.bbox(), detail: "outline crosses itself".into() }, &mut issues);
            }
            // sharp angles
            let n = pts.len();
            for i in 0..n {
                let a = pts[(i + n - 1) % n];
                let b = pts[i];
                let c = pts[(i + 1) % n];
                let (d1, d2) = ((a - b).norm(), (c - b).norm());
                if (a - b).len() == 0.0 || (c - b).len() == 0.0 {
                    continue;
                }
                let ang = d1.dot(d2).clamp(-1.0, 1.0).acos().to_degrees();
                if ang > 0.01 && ang < prm.min_angle_deg {
                    push(
                        Issue { kind: "Sharp angle", layer: key, at: BBox::from_corners(b, b).expand(0.01), detail: format!("{:.1}°", ang) },
                        &mut issues,
                    );
                }
            }
        }
        let o = s.g.outline();
        if o.len() > prm.max_vertices {
            push(Issue { kind: "Too many vertices", layer: key, at: s.g.bbox(), detail: format!("{} vertices", o.len()) }, &mut issues);
        }
        if let Some((wf, origin)) = prm.write_field {
            let b = s.g.bbox();
            let crosses = |lo: f64, hi: f64, o: f64| {
                let k0 = ((lo - o) / wf).floor();
                let k1 = ((hi - o) / wf - 1e-9).floor();
                k1 > k0 && (hi - lo) > 1e-9
            };
            if !b.is_empty() && (crosses(b.min.x, b.max.x, origin.x) || crosses(b.min.y, b.max.y, origin.y)) {
                push(Issue { kind: "Crosses write-field boundary", layer: key, at: b, detail: "stitching error risk".into() }, &mut issues);
            }
        }
        if let Some(c) = boolean::geom_contour(&s.g) {
            by_layer.entry(key).or_default().push(c);
        }
    }
    for (key, polys) in by_layer {
        let merged: Vec<Region> = boolean::union_regions(&polys);
        // minimum width: parts removed by an opening (shrink then grow) are too narrow
        if prm.min_width > 0.0 {
            let h = prm.min_width / 2.0 * 0.999;
            for r in &merged {
                let shrunk = boolean::offset_regions(&boolean::regions_to_polys(&[r.clone()]), -h, false);
                let opened = boolean::offset_regions(&boolean::regions_to_polys(&shrunk), h, false);
                let thin = boolean::boolean_regions(&boolean::regions_to_polys(&[r.clone()]), &boolean::regions_to_polys(&opened), boolean::BoolOp::Difference);
                for t in thin {
                    let a = boolean::region_area(&t);
                    let bb = BBox::from_pts(&t[0]);
                    if a > (prm.min_width * prm.min_width * 0.05).max(1e-6) {
                        push(Issue { kind: "Narrower than min width", layer: key, at: bb, detail: format!("< {} µm", prm.min_width) }, &mut issues);
                    }
                }
                let b = BBox::from_pts(&r[0]);
                if b.w() < prm.min_width && b.h() < prm.min_width {
                    push(Issue { kind: "Tiny shape", layer: key, at: b, detail: format!("{:.4} × {:.4} µm", b.w(), b.h()) }, &mut issues);
                }
            }
        }
        // minimum spacing: grow each merged region by half the spacing; any overlap is a violation
        if prm.min_space > 0.0 && merged.len() > 1 && merged.len() < 3000 {
            let h = prm.min_space / 2.0 * 0.999;
            let grown: Vec<(BBox, Vec<Vec<P>>)> = merged
                .iter()
                .map(|r| {
                    let g = boolean::regions_to_polys(&boolean::offset_regions(&boolean::regions_to_polys(&[r.clone()]), h, false));
                    (BBox::from_pts(&r[0]).expand(h), g)
                })
                .collect();
            for i in 0..grown.len() {
                for j in i + 1..grown.len() {
                    if !grown[i].0.intersects(&grown[j].0) {
                        continue;
                    }
                    let x = boolean::boolean_regions(&grown[i].1, &grown[j].1, boolean::BoolOp::Intersect);
                    if let Some(r) = x.first() {
                        push(
                            Issue { kind: "Gap below min spacing", layer: key, at: BBox::from_pts(&r[0]), detail: format!("< {} µm", prm.min_space) },
                            &mut issues,
                        );
                    }
                }
            }
        }
    }
    let texts = shapes.iter().filter(|s| matches!(s.g, Geom::Text { .. })).count();
    if texts > 0 {
        issues.push(Issue {
            kind: "Text labels (not exposed)",
            layer: (0, 0),
            at: BBox::empty(),
            detail: format!("{} GDS text label(s); use polygon text to expose", texts),
        });
    }
    issues
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn finds_width_and_space() {
        let mut lib = Library::new();
        let c = lib.cell_mut(0);
        c.shapes.push(Shape { layer: 1, dt: 0, g: Geom::Rect { min: p(0., 0.), max: p(10., 0.03) } }); // too thin
        c.shapes.push(Shape { layer: 1, dt: 0, g: Geom::Rect { min: p(0., 1.), max: p(5., 2.) } });
        c.shapes.push(Shape { layer: 1, dt: 0, g: Geom::Rect { min: p(5.02, 1.), max: p(8., 2.) } }); // 20 nm gap
        let is = run(&lib, 0, &DrcParams::default(), 100);
        assert!(is.iter().any(|i| i.kind == "Narrower than min width"), "{:?}", is);
        assert!(is.iter().any(|i| i.kind == "Gap below min spacing"), "{:?}", is);
    }
}
