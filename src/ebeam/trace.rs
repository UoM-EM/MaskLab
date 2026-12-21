//! Trace the outline of a region (e.g. an exfoliated flake) in a background image:
//! colour flood-fill from a clicked pixel, boundary tracing along pixel edges,
//! then Douglas–Peucker simplification.

use crate::geom::*;
use std::collections::HashMap;

pub struct TraceImage {
    pub w: usize,
    pub h: usize,
    pub rgba: Vec<u8>,
}

impl TraceImage {
    fn px(&self, x: usize, y: usize) -> [f32; 3] {
        let i = (y * self.w + x) * 4;
        [self.rgba[i] as f32, self.rgba[i + 1] as f32, self.rgba[i + 2] as f32]
    }
}

pub struct TraceResult {
    /// Outline in this image's pixel coordinates (x right, y down; corners of pixels).
    pub outline: Vec<P>,
    pub pixels: usize,
}

/// `tol` is the allowed colour difference (0–255 RGB distance) from the seed colour.
/// `simplify_px` is the Douglas–Peucker tolerance in pixels.
pub fn trace(img: &TraceImage, seed: (usize, usize), tol: f32, simplify_px: f64, max_pixels: usize) -> Result<TraceResult, String> {
    let (w, h) = (img.w, img.h);
    if seed.0 >= w || seed.1 >= h {
        return Err("Click inside the image".into());
    }
    // Seed colour: mean of 3x3 neighbourhood (reduces noise).
    let mut sc = [0f32; 3];
    let mut n = 0.0;
    for dy in -1i64..=1 {
        for dx in -1i64..=1 {
            let x = seed.0 as i64 + dx;
            let y = seed.1 as i64 + dy;
            if x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h {
                let c = img.px(x as usize, y as usize);
                for k in 0..3 {
                    sc[k] += c[k];
                }
                n += 1.0;
            }
        }
    }
    for v in &mut sc {
        *v /= n;
    }
    let tol2 = tol * tol;
    let mut mask = vec![false; w * h];
    let mut stack = vec![seed];
    let mut count = 0usize;
    mask[seed.1 * w + seed.0] = true;
    while let Some((x, y)) = stack.pop() {
        count += 1;
        if count > max_pixels {
            return Err("Region is too large — lower the tolerance or click inside the flake".into());
        }
        let nb = [(x.wrapping_sub(1), y), (x + 1, y), (x, y.wrapping_sub(1)), (x, y + 1)];
        for (nx, ny) in nb {
            if nx >= w || ny >= h || mask[ny * w + nx] {
                continue;
            }
            let c = img.px(nx, ny);
            let d = (c[0] - sc[0]).powi(2) + (c[1] - sc[1]).powi(2) + (c[2] - sc[2]).powi(2);
            if d <= tol2 {
                mask[ny * w + nx] = true;
                stack.push((nx, ny));
            }
        }
    }
    if count < 4 {
        return Err("Region too small — raise the tolerance".into());
    }
    let inside = |x: i64, y: i64| x >= 0 && y >= 0 && (x as usize) < w && (y as usize) < h && mask[y as usize * w + x as usize];
    // Directed boundary edges between pixel corners, region on a consistent side.
    let mut next: HashMap<(i64, i64), Vec<(i64, i64)>> = HashMap::new();
    for y in 0..h as i64 {
        for x in 0..w as i64 {
            if !inside(x, y) {
                continue;
            }
            if !inside(x, y - 1) {
                next.entry((x + 1, y)).or_default().push((x, y));
            }
            if !inside(x - 1, y) {
                next.entry((x, y)).or_default().push((x, y + 1));
            }
            if !inside(x, y + 1) {
                next.entry((x, y + 1)).or_default().push((x + 1, y + 1));
            }
            if !inside(x + 1, y) {
                next.entry((x + 1, y + 1)).or_default().push((x + 1, y));
            }
        }
    }
    // Chain edges into loops; keep the one with the largest area (outer boundary).
    let mut best: Vec<(i64, i64)> = vec![];
    let mut best_area = 0.0;
    let starts: Vec<(i64, i64)> = next.keys().copied().collect();
    for s in starts {
        while next.get(&s).map_or(false, |v| !v.is_empty()) {
            let mut lp = vec![s];
            let mut cur = s;
            let mut prev_dir = (0i64, 0i64);
            loop {
                let Some(outs) = next.get_mut(&cur) else { break };
                if outs.is_empty() {
                    break;
                }
                // At a saddle corner pick the sharpest turn so that diagonal
                // neighbours stay separate (4-connectivity).
                let k = if outs.len() > 1 {
                    let mut bi = 0;
                    let mut bs = f64::NEG_INFINITY;
                    for (i, o) in outs.iter().enumerate() {
                        let d = (o.0 - cur.0, o.1 - cur.1);
                        let cross = (prev_dir.0 * d.1 - prev_dir.1 * d.0) as f64;
                        if cross > bs {
                            bs = cross;
                            bi = i;
                        }
                    }
                    bi
                } else {
                    0
                };
                let nx = outs.swap_remove(k);
                prev_dir = (nx.0 - cur.0, nx.1 - cur.1);
                cur = nx;
                if cur == s {
                    break;
                }
                lp.push(cur);
                if lp.len() > 4 * (w + h) * 64 {
                    break;
                }
            }
            let pts: Vec<P> = lp.iter().map(|q| p(q.0 as f64, q.1 as f64)).collect();
            let a = signed_area(&pts).abs();
            if a > best_area {
                best_area = a;
                best = lp;
            }
        }
    }
    let raw: Vec<P> = best.iter().map(|q| p(q.0 as f64, q.1 as f64)).collect();
    let outline = crate::boolean::clean(&simplify_closed(&raw, simplify_px.max(0.0)));
    if outline.len() < 3 {
        return Err("Could not trace an outline".into());
    }
    Ok(TraceResult { outline, pixels: count })
}

