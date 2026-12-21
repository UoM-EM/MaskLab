//! OASIS (SEMI P39) reader and writer.
//!
//! Reader: all standard records, modal variables, all point-list and repetition
//! types, CBLOCK (deflate) compression, name tables, properties (skipped),
//! trapezoids. CTRAPEZOID and XGEOMETRY are skipped and reported.
//! Writer: 1 nm grid, one CBLOCK-compressed body per cell, CIRCLE records for
//! circles, PLACEMENT arrays as repetitions, LAYERNAME records for layer names.

use crate::geom::*;
use crate::model::*;
use std::collections::HashMap;
use std::io::{Read, Write};

const MAGIC: &[u8] = b"%SEMI-OASIS\r\n";

// ------------------------------------------------------------------ reader

struct Rd {
    frames: Vec<(Vec<u8>, usize)>,
}

type R<T> = Result<T, String>;

impl Rd {
    fn byte(&mut self) -> R<u8> {
        loop {
            let Some((buf, pos)) = self.frames.last_mut() else { return Err("Unexpected end of OASIS file".into()) };
            if *pos < buf.len() {
                let b = buf[*pos];
                *pos += 1;
                return Ok(b);
            }
            if self.frames.len() == 1 {
                return Err("Unexpected end of OASIS file".into());
            }
            self.frames.pop();
        }
    }
    fn bytes(&mut self, n: usize) -> R<Vec<u8>> {
        let mut v = Vec::with_capacity(n.min(1 << 20));
        for _ in 0..n {
            v.push(self.byte()?);
        }
        Ok(v)
    }
    fn uint(&mut self) -> R<u64> {
        let mut v: u64 = 0;
        let mut shift = 0;
        loop {
            let b = self.byte()?;
            if shift < 64 {
                v |= ((b & 0x7f) as u64) << shift;
            }
            if b & 0x80 == 0 {
                return Ok(v);
            }
            shift += 7;
            if shift > 70 {
                return Err("Malformed integer in OASIS file".into());
            }
        }
    }
    fn sint(&mut self) -> R<i64> {
        let u = self.uint()?;
        let m = (u >> 1) as i64;
        Ok(if u & 1 == 1 { -m } else { m })
    }
    fn real_of(&mut self, t: u64) -> R<f64> {
        Ok(match t {
            0 => self.uint()? as f64,
            1 => -(self.uint()? as f64),
            2 => 1.0 / self.uint()? as f64,
            3 => -1.0 / self.uint()? as f64,
            4 => {
                let a = self.uint()? as f64;
                a / self.uint()? as f64
            }
            5 => {
                let a = self.uint()? as f64;
                -a / self.uint()? as f64
            }
            6 => {
                let b = self.bytes(4)?;
                f32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f64
            }
            7 => {
                let b = self.bytes(8)?;
                f64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
            }
            _ => return Err(format!("Unknown real type {}", t)),
        })
    }
    fn real(&mut self) -> R<f64> {
        let t = self.uint()?;
        self.real_of(t)
    }
    fn string(&mut self) -> R<String> {
        let n = self.uint()? as usize;
        Ok(String::from_utf8_lossy(&self.bytes(n)?).to_string())
    }
    fn gdelta(&mut self) -> R<(i64, i64)> {
        let u = self.uint()?;
        if u & 1 == 0 {
            let dir = (u >> 1) & 7;
            let m = (u >> 4) as i64;
            Ok(oct(dir, m))
        } else {
            let mx = (u >> 2) as i64;
            let x = if (u >> 1) & 1 == 1 { -mx } else { mx };
            let y = self.sint()?;
            Ok((x, y))
        }
    }
    /// Points relative to the start point (start excluded).
    fn point_list(&mut self, polygon: bool) -> R<Vec<(i64, i64)>> {
        let t = self.uint()?;
        let n = self.uint()? as usize;
        let mut out = Vec::with_capacity(n.min(1 << 20) + 1);
        let (mut x, mut y) = (0i64, 0i64);
        match t {
            0 | 1 => {
                for i in 0..n {
                    let d = self.sint()?;
                    let horiz = (i % 2 == 0) == (t == 0);
                    if horiz {
                        x += d
                    } else {
                        y += d
                    }
                    out.push((x, y));
                }
                if polygon && n > 0 {
                    let odd = n % 2 == 1;
                    // last segment horizontal?
                    let last_h = odd == (t == 0);
                    out.push(if last_h { (x, 0) } else { (0, y) });
                }
            }
            2 => {
                for _ in 0..n {
                    let u = self.uint()?;
                    let m = (u >> 2) as i64;
                    let (dx, dy) = match u & 3 {
                        0 => (m, 0),
                        1 => (0, m),
                        2 => (-m, 0),
                        _ => (0, -m),
                    };
                    x += dx;
                    y += dy;
                    out.push((x, y));
                }
            }
            3 => {
                for _ in 0..n {
                    let u = self.uint()?;
                    let (dx, dy) = oct(u & 7, (u >> 3) as i64);
                    x += dx;
                    y += dy;
                    out.push((x, y));
                }
            }
            4 => {
                for _ in 0..n {
                    let (dx, dy) = self.gdelta()?;
                    x += dx;
                    y += dy;
                    out.push((x, y));
                }
            }
            5 => {
                let (mut vx, mut vy) = (0i64, 0i64);
                for _ in 0..n {
                    let (dx, dy) = self.gdelta()?;
                    vx += dx;
                    vy += dy;
                    x += vx;
                    y += vy;
                    out.push((x, y));
                }
            }
            _ => return Err(format!("Unknown point-list type {}", t)),
        }
        Ok(out)
    }
    fn repetition(&mut self, last: &Option<Rep>) -> R<Rep> {
        let t = self.uint()?;
        Ok(match t {
            0 => last.clone().ok_or("Repetition reuse without a previous repetition")?,
            1 => {
                let (xd, yd, xs, ys) = (self.uint()?, self.uint()?, self.uint()? as i64, self.uint()? as i64);
                Rep::Grid { cols: xd as u32 + 2, rows: yd as u32 + 2, col: (xs, 0), row: (0, ys) }
            }
            2 => {
                let (xd, xs) = (self.uint()?, self.uint()? as i64);
                Rep::Grid { cols: xd as u32 + 2, rows: 1, col: (xs, 0), row: (0, 0) }
            }
            3 => {
                let (yd, ys) = (self.uint()?, self.uint()? as i64);
                Rep::Grid { cols: 1, rows: yd as u32 + 2, col: (0, 0), row: (0, ys) }
            }
            4 | 5 | 6 | 7 => {
                let d = self.uint()? as usize;
                let g = if t == 5 || t == 7 { self.uint()? as i64 } else { 1 };
                let mut v = vec![(0, 0)];
                let mut acc = 0i64;
                for _ in 0..d + 1 {
                    acc += self.uint()? as i64 * g;
                    v.push(if t <= 5 { (acc, 0) } else { (0, acc) });
                }
                Rep::List(v)
            }
            8 => {
                let (nd, md) = (self.uint()?, self.uint()?);
                let n = self.gdelta()?;
                let m = self.gdelta()?;
                Rep::Grid { cols: nd as u32 + 2, rows: md as u32 + 2, col: n, row: m }
            }
            9 => {
                let d = self.uint()?;
                let v = self.gdelta()?;
                Rep::Grid { cols: d as u32 + 2, rows: 1, col: v, row: (0, 0) }
            }
            10 | 11 => {
                let d = self.uint()? as usize;
                let g = if t == 11 { self.uint()? as i64 } else { 1 };
                let mut v = vec![(0, 0)];
                let (mut ax, mut ay) = (0i64, 0i64);
                for _ in 0..d + 1 {
                    let (dx, dy) = self.gdelta()?;
                    ax += dx * g;
                    ay += dy * g;
                    v.push((ax, ay));
                }
                Rep::List(v)
            }
            _ => return Err(format!("Unknown repetition type {}", t)),
        })
    }
    fn interval(&mut self) -> R<(u64, u64)> {
        Ok(match self.uint()? {
            0 => (0, u64::MAX),
            1 => (0, self.uint()?),
            2 => (self.uint()?, u64::MAX),
            3 => {
                let v = self.uint()?;
                (v, v)
            }
            _ => (self.uint()?, self.uint()?),
        })
    }
}

