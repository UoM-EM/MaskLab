//! Minimal ASCII DXF import: LWPOLYLINE, POLYLINE/VERTEX, LINE, CIRCLE, ARC,
//! SOLID, TEXT/MTEXT, BLOCK + INSERT (incl. arrays). Units from $INSUNITS
//! unless overridden.

use crate::geom::*;
use crate::model::*;
use std::collections::HashMap;

/// µm per drawing unit for a $INSUNITS code.
pub fn insunits_scale(code: i64) -> Option<f64> {
    Some(match code {
        1 => 25400.0,   // inch
        2 => 304800.0,  // foot
        4 => 1000.0,    // mm
        5 => 10000.0,   // cm
        6 => 1e6,       // m
        8 => 0.0254,    // microinch
        9 => 25.4,      // mil
        12 => 1e-3,     // nm
        13 => 1.0,      // µm
        14 => 1e5,      // dm
        _ => return None,
    })
}

struct Ent {
    kind: String,
    codes: Vec<(i32, String)>,
}

impl Ent {
    fn f(&self, code: i32) -> Option<f64> {
        self.codes.iter().find(|(c, _)| *c == code).and_then(|(_, v)| v.trim().parse().ok())
    }
    fn s(&self, code: i32) -> Option<&str> {
        self.codes.iter().find(|(c, _)| *c == code).map(|(_, v)| v.trim())
    }
    fn all(&self, code: i32) -> Vec<f64> {
        self.codes.iter().filter(|(c, _)| *c == code).filter_map(|(_, v)| v.trim().parse().ok()).collect()
    }
}

fn bulge_pts(a: P, b: P, bulge: f64, out: &mut Vec<P>) {
    // Arc from a to b with given bulge (tan(theta/4)); appends intermediate points (not b).
    out.push(a);
    if bulge.abs() < 1e-9 {
        return;
    }
    let theta = 4.0 * bulge.atan();
    let chord = b - a;
    let l = chord.len();
    if l == 0.0 {
        return;
    }
    let r = l / (2.0 * (theta / 2.0).sin());
    let mid = (a + b) * 0.5;
    let h = r * (theta / 2.0).cos();
    let n = chord.perp().norm();
    let c = mid + n * h;
    let a0 = (a.y - c.y).atan2(a.x - c.x);
    let steps = ((theta.abs() / std::f64::consts::TAU) * 64.0).ceil().max(2.0) as usize;
    for k in 1..steps {
        let t = a0 + theta * k as f64 / steps as f64;
        out.push(p(c.x + r.abs() * t.cos(), c.y + r.abs() * t.sin()));
    }
}

