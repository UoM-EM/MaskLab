//! Caltech Intermediate Format (CIF) — a widely used text-based layout format.
//! CIF coordinates are in centimicrons (0.01 µm) unless scaled by a DS a/b factor.

use crate::geom::*;
use crate::model::*;
use std::collections::HashMap;
use std::fmt::Write;

fn cu(v: f64) -> i64 {
    (v * 100.0).round() as i64
}

pub fn layer_cif_name(l: &Layer) -> String {
    let ok = !l.name.is_empty() && l.name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if ok && !l.name.chars().next().unwrap().is_ascii_digit() {
        l.name.clone()
    } else if l.dt == 0 {
        format!("L{}", l.num)
    } else {
        format!("L{}D{}", l.num, l.dt)
    }
}

pub fn write(lib: &Library) -> String {
    let map = lib.cell_map();
    let mut s = String::new();
    let _ = writeln!(s, "(CIF written by MaskLab; units 0.01 um);");
    for (ci, c) in lib.cells.iter().enumerate() {
        let _ = writeln!(s, "DS {} 1 1;", ci + 1);
        let _ = writeln!(s, "9 {};", c.name);
        let mut keys: Vec<(u16, u16)> = c.shapes.iter().map(|x| (x.layer, x.dt)).collect();
        keys.sort();
        keys.dedup();
        for (ln, ld) in keys {
            let lname = match lib.layer_index(ln, ld) {
                Some(i) => layer_cif_name(&lib.layers[i]),
                None => format!("L{}", ln),
            };
            let _ = writeln!(s, "L {};", lname);
            for sh in c.shapes.iter().filter(|x| x.layer == ln && x.dt == ld) {
                match &sh.g {
                    Geom::Rect { min, max } => {
                        let (x0, x1, y0, y1) = (cu(min.x), cu(max.x), cu(min.y), cu(max.y));
                        if (x0 + x1) % 2 == 0 && (y0 + y1) % 2 == 0 {
                            let _ = writeln!(s, "B {} {} {} {};", x1 - x0, y1 - y0, (x0 + x1) / 2, (y0 + y1) / 2);
                        } else {
                            let _ = writeln!(s, "P {} {} {} {} {} {} {} {};", x0, y0, x1, y0, x1, y1, x0, y1);
                        }
                    }
                    Geom::Path { pts, width } => {
                        let _ = write!(s, "W {}", cu(*width));
                        for q in pts {
                            let _ = write!(s, " {} {}", cu(q.x), cu(q.y));
                        }
                        s.push_str(";\n");
                    }
                    Geom::Text { pos, text, .. } => {
                        let t: String = text.chars().filter(|c| !c.is_whitespace() && *c != ';').collect();
                        let _ = writeln!(s, "94 {} {} {};", t, cu(pos.x), cu(pos.y));
                    }
                    g => {
                        s.push('P');
                        for q in g.outline() {
                            let _ = write!(s, " {} {}", cu(q.x), cu(q.y));
                        }
                        s.push_str(";\n");
                    }
                }
            }
        }
        for r in &c.refs {
            let Some(&ti) = map.get(&r.cell) else { continue };
            for ix in r.instance_xfs() {
                let (o, rot, mir, _mag) = ix.decompose();
                let _ = write!(s, "C {}", ti + 1);
                if mir {
                    s.push_str(" MY");
                }
                if rot != 0.0 {
                    let (sn, cs) = rot.to_radians().sin_cos();
                    let _ = write!(s, " R {} {}", (cs * 10000.0).round() as i64, (sn * 10000.0).round() as i64);
                }
                let _ = writeln!(s, " T {} {};", cu(o.x), cu(o.y));
            }
        }
        let _ = writeln!(s, "DF;");
    }
    for t in lib.top_cells() {
        let _ = writeln!(s, "C {};", t + 1);
    }
    s.push_str("E\n");
    s
}

