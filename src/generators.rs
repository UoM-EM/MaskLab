//! Parametric pattern generators for e-beam lithography.
//! Every generator returns shapes relative to a placement point; `layer2`
//! is used by generators with two layers (e.g. vernier).

use crate::boolean;
use crate::geom::*;
use crate::model::Geom;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GenKind {
    Cross,
    MarkerSet,
    SquareMarker,
    Ring,
    Arc,
    PadTaper,
    RoundedRect,
    Vernier,
    Resolution,
}

impl GenKind {
    pub const ALL: [GenKind; 9] = [
        GenKind::Cross,
        GenKind::MarkerSet,
        GenKind::SquareMarker,
        GenKind::Ring,
        GenKind::Arc,
        GenKind::PadTaper,
        GenKind::RoundedRect,
        GenKind::Vernier,
        GenKind::Resolution,
    ];
    pub fn label(self) -> &'static str {
        match self {
            GenKind::Cross => "Alignment cross",
            GenKind::MarkerSet => "Marker set (4 crosses / squares)",
            GenKind::SquareMarker => "Square marker",
            GenKind::Ring => "Ring",
            GenKind::Arc => "Arc segment",
            GenKind::PadTaper => "Contact pad + taper + lead",
            GenKind::RoundedRect => "Rounded rectangle",
            GenKind::Vernier => "Vernier (2 layers)",
            GenKind::Resolution => "Resolution test (gratings)",
        }
    }
}

#[derive(Clone, Debug)]
pub struct GenParams {
    pub kind: GenKind,
    // cross / marker
    pub size: f64,
    pub arm_width: f64,
    pub marker_pitch_x: f64,
    pub marker_pitch_y: f64,
    pub marker_square: bool,
    // ring / arc
    pub r_in: f64,
    pub r_out: f64,
    pub start_deg: f64,
    pub end_deg: f64,
    pub segs: u32,
    // pad + taper
    pub pad_w: f64,
    pub pad_h: f64,
    pub taper_len: f64,
    pub lead_w: f64,
    pub lead_len: f64,
    pub angle_deg: f64,
    // rounded rect
    pub rr_w: f64,
    pub rr_h: f64,
    pub radius: f64,
    // vernier
    pub v_lines: u32,
    pub v_width: f64,
    pub v_pitch: f64,
    pub v_step: f64,
    pub v_len: f64,
    // resolution
    pub widths: String,
    pub lines: u32,
    pub line_len: f64,
}

impl Default for GenParams {
    fn default() -> Self {
        GenParams {
            kind: GenKind::Cross,
            size: 20.0,
            arm_width: 2.0,
            marker_pitch_x: 1000.0,
            marker_pitch_y: 1000.0,
            marker_square: false,
            r_in: 5.0,
            r_out: 8.0,
            start_deg: 0.0,
            end_deg: 90.0,
            segs: 128,
            pad_w: 100.0,
            pad_h: 100.0,
            taper_len: 50.0,
            lead_w: 2.0,
            lead_len: 30.0,
            angle_deg: 0.0,
            rr_w: 20.0,
            rr_h: 10.0,
            radius: 2.0,
            v_lines: 11,
            v_width: 1.0,
            v_pitch: 4.0,
            v_step: 0.05,
            v_len: 10.0,
            widths: "0.05, 0.1, 0.2, 0.5, 1".into(),
            lines: 5,
            line_len: 5.0,
        }
    }
}

/// (use second layer?, geometry)
pub type GenOut = Vec<(bool, Geom)>;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> Geom {
    let b = BBox::from_corners(p(x0, y0), p(x1, y1));
    Geom::Rect { min: b.min, max: b.max }
}

/// A plus-shaped cross as ONE polygon (no overlap -> no double dose in the centre).
pub fn cross_poly(c: P, size: f64, w: f64) -> Vec<P> {
    let (a, h) = (size / 2.0, w / 2.0);
    [
        (h, h), (a, h), (a, -h), (h, -h), (h, -a), (-h, -a), (-h, -h), (-a, -h), (-a, h), (-h, h), (-h, a), (h, a),
    ]
    .iter()
    .map(|(x, y)| p(c.x + x, c.y + y))
    .collect()
}

