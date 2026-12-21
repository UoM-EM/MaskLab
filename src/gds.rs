//! GDSII stream format reader / writer.
//! Database unit on export: 1 nm (user unit 1 µm).

use crate::geom::*;
use crate::model::*;

const HEADER: u8 = 0x00;
const BGNLIB: u8 = 0x01;
const LIBNAME: u8 = 0x02;
const UNITS: u8 = 0x03;
const ENDLIB: u8 = 0x04;
const BGNSTR: u8 = 0x05;
const STRNAME: u8 = 0x06;
const ENDSTR: u8 = 0x07;
const BOUNDARY: u8 = 0x08;
const PATH: u8 = 0x09;
const SREF: u8 = 0x0A;
const AREF: u8 = 0x0B;
const TEXT: u8 = 0x0C;
const LAYER: u8 = 0x0D;
const DATATYPE: u8 = 0x0E;
const WIDTH: u8 = 0x0F;
const XY: u8 = 0x10;
const ENDEL: u8 = 0x11;
const SNAME: u8 = 0x12;
const COLROW: u8 = 0x13;
const TEXTTYPE: u8 = 0x16;
const STRING: u8 = 0x19;
const STRANS: u8 = 0x1A;
const MAG: u8 = 0x1B;
const ANGLE: u8 = 0x1C;
const PATHTYPE: u8 = 0x21;
const BOX: u8 = 0x2D;
const BOXTYPE: u8 = 0x2E;

pub fn real8_enc(v: f64) -> [u8; 8] {
    if v == 0.0 || !v.is_finite() {
        return [0; 8];
    }
    let neg = v < 0.0;
    let mut m = v.abs();
    let mut e: i32 = 64;
    while m >= 1.0 {
        m /= 16.0;
        e += 1;
    }
    while m < 1.0 / 16.0 {
        m *= 16.0;
        e -= 1;
    }
    let mut mant = (m * 2f64.powi(56)).round() as u64;
    if mant >= 1u64 << 56 {
        mant >>= 4;
        e += 1;
    }
    let mut b = [0u8; 8];
    b[0] = ((e.clamp(0, 127)) as u8) | if neg { 0x80 } else { 0 };
    for i in 0..7 {
        b[1 + i] = ((mant >> (8 * (6 - i))) & 0xff) as u8;
    }
    b
}

pub fn real8_dec(b: &[u8]) -> f64 {
    let neg = b[0] & 0x80 != 0;
    let e = (b[0] & 0x7f) as i32 - 64;
    let mut mant = 0u64;
    for &x in &b[1..8] {
        mant = (mant << 8) | x as u64;
    }
    let v = mant as f64 / 2f64.powi(56) * 16f64.powi(e);
    if neg { -v } else { v }
}

struct W {
    o: Vec<u8>,
}

impl W {
    fn rec(&mut self, rt: u8, dt: u8, data: &[u8]) {
        let len = 4 + data.len();
        self.o.extend((len as u16).to_be_bytes());
        self.o.push(rt);
        self.o.push(dt);
        self.o.extend(data);
    }
    fn none(&mut self, rt: u8) {
        self.rec(rt, 0, &[]);
    }
    fn i16s(&mut self, rt: u8, v: &[i16]) {
        let d: Vec<u8> = v.iter().flat_map(|x| x.to_be_bytes()).collect();
        self.rec(rt, 2, &d);
    }
    fn i32s(&mut self, rt: u8, v: &[i32]) {
        let d: Vec<u8> = v.iter().flat_map(|x| x.to_be_bytes()).collect();
        self.rec(rt, 3, &d);
    }
    fn reals(&mut self, rt: u8, v: &[f64]) {
        let d: Vec<u8> = v.iter().flat_map(|x| real8_enc(*x)).collect();
        self.rec(rt, 5, &d);
    }
    fn bits(&mut self, rt: u8, v: u16) {
        self.rec(rt, 1, &v.to_be_bytes());
    }
    fn string(&mut self, rt: u8, s: &str) {
        let mut d: Vec<u8> = s.bytes().filter(|b| b.is_ascii() && *b >= 0x20).collect();
        if d.len() % 2 == 1 {
            d.push(0);
        }
        self.rec(rt, 6, &d);
    }
    fn xy(&mut self, pts: &[P]) {
        let v: Vec<i32> = pts.iter().flat_map(|q| [db(q.x), db(q.y)]).collect();
        self.i32s(XY, &v);
    }
}