fn strip_comments(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    let mut depth = 0;
    for ch in t.chars() {
        match ch {
            '(' => depth += 1,
            ')' if depth > 0 => depth -= 1,
            _ if depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out
}

fn nums(s: &str) -> Vec<f64> {
    s.split(|c: char| !(c.is_ascii_digit() || c == '-' || c == '.'))
        .filter(|x| !x.is_empty() && *x != "-")
        .filter_map(|x| x.parse().ok())
        .collect()
}

pub fn read(text: &str) -> Result<Library, String> {
    let clean = strip_comments(text);
    let mut cells: Vec<Cell> = vec![];
    let mut top = Cell::new("TOP");
    let mut cur: Option<(i64, Cell, f64)> = None; // (number, cell, scale µm per unit)
    let mut num_to_name: HashMap<i64, String> = HashMap::new();
    let mut pending_calls: Vec<(usize, i64)> = vec![]; // (cell index or usize::MAX for top, ref index) resolved later
    let mut layer_map: HashMap<String, u16> = HashMap::new();
    let mut layer_names: Vec<(u16, String)> = vec![];
    let mut layer: u16 = 0;
    let mut next_layer: u16 = 1;

    for raw in clean.split(';') {
        let cmd = raw.trim();
        if cmd.is_empty() {
            continue;
        }
        let scale = cur.as_ref().map_or(0.01, |c| c.2);
        let target: &mut Cell = match cur.as_mut() {
            Some((_, c, _)) => c,
            None => &mut top,
        };
        let first = cmd.chars().next().unwrap();
        if cmd.starts_with("DS") {
            let n = nums(&cmd[2..]);
            let num = *n.first().unwrap_or(&0.0) as i64;
            let a = *n.get(1).unwrap_or(&1.0);
            let b = *n.get(2).unwrap_or(&1.0);
            cur = Some((num, Cell::new(&format!("C{}", num)), 0.01 * a / b.max(1e-12)));
            continue;
        }
        if cmd.starts_with("DF") {
            if let Some((num, c, _)) = cur.take() {
                num_to_name.insert(num, c.name.clone());
                cells.push(c);
            }
            continue;
        }
        if cmd.starts_with("DD") {
            continue;
        }
        match first {
            '9' if cmd.starts_with("94") || cmd.starts_with("95") => {
                let rest: Vec<&str> = cmd[2..].split_whitespace().collect();
                if rest.len() >= 3 {
                    let lab = rest[0].to_string();
                    let x: f64 = rest[1].parse().unwrap_or(0.0);
                    let y: f64 = rest[2].parse().unwrap_or(0.0);
                    target.shapes.push(Shape {
                        layer,
                        dt: 0,
                        g: Geom::Text { pos: p(x * scale, y * scale), text: lab, height: 5.0 },
                    });
                }
            }
            '9' => {
                let name = cmd[1..].trim().to_string();
                if !name.is_empty() {
                    target.name = name;
                }
            }
            'L' => {
                let name = cmd[1..].trim().to_string();
                let n = if let Some(&n) = layer_map.get(&name) {
                    n
                } else {
                    let digits: String = name.chars().filter(|c| c.is_ascii_digit()).collect();
                    let guess = if name.trim_start_matches(['L', 'l']).chars().all(|c| c.is_ascii_digit()) {
                        digits.parse::<u16>().ok()
                    } else {
                        None
                    };
                    let n = match guess {
                        Some(g) if !layer_map.values().any(|&v| v == g) => g,
                        _ => {
                            while layer_map.values().any(|&v| v == next_layer) {
                                next_layer += 1;
                            }
                            next_layer
                        }
                    };
                    layer_map.insert(name.clone(), n);
                    layer_names.push((n, name.clone()));
                    n
                };
                layer = n;
            }
            'B' => {
                let n = nums(&cmd[1..]);
                if n.len() >= 4 {
                    let (l, w, cx, cy) = (n[0] * scale, n[1] * scale, n[2] * scale, n[3] * scale);
                    let dir = if n.len() >= 6 { p(n[4], n[5]).norm() } else { p(1.0, 0.0) };
                    let g = if dir.y.abs() < 1e-12 {
                        Geom::Rect { min: p(cx - l / 2.0, cy - w / 2.0), max: p(cx + l / 2.0, cy + w / 2.0) }
                    } else {
                        let ux = dir * (l / 2.0);
                        let uy = dir.perp() * (w / 2.0);
                        let c = p(cx, cy);
                        Geom::Polygon { pts: vec![c - ux - uy, c + ux - uy, c + ux + uy, c - ux + uy] }
                    };
                    target.shapes.push(Shape { layer, dt: 0, g });
                }
            }
            'P' => {
                let n = nums(&cmd[1..]);
                let pts: Vec<P> = n.chunks_exact(2).map(|c| p(c[0] * scale, c[1] * scale)).collect();
                if pts.len() >= 3 {
                    let g = crate::gds::as_rect(&pts).unwrap_or(Geom::Polygon { pts });
                    target.shapes.push(Shape { layer, dt: 0, g });
                }
            }
            'W' => {
                let n = nums(&cmd[1..]);
                if n.len() >= 5 {
                    let w = n[0] * scale;
                    let pts: Vec<P> = n[1..].chunks_exact(2).map(|c| p(c[0] * scale, c[1] * scale)).collect();
                    target.shapes.push(Shape { layer, dt: 0, g: Geom::Path { pts, width: w } });
                }
            }
            'R' => {
                let n = nums(&cmd[1..]);
                if n.len() >= 3 {
                    target.shapes.push(Shape {
                        layer,
                        dt: 0,
                        g: Geom::Circle { c: p(n[1] * scale, n[2] * scale), r: n[0] * scale / 2.0, segs: 64 },
                    });
                }
            }
            'C' => {
                // C n [T x y] [MX] [MY] [R a b] ...
                let body = &cmd[1..];
                let toks: Vec<String> = tokenize_call(body);
                if toks.is_empty() {
                    continue;
                }
                let num: i64 = toks[0].parse().unwrap_or(0);
                let mut xf = Xf::ID;
                let mut k = 1;
                while k < toks.len() {
                    match toks[k].as_str() {
                        "T" if k + 2 < toks.len() => {
                            let x: f64 = toks[k + 1].parse().unwrap_or(0.0);
                            let y: f64 = toks[k + 2].parse().unwrap_or(0.0);
                            xf = Xf::translate(p(x * scale, y * scale)).after(&xf);
                            k += 3;
                        }
                        "MX" => {
                            xf = Xf { a: -1.0, ..Xf::ID }.after(&xf);
                            k += 1;
                        }
                        "MY" => {
                            xf = Xf { e: -1.0, ..Xf::ID }.after(&xf);
                            k += 1;
                        }
                        "R" if k + 2 < toks.len() => {
                            let a: f64 = toks[k + 1].parse().unwrap_or(1.0);
                            let b: f64 = toks[k + 2].parse().unwrap_or(0.0);
                            let ang = b.atan2(a).to_degrees();
                            xf = Xf::placement(p(0.0, 0.0), ang, false, 1.0).after(&xf);
                            k += 3;
                        }
                        _ => k += 1,
                    }
                }
                let (o, rot, mir, mag) = xf.decompose();
                let mut r = CellRef::new(&format!("#{}", num), o);
                r.rot = rot;
                r.mirror = mir;
                r.mag = mag;
                target.refs.push(r);
                let owner = if cur.is_some() { usize::MAX - 1 } else { usize::MAX };
                pending_calls.push((owner, num));
            }
            'E' => break,
            _ => {}
        }
    }
    // Resolve "#n" call names
    let resolve = |c: &mut Cell, map: &HashMap<i64, String>| {
        for r in &mut c.refs {
            if let Some(n) = r.cell.strip_prefix('#') {
                if let Ok(n) = n.parse::<i64>() {
                    if let Some(name) = map.get(&n) {
                        r.cell = name.clone();
                    }
                }
            }
        }
    };
    for c in &mut cells {
        resolve(c, &num_to_name);
    }
    resolve(&mut top, &num_to_name);
    // Unique cell names
    let mut seen: HashMap<String, usize> = HashMap::new();
    for c in &cells {
        *seen.entry(c.name.clone()).or_default() += 1;
    }
    if seen.values().any(|&v| v > 1) {
        return Err("CIF file has duplicate cell names; cannot import".into());
    }
    let mut lib = Library { name: "CIF".into(), cells: vec![], layers: vec![] };
    // A top-level region that only calls cells is redundant: the called cells are top cells.
    let top_only_calls = top.shapes.is_empty();
    if !top_only_calls || cells.is_empty() {
        let mut t = top;
        if cells.iter().any(|c| c.name == t.name) {
            t.name = "TOP_CIF".into();
        }
        lib.add_cell(t);
    }
    for c in cells {
        lib.add_cell(c);
    }
    if lib.cells.is_empty() {
        return Err("No geometry found in CIF file".into());
    }
    lib.ensure_all_layers();
    for (n, name) in layer_names {
        if let Some(i) = lib.layer_index(n, 0) {
            lib.layers[i].name = name;
        }
    }
    lib.layers.sort_by_key(|l| (l.num, l.dt));
    let _ = pending_calls;
    Ok(lib)
}

fn tokenize_call(s: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let flush = |cur: &mut String, out: &mut Vec<String>| {
        if !cur.is_empty() {
            out.push(std::mem::take(cur));
        }
    };
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_ascii_digit() || c == '-' {
            cur.push(c);
        } else if c == 'M' && i + 1 < chars.len() && (chars[i + 1] == 'X' || chars[i + 1] == 'Y') {
            flush(&mut cur, &mut out);
            out.push(format!("M{}", chars[i + 1]));
            i += 1;
        } else if c == 'T' || c == 'R' {
            flush(&mut cur, &mut out);
            out.push(c.to_string());
        } else {
            flush(&mut cur, &mut out);
        }
        i += 1;
    }
    flush(&mut cur, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn roundtrip() {
        let mut lib = Library::new();
        lib.add_cell(Cell::new("SUB"));
        lib.cell_mut(1).shapes.push(Shape { layer: 1, dt: 0, g: Geom::Rect { min: p(0.0, 0.0), max: p(2.0, 4.0) } });
        let mut r = CellRef::new("SUB", p(10.0, 0.0));
        r.rot = 90.0;
        r.mirror = true;
        lib.cell_mut(0).refs.push(r);
        let txt = write(&lib);
        let back = read(&txt).unwrap();
        let top = back.cells.iter().find(|c| c.name == "TOP").unwrap();
        assert_eq!(top.refs[0].cell, "SUB");
        assert!((top.refs[0].rot - 90.0).abs() < 1e-6 && top.refs[0].mirror);
        let sub = back.cells.iter().find(|c| c.name == "SUB").unwrap();
        assert_eq!(sub.shapes[0].g, Geom::Rect { min: p(0.0, 0.0), max: p(2.0, 4.0) });
    }
}