fn arc_poly(c: P, r_in: f64, r_out: f64, a0: f64, a1: f64, segs: u32) -> Vec<P> {
    let span = a1 - a0;
    let n = ((segs as f64) * span.abs() / 360.0).ceil().max(2.0) as usize;
    let mut v = vec![];
    for i in 0..=n {
        let t = (a0 + span * i as f64 / n as f64).to_radians();
        v.push(p(c.x + r_out * t.cos(), c.y + r_out * t.sin()));
    }
    for i in (0..=n).rev() {
        let t = (a0 + span * i as f64 / n as f64).to_radians();
        if r_in > 0.0 {
            v.push(p(c.x + r_in * t.cos(), c.y + r_in * t.sin()));
        }
    }
    if r_in <= 0.0 {
        v.push(c);
    }
    v
}

/// Replace every vertex of a polygon with a circular fillet of radius r
/// (clamped so neighbouring fillets don't overlap).
pub fn round_corners(pts: &[P], r: f64, segs_per_90: u32) -> Vec<P> {
    let n = pts.len();
    if n < 3 || r <= 0.0 {
        return pts.to_vec();
    }
    let mut out = vec![];
    for i in 0..n {
        let a = pts[(i + n - 1) % n];
        let b = pts[i];
        let c = pts[(i + 1) % n];
        let d1 = (a - b).norm();
        let d2 = (c - b).norm();
        let cosang = d1.dot(d2).clamp(-1.0, 1.0);
        let ang = cosang.acos(); // interior angle at b
        if ang < 1e-6 || (std::f64::consts::PI - ang).abs() < 1e-6 {
            out.push(b);
            continue;
        }
        let tan_half = (ang / 2.0).tan();
        let mut t = r / tan_half; // distance from b to tangent points
        let maxt = 0.5 * (a - b).len().min((c - b).len());
        let mut rr = r;
        if t > maxt {
            t = maxt;
            rr = t * tan_half;
        }
        let p1 = b + d1 * t;
        let p2 = b + d2 * t;
        let bis = (d1 + d2).norm();
        let center = b + bis * (rr / (ang / 2.0).sin());
        let a1 = (p1.y - center.y).atan2(p1.x - center.x);
        let mut a2 = (p2.y - center.y).atan2(p2.x - center.x);
        // sweep the short way
        let mut da = a2 - a1;
        while da > std::f64::consts::PI {
            da -= std::f64::consts::TAU;
        }
        while da < -std::f64::consts::PI {
            da += std::f64::consts::TAU;
        }
        a2 = a1 + da;
        let steps = ((da.abs() / std::f64::consts::FRAC_PI_2) * segs_per_90 as f64).ceil().max(1.0) as usize;
        for k in 0..=steps {
            let t = a1 + (a2 - a1) * k as f64 / steps as f64;
            out.push(p(center.x + rr * t.cos(), center.y + rr * t.sin()));
        }
    }
    boolean::clean(&out)
}