fn oct(dir: u64, m: i64) -> (i64, i64) {
    match dir {
        0 => (m, 0),
        1 => (0, m),
        2 => (-m, 0),
        3 => (0, -m),
        4 => (m, m),
        5 => (-m, m),
        6 => (-m, -m),
        _ => (m, -m),
    }
}

#[derive(Clone, Debug)]
enum Rep {
    Grid { cols: u32, rows: u32, col: (i64, i64), row: (i64, i64) },
    List(Vec<(i64, i64)>),
}

impl Rep {
    fn offsets(&self) -> Vec<(i64, i64)> {
        match self {
            Rep::List(v) => v.clone(),
            Rep::Grid { cols, rows, col, row } => {
                let mut v = Vec::with_capacity((*cols as usize) * (*rows as usize));
                for i in 0..*cols as i64 {
                    for j in 0..*rows as i64 {
                        v.push((col.0 * i + row.0 * j, col.1 * i + row.1 * j));
                    }
                }
                v
            }
        }
    }
}

#[derive(Default)]
struct Modal {
    rep: Option<Rep>,
    px: i64,
    py: i64,
    pcell: Option<String>,
    layer: u64,
    dt: u64,
    tlayer: u64,
    ttype: u64,
    tx: i64,
    ty: i64,
    tstring: Option<String>,
    gx: i64,
    gy: i64,
    rel: bool,
    gw: u64,
    gh: u64,
    poly: Vec<(i64, i64)>,
    halfw: u64,
    path: Vec<(i64, i64)>,
    sext: i64,
    eext: i64,
    radius: u64,
}

enum Key {
    Num(u64),
    Name(String),
}