pub fn read(text: &str, unit_override: Option<f64>) -> Result<(Library, String), String> {
    let lines: Vec<&str> = text.lines().collect();
    if lines.len() < 4 {
        return Err("Empty DXF file".into());
    }
    let mut pairs: Vec<(i32, String)> = Vec::with_capacity(lines.len() / 2);
    let mut i = 0;
    while i + 1 < lines.len() {
        let code: i32 = lines[i].trim().parse().map_err(|_| format!("Not an ASCII DXF file (line {})", i + 1))?;
        pairs.push((code, lines[i + 1].to_string()));
        i += 2;
    }
    // Header units
    let mut ins: Option<i64> = None;
    for w in pairs.windows(2) {
        if w[0].0 == 9 && w[0].1.trim() == "$INSUNITS" {
            ins = w[1].1.trim().parse().ok();
        }
    }
    let (scale, unit_note) = match unit_override {
        Some(s) => (s, format!("{} µm per unit (chosen)", s)),
        None => match ins.and_then(insunits_scale) {
            Some(s) => (s, format!("{} µm per unit (from file)", s)),
            None => (1.0, "units not stated in file; assumed µm".into()),
        },
    };
    // Split into entities, tracking section and blocks.
    let mut section = String::new();
    let mut blocks: Vec<(String, P, Vec<Ent>)> = vec![];
    let mut top: Vec<Ent> = vec![];
    let mut cur_block: Option<(String, P, Vec<Ent>)> = None;
    let mut cur: Option<Ent> = None;
    let mut k = 0;
    while k < pairs.len() {
        let (code, val) = (&pairs[k].0, pairs[k].1.trim());
        if *code == 0 {
            if let Some(e) = cur.take() {
                match &mut cur_block {
                    Some(b) => b.2.push(e),
                    None if section == "ENTITIES" => top.push(e),
                    None => {}
                }
            }
            match val {
                "SECTION" => {
                    if k + 1 < pairs.len() && pairs[k + 1].0 == 2 {
                        section = pairs[k + 1].1.trim().to_string();
                    }
                }
                "ENDSEC" => section.clear(),
                "BLOCK" => {
                    let mut name = String::new();
                    let (mut bx, mut by) = (0.0, 0.0);
                    let mut j = k + 1;
                    while j < pairs.len() && pairs[j].0 != 0 {
                        match pairs[j].0 {
                            2 => name = pairs[j].1.trim().to_string(),
                            10 => bx = pairs[j].1.trim().parse().unwrap_or(0.0),
                            20 => by = pairs[j].1.trim().parse().unwrap_or(0.0),
                            _ => {}
                        }
                        j += 1;
                    }
                    cur_block = Some((name, p(bx, by), vec![]));
                    k = j;
                    continue;
                }
                "ENDBLK" => {
                    if let Some(b) = cur_block.take() {
                        blocks.push(b);
                    }
                }
                "EOF" => break,
                _ => {
                    if section == "ENTITIES" || cur_block.is_some() {
                        cur = Some(Ent { kind: val.to_string(), codes: vec![] });
                    }
                }
            }
        } else if let Some(e) = cur.as_mut() {
            e.codes.push((*code, pairs[k].1.clone()));
        }
        k += 1;
    }
    let mut layer_ids: HashMap<String, u16> = HashMap::new();
    let mut next_layer = 1u16;
    let mut lib = Library { name: "DXF".into(), cells: vec![], layers: vec![] };
    let mut layer_for = |name: &str, layer_ids: &mut HashMap<String, u16>| -> u16 {
        if let Some(&n) = layer_ids.get(name) {
            return n;
        }
        let n = match name.trim().parse::<u16>() {
            Ok(v) if !layer_ids.values().any(|&x| x == v) => v,
            _ => {
                while layer_ids.values().any(|&x| x == next_layer) {
                    next_layer += 1;
                }
                next_layer
            }
        };
        layer_ids.insert(name.to_string(), n);
        n
    };
    let mut skipped: HashMap<String, usize> = HashMap::new();
    let mut convert = |ents: &[Ent], base: P, cell: &mut Cell, layer_ids: &mut HashMap<String, u16>| {
        let sc = |q: P| (q - base) * scale;
        let mut i = 0;
        while i < ents.len() {
            let e = &ents[i];
            let layer = layer_for(e.s(8).unwrap_or("0"), layer_ids);
            match e.kind.as_str() {
                "LWPOLYLINE" => {
                    let xs = e.all(10);
                    let ys = e.all(20);
                    // bulges are listed per vertex (42), only when present: rebuild per-vertex order
                    let mut verts: Vec<(P, f64)> = vec![];
                    for (c, v) in &e.codes {
                        match c {
                            10 => verts.push((p(v.trim().parse().unwrap_or(0.0), 0.0), 0.0)),
                            20 => {
                                if let Some(l) = verts.last_mut() {
                                    l.0.y = v.trim().parse().unwrap_or(0.0);
                                }
                            }
                            42 => {
                                if let Some(l) = verts.last_mut() {
                                    l.1 = v.trim().parse().unwrap_or(0.0);
                                }
                            }
                            _ => {}
                        }
                    }
                    let _ = (xs, ys);
                    let closed = e.f(70).map_or(false, |f| (f as i64) & 1 == 1);
                    let width = e.f(43).unwrap_or(0.0) * scale;
                    let n = verts.len();
                    let mut pts = vec![];
                    for j in 0..n {
                        let (a, bulge) = verts[j];
                        if j + 1 < n || closed {
                            let b = verts[(j + 1) % n].0;
                            bulge_pts(sc(a), sc(b), bulge, &mut pts);
                        } else {
                            pts.push(sc(a));
                        }
                    }
                    push_poly(cell, layer, pts, closed, width);
                }
                "POLYLINE" => {
                    let closed = e.f(70).map_or(false, |f| (f as i64) & 1 == 1);
                    let width = e.f(40).unwrap_or(0.0) * scale;
                    let mut verts: Vec<(P, f64)> = vec![];
                    let mut j = i + 1;
                    while j < ents.len() && ents[j].kind == "VERTEX" {
                        let v = &ents[j];
                        verts.push((p(v.f(10).unwrap_or(0.0), v.f(20).unwrap_or(0.0)), v.f(42).unwrap_or(0.0)));
                        j += 1;
                    }
                    if j < ents.len() && ents[j].kind == "SEQEND" {
                        j += 1;
                    }
                    let n = verts.len();
                    let mut pts = vec![];
                    for t in 0..n {
                        if t + 1 < n || closed {
                            bulge_pts(sc(verts[t].0), sc(verts[(t + 1) % n].0), verts[t].1, &mut pts);
                        } else {
                            pts.push(sc(verts[t].0));
                        }
                    }
                    push_poly(cell, layer, pts, closed, width);
                    i = j;
                    continue;
                }
                "LINE" => {
                    let a = sc(p(e.f(10).unwrap_or(0.0), e.f(20).unwrap_or(0.0)));
                    let b = sc(p(e.f(11).unwrap_or(0.0), e.f(21).unwrap_or(0.0)));
                    cell.shapes.push(Shape { layer, dt: 0, g: Geom::Path { pts: vec![a, b], width: 0.0 } });
                }
                "CIRCLE" => {
                    let c = sc(p(e.f(10).unwrap_or(0.0), e.f(20).unwrap_or(0.0)));
                    let r = e.f(40).unwrap_or(0.0) * scale;
                    if r > 0.0 {
                        cell.shapes.push(Shape { layer, dt: 0, g: Geom::Circle { c, r, segs: 64 } });
                    }
                }
                "ARC" => {
                    let c = sc(p(e.f(10).unwrap_or(0.0), e.f(20).unwrap_or(0.0)));
                    let r = e.f(40).unwrap_or(0.0) * scale;
                    let a0 = e.f(50).unwrap_or(0.0);
                    let mut a1 = e.f(51).unwrap_or(360.0);
                    if a1 < a0 {
                        a1 += 360.0;
                    }
                    let n = (((a1 - a0) / 360.0) * 64.0).ceil().max(2.0) as usize;
                    let pts = (0..=n)
                        .map(|k| {
                            let t = (a0 + (a1 - a0) * k as f64 / n as f64).to_radians();
                            p(c.x + r * t.cos(), c.y + r * t.sin())
                        })
                        .collect();
                    cell.shapes.push(Shape { layer, dt: 0, g: Geom::Path { pts, width: 0.0 } });
                }
                "SOLID" | "3DFACE" => {
                    let mut pts = vec![];
                    for (cx, cy) in [(10, 20), (11, 21), (13, 23), (12, 22)] {
                        if let (Some(x), Some(y)) = (e.f(cx), e.f(cy)) {
                            pts.push(sc(p(x, y)));
                        }
                    }
                    pts.dedup();
                    push_poly(cell, layer, pts, true, 0.0);
                }
                "TEXT" | "MTEXT" => {
                    let pos = sc(p(e.f(10).unwrap_or(0.0), e.f(20).unwrap_or(0.0)));
                    let h = e.f(40).unwrap_or(1.0) * scale;
                    let t = e.s(1).unwrap_or("").to_string();
                    if !t.is_empty() {
                        cell.shapes.push(Shape { layer, dt: 0, g: Geom::Text { pos, text: t, height: h } });
                    }
                }
                "INSERT" => {
                    let name = e.s(2).unwrap_or("").to_string();
                    let mut r = CellRef::new(&name, sc(p(e.f(10).unwrap_or(0.0), e.f(20).unwrap_or(0.0))));
                    let sx = e.f(41).unwrap_or(1.0);
                    let sy = e.f(42).unwrap_or(sx);
                    r.rot = e.f(50).unwrap_or(0.0);
                    r.mag = sx.abs();
                    r.mirror = sx * sy < 0.0;
                    if sx < 0.0 {
                        r.rot += 180.0; // x-mirror = y-mirror rotated by 180°
                    }
                    r.cols = e.f(70).unwrap_or(1.0).max(1.0) as u32;
                    r.rows = e.f(71).unwrap_or(1.0).max(1.0) as u32;
                    let (dx, dy) = (e.f(44).unwrap_or(0.0) * scale, e.f(45).unwrap_or(0.0) * scale);
                    let rot = Xf::placement(p(0.0, 0.0), r.rot, false, 1.0);
                    r.col_pitch = rot.apply_vec(p(dx, 0.0));
                    r.row_pitch = rot.apply_vec(p(0.0, dy));
                    cell.refs.push(r);
                }
                other => *skipped.entry(other.to_string()).or_default() += 1,
            }
            i += 1;
        }
    };
    for (name, base, ents) in &blocks {
        if name.starts_with('*') {
            continue; // model/paper space blocks
        }
        let mut c = Cell::new(name);
        convert(ents, *base, &mut c, &mut layer_ids);
        lib.add_cell(c);
    }
    let mut topc = Cell::new("TOP");
    convert(&top, p(0.0, 0.0), &mut topc, &mut layer_ids);
    if lib.cell_index("TOP").is_some() {
        topc.name = "TOP_DXF".into();
    }
    // drop references to unknown blocks
    let names: Vec<String> = lib.cells.iter().map(|c| c.name.clone()).chain(std::iter::once(topc.name.clone())).collect();
    topc.refs.retain(|r| names.contains(&r.cell));
    for ci in 0..lib.cells.len() {
        lib.cell_mut(ci).refs.retain(|r| names.contains(&r.cell));
    }
    lib.cells.insert(0, std::sync::Arc::new(topc));
    lib.ensure_all_layers();
    for (name, n) in &layer_ids {
        if let Some(i) = lib.layer_index(*n, 0) {
            lib.layers[i].name = name.clone();
        }
    }
    lib.layers.sort_by_key(|l| (l.num, l.dt));
    if lib.cells.iter().all(|c| c.shapes.is_empty() && c.refs.is_empty()) {
        return Err("No supported entities found in DXF file".into());
    }
    let mut note = format!("DXF: {}", unit_note);
    if !skipped.is_empty() {
        let mut v: Vec<String> = skipped.iter().map(|(k, n)| format!("{} {}", n, k)).collect();
        v.sort();
        note += &format!("; skipped unsupported: {}", v.join(", "));
    }
    Ok((lib, note))
}

