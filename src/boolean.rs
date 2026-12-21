//! Polygon boolean operations (merge / subtract / intersect / XOR) and sizing
//! (grow / shrink), built on the i_overlay engine.
//!
//! Internally MaskLab polygons are single contours. Results with holes are turned
//! into "keyhole" polygons (a zero-width cut joins each hole to the outline), which is
//! how GDSII represents holes. For Raith export, `hole_free_pieces` can instead
//! split shapes with holes into hole-free pieces that abut exactly.

use crate::geom::*;
use crate::model::Geom;
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::float::single::SingleFloatOverlay;
use i_overlay::mesh::float::outline::offset::OutlineOffset;
use i_overlay::mesh::float::style::{LineJoin, OutlineStyle};

/// Output grid (µm). GDS export uses 1 nm.
pub const GRID: f64 = 0.001;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoolOp {
    Union,
    Difference,
    Intersect,
    Xor,
}

impl BoolOp {
    pub fn label(self) -> &'static str {
        match self {
            BoolOp::Union => "Merge (A + B)",
            BoolOp::Difference => "Subtract (A - B)",
            BoolOp::Intersect => "Intersect (A and B)",
            BoolOp::Xor => "XOR (A xor B)",
        }
    }
    fn rule(self) -> OverlayRule {
        match self {
            BoolOp::Union => OverlayRule::Union,
            BoolOp::Difference => OverlayRule::Difference,
            BoolOp::Intersect => OverlayRule::Intersect,
            BoolOp::Xor => OverlayRule::Xor,
        }
    }
}

/// An outline with holes, as produced by the engine (outer CCW, holes CW).
pub type Region = Vec<Vec<P>>;

type C = Vec<[f64; 2]>;

/// The fillable outline of a shape, counter-clockwise, or None (text, zero-width paths).
pub fn geom_contour(g: &Geom) -> Option<Vec<P>> {
    match g {
        Geom::Text { .. } => None,
        Geom::Path { width, .. } if *width <= 0.0 => None,
        _ => {
            let mut o = g.outline();
            o.dedup();
            if o.len() < 3 {
                return None;
            }
            if signed_area(&o) < 0.0 {
                o.reverse();
            }
            Some(o)
        }
    }
}

fn to_c(p: &[P]) -> C {
    p.iter().map(|q| [q.x, q.y]).collect()
}

fn from_c(c: &[[f64; 2]]) -> Vec<P> {
    c.iter().map(|a| p(a[0], a[1])).collect()
}

fn regions_from(shapes: Vec<Vec<C>>) -> Vec<Region> {
    shapes
        .into_iter()
        .map(|s| s.into_iter().map(|c| clean(&from_c(&c))).filter(|c| c.len() >= 3).collect::<Region>())
        .filter(|r: &Region| !r.is_empty())
        .collect()
}

/// Boolean of polygon sets A and B. Overlaps inside each set are merged first.
pub fn boolean_regions(a: &[Vec<P>], b: &[Vec<P>], op: BoolOp) -> Vec<Region> {
    let sa: Vec<C> = a.iter().filter(|c| c.len() >= 3).map(|c| to_c(c)).collect();
    let sb: Vec<C> = b.iter().filter(|c| c.len() >= 3).map(|c| to_c(c)).collect();
    if sa.is_empty() && sb.is_empty() {
        return vec![];
    }
    let res = sa.overlay(&sb, op.rule(), FillRule::NonZero);
    regions_from(res)
}

/// Merge (union) a set of polygons.
pub fn union_regions(a: &[Vec<P>]) -> Vec<Region> {
    let sa: Vec<C> = a.iter().filter(|c| c.len() >= 3).map(|c| to_c(c)).collect();
    if sa.is_empty() {
        return vec![];
    }
    let empty: Vec<C> = vec![];
    regions_from(sa.overlay(&empty, OverlayRule::Subject, FillRule::NonZero))
}

/// Grow (d > 0) or shrink (d < 0) polygons by `d` µm. Overlaps are merged first.
/// `round` gives rounded outer corners; otherwise corners stay sharp (mitred).
pub fn offset_regions(a: &[Vec<P>], d: f64, round: bool) -> Vec<Region> {
    let merged = union_regions(a);
    if d == 0.0 {
        return merged;
    }
    let join = if round { LineJoin::Round(GRID.max(d.abs() * 0.02)) } else { LineJoin::Miter(0.05) };
    let style = OutlineStyle::new(d).line_join(join);
    let mut out = vec![];
    for r in merged {
        let shape: Vec<C> = r.iter().map(|c| to_c(c)).collect();
        out.extend(regions_from(shape.outline(&style)));
    }
    out
}