pub fn read(data: &[u8]) -> Result<(Library, String), String> {
    if !data.starts_with(MAGIC) {
        return Err("Not an OASIS file (missing %SEMI-OASIS header)".into());
    }
    let mut rd = Rd { frames: vec![(data[MAGIC.len()..].to_vec(), 0)] };
    let mut unit = 1000.0; // database units per µm
    let mut cellnames: HashMap<u64, String> = HashMap::new();
    let mut textstrings: HashMap<u64, String> = HashMap::new();
    let (mut next_cn, mut next_ts, mut next_pn, mut next_ps) = (0u64, 0u64, 0u64, 0u64);
    let mut layer_names: Vec<(String, (u64, u64), (u64, u64))> = vec![];
    let mut cells: Vec<(Key, Cell)> = vec![];
    let mut cur: Option<usize> = None;
    let mut m = Modal::default();
    let mut skipped: HashMap<&'static str, usize> = HashMap::new();
    let mut text_refs: Vec<(usize, usize, u64)> = vec![]; // (cell, shape, textstring ref)

    // helpers operate on raw DBU; scaling to µm happens when shapes are stored
    macro_rules! cell {
        () => {{
            if cur.is_none() {
                return Err("Geometry outside of a CELL in OASIS file".into());
            }
            &mut cells[cur.unwrap()].1
        }};
    }
    loop {
        let rid = match rd.uint() {
            Ok(r) => r,
            Err(_) => break, // tolerate files truncated after the last cell
        };
        let s = 1.0 / unit;
        let pt = |x: i64, y: i64| p(x as f64 * s, y as f64 * s);
        match rid {
            0 => {}
            1 => {
                let _ver = rd.string()?;
                unit = rd.real()?;
                if unit <= 0.0 {
                    return Err("Invalid OASIS unit".into());
                }
                let flag = rd.uint()?;
                if flag == 0 {
                    for _ in 0..12 {
                        rd.uint()?;
                    }
                }
            }
            2 => break,
            3 => {
                let n = rd.string()?;
                cellnames.insert(next_cn, n);
                next_cn += 1;
            }
            4 => {
                let n = rd.string()?;
                let r = rd.uint()?;
                cellnames.insert(r, n);
            }
            5 => {
                let n = rd.string()?;
                textstrings.insert(next_ts, n);
                next_ts += 1;
            }
            6 => {
                let n = rd.string()?;
                let r = rd.uint()?;
                textstrings.insert(r, n);
            }
            7 => {
                rd.string()?;
                next_pn += 1;
            }
            8 => {
                rd.string()?;
                rd.uint()?;
            }
            9 => {
                rd.string()?;
                next_ps += 1;
            }
            10 => {
                rd.string()?;
                rd.uint()?;
            }
            11 | 12 => {
                let n = rd.string()?;
                let li = rd.interval()?;
                let di = rd.interval()?;
                if rid == 11 {
                    layer_names.push((n, li, di));
                }
            }
            13 | 14 => {
                let key = if rid == 13 { Key::Num(rd.uint()?) } else { Key::Name(rd.string()?) };
                m = Modal::default();
                cells.push((key, Cell::new("")));
                cur = Some(cells.len() - 1);
            }
            15 => m.rel = false,
            16 => m.rel = true,
            17 | 18 => {
                let info = rd.byte()?;
                if info & 0x80 != 0 {
                    m.pcell = Some(if info & 0x40 != 0 { format!("#{}", rd.uint()?) } else { rd.string()? });
                }
                let (mut mag, mut ang, flip) = (1.0, 0.0, info & 1 != 0);
                if rid == 17 {
                    ang = 90.0 * ((info >> 1) & 3) as f64;
                } else {
                    if info & 0x04 != 0 {
                        mag = rd.real()?;
                    }
                    if info & 0x02 != 0 {
                        ang = rd.real()?;
                    }
                }
                if info & 0x20 != 0 {
                    let v = rd.sint()?;
                    m.px = if m.rel { m.px + v } else { v };
                }
                if info & 0x10 != 0 {
                    let v = rd.sint()?;
                    m.py = if m.rel { m.py + v } else { v };
                }
                let rep = if info & 0x08 != 0 {
                    let r = rd.repetition(&m.rep)?;
                    m.rep = Some(r.clone());
                    Some(r)
                } else {
                    None
                };
                let name = m.pcell.clone().ok_or("PLACEMENT without a cell")?;
                let origin = pt(m.px, m.py);
                let mk = |o: P| {
                    let mut r = CellRef::new(&name, o);
                    r.rot = ang;
                    r.mirror = flip;
                    r.mag = mag;
                    r
                };
                let c = cell!();
                match rep {
                    None => c.refs.push(mk(origin)),
                    Some(Rep::Grid { cols, rows, col, row }) => {
                        let mut r = mk(origin);
                        r.cols = cols;
                        r.rows = rows;
                        r.col_pitch = pt(col.0, col.1);
                        r.row_pitch = pt(row.0, row.1);
                        c.refs.push(r);
                    }
                    Some(Rep::List(v)) => {
                        for (dx, dy) in v {
                            c.refs.push(mk(origin + pt(dx, dy)));
                        }
                    }
                }
            }
            19 => {
                let info = rd.byte()?;
                let mut tref = None;
                if info & 0x40 != 0 {
                    if info & 0x20 != 0 {
                        tref = Some(rd.uint()?);
                        m.tstring = None;
                    } else {
                        m.tstring = Some(rd.string()?);
                    }
                }
                if info & 0x01 != 0 {
                    m.tlayer = rd.uint()?;
                }
                if info & 0x02 != 0 {
                    m.ttype = rd.uint()?;
                }
                if info & 0x10 != 0 {
                    let v = rd.sint()?;
                    m.tx = if m.rel { m.tx + v } else { v };
                }
                if info & 0x08 != 0 {
                    let v = rd.sint()?;
                    m.ty = if m.rel { m.ty + v } else { v };
                }
                let offs = if info & 0x04 != 0 {
                    let r = rd.repetition(&m.rep)?;
                    m.rep = Some(r.clone());
                    r.offsets()
                } else {
                    vec![(0, 0)]
                };
                let text = m.tstring.clone().unwrap_or_default();
                let (layer, dt, tx, ty) = (m.tlayer as u16, m.ttype as u16, m.tx, m.ty);
                let ci = cur.ok_or("TEXT outside of a CELL")?;
                for (dx, dy) in offs {
                    let c = &mut cells[ci].1;
                    c.shapes.push(Shape { layer, dt, g: Geom::Text { pos: pt(tx + dx, ty + dy), text: text.clone(), height: 5.0 } });
                    if let Some(r) = tref {
                        text_refs.push((ci, c.shapes.len() - 1, r));
                    }
                }
            }
            20..=27 | 33 => {
                let info = rd.byte()?;
                let has = |bit: u8| info & bit != 0;
                if has(0x01) {
                    m.layer = rd.uint()?;
                }
                if has(0x02) {
                    m.dt = rd.uint()?;
                }
                // record-specific fields before x/y
                let mut kind_geom: Option<Box<dyn Fn(i64, i64) -> Geom>> = None;
                match rid {
                    20 => {
                        if has(0x40) {
                            m.gw = rd.uint()?;
                        }
                        if has(0x20) {
                            m.gh = rd.uint()?;
                        }
                        if has(0x80) {
                            m.gh = m.gw;
                        }
                        let (w, h) = (m.gw as i64, m.gh as i64);
                        kind_geom = Some(Box::new(move |x, y| Geom::Rect { min: pt(x, y), max: pt(x + w, y + h) }));
                    }
                    21 => {
                        if has(0x20) {
                            m.poly = rd.point_list(true)?;
                        }
                        let pl = m.poly.clone();
                        kind_geom = Some(Box::new(move |x, y| {
                            let mut pts = vec![pt(x, y)];
                            pts.extend(pl.iter().map(|(dx, dy)| pt(x + dx, y + dy)));
                            pts.dedup();
                            if pts.len() > 1 && pts.first() == pts.last() {
                                pts.pop();
                            }
                            crate::gds::as_rect(&pts).unwrap_or(Geom::Polygon { pts })
                        }));
                    }
                    22 => {
                        if has(0x40) {
                            m.halfw = rd.uint()?;
                        }
                        if has(0x80) {
                            let sch = rd.uint()?;
                            let hw = m.halfw as i64;
                            match (sch >> 2) & 3 {
                                1 => m.sext = 0,
                                2 => m.sext = hw,
                                3 => m.sext = rd.sint()?,
                                _ => {}
                            }
                            match sch & 3 {
                                1 => m.eext = 0,
                                2 => m.eext = hw,
                                3 => m.eext = rd.sint()?,
                                _ => {}
                            }
                        }
                        if has(0x20) {
                            m.path = rd.point_list(false)?;
                        }
                        let (pl, hw, se, ee) = (m.path.clone(), m.halfw, m.sext, m.eext);
                        kind_geom = Some(Box::new(move |x, y| {
                            let mut pts = vec![pt(x, y)];
                            pts.extend(pl.iter().map(|(dx, dy)| pt(x + dx, y + dy)));
                            pts.dedup();
                            let n = pts.len();
                            if n >= 2 {
                                if se != 0 {
                                    let d = (pts[0] - pts[1]).norm();
                                    pts[0] = pts[0] + d * (se as f64 * s);
                                }
                                if ee != 0 {
                                    let d = (pts[n - 1] - pts[n - 2]).norm();
                                    pts[n - 1] = pts[n - 1] + d * (ee as f64 * s);
                                }
                            }
                            Geom::Path { pts, width: 2.0 * hw as f64 * s }
                        }));
                    }
                    23 | 24 | 25 => {
                        if has(0x40) {
                            m.gw = rd.uint()?;
                        }
                        if has(0x20) {
                            m.gh = rd.uint()?;
                        }
                        let da = if rid != 25 { rd.sint()? } else { 0 };
                        let db = if rid != 24 { rd.sint()? } else { 0 };
                        let (w, h, vert) = (m.gw as i64, m.gh as i64, has(0x80));
                        kind_geom = Some(Box::new(move |x, y| {
                            let q: [(i64, i64); 4] = if vert {
                                [(0, da.max(0)), (0, h + db.min(0)), (w, h - db.max(0)), (w, -da.min(0))]
                            } else {
                                [(da.max(0), h), (w + db.min(0), h), (w - db.max(0), 0), (-da.min(0), 0)]
                            };
                            let mut pts: Vec<P> = q.iter().map(|(a, b)| pt(x + a, y + b)).collect();
                            pts.dedup();
                            Geom::Polygon { pts }
                        }));
                    }
                    26 => {
                        if has(0x80) {
                            rd.uint()?;
                        }
                        if has(0x40) {
                            m.gw = rd.uint()?;
                        }
                        if has(0x20) {
                            m.gh = rd.uint()?;
                        }
                        *skipped.entry("CTRAPEZOID").or_default() += 1;
                    }
                    27 => {
                        if has(0x20) {
                            m.radius = rd.uint()?;
                        }
                        let r = m.radius as f64 * s;
                        kind_geom = Some(Box::new(move |x, y| Geom::Circle { c: pt(x, y), r, segs: 64 }));
                    }
                    33 => {
                        rd.uint()?; // attribute
                        rd.string()?;
                        *skipped.entry("XGEOMETRY").or_default() += 1;
                    }
                    _ => {}
                }
                if has(0x10) {
                    let v = rd.sint()?;
                    m.gx = if m.rel { m.gx + v } else { v };
                }
                if has(0x08) {
                    let v = rd.sint()?;
                    m.gy = if m.rel { m.gy + v } else { v };
                }
                let offs = if has(0x04) {
                    let r = rd.repetition(&m.rep)?;
                    m.rep = Some(r.clone());
                    r.offsets()
                } else {
                    vec![(0, 0)]
                };
                if let Some(f) = kind_geom {
                    let (layer, dt, gx, gy) = (m.layer as u16, m.dt as u16, m.gx, m.gy);
                    let c = cell!();
                    for (dx, dy) in offs {
                        c.shapes.push(Shape { layer, dt, g: f(gx + dx, gy + dy) });
                    }
                }
            }
            28 => {
                let info = rd.byte()?;
                if info & 0x04 != 0 {
                    if info & 0x02 != 0 {
                        rd.uint()?;
                    } else {
                        rd.string()?;
                    }
                }
                if info & 0x08 == 0 {
                    let u = (info >> 4) as u64;
                    let count = if u == 15 { rd.uint()? } else { u };
                    for _ in 0..count {
                        let t = rd.uint()?;
                        match t {
                            0..=7 => {
                                rd.real_of(t)?;
                            }
                            8 => {
                                rd.uint()?;
                            }
                            9 => {
                                rd.sint()?;
                            }
                            10..=12 => {
                                rd.string()?;
                            }
                            _ => {
                                rd.uint()?;
                            }
                        }
                    }
                }
            }
            29 => {}
            30 => {
                rd.uint()?;
                rd.string()?;
            }
            31 => {
                rd.uint()?;
                rd.string()?;
                rd.uint()?;
            }
            32 => {
                rd.uint()?;
                rd.string()?;
            }
            34 => {
                let ct = rd.uint()?;
                let ulen = rd.uint()? as usize;
                let clen = rd.uint()? as usize;
                let comp = rd.bytes(clen)?;
                if ct != 0 {
                    return Err(format!("Unsupported CBLOCK compression type {}", ct));
                }
                let mut out = Vec::with_capacity(ulen.min(1 << 28));
                flate2::read::DeflateDecoder::new(&comp[..]).read_to_end(&mut out).map_err(|e| format!("CBLOCK decompression failed: {}", e))?;
                rd.frames.push((out, 0));
            }
            _ => return Err(format!("Unknown OASIS record type {}", rid)),
        }
    }
    let _ = (next_pn, next_ps);
    // Resolve names
    for (ci, si, r) in text_refs {
        if let Some(t) = textstrings.get(&r) {
            if let Geom::Text { text, .. } = &mut cells[ci].1.shapes[si].g {
                *text = t.clone();
            }
        }
    }
    let name_of = |k: &Key| match k {
        Key::Num(n) => cellnames.get(n).cloned().unwrap_or_else(|| format!("CELL{}", n)),
        Key::Name(s) => s.clone(),
    };
    let mut lib = Library { name: "OASIS".into(), cells: vec![], layers: vec![] };
    let mut index: HashMap<String, usize> = HashMap::new();
    for (k, mut c) in cells {
        let name = name_of(&k);
        for r in &mut c.refs {
            if let Some(n) = r.cell.strip_prefix('#').and_then(|n| n.parse::<u64>().ok()) {
                r.cell = cellnames.get(&n).cloned().unwrap_or_else(|| format!("CELL{}", n));
            }
        }
        if let Some(&i) = index.get(&name) {
            let cm = lib.cell_mut(i);
            cm.shapes.extend(c.shapes);
            cm.refs.extend(c.refs);
        } else {
            c.name = name.clone();
            index.insert(name, lib.add_cell(c));
        }
    }
    if lib.cells.is_empty() {
        return Err("No cells found in OASIS file".into());
    }
    // drop references to cells that don't exist
    let names: Vec<String> = lib.cells.iter().map(|c| c.name.clone()).collect();
    for i in 0..lib.cells.len() {
        if lib.cells[i].refs.iter().any(|r| !names.contains(&r.cell)) {
            lib.cell_mut(i).refs.retain(|r| names.contains(&r.cell));
        }
    }
    lib.ensure_all_layers();
    for (name, li, di) in &layer_names {
        for l in &mut lib.layers {
            if (l.num as u64) >= li.0 && (l.num as u64) <= li.1 && (l.dt as u64) >= di.0 && (l.dt as u64) <= di.1 {
                l.name = name.clone();
            }
        }
    }
    lib.layers.sort_by_key(|l| (l.num, l.dt));
    let mut note = format!("OASIS: {} database units per µm", unit);
    if !skipped.is_empty() {
        let v: Vec<String> = skipped.iter().map(|(k, n)| format!("{} {}", n, k)).collect();
        note += &format!("; skipped unsupported: {}", v.join(", "));
    }
    Ok((lib, note))
}