fn db(v: f64) -> i32 {
    (v * 1000.0).round() as i32
}

pub fn write(lib: &Library) -> Result<Vec<u8>, String> {
    let mut w = W { o: Vec::new() };
    let ts: [i16; 12] = [2026, 1, 1, 0, 0, 0, 2026, 1, 1, 0, 0, 0];
    w.i16s(HEADER, &[600]);
    w.i16s(BGNLIB, &ts);
    w.string(LIBNAME, &lib.name);
    w.reals(UNITS, &[1e-3, 1e-9]);
    for cell in &lib.cells {
        w.i16s(BGNSTR, &ts);
        w.string(STRNAME, &cell.name);
        for s in &cell.shapes {
            match &s.g {
                Geom::Text { pos, text, height } => {
                    w.none(TEXT);
                    w.i16s(LAYER, &[s.layer as i16]);
                    w.i16s(TEXTTYPE, &[s.dt as i16]);
                    w.bits(STRANS, 0);
                    w.reals(MAG, &[*height]);
                    w.xy(&[*pos]);
                    w.string(STRING, text);
                    w.none(ENDEL);
                }
                Geom::Path { pts, width } => {
                    if pts.len() < 2 {
                        continue;
                    }
                    w.none(PATH);
                    w.i16s(LAYER, &[s.layer as i16]);
                    w.i16s(DATATYPE, &[s.dt as i16]);
                    w.i16s(PATHTYPE, &[0]);
                    w.i32s(WIDTH, &[db(*width)]);
                    w.xy(pts);
                    w.none(ENDEL);
                }
                g => {
                    let mut pts = g.outline();
                    pts.dedup_by(|a, b| db(a.x) == db(b.x) && db(a.y) == db(b.y));
                    if pts.len() < 3 {
                        continue;
                    }
                    if pts.len() > 8190 {
                        return Err(format!(
                            "Polygon with {} vertices in cell '{}' exceeds the GDSII limit of 8190",
                            pts.len(),
                            cell.name
                        ));
                    }
                    pts.push(pts[0]);
                    w.none(BOUNDARY);
                    w.i16s(LAYER, &[s.layer as i16]);
                    w.i16s(DATATYPE, &[s.dt as i16]);
                    w.xy(&pts);
                    w.none(ENDEL);
                }
            }
        }
        for r in &cell.refs {
            let arr = r.is_array();
            w.none(if arr { AREF } else { SREF });
            w.string(SNAME, &r.cell);
            if r.mirror || r.rot != 0.0 || r.mag != 1.0 {
                w.bits(STRANS, if r.mirror { 0x8000 } else { 0 });
                if r.mag != 1.0 {
                    w.reals(MAG, &[r.mag]);
                }
                if r.rot != 0.0 {
                    w.reals(ANGLE, &[r.rot]);
                }
            }
            if arr {
                let (c, rw) = (r.cols.max(1), r.rows.max(1));
                w.i16s(COLROW, &[c as i16, rw as i16]);
                w.xy(&[r.origin, r.origin + r.col_pitch * c as f64, r.origin + r.row_pitch * rw as f64]);
            } else {
                w.xy(&[r.origin]);
            }
            w.none(ENDEL);
        }
        w.none(ENDSTR);
    }
    w.none(ENDLIB);
    Ok(w.o)
}

#[derive(Default)]
struct El {
    kind: u8,
    layer: u16,
    dt: u16,
    width: f64,
    pathtype: i16,
    xy: Vec<P>,
    sname: String,
    cols: u32,
    rows: u32,
    string: String,
    mirror: bool,
    mag: Option<f64>,
    angle: f64,
}

/// Read GDSII, transparently un-gzipping .gds.gz data.
pub fn read_any(data: &[u8]) -> Result<Library, String> {
    if data.len() > 2 && data[0] == 0x1f && data[1] == 0x8b {
        use std::io::Read;
        let mut out = vec![];
        flate2::read::GzDecoder::new(data).read_to_end(&mut out).map_err(|e| format!("gzip: {}", e))?;
        return read(&out);
    }
    read(data)
}

pub fn gzip(data: &[u8]) -> Result<Vec<u8>, String> {
    use std::io::Write;
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
    e.write_all(data).map_err(|e| e.to_string())?;
    e.finish().map_err(|e| e.to_string())
}

