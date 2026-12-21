//! Layout data model: library -> cells -> shapes & cell references.

use crate::geom::*;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Geom {
    Rect { min: P, max: P },
    Polygon { pts: Vec<P> },
    Path { pts: Vec<P>, width: f64 },
    Circle { c: P, r: f64, segs: u32 },
    Text { pos: P, text: String, height: f64 },
}

impl Geom {
    pub fn outline(&self) -> Vec<P> {
        match self {
            Geom::Rect { min, max } => vec![*min, p(max.x, min.y), *max, p(min.x, max.y)],
            Geom::Polygon { pts } => pts.clone(),
            Geom::Path { pts, width } => path_outline(pts, *width),
            Geom::Circle { c, r, segs } => circle_pts(*c, *r, *segs),
            Geom::Text { pos, text, height } => {
                let w = height * 0.6 * text.chars().count().max(1) as f64;
                vec![*pos, p(pos.x + w, pos.y), p(pos.x + w, pos.y + height), p(pos.x, pos.y + height)]
            }
        }
    }
    pub fn bbox(&self) -> BBox {
        match self {
            Geom::Path { pts, width } => BBox::from_pts(pts).expand(width / 2.0),
            _ => BBox::from_pts(&self.outline()),
        }
    }
    /// Points that can be snapped to.
    pub fn snap_points(&self) -> Vec<P> {
        match self {
            Geom::Rect { min, max } => {
                vec![*min, p(max.x, min.y), *max, p(min.x, max.y), (*min + *max) * 0.5]
            }
            Geom::Polygon { pts } | Geom::Path { pts, .. } => pts.clone(),
            Geom::Circle { c, r, .. } => {
                vec![*c, *c + p(*r, 0.0), *c - p(*r, 0.0), *c + p(0.0, *r), *c - p(0.0, *r)]
            }
            Geom::Text { pos, .. } => vec![*pos],
        }
    }
    pub fn transformed(&self, xf: &Xf) -> Geom {
        let s = xf.det().abs().sqrt();
        match self {
            Geom::Rect { min, max } => {
                let ortho = (xf.b.abs() < 1e-12 && xf.d.abs() < 1e-12) || (xf.a.abs() < 1e-12 && xf.e.abs() < 1e-12);
                if ortho {
                    let b = BBox::from_corners(xf.apply(*min), xf.apply(*max));
                    Geom::Rect { min: b.min, max: b.max }
                } else {
                    Geom::Polygon { pts: self.outline().iter().map(|q| xf.apply(*q)).collect() }
                }
            }
            Geom::Polygon { pts } => Geom::Polygon { pts: pts.iter().map(|q| xf.apply(*q)).collect() },
            Geom::Path { pts, width } => Geom::Path { pts: pts.iter().map(|q| xf.apply(*q)).collect(), width: width * s },
            Geom::Circle { c, r, segs } => Geom::Circle { c: xf.apply(*c), r: r * s, segs: *segs },
            Geom::Text { pos, text, height } => Geom::Text { pos: xf.apply(*pos), text: text.clone(), height: height * s },
        }
    }
    pub fn kind_name(&self) -> &'static str {
        match self {
            Geom::Rect { .. } => "Rectangle",
            Geom::Polygon { .. } => "Polygon",
            Geom::Path { .. } => "Path",
            Geom::Circle { .. } => "Circle",
            Geom::Text { .. } => "Text label",
        }
    }
    pub fn is_convex_kind(&self) -> bool {
        matches!(self, Geom::Rect { .. } | Geom::Circle { .. } | Geom::Text { .. })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    pub layer: u16,
    pub dt: u16,
    pub g: Geom,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CellRef {
    pub cell: String,
    pub origin: P,
    pub rot: f64,
    pub mirror: bool,
    pub mag: f64,
    pub cols: u32,
    pub rows: u32,
    pub col_pitch: P,
    pub row_pitch: P,
}

impl CellRef {
    pub fn new(cell: &str, origin: P) -> Self {
        CellRef {
            cell: cell.to_string(),
            origin,
            rot: 0.0,
            mirror: false,
            mag: 1.0,
            cols: 1,
            rows: 1,
            col_pitch: p(100.0, 0.0),
            row_pitch: p(0.0, 100.0),
        }
    }
    pub fn xf(&self) -> Xf {
        Xf::placement(self.origin, self.rot, self.mirror, self.mag)
    }
    pub fn is_array(&self) -> bool {
        self.cols > 1 || self.rows > 1
    }
    pub fn instance_count(&self) -> u64 {
        self.cols.max(1) as u64 * self.rows.max(1) as u64
    }
    pub fn instance_xfs(&self) -> Vec<Xf> {
        let base = self.xf();
        let mut v = Vec::with_capacity(self.instance_count() as usize);
        for i in 0..self.cols.max(1) {
            for j in 0..self.rows.max(1) {
                let off = self.col_pitch * i as f64 + self.row_pitch * j as f64;
                v.push(Xf::translate(off).after(&base));
            }
        }
        v
    }
    /// Bounding box in parent coordinates given the child cell bbox.
    pub fn bbox(&self, child: &BBox) -> BBox {
        let b = child.transformed(&self.xf());
        let mut out = b;
        let c = self.col_pitch * (self.cols.max(1) - 1) as f64;
        let r = self.row_pitch * (self.rows.max(1) - 1) as f64;
        out.union(&b.translated(c));
        out.union(&b.translated(r));
        out.union(&b.translated(c + r));
        out
    }
    /// Apply an extra transform (in parent coordinates) to this reference.
    pub fn transform(&mut self, xf: &Xf) {
        let n = xf.after(&self.xf());
        let (o, rot, mir, mag) = n.decompose();
        self.origin = o;
        self.rot = rot;
        self.mirror = mir;
        self.mag = mag;
        self.col_pitch = xf.apply_vec(self.col_pitch);
        self.row_pitch = xf.apply_vec(self.row_pitch);
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Cell {
    pub name: String,
    pub shapes: Vec<Shape>,
    pub refs: Vec<CellRef>,
}

impl Cell {
    pub fn new(name: &str) -> Self {
        Cell { name: name.to_string(), shapes: vec![], refs: vec![] }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub num: u16,
    pub dt: u16,
    pub name: String,
    pub color: [u8; 3],
    pub visible: bool,
    pub locked: bool,
}

pub const PALETTE: [[u8; 3]; 14] = [
    [66, 135, 245],
    [235, 87, 87],
    [80, 200, 120],
    [242, 201, 76],
    [187, 107, 217],
    [45, 200, 210],
    [255, 140, 60],
    [230, 110, 180],
    [150, 200, 60],
    [120, 140, 255],
    [200, 160, 110],
    [255, 255, 255],
    [100, 220, 170],
    [220, 80, 140],
];

impl Layer {
    pub fn new(num: u16, dt: u16, name: &str) -> Self {
        let color = PALETTE[(num as usize + dt as usize * 5) % PALETTE.len()];
        Layer { num, dt, name: name.to_string(), color, visible: true, locked: false }
    }
    pub fn label(&self) -> String {
        if self.dt == 0 {
            format!("{} {}", self.num, self.name)
        } else {
            format!("{}/{} {}", self.num, self.dt, self.name)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Library {
    pub name: String,
    /// Cells are shared (copy-on-write) so undo snapshots are cheap.
    pub cells: Vec<Arc<Cell>>,
    pub layers: Vec<Layer>,
}

impl Library {
    pub fn new() -> Self {
        Library {
            name: "LIB".into(),
            cells: vec![Arc::new(Cell::new("TOP"))],
            layers: vec![
                Layer::new(1, 0, "EBL fine"),
                Layer::new(2, 0, "EBL coarse"),
                Layer::new(3, 0, "Markers"),
                Layer::new(4, 0, "Optical litho"),
            ],
        }
    }
    pub fn cell_mut(&mut self, i: usize) -> &mut Cell {
        Arc::make_mut(&mut self.cells[i])
    }
    pub fn add_cell(&mut self, c: Cell) -> usize {
        self.cells.push(Arc::new(c));
        self.cells.len() - 1
    }
    pub fn cell_map(&self) -> HashMap<String, usize> {
        self.cells.iter().enumerate().map(|(i, c)| (c.name.clone(), i)).collect()
    }
    pub fn cell_index(&self, name: &str) -> Option<usize> {
        self.cells.iter().position(|c| c.name == name)
    }
    pub fn layer_index(&self, num: u16, dt: u16) -> Option<usize> {
        self.layers.iter().position(|l| l.num == num && l.dt == dt)
    }
    pub fn ensure_layer(&mut self, num: u16, dt: u16) -> usize {
        if let Some(i) = self.layer_index(num, dt) {
            return i;
        }
        self.layers.push(Layer::new(num, dt, &format!("L{}", num)));
        self.layers.len() - 1
    }
    pub fn ensure_all_layers(&mut self) {
        let mut keys = vec![];
        for c in &self.cells {
            for s in &c.shapes {
                keys.push((s.layer, s.dt));
            }
        }
        keys.sort();
        keys.dedup();
        for (n, d) in keys {
            self.ensure_layer(n, d);
        }
    }
    pub fn unique_cell_name(&self, base: &str) -> String {
        if self.cell_index(base).is_none() {
            return base.to_string();
        }
        for i in 1.. {
            let n = format!("{}_{}", base, i);
            if self.cell_index(&n).is_none() {
                return n;
            }
        }
        unreachable!()
    }
    /// Does cell `parent` (recursively) reference a cell called `target`?
    pub fn references(&self, parent: usize, target: &str) -> bool {
        let map = self.cell_map();
        let mut stack = vec![parent];
        let mut seen = vec![false; self.cells.len()];
        while let Some(c) = stack.pop() {
            if seen[c] {
                continue;
            }
            seen[c] = true;
            for r in &self.cells[c].refs {
                if r.cell == target {
                    return true;
                }
                if let Some(&i) = map.get(&r.cell) {
                    stack.push(i);
                }
            }
        }
        false
    }
    /// Can we place cell `child` inside cell `parent` without making a cycle?
    pub fn can_place(&self, parent: usize, child: &str) -> bool {
        let pname = &self.cells[parent].name;
        if pname == child {
            return false;
        }
        match self.cell_index(child) {
            Some(ci) => !self.references(ci, pname),
            None => false,
        }
    }
    pub fn cell_bboxes(&self) -> Vec<BBox> {
        let map = self.cell_map();
        let n = self.cells.len();
        let mut memo: Vec<Option<BBox>> = vec![None; n];
        let mut visiting = vec![false; n];
        fn go(
            lib: &Library,
            i: usize,
            map: &HashMap<String, usize>,
            memo: &mut Vec<Option<BBox>>,
            visiting: &mut Vec<bool>,
        ) -> BBox {
            if let Some(b) = memo[i] {
                return b;
            }
            if visiting[i] {
                return BBox::empty();
            }
            visiting[i] = true;
            let mut b = BBox::empty();
            for s in &lib.cells[i].shapes {
                b.union(&s.g.bbox());
            }
            for r in &lib.cells[i].refs {
                if let Some(&ci) = map.get(&r.cell) {
                    let cb = go(lib, ci, map, memo, visiting);
                    if !cb.is_empty() {
                        b.union(&r.bbox(&cb));
                    }
                }
            }
            visiting[i] = false;
            memo[i] = Some(b);
            b
        }
        (0..n).map(|i| go(self, i, &map, &mut memo, &mut visiting)).collect()
    }
    pub fn top_cells(&self) -> Vec<usize> {
        let mut referenced = vec![false; self.cells.len()];
        let map = self.cell_map();
        for c in &self.cells {
            for r in &c.refs {
                if let Some(&i) = map.get(&r.cell) {
                    referenced[i] = true;
                }
            }
        }
        (0..self.cells.len()).filter(|&i| !referenced[i]).collect()
    }
    /// Flatten all geometry of a cell (recursively) into shapes, transformed by `xf`.
    pub fn flatten_into(&self, cell: usize, xf: &Xf, depth: u32, out: &mut Vec<Shape>) {
        if depth > 64 {
            return;
        }
        let map = self.cell_map();
        for s in &self.cells[cell].shapes {
            out.push(Shape { layer: s.layer, dt: s.dt, g: s.g.transformed(xf) });
        }
        for r in &self.cells[cell].refs {
            if let Some(&ci) = map.get(&r.cell) {
                for ix in r.instance_xfs() {
                    self.flatten_into(ci, &xf.after(&ix), depth + 1, out);
                }
            }
        }
    }
    pub fn rename_cell(&mut self, idx: usize, new_name: &str) {
        let old = self.cells[idx].name.clone();
        for c in &mut self.cells {
            if c.refs.iter().any(|r| r.cell == old) {
                for r in &mut Arc::make_mut(c).refs {
                    if r.cell == old {
                        r.cell = new_name.to_string();
                    }
                }
            }
        }
        self.cell_mut(idx).name = new_name.to_string();
    }
}