// ------------------------------------------------------------------ writer

struct W {
    o: Vec<u8>,
}

impl W {
    fn u(&mut self, mut v: u64) {
        loop {
            let b = (v & 0x7f) as u8;
            v >>= 7;
            if v == 0 {
                self.o.push(b);
                return;
            }
            self.o.push(b | 0x80);
        }
    }
    fn s(&mut self, v: i64) {
        let m = v.unsigned_abs();
        self.u((m << 1) | if v < 0 { 1 } else { 0 });
    }
    fn b(&mut self, v: u8) {
        self.o.push(v);
    }
    fn str(&mut self, s: &str) {
        self.u(s.len() as u64);
        self.o.extend(s.as_bytes());
    }
    fn real(&mut self, v: f64) {
        if v.fract() == 0.0 && v.abs() < 1e15 {
            self.u(if v >= 0.0 { 0 } else { 1 });
            self.u(v.abs() as u64);
        } else {
            self.u(7);
            self.o.extend(v.to_le_bytes());
        }
    }
    fn gdelta(&mut self, dx: i64, dy: i64) {
        self.u((dx.unsigned_abs() << 2) | if dx < 0 { 2 } else { 0 } | 1);
        self.s(dy);
    }
    fn point_list(&mut self, pts: &[(i64, i64)]) {
        // type 4 (general g-deltas), relative to pts[0], which is excluded
        self.u(4);
        self.u((pts.len() - 1) as u64);
        for w in pts.windows(2) {
            self.gdelta(w[1].0 - w[0].0, w[1].1 - w[0].1);
        }
    }
}

