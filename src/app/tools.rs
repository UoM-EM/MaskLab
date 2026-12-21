//! Editing tools and dialogs: booleans, sizing, move-to, Raith export, DRC,
//! generators, dose matrix, flake tracing, DXF import, autosave, rulers, write fields.

use super::*;
use crate::boolean::{self, BoolOp};
use crate::generators::{self, GenKind, GenParams};
use crate::settings::{self, Settings};
use crate::{drc, dxf, raith, trace};
use std::time::{Instant, SystemTime};

pub(super) struct LayerBoolDlg {
    pub open: bool,
    pub a: usize,
    pub b: usize,
    pub op: BoolOp,
    pub out: usize,
    pub delete_inputs: bool,
}

pub(super) struct DoseDlg {
    pub open: bool,
    pub cols: u32,
    pub rows: u32,
    pub dx: f64,
    pub dy: f64,
    pub start_layer: u16,
    pub by_datatype: bool,
    pub start_dose: f64,
    pub step_dose: f64,
    pub labels: bool,
    pub label_h: f64,
    pub label_layer: usize,
}

pub(super) struct ExportReport {
    pub path: PathBuf,
    pub notes: Vec<String>,
    pub warnings: Vec<String>,
    pub verify: Result<String, String>,
}

pub(super) struct Extra {
    pub settings: Settings,
    pub settings_saved: Settings,
    pub settings_saved_at: Instant,
    pub keep_originals: bool,
    pub grow_amount: f64,
    pub grow_round: bool,
    pub fillet_r: f64,
    pub move_anchor: usize,
    pub move_to: P,
    pub move_base: Option<P>,
    pub layer_bool: LayerBoolDlg,
    pub export_open: bool,
    pub export_opts: raith::ExportOptions,
    pub export_only_current: bool,
    pub export_report: Option<ExportReport>,
    pub drc_open: bool,
    pub drc_params: drc::DrcParams,
    pub drc_use_wf: bool,
    pub drc_issues: Vec<drc::Issue>,
    pub drc_ran: bool,
    pub highlight: Option<BBox>,
    pub gen_open: bool,
    pub genp: GenParams,
    pub gen_at: P,
    pub gen_layer2: usize,
    pub dose: DoseDlg,
    pub arr_labels: bool,
    pub arr_label_h: f64,
    pub arr_label_layer: usize,
    pub arr_label_dx: f64,
    pub arr_label_dy: f64,
    pub dxf_open: bool,
    pub dxf_unit: usize,
    pub recovery: Vec<(PathBuf, SystemTime)>,
    pub rev: u64,
    pub autosaved_rev: u64,
    pub last_autosave: Instant,
}

