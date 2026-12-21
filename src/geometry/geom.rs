//! Basic 2D geometry: points, affine transforms, bounding boxes, triangulation.
//! All design coordinates are in micrometres (f64).

use serde::{Deserialize, Serialize};
use std::ops::{Add, Mul, Neg, Sub};

#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct P {
    pub x: f64,
    pub y: f64,
}

pub const fn p(x: f64, y: f64) -> P {
    P { x, y }
}

impl Add for P {
    type Output = P;
    fn add(self, o: P) -> P {
        p(self.x + o.x, self.y + o.y)
    }
}
impl Sub for P {
    type Output = P;
    fn sub(self, o: P) -> P {
        p(self.x - o.x, self.y - o.y)
    }
}
impl Mul<f64> for P {
    type Output = P;
    fn mul(self, s: f64) -> P {
        p(self.x * s, self.y * s)
    }
}
impl Neg for P {
    type Output = P;
    fn neg(self) -> P {
        p(-self.x, -self.y)
    }
}

impl P {
    pub fn len(self) -> f64 {
        self.x.hypot(self.y)
    }
    pub fn dot(self, o: P) -> f64 {
        self.x * o.x + self.y * o.y
    }
    pub fn cross(self, o: P) -> f64 {
        self.x * o.y - self.y * o.x
    }
    pub fn norm(self) -> P {
        let l = self.len();
        if l > 0.0 { self * (1.0 / l) } else { self }
    }
    pub fn perp(self) -> P {
        p(-self.y, self.x)
    }
}

/// Affine transform: x' = a*x + b*y + c ; y' = d*x + e*y + f
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Xf {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub e: f64,
    pub f: f64,
}

impl Default for Xf {
    fn default() -> Self {
        Xf::ID
    }
}

impl Xf {
    pub const ID: Xf = Xf { a: 1.0, b: 0.0, c: 0.0, d: 0.0, e: 1.0, f: 0.0 };

