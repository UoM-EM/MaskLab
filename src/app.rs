//! The MaskLab editor UI.

use crate::geom::*;
use crate::model::*;
use crate::{cif, font, gds};
use eframe::egui::{
    self, Align2, Color32, FontId, Key, KeyboardShortcut, Mesh, Modifiers, PointerButton, Pos2, Rect, Sense, Stroke, Vec2,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

mod tools;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tool {
    Select,
    Rect,
    Polygon,
    Path,
    Circle,
    Text,
    Measure,
    Place,
    Pan,
    MoveImage,
    Move,
    Trace,
    Generate,
}

impl Tool {
    fn label(self) -> &'static str {
        match self {
            Tool::Select => "Select (V)",
            Tool::Rect => "Rectangle (R)",
            Tool::Polygon => "Polygon (P)",
            Tool::Path => "Path (W)",
            Tool::Circle => "Circle (C)",
            Tool::Text => "Text (T)",
            Tool::Measure => "Ruler (M)",
            Tool::Place => "Place cell",
            Tool::Pan => "Pan (H)",
            Tool::MoveImage => "Move image",
            Tool::Move => "Move (G)",
            Tool::Trace => "Trace image (K)",
            Tool::Generate => "Place pattern",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
enum Sel {
    Shape(usize),
    Ref(usize),
}

#[derive(Clone)]
enum Item {
    Shape(Shape),
    Ref(CellRef),
}

enum Drag {
    None,
    Box { start: P },
    Move { start: P, orig: Vec<(Sel, Item)> },
    Rect { start: P },
    Circle { c: P },
    Measure,
    MoveImage { start: P, idx: usize, orig: Xf },
}

struct BgImage {
    path: PathBuf,
    name: String,
    tex: Option<egui::TextureHandle>,
    w: f64,
    h: f64,
    xf: Xf, // image pixel (u right, v down) -> design µm
    opacity: f32,
    visible: bool,
    locked: bool,
    on_top: bool,
    trace: Option<crate::trace::TraceImage>,
}

#[derive(Serialize, Deserialize)]
struct ImageMeta {
    path: PathBuf,
    /// Path relative to the project file's folder (so moved folders still work).
    #[serde(default)]
    rel_path: Option<PathBuf>,
    xf: Xf,
    w: f64,
    h: f64,
    opacity: f32,
    visible: bool,
    locked: bool,
    on_top: bool,
}

#[derive(Serialize, Deserialize)]
struct Project {
    format: String,
    version: u32,
    lib: Library,
    images: Vec<ImageMeta>,
    grid: f64,
}

struct Align {
    img: usize,
    pairs: Vec<(P, P)>,
    pending: Option<P>,
    affine: bool,
    mirrored: bool,
    result: Option<String>,
}

#[derive(Clone, Copy)]
struct View {
    rect: Rect,
    center: P,
    scale: f64, // screen points per µm
}

impl View {
    fn to_screen(&self, q: P) -> Pos2 {
        let c = self.rect.center();
        Pos2::new(
            (c.x as f64 + (q.x - self.center.x) * self.scale) as f32,
            (c.y as f64 - (q.y - self.center.y) * self.scale) as f32,
        )
    }
    fn to_world(&self, s: Pos2) -> P {
        let c = self.rect.center();
        p(self.center.x + (s.x - c.x) as f64 / self.scale, self.center.y - (s.y - c.y) as f64 / self.scale)
    }
    fn world_box(&self) -> BBox {
        BBox::from_corners(self.to_world(self.rect.min), self.to_world(self.rect.max))
    }
}

#[derive(Default)]
struct ArrayDlg {
    open: bool,
    cols: u32,
    rows: u32,
    dx: f64,
    dy: f64,
}

pub struct App {
    lib: Library,
    cur: usize,
    cell_stack: Vec<usize>,
    center: P,
    scale: f64,
    tool: Tool,
    sel: Vec<Sel>,
    active_layer: usize,
    grid: f64,
    snap_grid: bool,
    snap_vertex: bool,
    show_grid: bool,
    draft: Vec<P>,
    drag: Drag,
    measure: Option<(P, P)>,
    undo: Vec<(Library, usize)>,
    redo: Vec<(Library, usize)>,
    undo_armed: bool,
    clipboard: Vec<Item>,
    images: Vec<BgImage>,
    sel_image: Option<usize>,
    align: Option<Align>,
    path_width: f64,
    circle_segs: u32,
    text_height: f64,
    text_str: String,
    text_as_polygons: bool,
    place_cell: Option<String>,
    cursor: P,
    status: String,
    file_path: Option<PathBuf>,
    dirty: bool,
    scroll_zooms: bool,
    last_title: String,
    array_dlg: ArrayDlg,
    move_dx: f64,
    move_dy: f64,
    show_help: bool,
    show_close_dialog: bool,
    allow_close: bool,
    new_cell_name: String,
    rename_buf: String,
    fit_pending: bool,
    x: tools::Extra,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut app = App {
            lib: Library::new(),
            cur: 0,
            cell_stack: vec![],
            center: p(0.0, 0.0),
            scale: 4.0,
            tool: Tool::Select,
            sel: vec![],
            active_layer: 0,
            grid: 1.0,
            snap_grid: true,
            snap_vertex: true,
            show_grid: true,
            draft: vec![],
            drag: Drag::None,
            measure: None,
            undo: vec![],
            redo: vec![],
            undo_armed: false,
            clipboard: vec![],
            images: vec![],
            sel_image: None,
            align: None,
            path_width: 1.0,
            circle_segs: 64,
            text_height: 10.0,
            text_str: "A1".into(),
            text_as_polygons: true,
            place_cell: None,
            cursor: p(0.0, 0.0),
            status: "Ready. Drag files (GDS, CIF, images) onto the window to open them.".into(),
            file_path: None,
            dirty: false,
            scroll_zooms: false,
            last_title: String::new(),
            array_dlg: ArrayDlg { open: false, cols: 3, rows: 3, dx: 10.0, dy: 10.0 },
            move_dx: 0.0,
            move_dy: 0.0,
            show_help: false,
            show_close_dialog: false,
            allow_close: false,
            new_cell_name: "CELL".into(),
            rename_buf: "TOP".into(),
            fit_pending: false,
            x: tools::Extra::new(),
        };
        apply_theme(&cc.egui_ctx, &app.x.settings.theme);
        {
            let st = app.x.settings.clone();
            app.grid = st.grid;
            app.snap_grid = st.snap_grid;
            app.snap_vertex = st.snap_vertex;
            app.show_grid = st.show_grid;
            app.scroll_zooms = st.scroll_zooms;
        }
        // Files passed on the command line, e.g. `masklab design.gds sample.png`.
        for a in std::env::args().skip(1) {
            let path = PathBuf::from(a);
            if path.exists() {
                app.open_path(&cc.egui_ctx, &path);
            }
        }
        app.undo.clear();
        app.dirty = false;
        app
    }

    // ------------------------------------------------------------------ edits

    fn push_undo(&mut self) {
        self.x.rev += 1;
        self.undo.push((self.lib.clone(), self.cur));
        if self.undo.len() > 200 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.dirty = true;
    }
    fn arm_undo(&mut self) {
        if !self.undo_armed {
            self.push_undo();
            self.undo_armed = true;
        }
    }
    fn do_undo(&mut self) {
        if let Some((lib, cur)) = self.undo.pop() {
            self.redo.push((std::mem::replace(&mut self.lib, lib), self.cur));
            self.cur = cur.min(self.lib.cells.len() - 1);
            self.after_lib_change();
            self.status = "Undo".into();
        }
    }
    fn do_redo(&mut self) {
        if let Some((lib, cur)) = self.redo.pop() {
            self.undo.push((std::mem::replace(&mut self.lib, lib), self.cur));
            self.cur = cur.min(self.lib.cells.len() - 1);
            self.after_lib_change();
            self.status = "Redo".into();
        }
    }
    fn after_lib_change(&mut self) {
        self.sel.clear();
        self.draft.clear();
        self.dirty = true;
        if self.active_layer >= self.lib.layers.len() {
            self.active_layer = 0;
        }
        if self.lib.layers.is_empty() {
            self.lib.layers.push(Layer::new(1, 0, "Layer 1"));
        }
        self.cur = self.cur.min(self.lib.cells.len().saturating_sub(1));
        self.rename_buf = self.lib.cells[self.cur].name.clone();
    }

    fn cell(&self) -> &Cell {
        &self.lib.cells[self.cur]
    }
    fn cell_mut(&mut self) -> &mut Cell {
        self.lib.cell_mut(self.cur)
    }
    fn active_key(&self) -> (u16, u16) {
        let l = &self.lib.layers[self.active_layer.min(self.lib.layers.len() - 1)];
        (l.num, l.dt)
    }
    fn add_shape(&mut self, g: Geom) {
        self.push_undo();
        let (layer, dt) = self.active_key();
        self.cell_mut().shapes.push(Shape { layer, dt, g });
        let i = self.cell().shapes.len() - 1;
        self.sel = vec![Sel::Shape(i)];
    }
    fn layer_state(&self, num: u16, dt: u16) -> (bool, bool) {
        match self.lib.layer_index(num, dt) {
            Some(i) => (self.lib.layers[i].visible, self.lib.layers[i].locked),
            None => (true, false),
        }
    }
    fn get_item(&self, s: Sel) -> Option<Item> {
        match s {
            Sel::Shape(i) => self.cell().shapes.get(i).cloned().map(Item::Shape),
            Sel::Ref(i) => self.cell().refs.get(i).cloned().map(Item::Ref),
        }
    }
    fn set_item(&mut self, s: Sel, it: Item) {
        match (s, it) {
            (Sel::Shape(i), Item::Shape(x)) => {
                if let Some(t) = self.cell_mut().shapes.get_mut(i) {
                    *t = x;
                }
            }
            (Sel::Ref(i), Item::Ref(x)) => {
                if let Some(t) = self.cell_mut().refs.get_mut(i) {
                    *t = x;
                }
            }
            _ => {}
        }
    }
    fn item_bbox(&self, it: &Item, bbs: &[BBox], map: &HashMap<String, usize>) -> BBox {
        match it {
            Item::Shape(s) => s.g.bbox(),
            Item::Ref(r) => map.get(&r.cell).map_or(BBox::empty(), |&ci| r.bbox(&bbs[ci])),
        }
    }
    fn sel_bbox(&self) -> BBox {
        let bbs = self.lib.cell_bboxes();
        let map = self.lib.cell_map();
        let mut b = BBox::empty();
        for s in &self.sel {
            if let Some(it) = self.get_item(*s) {
                b.union(&self.item_bbox(&it, &bbs, &map));
            }
        }
        b
    }
    fn transform_item(it: &mut Item, xf: &Xf) {
        match it {
            Item::Shape(s) => s.g = s.g.transformed(xf),
            Item::Ref(r) => r.transform(xf),
        }
    }
    fn transform_selection(&mut self, xf: Xf) {
        if self.sel.is_empty() {
            return;
        }
        self.push_undo();
        for s in self.sel.clone() {
            if let Some(mut it) = self.get_item(s) {
                Self::transform_item(&mut it, &xf);
                self.set_item(s, it);
            }
        }
    }
    fn sel_pivot(&self) -> P {
        let c = self.sel_bbox().center();
        self.snap_to_grid(c)
    }
    fn delete_selection(&mut self) {
        if self.sel.is_empty() {
            return;
        }
        self.push_undo();
        let mut shapes: Vec<usize> = self.sel.iter().filter_map(|s| if let Sel::Shape(i) = s { Some(*i) } else { None }).collect();
        let mut refs: Vec<usize> = self.sel.iter().filter_map(|s| if let Sel::Ref(i) = s { Some(*i) } else { None }).collect();
        shapes.sort_unstable_by(|a, b| b.cmp(a));
        refs.sort_unstable_by(|a, b| b.cmp(a));
        shapes.dedup();
        refs.dedup();
        for i in shapes {
            if i < self.cell().shapes.len() {
                self.cell_mut().shapes.remove(i);
            }
        }
        for i in refs {
            if i < self.cell().refs.len() {
                self.cell_mut().refs.remove(i);
            }
        }
        self.status = format!("Deleted {} item(s)", self.sel.len());
        self.sel.clear();
    }
    fn copy_selection(&mut self) {
        self.clipboard = self.sel.iter().filter_map(|s| self.get_item(*s)).collect();
        self.status = format!("Copied {} item(s)", self.clipboard.len());
    }
    fn paste_items(&mut self, items: Vec<Item>, offset: P) {
        if items.is_empty() {
            return;
        }
        self.push_undo();
        self.sel.clear();
        let xf = Xf::translate(offset);
        let mut skipped = 0;
        for mut it in items {
            Self::transform_item(&mut it, &xf);
            match it {
                Item::Shape(s) => {
                    self.lib.ensure_layer(s.layer, s.dt);
                    self.cell_mut().shapes.push(s);
                    self.sel.push(Sel::Shape(self.cell().shapes.len() - 1));
                }
                Item::Ref(r) => {
                    if self.lib.can_place(self.cur, &r.cell) {
                        self.cell_mut().refs.push(r);
                        self.sel.push(Sel::Ref(self.cell().refs.len() - 1));
                    } else {
                        skipped += 1;
                    }
                }
            }
        }
        self.status = if skipped > 0 {
            format!("Pasted; skipped {} reference(s) that would create a cycle", skipped)
        } else {
            format!("Pasted {} item(s)", self.sel.len())
        };
    }
    fn duplicate_selection(&mut self) {
        let items: Vec<Item> = self.sel.iter().filter_map(|s| self.get_item(*s)).collect();
        let off = self.grid * 10.0;
        self.paste_items(items, p(off, -off));
    }
    fn select_all(&mut self) {
        let mut v = vec![];
        for (i, s) in self.cell().shapes.iter().enumerate() {
            let (vis, lock) = self.layer_state(s.layer, s.dt);
            if vis && !lock {
                v.push(Sel::Shape(i));
            }
        }
        for i in 0..self.cell().refs.len() {
            v.push(Sel::Ref(i));
        }
        self.sel = v;
    }
    fn array_selection(&mut self, cols: u32, rows: u32, dx: f64, dy: f64) {
        let items: Vec<Item> = self.sel.iter().filter_map(|s| self.get_item(*s)).collect();
        if items.is_empty() {
            return;
        }
        // A single reference becomes a true GDS array (compact); anything else is copied.
        if let [Sel::Ref(i)] = self.sel.as_slice() {
            let i = *i;
            self.push_undo();
            let r = &mut self.cell_mut().refs[i];
            r.cols = cols.max(1);
            r.rows = rows.max(1);
            r.col_pitch = p(dx, 0.0);
            r.row_pitch = p(0.0, dy);
            self.status = format!("Reference is now a {}x{} array", cols, rows);
            return;
        }
        self.push_undo();
        let mut new_sel = self.sel.clone();
        for i in 0..cols.max(1) {
            for j in 0..rows.max(1) {
                if i == 0 && j == 0 {
                    continue;
                }
                let xf = Xf::translate(p(dx * i as f64, dy * j as f64));
                for it in &items {
                    let mut it = it.clone();
                    Self::transform_item(&mut it, &xf);
                    match it {
                        Item::Shape(s) => {
                            self.cell_mut().shapes.push(s);
                            new_sel.push(Sel::Shape(self.cell().shapes.len() - 1));
                        }
                        Item::Ref(r) => {
                            self.cell_mut().refs.push(r);
                            new_sel.push(Sel::Ref(self.cell().refs.len() - 1));
                        }
                    }
                }
            }
        }
        self.sel = new_sel;
        self.status = format!("Created {}x{} array (copies). Tip: group into a cell first for a compact GDS array.", cols, rows);
    }
    fn group_selection(&mut self) {
        if self.sel.is_empty() {
            return;
        }
        let bb = self.sel_bbox();
        let anchor = self.snap_to_grid(bb.min);
        let items: Vec<Item> = self.sel.iter().filter_map(|s| self.get_item(*s)).collect();
        let name = self.lib.unique_cell_name("GROUP");
        let mut cell = Cell::new(&name);
        let xf = Xf::translate(-anchor);
        for mut it in items {
            Self::transform_item(&mut it, &xf);
            match it {
                Item::Shape(s) => cell.shapes.push(s),
                Item::Ref(r) => cell.refs.push(r),
            }
        }
        // delete_selection pushes undo
        self.delete_selection();
        self.lib.add_cell(cell);
        self.cell_mut().refs.push(CellRef::new(&name, anchor));
        self.sel = vec![Sel::Ref(self.cell().refs.len() - 1)];
        self.status = format!("Grouped into new cell '{}'", name);
    }
    fn explode_selection(&mut self) {
        let refs: Vec<usize> = self.sel.iter().filter_map(|s| if let Sel::Ref(i) = s { Some(*i) } else { None }).collect();
        if refs.is_empty() {
            return;
        }
        self.push_undo();
        let map = self.lib.cell_map();
        let mut new_shapes = vec![];
        for &i in &refs {
            let r = self.cell().refs[i].clone();
            if let Some(&ci) = map.get(&r.cell) {
                for ix in r.instance_xfs() {
                    self.lib.flatten_into(ci, &ix, 0, &mut new_shapes);
                }
            }
        }
        let mut sorted = refs.clone();
        sorted.sort_unstable_by(|a, b| b.cmp(a));
        for i in sorted {
            self.cell_mut().refs.remove(i);
        }
        let start = self.cell().shapes.len();
        let n = new_shapes.len();
        self.cell_mut().shapes.extend(new_shapes);
        self.sel = (start..start + n).map(Sel::Shape).collect();
        self.status = format!("Flattened into {} shapes", n);
    }

    fn open_cell(&mut self, idx: usize, push: bool) {
        if idx == self.cur || idx >= self.lib.cells.len() {
            return;
        }
        if push {
            self.cell_stack.push(self.cur);
        }
        self.cur = idx;
        self.sel.clear();
        self.draft.clear();
        self.rename_buf = self.lib.cells[idx].name.clone();
        self.fit_pending = true;
    }

    // --------------------------------------------------------------- snapping

    fn snap_to_grid(&self, q: P) -> P {
        if self.snap_grid && self.grid > 0.0 {
            p((q.x / self.grid).round() * self.grid, (q.y / self.grid).round() * self.grid)
        } else {
            q
        }
    }
    fn snap(&self, q: P, view: &View, modifiers: Modifiers) -> P {
        if modifiers.alt {
            return q; // hold Option/Alt to disable snapping
        }
        if self.snap_vertex {
            let tol = 8.0 / view.scale;
            let mut best: Option<(f64, P)> = None;
            let mut consider = |c: P| {
                let d = (c - q).len();
                if d < tol && best.map_or(true, |b| d < b.0) {
                    best = Some((d, c));
                }
            };
            for s in &self.cell().shapes {
                for c in s.g.snap_points() {
                    consider(c);
                }
            }
            for r in &self.cell().refs {
                consider(r.origin);
            }
            for d in &self.draft {
                consider(*d);
            }
            if let Some((_, c)) = best {
                return c;
            }
        }
        self.snap_to_grid(q)
    }
    fn snap_delta(&self, d: P, modifiers: Modifiers) -> P {
        if modifiers.alt { d } else { self.snap_to_grid(d) }
    }

    // ------------------------------------------------------------- hit tests

    fn hit_test(&self, w: P, view: &View, bbs: &[BBox], map: &HashMap<String, usize>) -> Option<Sel> {
        let tol = 4.0 / view.scale;
        let cell = self.cell();
        for (i, s) in cell.shapes.iter().enumerate().rev() {
            let (vis, lock) = self.layer_state(s.layer, s.dt);
            if !vis || lock {
                continue;
            }
            let hit = match &s.g {
                Geom::Path { pts, width } => pts.windows(2).any(|sg| seg_dist(w, sg[0], sg[1]) <= width / 2.0 + tol),
                Geom::Text { .. } => s.g.bbox().expand(tol).contains(w),
                g => {
                    let o = g.outline();
                    point_in_poly(w, &o) || (0..o.len()).any(|k| seg_dist(w, o[k], o[(k + 1) % o.len()]) <= tol)
                }
            };
            if hit {
                return Some(Sel::Shape(i));
            }
        }
        for (i, r) in cell.refs.iter().enumerate().rev() {
            if let Some(&ci) = map.get(&r.cell) {
                if r.bbox(&bbs[ci]).expand(tol).contains(w) {
                    return Some(Sel::Ref(i));
                }
            }
        }
        None
    }

    // ------------------------------------------------------------ file I/O

    fn new_doc(&mut self) {
        self.push_undo();
        self.lib = Library::new();
        self.cur = 0;
        self.cell_stack.clear();
        self.file_path = None;
        self.after_lib_change();
        self.dirty = false;
        self.center = p(0.0, 0.0);
        self.scale = 4.0;
    }
    fn load_library(&mut self, lib: Library, what: &str) {
        self.push_undo();
        self.lib = lib;
        let tops = self.lib.top_cells();
        self.cur = *tops.first().unwrap_or(&0);
        self.cell_stack.clear();
        self.after_lib_change();
        self.fit_pending = true;
        let n: usize = self.lib.cells.iter().map(|c| c.shapes.len()).sum();
        self.status = format!("Opened {}: {} cells, {} shapes, {} layers", what, self.lib.cells.len(), n, self.lib.layers.len());
    }
    fn open_path(&mut self, ctx: &egui::Context, path: &Path) {
        let mut ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let lower = path.to_string_lossy().to_lowercase();
        if ext == "gz" && (lower.ends_with(".gds.gz") || lower.ends_with(".gds2.gz") || lower.ends_with(".gdsii.gz")) {
            ext = "gds".into();
        }
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let res: Result<(), String> = match ext.as_str() {
            "gds" | "gds2" | "gdsii" | "gdz" => std::fs::read(path)
                .map_err(|e| e.to_string())
                .and_then(|b| gds::read_any(&b))
                .map(|lib| {
                    self.load_library(lib, &name);
                    self.file_path = None;
                }),
            "cif" => std::fs::read_to_string(path)
                .map_err(|e| e.to_string())
                .and_then(|t| cif::read(&t))
                .map(|lib| {
                    self.load_library(lib, &name);
                    self.file_path = None;
                }),
            "masklab" | "json" => self.load_project(ctx, path),
            "dxf" => {
                self.import_dxf(path, None);
                Ok(())
            }
            "oas" | "oasis" => std::fs::read(path)
                .map_err(|e| e.to_string())
                .and_then(|b| crate::oasis::read(&b))
                .map(|(lib, note)| {
                    self.load_library(lib, &name);
                    self.status = format!("{} — {}", self.status, note);
                    self.file_path = None;
                }),
            "png" | "jpg" | "jpeg" | "tif" | "tiff" | "bmp" => self.add_image(ctx, path),
            _ => Err(format!("Unsupported file type: .{}", ext)),
        };
        match res {
            Err(e) => self.status = format!("Error opening {}: {}", name, e),
            Ok(()) => {
                if matches!(ext.as_str(), "gds" | "gds2" | "gdsii" | "cif" | "masklab" | "dxf" | "oas" | "oasis") {
                    self.x.settings.add_recent(path);
                }
            }
        }
    }
    fn load_project(&mut self, ctx: &egui::Context, path: &Path) -> Result<(), String> {
        let txt = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let proj: Project = serde_json::from_str(&txt).map_err(|e| format!("Not a MaskLab project: {}", e))?;
        self.load_library(proj.lib, &path.display().to_string());
        self.grid = proj.grid;
        self.images.clear();
        self.sel_image = None;
        self.align = None;
        let (mut missing, mut moved) = (0, 0);
        let mut notes: Vec<String> = vec![];
        for m in proj.images {
            let mut img = BgImage {
                name: m.path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
                path: m.path.clone(),
                tex: None,
                w: m.w,
                h: m.h,
                xf: m.xf,
                opacity: m.opacity,
                visible: m.visible,
                locked: m.locked,
                on_top: m.on_top,
                trace: None,
            };
            // Where to look: the saved location, then relative to the project
            // file, then next to the project file under the same name.
            let base = path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
            let mut candidates = vec![m.path.clone()];
            if let Some(r) = &m.rel_path {
                candidates.push(base.join(r));
            }
            if let Some(n) = m.path.file_name() {
                candidates.push(base.join(n));
            }
            let found = candidates.into_iter().find(|c| c.is_file());
            match found {
                Some(fp) => match attach_image_file(ctx, &mut img, &fp) {
                    Ok(note) => {
                        if fp != m.path {
                            moved += 1;
                        }
                        if let Some(n) = note {
                            notes.push(n);
                        }
                    }
                    Err(_) => missing += 1,
                },
                None => missing += 1,
            }
            self.images.push(img);
        }
        self.file_path = Some(path.to_path_buf());
        self.dirty = false;
        let mut msg = vec![];
        if moved > 0 {
            msg.push(format!("{} image(s) found in their new location relative to the project", moved));
        }
        if missing > 0 {
            msg.push(format!(
                "{} background image(s) could not be found — select it under Background images and use 'Relink image…'; the alignment is kept",
                missing
            ));
        }
        msg.extend(notes);
        if !msg.is_empty() {
            self.status = format!("Project opened. {}", msg.join(". "));
        }
        Ok(())
    }
    fn project_json(&self) -> Result<String, String> {
        self.project_json_for(None)
    }
    /// `project` = where the project file will be written (for relative image paths).
    fn project_json_for(&self, project: Option<&Path>) -> Result<String, String> {
        let base = project.and_then(|p| p.parent());
        let proj = Project {
            format: "MaskLab project".into(),
            version: 1,
            lib: self.lib.clone(),
            images: self
                .images
                .iter()
                .map(|i| ImageMeta {
                    path: i.path.clone(),
                    rel_path: base.and_then(|b| relative_path(b, &i.path)),
                    xf: i.xf,
                    w: i.w,
                    h: i.h,
                    opacity: i.opacity,
                    visible: i.visible,
                    locked: i.locked,
                    on_top: i.on_top,
                })
                .collect(),
            grid: self.grid,
        };
        serde_json::to_string_pretty(&proj).map_err(|e| e.to_string())
    }
    fn save_project(&mut self, path: &Path) -> Result<(), String> {
        let txt = self.project_json_for(Some(path))?;
        crate::settings::write_atomic(path, txt.as_bytes(), true).map_err(|e| e.to_string())?;
        self.x.settings.add_recent(path);
        self.file_path = Some(path.to_path_buf());
        self.dirty = false;
        self.status = format!("Saved {}", path.display());
        Ok(())
    }
    fn save(&mut self, save_as: bool) -> bool {
        let path = match (&self.file_path, save_as) {
            (Some(p), false) => Some(p.clone()),
            _ => rfd::FileDialog::new()
                .add_filter("MaskLab project", &["masklab"])
                .set_file_name("design.masklab")
                .save_file(),
        };
        if let Some(path) = path {
            if let Err(e) = self.save_project(&path) {
                self.status = format!("Save failed: {}", e);
                return false;
            }
            return true;
        }
        false
    }
    fn export_gds(&mut self) {
        self.x.export_open = true;
    }
    fn add_image(&mut self, ctx: &egui::Context, path: &Path) -> Result<(), String> {
        let (tex, w, h, tr) = load_texture(ctx, path)?;
        // Initial placement: fit the image to the current view.
        let span = 600.0 / self.scale;
        let s = span / w.max(h);
        let c = self.center;
        let xf = image_xf_from_params(s, 0.0, false, c, w, h);
        self.images.push(BgImage {
            name: path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
            path: path.to_path_buf(),
            tex: Some(tex),
            w,
            h,
            xf,
            opacity: 0.8,
            visible: true,
            locked: false,
            on_top: false,
            trace: Some(tr),
        });
        self.sel_image = Some(self.images.len() - 1);
        self.dirty = true;
        self.status = format!("Added image {} ({}x{} px). Use 'Align with points' to register it.", path.display(), w, h);
        Ok(())
    }

    fn fit_view(&mut self, rect: Rect) {
        let bbs = self.lib.cell_bboxes();
        let mut b = bbs[self.cur];
        for img in &self.images {
            if img.visible {
                b.union(&BBox::from_pts(&image_corners(img)));
            }
        }
        if b.is_empty() {
            self.center = p(0.0, 0.0);
            self.scale = 4.0;
            return;
        }
        self.center = b.center();
        let sx = rect.width() as f64 / b.w().max(1e-6);
        let sy = rect.height() as f64 / b.h().max(1e-6);
        self.scale = (sx.min(sy) * 0.9).clamp(1e-6, 1e7);
    }

    // ------------------------------------------------------------ shortcuts

    fn shortcuts(&mut self, ctx: &egui::Context) {
        // Track whether an editing gesture is in progress (for undo grouping).
        let (any_down, focused) = (ctx.input(|i| i.pointer.any_down()), ctx.memory(|m| m.focused().is_some()));
        if !any_down && !focused {
            self.undo_armed = false;
        }
        let cmd = |k: Key| KeyboardShortcut::new(Modifiers::COMMAND, k);
        let cmd_shift = |k: Key| KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, k);
        if ctx.input_mut(|i| i.consume_shortcut(&cmd_shift(Key::S))) {
            self.save(true);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&cmd(Key::S))) {
            self.save(false);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&cmd(Key::O))) {
            self.menu_open(ctx);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&cmd(Key::E))) {
            self.export_gds();
        }
        if ctx.wants_keyboard_input() {
            return;
        }
        if ctx.input_mut(|i| i.consume_shortcut(&cmd_shift(Key::Z))) {
            self.do_redo();
        }
        if ctx.input_mut(|i| i.consume_shortcut(&cmd(Key::Z))) {
            self.do_undo();
        }
        if ctx.input_mut(|i| i.consume_shortcut(&cmd(Key::Y))) {
            self.do_redo();
        }
        if ctx.input_mut(|i| i.consume_shortcut(&cmd(Key::D))) {
            self.duplicate_selection();
        }
        if ctx.input_mut(|i| i.consume_shortcut(&cmd(Key::A))) {
            self.select_all();
        }
        if ctx.input_mut(|i| i.consume_shortcut(&cmd(Key::G))) {
            self.group_selection();
        }
        // Copy / cut / paste arrive as events on macOS.
        let events = ctx.input(|i| i.events.clone());
        for ev in events {
            match ev {
                egui::Event::Copy => self.copy_selection(),
                egui::Event::Cut => {
                    self.copy_selection();
                    self.delete_selection();
                }
                egui::Event::Paste(_) => {
                    let items = self.clipboard.clone();
                    self.paste_items(items, p(0.0, 0.0));
                }
                _ => {}
            }
        }
        let (mods, keys) = ctx.input(|i| {
            let ks = [
                Key::V, Key::R, Key::P, Key::W, Key::C, Key::T, Key::M, Key::H, Key::F, Key::G, Key::Escape, Key::Delete,
                Key::Backspace, Key::Enter, Key::ArrowLeft, Key::ArrowRight, Key::ArrowUp, Key::ArrowDown, Key::Q, Key::E, Key::S, Key::K,
            ];
            (i.modifiers, ks.iter().filter(|k| i.key_pressed(**k)).copied().collect::<Vec<_>>())
        });
        if mods.command || mods.ctrl {
            return;
        }
        for k in keys {
            match k {
                Key::V => self.set_tool(Tool::Select),
                Key::R => self.set_tool(Tool::Rect),
                Key::P => self.set_tool(Tool::Polygon),
                Key::W => self.set_tool(Tool::Path),
                Key::C => self.set_tool(Tool::Circle),
                Key::T => self.set_tool(Tool::Text),
                Key::M => self.set_tool(Tool::Measure),
                Key::H => self.set_tool(Tool::Pan),
                Key::F => self.fit_pending = true,
                Key::G => self.set_tool(Tool::Move),
                Key::K => self.set_tool(Tool::Trace),
                Key::S => {
                    self.snap_grid = !self.snap_grid;
                    self.status = format!("Grid snap {}", if self.snap_grid { "on" } else { "off" });
                }
                Key::Q => {
                    let c = self.sel_pivot();
                    self.transform_selection(Xf::rotation_about(c, 90.0));
                }
                Key::E => {
                    let c = self.sel_pivot();
                    self.transform_selection(Xf::rotation_about(c, -90.0));
                }
                Key::Escape => {
                    self.x.highlight = None;
                    if self.x.move_base.is_some() {
                        self.x.move_base = None;
                    } else if !self.draft.is_empty() {
                        self.draft.clear();
                    } else if self.align.as_ref().map_or(false, |a| a.pending.is_some()) {
                        self.align.as_mut().unwrap().pending = None;
                    } else if self.align.is_some() {
                        self.align = None;
                    } else if self.tool != Tool::Select {
                        self.set_tool(Tool::Select);
                    } else {
                        self.sel.clear();
                    }
                    self.measure = None;
                }
                Key::Delete | Key::Backspace => {
                    if !self.draft.is_empty() {
                        self.draft.pop();
                    } else {
                        self.delete_selection();
                    }
                }
                Key::Enter => self.finish_draft(),
                Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown => {
                    let step = self.grid * if mods.shift { 10.0 } else { 1.0 };
                    let d = match k {
                        Key::ArrowLeft => p(-step, 0.0),
                        Key::ArrowRight => p(step, 0.0),
                        Key::ArrowUp => p(0.0, step),
                        _ => p(0.0, -step),
                    };
                    if self.sel.is_empty() {
                        self.center = self.center + d * 10.0;
                    } else {
                        self.transform_selection(Xf::translate(d));
                    }
                }
                _ => {}
            }
        }
    }
    fn set_tool(&mut self, t: Tool) {
        self.align = None; // choosing a tool ends image registration
        self.x.move_base = None;
        if self.tool != t {
            self.draft.clear();
            self.drag = Drag::None;
        }
        self.tool = t;
        if t != Tool::Measure {
            self.measure = None;
        }
    }
    fn finish_draft(&mut self) {
        match self.tool {
            Tool::Polygon if self.draft.len() >= 3 => {
                let pts = std::mem::take(&mut self.draft);
                let g = gds::as_rect(&pts).unwrap_or(Geom::Polygon { pts });
                self.add_shape(g);
            }
            Tool::Path if self.draft.len() >= 2 => {
                let pts = std::mem::take(&mut self.draft);
                let w = self.path_width;
                self.add_shape(Geom::Path { pts, width: w });
            }
            _ => {}
        }
    }

    fn menu_open(&mut self, ctx: &egui::Context) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("All supported", &["masklab", "gds", "gds2", "gdsii", "gz", "oas", "oasis", "cif", "dxf"])
            .add_filter("MaskLab project", &["masklab"])
            .add_filter("GDSII (incl. .gds.gz)", &["gds", "gds2", "gdsii", "gz"])
            .add_filter("OASIS", &["oas", "oasis"])
            .add_filter("CIF", &["cif"])
            .add_filter("DXF", &["dxf"])
            .pick_file()
        {
            self.open_path(ctx, &path);
        }
    }

    // ------------------------------------------------------------------- UI

    fn menu_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("menu").show(ctx, |ui| {
            egui::menu::bar(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("New").clicked() {
                        self.new_doc();
                        ui.close_menu();
                    }
                    if ui.button(sc("Open…  (Cmd+O)")).clicked() {
                        ui.close_menu();
                        self.menu_open(ctx);
                    }
                    let recent = self.x.settings.recent.clone();
                    ui.add_enabled_ui(!recent.is_empty(), |ui| {
                        ui.menu_button("Open recent", |ui| {
                            for r in &recent {
                                if ui.button(r.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()).on_hover_text(r.display().to_string()).clicked() {
                                    ui.close_menu();
                                    self.open_path(ctx, r);
                                }
                            }
                        });
                    });
                    if ui.button("Import DXF…").clicked() {
                        self.x.dxf_open = true;
                        ui.close_menu();
                    }
                    if ui.button(sc("Save project  (Cmd+S)")).clicked() {
                        ui.close_menu();
                        self.save(false);
                    }
                    if ui.button(sc("Save project as…  (Shift+Cmd+S)")).clicked() {
                        ui.close_menu();
                        self.save(true);
                    }
                    ui.separator();
                    if ui.button(sc("Export GDSII for Raith…  (Cmd+E)")).clicked() {
                        ui.close_menu();
                        self.export_gds();
                    }
                    ui.menu_button("Export as", |ui| {
                        for f in tools::ExportFmt::ALL {
                            if ui.button(f.label()).clicked() {
                                ui.close_menu();
                                self.export_format(f);
                            }
                        }
                    });
                    ui.separator();
                    if ui.button("Add background image…").clicked() {
                        ui.close_menu();
                        self.pick_image(ctx);
                    }
                });
                ui.menu_button("Edit", |ui| {
                    if ui.add_enabled(!self.undo.is_empty(), egui::Button::new(sc("Undo  (Cmd+Z)"))).clicked() {
                        self.do_undo();
                    }
                    if ui.add_enabled(!self.redo.is_empty(), egui::Button::new(sc("Redo  (Shift+Cmd+Z)"))).clicked() {
                        self.do_redo();
                    }
                    ui.separator();
                    if ui.button(sc("Copy  (Cmd+C)")).clicked() {
                        self.copy_selection();
                        ui.close_menu();
                    }
                    if ui.button(sc("Paste  (Cmd+V)")).clicked() {
                        let items = self.clipboard.clone();
                        self.paste_items(items, p(0.0, 0.0));
                        ui.close_menu();
                    }
                    if ui.button(sc("Duplicate  (Cmd+D)")).clicked() {
                        self.duplicate_selection();
                        ui.close_menu();
                    }
                    if ui.button("Delete  (Delete)").clicked() {
                        self.delete_selection();
                        ui.close_menu();
                    }
                    if ui.button(sc("Select all  (Cmd+A)")).clicked() {
                        self.select_all();
                        ui.close_menu();
                    }
                    ui.separator();
                    if ui.button("Array…").clicked() {
                        self.array_dlg.open = true;
                        ui.close_menu();
                    }
                    if ui.button(sc("Group into new cell  (Cmd+G)")).clicked() {
                        self.group_selection();
                        ui.close_menu();
                    }
                    if ui.button("Flatten selected references").clicked() {
                        self.explode_selection();
                        ui.close_menu();
                    }
                });
                ui.menu_button("View", |ui| {
                    if ui.button("Fit to design  (F)").clicked() {
                        self.fit_pending = true;
                        ui.close_menu();
                    }
                    ui.checkbox(&mut self.show_grid, "Show grid");
                    ui.checkbox(&mut self.snap_grid, "Snap to grid  (S)");
                    ui.checkbox(&mut self.snap_vertex, "Snap to vertices");
                    ui.checkbox(&mut self.x.settings.show_rulers, "Rulers");
                    ui.horizontal(|ui| {
                        ui.label("Theme:");
                        let before = self.x.settings.theme.clone();
                        ui.selectable_value(&mut self.x.settings.theme, "dark".to_string(), "Dark");
                        ui.selectable_value(&mut self.x.settings.theme, "light".to_string(), "Light");
                        ui.selectable_value(&mut self.x.settings.theme, "system".to_string(), "Follow system");
                        if self.x.settings.theme != before {
                            apply_theme(ctx, &self.x.settings.theme);
                        }
                    });
                    ui.checkbox(&mut self.scroll_zooms, "Scroll wheel zooms (for a mouse)");
                    ui.separator();
                    ui.checkbox(&mut self.x.settings.show_wf, "Show write fields");
                    ui.horizontal(|ui| {
                        ui.label("field size");
                        ui.add(egui::DragValue::new(&mut self.x.settings.wf_size).speed(1.0).range(1.0..=10000.0).suffix(" µm"));
                    });
                    ui.horizontal(|ui| {
                        ui.label("field origin");
                        ui.add(egui::DragValue::new(&mut self.x.settings.wf_origin.0).speed(1.0).prefix("x "));
                        ui.add(egui::DragValue::new(&mut self.x.settings.wf_origin.1).speed(1.0).prefix("y "));
                    });
                    if ui.small_button("centre a field on (0,0)").clicked() {
                        let h = self.x.settings.wf_size / 2.0;
                        self.x.settings.wf_origin = (-h, -h);
                    }
                    ui.label(egui::RichText::new("Shapes crossing a field edge are outlined in red").weak().small());
                });
                ui.menu_button("Tools", |ui| {
                    if ui.button("Layer boolean…").clicked() {
                        self.x.layer_bool.open = true;
                        ui.close_menu();
                    }
                    if ui.button("Pattern generators…").clicked() {
                        self.x.gen_open = true;
                        ui.close_menu();
                    }
                    if ui.button("Dose test matrix…").clicked() {
                        self.x.dose.open = true;
                        ui.close_menu();
                    }
                    if ui.button("Design rule check…").clicked() {
                        self.x.drc_open = true;
                        ui.close_menu();
                    }
                    if ui.button("Trace flake from image  (K)").clicked() {
                        self.set_tool(Tool::Trace);
                        ui.close_menu();
                    }
                });
                ui.menu_button("Help", |ui| {
                    if ui.button("Controls & shortcuts").clicked() {
                        self.show_help = true;
                        ui.close_menu();
                    }
                });
            });
        });
    }

    fn pick_image(&mut self, ctx: &egui::Context) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Images", &["png", "jpg", "jpeg", "tif", "tiff", "bmp"])
            .pick_file()
        {
            if let Err(e) = self.add_image(ctx, &path) {
                self.status = format!("Could not load image: {}", e);
            }
        }
    }

    fn toolbar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("toolbar").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                for t in [Tool::Select, Tool::Move, Tool::Pan, Tool::Rect, Tool::Polygon, Tool::Path, Tool::Circle, Tool::Text, Tool::Measure, Tool::Trace] {
                    if ui.selectable_label(self.tool == t, t.label()).clicked() {
                        self.set_tool(t);
                    }
                }
                ui.separator();
                ui.label("Layer:");
                let cur_label = self.lib.layers.get(self.active_layer).map(|l| l.label()).unwrap_or_default();
                egui::ComboBox::from_id_salt("active_layer").selected_text(cur_label).width(150.0).show_ui(ui, |ui| {
                    for (i, l) in self.lib.layers.iter().enumerate() {
                        ui.selectable_value(&mut self.active_layer, i, l.label());
                    }
                });
                ui.separator();
                ui.label("Grid:");
                ui.add(egui::DragValue::new(&mut self.grid).speed(0.01).range(0.001..=10000.0).suffix(" µm").max_decimals(4));
                ui.checkbox(&mut self.snap_grid, "snap");
                match self.tool {
                    Tool::Path => {
                        ui.separator();
                        ui.label("Width:");
                        ui.add(egui::DragValue::new(&mut self.path_width).speed(0.01).range(0.0..=1e6).suffix(" µm"))
                            .on_hover_text("0 = single-pixel line (SPL) on Raith");
                    }
                    Tool::Trace => {
                        ui.separator();
                        ui.label("Tol.");
                        ui.add(egui::Slider::new(&mut self.x.settings.trace_tol, 2.0..=120.0));
                        ui.label("Smooth px");
                        ui.add(egui::DragValue::new(&mut self.x.settings.trace_simplify).speed(0.1).range(0.0..=20.0));
                    }
                    Tool::Move => {
                        ui.separator();
                        ui.label(if self.x.move_base.is_none() { "Click the base point" } else { "Click the destination" });
                    }
                    Tool::Circle => {
                        ui.separator();
                        ui.label("Segments:");
                        ui.add(egui::DragValue::new(&mut self.circle_segs).range(8..=4096));
                    }
                    Tool::Text => {
                        ui.separator();
                        ui.add(egui::TextEdit::singleline(&mut self.text_str).desired_width(100.0));
                        ui.label("Height:");
                        ui.add(egui::DragValue::new(&mut self.text_height).speed(0.1).range(0.01..=1e6).suffix(" µm"));
                        ui.checkbox(&mut self.text_as_polygons, "as polygons (exposed)");
                    }
                    _ => {}
                }
            });
        });
    }

    fn status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.monospace(format!("x {:>12.4}  y {:>12.4} µm", self.cursor.x, self.cursor.y));
                ui.separator();
                ui.label(format!("cell: {}", self.cell().name));
                ui.separator();
                ui.label(format!("{} selected", self.sel.len()));
                ui.separator();
                ui.label(&self.status);
            });
        });
    }

    fn left_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("left").resizable(false).exact_width(290.0).show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                egui::CollapsingHeader::new("Layers").default_open(true).show(ui, |ui| self.layers_ui(ui));
                egui::CollapsingHeader::new("Cells").default_open(true).show(ui, |ui| self.cells_ui(ui));
                egui::CollapsingHeader::new("Background images").default_open(true).show(ui, |ui| self.images_ui(ui, ctx));
            });
        });
    }

    fn layers_ui(&mut self, ui: &mut egui::Ui) {
        let mut set_active = None;
        for (i, l) in self.lib.layers.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.checkbox(&mut l.visible, "").on_hover_text("Visible");
                ui.color_edit_button_srgb(&mut l.color);
                if ui.selectable_label(i == self.active_layer, l.label()).clicked() {
                    set_active = Some(i);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.toggle_value(&mut l.locked, "lock").on_hover_text("Locked layers cannot be selected");
                });
            });
        }
        if let Some(i) = set_active {
            self.active_layer = i;
        }
        ui.horizontal(|ui| {
            if ui.button("+ Add layer").clicked() {
                let next = self.lib.layers.iter().map(|l| l.num).max().unwrap_or(0) + 1;
                self.lib.layers.push(Layer::new(next, 0, &format!("Layer {}", next)));
                self.active_layer = self.lib.layers.len() - 1;
            }
            if ui.button("Show all").clicked() {
                self.lib.layers.iter_mut().for_each(|l| l.visible = true);
            }
        });
        // Edit active layer
        if let Some(l) = self.lib.layers.get(self.active_layer).cloned() {
            ui.label(egui::RichText::new("Active layer").weak());
            let mut name = l.name.clone();
            let mut num = l.num;
            let mut dt = l.dt;
            ui.horizontal(|ui| {
                ui.label("Name");
                ui.add(egui::TextEdit::singleline(&mut name).desired_width(110.0));
            });
            ui.horizontal(|ui| {
                ui.label("GDS layer");
                ui.add(egui::DragValue::new(&mut num).range(0..=32767));
                ui.label("datatype");
                ui.add(egui::DragValue::new(&mut dt).range(0..=32767));
            });
            if name != l.name {
                self.lib.layers[self.active_layer].name = name;
                self.dirty = true;
            }
            if (num, dt) != (l.num, l.dt) && self.lib.layer_index(num, dt).is_none() {
                self.arm_undo();
                for ci in 0..self.lib.cells.len() {
                    if !self.lib.cells[ci].shapes.iter().any(|s| s.layer == l.num && s.dt == l.dt) {
                        continue;
                    }
                    for s in &mut self.lib.cell_mut(ci).shapes {
                        if s.layer == l.num && s.dt == l.dt {
                            s.layer = num;
                            s.dt = dt;
                        }
                    }
                }
                let la = &mut self.lib.layers[self.active_layer];
                la.num = num;
                la.dt = dt;
            }
            let used = self.lib.cells.iter().any(|c| c.shapes.iter().any(|s| s.layer == l.num && s.dt == l.dt));
            if ui
                .add_enabled(!used && self.lib.layers.len() > 1, egui::Button::new("Delete layer"))
                .on_disabled_hover_text("Only empty layers can be deleted")
                .clicked()
            {
                self.lib.layers.remove(self.active_layer);
                self.active_layer = 0;
            }
        }
    }

    fn cells_ui(&mut self, ui: &mut egui::Ui) {
        if let Some(&parent) = self.cell_stack.last() {
            if ui.button(format!("< Back to {}", self.lib.cells[parent].name)).clicked() {
                self.cell_stack.pop();
                self.open_cell(parent, false);
            }
        }
        let tops = self.lib.top_cells();
        let mut open = None;
        egui::ScrollArea::vertical().id_salt("cells").max_height(180.0).show(ui, |ui| {
            for (i, c) in self.lib.cells.iter().enumerate() {
                let mut txt = egui::RichText::new(format!(
                    "{}{}",
                    c.name,
                    if tops.contains(&i) { "  (top)" } else { "" }
                ));
                if i == self.cur {
                    txt = txt.strong();
                }
                let r = ui.selectable_label(i == self.cur, txt);
                if r.clicked() {
                    open = Some(i);
                }
                if self.place_cell.as_deref() == Some(&c.name) && self.tool == Tool::Place {
                    r.highlight();
                }
            }
        });
        if let Some(i) = open {
            self.cell_stack.clear();
            self.open_cell(i, false);
        }
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.new_cell_name).desired_width(90.0));
            if ui.button("New cell").clicked() {
                let name = self.lib.unique_cell_name(self.new_cell_name.trim());
                self.push_undo();
                self.lib.add_cell(Cell::new(&name));
                let idx = self.lib.cells.len() - 1;
                self.cell_stack.push(self.cur);
                self.open_cell(idx, false);
            }
        });
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.rename_buf).desired_width(90.0));
            let valid = !self.rename_buf.trim().is_empty() && self.lib.cell_index(self.rename_buf.trim()).is_none();
            if ui.add_enabled(valid, egui::Button::new("Rename current")).clicked() {
                self.push_undo();
                let n = self.rename_buf.trim().to_string();
                self.lib.rename_cell(self.cur, &n);
            }
        });
        ui.horizontal(|ui| {
            ui.label("Place:");
            let names: Vec<String> = self.lib.cells.iter().map(|c| c.name.clone()).collect();
            let mut chosen = self.place_cell.clone().unwrap_or_default();
            egui::ComboBox::from_id_salt("place").selected_text(&chosen).width(110.0).show_ui(ui, |ui| {
                for n in &names {
                    ui.selectable_value(&mut chosen, n.clone(), n);
                }
            });
            if !chosen.is_empty() {
                self.place_cell = Some(chosen.clone());
            }
            let ok = !chosen.is_empty() && self.lib.can_place(self.cur, &chosen);
            if ui.add_enabled(ok, egui::Button::new("Place")).on_disabled_hover_text("Pick a cell that doesn't contain this one").clicked() {
                self.set_tool(Tool::Place);
            }
        });
        let referenced = self.lib.cells.iter().any(|c| c.refs.iter().any(|r| r.cell == self.cell().name));
        if ui
            .add_enabled(!referenced && self.lib.cells.len() > 1, egui::Button::new("Delete current cell"))
            .on_disabled_hover_text("Cell is referenced elsewhere (or is the only cell)")
            .clicked()
        {
            self.push_undo();
            self.lib.cells.remove(self.cur);
            self.cur = 0;
            self.cell_stack.clear();
            self.after_lib_change();
        }
    }

    fn images_ui(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if ui.button("+ Add image…").clicked() {
            self.pick_image(ctx);
        }
        let mut remove = None;
        for (i, img) in self.images.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.checkbox(&mut img.visible, "");
                let label = if img.tex.is_some() { img.name.clone() } else { format!("{} (missing)", img.name) };
                if ui.selectable_label(self.sel_image == Some(i), label).clicked() {
                    self.sel_image = Some(i);
                }
                if ui.small_button("x").on_hover_text("Remove image").clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            self.images.remove(i);
            self.sel_image = None;
            self.align = None;
            self.dirty = true;
        }
        let Some(si) = self.sel_image.filter(|&i| i < self.images.len()) else { return };
        ui.separator();
        let mut fit = false;
        let mut start_align = false;
        let mut relink = false;
        {
            let img = &mut self.images[si];
            ui.add(egui::Slider::new(&mut img.opacity, 0.0..=1.0).text("opacity"));
            ui.horizontal(|ui| {
                ui.checkbox(&mut img.on_top, "draw above design");
                ui.checkbox(&mut img.locked, "lock");
            });
            let (mut s, mut rot, mut mir, mut c) = image_params(img);
            let before = (s, rot, mir, c);
            egui::Grid::new("imgparams").num_columns(2).show(ui, |ui| {
                ui.label("µm / pixel");
                let sp = s * 0.002;
                ui.add(egui::DragValue::new(&mut s).speed(sp).range(1e-9..=1e6).max_decimals(6));
                ui.end_row();
                ui.label("rotation");
                ui.add(egui::DragValue::new(&mut rot).speed(0.05).suffix("°").max_decimals(4));
                ui.end_row();
                ui.label("centre x");
                ui.add(egui::DragValue::new(&mut c.x).speed(0.1).suffix(" µm").max_decimals(4));
                ui.end_row();
                ui.label("centre y");
                ui.add(egui::DragValue::new(&mut c.y).speed(0.1).suffix(" µm").max_decimals(4));
                ui.end_row();
                ui.label("mirrored");
                ui.checkbox(&mut mir, "");
                ui.end_row();
            });
            if !img.locked && (s, rot, mir, c) != before {
                img.xf = image_xf_from_params(s, rot, mir, c, img.w, img.h);
                self.dirty = true;
            }
            let det = img.xf.det();
            let skew = (img.xf.a * img.xf.b + img.xf.d * img.xf.e).abs() / det.abs();
            if skew > 1e-6 || ((img.xf.a.hypot(img.xf.d)) - (img.xf.b.hypot(img.xf.e))).abs() / det.abs().sqrt() > 1e-6 {
                ui.label(egui::RichText::new("Affine (sheared) registration active; editing these fields resets it.").weak());
            }
            ui.horizontal(|ui| {
                if ui.button("Fit view").clicked() {
                    fit = true;
                }
                if ui.add_enabled(!img.locked, egui::Button::new("Move (drag)")).clicked() {
                    self.tool = Tool::MoveImage;
                }
                if ui.add_enabled(!img.locked, egui::Button::new("Align with points…")).clicked() {
                    start_align = true;
                }
            });
            ui.horizontal(|ui| {
                ui.label("Trace tolerance");
                ui.add(egui::Slider::new(&mut self.x.settings.trace_tol, 2.0..=120.0).show_value(true));
            });
            if ui.button("Trace flake outline (K)").on_hover_text("Then click inside the flake on the image").clicked() {
                self.tool = Tool::Trace;
            }
            if img.tex.is_none() {
                ui.colored_label(Color32::from_rgb(255, 120, 120), format!("Image file not found:\n{}", img.path.display()));
            }
            if ui
                .button(if img.tex.is_none() { "Relink image…  (alignment is kept)" } else { "Relink image…" })
                .on_hover_text("Point to the image file's new location; the saved alignment is reapplied")
                .clicked()
            {
                relink = true;
            }
        }
        if relink {
            let mut dlg = rfd::FileDialog::new().add_filter("Images", &["png", "jpg", "jpeg", "tif", "tiff", "bmp"]);
            if let Some(dir) = self.images[si].path.parent().filter(|d| d.is_dir()) {
                dlg = dlg.set_directory(dir);
            }
            if let Some(p) = dlg.pick_file() {
                match attach_image_file(ctx, &mut self.images[si], &p) {
                    Ok(note) => {
                        self.dirty = true;
                        self.status = format!("Relinked to {}{}", p.display(), note.map(|n| format!(". {}", n)).unwrap_or_default());
                    }
                    Err(e) => self.status = format!("Could not load image: {}", e),
                }
            }
        }
        if start_align {
            self.set_tool(Tool::Select);
            self.align = Some(Align { img: si, pairs: vec![], pending: None, affine: false, mirrored: false, result: None });
            self.images[si].visible = true;
        }
        if fit {
            let b = BBox::from_pts(&image_corners(&self.images[si]));
            self.center = b.center();
            self.scale = (800.0 / b.w().max(b.h()).max(1e-9)).clamp(1e-6, 1e7);
        }
        self.align_ui(ui);
    }

    fn align_ui(&mut self, ui: &mut egui::Ui) {
        let Some(al) = self.align.as_mut() else { return };
        ui.separator();
        ui.label(egui::RichText::new("Image registration").strong());
        let need = if al.affine { 3 } else { 2 };
        let mut apply = false;
        let mut cancel = false;
        ui.horizontal(|ui| {
            if ui.add_enabled(al.pairs.len() >= need, egui::Button::new(format!("Apply ({} pts)", al.pairs.len()))).clicked() {
                apply = true;
            }
            if ui.button("Done (Esc)").clicked() {
                cancel = true;
            }
        });
        if let Some(r) = &al.result {
            ui.label(egui::RichText::new(r).color(Color32::from_rgb(120, 220, 160)));
        }
        ui.label(if al.pending.is_none() {
            "1. Click a feature on the IMAGE (e.g. an alignment mark).".to_string()
        } else {
            "2. Now click where that feature is in the DESIGN (snaps to vertices/grid), or type the coordinates below.".to_string()
        });
        let mut del = None;
        egui::Grid::new("pairs").num_columns(4).show(ui, |ui| {
            for (k, (u, w)) in al.pairs.iter_mut().enumerate() {
                ui.label(format!("{}: px ({:.0}, {:.0}) ->", k + 1, u.x, u.y));
                ui.add(egui::DragValue::new(&mut w.x).speed(0.1).max_decimals(4).prefix("x "));
                ui.add(egui::DragValue::new(&mut w.y).speed(0.1).max_decimals(4).prefix("y "));
                if ui.small_button("x").clicked() {
                    del = Some(k);
                }
                ui.end_row();
            }
        });
        if let Some(k) = del {
            al.pairs.remove(k);
        }
        ui.checkbox(&mut al.affine, "Allow shear / non-uniform scale (affine, ≥3 points)");
        if !al.affine {
            ui.checkbox(&mut al.mirrored, "Image is mirrored (e.g. backside / inverted view)");
        }
        if apply {
            let fitted = if al.affine { fit_affine(&al.pairs) } else { fit_similarity(&al.pairs, al.mirrored) };
            match fitted {
                Some(xf) => {
                    let rms = rms_residual(&xf, &al.pairs);
                    let s = xf.det().abs().sqrt();
                    al.result = Some(format!(
                        "Registered: {:.5} µm/px, RMS error {:.4} µm ({:.2} px)",
                        s,
                        rms,
                        rms / s.max(1e-12)
                    ));
                    let idx = al.img;
                    if idx < self.images.len() {
                        self.images[idx].xf = xf;
                        self.dirty = true;
                    }
                }
                None => al.result = Some("Points are degenerate (coincident or collinear).".into()),
            }
        }
        if cancel {
            self.align = None;
        }
    }

    fn right_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("props").resizable(false).exact_width(285.0).show(ctx, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.heading("Properties");
                self.sel.retain(|s| match s {
                    Sel::Shape(i) => *i < self.lib.cells[self.cur].shapes.len(),
                    Sel::Ref(i) => *i < self.lib.cells[self.cur].refs.len(),
                });
                if self.sel.is_empty() {
                    ui.label(egui::RichText::new("Nothing selected").weak());
                } else if self.sel.len() == 1 {
                    match self.sel[0] {
                        Sel::Shape(i) => {
                            let mut s = self.cell().shapes[i].clone();
                            if shape_editor(ui, &mut s, &self.lib.layers, self.grid) {
                                self.arm_undo();
                                self.cell_mut().shapes[i] = s;
                            }
                        }
                        Sel::Ref(i) => {
                            let mut r = self.cell().refs[i].clone();
                            let names: Vec<String> = self.lib.cells.iter().map(|c| c.name.clone()).collect();
                            let mut open = false;
                            let changed = ref_editor(ui, &mut r, &names, self.grid, &mut open);
                            if changed && self.lib.can_place(self.cur, &r.cell) {
                                self.arm_undo();
                                self.cell_mut().refs[i] = r.clone();
                            }
                            if open {
                                if let Some(ci) = self.lib.cell_index(&r.cell) {
                                    self.open_cell(ci, true);
                                }
                            }
                        }
                    }
                } else {
                    ui.label(format!("{} items selected", self.sel.len()));
                    // change layer of all selected shapes
                    let mut target: Option<usize> = None;
                    egui::ComboBox::from_id_salt("multi_layer").selected_text("Move to layer…").show_ui(ui, |ui| {
                        for (k, l) in self.lib.layers.iter().enumerate() {
                            if ui.selectable_label(false, l.label()).clicked() {
                                target = Some(k);
                            }
                        }
                    });
                    if let Some(k) = target {
                        let (n, d) = (self.lib.layers[k].num, self.lib.layers[k].dt);
                        self.push_undo();
                        for s in self.sel.clone() {
                            if let Sel::Shape(i) = s {
                                let sh = &mut self.cell_mut().shapes[i];
                                sh.layer = n;
                                sh.dt = d;
                            }
                        }
                    }
                }
                if !self.sel.is_empty() {
                    let bb = self.sel_bbox();
                    if !bb.is_empty() {
                        ui.label(
                            egui::RichText::new(format!(
                                "Extent: {} × {}\nCentre: ({:.4}, {:.4})",
                                fmt_len(bb.w()),
                                fmt_len(bb.h()),
                                bb.center().x,
                                bb.center().y
                            ))
                            .weak(),
                        );
                    }
                    ui.separator();
                    ui.label(egui::RichText::new("Transform selection").strong());
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut self.move_dx).speed(0.1).prefix("dx ").max_decimals(4));
                        ui.add(egui::DragValue::new(&mut self.move_dy).speed(0.1).prefix("dy ").max_decimals(4));
                        if ui.button("Move").clicked() {
                            let d = p(self.move_dx, self.move_dy);
                            self.transform_selection(Xf::translate(d));
                        }
                    });
                    ui.horizontal(|ui| {
                        let c = self.sel_pivot();
                        if ui.button("Rot +90 (Q)").clicked() {
                            self.transform_selection(Xf::rotation_about(c, 90.0));
                        }
                        if ui.button("Rot -90 (E)").clicked() {
                            self.transform_selection(Xf::rotation_about(c, -90.0));
                        }
                        if ui.button("Flip H").clicked() {
                            self.transform_selection(Xf::mirror_about(c, true));
                        }
                        if ui.button("Flip V").clicked() {
                            self.transform_selection(Xf::mirror_about(c, false));
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui.button("Array…").clicked() {
                            self.array_dlg.open = true;
                        }
                        if ui.button("Group to cell").clicked() {
                            self.group_selection();
                        }
                        if ui.button("Delete").clicked() {
                            self.delete_selection();
                        }
                    });
                    self.move_to_ui(ui);
                    self.shape_ops_ui(ui);
                }
            });
        });
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        if self.array_dlg.open {
            let mut open = true;
            let mut go = false;
            egui::Window::new("Array").open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
                let d = &mut self.array_dlg;
                egui::Grid::new("arr").num_columns(2).show(ui, |ui| {
                    ui.label("Columns");
                    ui.add(egui::DragValue::new(&mut d.cols).range(1..=10000));
                    ui.end_row();
                    ui.label("Rows");
                    ui.add(egui::DragValue::new(&mut d.rows).range(1..=10000));
                    ui.end_row();
                    ui.label("Column pitch (x)");
                    ui.add(egui::DragValue::new(&mut d.dx).speed(0.1).suffix(" µm").max_decimals(4));
                    ui.end_row();
                    ui.label("Row pitch (y)");
                    ui.add(egui::DragValue::new(&mut d.dy).speed(0.1).suffix(" µm").max_decimals(4));
                    ui.end_row();
                });
                ui.label(egui::RichText::new("A single selected cell reference becomes a GDS array (AREF); other selections are copied.").weak());
                ui.checkbox(&mut self.x.arr_labels, "Add labels (A1, A2 … B1 …, rows from the bottom) as exposed polygons");
                if self.x.arr_labels {
                    let names: Vec<String> = self.lib.layers.iter().map(|l| l.label()).collect();
                    egui::Grid::new("arrlab").num_columns(2).show(ui, |ui| {
                        ui.label("label height");
                        ui.add(egui::DragValue::new(&mut self.x.arr_label_h).speed(0.1).suffix(" µm").max_decimals(3));
                        ui.end_row();
                        ui.label("offset from lower-left");
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut self.x.arr_label_dx).speed(0.1).prefix("x ").max_decimals(3));
                            ui.add(egui::DragValue::new(&mut self.x.arr_label_dy).speed(0.1).prefix("y ").max_decimals(3));
                        });
                        ui.end_row();
                        ui.label("label layer");
                        let cur = names.get(self.x.arr_label_layer).cloned().unwrap_or_default();
                        egui::ComboBox::from_id_salt("arr_ll").selected_text(cur).show_ui(ui, |ui| {
                            for (i, n) in names.iter().enumerate() {
                                ui.selectable_value(&mut self.x.arr_label_layer, i, n);
                            }
                        });
                        ui.end_row();
                    });
                }
                if ui.button("Create").clicked() {
                    go = true;
                }
            });
            if go {
                let d = &self.array_dlg;
                let (c, r, dx, dy) = (d.cols, d.rows, d.dx, d.dy);
                let bb = self.sel_bbox();
                self.array_selection(c, r, dx, dy);
                if self.x.arr_labels && !bb.is_empty() {
                    self.add_array_labels(c, r, dx, dy, bb);
                }
                open = false;
            }
            self.array_dlg.open = open;
        }
        if self.show_help {
            let mut open = true;
            egui::Window::new("Controls & shortcuts").open(&mut open).show(ctx, |ui| {
                ui.label(sc(HELP));
            });
            self.show_help = open;
        }
        if self.show_close_dialog {
            egui::Window::new("Unsaved changes").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
                ui.label("Save changes to the project before quitting?");
                ui.horizontal(|ui| {
                    if ui.button("Save").clicked() && self.save(false) {
                        self.allow_close = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    if ui.button("Don't save").clicked() {
                        self.allow_close = true;
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    if ui.button("Cancel").clicked() {
                        self.show_close_dialog = false;
                    }
                });
            });
        }
    }

    // --------------------------------------------------------------- canvas

    fn canvas(&mut self, ui: &mut egui::Ui) {
        let (resp, painter) = ui.allocate_painter(ui.available_size(), Sense::click_and_drag());
        let rect = resp.rect;
        if self.fit_pending {
            self.fit_view(rect);
            self.fit_pending = false;
        }
        let mods = ui.input(|i| i.modifiers);

        // --- navigation
        if resp.hovered() {
            let (scroll, zoom, hover) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.pointer.hover_pos()));
            if let Some(hp) = hover {
                let mut z = zoom as f64;
                if self.scroll_zooms {
                    if scroll.y != 0.0 {
                        z *= (scroll.y as f64 * 0.004).exp();
                    }
                } else if scroll != Vec2::ZERO {
                    self.center.x -= scroll.x as f64 / self.scale;
                    self.center.y += scroll.y as f64 / self.scale;
                }
                if (z - 1.0).abs() > 1e-9 {
                    let v = View { rect, center: self.center, scale: self.scale };
                    let before = v.to_world(hp);
                    self.scale = (self.scale * z).clamp(1e-6, 1e7);
                    let v2 = View { rect, center: self.center, scale: self.scale };
                    self.center = self.center + (before - v2.to_world(hp));
                }
            }
        }
        let space = ui.input(|i| i.key_down(Key::Space)) && !ui.ctx().wants_keyboard_input();
        let pan_primary = self.tool == Tool::Pan || space;
        if resp.dragged_by(PointerButton::Middle) || (pan_primary && resp.dragged_by(PointerButton::Primary)) {
            let d = resp.drag_delta();
            self.center.x -= d.x as f64 / self.scale;
            self.center.y += d.y as f64 / self.scale;
        }
        let view = View { rect, center: self.center, scale: self.scale };
        let hover_world = resp.hover_pos().map(|h| view.to_world(h));
        if let Some(w) = hover_world {
            self.cursor = w;
        }
        let bbs = self.lib.cell_bboxes();
        let map = self.lib.cell_map();

        // --- interaction
        if !pan_primary {
            let before = (self.sel.clone(), self.tool, self.undo.len(), self.draft.len(), self.align.is_some());
            self.handle_tools(&resp, &view, mods, &bbs, &map, ui);
            if before != (self.sel.clone(), self.tool, self.undo.len(), self.draft.len(), self.align.is_some()) {
                // Side panels were laid out before this change; redraw them.
                ui.ctx().request_repaint();
            }
        }

        // --- drawing
        painter.rect_filled(rect, 0.0, Color32::from_gray(16));
        if self.show_grid {
            self.draw_grid(&painter, &view);
        }
        for img in self.images.iter().filter(|i| i.visible && !i.on_top) {
            draw_image(&painter, &view, img);
        }
        self.draw_design(&painter, &view, &bbs, &map);
        self.draw_write_fields(&painter, &view);
        for img in self.images.iter().filter(|i| i.visible && i.on_top) {
            draw_image(&painter, &view, img);
        }
        self.draw_overlays(&painter, &view, &bbs, &map, hover_world, mods);
        let snapped = hover_world.map(|h| self.snap(h, &view, mods));
        self.draw_tool_previews(&painter, &view, snapped, &bbs, &map);
        draw_scale_bar(&painter, &view, if self.x.settings.show_rulers { 46.0 } else { 0.0 });
        self.draw_rulers(&painter, &view, hover_world);
    }

    fn handle_tools(
        &mut self,
        resp: &egui::Response,
        view: &View,
        mods: Modifiers,
        bbs: &[BBox],
        map: &HashMap<String, usize>,
        ui: &egui::Ui,
    ) {
        let press = ui.input(|i| i.pointer.press_origin()).map(|s| view.to_world(s));
        let cur = resp.interact_pointer_pos().or(resp.hover_pos()).map(|s| view.to_world(s));

        // Image registration takes over clicks.
        if self.align.is_some() {
            if resp.clicked() {
                if let Some(w) = cur {
                    let al = self.align.as_mut().unwrap();
                    if al.img < self.images.len() {
                        if al.pending.is_none() {
                            let u = self.images[al.img].xf.inverse().apply(w);
                            al.pending = Some(u);
                        } else {
                            let u = al.pending.take().unwrap();
                            let target = {
                                let a = self.align.take().unwrap();
                                let t = self.snap(w, view, mods);
                                self.align = Some(a);
                                t
                            };
                            self.align.as_mut().unwrap().pairs.push((u, target));
                        }
                    }
                }
            }
            return;
        }

        match self.tool {
            Tool::Select => {
                if resp.drag_started_by(PointerButton::Primary) {
                    if let Some(w) = press {
                        let hit = self.hit_test(w, view, bbs, map);
                        match hit {
                            Some(h) => {
                                if !self.sel.contains(&h) {
                                    if !mods.shift {
                                        self.sel.clear();
                                    }
                                    self.sel.push(h);
                                }
                                self.push_undo();
                                let orig = self.sel.iter().filter_map(|s| self.get_item(*s).map(|it| (*s, it))).collect();
                                self.drag = Drag::Move { start: w, orig };
                            }
                            None => self.drag = Drag::Box { start: w },
                        }
                    }
                }
                if resp.dragged_by(PointerButton::Primary) {
                    if let (Drag::Move { start, orig }, Some(w)) = (&self.drag, cur) {
                        let d = self.snap_delta(w - *start, mods);
                        let xf = Xf::translate(d);
                        let updates: Vec<(Sel, Item)> = orig
                            .iter()
                            .map(|(s, it)| {
                                let mut it = it.clone();
                                Self::transform_item(&mut it, &xf);
                                (*s, it)
                            })
                            .collect();
                        for (s, it) in updates {
                            self.set_item(s, it);
                        }
                    }
                }
                if resp.drag_stopped_by(PointerButton::Primary) {
                    if let (Drag::Box { start }, Some(w)) = (&self.drag, cur) {
                        let b = BBox::from_corners(*start, w);
                        if !mods.shift {
                            self.sel.clear();
                        }
                        let cell = self.cell();
                        let mut found = vec![];
                        for (i, s) in cell.shapes.iter().enumerate() {
                            let (vis, lock) = self.layer_state(s.layer, s.dt);
                            if vis && !lock && b.contains_box(&s.g.bbox()) {
                                found.push(Sel::Shape(i));
                            }
                        }
                        for (i, r) in cell.refs.iter().enumerate() {
                            if let Some(&ci) = map.get(&r.cell) {
                                if b.contains_box(&r.bbox(&bbs[ci])) {
                                    found.push(Sel::Ref(i));
                                }
                            }
                        }
                        for f in found {
                            if !self.sel.contains(&f) {
                                self.sel.push(f);
                            }
                        }
                    }
                    if let Drag::Move { start, .. } = &self.drag {
                        if let Some(w) = cur {
                            let d = self.snap_delta(w - *start, mods);
                            self.status = format!("Moved by ({:.4}, {:.4}) µm", d.x, d.y);
                        }
                    }
                    self.drag = Drag::None;
                }
                if resp.clicked() {
                    if let Some(w) = cur {
                        match self.hit_test(w, view, bbs, map) {
                            Some(h) => {
                                if mods.shift || mods.command {
                                    if let Some(k) = self.sel.iter().position(|s| *s == h) {
                                        self.sel.remove(k);
                                    } else {
                                        self.sel.push(h);
                                    }
                                } else {
                                    self.sel = vec![h];
                                }
                            }
                            None => {
                                if !mods.shift {
                                    self.sel.clear();
                                }
                            }
                        }
                    }
                }
                if resp.double_clicked() {
                    if let Some(w) = cur {
                        if let Some(Sel::Ref(i)) = self.hit_test(w, view, bbs, map) {
                            if let Some(ci) = self.lib.cell_index(&self.cell().refs[i].cell.clone()) {
                                self.open_cell(ci, true);
                            }
                        }
                    }
                }
            }
            Tool::Rect => {
                if resp.drag_started_by(PointerButton::Primary) {
                    if let Some(w) = press {
                        self.drag = Drag::Rect { start: self.snap(w, view, mods) };
                    }
                }
                if resp.drag_stopped_by(PointerButton::Primary) {
                    if let (Drag::Rect { start }, Some(w)) = (&self.drag, cur) {
                        let b = BBox::from_corners(*start, self.snap(w, view, mods));
                        if b.w() > 0.0 && b.h() > 0.0 {
                            self.add_shape(Geom::Rect { min: b.min, max: b.max });
                        }
                    }
                    self.drag = Drag::None;
                }
            }
            Tool::Circle => {
                if resp.drag_started_by(PointerButton::Primary) {
                    if let Some(w) = press {
                        self.drag = Drag::Circle { c: self.snap(w, view, mods) };
                    }
                }
                if resp.drag_stopped_by(PointerButton::Primary) {
                    if let (Drag::Circle { c }, Some(w)) = (&self.drag, cur) {
                        let c = *c;
                        let r = (self.snap(w, view, mods) - c).len();
                        if r > 0.0 {
                            let segs = self.circle_segs;
                            self.add_shape(Geom::Circle { c, r, segs });
                        }
                    }
                    self.drag = Drag::None;
                }
            }
            Tool::Polygon | Tool::Path => {
                if resp.clicked() {
                    if let Some(w) = cur {
                        let q = self.snap(w, view, mods);
                        // Close polygon by clicking its first point.
                        if self.tool == Tool::Polygon && self.draft.len() >= 3 && (q - self.draft[0]).len() < 1e-9 {
                            self.finish_draft();
                        } else if self.draft.last().map_or(true, |l| (*l - q).len() > 1e-12) {
                            self.draft.push(q);
                        }
                    }
                }
                if resp.double_clicked() || resp.secondary_clicked() {
                    self.finish_draft();
                }
            }
            Tool::Text => {
                if resp.clicked() {
                    if let Some(w) = cur {
                        let q = self.snap(w, view, mods);
                        if self.text_as_polygons {
                            let rects = font::text_rects(&self.text_str, q, self.text_height);
                            if !rects.is_empty() {
                                self.push_undo();
                                let (layer, dt) = self.active_key();
                                let start = self.cell().shapes.len();
                                for (a, b) in rects {
                                    self.cell_mut().shapes.push(Shape { layer, dt, g: Geom::Rect { min: a, max: b } });
                                }
                                let end = self.cell().shapes.len();
                                self.sel = (start..end).map(Sel::Shape).collect();
                            }
                        } else {
                            let t = self.text_str.clone();
                            let h = self.text_height;
                            self.add_shape(Geom::Text { pos: q, text: t, height: h });
                        }
                    }
                }
            }
            Tool::Measure => {
                if resp.drag_started_by(PointerButton::Primary) {
                    if let Some(w) = press {
                        let s = self.snap(w, view, mods);
                        self.measure = Some((s, s));
                        self.drag = Drag::Measure;
                    }
                }
                if resp.dragged_by(PointerButton::Primary) {
                    if let (Drag::Measure, Some(w), Some((a, _))) = (&self.drag, cur, self.measure) {
                        self.measure = Some((a, self.snap(w, view, mods)));
                    }
                }
                if resp.drag_stopped_by(PointerButton::Primary) {
                    self.drag = Drag::None;
                    if let Some((a, b)) = self.measure {
                        let d = b - a;
                        self.status = format!(
                            "Distance {:.4} µm  (dx {:.4}, dy {:.4}, angle {:.2}°)",
                            d.len(),
                            d.x,
                            d.y,
                            d.y.atan2(d.x).to_degrees()
                        );
                    }
                }
            }
            Tool::Place => {
                if resp.clicked() {
                    if let (Some(w), Some(name)) = (cur, self.place_cell.clone()) {
                        if self.lib.can_place(self.cur, &name) {
                            let q = self.snap(w, view, mods);
                            self.push_undo();
                            self.cell_mut().refs.push(CellRef::new(&name, q));
                            self.sel = vec![Sel::Ref(self.cell().refs.len() - 1)];
                        } else {
                            self.status = "Cannot place: that would create a recursive cell hierarchy".into();
                        }
                    }
                }
                if resp.secondary_clicked() {
                    self.set_tool(Tool::Select);
                }
            }
            Tool::MoveImage => {
                if resp.drag_started_by(PointerButton::Primary) {
                    if let (Some(w), Some(i)) = (press, self.sel_image) {
                        if i < self.images.len() && !self.images[i].locked {
                            self.drag = Drag::MoveImage { start: w, idx: i, orig: self.images[i].xf };
                        }
                    }
                }
                if resp.dragged_by(PointerButton::Primary) {
                    if let (Drag::MoveImage { start, idx, orig }, Some(w)) = (&self.drag, cur) {
                        let d = w - *start;
                        let mut xf = *orig;
                        xf.c += d.x;
                        xf.f += d.y;
                        self.images[*idx].xf = xf;
                        self.dirty = true;
                    }
                }
                if resp.drag_stopped_by(PointerButton::Primary) {
                    self.drag = Drag::None;
                }
            }
            Tool::Pan => {}
            Tool::Move => {
                if resp.clicked() {
                    if let Some(w) = cur {
                        let q = self.snap(w, view, mods);
                        self.move_tool_click(q);
                    }
                }
                if resp.secondary_clicked() {
                    self.x.move_base = None;
                }
            }
            Tool::Trace => {
                if resp.clicked() {
                    if let Some(w) = cur {
                        self.trace_at(w);
                    }
                }
            }
            Tool::Generate => {
                if resp.clicked() {
                    if let Some(w) = cur {
                        let q = self.snap(w, view, mods);
                        self.generate_at(q);
                    }
                }
                if resp.secondary_clicked() {
                    self.set_tool(Tool::Select);
                }
            }
        }
    }

    fn draw_grid(&self, painter: &egui::Painter, view: &View) {
        if self.grid <= 0.0 {
            return;
        }
        let mut step = self.grid;
        while step * view.scale < 12.0 {
            step *= 10.0;
        }
        let wb = view.world_box();
        let x0 = (wb.min.x / step).floor() as i64;
        let x1 = (wb.max.x / step).ceil() as i64;
        let y0 = (wb.min.y / step).floor() as i64;
        let y1 = (wb.max.y / step).ceil() as i64;
        if (x1 - x0) > 400 || (y1 - y0) > 400 {
            return;
        }
        let minor = Color32::from_gray(32);
        let major = Color32::from_gray(48);
        for i in x0..=x1 {
            let x = i as f64 * step;
            let sx = view.to_screen(p(x, 0.0)).x;
            let c = if i % 10 == 0 { major } else { minor };
            painter.line_segment([Pos2::new(sx, view.rect.top()), Pos2::new(sx, view.rect.bottom())], Stroke::new(1.0_f32, c));
        }
        for j in y0..=y1 {
            let y = j as f64 * step;
            let sy = view.to_screen(p(0.0, y)).y;
            let c = if j % 10 == 0 { major } else { minor };
            painter.line_segment([Pos2::new(view.rect.left(), sy), Pos2::new(view.rect.right(), sy)], Stroke::new(1.0_f32, c));
        }
        let o = view.to_screen(p(0.0, 0.0));
        let axis = Stroke::new(1.0_f32, Color32::from_rgb(90, 70, 70));
        painter.line_segment([Pos2::new(o.x, view.rect.top()), Pos2::new(o.x, view.rect.bottom())], axis);
        painter.line_segment([Pos2::new(view.rect.left(), o.y), Pos2::new(view.rect.right(), o.y)], axis);
    }

    fn draw_design(&self, painter: &egui::Painter, view: &View, bbs: &[BBox], map: &HashMap<String, usize>) {
        let mut style: HashMap<(u16, u16), (usize, Color32, bool)> = HashMap::new();
        for (i, l) in self.lib.layers.iter().enumerate() {
            style.insert((l.num, l.dt), (i, Color32::from_rgb(l.color[0], l.color[1], l.color[2]), l.visible));
        }
        let mut batches: Vec<(Mesh, Vec<egui::Shape>)> = (0..self.lib.layers.len() + 1).map(|_| (Mesh::default(), vec![])).collect();
        let mut texts: Vec<(Pos2, String, f32, Color32)> = vec![];
        let clip = view.world_box();
        let mut budget: u64 = 400_000; // max primitives per frame
        let wf = if self.x.settings.show_wf && self.x.settings.wf_size > 0.0 {
            Some((self.x.settings.wf_size, p(self.x.settings.wf_origin.0, self.x.settings.wf_origin.1)))
        } else {
            None
        };
        let ctx = DrawCtx { lib: &self.lib, view, clip, bbs, map, style: &style, wf };
        draw_cell_rec(&ctx, self.cur, &Xf::ID, 0, &mut batches, &mut texts, &mut budget, false);
        for (mesh, lines) in batches {
            if !mesh.is_empty() {
                painter.add(egui::Shape::mesh(mesh));
            }
            painter.extend(lines);
        }
        for (pos, t, size, col) in texts {
            painter.text(pos, Align2::LEFT_BOTTOM, t, FontId::proportional(size), col);
        }
        // Reference outlines for the cell being edited
        for r in &self.cell().refs {
            if let Some(&ci) = map.get(&r.cell) {
                let b = r.bbox(&bbs[ci]);
                if b.is_empty() || !b.intersects(&clip) {
                    continue;
                }
                let pts = box_screen(view, &b);
                painter.add(egui::Shape::closed_line(pts, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(200, 200, 200, 60))));
            }
        }
        if budget == 0 {
            painter.text(
                view.rect.left_top() + Vec2::new(8.0, 8.0),
                Align2::LEFT_TOP,
                "Detail limited at this zoom — zoom in for full rendering",
                FontId::proportional(12.0),
                Color32::YELLOW,
            );
        }
    }

    fn draw_overlays(
        &self,
        painter: &egui::Painter,
        view: &View,
        bbs: &[BBox],
        map: &HashMap<String, usize>,
        hover: Option<P>,
        mods: Modifiers,
    ) {
        let hi = Stroke::new(2.0_f32, Color32::WHITE);
        for s in &self.sel {
            match s {
                Sel::Shape(i) => {
                    if let Some(sh) = self.cell().shapes.get(*i) {
                        let pts: Vec<Pos2> = sh.g.outline().iter().map(|q| view.to_screen(*q)).collect();
                        if pts.len() >= 2 {
                            painter.add(egui::Shape::closed_line(pts, hi));
                        }
                        if let Geom::Path { pts, .. } = &sh.g {
                            let c: Vec<Pos2> = pts.iter().map(|q| view.to_screen(*q)).collect();
                            painter.add(egui::Shape::line(c, Stroke::new(1.0_f32, Color32::YELLOW)));
                        }
                    }
                }
                Sel::Ref(i) => {
                    if let Some(r) = self.cell().refs.get(*i) {
                        if let Some(&ci) = map.get(&r.cell) {
                            let b = r.bbox(&bbs[ci]);
                            if !b.is_empty() {
                                painter.add(egui::Shape::closed_line(box_screen(view, &b), hi));
                            }
                            let o = view.to_screen(r.origin);
                            painter.line_segment([o - Vec2::new(6.0, 0.0), o + Vec2::new(6.0, 0.0)], hi);
                            painter.line_segment([o - Vec2::new(0.0, 6.0), o + Vec2::new(0.0, 6.0)], hi);
                        }
                    }
                }
            }
        }
        let snapped = hover.map(|h| self.snap(h, view, mods));
        let preview = Stroke::new(1.5_f32, Color32::from_rgb(255, 220, 0));
        match (&self.drag, snapped) {
            (Drag::Box { start }, Some(_)) => {
                if let Some(h) = hover {
                    let b = BBox::from_corners(*start, h);
                    painter.add(egui::Shape::closed_line(box_screen(view, &b), Stroke::new(1.0_f32, Color32::LIGHT_BLUE)));
                }
            }
            (Drag::Rect { start }, Some(h)) => {
                let b = BBox::from_corners(*start, h);
                painter.add(egui::Shape::closed_line(box_screen(view, &b), preview));
                let s = view.to_screen(b.max);
                painter.text(s + Vec2::new(6.0, -6.0), Align2::LEFT_BOTTOM, format!("{} × {}", fmt_len(b.w()), fmt_len(b.h())), FontId::monospace(12.0), Color32::YELLOW);
            }
            (Drag::Circle { c }, Some(h)) => {
                let r = (h - *c).len();
                painter.circle_stroke(view.to_screen(*c), (r * view.scale) as f32, preview);
                painter.text(view.to_screen(h) + Vec2::new(6.0, -6.0), Align2::LEFT_BOTTOM, format!("r = {}", fmt_len(r)), FontId::monospace(12.0), Color32::YELLOW);
            }
            _ => {}
        }
        if !self.draft.is_empty() {
            let mut pts: Vec<Pos2> = self.draft.iter().map(|q| view.to_screen(*q)).collect();
            if let Some(h) = snapped {
                pts.push(view.to_screen(h));
            }
            if self.tool == Tool::Path {
                let mut d = self.draft.clone();
                if let Some(h) = snapped {
                    d.push(h);
                }
                let o: Vec<Pos2> = path_outline(&d, self.path_width).iter().map(|q| view.to_screen(*q)).collect();
                if o.len() >= 3 {
                    painter.add(egui::Shape::closed_line(o, Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 220, 0, 120))));
                }
            }
            painter.add(egui::Shape::line(pts.clone(), preview));
            for q in &pts[..self.draft.len()] {
                painter.circle_filled(*q, 3.0, Color32::YELLOW);
            }
        }
        if let Some((a, b)) = self.measure {
            let (sa, sb) = (view.to_screen(a), view.to_screen(b));
            let st = Stroke::new(1.5_f32, Color32::from_rgb(0, 255, 200));
            painter.line_segment([sa, sb], st);
            painter.circle_filled(sa, 3.0, st.color);
            painter.circle_filled(sb, 3.0, st.color);
            let d = b - a;
            painter.text(
                sb + Vec2::new(8.0, -8.0),
                Align2::LEFT_BOTTOM,
                format!("{}\ndx {}  dy {}", fmt_len(d.len()), fmt_len(d.x), fmt_len(d.y)),
                FontId::monospace(12.0),
                st.color,
            );
        }
        // Image registration markers
        if let Some(al) = &self.align {
            if al.img < self.images.len() {
                let img = &self.images[al.img];
                let mark = |painter: &egui::Painter, s: Pos2, c: Color32, label: String| {
                    painter.circle_stroke(s, 7.0, Stroke::new(2.0_f32, c));
                    painter.line_segment([s - Vec2::new(11.0, 0.0), s + Vec2::new(11.0, 0.0)], Stroke::new(1.0_f32, c));
                    painter.line_segment([s - Vec2::new(0.0, 11.0), s + Vec2::new(0.0, 11.0)], Stroke::new(1.0_f32, c));
                    painter.text(s + Vec2::new(9.0, -9.0), Align2::LEFT_BOTTOM, label, FontId::proportional(13.0), c);
                };
                for (k, (u, w)) in al.pairs.iter().enumerate() {
                    let si = view.to_screen(img.xf.apply(*u));
                    let sw = view.to_screen(*w);
                    painter.line_segment([si, sw], Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 120)));
                    mark(painter, si, Color32::from_rgb(255, 80, 200), format!("{}", k + 1));
                    mark(painter, sw, Color32::from_rgb(0, 230, 255), format!("{}'", k + 1));
                }
                if let Some(u) = al.pending {
                    let si = view.to_screen(img.xf.apply(u));
                    mark(painter, si, Color32::from_rgb(255, 80, 200), format!("{}", al.pairs.len() + 1));
                    if let Some(h) = snapped {
                        painter.line_segment([si, view.to_screen(h)], Stroke::new(1.0_f32, Color32::WHITE));
                    }
                }
            }
        }
        // Snap cursor indicator
        if let Some(h) = snapped {
            if matches!(self.tool, Tool::Rect | Tool::Polygon | Tool::Path | Tool::Circle | Tool::Text | Tool::Measure | Tool::Place)
                || self.align.as_ref().map_or(false, |a| a.pending.is_some())
            {
                let s = view.to_screen(h);
                painter.circle_stroke(s, 4.0, Stroke::new(1.0_f32, Color32::WHITE));
            }
            if self.tool == Tool::Place {
                if let Some(ci) = self.place_cell.as_ref().and_then(|n| map.get(n)) {
                    let b = bbs[*ci].translated(h);
                    if !b.is_empty() {
                        painter.add(egui::Shape::closed_line(box_screen(view, &b), Stroke::new(1.0_f32, Color32::YELLOW)));
                    }
                }
            }
        }
    }
}

