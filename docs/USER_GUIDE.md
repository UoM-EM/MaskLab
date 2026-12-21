# MaskLab user guide

This guide works for macOS, Windows and Linux. Where keys differ, both are given:

| Written here | macOS | Windows / Linux |
|---|---|---|
| **Cmd** | ⌘ Command | Ctrl |
| **Alt** | ⌥ Option | Alt |
| **Delete** | ⌫ Delete (Backspace) | Backspace or Delete |

Menus inside MaskLab show the right key names for your system.

**Contents**
1. [The window](#1-the-window)
2. [Navigating the view](#2-navigating-the-view)
3. [Drawing](#3-drawing)
4. [Selecting, moving and editing](#4-selecting-moving-and-editing)
5. [Shape operations](#5-shape-operations)
6. [Layers and cells](#6-layers-and-cells)
7. [Background images (sample registration)](#7-background-images-sample-registration)
8. [E-beam tools](#8-e-beam-tools)
9. [Saving, opening and exporting](#9-saving-opening-and-exporting)
10. [Exporting for the Raith](#10-exporting-for-the-raith)
11. [Safety nets](#11-safety-nets)
12. [Keyboard shortcuts](#12-keyboard-shortcuts)

---

## 1. The window

| Area | Contents |
|---|---|
| **Menu bar** | File, Edit, View, Tools, Help |
| **Toolbar** | drawing tools, active layer, grid size and snapping; options for the current tool appear at the right |
| **Left panel** | Layers, Cells, Background images |
| **Canvas** | the design, with **rulers** along the top and left edges (the cursor position is marked on both) and a scale bar |
| **Right panel** | Properties of the selection: exact coordinates, Transform, Move to coordinates, Shape operations |
| **Status bar** | cursor coordinates in µm, current cell, number of selected items, messages |

All coordinates are in **micrometres**. The y axis points up.

**Theme:** MaskLab starts in dark mode. To change it, use **View → Theme**: *Dark*, *Light* or *Follow system*. The choice is remembered. The drawing canvas stays dark in every theme, so layer colours stay easy to see.

---

## 2. Navigating the view

| Action | Trackpad | Mouse |
|---|---|---|
| Pan | two-finger scroll | middle-button drag, or Space + drag |
| Zoom | pinch | Cmd + scroll wheel (or turn on **View → Scroll wheel zooms**) |
| Fit design in view | **F** | **F** |
| Pan tool | **H**, then drag | **H**, then drag |

Arrow keys pan the view when nothing is selected.

---

## 3. Drawing

Choose the layer to draw on from the **Layer** box in the toolbar or by clicking it in the Layers panel. New shapes go on the active layer.

| Tool | Key | How |
|---|---|---|
| Rectangle | **R** | drag from one corner to the opposite corner |
| Polygon | **P** | click each vertex; finish with double-click, right-click, Enter, or by clicking the first point. **Delete** removes the last point, **Esc** cancels |
| Path (wire) | **W** | like polygon; set the **width** in the toolbar. Width **0** makes a single-pixel line (SPL) on the Raith |
| Circle | **C** | drag from the centre outwards; set the number of segments in the toolbar |
| Text | **T** | type the text and height in the toolbar, then click to place. Leave **as polygons** ticked to expose the text; otherwise it's a GDS label that won't be written |
| Ruler | **M** | drag to measure distance, dx, dy and angle |

**Snapping:** points snap to the grid (size set in the toolbar) and to existing vertices and centres nearby. Hold **Alt** to place freely. **S** turns grid snapping on and off.

**Exact sizes:** draw roughly, then type exact values in the Properties panel, such as a rectangle's position and width/height, a circle's centre and radius, or a polygon's vertices.

---

## 4. Selecting, moving and editing

### Selecting
- **V** for the Select tool. Click a shape to select it; **Shift**-click to add or remove; drag on empty space to box-select.
- **Cmd+A** selects everything on visible, unlocked layers.
- Locked layers can't be selected (lock them in the Layers panel to protect them).

### Moving

| Method | How |
|---|---|
| Drag | drag the selection with the Select tool. It moves in grid steps; hold **Alt** for free movement |
| Move tool (**G**) | select first, press **G**, click a **base point**, then click the **destination**. Both snap to vertices and grid. A preview shows the offset. **Esc** or right-click cancels |
| By an amount | Properties → **Transform selection** → type **dx** and **dy** → **Move** |
| To coordinates | Properties → **Move to coordinates** → choose the reference point (**centre**, or a corner: lower-left, lower-right, upper-left, upper-right) → type **x** and **y** → **Move to**. *use current position* fills in where that point is now |
| Nudge | arrow keys move by one grid step; **Shift** + arrow by 10 |

With several items selected, the centre or corner is taken from the box around the whole selection, so the items move together.

### Other edits

| Action | Key / place |
|---|---|
| Rotate 90° anticlockwise / clockwise | **Q** / **E** (also in Properties) |
| Flip horizontally / vertically | Properties → Flip H / Flip V |
| Duplicate | **Cmd+D** |
| Copy / paste (also between cells) | **Cmd+C** / **Cmd+V** |
| Delete | **Delete** |
| Undo / redo | **Cmd+Z** / **Shift+Cmd+Z** |
| Array (copies in a grid) | Edit → Array…, or Properties → Array… |

---

## 5. Shape operations

In the Properties panel, with shapes selected. **The first shape you select is A**; Shift-click to add the B shapes.

| Operation | Result |
|---|---|
| **Merge** | union of all selected shapes (done separately on each layer) |
| **Subtract** | A minus B (e.g. cut a window into a pad) |
| **Intersect** | only the area common to A and B |
| **XOR** | area in A or B but not both |
| **Grow / Shrink** | expand or shrink by the amount given (bias). Corners stay sharp unless *round* is ticked |
| **Round corners** | fillet every corner with the given radius |

Tick **keep original shapes** to keep the inputs. Cell references aren't included; flatten them first (Edit → Flatten selected references).

**Tools → Layer boolean…** does the same for every shape on two whole layers in the current cell, e.g. "layer 1 minus layer 2 → layer 3".

---

## 6. Layers and cells

### Layers
- Each layer has a GDS **layer number** and **datatype**, a name and a colour (click the swatch).
- Tick boxes show/hide layers; **lock** protects a layer from selection and editing.
- Select a layer to edit its name and numbers below the list. Renumbering moves all its shapes.
- Layers 0–63 are accepted by all e-beam systems.

### Cells (hierarchy)
- A **cell** is a reusable group of shapes. Place it many times; changing the cell changes every copy.
- **Cmd+G** groups the selection into a new cell and replaces it with a reference.
- **Double-click** a reference to edit that cell; **< Back to …** returns.
- **Place:** pick a cell and click **Place**, then click on the canvas.
- A single selected reference can become a compact **array** (Array… dialog, or columns/rows/pitch in Properties).

---

## 7. Background images (sample registration)

Use a micrograph of your sample to place devices exactly on flakes or features.

### Adding and aligning
1. **Background images → + Add image…** (PNG, JPEG, TIFF, BMP), or drag the image onto the window.
2. If you know the camera calibration, type **µm / pixel**, rotation and centre directly.
3. Otherwise click **Align with points…**:
   - click a feature on the **image** (e.g. an alignment mark),
   - then click the **same point in the design** (it snaps to vertices), or type its coordinates in the list,
   - repeat for 2 or more points, then **Apply**.
   - With 2 points you get rotation, uniform scale and offset. With 3 or more, a least-squares fit, and the **RMS error** shows how well it fits.
   - Tick *affine* for images with non-square pixels or shear, or *mirrored* for back-side or inverted views.
   - **Done** or **Esc** finishes.
4. Set **opacity**, tick **draw above design** for overlay checks, and **lock** the image so it can't be moved by accident.

### Tracing a flake
Press **K** (or *Trace flake outline* in the image panel) and click inside a flake. Its outline becomes a polygon on the active layer.

- **Tolerance:** how different a colour can be and still count as part of the flake.
- **Smooth px:** simplifies jagged edges.

Undo and retry with a different tolerance if needed.

### Keeping alignments between sessions
Save as a **`.masklab` project** (**Cmd+S**). Each image's alignment, opacity and lock are saved with it. The image file is linked, not copied.

- **Keep each sample's micrographs next to its project** (e.g. a folder per sample). If you move or copy the whole folder, even to another computer, the images are still found.
- If an image can't be found, it shows as *(missing)*. Select it and click **Relink image…** to choose its new location; the saved alignment is reapplied. A re-saved copy at a different resolution is rescaled automatically.

---

## 8. E-beam tools

| Tool | Where | What it does |
|---|---|---|
| **Write fields** | View → Show write fields | dashed grid of write fields (size and origin adjustable). Shapes crossing a field edge are outlined in **red**, since stitching errors happen there |
| **Design rule check** | Tools → Design rule check… | finds features narrower than the minimum width, gaps below the minimum spacing, sharp angles, self-intersecting outlines, too many vertices and field crossings. Issues are boxed on the canvas; **show** zooms to each |
| **Pattern generators** | Tools → Pattern generators… | alignment cross, 4-marker set, square marker, ring, arc, contact pad + taper + lead, rounded rectangle, vernier (two layers), resolution gratings. **Place by clicking** shows a preview at the cursor; or type coordinates and **Create** |
| **Dose test matrix** | Tools → Dose test matrix… | copies the selected structure into a grid, each copy on its own layer (or datatype) with its dose factor written underneath. Set the actual doses per layer in the Raith software |
| **Labelled arrays** | Array… → *Add labels* | adds exposed labels A1, A2 … B1 … (rows counted from the bottom) |

---

## 9. Saving, opening and exporting

| Task | How |
|---|---|
| Save your work (design + images) | File → **Save project** (**Cmd+S**), *Save project as…* (**Shift+Cmd+S**) |
| Open | File → **Open…** (**Cmd+O**) or drag a file onto the window: `.masklab`, `.gds`, `.gds.gz`, `.oas`, `.cif`, `.dxf`, or an image |
| Recent files | File → Open recent |
| DXF with specific units | File → Import DXF… |
| GDSII for the Raith | File → **Export GDSII for Raith…** (**Cmd+E**). See [section 10](#10-exporting-for-the-raith) |
| Other formats | File → **Export as** → GDSII as drawn, GDSII gzip (`.gds.gz`), OASIS, CIF, DXF, SVG picture |

- Work in the `.masklab` project, and export to GDSII/OASIS when you need a file for a tool. Only the project keeps the background images.
- After writing, each export is **read back and checked**, and an Export report shows the result.
- Overwritten files are kept as `<name>.bak`.
- OASIS has no text height, so text labels keep their wording and position only.

---

## 10. Exporting for the Raith

**File → Export GDSII for Raith…** (**Cmd+E**) writes plain GDSII (1 nm database unit) cleaned for the Raith's pattern processing:

| Option | Default | Why |
|---|---|---|
| Merge overlapping shapes on each layer | on | prevents double exposure where shapes overlap |
| Flatten hierarchy | off | also merges overlaps *between* cell references |
| Split shapes with holes into hole-free pieces | on | GDSII has no holes; the pieces meet exactly |
| Expand rotated / mirrored arrays | on | Raith interprets such arrays differently from the GDSII standard |
| Max vertices per polygon | 199 | larger polygons are split |
| Only the current cell | off | export just one cell and what it uses |

The export report warns about layers above 63, unusual cell names, GDS text labels (which aren't exposed) and magnified references. **Export exactly as drawn** skips all clean-up.

Zero-width paths are kept as paths, which the Raith writes as single-pixel lines. Circles are written as polygons. Dose factors are set per layer in the Raith software.

> Before the first real exposure, export a small test pattern and load it on the Raith to confirm it looks as expected.

---

## 11. Safety nets

- **Autosave** every 2 minutes while there are unsaved changes. If MaskLab closes unexpectedly, the next start offers to **recover** the work.
- **Safe saving:** files are written to a temporary file and then swapped in, so a crash can't leave a half-written file. The previous version is kept as `.bak`.
- **Unsaved changes** prompt when quitting.
- **Undo** keeps up to 200 steps.
- **Settings** (theme, grid, snapping, rulers, write fields, trace settings, recent files) are remembered. Their location is listed in [INSTALL.md](INSTALL.md#where-masklab-keeps-its-settings).

---

## 12. Keyboard shortcuts

### Tools
| Key | Tool |
|---|---|
| V | Select |
| G | Move (base point → destination) |
| H | Pan |
| R | Rectangle |
| P | Polygon |
| W | Path |
| C | Circle |
| T | Text |
| M | Ruler |
| K | Trace image |
| Esc | cancel the current action / back to Select |

### Editing and view
| Action | macOS | Windows / Linux |
|---|---|---|
| Undo | ⌘Z | Ctrl+Z |
| Redo | ⇧⌘Z | Ctrl+Shift+Z (or Ctrl+Y) |
| Copy / paste | ⌘C / ⌘V | Ctrl+C / Ctrl+V |
| Cut | ⌘X | Ctrl+X |
| Duplicate | ⌘D | Ctrl+D |
| Select all | ⌘A | Ctrl+A |
| Group into new cell | ⌘G | Ctrl+G |
| Delete | ⌫ | Backspace / Delete |
| Rotate 90° | Q / E | Q / E |
| Nudge (×10 with Shift) | arrow keys | arrow keys |
| Free placement (no snapping) | hold ⌥ | hold Alt |
| Toggle grid snapping | S | S |
| Fit view | F | F |
| Finish polygon / path | Enter | Enter |

### Files
| Action | macOS | Windows / Linux |
|---|---|---|
| Open | ⌘O | Ctrl+O |
| Save project | ⌘S | Ctrl+S |
| Save project as | ⇧⌘S | Ctrl+Shift+S |
| Export GDSII for Raith | ⌘E | Ctrl+E |
