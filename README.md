# MaskLab

A fast, native mask-layout editor for lithography, written in Rust, that runs on macOS (also Linux and Windows).
It is designed for day-to-day device design, with one key feature:
**background images registered to the design**, so you can draw devices directly onto a micrograph of your sample.

## Build and install on a Mac

1. Install Rust (once):
   ```
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```
   Then open a new Terminal window.
2. In this folder:
   ```
   ./build_mac.sh             # build and install into /Applications (replaces the old version)
   ./build_mac.sh universal   # same, as one app for Apple Silicon and Intel Macs
   ./build_mac.sh local       # build only, leaving MaskLab.app in this folder
   ```
   Quit MaskLab before updating. The script stops if MaskLab is still running, so unsaved work isn't lost. If `/Applications` isn't writable for your account, it installs into `~/Applications` instead.
3. Open MaskLab from Launchpad or Spotlight.

Updating never touches your settings, recent files or autosaves (they live in `~/Library/Application Support/MaskLab`) or your project files. The first build downloads dependencies and takes a few minutes; later builds are quick.

## File formats

| Format | Open | Save / export | Notes |
|---|---|---|---|
| MaskLab project `.masklab` | ✓ | File > Save | Design plus background images and their alignment |
| GDSII `.gds` | ✓ | Export GDSII for Raith (⌘E), or Export as > GDSII exactly as drawn | 1 nm database unit; read back and checked after writing |
| Compressed GDSII `.gds.gz` | ✓ | Export as > GDSII gzip | Same content as .gds, much smaller |
| OASIS `.oas` | ✓ | Export as > OASIS | Compressed. Circles are stored as true circles; arrays as repetitions. Reads files from KLayout and other tools (all point-list and repetition types, compressed blocks, name tables, trapezoids). |
| CIF `.cif` | ✓ | Export as > CIF | 0.01 µm units; layer names kept |
| DXF `.dxf` (CAD) | ✓ (File > Import DXF to choose units) | Export as > DXF | µm units; cells become blocks |
| SVG `.svg` | – | Export as > SVG picture | Current cell, flattened, visible layers; for papers and slides |


The OASIS and GDS support was cross-checked against KLayout. KLayout reads MaskLab's GDSII, .gds.gz, OASIS and DXF with identical shape counts and areas on every layer. MaskLab reads KLayout's OASIS output (default, strict-mode and uncompressed) with matching results.

## Exporting for the Raith (Cmd+E)

The export writes plain GDSII with a 1 nm database unit and cleans the design for the Raith's pattern processing:

- **Merge overlaps** on each layer, so overlapping shapes don't get a double dose. Tick *Flatten* to also merge overlaps between cell references.
- **Holes** (rings, windows) are split into hole-free pieces that meet exactly.
- **Vertex limit:** polygons are split to stay under the limit (199 by default; 8190 is also available).
- **Arrays:** rotated or mirrored arrays are expanded into single references. Plain arrays stay as arrays.
- **Paths:** zero-width paths are kept as paths, which the Raith exposes as single-pixel lines (SPL).
- **Warnings:** the export flags layers above 63, unusual cell names, GDS text labels (not exposed) and magnified references.
- **Read-back check:** the written file is read back in, and the cell count, shape count and extents are checked.
- **Backup:** the previous file with the same name is kept as `.bak`.

*Export exactly as drawn* skips all clean-up. Set dose factors per layer in the Raith software. The **Dose test matrix** tool puts each copy on its own layer for that.

## Background images (sample registration)

1. **Background images > + Add image…** (PNG, JPEG, TIFF, BMP), or drag it onto the window.
2. Type the **µm / pixel** if you know it, or use **Align with points…**: click a feature on the image, then the same point in the design. Use 2 points for rotation, scale and offset, or 3 or more for a least-squares fit. The RMS error is shown.
3. **Trace flake outline (K):** click inside a flake (or any region of similar colour) on the image to get its outline as a polygon on the active layer. *Tolerance* sets how different a colour may be and still count as the same region. *Smooth px* simplifies the edge.

**Keeping image alignments:** save your work as a `.masklab` project (⌘S). Each image's alignment, opacity and lock are stored with it. The image itself is linked, not copied. When you reopen a project, MaskLab looks for each image in three places: its saved location, the same place relative to the project file, and the project's own folder. So moving or copying the whole folder (project plus images) to another place or computer keeps everything working. If an image still can't be found, select it and click **Relink image…**. The saved alignment is reapplied, and a re-saved copy at a different resolution is rescaled automatically.