fn db(v: f64) -> i64 {
    (v * 1000.0).round() as i64
}

pub fn write(lib: &Library) -> Result<Vec<u8>, String> {
    let mut w = W { o: MAGIC.to_vec() };
    // START
    w.u(1);
    w.str("1.0");
    w.real(1000.0); // grid steps per µm (1 nm)
    w.u(0); // offset flag: table offsets follow here
    for _ in 0..12 {
        w.u(0);
    }
    // names
    let index: HashMap<&str, usize> = lib.cells.iter().enumerate().map(|(i, c)| (c.name.as_str(), i)).collect();
    for c in &lib.cells {
        w.u(3);
        w.str(&c.name);
    }
    for l in &lib.layers {
        if !l.name.is_empty() {
            w.u(11);
            w.str(&l.name);
            w.u(3);
            w.u(l.num as u64);
            w.u(3);
            w.u(l.dt as u64);
        }
    }
    for (ci, c) in lib.cells.iter().enumerate() {
        w.u(13);
        w.u(ci as u64);
        let mut b = W { o: vec![] };
        for sh in &c.shapes {
            let (l, d) = (sh.layer as u64, sh.dt as u64);
            match &sh.g {
                Geom::Rect { min, max } => {
                    let (x0, y0, x1, y1) = (db(min.x), db(min.y), db(max.x), db(max.y));
                    if x1 <= x0 || y1 <= y0 {
                        continue;
                    }
                    b.u(20);
                    b.b(0x7B);
                    b.u(l);
                    b.u(d);
                    b.u((x1 - x0) as u64);
                    b.u((y1 - y0) as u64);
                    b.s(x0);
                    b.s(y0);
                }
                Geom::Circle { c, r, .. } => {
                    b.u(27);
                    b.b(0x3B);
                    b.u(l);
                    b.u(d);
                    b.u(db(*r).max(0) as u64);
                    b.s(db(c.x));
                    b.s(db(c.y));
                }
                Geom::Path { pts, width } => {
                    let mut q: Vec<(i64, i64)> = pts.iter().map(|p| (db(p.x), db(p.y))).collect();
                    q.dedup();
                    if q.len() < 2 {
                        continue;
                    }
                    b.u(22);
                    b.b(0xFB);
                    b.u(l);
                    b.u(d);
                    b.u((db(*width) / 2).max(0) as u64);
                    b.u(0b0101); // flush start and end
                    b.point_list(&q);
                    b.s(q[0].0);
                    b.s(q[0].1);
                }
                Geom::Text { pos, text, .. } => {
                    b.u(19);
                    b.b(0x5B);
                    b.str(text);
                    b.u(l);
                    b.u(d);
                    b.s(db(pos.x));
                    b.s(db(pos.y));
                }
                g => {
                    let mut q: Vec<(i64, i64)> = g.outline().iter().map(|p| (db(p.x), db(p.y))).collect();
                    q.dedup();
                    while q.len() > 1 && q.first() == q.last() {
                        q.pop();
                    }
                    if q.len() < 3 {
                        continue;
                    }
                    b.u(21);
                    b.b(0x3B);
                    b.u(l);
                    b.u(d);
                    b.point_list(&q);
                    b.s(q[0].0);
                    b.s(q[0].1);
                }
            }
        }
        for r in &c.refs {
            let Some(&ti) = index.get(r.cell.as_str()) else { continue };
            let rot = r.rot.rem_euclid(360.0);
            let quarter = (rot / 90.0).round();
            let simple = (rot - quarter * 90.0).abs() < 1e-9 && (r.mag - 1.0).abs() < 1e-12;
            let arr = r.is_array();
            if simple {
                b.u(17);
                let aa = (quarter as u8) % 4;
                b.b(0x80 | 0x40 | 0x20 | 0x10 | if arr { 0x08 } else { 0 } | (aa << 1) | r.mirror as u8);
                b.u(ti as u64);
            } else {
                b.u(18);
                let mbit = if (r.mag - 1.0).abs() > 1e-12 { 0x04 } else { 0 };
                let abit = if rot != 0.0 { 0x02 } else { 0 };
                b.b(0x80 | 0x40 | 0x20 | 0x10 | if arr { 0x08 } else { 0 } | mbit | abit | r.mirror as u8);
                b.u(ti as u64);
                if mbit != 0 {
                    b.real(r.mag);
                }
                if abit != 0 {
                    b.real(rot);
                }
            }
            b.s(db(r.origin.x));
            b.s(db(r.origin.y));
            if arr {
                let (cp, rp) = ((db(r.col_pitch.x), db(r.col_pitch.y)), (db(r.row_pitch.x), db(r.row_pitch.y)));
                if r.cols > 1 && r.rows > 1 {
                    b.u(8);
                    b.u((r.cols - 2) as u64);
                    b.u((r.rows - 2) as u64);
                    b.gdelta(cp.0, cp.1);
                    b.gdelta(rp.0, rp.1);
                } else if r.cols > 1 {
                    b.u(9);
                    b.u((r.cols - 2) as u64);
                    b.gdelta(cp.0, cp.1);
                } else {
                    b.u(9);
                    b.u((r.rows - 2) as u64);
                    b.gdelta(rp.0, rp.1);
                }
            }
        }
        if !b.o.is_empty() {
            let mut enc = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
            enc.write_all(&b.o).map_err(|e| e.to_string())?;
            let comp = enc.finish().map_err(|e| e.to_string())?;
            w.u(34);
            w.u(0);
            w.u(b.o.len() as u64);
            w.u(comp.len() as u64);
            w.o.extend(comp);
        }
    }
    // END record: exactly 256 bytes
    w.u(2);
    w.u(252);
    w.o.extend(std::iter::repeat(0u8).take(252));
    w.u(0); // no validation
    Ok(w.o)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let mut lib = Library::new();
        lib.layers[0].name = "Fine".into();
        let sub = lib.add_cell(Cell::new("SUB"));
        let c = lib.cell_mut(sub);
        c.shapes.push(Shape { layer: 1, dt: 0, g: Geom::Rect { min: p(0.0, 0.0), max: p(1.5, 2.25) } });
        c.shapes.push(Shape { layer: 2, dt: 3, g: Geom::Polygon { pts: vec![p(0., 0.), p(5., 0.), p(5., 5.), p(2., 1.)] } });
        c.shapes.push(Shape { layer: 2, dt: 0, g: Geom::Path { pts: vec![p(0., 0.), p(10., 0.), p(10., -3.)], width: 0.1 } });
        c.shapes.push(Shape { layer: 4, dt: 0, g: Geom::Circle { c: p(-3.0, 2.0), r: 1.25, segs: 64 } });
        c.shapes.push(Shape { layer: 3, dt: 1, g: Geom::Text { pos: p(1.0, -1.0), text: "A1".into(), height: 5.0 } });
        let mut r = CellRef::new("SUB", p(10.0, 20.0));
        r.rot = 90.0;
        r.mirror = true;
        r.cols = 3;
        r.rows = 2;
        r.col_pitch = p(0.0, 7.0);
        r.row_pitch = p(-9.0, 0.0);
        lib.cell_mut(0).refs.push(r.clone());
        let mut r2 = CellRef::new("SUB", p(-5.0, 0.0));
        r2.rot = 30.0;
        r2.mag = 2.0;
        lib.cell_mut(0).refs.push(r2);
        let bytes = write(&lib).unwrap();
        let (back, _) = read(&bytes).unwrap();
        assert_eq!(back.cells.len(), 2);
        let bs = &back.cells[back.cell_index("SUB").unwrap()].shapes;
        for (a, b) in lib.cells[sub].shapes.iter().zip(bs.iter()) {
            assert_eq!(a, b);
        }
        let top = &back.cells[back.cell_index("TOP").unwrap()];
        let br = &top.refs[0];
        assert_eq!((br.cols, br.rows, br.mirror), (3, 2, true));
        assert!((br.rot - 90.0).abs() < 1e-9);
        assert!((br.col_pitch - r.col_pitch).len() < 1e-9 && (br.row_pitch - r.row_pitch).len() < 1e-9);
        assert!((top.refs[1].rot - 30.0).abs() < 1e-9 && (top.refs[1].mag - 2.0).abs() < 1e-12);
        assert_eq!(back.layers.iter().find(|l| l.num == 1 && l.dt == 0).unwrap().name, "Fine");
    }
    #[test]
    fn manhattan_point_list_and_repetition() {
        // Hand-built cell: a polygon with type-0 point list (implicit closing vertex)
        // repeated by a type-1 grid (2x2), and a type-2 point list.
        let mut w = W { o: MAGIC.to_vec() };
        w.u(1);
        w.str("1.0");
        w.real(1000.0);
        w.u(0);
        for _ in 0..12 {
            w.u(0);
        }
        w.u(14);
        w.str("T");
        w.u(21);
        w.b(0x3F); // P X Y R D L
        w.u(1);
        w.u(0);
        w.u(0); // type 0: horizontal first
        w.u(3);
        w.s(2000);
        w.s(1000);
        w.s(-1000); // implied last vertex closes an L-shape
        w.s(0);
        w.s(0);
        w.u(1); // repetition type 1
        w.u(0);
        w.u(0);
        w.u(5000);
        w.u(5000);
        w.u(2);
        w.u(252);
        w.o.extend(std::iter::repeat(0u8).take(252));
        w.u(0);
        let (lib, _) = read(&w.o).unwrap();
        let s = &lib.cells[0].shapes;
        assert_eq!(s.len(), 4);
        let pts = s[0].g.outline();
        assert_eq!(pts.len(), 5, "{:?}", pts);
        // area of polygon (0,0)(2,0)(2,1)(1,1)(1,?)... check closure is Manhattan
        let n = pts.len();
        for i in 0..n {
            let (a, b) = (pts[i], pts[(i + 1) % n]);
            assert!(a.x == b.x || a.y == b.y, "non-manhattan edge {:?}->{:?}", a, b);
        }
    }
}