    pub fn translate(t: P) -> Xf {
        Xf { c: t.x, f: t.y, ..Xf::ID }
    }
    pub fn apply(&self, q: P) -> P {
        p(self.a * q.x + self.b * q.y + self.c, self.d * q.x + self.e * q.y + self.f)
    }
    pub fn apply_vec(&self, q: P) -> P {
        p(self.a * q.x + self.b * q.y, self.d * q.x + self.e * q.y)
    }
    /// Returns the transform that applies `inner` first, then `self`.
    pub fn after(&self, i: &Xf) -> Xf {
        Xf {
            a: self.a * i.a + self.b * i.d,
            b: self.a * i.b + self.b * i.e,
            c: self.a * i.c + self.b * i.f + self.c,
            d: self.d * i.a + self.e * i.d,
            e: self.d * i.b + self.e * i.e,
            f: self.d * i.c + self.e * i.f + self.f,
        }
    }
    pub fn det(&self) -> f64 {
        self.a * self.e - self.b * self.d
    }
    pub fn inverse(&self) -> Xf {
        let det = self.det();
        let ia = self.e / det;
        let ib = -self.b / det;
        let id = -self.d / det;
        let ie = self.a / det;
        Xf { a: ia, b: ib, c: -(ia * self.c + ib * self.f), d: id, e: ie, f: -(id * self.c + ie * self.f) }
    }
    /// GDSII-style placement: mirror about x axis, then magnify, rotate (deg, CCW), translate.
    pub fn placement(origin: P, rot_deg: f64, mirror: bool, mag: f64) -> Xf {
        let (s, c) = rot_deg.to_radians().sin_cos();
        let m = if mirror { -1.0 } else { 1.0 };
        Xf { a: mag * c, b: -mag * s * m, c: origin.x, d: mag * s, e: mag * c * m, f: origin.y }
    }
    /// Inverse of `placement` for similarity transforms: (origin, rot_deg, mirror, mag)
    pub fn decompose(&self) -> (P, f64, bool, f64) {
        let det = self.det();
        let mag = det.abs().sqrt();
        let mut rot = self.d.atan2(self.a).to_degrees();
        rot = (rot * 1e9).round() / 1e9;
        if rot < 0.0 {
            rot += 360.0;
        }
        if rot >= 360.0 {
            rot -= 360.0;
        }
        (p(self.c, self.f), rot, det < 0.0, mag)
    }
    pub fn rotation_about(c: P, deg: f64) -> Xf {
        Xf::translate(c).after(&Xf::placement(p(0.0, 0.0), deg, false, 1.0)).after(&Xf::translate(-c))
    }
    /// Mirror left-right (x -> -x) about vertical line through c (horizontal = true) or
    /// top-bottom about horizontal line through c.
    pub fn mirror_about(c: P, horizontal: bool) -> Xf {
        let m = if horizontal { Xf { a: -1.0, ..Xf::ID } } else { Xf { e: -1.0, ..Xf::ID } };
        Xf::translate(c).after(&m).after(&Xf::translate(-c))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BBox {
    pub min: P,
    pub max: P,
}

impl BBox {
    pub fn empty() -> BBox {
        BBox { min: p(f64::INFINITY, f64::INFINITY), max: p(f64::NEG_INFINITY, f64::NEG_INFINITY) }
    }
    pub fn from_pts(pts: &[P]) -> BBox {
        let mut b = BBox::empty();
        for q in pts {
            b.add(*q);
        }
        b
    }
    pub fn from_corners(a: P, b: P) -> BBox {
        BBox { min: p(a.x.min(b.x), a.y.min(b.y)), max: p(a.x.max(b.x), a.y.max(b.y)) }
    }
    pub fn is_empty(&self) -> bool {
        self.min.x > self.max.x || self.min.y > self.max.y
    }
    pub fn add(&mut self, q: P) {
        self.min.x = self.min.x.min(q.x);
        self.min.y = self.min.y.min(q.y);
        self.max.x = self.max.x.max(q.x);
        self.max.y = self.max.y.max(q.y);
    }
    pub fn union(&mut self, o: &BBox) {
        if !o.is_empty() {
            self.add(o.min);
            self.add(o.max);
        }
    }
    pub fn transformed(&self, xf: &Xf) -> BBox {
        if self.is_empty() {
            return *self;
        }
        BBox::from_pts(&[
            xf.apply(self.min),
            xf.apply(self.max),
            xf.apply(p(self.min.x, self.max.y)),
            xf.apply(p(self.max.x, self.min.y)),
        ])
    }
    pub fn translated(&self, d: P) -> BBox {
        if self.is_empty() {
            return *self;
        }
        BBox { min: self.min + d, max: self.max + d }
    }
    pub fn expand(&self, m: f64) -> BBox {
        BBox { min: self.min - p(m, m), max: self.max + p(m, m) }
    }
    pub fn contains(&self, q: P) -> bool {
        q.x >= self.min.x && q.x <= self.max.x && q.y >= self.min.y && q.y <= self.max.y
    }
    pub fn contains_box(&self, o: &BBox) -> bool {
        !o.is_empty() && self.contains(o.min) && self.contains(o.max)
    }
    pub fn intersects(&self, o: &BBox) -> bool {
        !(o.min.x > self.max.x || o.max.x < self.min.x || o.min.y > self.max.y || o.max.y < self.min.y)
    }
    pub fn center(&self) -> P {
        (self.min + self.max) * 0.5
    }
    pub fn w(&self) -> f64 {
        self.max.x - self.min.x
    }
    pub fn h(&self) -> f64 {
        self.max.y - self.min.y
    }
}

pub fn signed_area(pts: &[P]) -> f64 {
    let n = pts.len();
    let mut a = 0.0;
    for i in 0..n {
        let j = (i + 1) % n;
        a += pts[i].cross(pts[j]);
    }
    a * 0.5
}

pub fn is_convex(pts: &[P]) -> bool {
    let n = pts.len();
    if n < 4 {
        return true;
    }
    let mut sign = 0.0f64;
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        let c = pts[(i + 2) % n];
        let cr = (b - a).cross(c - b);
        if cr.abs() < 1e-18 {
            continue;
        }
        if sign == 0.0 {
            sign = cr.signum();
        } else if cr.signum() != sign {
            return false;
        }
    }
    true
}

fn point_in_tri(q: P, a: P, b: P, c: P) -> bool {
    // Inclusive of edges (so a reflex vertex touching the candidate ear blocks it),
    // but points coincident with the triangle's own corners are ignored.
    if q == a || q == b || q == c {
        return false;
    }
    (b - a).cross(q - a) >= 0.0 && (c - b).cross(q - b) >= 0.0 && (a - c).cross(q - c) >= 0.0
}

/// Ear-clipping triangulation of a simple polygon. Returns index triples.
pub fn triangulate(pts: &[P]) -> Vec<[usize; 3]> {
    let n = pts.len();
    if n < 3 {
        return vec![];
    }
    if is_convex(pts) {
        return (1..n - 1).map(|i| [0, i, i + 1]).collect();
    }
    let mut idx: Vec<usize> = (0..n).collect();
    if signed_area(pts) < 0.0 {
        idx.reverse();
    }
    let mut tris = Vec::with_capacity(n);
    let mut i = 0usize;
    let mut fails = 0usize;
    while idx.len() > 3 {
        let m = idx.len();
        i %= m;
        let a = idx[(i + m - 1) % m];
        let b = idx[i];
        let c = idx[(i + 1) % m];
        let (pa, pb, pc) = (pts[a], pts[b], pts[c]);
        let mut ear = (pb - pa).cross(pc - pb) > 0.0;
        if ear {
            for &j in &idx {
                if j == a || j == b || j == c {
                    continue;
                }
                if point_in_tri(pts[j], pa, pb, pc) {
                    ear = false;
                    break;
                }
            }
        }
        if ear {
            tris.push([a, b, c]);
            idx.remove(i);
            fails = 0;
        } else {
            i += 1;
            fails += 1;
            if fails > m {
                // Degenerate / self-intersecting: fall back to a fan.
                for k in 1..idx.len() - 1 {
                    tris.push([idx[0], idx[k], idx[k + 1]]);
                }
                return tris;
            }
        }
    }
    tris.push([idx[0], idx[1], idx[2]]);
    tris
}

pub fn point_in_poly(q: P, pts: &[P]) -> bool {
    let n = pts.len();
    let mut inside = false;
    let mut j = n.wrapping_sub(1);
    for i in 0..n {
        let (a, b) = (pts[i], pts[j]);
        if (a.y > q.y) != (b.y > q.y) && q.x < (b.x - a.x) * (q.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

pub fn seg_dist(q: P, a: P, b: P) -> f64 {
    let ab = b - a;
    let l2 = ab.dot(ab);
    if l2 == 0.0 {
        return (q - a).len();
    }
    let t = ((q - a).dot(ab) / l2).clamp(0.0, 1.0);
    (q - (a + ab * t)).len()
}

pub fn circle_pts(c: P, r: f64, segs: u32) -> Vec<P> {
    let n = segs.max(3);
    (0..n)
        .map(|i| {
            let t = std::f64::consts::TAU * i as f64 / n as f64;
            p(c.x + r * t.cos(), c.y + r * t.sin())
        })
        .collect()
}

/// Outline polygon of a path (flush ends, mitred joins).
pub fn path_outline(pts: &[P], width: f64) -> Vec<P> {
    let mut q: Vec<P> = Vec::with_capacity(pts.len());
    for &pt in pts {
        if q.last().map_or(true, |l: &P| (*l - pt).len() > 1e-12) {
            q.push(pt);
        }
    }
    let n = q.len();
    if n < 2 {
        return vec![];
    }
    let hw = width * 0.5;
    let mut left = Vec::with_capacity(n);
    let mut right = Vec::with_capacity(n);
    for i in 0..n {
        let off = if i == 0 {
            (q[1] - q[0]).norm().perp() * hw
        } else if i == n - 1 {
            (q[n - 1] - q[n - 2]).norm().perp() * hw
        } else {
            let n1 = (q[i] - q[i - 1]).norm().perp();
            let n2 = (q[i + 1] - q[i]).norm().perp();
            let m = (n1 + n2).norm();
            let cosang = m.dot(n1).max(0.25);
            m * (hw / cosang)
        };
        left.push(q[i] + off);
        right.push(q[i] - off);
    }
    right.reverse();
    left.extend(right);
    left
}

/// Sutherland–Hodgman clip of a polygon against an axis-aligned box.
pub fn clip_poly(pts: &[P], b: &BBox) -> Vec<P> {
    let mut out: Vec<P> = pts.to_vec();
    for edge in 0..4 {
        if out.is_empty() {
            break;
        }
        let inp = std::mem::take(&mut out);
        let inside = |q: P| match edge {
            0 => q.x >= b.min.x,
            1 => q.x <= b.max.x,
            2 => q.y >= b.min.y,
            _ => q.y <= b.max.y,
        };
        let isect = |a: P, c: P| -> P {
            let t = match edge {
                0 => (b.min.x - a.x) / (c.x - a.x),
                1 => (b.max.x - a.x) / (c.x - a.x),
                2 => (b.min.y - a.y) / (c.y - a.y),
                _ => (b.max.y - a.y) / (c.y - a.y),
            };
            a + (c - a) * t
        };
        let n = inp.len();
        for i in 0..n {
            let cur = inp[i];
            let prev = inp[(i + n - 1) % n];
            match (inside(prev), inside(cur)) {
                (true, true) => out.push(cur),
                (true, false) => out.push(isect(prev, cur)),
                (false, true) => {
                    out.push(isect(prev, cur));
                    out.push(cur);
                }
                _ => {}
            }
        }
    }
    out
}

/// Least-squares similarity fit (rotation + uniform scale + translation) from image
/// pixel coordinates (u, v; v pointing down) to design coordinates.
/// `mirrored` = the image is a mirror image of the sample.
pub fn fit_similarity(pairs: &[(P, P)], mirrored: bool) -> Option<Xf> {
    if pairs.len() < 2 {
        return None;
    }
    let sigma = if mirrored { 1.0 } else { -1.0 };
    let n = pairs.len() as f64;
    let zs: Vec<P> = pairs.iter().map(|(u, _)| p(u.x, sigma * u.y)).collect();
    let zm = zs.iter().fold(p(0.0, 0.0), |a, b| a + *b) * (1.0 / n);
    let wm = pairs.iter().fold(p(0.0, 0.0), |a, b| a + b.1) * (1.0 / n);
    let (mut sr, mut si, mut den) = (0.0, 0.0, 0.0);
    for (z, (_, w)) in zs.iter().zip(pairs) {
        let zc = *z - zm;
        let wc = *w - wm;
        sr += zc.x * wc.x + zc.y * wc.y;
        si += zc.x * wc.y - zc.y * wc.x;
        den += zc.dot(zc);
    }
    if den <= 0.0 {
        return None;
    }
    sr /= den;
    si /= den;
    let tx = wm.x - (sr * zm.x - si * zm.y);
    let ty = wm.y - (si * zm.x + sr * zm.y);
    Some(Xf { a: sr, b: -si * sigma, c: tx, d: si, e: sr * sigma, f: ty })
}

/// Least-squares general affine fit (needs >= 3 non-collinear pairs).
pub fn fit_affine(pairs: &[(P, P)]) -> Option<Xf> {
    if pairs.len() < 3 {
        return None;
    }
    let mut m = [[0.0f64; 3]; 3];
    let mut rx = [0.0f64; 3];
    let mut ry = [0.0f64; 3];
    for (u, w) in pairs {
        let v = [u.x, u.y, 1.0];
        for i in 0..3 {
            for j in 0..3 {
                m[i][j] += v[i] * v[j];
            }
            rx[i] += v[i] * w.x;
            ry[i] += v[i] * w.y;
        }
    }
    let det3 = |m: &[[f64; 3]; 3]| {
        m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1]) - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
            + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
    };
    let d = det3(&m);
    if d.abs() < 1e-12 {
        return None;
    }
    let solve = |r: &[f64; 3]| -> [f64; 3] {
        let mut out = [0.0; 3];
        for k in 0..3 {
            let mut mk = m;
            for i in 0..3 {
                mk[i][k] = r[i];
            }
            out[k] = det3(&mk) / d;
        }
        out
    };
    let sx = solve(&rx);
    let sy = solve(&ry);
    Some(Xf { a: sx[0], b: sx[1], c: sx[2], d: sy[0], e: sy[1], f: sy[2] })
}

pub fn rms_residual(xf: &Xf, pairs: &[(P, P)]) -> f64 {
    if pairs.is_empty() {
        return 0.0;
    }
    let s: f64 = pairs.iter().map(|(u, w)| { let d = xf.apply(*u) - *w; d.dot(d) }).sum();
    (s / pairs.len() as f64).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn similarity_roundtrip() {
        let truth = Xf { a: 0.5, b: 0.2, c: 10.0, d: 0.2, e: -0.5, f: 3.0 }; // rot+scale, y flipped
        let pairs: Vec<(P, P)> = [p(0.0, 0.0), p(100.0, 20.0), p(30.0, 80.0)]
            .iter()
            .map(|u| (*u, truth.apply(*u)))
            .collect();
        let f = fit_similarity(&pairs, false).unwrap();
        assert!(rms_residual(&f, &pairs) < 1e-9);
        let a = fit_affine(&pairs).unwrap();
        assert!(rms_residual(&a, &pairs) < 1e-9);
    }
    #[test]
    fn triangulate_concave() {
        let l = vec![p(0., 0.), p(2., 0.), p(2., 1.), p(1., 1.), p(1., 2.), p(0., 2.)];
        let t = triangulate(&l);
        assert_eq!(t.len(), 4);
        let area: f64 = t.iter().map(|t| signed_area(&[l[t[0]], l[t[1]], l[t[2]]]).abs()).sum();
        assert!((area - 3.0).abs() < 1e-9);
    }
    #[test]
    fn placement_decompose() {
        let x = Xf::placement(p(3.0, 4.0), 90.0, true, 2.0);
        let (o, r, m, g) = x.decompose();
        assert_eq!(o, p(3.0, 4.0));
        assert!((r - 90.0).abs() < 1e-9 && m && (g - 2.0).abs() < 1e-12);
    }
}