## Shape operations (Properties panel)

The **first shape you select is A**; shift-click adds B.

- **Merge** (union, on each layer), **Subtract** (A − B), **Intersect**, **XOR**.
- **Grow / Shrink** by a set amount (bias). Corners stay sharp, or tick *round*.
- **Round corners** (fillet radius).
- **Move to coordinates:** put the selection's centre or a chosen corner at an exact x, y.
- **Tools > Layer boolean…** runs the same operations on whole layers.

## Moving things

- Drag selected items. They snap to the grid; hold ⌥ to move freely.
- **Move tool (G):** click a base point, then the destination. Both snap to vertices and the grid, as in other layout tools.
- Arrow keys nudge by one grid step (Shift = 10 steps). Properties also has dx/dy and *Move to*.

## Generators and arrays (Tools menu)

- **Pattern generators:** alignment cross, 4-marker set, square marker, ring, arc, contact pad + taper + lead, rounded rectangle, vernier (2 layers), resolution gratings. Place them by clicking (a preview follows the cursor) or at typed coordinates.
- **Dose test matrix:** copies of the selection, one layer (or datatype) per dose step, labelled with the dose factor.
- **Array…** (Edit menu or Properties) can add exposed labels A1, A2 … B1 …
- **Design rule check:** minimum width and spacing, sharp angles, self-intersections, vertex count and write-field crossings. Problems are marked on the canvas.

## View

- **Rulers** run along the top and left edges, with the cursor position marked.
- **Write fields:** View > Show write fields (size and origin are adjustable). Shapes crossing a field edge are outlined in red.

## Controls

| | |
|---|---|
| Pan | two-finger scroll, middle-drag, or Space + drag |
| Zoom | pinch, or ⌘ + scroll (View > "Scroll wheel zooms" for a mouse) |
| Fit | F |
| Tools | V select · G move · R rectangle · P polygon · W path · C circle · T text · M ruler · H pan · K trace |
| Finish polygon or path | double-click, right-click, Enter, or click the first point |
| Edit | ⌘Z / ⇧⌘Z undo/redo · ⌘C / ⌘V · ⌘D duplicate · ⌘G group into cell · ⌫ delete · Q / E rotate 90° |
| Snapping | grid and vertices; hold ⌥ for free placement; S toggles grid snap |

## Safety nets

- **Autosave** every 2 minutes. If MaskLab crashes, you're offered recovery at the next start.
- **Safe saves:** projects and exports are written to a temporary file and then renamed, and the previous version is kept as `.bak`.
- **Remembered settings:** grid, rulers, write fields, trace settings and recent files are kept in `~/Library/Application Support/MaskLab/`.

## Code layout

```
src/geom.rs   points, transforms, triangulation, image-registration fits
src/model.rs  library / cells / shapes / references
src/gds.rs    GDSII reader and writer
src/cif.rs    CIF reader and writer
src/font.rs   5×7 polygon font for exposed labels
src/boolean.rs  merge/subtract/intersect/XOR, grow/shrink, holes (i_overlay engine)
src/raith.rs  Raith-safe export preparation and read-back verification
src/drc.rs    design rule check
src/trace.rs  flake outline tracing from images
src/generators.rs  pattern generators and corner rounding
src/dxf.rs    DXF import and export
src/oasis.rs  OASIS reader and writer
src/svg.rs    SVG export
src/settings.rs  settings, autosave/recovery, safe file writing
src/app.rs, src/app/tools.rs  the editor UI (egui)
```

`cargo test` runs the format round-trip and geometry tests.

## Try it

`examples/demo.cif` (hall-bar devices and alignment crosses) and `examples/flake.png` (a mock micrograph) are included:
```
cargo run --release -- examples/demo.cif examples/flake.png
```
Then select the image, click *Align with points…*, and click each image cross followed by the matching design cross.

## License

Copyright (C) 2026 the MaskLab authors.

MaskLab is free software: you can redistribute it and/or modify it under the terms of the GNU General Public License as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later version.

MaskLab is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the [LICENSE](LICENSE) file for details.

Third-party libraries used (egui/eframe, i_overlay, image, rfd, serde, flate2) are under MIT or Apache-2.0 licences, which are compatible with the GPL.