fn push_poly(cell: &mut Cell, layer: u16, mut pts: Vec<P>, closed: bool, width: f64) {
    pts.dedup();
    if closed && pts.len() > 1 && pts.first() == pts.last() {
        pts.pop();
    }
    if closed && pts.len() >= 3 {
        let g = crate::gds::as_rect(&pts).unwrap_or(Geom::Polygon { pts });
        cell.shapes.push(Shape { layer, dt: 0, g });
    } else if pts.len() >= 2 {
        cell.shapes.push(Shape { layer, dt: 0, g: Geom::Path { pts, width } });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lwpolyline_and_circle() {
        let d = "0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n0\nLWPOLYLINE\n8\nMETAL\n90\n4\n70\n1\n10\n0\n20\n0\n10\n1\n20\n0\n10\n1\n20\n2\n10\n0\n20\n2\n0\nCIRCLE\n8\n5\n10\n3\n20\n3\n40\n0.5\n0\nENDSEC\n0\nEOF\n";
        let (lib, _) = read(d, None).unwrap();
        let s = &lib.cells[0].shapes;
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].g, Geom::Rect { min: p(0.0, 0.0), max: p(1000.0, 2000.0) });
        assert!(matches!(s[1].g, Geom::Circle { r, .. } if (r - 500.0).abs() < 1e-9));
        assert_eq!(s[1].layer, 5);
    }
}