struct DrawCtx<'a> {
    lib: &'a Library,
    view: &'a View,
    clip: BBox,
    bbs: &'a [BBox],
    map: &'a HashMap<String, usize>,
    style: &'a HashMap<(u16, u16), (usize, Color32, bool)>,
    wf: Option<(f64, P)>,
}

/// Does the box span a write-field boundary (not just touch one)?
fn crosses_field(b: &BBox, wf: f64, o: P) -> bool {
    let c = |lo: f64, hi: f64, o: f64| {
        let k0 = ((lo - o) / wf + 1e-9).floor();
        let k1 = ((hi - o) / wf - 1e-9).floor();
        k1 > k0
    };
    !b.is_empty() && (c(b.min.x, b.max.x, o.x) || c(b.min.y, b.max.y, o.y))
}

#[allow(clippy::too_many_arguments)]
fn draw_cell_rec(
    ctx: &DrawCtx,
    cell: usize,
    xf: &Xf,
    depth: u32,
    batches: &mut Vec<(Mesh, Vec<egui::Shape>)>,
    texts: &mut Vec<(Pos2, String, f32, Color32)>,
    budget: &mut u64,
    nested: bool,
) {
    if depth > 48 || *budget == 0 {
        return;
    }
    let view = ctx.view;
    let c = &ctx.lib.cells[cell];
    let screen_clip = BBox { min: p(view.rect.left() as f64 - 50.0, view.rect.top() as f64 - 50.0), max: p(view.rect.right() as f64 + 50.0, view.rect.bottom() as f64 + 50.0) };
    for s in &c.shapes {
        let (li, col, vis) = ctx.style.get(&(s.layer, s.dt)).copied().unwrap_or((ctx.lib.layers.len(), Color32::GRAY, true));
        if !vis {
            continue;
        }
        if *budget == 0 {
            return;
        }
        *budget -= 1;
        let wb = s.g.bbox().transformed(xf);
        if !wb.intersects(&ctx.clip) {
            continue;
        }
        let fill = col.gamma_multiply(if nested { 0.30 } else { 0.38 });
        let (mesh, lines) = &mut batches[li];
        if let Some((wf, o)) = ctx.wf {
            if crosses_field(&wb, wf, o) {
                lines.push(egui::Shape::closed_line(box_screen(view, &wb), Stroke::new(2.0_f32, Color32::from_rgb(255, 60, 60))));
            }
        }
        if let Geom::Path { pts, width } = &s.g {
            if *width * xf.det().abs().sqrt() * view.scale < 1.0 {
                // zero-width (single-pixel) or sub-pixel path: draw the centre line
                let line: Vec<Pos2> = pts.iter().map(|q| view.to_screen(xf.apply(*q))).collect();
                lines.push(egui::Shape::line(line, Stroke::new(1.5_f32, col)));
                continue;
            }
        }
        if let Geom::Text { pos, text, height } = &s.g {
            let px = (*height * xf.det().abs().sqrt() * view.scale) as f32;
            let sp = view.to_screen(xf.apply(*pos));
            if (4.0..=200.0).contains(&px) {
                texts.push((sp, text.clone(), px, col));
            } else if px > 200.0 {
                lines.push(egui::Shape::closed_line(box_screen(view, &wb), Stroke::new(1.0_f32, col)));
            }
            continue;
        }
        let pw = wb.w() * view.scale;
        let ph = wb.h() * view.scale;
        if pw < 1.5 && ph < 1.5 {
            // Sub-pixel: draw as a dot
            let sc = view.to_screen(wb.center());
            add_rect_mesh(mesh, Rect::from_center_size(sc, Vec2::splat(1.5)), col.gamma_multiply(0.8));
            continue;
        }
        let world: Vec<P> = s.g.outline().iter().map(|q| xf.apply(*q)).collect();
        let mut scr: Vec<P> = world
            .iter()
            .map(|q| {
                let t = view.to_screen(*q);
                p(t.x as f64, t.y as f64)
            })
            .collect();
        let sb = BBox::from_pts(&scr);
        if sb.w() > 4.0 * view.rect.width() as f64 || sb.h() > 4.0 * view.rect.height() as f64 {
            scr = clip_poly(&scr, &screen_clip);
            if scr.len() < 3 {
                continue;
            }
        }
        let pts: Vec<Pos2> = scr.iter().map(|q| Pos2::new(q.x as f32, q.y as f32)).collect();
        let base = mesh.vertices.len() as u32;
        for q in &pts {
            mesh.colored_vertex(*q, fill);
        }
        let tris = if s.g.is_convex_kind() && pts.len() == world.len() {
            (1..pts.len() - 1).map(|i| [0, i, i + 1]).collect()
        } else {
            triangulate(&scr)
        };
        for t in tris {
            mesh.add_triangle(base + t[0] as u32, base + t[1] as u32, base + t[2] as u32);
        }
        lines.push(egui::Shape::closed_line(pts, Stroke::new(1.0_f32, col)));
    }
    for r in &c.refs {
        let Some(&ci) = ctx.map.get(&r.cell) else { continue };
        let cb = ctx.bbs[ci];
        if cb.is_empty() {
            continue;
        }
        let whole = r.bbox(&cb).transformed(xf);
        if !whole.intersects(&ctx.clip) {
            continue;
        }
        let inst_px = cb.w().max(cb.h()) * r.mag * xf.det().abs().sqrt() * view.scale;
        for ix in r.instance_xfs() {
            if *budget == 0 {
                return;
            }
            let full = xf.after(&ix);
            let ib = cb.transformed(&full);
            if !ib.intersects(&ctx.clip) {
                continue;
            }
            if inst_px < 4.0 {
                // Level of detail: tiny instance -> filled box
                *budget -= 1;
                let (mesh, _) = &mut batches[ctx.lib.layers.len()];
                let r = Rect::from_two_pos(view.to_screen(ib.min), view.to_screen(ib.max));
                add_rect_mesh(mesh, r.expand(0.5), Color32::from_rgba_unmultiplied(160, 160, 160, 120));
                continue;
            }
            draw_cell_rec(ctx, ci, &full, depth + 1, batches, texts, budget, true);
        }
    }
}