/// Round to the GDS grid, drop repeated and collinear vertices.
pub fn clean(pts: &[P]) -> Vec<P> {
    let mut v: Vec<P> = pts.iter().map(|q| p((q.x / GRID).round() * GRID, (q.y / GRID).round() * GRID)).collect();
    v.dedup_by(|a, b| (a.x - b.x).abs() < GRID * 0.5 && (a.y - b.y).abs() < GRID * 0.5);
    while v.len() > 1 && (v[0] - v[v.len() - 1]).len() < GRID * 0.5 {
        v.pop();
    }
    // remove collinear points
    let mut changed = true;
    while changed && v.len() > 3 {
        changed = false;
        let n = v.len();
        for i in 0..n {
            let a = v[(i + n - 1) % n];
            let b = v[i];
            let c = v[(i + 1) % n];
            let cr = (b - a).cross(c - b);
            let scale = (b - a).len() * (c - b).len();
            if scale == 0.0 || cr.abs() <= 1e-9 * scale.max(1e-12) && (b - a).dot(c - b) > 0.0 {
                v.remove(i);
                changed = true;
                break;
            }
        }
    }
    v
}

/// Join holes to the outer contour with zero-width cuts, giving one weakly simple polygon.
pub fn keyhole(region: &Region) -> Vec<P> {
    if region.is_empty() {
        return vec![];
    }
    let mut outer = region[0].clone();
    if signed_area(&outer) < 0.0 {
        outer.reverse();
    }
    let mut holes: Vec<Vec<P>> = region[1..]
        .iter()
        .map(|h| {
            let mut h = h.clone();
            if signed_area(&h) > 0.0 {
                h.reverse(); // holes clockwise
            }
            h
        })
        .collect();
    // Process holes from left to right (by their leftmost vertex).
    holes.sort_by(|a, b| {
        let ax = a.iter().map(|q| q.x).fold(f64::INFINITY, f64::min);
        let bx = b.iter().map(|q| q.x).fold(f64::INFINITY, f64::min);
        ax.partial_cmp(&bx).unwrap_or(std::cmp::Ordering::Equal)
    });
    for k in 0..holes.len() {
        let hole = &holes[k];
        // leftmost vertex of the hole
        let (hi, h) = hole
            .iter()
            .enumerate()
            .min_by(|a, b| a.1.x.partial_cmp(&b.1.x).unwrap().then(a.1.y.partial_cmp(&b.1.y).unwrap()))
            .map(|(i, q)| (i, *q))
            .unwrap();
        // Edges that the bridge must not cross: current outer and the remaining holes.
        let mut edges: Vec<(P, P)> = vec![];
        for c in std::iter::once(&outer).chain(holes[k..].iter()) {
            for i in 0..c.len() {
                edges.push((c[i], c[(i + 1) % c.len()]));
            }
        }
        // Candidate outer vertices, nearest first, preferring those to the left.
        let mut cand: Vec<(f64, usize)> = outer
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let d = (*v - h).len() + if v.x > h.x { 1e6 } else { 0.0 };
                (d, i)
            })
            .collect();
        cand.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        let mut chosen = cand[0].1;
        for &(_, vi) in &cand {
            let v = outer[vi];
            let blocked = edges.iter().any(|(a, b)| {
                if *a == v || *b == v || *a == h || *b == h {
                    return false;
                }
                segments_cross(h, v, *a, *b)
            });
            if !blocked {
                chosen = vi;
                break;
            }
        }
        let v = outer[chosen];
        let mut merged = Vec::with_capacity(outer.len() + hole.len() + 2);
        merged.extend_from_slice(&outer[..=chosen]);
        for j in 0..hole.len() {
            merged.push(hole[(hi + j) % hole.len()]);
        }
        merged.push(h);
        merged.push(v);
        merged.extend_from_slice(&outer[chosen + 1..]);
        outer = merged;
    }
    outer
}

fn orient(a: P, b: P, c: P) -> f64 {
    (b - a).cross(c - a)
}

/// Proper intersection of segments p1-p2 and q1-q2 (touching counts as crossing).
pub fn segments_cross(p1: P, p2: P, q1: P, q2: P) -> bool {
    let d1 = orient(q1, q2, p1);
    let d2 = orient(q1, q2, p2);
    let d3 = orient(p1, p2, q1);
    let d4 = orient(p1, p2, q2);
    if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0)) && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0)) {
        return true;
    }
    let on = |a: P, b: P, c: P| {
        orient(a, b, c).abs() < 1e-12 && c.x >= a.x.min(b.x) && c.x <= a.x.max(b.x) && c.y >= a.y.min(b.y) && c.y <= a.y.max(b.y)
    };
    on(q1, q2, p1) || on(q1, q2, p2) || on(p1, p2, q1) || on(p1, p2, q2)
}

/// Regions -> single-contour polygons (holes joined by keyhole cuts).
pub fn regions_to_polys(rs: &[Region]) -> Vec<Vec<P>> {
    rs.iter().map(|r| if r.len() == 1 { r[0].clone() } else { keyhole(r) }).filter(|p| p.len() >= 3).collect()
}