impl Extra {
    pub fn new() -> Self {
        let s = Settings::load();
        Extra {
            settings_saved: s.clone(),
            settings: s,
            settings_saved_at: Instant::now(),
            keep_originals: false,
            grow_amount: 0.05,
            grow_round: false,
            fillet_r: 0.5,
            move_anchor: 0,
            move_to: p(0.0, 0.0),
            move_base: None,
            layer_bool: LayerBoolDlg { open: false, a: 0, b: 1, op: BoolOp::Difference, out: 0, delete_inputs: false },
            export_open: false,
            export_opts: raith::ExportOptions::default(),
            export_only_current: false,
            export_report: None,
            drc_open: false,
            drc_params: drc::DrcParams::default(),
            drc_use_wf: true,
            drc_issues: vec![],
            drc_ran: false,
            highlight: None,
            gen_open: false,
            genp: GenParams::default(),
            gen_at: p(0.0, 0.0),
            gen_layer2: 1,
            dose: DoseDlg {
                open: false,
                cols: 5,
                rows: 1,
                dx: 20.0,
                dy: 20.0,
                start_layer: 10,
                by_datatype: false,
                start_dose: 1.0,
                step_dose: 0.1,
                labels: true,
                label_h: 3.5,
                label_layer: 0,
            },
            arr_labels: false,
            arr_label_h: 3.5,
            arr_label_layer: 0,
            arr_label_dx: 0.0,
            arr_label_dy: -5.0,
            dxf_open: false,
            dxf_unit: 0,
            recovery: settings::orphaned_autosaves(),
            rev: 0,
            autosaved_rev: 0,
            last_autosave: Instant::now(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum ExportFmt {
    GdsPlain,
    GdsGz,
    Oasis,
    Cif,
    Dxf,
    Svg,
}

impl ExportFmt {
    pub const ALL: [ExportFmt; 6] = [ExportFmt::GdsPlain, ExportFmt::GdsGz, ExportFmt::Oasis, ExportFmt::Cif, ExportFmt::Dxf, ExportFmt::Svg];
    pub fn label(self) -> &'static str {
        match self {
            ExportFmt::GdsPlain => "GDSII, exactly as drawn (.gds)…",
            ExportFmt::GdsGz => "GDSII, gzip-compressed (.gds.gz)…",
            ExportFmt::Oasis => "OASIS (.oas)…",
            ExportFmt::Cif => "CIF (.cif)…",
            ExportFmt::Dxf => "DXF for CAD (.dxf)…",
            ExportFmt::Svg => "SVG picture of the current cell (.svg)…",
        }
    }
    fn ext(self) -> (&'static str, &'static str, &'static str) {
        match self {
            ExportFmt::GdsPlain => ("GDSII", "gds", "design.gds"),
            ExportFmt::GdsGz => ("Compressed GDSII", "gz", "design.gds.gz"),
            ExportFmt::Oasis => ("OASIS", "oas", "design.oas"),
            ExportFmt::Cif => ("CIF", "cif", "design.cif"),
            ExportFmt::Dxf => ("DXF", "dxf", "design.dxf"),
            ExportFmt::Svg => ("SVG", "svg", "design.svg"),
        }
    }
}

const ANCHORS: [&str; 5] = ["centre", "lower-left", "lower-right", "upper-left", "upper-right"];
const DXF_UNITS: [(&str, Option<f64>); 7] =
    [("Auto (from file)", None), ("nm", Some(1e-3)), ("µm", Some(1.0)), ("mm", Some(1000.0)), ("cm", Some(1e4)), ("inch", Some(25400.0)), ("mil", Some(25.4))];

fn anchor_point(b: &BBox, k: usize) -> P {
    match k {
        1 => b.min,
        2 => p(b.max.x, b.min.y),
        3 => p(b.min.x, b.max.y),
        4 => b.max,
        _ => b.center(),
    }
}

fn nice_step(target: f64) -> f64 {
    let pow = 10f64.powf(target.log10().floor());
    for m in [1.0, 2.0, 5.0, 10.0] {
        if m * pow >= target {
            return m * pow;
        }
    }
    10.0 * pow
}

fn layer_names(lib: &Library) -> Vec<String> {
    lib.layers.iter().map(|l| l.label()).collect()
}

fn layer_pick(ui: &mut egui::Ui, id: &str, idx: &mut usize, names: &[String]) {
    let cur = names.get(*idx).cloned().unwrap_or_default();
    egui::ComboBox::from_id_salt(id).selected_text(cur).width(150.0).show_ui(ui, |ui| {
        for (i, n) in names.iter().enumerate() {
            ui.selectable_value(idx, i, n);
        }
    });
}

impl App {
    // ------------------------------------------------------------ booleans

    /// Selected shapes as fillable contours, in selection order.
    fn selected_contours(&self) -> Vec<(Sel, (u16, u16), Vec<P>)> {
        self.sel
            .iter()
            .filter_map(|s| match s {
                Sel::Shape(i) => self.cell().shapes.get(*i).and_then(|sh| boolean::geom_contour(&sh.g).map(|c| (*s, (sh.layer, sh.dt), c))),
                Sel::Ref(_) => None,
            })
            .collect()
    }

    fn remove_shapes(&mut self, mut idx: Vec<usize>) {
        idx.sort_unstable_by(|a, b| b.cmp(a));
        idx.dedup();
        for i in idx {
            if i < self.cell().shapes.len() {
                self.cell_mut().shapes.remove(i);
            }
        }
    }

    fn add_polys(&mut self, key: (u16, u16), polys: Vec<Vec<P>>) -> Vec<Sel> {
        let mut out = vec![];
        for pts in polys {
            if pts.len() < 3 {
                continue;
            }
            let g = gds::as_rect(&pts).unwrap_or(Geom::Polygon { pts });
            self.cell_mut().shapes.push(Shape { layer: key.0, dt: key.1, g });
            out.push(Sel::Shape(self.cell().shapes.len() - 1));
        }
        out
    }

    pub(super) fn bool_selection(&mut self, op: BoolOp) {
        let items = self.selected_contours();
        let nrefs = self.sel.iter().filter(|s| matches!(s, Sel::Ref(_))).count();
        if items.is_empty() || (op != BoolOp::Union && items.len() < 2) {
            self.status = "Select at least two shapes (the first one you select is A, the rest are B)".into();
            return;
        }
        self.push_undo();
        let mut new_sel = vec![];
        let mut remove = vec![];
        let mut produced = 0;
        if op == BoolOp::Union {
            let mut by: BTreeMap<(u16, u16), Vec<Vec<P>>> = BTreeMap::new();
            for (s, k, c) in &items {
                by.entry(*k).or_default().push(c.clone());
                if let Sel::Shape(i) = s {
                    remove.push(*i);
                }
            }
            let mut results = vec![];
            for (k, polys) in by {
                results.push((k, boolean::regions_to_polys(&boolean::union_regions(&polys))));
            }
            if !self.x.keep_originals {
                self.remove_shapes(remove);
            }
            for (k, polys) in results {
                produced += polys.len();
                new_sel.extend(self.add_polys(k, polys));
            }
        } else {
            let (s0, key, a) = items[0].clone();
            let b: Vec<Vec<P>> = items[1..].iter().map(|x| x.2.clone()).collect();
            let res = boolean::regions_to_polys(&boolean::boolean_regions(&[a], &b, op));
            if let Sel::Shape(i) = s0 {
                remove.push(i);
            }
            for (s, _, _) in &items[1..] {
                if let Sel::Shape(i) = s {
                    remove.push(*i);
                }
            }
            if !self.x.keep_originals {
                self.remove_shapes(remove);
            }
            produced = res.len();
            new_sel = self.add_polys(key, res);
        }
        self.sel = new_sel;
        self.status = format!(
            "{}: {} result shape(s){}",
            op.label(),
            produced,
            if nrefs > 0 { "; cell references were ignored (flatten them first)" } else { "" }
        );
    }

    pub(super) fn grow_selection(&mut self, d: f64) {
        let items = self.selected_contours();
        if items.is_empty() {
            self.status = "Select shapes to grow or shrink".into();
            return;
        }
        self.push_undo();
        let mut by: BTreeMap<(u16, u16), Vec<Vec<P>>> = BTreeMap::new();
        let mut remove = vec![];
        for (s, k, c) in items {
            by.entry(k).or_default().push(c);
            if let Sel::Shape(i) = s {
                remove.push(i);
            }
        }
        let results: Vec<((u16, u16), Vec<Vec<P>>)> =
            by.into_iter().map(|(k, polys)| (k, boolean::regions_to_polys(&boolean::offset_regions(&polys, d, self.x.grow_round)))).collect();
        if !self.x.keep_originals {
            self.remove_shapes(remove);
        }
        let mut sel = vec![];
        for (k, polys) in results {
            sel.extend(self.add_polys(k, polys));
        }
        self.status = format!("{} by {} µm: {} shape(s)", if d >= 0.0 { "Grew" } else { "Shrank" }, d.abs(), sel.len());
        self.sel = sel;
    }

    pub(super) fn fillet_selection(&mut self, r: f64) {
        let targets: Vec<usize> = self
            .sel
            .iter()
            .filter_map(|s| if let Sel::Shape(i) = s { Some(*i) } else { None })
            .filter(|i| matches!(self.cell().shapes.get(*i).map(|s| &s.g), Some(Geom::Rect { .. }) | Some(Geom::Polygon { .. })))
            .collect();
        if targets.is_empty() {
            self.status = "Select rectangles or polygons to round".into();
            return;
        }
        self.push_undo();
        for i in targets {
            let pts = self.cell().shapes[i].g.outline();
            let rounded = generators::round_corners(&pts, r, 8);
            self.cell_mut().shapes[i].g = Geom::Polygon { pts: rounded };
        }
        self.status = format!("Rounded corners with radius {} µm", r);
    }

    pub(super) fn move_selection_to(&mut self) {
        let b = self.sel_bbox();
        if b.is_empty() {
            return;
        }
        let d = self.x.move_to - anchor_point(&b, self.x.move_anchor);
        self.transform_selection(Xf::translate(d));
        self.status = format!("Moved {} of selection to ({}, {})", ANCHORS[self.x.move_anchor], self.x.move_to.x, self.x.move_to.y);
    }

    pub(super) fn layer_boolean(&mut self) {
        let lb = &self.x.layer_bool;
        let (Some(la), Some(lbb), Some(lo)) = (self.lib.layers.get(lb.a), self.lib.layers.get(lb.b), self.lib.layers.get(lb.out)) else { return };
        let (ka, kb, ko) = ((la.num, la.dt), (lbb.num, lbb.dt), (lo.num, lo.dt));
        let (op, del) = (lb.op, lb.delete_inputs);
        let mut a = vec![];
        let mut b = vec![];
        let mut rm = vec![];
        for (i, s) in self.cell().shapes.iter().enumerate() {
            let k = (s.layer, s.dt);
            if k != ka && k != kb {
                continue;
            }
            if let Some(c) = boolean::geom_contour(&s.g) {
                if k == ka {
                    a.push(c.clone());
                }
                if k == kb {
                    b.push(c);
                }
                rm.push(i);
            }
        }
        if a.is_empty() && b.is_empty() {
            self.status = "Those layers have no shapes in this cell".into();
            return;
        }
        self.push_undo();
        let res = boolean::regions_to_polys(&boolean::boolean_regions(&a, &b, op));
        if del {
            self.remove_shapes(rm);
        }
        let n = res.len();
        self.sel = self.add_polys(ko, res);
        self.status = format!("Layer boolean {}: {} shape(s) on layer {}/{}", op.label(), n, ko.0, ko.1);
    }

    pub(super) fn shape_ops_ui(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.label(egui::RichText::new("Shape operations").strong());
        ui.label(egui::RichText::new("A = first shape selected, B = the others (shift-click to add)").weak().small());
        ui.horizontal_wrapped(|ui| {
            if ui.button("Merge").on_hover_text("Union of all selected shapes (per layer)").clicked() {
                self.bool_selection(BoolOp::Union);
            }
            if ui.button("Subtract").on_hover_text("A minus B").clicked() {
                self.bool_selection(BoolOp::Difference);
            }
            if ui.button("Intersect").on_hover_text("Area common to A and B").clicked() {
                self.bool_selection(BoolOp::Intersect);
            }
            if ui.button("XOR").on_hover_text("Area in A or B but not both").clicked() {
                self.bool_selection(BoolOp::Xor);
            }
        });
        ui.checkbox(&mut self.x.keep_originals, "keep original shapes");
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut self.x.grow_amount).speed(0.005).range(0.0..=1e5).suffix(" µm").max_decimals(4));
            if ui.button("Grow").clicked() {
                let d = self.x.grow_amount;
                self.grow_selection(d);
            }
            if ui.button("Shrink").clicked() {
                let d = -self.x.grow_amount;
                self.grow_selection(d);
            }
            ui.checkbox(&mut self.x.grow_round, "round");
        });
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut self.x.fillet_r).speed(0.01).range(0.0..=1e5).prefix("r ").suffix(" µm").max_decimals(4));
            if ui.button("Round corners").clicked() {
                let r = self.x.fillet_r;
                self.fillet_selection(r);
            }
        });
    }

    pub(super) fn move_to_ui(&mut self, ui: &mut egui::Ui) {
        ui.separator();
        ui.label(egui::RichText::new("Move to coordinates").strong());
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("anchor").selected_text(ANCHORS[self.x.move_anchor]).width(95.0).show_ui(ui, |ui| {
                for (i, a) in ANCHORS.iter().enumerate() {
                    ui.selectable_value(&mut self.x.move_anchor, i, *a);
                }
            });
            ui.label("to");
        });
        ui.horizontal(|ui| {
            ui.add(egui::DragValue::new(&mut self.x.move_to.x).speed(0.1).prefix("x ").max_decimals(4));
            ui.add(egui::DragValue::new(&mut self.x.move_to.y).speed(0.1).prefix("y ").max_decimals(4));
            if ui.button("Move to").clicked() {
                self.move_selection_to();
            }
        });
        if ui.small_button("use current position").clicked() {
            let b = self.sel_bbox();
            if !b.is_empty() {
                self.x.move_to = anchor_point(&b, self.x.move_anchor);
            }
        }
    }

    // ------------------------------------------------------- move tool

    pub(super) fn move_tool_click(&mut self, q: P) {
        if self.sel.is_empty() {
            self.status = "Move: select the items to move first (V), then press G".into();
            return;
        }
        match self.x.move_base {
            None => {
                self.x.move_base = Some(q);
                self.status = "Move: now click the destination point (Esc cancels)".into();
            }
            Some(b) => {
                let d = q - b;
                self.transform_selection(Xf::translate(d));
                self.x.move_base = None;
                self.status = format!("Moved by ({:.4}, {:.4}) µm", d.x, d.y);
            }
        }
    }

    // ------------------------------------------------------ labels / arrays

    fn label_shapes(&self, text: &str, at: P, h: f64, layer: usize) -> Vec<Shape> {
        let l = &self.lib.layers[layer.min(self.lib.layers.len() - 1)];
        font::text_rects(text, at, h).into_iter().map(|(a, b)| Shape { layer: l.num, dt: l.dt, g: Geom::Rect { min: a, max: b } }).collect()
    }

    /// Row letters (A, B, …, Z, AA, …) counted from the bottom row.
    fn row_name(j: u32) -> String {
        let mut j = j as i64;
        let mut s = String::new();
        loop {
            s.insert(0, (b'A' + (j % 26) as u8) as char);
            j = j / 26 - 1;
            if j < 0 {
                break;
            }
        }
        s
    }

    pub(super) fn add_array_labels(&mut self, cols: u32, rows: u32, dx: f64, dy: f64, origin_bbox: BBox) {
        let mut shapes = vec![];
        for i in 0..cols.max(1) {
            for j in 0..rows.max(1) {
                let name = format!("{}{}", Self::row_name(j), i + 1);
                let at = p(origin_bbox.min.x + i as f64 * dx + self.x.arr_label_dx, origin_bbox.min.y + j as f64 * dy + self.x.arr_label_dy);
                shapes.extend(self.label_shapes(&name, at, self.x.arr_label_h, self.x.arr_label_layer));
            }
        }
        let start = self.cell().shapes.len();
        let n = shapes.len();
        self.cell_mut().shapes.extend(shapes);
        self.sel.extend((start..start + n).map(Sel::Shape));
    }

    pub(super) fn make_dose_matrix(&mut self) {
        if self.sel.is_empty() {
            self.status = "Select the test structure (shapes and/or a cell reference) first".into();
            return;
        }
        // Flatten the selection into plain shapes.
        let map = self.lib.cell_map();
        let mut base: Vec<Shape> = vec![];
        for s in &self.sel {
            match self.get_item(*s) {
                Some(Item::Shape(sh)) => base.push(sh),
                Some(Item::Ref(r)) => {
                    if let Some(&ci) = map.get(&r.cell) {
                        for ix in r.instance_xfs() {
                            self.lib.flatten_into(ci, &ix, 0, &mut base);
                        }
                    }
                }
                None => {}
            }
        }
        base.retain(|s| !matches!(s.g, Geom::Text { .. }));
        if base.is_empty() {
            return;
        }
        let bb = base.iter().fold(BBox::empty(), |mut b, s| {
            b.union(&s.g.bbox());
            b
        });
        self.push_undo();
        self.delete_selection_no_undo();
        let d = &self.x.dose;
        let (cols, rows, dx, dy, start_layer, by_dt, d0, ds, labels, lh, ll) =
            (d.cols.max(1), d.rows.max(1), d.dx, d.dy, d.start_layer, d.by_datatype, d.start_dose, d.step_dose, d.labels, d.label_h, d.label_layer);
        let mut table = vec![];
        let mut new_sel = vec![];
        let first_layer = base[0].layer;
        for j in 0..rows {
            for i in 0..cols {
                let k = (j * cols + i) as u16;
                let off = p(i as f64 * dx, j as f64 * dy);
                let (ln, dt) = if by_dt { (first_layer, k) } else { (start_layer + k, 0) };
                let dose = d0 + ds * k as f64;
                let li = self.lib.ensure_layer(ln, dt);
                if self.lib.layers[li].name.starts_with('L') || self.lib.layers[li].name.starts_with("Dose") {
                    self.lib.layers[li].name = format!("Dose {:.3}", dose);
                }
                table.push(format!("layer {}/{} -> dose factor {:.3}", ln, dt, dose));
                for s in &base {
                    let g = s.g.transformed(&Xf::translate(off));
                    self.cell_mut().shapes.push(Shape { layer: ln, dt, g });
                    new_sel.push(Sel::Shape(self.cell().shapes.len() - 1));
                }
                if labels {
                    let txt = format!("{:.2}", dose);
                    let at = p(bb.min.x + off.x, bb.min.y + off.y - lh * 1.6);
                    let ls = self.label_shapes(&txt, at, lh, ll);
                    for s in ls {
                        self.cell_mut().shapes.push(s);
                        new_sel.push(Sel::Shape(self.cell().shapes.len() - 1));
                    }
                }
            }
        }
        self.sel = new_sel;
        self.lib.layers.sort_by_key(|l| (l.num, l.dt));
        let hi = if by_dt { 0 } else { start_layer as u32 + cols * rows - 1 };
        self.status = format!(
            "Dose matrix: {}×{} copies. Set the dose factors in the Raith software: {}{}",
            cols,
            rows,
            table.first().cloned().unwrap_or_default(),
            if table.len() > 1 { format!(" … {}", table.last().unwrap()) } else { String::new() }
        );
        if hi > 63 {
            self.status += "  (warning: layers above 63)";
        }
    }

    fn delete_selection_no_undo(&mut self) {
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
        self.sel.clear();
    }

    // ----------------------------------------------------------- generators

    pub(super) fn generate_at(&mut self, at: P) {
        let out = generators::generate(&self.x.genp, at);
        if out.is_empty() {
            return;
        }
        self.push_undo();
        let (l1n, l1d) = self.active_key();
        let l2 = self.lib.layers.get(self.x.gen_layer2).map(|l| (l.num, l.dt)).unwrap_or((l1n, l1d));
        let start = self.cell().shapes.len();
        for (second, g) in out {
            let (layer, dt) = if second { l2 } else { (l1n, l1d) };
            self.cell_mut().shapes.push(Shape { layer, dt, g });
        }
        let end = self.cell().shapes.len();
        self.sel = (start..end).map(Sel::Shape).collect();
        self.status = format!("{} placed at ({:.3}, {:.3})", self.x.genp.kind.label(), at.x, at.y);
    }

    // --------------------------------------------------------------- tracing

    pub(super) fn trace_at(&mut self, w: P) {
        let order: Vec<usize> = self.sel_image.into_iter().chain((0..self.images.len()).rev()).collect();
        for i in order {
            let Some(img) = self.images.get(i) else { continue };
            if !img.visible || img.trace.is_none() {
                continue;
            }
            let u = img.xf.inverse().apply(w);
            if u.x < 0.0 || u.y < 0.0 || u.x >= img.w || u.y >= img.h {
                continue;
            }
            let t = img.trace.as_ref().unwrap();
            let f = t.w as f64 / img.w; // trace px per original px
            let seed = ((u.x * f) as usize, (u.y * f) as usize);
            let tol = self.x.settings.trace_tol;
            let simp = self.x.settings.trace_simplify;
            match trace::trace(t, seed, tol, simp, t.w * t.h / 2) {
                Ok(r) => {
                    let xf = img.xf;
                    let pts: Vec<P> = r.outline.iter().map(|q| xf.apply(p(q.x / f, q.y / f))).collect();
                    let mut pts = boolean::clean(&pts);
                    if signed_area(&pts) < 0.0 {
                        pts.reverse();
                    }
                    if pts.len() < 3 {
                        self.status = "Trace produced no outline".into();
                        return;
                    }
                    let n = pts.len();
                    let area = signed_area(&pts).abs();
                    self.add_shape(Geom::Polygon { pts });
                    self.status = format!(
                        "Traced outline: {} vertices, area {:.2} µm² ({} px). Adjust tolerance in the image panel and undo/redo if needed.",
                        n, area, r.pixels
                    );
                }
                Err(e) => self.status = format!("Trace: {}", e),
            }
            return;
        }
        self.status = "Trace: click on a visible background image".into();
    }

    // ------------------------------------------------------------ export

    pub(super) fn do_export_raith(&mut self) {
        let mut opts = self.x.export_opts.clone();
        opts.only_cell = if self.x.export_only_current { Some(self.cell().name.clone()) } else { None };
        let Some(path) = rfd::FileDialog::new().add_filter("GDSII", &["gds"]).set_file_name("design.gds").save_file() else { return };
        let (out, rep) = raith::prepare(&self.lib, &opts);
        let res = gds::write(&out).and_then(|bytes| {
            settings::write_atomic(&path, &bytes, true).map_err(|e| e.to_string())?;
            Ok(bytes)
        });
        match res {
            Ok(bytes) => {
                let verify = raith::verify(&out, &bytes);
                self.status = format!("Exported {}", path.display());
                self.x.export_report = Some(ExportReport { path, notes: rep.notes, warnings: rep.warnings, verify });
                self.x.export_open = false;
            }
            Err(e) => self.status = format!("Export failed: {}", e),
        }
    }

    pub(super) fn do_export_plain(&mut self) {
        let Some(path) = rfd::FileDialog::new().add_filter("GDSII", &["gds"]).set_file_name("design.gds").save_file() else { return };
        match gds::write(&self.lib) {
            Ok(bytes) => {
                if let Err(e) = settings::write_atomic(&path, &bytes, true) {
                    self.status = format!("Export failed: {}", e);
                    return;
                }
                let verify = raith::verify(&self.lib, &bytes);
                self.x.export_report =
                    Some(ExportReport { path, notes: vec!["Exported exactly as drawn (no Raith clean-up)".into()], warnings: vec![], verify });
            }
            Err(e) => self.status = format!("Export failed: {}", e),
        }
    }

    pub(super) fn export_format(&mut self, f: ExportFmt) {
        let (fname, ext, default) = f.ext();
        let Some(path) = rfd::FileDialog::new().add_filter(fname, &[ext]).set_file_name(default).save_file() else { return };
        let mut notes = vec![];
        let result: Result<(Vec<u8>, Result<String, String>), String> = (|| {
            Ok(match f {
                ExportFmt::GdsPlain => {
                    let b = gds::write(&self.lib)?;
                    let v = raith::verify(&self.lib, &b);
                    notes.push("GDSII exactly as drawn (no Raith clean-up); 1 nm database unit".to_string());
                    (b, v)
                }
                ExportFmt::GdsGz => {
                    let raw = gds::write(&self.lib)?;
                    let b = gds::gzip(&raw)?;
                    let v = raith::verify(&self.lib, &b);
                    notes.push(format!("gzip-compressed GDSII: {} KB (uncompressed {} KB). Decompress before loading on tools that don't read .gz.", b.len() / 1024, raw.len() / 1024));
                    (b, v)
                }
                ExportFmt::Oasis => {
                    let b = crate::oasis::write(&self.lib)?;
                    let v = crate::oasis::read(&b).map_err(|e| format!("Re-reading failed: {}", e)).and_then(|(back, _)| raith::compare(&self.lib, &back));
                    notes.push("OASIS with a 1 nm grid; each cell compressed; circles stored as true circles; text heights are not part of OASIS".to_string());
                    let odd = self.lib.cells.iter().flat_map(|c| c.shapes.iter()).filter(|s| matches!(s.g, Geom::Path { width, .. } if ((width * 1000.0).round() as i64) % 2 == 1)).count();
                    if odd > 0 {
                        notes.push(format!("{} path(s) have an odd width in nm; OASIS stores half-widths, so they were rounded down by 1 nm", odd));
                    }
                    (b, v)
                }
                ExportFmt::Cif => {
                    let txt = crate::cif::write(&self.lib);
                    let v = crate::cif::read(&txt).map(|_| "CIF re-read OK".to_string());
                    notes.push("CIF uses 0.01 µm units; magnified references cannot be expressed in CIF".to_string());
                    (txt.into_bytes(), v)
                }
                ExportFmt::Dxf => {
                    let txt = dxf::write(&self.lib);
                    let v = dxf::read(&txt, None).map(|(back, _)| format!("DXF re-read OK ({} cells)", back.cells.len()));
                    notes.push("DXF in µm ($INSUNITS = 13); cells are blocks, layer names are the GDS layer numbers".to_string());
                    (txt.into_bytes(), v)
                }
                ExportFmt::Svg => {
                    let txt = crate::svg::write(&self.lib, self.cur, true);
                    notes.push(format!("SVG of cell '{}' (flattened, visible layers, y axis up, 1 unit = 1 µm)", self.cell().name));
                    (txt.into_bytes(), Ok("SVG written".to_string()))
                }
            })
        })();
        match result {
            Ok((bytes, verify)) => match settings::write_atomic(&path, &bytes, true) {
                Ok(()) => {
                    self.status = format!("Exported {}", path.display());
                    self.x.export_report = Some(ExportReport { path, notes, warnings: vec![], verify });
                }
                Err(e) => self.status = format!("Export failed: {}", e),
            },
            Err(e) => self.status = format!("Export failed: {}", e),
        }
    }

    pub(super) fn import_dxf(&mut self, path: &Path, unit: Option<f64>) {
        match std::fs::read(path).map_err(|e| e.to_string()).and_then(|b| dxf::read(&String::from_utf8_lossy(&b), unit)) {
            Ok((lib, note)) => {
                let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                self.load_library(lib, &name);
                self.file_path = None;
                self.status = format!("{} — {}", self.status, note);
            }
            Err(e) => self.status = format!("DXF import failed: {}", e),
        }
    }

    // --------------------------------------------------- autosave & settings

    pub(super) fn housekeeping(&mut self, ctx: &egui::Context) {
        // settings
        let s = &mut self.x.settings;
        s.grid = self.grid;
        s.snap_grid = self.snap_grid;
        s.snap_vertex = self.snap_vertex;
        s.show_grid = self.show_grid;
        s.scroll_zooms = self.scroll_zooms;
        if self.x.settings != self.x.settings_saved && self.x.settings_saved_at.elapsed().as_secs_f32() > 2.0 {
            self.x.settings.save();
            self.x.settings_saved = self.x.settings.clone();
            self.x.settings_saved_at = Instant::now();
        }
        // autosave
        if self.dirty && self.x.rev != self.x.autosaved_rev && self.x.last_autosave.elapsed().as_secs() >= self.x.settings.autosave_secs.max(15) {
            if let Ok(txt) = self.project_json() {
                let _ = settings::write_atomic(&settings::autosave_path(), txt.as_bytes(), false);
            }
            self.x.autosaved_rev = self.x.rev;
            self.x.last_autosave = Instant::now();
        }
        ctx.request_repaint_after(std::time::Duration::from_secs(5));
    }

    pub(super) fn clean_exit(&mut self) {
        self.x.settings.save();
        let _ = std::fs::remove_file(settings::autosave_path());
    }

    // ----------------------------------------------------------- drawing

    pub(super) fn draw_write_fields(&self, painter: &egui::Painter, view: &View) {
        if !self.x.settings.show_wf || self.x.settings.wf_size <= 0.0 {
            return;
        }
        let wf = self.x.settings.wf_size;
        let o = p(self.x.settings.wf_origin.0, self.x.settings.wf_origin.1);
        if wf * view.scale < 6.0 {
            return;
        }
        let wb = view.world_box();
        let (x0, x1) = (((wb.min.x - o.x) / wf).floor() as i64, ((wb.max.x - o.x) / wf).ceil() as i64);
        let (y0, y1) = (((wb.min.y - o.y) / wf).floor() as i64, ((wb.max.y - o.y) / wf).ceil() as i64);
        if x1 - x0 > 300 || y1 - y0 > 300 {
            return;
        }
        let st = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 150, 40, 150));
        for i in x0..=x1 {
            let sx = view.to_screen(p(o.x + i as f64 * wf, 0.0)).x;
            painter.extend(egui::Shape::dashed_line(&[Pos2::new(sx, view.rect.top()), Pos2::new(sx, view.rect.bottom())], st, 6.0, 4.0));
        }
        for j in y0..=y1 {
            let sy = view.to_screen(p(0.0, o.y + j as f64 * wf)).y;
            painter.extend(egui::Shape::dashed_line(&[Pos2::new(view.rect.left(), sy), Pos2::new(view.rect.right(), sy)], st, 6.0, 4.0));
        }
    }

    pub(super) fn draw_rulers(&self, painter: &egui::Painter, view: &View, hover: Option<P>) {
        if !self.x.settings.show_rulers {
            return;
        }
        let r = view.rect;
        let (th, lw) = (20.0f32, 46.0f32);
        let bg = Color32::from_rgba_unmultiplied(28, 28, 30, 235);
        let fg = Color32::from_gray(170);
        let top = Rect::from_min_max(r.min, Pos2::new(r.max.x, r.min.y + th));
        let left = Rect::from_min_max(Pos2::new(r.min.x, r.min.y + th), Pos2::new(r.min.x + lw, r.max.y));
        painter.rect_filled(top, 0.0, bg);
        painter.rect_filled(left, 0.0, bg);
        let major = nice_step(90.0 / view.scale);
        let minor = major / if (major / 10f64.powf(major.log10().floor()) - 2.0).abs() < 1e-9 { 4.0 } else { 5.0 };
        let wb = view.world_box();
        let font = FontId::monospace(10.0);
        let label = |v: f64| -> String {
            let a = major.abs();
            if a >= 1000.0 {
                trim_num(v / 1000.0, 3) + "mm"
            } else if a < 1.0 {
                trim_num(v, 4)
            } else {
                trim_num(v, 2)
            }
        };
        // top ruler (x)
        let (i0, i1) = ((wb.min.x / minor).floor() as i64, (wb.max.x / minor).ceil() as i64);
        if i1 - i0 < 2000 {
            for i in i0..=i1 {
                let x = i as f64 * minor;
                let sx = view.to_screen(p(x, 0.0)).x;
                if sx < r.min.x + lw {
                    continue;
                }
                let is_major = ((x / major).round() * major - x).abs() < minor * 0.01;
                let len = if is_major { 9.0 } else { 4.0 };
                painter.line_segment([Pos2::new(sx, top.max.y - len), Pos2::new(sx, top.max.y)], Stroke::new(1.0_f32, fg));
                if is_major {
                    painter.text(Pos2::new(sx + 2.0, top.min.y + 1.0), Align2::LEFT_TOP, label(x), font.clone(), fg);
                }
            }
        }
        // left ruler (y)
        let (j0, j1) = ((wb.min.y / minor).floor() as i64, (wb.max.y / minor).ceil() as i64);
        if j1 - j0 < 2000 {
            for j in j0..=j1 {
                let y = j as f64 * minor;
                let sy = view.to_screen(p(0.0, y)).y;
                if sy < r.min.y + th {
                    continue;
                }
                let is_major = ((y / major).round() * major - y).abs() < minor * 0.01;
                let len = if is_major { 9.0 } else { 4.0 };
                painter.line_segment([Pos2::new(left.max.x - len, sy), Pos2::new(left.max.x, sy)], Stroke::new(1.0_f32, fg));
                if is_major {
                    painter.text(Pos2::new(left.min.x + 2.0, sy - 1.0), Align2::LEFT_BOTTOM, label(y), font.clone(), fg);
                }
            }
        }
        // cursor markers
        if let Some(h) = hover {
            let s = view.to_screen(h);
            let c = Color32::from_rgb(255, 210, 60);
            if s.x > left.max.x {
                painter.line_segment([Pos2::new(s.x, top.min.y), Pos2::new(s.x, top.max.y)], Stroke::new(1.0_f32, c));
            }
            if s.y > top.max.y {
                painter.line_segment([Pos2::new(left.min.x, s.y), Pos2::new(left.max.x, s.y)], Stroke::new(1.0_f32, c));
            }
        }
        let corner = Rect::from_min_size(r.min, Vec2::new(lw, th));
        painter.rect_filled(corner, 0.0, Color32::from_gray(40));
        painter.text(corner.center(), Align2::CENTER_CENTER, if major >= 1000.0 { "mm" } else { "µm" }, FontId::proportional(11.0), fg);
    }

    pub(super) fn draw_tool_previews(&self, painter: &egui::Painter, view: &View, snapped: Option<P>, bbs: &[BBox], map: &HashMap<String, usize>) {
        let ghost = Stroke::new(1.0_f32, Color32::from_rgb(120, 220, 255));
        // Move tool: rubber band + ghost of the selection
        if let (Tool::Move, Some(base), Some(h)) = (self.tool, self.x.move_base, snapped) {
            let d = h - base;
            painter.line_segment([view.to_screen(base), view.to_screen(h)], ghost);
            painter.circle_stroke(view.to_screen(base), 4.0, ghost);
            for s in &self.sel {
                let outline: Vec<P> = match self.get_item(*s) {
                    Some(Item::Shape(sh)) => sh.g.outline(),
                    Some(Item::Ref(r)) => map.get(&r.cell).map(|&ci| {
                        let b = r.bbox(&bbs[ci]);
                        vec![b.min, p(b.max.x, b.min.y), b.max, p(b.min.x, b.max.y)]
                    }).unwrap_or_default(),
                    None => vec![],
                };
                if outline.len() >= 2 {
                    painter.add(egui::Shape::closed_line(outline.iter().map(|q| view.to_screen(*q + d)).collect(), ghost));
                }
            }
            painter.text(
                view.to_screen(h) + Vec2::new(10.0, 10.0),
                Align2::LEFT_TOP,
                format!("Δ {} , {}", fmt_len(d.x), fmt_len(d.y)),
                FontId::monospace(12.0),
                ghost.color,
            );
        }
        // Generator: ghost at cursor
        if let (Tool::Generate, Some(h)) = (self.tool, snapped) {
            for (_, g) in generators::generate(&self.x.genp, h) {
                let o = g.outline();
                if o.len() >= 2 {
                    painter.add(egui::Shape::closed_line(o.iter().map(|q| view.to_screen(*q)).collect(), ghost));
                }
            }
        }
        // DRC markers
        let mk = Color32::from_rgb(255, 60, 200);
        for is in &self.x.drc_issues {
            if is.at.is_empty() {
                continue;
            }
            let r = Rect::from_two_pos(view.to_screen(is.at.min), view.to_screen(is.at.max)).expand(3.0);
            let r = if r.width() < 10.0 || r.height() < 10.0 { Rect::from_center_size(r.center(), r.size().max(Vec2::splat(10.0))) } else { r };
            painter.add(egui::Shape::closed_line(vec![r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom()], Stroke::new(1.5_f32, mk)));
        }
        if let Some(b) = self.x.highlight {
            let r = Rect::from_two_pos(view.to_screen(b.min), view.to_screen(b.max)).expand(8.0);
            painter.circle_stroke(r.center(), r.size().max_elem() / 2.0 + 6.0, Stroke::new(2.0_f32, Color32::YELLOW));
        }
    }

    pub(super) fn zoom_to(&mut self, b: BBox) {
        if b.is_empty() {
            return;
        }
        self.center = b.center();
        let span = b.w().max(b.h()).max(0.05);
        self.scale = (300.0 / span).clamp(1e-6, 1e7);
        self.x.highlight = Some(b);
    }

    // ------------------------------------------------------------ dialogs

    pub(super) fn extra_dialogs(&mut self, ctx: &egui::Context) {
        let names = layer_names(&self.lib);
        // Layer boolean
        if self.x.layer_bool.open {
            let mut open = true;
            let mut go = false;
            egui::Window::new("Layer boolean").open(&mut open).resizable(false).show(ctx, |ui| {
                let lb = &mut self.x.layer_bool;
                ui.label("Applies to every shape on the chosen layers in the current cell.");
                egui::Grid::new("lbool").num_columns(2).show(ui, |ui| {
                    ui.label("Layer A");
                    layer_pick(ui, "lb_a", &mut lb.a, &names);
                    ui.end_row();
                    ui.label("Operation");
                    egui::ComboBox::from_id_salt("lb_op").selected_text(lb.op.label()).show_ui(ui, |ui| {
                        for op in [BoolOp::Union, BoolOp::Difference, BoolOp::Intersect, BoolOp::Xor] {
                            ui.selectable_value(&mut lb.op, op, op.label());
                        }
                    });
                    ui.end_row();
                    ui.label("Layer B");
                    layer_pick(ui, "lb_b", &mut lb.b, &names);
                    ui.end_row();
                    ui.label("Result on");
                    layer_pick(ui, "lb_o", &mut lb.out, &names);
                    ui.end_row();
                });
                ui.checkbox(&mut lb.delete_inputs, "delete the input shapes");
                if ui.button("Run").clicked() {
                    go = true;
                }
            });
            if go {
                self.layer_boolean();
            }
            self.x.layer_bool.open = open;
        }
        // Raith export
        if self.x.export_open {
            let mut open = true;
            let mut go = false;
            let mut plain = false;
            egui::Window::new("Export GDSII for Raith").open(&mut open).resizable(false).show(ctx, |ui| {
                let o = &mut self.x.export_opts;
                ui.checkbox(&mut o.merge_overlaps, "Merge overlapping shapes on each layer (avoids double exposure)");
                ui.checkbox(&mut o.flatten, "Flatten hierarchy (also merges overlaps between cell references)");
                ui.checkbox(&mut o.split_holes, "Split shapes with holes into hole-free pieces");
                ui.checkbox(&mut o.expand_rotated_arrays, "Expand rotated / mirrored arrays into single references");
                ui.horizontal(|ui| {
                    ui.label("Max vertices per polygon");
                    ui.add(egui::DragValue::new(&mut o.max_vertices).range(4..=8190));
                    if ui.small_button("199").clicked() {
                        o.max_vertices = 199;
                    }
                    if ui.small_button("8190").clicked() {
                        o.max_vertices = 8190;
                    }
                });
                ui.checkbox(&mut self.x.export_only_current, "Only the current cell and the cells it uses");
                ui.label(egui::RichText::new("Units: 1 nm database grid (user unit 1 µm). Circles are exported as polygons. Zero-width paths become single-pixel lines. The written file is read back and checked.").weak().small());
                ui.horizontal(|ui| {
                    if ui.button("Export…").clicked() {
                        go = true;
                    }
                    if ui.button("Export exactly as drawn…").clicked() {
                        plain = true;
                    }
                });
            });
            self.x.export_open = open;
            if go {
                self.do_export_raith();
            }
            if plain {
                self.do_export_plain();
                self.x.export_open = false;
            }
        }
        if self.x.export_report.is_some() {
            let mut open = true;
            let rep = self.x.export_report.as_ref().unwrap();
            egui::Window::new("Export report").open(&mut open).default_width(480.0).show(ctx, |ui| {
                ui.label(format!("File: {}", rep.path.display()));
                match &rep.verify {
                    Ok(s) => ui.colored_label(Color32::from_rgb(120, 220, 160), format!("OK: {}", s)),
                    Err(e) => ui.colored_label(Color32::from_rgb(255, 110, 110), format!("Problem: {}", e)),
                };
                for w in &rep.warnings {
                    ui.colored_label(Color32::from_rgb(255, 200, 90), format!("Warning: {}", w));
                }
                for n in &rep.notes {
                    ui.label(format!("• {}", n));
                }
            });
            if !open {
                self.x.export_report = None;
            }
        }
        // DRC
        if self.x.drc_open {
            let mut open = true;
            let mut run = false;
            let mut zoom: Option<BBox> = None;
            egui::Window::new("Design rule check").open(&mut open).default_width(420.0).show(ctx, |ui| {
                let d = &mut self.x.drc_params;
                egui::Grid::new("drcp").num_columns(2).show(ui, |ui| {
                    ui.label("Minimum width");
                    ui.add(egui::DragValue::new(&mut d.min_width).speed(0.005).range(0.0..=1e4).suffix(" µm").max_decimals(4));
                    ui.end_row();
                    ui.label("Minimum spacing");
                    ui.add(egui::DragValue::new(&mut d.min_space).speed(0.005).range(0.0..=1e4).suffix(" µm").max_decimals(4));
                    ui.end_row();
                    ui.label("Sharpest angle");
                    ui.add(egui::DragValue::new(&mut d.min_angle_deg).speed(0.5).range(0.0..=179.0).suffix("°"));
                    ui.end_row();
                    ui.label("Max vertices");
                    ui.add(egui::DragValue::new(&mut d.max_vertices).range(4..=8190));
                    ui.end_row();
                });
                ui.checkbox(&mut self.x.drc_use_wf, format!("Flag shapes crossing write-field boundaries ({} µm fields)", self.x.settings.wf_size));
                if ui.button("Run check on current cell").clicked() {
                    run = true;
                }
                if self.x.drc_ran {
                    ui.separator();
                    if self.x.drc_issues.is_empty() {
                        ui.colored_label(Color32::from_rgb(120, 220, 160), "No problems found");
                    } else {
                        ui.label(format!("{} issue(s) — magenta boxes on the canvas", self.x.drc_issues.len()));
                        let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
                        for is in &self.x.drc_issues {
                            *counts.entry(is.kind).or_default() += 1;
                        }
                        let summary: Vec<String> = counts.iter().map(|(k, n)| format!("{} × {}", n, k)).collect();
                        ui.label(egui::RichText::new(summary.join("   ")).strong());
                        egui::ScrollArea::vertical().max_height(300.0).show(ui, |ui| {
                            for is in &self.x.drc_issues {
                                ui.horizontal(|ui| {
                                    if !is.at.is_empty() && ui.small_button("show").clicked() {
                                        zoom = Some(is.at);
                                    }
                                    ui.label(format!("{} (layer {}/{}): {}", is.kind, is.layer.0, is.layer.1, is.detail));
                                });
                            }
                        });
                        if ui.button("Clear markers").clicked() {
                            self.x.drc_issues.clear();
                            self.x.drc_ran = false;
                        }
                    }
                }
            });
            if run {
                let mut prm = self.x.drc_params.clone();
                prm.write_field = if self.x.drc_use_wf { Some((self.x.settings.wf_size, p(self.x.settings.wf_origin.0, self.x.settings.wf_origin.1))) } else { None };
                self.x.drc_issues = drc::run(&self.lib, self.cur, &prm, 2000);
                self.x.drc_ran = true;
                self.status = format!("Design rule check: {} issue(s)", self.x.drc_issues.len());
            }
            if let Some(b) = zoom {
                self.zoom_to(b);
            }
            if !open {
                self.x.drc_issues.clear();
                self.x.drc_ran = false;
                self.x.highlight = None;
            }
            self.x.drc_open = open;
        }
        // Generators
        if self.x.gen_open {
            let mut open = true;
            let mut create = false;
            let mut place = false;
            egui::Window::new("Pattern generators").open(&mut open).default_width(330.0).show(ctx, |ui| {
                let g = &mut self.x.genp;
                egui::ComboBox::from_id_salt("genkind").selected_text(g.kind.label()).width(260.0).show_ui(ui, |ui| {
                    for k in GenKind::ALL {
                        ui.selectable_value(&mut g.kind, k, k.label());
                    }
                });
                let dv = |ui: &mut egui::Ui, label: &str, v: &mut f64| {
                    ui.label(label);
                    ui.add(egui::DragValue::new(v).speed(0.05).max_decimals(4));
                    ui.end_row();
                };
                egui::Grid::new("genp").num_columns(2).show(ui, |ui| match g.kind {
                    GenKind::Cross => {
                        dv(ui, "size (µm)", &mut g.size);
                        dv(ui, "arm width", &mut g.arm_width);
                    }
                    GenKind::SquareMarker => dv(ui, "size (µm)", &mut g.size),
                    GenKind::MarkerSet => {
                        dv(ui, "marker size", &mut g.size);
                        dv(ui, "arm width", &mut g.arm_width);
                        dv(ui, "pitch x", &mut g.marker_pitch_x);
                        dv(ui, "pitch y", &mut g.marker_pitch_y);
                        ui.label("squares instead of crosses");
                        ui.checkbox(&mut g.marker_square, "");
                        ui.end_row();
                    }
                    GenKind::Ring | GenKind::Arc => {
                        dv(ui, "inner radius", &mut g.r_in);
                        dv(ui, "outer radius", &mut g.r_out);
                        if g.kind == GenKind::Arc {
                            dv(ui, "start angle °", &mut g.start_deg);
                            dv(ui, "end angle °", &mut g.end_deg);
                        }
                        ui.label("segments / 360°");
                        ui.add(egui::DragValue::new(&mut g.segs).range(8..=4096));
                        ui.end_row();
                    }
                    GenKind::PadTaper => {
                        dv(ui, "pad width", &mut g.pad_w);
                        dv(ui, "pad height", &mut g.pad_h);
                        dv(ui, "taper length", &mut g.taper_len);
                        dv(ui, "lead width", &mut g.lead_w);
                        dv(ui, "lead length", &mut g.lead_len);
                        dv(ui, "direction °", &mut g.angle_deg);
                    }
                    GenKind::RoundedRect => {
                        dv(ui, "width", &mut g.rr_w);
                        dv(ui, "height", &mut g.rr_h);
                        dv(ui, "corner radius", &mut g.radius);
                    }
                    GenKind::Vernier => {
                        ui.label("lines");
                        ui.add(egui::DragValue::new(&mut g.v_lines).range(3..=101));
                        ui.end_row();
                        dv(ui, "line width", &mut g.v_width);
                        dv(ui, "main pitch", &mut g.v_pitch);
                        dv(ui, "vernier step", &mut g.v_step);
                        dv(ui, "line length", &mut g.v_len);
                    }
                    GenKind::Resolution => {
                        ui.label("line widths (µm)");
                        ui.text_edit_singleline(&mut g.widths);
                        ui.end_row();
                        ui.label("lines per grating");
                        ui.add(egui::DragValue::new(&mut g.lines).range(1..=100));
                        ui.end_row();
                        dv(ui, "line length", &mut g.line_len);
                    }
                });
                if g.kind == GenKind::Vernier {
                    ui.horizontal(|ui| {
                        ui.label("vernier scale on");
                        layer_pick(ui, "gen_l2", &mut self.x.gen_layer2, &names);
                    });
                    ui.label(egui::RichText::new("Main scale goes on the active layer.").weak().small());
                } else {
                    ui.label(egui::RichText::new("Shapes go on the active layer.").weak().small());
                }
                ui.horizontal(|ui| {
                    if ui.button("Place by clicking").clicked() {
                        place = true;
                    }
                    ui.label("or at");
                    ui.add(egui::DragValue::new(&mut self.x.gen_at.x).speed(0.1).prefix("x ").max_decimals(4));
                    ui.add(egui::DragValue::new(&mut self.x.gen_at.y).speed(0.1).prefix("y ").max_decimals(4));
                    if ui.button("Create").clicked() {
                        create = true;
                    }
                });
            });
            if place {
                self.set_tool(Tool::Generate);
            }
            if create {
                let at = self.x.gen_at;
                self.generate_at(at);
            }
            self.x.gen_open = open;
            if !open && self.tool == Tool::Generate {
                self.set_tool(Tool::Select);
            }
        }
        // Dose matrix
        if self.x.dose.open {
            let mut open = true;
            let mut go = false;
            egui::Window::new("Dose test matrix").open(&mut open).resizable(false).show(ctx, |ui| {
                ui.label("Copies the selected structure into a grid; each copy gets its own layer (or datatype) so you can give it its own dose factor in the Raith software.");
                let d = &mut self.x.dose;
                egui::Grid::new("dose").num_columns(2).show(ui, |ui| {
                    ui.label("columns × rows");
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut d.cols).range(1..=100));
                        ui.add(egui::DragValue::new(&mut d.rows).range(1..=100));
                    });
                    ui.end_row();
                    ui.label("pitch x / y (µm)");
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut d.dx).speed(0.1).max_decimals(4));
                        ui.add(egui::DragValue::new(&mut d.dy).speed(0.1).max_decimals(4));
                    });
                    ui.end_row();
                    ui.label("vary");
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut d.by_datatype, false, "layer");
                        ui.radio_value(&mut d.by_datatype, true, "datatype");
                    });
                    ui.end_row();
                    if !d.by_datatype {
                        ui.label("first layer");
                        ui.add(egui::DragValue::new(&mut d.start_layer).range(0..=32000));
                        ui.end_row();
                    }
                    ui.label("dose factor start / step");
                    ui.horizontal(|ui| {
                        ui.add(egui::DragValue::new(&mut d.start_dose).speed(0.01).max_decimals(3));
                        ui.add(egui::DragValue::new(&mut d.step_dose).speed(0.01).max_decimals(3));
                    });
                    ui.end_row();
                    ui.label("labels");
                    ui.checkbox(&mut d.labels, "write dose factor under each copy");
                    ui.end_row();
                    if d.labels {
                        ui.label("label height / layer");
                        ui.horizontal(|ui| {
                            ui.add(egui::DragValue::new(&mut d.label_h).speed(0.1).max_decimals(3));
                            layer_pick(ui, "dose_ll", &mut d.label_layer, &names);
                        });
                        ui.end_row();
                    }
                });
                if ui.button("Create matrix").clicked() {
                    go = true;
                }
            });
            if go {
                self.make_dose_matrix();
                open = false;
            }
            self.x.dose.open = open;
        }
        // DXF import
        if self.x.dxf_open {
            let mut open = true;
            let mut pick = false;
            egui::Window::new("Import DXF").open(&mut open).resizable(false).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Drawing units");
                    egui::ComboBox::from_id_salt("dxfu").selected_text(DXF_UNITS[self.x.dxf_unit].0).show_ui(ui, |ui| {
                        for (i, (n, _)) in DXF_UNITS.iter().enumerate() {
                            ui.selectable_value(&mut self.x.dxf_unit, i, *n);
                        }
                    });
                });
                ui.label(egui::RichText::new("Closed polylines become polygons, open ones paths, LINE/ARC zero-width paths, blocks become cells.").weak().small());
                if ui.button("Choose file…").clicked() {
                    pick = true;
                }
            });
            if pick {
                if let Some(path) = rfd::FileDialog::new().add_filter("DXF", &["dxf"]).pick_file() {
                    let unit = DXF_UNITS[self.x.dxf_unit].1;
                    self.import_dxf(&path, unit);
                    open = false;
                }
            }
            self.x.dxf_open = open;
        }
        // Crash recovery
        if !self.x.recovery.is_empty() {
            let mut action: Option<(bool, usize)> = None;
            egui::Window::new("Recover unsaved work?").collapsible(false).resizable(false).anchor(Align2::CENTER_CENTER, Vec2::ZERO).show(ctx, |ui| {
                ui.label("MaskLab did not close normally last time. Autosaved work was found:");
                for (i, (path, t)) in self.x.recovery.iter().enumerate() {
                    let age = t.elapsed().map(|d| d.as_secs() / 60).unwrap_or(0);
                    ui.horizontal(|ui| {
                        ui.label(format!("{} — {} min ago", path.file_name().unwrap_or_default().to_string_lossy(), age));
                        if ui.button("Recover").clicked() {
                            action = Some((true, i));
                        }
                        if ui.button("Discard").clicked() {
                            action = Some((false, i));
                        }
                    });
                }
            });
            if let Some((recover, i)) = action {
                let (path, _) = self.x.recovery.remove(i);
                if recover {
                    match self.load_project(ctx, &path) {
                        Ok(()) => {
                            self.file_path = None;
                            self.dirty = true;
                            self.status = "Recovered autosaved work — use Save As to keep it".into();
                        }
                        Err(e) => self.status = format!("Recovery failed: {}", e),
                    }
                }
                let _ = std::fs::remove_file(&path);
            }
        }
    }
}