// ------------------------------------------------------------------ writer

fn dxf_layer_name(l: u16, d: u16) -> String {
    if d == 0 { l.to_string() } else { format!("L{}D{}", l, d) }
}

/// Write an ASCII DXF (R12 entities, units µm). Cells become blocks, the top
/// cells' contents go into the drawing.
pub fn write(lib: &Library) -> String {
    use std::fmt::Write as _;
    let mut s = String::new();
    let pair = |s: &mut String, c: i32, v: &str| {
        let _ = writeln!(s, "{}\n{}", c, v);
    };
    let f = |v: f64| format!("{:.6}", v);
    pair(&mut s, 0, "SECTION");
    pair(&mut s, 2, "HEADER");
    pair(&mut s, 9, "$ACADVER");
    pair(&mut s, 1, "AC1009");
    pair(&mut s, 9, "$INSUNITS");
    pair(&mut s, 70, "13");
    pair(&mut s, 0, "ENDSEC");
    // layer table
    let mut keys: Vec<(u16, u16)> = lib.cells.iter().flat_map(|c| c.shapes.iter().map(|x| (x.layer, x.dt))).collect();
    keys.sort();
    keys.dedup();
    pair(&mut s, 0, "SECTION");
    pair(&mut s, 2, "TABLES");
    pair(&mut s, 0, "TABLE");
    pair(&mut s, 2, "LAYER");
    pair(&mut s, 70, &keys.len().to_string());
    for (i, (l, d)) in keys.iter().enumerate() {
        pair(&mut s, 0, "LAYER");
        pair(&mut s, 2, &dxf_layer_name(*l, *d));
        pair(&mut s, 70, "0");
        pair(&mut s, 62, &((i % 254) + 1).to_string());
        pair(&mut s, 6, "CONTINUOUS");
    }
    pair(&mut s, 0, "ENDTAB");
    pair(&mut s, 0, "ENDSEC");
    let tops = lib.top_cells();
    let emit_cell = |s: &mut String, c: &Cell| {
        let mut pair = |c: i32, v: &str| {
            let _ = writeln!(s, "{}\n{}", c, v);
        };
        for sh in &c.shapes {
            let ln = dxf_layer_name(sh.layer, sh.dt);
            match &sh.g {
                Geom::Circle { c, r, .. } => {
                    pair(0, "CIRCLE");
                    pair(8, &ln);
                    pair(10, &f(c.x));
                    pair(20, &f(c.y));
                    pair(40, &f(*r));
                }
                Geom::Text { pos, text, height } => {
                    pair(0, "TEXT");
                    pair(8, &ln);
                    pair(10, &f(pos.x));
                    pair(20, &f(pos.y));
                    pair(40, &f(*height));
                    pair(1, text);
                }
                Geom::Path { pts, width } => {
                    pair(0, "POLYLINE");
                    pair(8, &ln);
                    pair(66, "1");
                    pair(70, "0");
                    pair(40, &f(*width));
                    pair(41, &f(*width));
                    for q in pts {
                        pair(0, "VERTEX");
                        pair(8, &ln);
                        pair(10, &f(q.x));
                        pair(20, &f(q.y));
                    }
                    pair(0, "SEQEND");
                }
                g => {
                    pair(0, "POLYLINE");
                    pair(8, &ln);
                    pair(66, "1");
                    pair(70, "1");
                    for q in g.outline() {
                        pair(0, "VERTEX");
                        pair(8, &ln);
                        pair(10, &f(q.x));
                        pair(20, &f(q.y));
                    }
                    pair(0, "SEQEND");
                }
            }
        }
        for r in &c.refs {
            let plain = r.col_pitch.y.abs() < 1e-12 && r.row_pitch.x.abs() < 1e-12 && r.rot.rem_euclid(360.0) < 1e-9;
            let insts: Vec<(P, u32, u32)> = if !r.is_array() || plain {
                vec![(r.origin, r.cols.max(1), r.rows.max(1))]
            } else {
                r.instance_xfs().iter().map(|x| (p(x.c, x.f), 1, 1)).collect()
            };
            for (o, cols, rows) in insts {
                pair(0, "INSERT");
                pair(8, "0");
                pair(2, &r.cell);
                pair(10, &f(o.x));
                pair(20, &f(o.y));
                pair(41, &f(r.mag));
                pair(42, &f(if r.mirror { -r.mag } else { r.mag }));
                pair(50, &f(r.rot));
                if cols > 1 || rows > 1 {
                    pair(70, &cols.to_string());
                    pair(71, &rows.to_string());
                    pair(44, &f(r.col_pitch.x));
                    pair(45, &f(r.row_pitch.y));
                }
            }
        }
    };
    pair(&mut s, 0, "SECTION");
    pair(&mut s, 2, "BLOCKS");
    for (i, c) in lib.cells.iter().enumerate() {
        if tops.contains(&i) && lib.cells.iter().all(|o| o.refs.iter().all(|r| r.cell != c.name)) && tops.len() == 1 {
            continue; // the single top cell is the drawing itself
        }
        pair(&mut s, 0, "BLOCK");
        pair(&mut s, 8, "0");
        pair(&mut s, 2, &c.name);
        pair(&mut s, 70, "0");
        pair(&mut s, 10, "0");
        pair(&mut s, 20, "0");
        emit_cell(&mut s, c);
        pair(&mut s, 0, "ENDBLK");
    }
    pair(&mut s, 0, "ENDSEC");
    pair(&mut s, 0, "SECTION");
    pair(&mut s, 2, "ENTITIES");
    if tops.len() == 1 {
        emit_cell(&mut s, &lib.cells[tops[0]]);
    } else {
        for &t in &tops {
            let _ = writeln!(s, "0\nINSERT\n8\n0\n2\n{}\n10\n0\n20\n0", lib.cells[t].name);
        }
    }
    pair(&mut s, 0, "ENDSEC");
    pair(&mut s, 0, "EOF");
    s
}