pub fn read(data: &[u8]) -> Result<Library, String> {
    let mut lib = Library { name: "LIB".into(), cells: vec![], layers: vec![] };
    let mut scale = 1e-3; // database unit in µm
    let mut cur: Option<Cell> = None;
    let mut el: Option<El> = None;
    let mut i = 0usize;
    while i + 4 <= data.len() {
        let len = u16::from_be_bytes([data[i], data[i + 1]]) as usize;
        if len == 0 {
            break; // padding at the end of file
        }
        if len < 4 || i + len > data.len() {
            return Err(format!("Corrupt GDSII record at byte {}", i));
        }
        let rt = data[i + 2];
        let d = &data[i + 4..i + len];
        i += len;
        let i16_at = |k: usize| -> i16 { if d.len() >= 2 * k + 2 { i16::from_be_bytes([d[2 * k], d[2 * k + 1]]) } else { 0 } };
        let i32_at = |k: usize| -> i32 {
            if d.len() >= 4 * k + 4 { i32::from_be_bytes([d[4 * k], d[4 * k + 1], d[4 * k + 2], d[4 * k + 3]]) } else { 0 }
        };
        let s = || -> String { String::from_utf8_lossy(d).trim_end_matches('\0').to_string() };
        match rt {
            LIBNAME => lib.name = s(),
            UNITS => {
                if d.len() >= 16 {
                    scale = real8_dec(&d[8..16]) * 1e6;
                }
            }
            BGNSTR => cur = Some(Cell::new("")),
            STRNAME => {
                if let Some(c) = cur.as_mut() {
                    c.name = s();
                }
            }
            ENDSTR => {
                if let Some(c) = cur.take() {
                    lib.add_cell(c);
                }
            }
            BOUNDARY | PATH | SREF | AREF | TEXT | BOX => el = Some(El { kind: rt, cols: 1, rows: 1, ..Default::default() }),
            LAYER => {
                if let Some(e) = el.as_mut() {
                    e.layer = i16_at(0) as u16;
                }
            }
            DATATYPE | TEXTTYPE | BOXTYPE => {
                if let Some(e) = el.as_mut() {
                    e.dt = i16_at(0) as u16;
                }
            }
            WIDTH => {
                if let Some(e) = el.as_mut() {
                    e.width = (i32_at(0) as f64).abs() * scale;
                }
            }
            PATHTYPE => {
                if let Some(e) = el.as_mut() {
                    e.pathtype = i16_at(0);
                }
            }
            XY => {
                if let Some(e) = el.as_mut() {
                    let n = d.len() / 8;
                    e.xy = (0..n).map(|k| p(i32_at(2 * k) as f64 * scale, i32_at(2 * k + 1) as f64 * scale)).collect();
                }
            }
            SNAME => {
                if let Some(e) = el.as_mut() {
                    e.sname = s();
                }
            }
            COLROW => {
                if let Some(e) = el.as_mut() {
                    e.cols = i16_at(0).max(1) as u32;
                    e.rows = i16_at(1).max(1) as u32;
                }
            }
            STRING => {
                if let Some(e) = el.as_mut() {
                    e.string = s();
                }
            }
            STRANS => {
                if let Some(e) = el.as_mut() {
                    e.mirror = d.first().map_or(false, |b| b & 0x80 != 0);
                }
            }
            MAG => {
                if let Some(e) = el.as_mut() {
                    if d.len() >= 8 {
                        e.mag = Some(real8_dec(&d[0..8]));
                    }
                }
            }
            ANGLE => {
                if let Some(e) = el.as_mut() {
                    if d.len() >= 8 {
                        e.angle = real8_dec(&d[0..8]);
                    }
                }
            }
            ENDEL => {
                if let (Some(e), Some(c)) = (el.take(), cur.as_mut()) {
                    finish_el(e, c);
                }
            }
            ENDLIB => break,
            _ => {}
        }
    }
    if lib.cells.is_empty() {
        return Err("No cells found in GDSII file".into());
    }
    lib.ensure_all_layers();
    lib.layers.sort_by_key(|l| (l.num, l.dt));
    Ok(lib)
}