fn add_rect_mesh(mesh: &mut Mesh, r: Rect, col: Color32) {
    let base = mesh.vertices.len() as u32;
    mesh.colored_vertex(r.left_top(), col);
    mesh.colored_vertex(r.right_top(), col);
    mesh.colored_vertex(r.right_bottom(), col);
    mesh.colored_vertex(r.left_bottom(), col);
    mesh.add_triangle(base, base + 1, base + 2);
    mesh.add_triangle(base, base + 2, base + 3);
}

fn box_screen(view: &View, b: &BBox) -> Vec<Pos2> {
    vec![
        view.to_screen(b.min),
        view.to_screen(p(b.max.x, b.min.y)),
        view.to_screen(b.max),
        view.to_screen(p(b.min.x, b.max.y)),
    ]
}

fn draw_image(painter: &egui::Painter, view: &View, img: &BgImage) {
    let Some(tex) = &img.tex else { return };
    let corners = image_corners(img);
    let uv = [Pos2::new(0.0, 0.0), Pos2::new(1.0, 0.0), Pos2::new(1.0, 1.0), Pos2::new(0.0, 1.0)];
    let mut mesh = Mesh::with_texture(tex.id());
    let a = (img.opacity.clamp(0.0, 1.0) * 255.0) as u8;
    let col = Color32::from_white_alpha(a);
    for (c, t) in corners.iter().zip(uv) {
        mesh.vertices.push(egui::epaint::Vertex { pos: view.to_screen(*c), uv: t, color: col });
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(egui::Shape::mesh(mesh));
}

fn apply_theme(ctx: &egui::Context, theme: &str) {
    ctx.set_theme(match theme {
        "light" => egui::ThemePreference::Light,
        "system" => egui::ThemePreference::System,
        _ => egui::ThemePreference::Dark,
    });
}

/// Shortcut labels: Cmd on macOS, Ctrl on Windows and Linux.
fn sc(s: &str) -> String {
    if cfg!(target_os = "macos") {
        s.to_string()
    } else {
        s.replace("Shift+Cmd+", "Ctrl+Shift+").replace("Cmd+", "Ctrl+").replace("Option (Alt)", "Alt")
    }
}

fn draw_scale_bar(painter: &egui::Painter, view: &View, left_inset: f32) {
    let target = 120.0 / view.scale;
    let pow = 10f64.powf(target.log10().floor());
    let nice = [1.0, 2.0, 5.0, 10.0].iter().map(|m| m * pow).filter(|v| *v <= target).last().unwrap_or(pow);
    let len_px = (nice * view.scale) as f32;
    let o = view.rect.left_bottom() + Vec2::new(16.0 + left_inset, -16.0);
    let st = Stroke::new(2.0_f32, Color32::WHITE);
    painter.line_segment([o, o + Vec2::new(len_px, 0.0)], st);
    painter.line_segment([o, o + Vec2::new(0.0, -5.0)], st);
    painter.line_segment([o + Vec2::new(len_px, 0.0), o + Vec2::new(len_px, -5.0)], st);
    painter.text(o + Vec2::new(len_px / 2.0, -6.0), Align2::CENTER_BOTTOM, fmt_len(nice), FontId::proportional(12.0), Color32::WHITE);
}

pub fn fmt_len(um: f64) -> String {
    let a = um.abs();
    if a == 0.0 {
        "0".into()
    } else if a < 1.0 {
        format!("{:.4} nm", um * 1000.0).trim_end_matches('0').trim_end_matches('.').to_string().replace(" n", " n")
    } else if a < 1000.0 {
        trim_num(um, 4) + " µm"
    } else {
        trim_num(um / 1000.0, 4) + " mm"
    }
}

fn trim_num(v: f64, dec: usize) -> String {
    let s = format!("{:.*}", dec, v);
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
}

fn image_corners(img: &BgImage) -> [P; 4] {
    [img.xf.apply(p(0.0, 0.0)), img.xf.apply(p(img.w, 0.0)), img.xf.apply(p(img.w, img.h)), img.xf.apply(p(0.0, img.h))]
}

/// Build an image transform from µm/px, rotation (deg CCW), mirror flag and centre.
fn image_xf_from_params(s: f64, rot_deg: f64, mirror: bool, c: P, w: f64, h: f64) -> Xf {
    let (sn, cs) = rot_deg.to_radians().sin_cos();
    let m = if mirror { -1.0 } else { 1.0 };
    let mut xf = Xf { a: m * s * cs, b: s * sn, c: 0.0, d: m * s * sn, e: -s * cs, f: 0.0 };
    let mid = xf.apply(p(w / 2.0, h / 2.0));
    xf.c = c.x - mid.x;
    xf.f = c.y - mid.y;
    xf
}

/// Inverse of `image_xf_from_params` (approximate for general affine transforms).
fn image_params(img: &BgImage) -> (f64, f64, bool, P) {
    let xf = img.xf;
    let det = xf.det();
    let mirror = det > 0.0; // normal images have det < 0 because pixel v points down
    let s = det.abs().sqrt();
    let rot = if mirror { (-xf.d).atan2(-xf.a) } else { xf.d.atan2(xf.a) }.to_degrees();
    let rot = (rot * 1e6).round() / 1e6;
    (s, rot, mirror, xf.apply(p(img.w / 2.0, img.h / 2.0)))
}

/// Path of `target` relative to directory `base` (with `..` where needed).
fn relative_path(base: &Path, target: &Path) -> Option<PathBuf> {
    let b = std::fs::canonicalize(base).unwrap_or_else(|_| base.to_path_buf());
    let t = std::fs::canonicalize(target).unwrap_or_else(|_| target.to_path_buf());
    if !b.is_absolute() || !t.is_absolute() {
        return None;
    }
    let bc: Vec<_> = b.components().collect();
    let tc: Vec<_> = t.components().collect();
    if bc.first() != tc.first() {
        return None; // different drive/root
    }
    let common = bc.iter().zip(tc.iter()).take_while(|(x, y)| x == y).count();
    let mut r = PathBuf::new();
    for _ in common..bc.len() {
        r.push("..");
    }
    for c in &tc[common..] {
        r.push(c.as_os_str());
    }
    Some(r)
}

/// Load an image file into an existing background image, keeping its alignment.
/// If the file has a different pixel size but the same aspect ratio (e.g. a
/// resized copy), the alignment is rescaled to match.
fn attach_image_file(ctx: &egui::Context, img: &mut BgImage, path: &Path) -> Result<Option<String>, String> {
    let (tex, w, h, tr) = load_texture(ctx, path)?;
    let mut note = None;
    if img.w > 0.0 && img.h > 0.0 && ((w - img.w).abs() > 0.5 || (h - img.h).abs() > 0.5) {
        let (sx, sy) = (img.w / w, img.h / h);
        if (sx - sy).abs() / sx.max(sy) < 0.01 {
            // new pixel (u', v') = old (u, v) / s  ->  xf' = xf ∘ scale(s)
            let s = Xf { a: sx, e: sy, ..Xf::ID };
            img.xf = img.xf.after(&s);
            note = Some(format!("'{}' has a different pixel size ({}×{} instead of {}×{}); alignment rescaled", img.name, w, h, img.w, img.h));
        } else {
            note = Some(format!(
                "'{}' has a different shape ({}×{} instead of {}×{}) — it may not be the same image; re-align it",
                img.name, w, h, img.w, img.h
            ));
        }
    }
    img.tex = Some(tex);
    img.trace = Some(tr);
    img.w = w;
    img.h = h;
    img.path = path.to_path_buf();
    img.name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    Ok(note)
}

fn load_texture(ctx: &egui::Context, path: &Path) -> Result<(egui::TextureHandle, f64, f64, crate::trace::TraceImage), String> {
    let img = image::open(path).map_err(|e| e.to_string())?;
    let (w, h) = (img.width() as f64, img.height() as f64);
    // A copy (at most 4096 px) kept for outline tracing.
    let timg = if img.width() > 4096 || img.height() > 4096 { img.resize(4096, 4096, image::imageops::FilterType::Triangle) } else { img.clone() };
    let trgba = timg.to_rgba8();
    let tr = crate::trace::TraceImage { w: trgba.width() as usize, h: trgba.height() as usize, rgba: trgba.into_raw() };
    const MAX: u32 = 8192;
    let img = if img.width() > MAX || img.height() > MAX {
        img.resize(MAX, MAX, image::imageops::FilterType::Triangle)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    let ci = egui::ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw());
    let tex = ctx.load_texture(path.display().to_string(), ci, egui::TextureOptions::LINEAR);
    Ok((tex, w, h, tr))
}

fn layer_combo(ui: &mut egui::Ui, s: &mut Shape, layers: &[Layer]) -> bool {
    let mut changed = false;
    let cur = layers.iter().find(|l| l.num == s.layer && l.dt == s.dt).map(|l| l.label()).unwrap_or(format!("{}/{}", s.layer, s.dt));
    egui::ComboBox::from_id_salt("shape_layer").selected_text(cur).show_ui(ui, |ui| {
        for l in layers {
            if ui.selectable_label(l.num == s.layer && l.dt == s.dt, l.label()).clicked() {
                s.layer = l.num;
                s.dt = l.dt;
                changed = true;
            }
        }
    });
    changed
}

fn num(ui: &mut egui::Ui, label: &str, v: &mut f64, speed: f64) -> bool {
    ui.label(label);
    let r = ui.add(egui::DragValue::new(v).speed(speed).max_decimals(4));
    ui.end_row();
    r.changed()
}

fn shape_editor(ui: &mut egui::Ui, s: &mut Shape, layers: &[Layer], grid: f64) -> bool {
    let sp = (grid * 0.1).max(1e-4);
    ui.label(egui::RichText::new(s.g.kind_name()).strong());
    let mut changed = layer_combo(ui, s, layers);
    egui::Grid::new("shape_grid").num_columns(2).show(ui, |ui| match &mut s.g {
        Geom::Rect { min, max } => {
            let mut x = min.x;
            let mut y = min.y;
            let mut w = max.x - min.x;
            let mut h = max.y - min.y;
            let mut cx = (min.x + max.x) / 2.0;
            let mut cy = (min.y + max.y) / 2.0;
            if num(ui, "left x", &mut x, sp) | num(ui, "bottom y", &mut y, sp) {
                *max = *max + p(x - min.x, y - min.y);
                *min = p(x, y);
                changed = true;
            } else if num(ui, "width", &mut w, sp) | num(ui, "height", &mut h, sp) {
                max.x = min.x + w.max(1e-6);
                max.y = min.y + h.max(1e-6);
                changed = true;
            } else if num(ui, "centre x", &mut cx, sp) | num(ui, "centre y", &mut cy, sp) {
                let d = p(cx, cy) - (*min + *max) * 0.5;
                *min = *min + d;
                *max = *max + d;
                changed = true;
            }
        }
        Geom::Circle { c, r, segs } => {
            changed |= num(ui, "centre x", &mut c.x, sp);
            changed |= num(ui, "centre y", &mut c.y, sp);
            changed |= num(ui, "radius", r, sp);
            ui.label("segments");
            changed |= ui.add(egui::DragValue::new(segs).range(8..=4096)).changed();
            ui.end_row();
        }
        Geom::Text { pos, text, height } => {
            ui.label("text");
            changed |= ui.text_edit_singleline(text).changed();
            ui.end_row();
            changed |= num(ui, "x", &mut pos.x, sp);
            changed |= num(ui, "y", &mut pos.y, sp);
            changed |= num(ui, "height", height, sp);
            ui.label(egui::RichText::new("GDS text labels are not exposed").weak());
            ui.end_row();
        }
        Geom::Path { pts, width } => {
            changed |= num(ui, "width", width, sp);
            changed |= vertex_list(ui, pts, sp);
        }
        Geom::Polygon { pts } => {
            ui.label(format!("{} vertices", pts.len()));
            ui.end_row();
            changed |= vertex_list(ui, pts, sp);
        }
    });
    changed
}

fn vertex_list(ui: &mut egui::Ui, pts: &mut [P], sp: f64) -> bool {
    let mut changed = false;
    for (k, q) in pts.iter_mut().enumerate().take(500) {
        ui.label(format!("#{}", k + 1));
        ui.horizontal(|ui| {
            changed |= ui.add(egui::DragValue::new(&mut q.x).speed(sp).max_decimals(4).prefix("x ")).changed();
            changed |= ui.add(egui::DragValue::new(&mut q.y).speed(sp).max_decimals(4).prefix("y ")).changed();
        });
        ui.end_row();
    }
    changed
}

fn ref_editor(ui: &mut egui::Ui, r: &mut CellRef, names: &[String], grid: f64, open: &mut bool) -> bool {
    let sp = (grid * 0.1).max(1e-4);
    let mut changed = false;
    ui.label(egui::RichText::new(if r.is_array() { "Cell array" } else { "Cell reference" }).strong());
    ui.horizontal(|ui| {
        egui::ComboBox::from_id_salt("ref_cell").selected_text(&r.cell).show_ui(ui, |ui| {
            for n in names {
                if ui.selectable_label(*n == r.cell, n).clicked() {
                    r.cell = n.clone();
                    changed = true;
                }
            }
        });
        if ui.button("Edit cell").clicked() {
            *open = true;
        }
    });
    egui::Grid::new("ref_grid").num_columns(2).show(ui, |ui| {
        changed |= num(ui, "origin x", &mut r.origin.x, sp);
        changed |= num(ui, "origin y", &mut r.origin.y, sp);
        changed |= num(ui, "rotation °", &mut r.rot, 1.0);
        ui.label("mirror (x-axis)");
        changed |= ui.checkbox(&mut r.mirror, "").changed();
        ui.end_row();
        changed |= num(ui, "magnification", &mut r.mag, 0.01);
        ui.label("columns");
        changed |= ui.add(egui::DragValue::new(&mut r.cols).range(1..=32767)).changed();
        ui.end_row();
        ui.label("rows");
        changed |= ui.add(egui::DragValue::new(&mut r.rows).range(1..=32767)).changed();
        ui.end_row();
        if r.is_array() {
            changed |= num(ui, "column pitch x", &mut r.col_pitch.x, sp);
            changed |= num(ui, "column pitch y", &mut r.col_pitch.y, sp);
            changed |= num(ui, "row pitch x", &mut r.row_pitch.x, sp);
            changed |= num(ui, "row pitch y", &mut r.row_pitch.y, sp);
        }
    });
    if r.mag <= 0.0 {
        r.mag = 1.0;
    }
    changed
}

const HELP: &str = "\
NAVIGATION
  Trackpad: two-finger scroll = pan, pinch = zoom
  Mouse: middle-drag = pan, Cmd+wheel = zoom
       (or enable View > Scroll wheel zooms)
  Space + drag = pan       F = fit to design

TOOLS
  V select   G move (base point -> destination)
  R rectangle   P polygon   W path (wire; width 0 = SPL)
  C circle   T text   M ruler   H pan   K trace image
  Polygon/path: click to add points; double-click,
  right-click or Enter to finish; Delete removes last point.
  Click the first point to close a polygon.

SELECTION & EDITING
  Click / shift-click / drag a box to select
  Drag selected items to move (snaps to grid)
  Arrow keys nudge by one grid step (shift = ×10)
  Merge / Subtract / Intersect / XOR, Grow / Shrink and
  Round corners are in the Properties panel (A = first
  shape you select). Tools menu: layer booleans,
  pattern generators, dose matrix, design rule check.
  Move to coordinates: Properties panel
  Q / E rotate 90°   Cmd+D duplicate   Cmd+G group into cell
  Cmd+C / Cmd+V copy & paste (also between cells)
  Cmd+Z / Shift+Cmd+Z undo & redo   Delete delete
  Double-click a cell reference to edit that cell
  Hold Option (Alt) while drawing to disable snapping
  S toggles grid snapping
  Type exact numbers in the Properties panel

BACKGROUND IMAGES
  Add an optical micrograph of your sample, then
  'Align with points…': click a feature on the image,
  then the matching point in the design (or type its
  coordinates). 2 points = rotation + scale + offset;
  3+ points give a least-squares fit with RMS error.

FILES
  Open / drag-and-drop: .masklab, .gds, .gds.gz, .oas
  (OASIS), .cif, .dxf, images (.png .jpg .tif)
  Export (File > Export as): GDSII as drawn, GDSII
  gzip (.gds.gz), OASIS, CIF, DXF, SVG picture.
  Export GDSII for Raith (Cmd+E) merges overlaps,
  splits holes, limits vertices and verifies the file.
  Every export is read back and checked where possible.
  Work is autosaved; after a crash you are offered
  recovery on the next start.";

impl eframe::App for App {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.clean_exit();
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Dropped files
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        for path in dropped {
            self.open_path(ctx, &path);
        }
        // Close handling
        if ctx.input(|i| i.viewport().close_requested()) && self.dirty && !self.allow_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.show_close_dialog = true;
        }
        self.shortcuts(ctx);
        self.menu_bar(ctx);
        self.toolbar(ctx);
        self.status_bar(ctx);
        self.left_panel(ctx);
        self.right_panel(ctx);
        egui::CentralPanel::default().frame(egui::Frame::default()).show(ctx, |ui| self.canvas(ui));
        self.dialogs(ctx);
        self.extra_dialogs(ctx);
        self.housekeeping(ctx);
        let title = format!(
            "MaskLab — {}{}",
            self.file_path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().to_string()).unwrap_or("untitled".into()),
            if self.dirty { " •" } else { "" }
        );
        if title != self.last_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn relative_paths() {
        let d = std::env::temp_dir().join(format!("ml_rel_{}", std::process::id()));
        std::fs::create_dir_all(d.join("proj")).unwrap();
        std::fs::create_dir_all(d.join("images/s1")).unwrap();
        std::fs::write(d.join("images/s1/a.png"), b"x").unwrap();
        std::fs::write(d.join("proj/b.png"), b"x").unwrap();
        let r = relative_path(&d.join("proj"), &d.join("images/s1/a.png")).unwrap();
        assert_eq!(r, PathBuf::from("../images/s1/a.png"));
        assert_eq!(relative_path(&d.join("proj"), &d.join("proj/b.png")).unwrap(), PathBuf::from("b.png"));
        assert!(d.join("proj").join(&r).is_file());
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn rescale_keeps_alignment() {
        // An image re-saved at half resolution must map the same features to the same place.
        let xf = Xf { a: 0.1, b: 0.02, c: -60.0, d: 0.02, e: -0.1, f: 45.0 };
        let (sx, sy) = (1200.0 / 600.0, 900.0 / 450.0);
        let xf2 = xf.after(&Xf { a: sx, e: sy, ..Xf::ID });
        let feature_old = p(800.0, 300.0);
        let feature_new = p(400.0, 150.0);
        assert!((xf.apply(feature_old) - xf2.apply(feature_new)).len() < 1e-12);
    }
}