#[cfg(test)]
mod write_tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let mut lib = Library::new();
        let sub = lib.add_cell(Cell::new("SUB"));
        lib.cell_mut(sub).shapes.push(Shape { layer: 2, dt: 0, g: Geom::Rect { min: p(0., 0.), max: p(3., 1.) } });
        lib.cell_mut(0).shapes.push(Shape { layer: 1, dt: 0, g: Geom::Circle { c: p(5., 5.), r: 2.0, segs: 64 } });
        let mut r = CellRef::new("SUB", p(10., 0.));
        r.rot = 90.0;
        r.mirror = true;
        lib.cell_mut(0).refs.push(r);
        let txt = write(&lib);
        let (back, _) = read(&txt, None).unwrap();
        let top = back.cells.iter().find(|c| c.name == "TOP").unwrap();
        assert_eq!(top.shapes.len(), 1);
        assert_eq!(top.refs.len(), 1);
        assert_eq!(top.refs[0].cell, "SUB");
        let x0 = top.refs[0].xf();
        let x1 = lib.cells[0].refs[0].xf();
        for q in [p(1.0, 0.0), p(0.0, 1.0)] {
            assert!((x0.apply(q) - x1.apply(q)).len() < 1e-6, "{:?} {:?}", x0, x1);
        }
        let s = back.cells.iter().find(|c| c.name == "SUB").unwrap();
        assert_eq!(s.shapes[0].g, Geom::Rect { min: p(0., 0.), max: p(3., 1.) });
    }
}