fn finish_el(e: El, c: &mut Cell) {
    match e.kind {
        BOUNDARY | BOX => {
            let mut pts = e.xy;
            if pts.len() > 1 && pts.first() == pts.last() {
                pts.pop();
            }
            if pts.len() < 3 {
                return;
            }
            let g = if let Some(r) = as_rect(&pts) { r } else if e.kind == BOX {
                let b = BBox::from_pts(&pts);
                Geom::Rect { min: b.min, max: b.max }
            } else {
                Geom::Polygon { pts }
            };
            c.shapes.push(Shape { layer: e.layer, dt: e.dt, g });
        }
        PATH => {
            let mut pts = e.xy;
            if pts.len() < 2 {
                return;
            }
            if e.pathtype == 2 {
                let hw = e.width * 0.5;
                let n = pts.len();
                let d0 = (pts[0] - pts[1]).norm();
                let d1 = (pts[n - 1] - pts[n - 2]).norm();
                pts[0] = pts[0] + d0 * hw;
                pts[n - 1] = pts[n - 1] + d1 * hw;
            }
            c.shapes.push(Shape { layer: e.layer, dt: e.dt, g: Geom::Path { pts, width: e.width } });
        }
        TEXT => {
            if let Some(&pos) = e.xy.first() {
                c.shapes.push(Shape {
                    layer: e.layer,
                    dt: e.dt,
                    g: Geom::Text { pos, text: e.string, height: e.mag.unwrap_or(5.0) },
                });
            }
        }
        SREF | AREF => {
            if e.xy.is_empty() {
                return;
            }
            let mut r = CellRef::new(&e.sname, e.xy[0]);
            r.rot = e.angle;
            r.mirror = e.mirror;
            r.mag = e.mag.unwrap_or(1.0);
            if e.kind == AREF && e.xy.len() >= 3 {
                r.cols = e.cols;
                r.rows = e.rows;
                r.col_pitch = (e.xy[1] - e.xy[0]) * (1.0 / e.cols as f64);
                r.row_pitch = (e.xy[2] - e.xy[0]) * (1.0 / e.rows as f64);
            }
            c.refs.push(r);
        }
        _ => {}
    }
}

/// Recognise an axis-aligned rectangle given as 4 points.
pub fn as_rect(pts: &[P]) -> Option<Geom> {
    if pts.len() != 4 {
        return None;
    }
    let b = BBox::from_pts(pts);
    let eq = |a: f64, b: f64| (a - b).abs() < 1e-9;
    let on_corner = |q: &P| (eq(q.x, b.min.x) || eq(q.x, b.max.x)) && (eq(q.y, b.min.y) || eq(q.y, b.max.y));
    let axis_edges = (0..4).all(|i| {
        let (a, c) = (pts[i], pts[(i + 1) % 4]);
        eq(a.x, c.x) || eq(a.y, c.y)
    });
    if pts.iter().all(on_corner) && axis_edges && b.w() > 0.0 && b.h() > 0.0 {
        Some(Geom::Rect { min: b.min, max: b.max })
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn real8() {
        for v in [1e-3, 1e-9, 1.0, 90.0, -2.5, 123456.789] {
            let r = real8_dec(&real8_enc(v));
            assert!((r - v).abs() / v.abs() < 1e-14, "{} {}", v, r);
        }
    }
    #[test]
    fn roundtrip() {
        let mut lib = Library::new();
        lib.add_cell(Cell::new("SUB"));
        lib.cell_mut(1).shapes.push(Shape { layer: 1, dt: 0, g: Geom::Rect { min: p(0.0, 0.0), max: p(1.5, 2.25) } });
        lib.cell_mut(1).shapes.push(Shape {
            layer: 2,
            dt: 3,
            g: Geom::Polygon { pts: vec![p(0., 0.), p(5., 0.), p(5., 5.), p(2., 1.)] },
        });
        lib.cell_mut(1).shapes.push(Shape { layer: 2, dt: 0, g: Geom::Path { pts: vec![p(0., 0.), p(10., 0.)], width: 0.1 } });
        let mut r = CellRef::new("SUB", p(10.0, 20.0));
        r.rot = 90.0;
        r.mirror = true;
        r.cols = 3;
        r.rows = 2;
        r.col_pitch = p(0.0, 7.0);
        r.row_pitch = p(-9.0, 0.0);
        lib.cell_mut(0).refs.push(r.clone());
        let bytes = write(&lib).unwrap();
        let back = read(&bytes).unwrap();
        assert_eq!(back.cells.len(), 2);
        assert_eq!(back.cells[1].shapes[0].g, lib.cells[1].shapes[0].g);
        let br = &back.cells[0].refs[0];
        assert_eq!((br.cols, br.rows, br.mirror), (3, 2, true));
        assert!((br.rot - 90.0).abs() < 1e-9);
        assert!((br.col_pitch - r.col_pitch).len() < 1e-9 && (br.row_pitch - r.row_pitch).len() < 1e-9);
    }
}