fn dp(pts: &[P], eps: f64, out: &mut Vec<P>) {
    if pts.len() < 3 {
        out.extend_from_slice(&pts[..pts.len().saturating_sub(1)]);
        return;
    }
    let (a, b) = (pts[0], pts[pts.len() - 1]);
    let (mut idx, mut dmax) = (0, 0.0);
    for (i, q) in pts.iter().enumerate().take(pts.len() - 1).skip(1) {
        let d = seg_dist(*q, a, b);
        if d > dmax {
            dmax = d;
            idx = i;
        }
    }
    if dmax > eps {
        dp(&pts[..=idx], eps, out);
        dp(&pts[idx..], eps, out);
    } else {
        out.push(a);
    }
}

/// Douglas–Peucker for a closed polygon.
pub fn simplify_closed(pts: &[P], eps: f64) -> Vec<P> {
    let n = pts.len();
    if n < 4 || eps <= 0.0 {
        return pts.to_vec();
    }
    // split at the vertex farthest from pts[0]
    let far = (1..n).max_by(|&i, &j| (pts[i] - pts[0]).len().partial_cmp(&(pts[j] - pts[0]).len()).unwrap()).unwrap();
    let mut a: Vec<P> = pts[..=far].to_vec();
    let mut b: Vec<P> = pts[far..].to_vec();
    b.push(pts[0]);
    let mut out = vec![];
    dp(&a, eps, &mut out);
    dp(&b, eps, &mut out);
    a.clear();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn trace_square_blob() {
        let (w, h) = (40, 30);
        let mut rgba = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) * 4;
                let inside = (10..30).contains(&x) && (5..25).contains(&y);
                let v = if inside { 200 } else { 50 };
                rgba[i..i + 4].copy_from_slice(&[v, v, v, 255]);
            }
        }
        let img = TraceImage { w, h, rgba };
        let r = trace(&img, (20, 15), 30.0, 0.5, 1_000_000).unwrap();
        assert_eq!(r.pixels, 400);
        assert_eq!(r.outline.len(), 4, "{:?}", r.outline);
        assert!((signed_area(&r.outline).abs() - 400.0).abs() < 1e-9);
    }
}