#[cfg(test)]
mod interop {
    use super::*;
    /// Writes sample files for checking with other tools: `cargo test -- --ignored`
    #[test]
    #[ignore]
    fn write_samples() {
        let dir = std::env::temp_dir().join("masklab_x");
        let dir = dir.as_path();
        std::fs::create_dir_all(dir).unwrap();
        let mut lib = crate::cif::read(include_str!("../../examples/demo.cif")).unwrap();
        // add variety: circle, rotated+magnified ref, array, zero-width path, polygon
        let top = lib.cell_index("TOP").unwrap();
        let c = lib.cell_mut(top);
        c.shapes.push(Shape { layer: 5, dt: 0, g: Geom::Circle { c: p(30.0, 30.0), r: 4.0, segs: 64 } });
        c.shapes.push(Shape { layer: 6, dt: 2, g: Geom::Polygon { pts: vec![p(0., -80.), p(20., -80.), p(25., -70.), p(10., -60.)] } });
        c.shapes.push(Shape { layer: 7, dt: 0, g: Geom::Path { pts: vec![p(-50., -50.), p(-40., -45.)], width: 0.0 } });
        let mut r = CellRef::new("CROSS", p(-30.0, -30.0));
        r.cols = 4;
        r.rows = 3;
        r.col_pitch = p(15.0, 0.0);
        r.row_pitch = p(0.0, 12.0);
        c.refs.push(r);
        let mut r2 = CellRef::new("CROSS", p(40.0, -40.0));
        r2.rot = 45.0;
        r2.mag = 1.5;
        c.refs.push(r2);
        std::fs::write(dir.join("mk.oas"), write(&lib).unwrap()).unwrap();
        std::fs::write(dir.join("mk.gds"), crate::gds::write(&lib).unwrap()).unwrap();
        std::fs::write(dir.join("mk.gds.gz"), crate::gds::gzip(&crate::gds::write(&lib).unwrap()).unwrap()).unwrap();
        std::fs::write(dir.join("mk.dxf"), crate::dxf::write(&lib)).unwrap();
        std::fs::write(dir.join("mk.cif"), crate::cif::write(&lib)).unwrap();
        std::fs::write(dir.join("mk.svg"), crate::svg::write(&lib, top, false)).unwrap();
    }
    /// Writes the demo library as JSON (used to make documentation screenshots).
    #[test]
    #[ignore]
    fn dump_demo_json() {
        let lib = crate::cif::read(include_str!("../../examples/demo.cif")).unwrap();
        std::fs::write(std::env::temp_dir().join("masklab_demo_lib.json"), serde_json::to_string(&lib).unwrap()).unwrap();
    }
    /// Reads files written by KLayout (made by the interop script) and prints a summary.
    #[test]
    #[ignore]
    fn read_klayout_files() {
        for f in ["kl_default.oas", "kl_strict.oas", "kl_nocomp.oas"] {
            let path = std::env::temp_dir().join("masklab_x").join(f);
            let Ok(b) = std::fs::read(&path) else { continue };
            let (lib, note) = read(&b).unwrap_or_else(|e| panic!("{}: {}", f, e));
            let mut shapes = vec![];
            for t in lib.top_cells() {
                lib.flatten_into(t, &Xf::ID, 0, &mut shapes);
            }
            let mut area: std::collections::BTreeMap<(u16, u16), f64> = Default::default();
            for s in &shapes {
                if let Some(c) = crate::boolean::geom_contour(&s.g) {
                    *area.entry((s.layer, s.dt)).or_default() += signed_area(&c).abs();
                }
            }
            println!("RESULT {} cells={} flat_shapes={} note={}", f, lib.cells.len(), shapes.len(), note);
            for (k, a) in area {
                println!("AREA {} {}/{} {:.4}", f, k.0, k.1, a);
            }
        }
    }
}