/// Split regions that contain holes into hole-free pieces, by cutting vertically
/// through each hole. Pieces share edges exactly (no gaps, no overlaps).
pub fn hole_free_pieces(rs: &[Region]) -> Vec<Vec<P>> {
    let mut out = vec![];
    let mut stack: Vec<Region> = rs.to_vec();
    let mut guard = 0;
    while let Some(r) = stack.pop() {
        guard += 1;
        if r.len() == 1 || guard > 100_000 {
            out.push(if r.len() == 1 { r[0].clone() } else { keyhole(&r) });
            continue;
        }
        let bb = BBox::from_pts(&r[0]);
        let hb = BBox::from_pts(&r[1]);
        let mut x = ((hb.min.x + hb.max.x) / 2.0 / GRID).round() * GRID;
        if x <= hb.min.x || x >= hb.max.x {
            x = (hb.min.x + hb.max.x) / 2.0;
        }
        let m = 1.0 + bb.w() + bb.h();
        let left = vec![p(bb.min.x - m, bb.min.y - m), p(x, bb.min.y - m), p(x, bb.max.y + m), p(bb.min.x - m, bb.max.y + m)];
        let right = vec![p(x, bb.min.y - m), p(bb.max.x + m, bb.min.y - m), p(bb.max.x + m, bb.max.y + m), p(x, bb.max.y + m)];
        let shape: Vec<C> = r.iter().map(|c| to_c(c)).collect();
        for half in [left, right] {
            let res = shape.overlay(&to_c(&half), OverlayRule::Intersect, FillRule::NonZero);
            stack.extend(regions_from(res));
        }
    }
    out
}

pub fn region_area(r: &Region) -> f64 {
    r.iter().map(|c| signed_area(c)).sum::<f64>().abs()
}

/// Does a closed contour cross itself? (Touching vertices of keyhole cuts are allowed.)
pub fn self_intersects(pts: &[P]) -> bool {
    let n = pts.len();
    if n < 4 || n > 4000 {
        return false;
    }
    for i in 0..n {
        let (a, b) = (pts[i], pts[(i + 1) % n]);
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let (c, d) = (pts[j], pts[(j + 1) % n]);
            if a == c || a == d || b == c || b == d {
                continue;
            }
            // strict crossing only
            let d1 = orient(c, d, a);
            let d2 = orient(c, d, b);
            let d3 = orient(a, b, c);
            let d4 = orient(a, b, d);
            if ((d1 > 0.0 && d2 < 0.0) || (d1 < 0.0 && d2 > 0.0)) && ((d3 > 0.0 && d4 < 0.0) || (d3 < 0.0 && d4 > 0.0)) {
                return true;
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sq(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<P> {
        vec![p(x0, y0), p(x1, y0), p(x1, y1), p(x0, y1)]
    }
    fn total_area(rs: &[Region]) -> f64 {
        rs.iter().map(region_area).sum()
    }
    #[test]
    fn union_and_subtract() {
        let u = union_regions(&[sq(0., 0., 2., 2.), sq(1., 1., 3., 3.)]);
        assert_eq!(u.len(), 1);
        assert!((total_area(&u) - 7.0).abs() < 1e-6);
        let d = boolean_regions(&[sq(0., 0., 4., 4.)], &[sq(1., 1., 3., 3.)], BoolOp::Difference);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].len(), 2, "ring has a hole");
        assert!((total_area(&d) - 12.0).abs() < 1e-6);
        // keyhole keeps the area
        let k = keyhole(&d[0]);
        assert!((signed_area(&k).abs() - 12.0).abs() < 1e-6, "{}", signed_area(&k));
        // hole-free split keeps the area and has no holes
        let pieces = hole_free_pieces(&d);
        assert!(pieces.len() >= 2);
        let a: f64 = pieces.iter().map(|c| signed_area(c).abs()).sum();
        assert!((a - 12.0).abs() < 1e-6);
        let i = boolean_regions(&[sq(0., 0., 2., 2.)], &[sq(1., 1., 3., 3.)], BoolOp::Intersect);
        assert!((total_area(&i) - 1.0).abs() < 1e-6);
        let x = boolean_regions(&[sq(0., 0., 2., 2.)], &[sq(1., 1., 3., 3.)], BoolOp::Xor);
        assert!((total_area(&x) - 6.0).abs() < 1e-6);
    }
    #[test]
    fn grow_shrink() {
        let g = offset_regions(&[sq(0., 0., 10., 4.)], 0.5, false);
        assert!((total_area(&g) - 11.0 * 5.0).abs() < 1e-3, "{}", total_area(&g));
        let s = offset_regions(&[sq(0., 0., 10., 4.)], -0.5, false);
        assert!((total_area(&s) - 9.0 * 3.0).abs() < 1e-3, "{}", total_area(&s));
        let gone = offset_regions(&[sq(0., 0., 10., 0.8)], -0.5, false);
        assert!(total_area(&gone) < 1e-6);
    }
    #[test]
    fn keyhole_multi() {
        let d = boolean_regions(&[sq(0., 0., 10., 4.)], &[sq(1., 1., 3., 3.), sq(5., 1., 7., 3.)], BoolOp::Difference);
        assert_eq!(d[0].len(), 3);
        let k = keyhole(&d[0]);
        assert!((signed_area(&k).abs() - (40.0 - 8.0)).abs() < 1e-6);
        assert!(!self_intersects(&k));
    }
}
