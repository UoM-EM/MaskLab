# MaskLab

A fast, native mask-layout editor for lithography, written in Rust, that runs on macOS (also Linux and Windows).
It is designed for day-to-day device design, with one key feature:
**background images registered to the design**, so you can draw devices directly onto a micrograph of your sample.

## Build and run on a Mac

1. Install Rust (once):
   ```
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   ```
   Then open a new Terminal window. If macOS asks to install the Xcode command-line tools, accept.
2. In this folder:
   ```
   ./build_mac.sh            # app for your Mac
   ./build_mac.sh universal  # one app that runs on both Apple Silicon and Intel Macs
   ```
3. `open MaskLab.app`, or drag it into Applications.

The first build downloads dependencies and takes a few minutes. Later builds are quick.
To run straight from source while developing, use `cargo run --release -- design.gds sample.png`.

## Moving designs from other tools

| From | How |
|---|---|
| CIF `.cif` | File ▸ Open (or drag the file onto the window). Layer names are kept. |
| GDSII `.gds` | Open directly. |
| Back to either tool / your EBL software | File ▸ Export GDSII (1 nm database unit) or Export CIF. |

GDSII is the safest exchange format. Hierarchy, arrays (AREF), rotation, mirroring and magnification all round-trip.

## Background images (sample registration)

1. **Background images ▸ + Add image…** (PNG, JPEG, TIFF, BMP; 16-bit TIFFs are converted). You can also drag the image onto the window.
2. If you know the camera calibration, type **µm / pixel** directly. Otherwise:
3. **Align with points…** → click a feature on the image (for example an alignment mark or flake corner), then click the same point in the design.
   Design clicks snap to vertices and the grid, and you can also type exact coordinates.
   - 2 point pairs: rotation, uniform scale and offset.
   - 3 or more: least-squares fit. The RMS error is shown so you can judge the registration.
   - Tick *affine* if the image has non-square pixels or shear, or *mirrored* for back-side or inverted views.
4. Adjust opacity, lock the image, or draw it above the design for overlay checks.

Image placement is saved in the `.masklab` project file. The file stores a link to the image, not a copy.

## Controls

| | |
|---|---|
| Pan | two-finger scroll, middle-drag, or Space + drag |
| Zoom | pinch, or ⌘ + scroll (View ▸ "Scroll wheel zooms" for a mouse) |
| Fit | F |
| Tools | V select · R rectangle · P polygon · W path · C circle · T text · M ruler · H pan |
| Finish polygon or path | double-click, right-click, Enter, or click the first point |
| Move | drag the selection, arrow keys (Shift = 10×), or type dx/dy |
| Rotate | Q / E (±90°); flip buttons in Properties |
| Edit | ⌘Z / ⇧⌘Z undo/redo · ⌘C / ⌘V copy/paste (works between cells) · ⌘D duplicate · ⌫ delete |
| Hierarchy | ⌘G group selection into a new cell · double-click a reference to edit that cell |
| Snapping | to grid and to existing vertices; hold ⌥ to draw freely; G toggles grid snapping |

Exact values are typed in the **Properties** panel: rectangle position and size, circle centre and radius, polygon vertices, and reference origin, rotation and array pitch.

**Text tool:** "as polygons" writes labels as non-overlapping rectangles, so they are exposed by e-beam or laser writers.
Plain GDS TEXT labels are only annotations and are not written.

**Arrays:** select one cell reference and use *Array…* to make a compact GDS array (AREF). Any other selection is copied.

## Notes and limits (v0.1)

- Coordinates are stored in µm as 64-bit floats. GDS export rounds to a 1 nm grid.
- Circles are exported as polygons with the segment count you choose (default 64).
- GDS paths are exported as flush-ended (pathtype 0). Paths with extended ends are converted on import.
- CIF calls cannot carry magnification, so use GDS for magnified references.
- Not yet included: boolean operations (merge/subtract), DXF import and export, and proximity correction.

## Code layout

```
src/geom.rs   points, transforms, triangulation, image-registration fits
src/model.rs  library / cells / shapes / references
src/gds.rs    GDSII reader and writer
src/cif.rs    CIF reader and writer
src/font.rs   5×7 polygon font for exposed labels
src/app.rs    the editor UI (egui)
```

`cargo test` runs the format round-trip and geometry tests.

## Try it

`examples/demo.cif` (hall-bar devices and alignment crosses) and `examples/flake.png` (a mock micrograph) are included:
```
cargo run --release -- examples/demo.cif examples/flake.png
```
Then select the image, click *Align with points…*, and click each image cross followed by the matching design cross.