pub fn generate(g: &GenParams, at: P) -> GenOut {
    let mut out: GenOut = vec![];
    match g.kind {
        GenKind::Cross => out.push((false, Geom::Polygon { pts: cross_poly(at, g.size, g.arm_width) })),
        GenKind::SquareMarker => {
            let h = g.size / 2.0;
            out.push((false, rect(at.x - h, at.y - h, at.x + h, at.y + h)));
        }
        GenKind::MarkerSet => {
            let (dx, dy) = (g.marker_pitch_x / 2.0, g.marker_pitch_y / 2.0);
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let c = p(at.x + sx * dx, at.y + sy * dy);
                if g.marker_square {
                    let h = g.size / 2.0;
                    out.push((false, rect(c.x - h, c.y - h, c.x + h, c.y + h)));
                } else {
                    out.push((false, Geom::Polygon { pts: cross_poly(c, g.size, g.arm_width) }));
                }
            }
        }
        GenKind::Ring => {
            let outer = circle_pts(at, g.r_out, g.segs);
            let inner = circle_pts(at, g.r_in.min(g.r_out * 0.999), g.segs);
            let rs = boolean::boolean_regions(&[outer], &[inner], boolean::BoolOp::Difference);
            for poly in boolean::regions_to_polys(&rs) {
                out.push((false, Geom::Polygon { pts: poly }));
            }
        }
        GenKind::Arc => out.push((false, Geom::Polygon { pts: arc_poly(at, g.r_in.max(0.0), g.r_out, g.start_deg, g.end_deg, g.segs) })),
        GenKind::PadTaper => {
            // Built pointing along +x, then rotated by angle about `at` (pad centre).
            let (pw, ph) = (g.pad_w / 2.0, g.pad_h / 2.0);
            let lw = g.lead_w / 2.0;
            let x1 = pw + g.taper_len;
            let x2 = x1 + g.lead_len;
            let pts = vec![
                p(-pw, -ph),
                p(pw, -ph),
                p(x1, -lw),
                p(x2, -lw),
                p(x2, lw),
                p(x1, lw),
                p(pw, ph),
                p(-pw, ph),
            ];
            let xf = Xf::translate(at).after(&Xf::placement(p(0.0, 0.0), g.angle_deg, false, 1.0));
            out.push((false, Geom::Polygon { pts: boolean::clean(&pts.iter().map(|q| xf.apply(*q)).collect::<Vec<_>>()) }));
        }
        GenKind::RoundedRect => {
            let (w, h) = (g.rr_w / 2.0, g.rr_h / 2.0);
            let r = vec![p(at.x - w, at.y - h), p(at.x + w, at.y - h), p(at.x + w, at.y + h), p(at.x - w, at.y + h)];
            out.push((false, Geom::Polygon { pts: round_corners(&r, g.radius, (g.segs / 4).max(4)) }));
        }
        GenKind::Vernier => {
            // Main scale (layer 1) below, vernier scale (layer 2) above, centre line longer.
            let n = g.v_lines.max(1) as i64;
            let half = n / 2;
            for k in -half..=half {
                let extra = if k == 0 { g.v_len * 0.5 } else { 0.0 };
                let x_main = at.x + k as f64 * g.v_pitch;
                let x_ver = at.x + k as f64 * (g.v_pitch + g.v_step);
                let hw = g.v_width / 2.0;
                out.push((false, rect(x_main - hw, at.y - g.v_len - extra, x_main + hw, at.y - 0.1 * g.v_width)));
                out.push((true, rect(x_ver - hw, at.y + 0.1 * g.v_width, x_ver + hw, at.y + g.v_len + extra)));
            }
        }
        GenKind::Resolution => {
            let widths: Vec<f64> = g.widths.split(|c: char| c == ',' || c.is_whitespace()).filter_map(|s| s.trim().parse().ok()).filter(|w: &f64| *w > 0.0).collect();
            let mut x = at.x;
            for w in widths {
                for i in 0..g.lines.max(1) {
                    let x0 = x + i as f64 * 2.0 * w;
                    out.push((false, rect(x0, at.y, x0 + w, at.y + g.line_len)));
                }
                // label-friendly gap after each grating
                x += g.lines.max(1) as f64 * 2.0 * w + (g.line_len * 0.5).max(4.0 * w);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cross_area() {
        let c = cross_poly(p(0.0, 0.0), 10.0, 2.0);
        assert!((signed_area(&c).abs() - (2.0 * 10.0 * 2.0 - 4.0)).abs() < 1e-9);
    }
    #[test]
    fn fillet_area() {
        let r = vec![p(0., 0.), p(10., 0.), p(10., 10.), p(0., 10.)];
        let f = round_corners(&r, 2.0, 16);
        let expect = 100.0 - 4.0 * (4.0 - std::f64::consts::PI);
        assert!((signed_area(&f).abs() - expect).abs() < 0.05, "{}", signed_area(&f));
    }
    #[test]
    fn ring_has_hole_area() {
        let g = GenParams { kind: GenKind::Ring, r_in: 5.0, r_out: 10.0, segs: 512, ..Default::default() };
        let out = generate(&g, p(0.0, 0.0));
        let a: f64 = out.iter().map(|(_, g)| signed_area(&g.outline()).abs()).sum();
        assert!((a - std::f64::consts::PI * 75.0).abs() < 1.0, "{}", a);
    }
}
