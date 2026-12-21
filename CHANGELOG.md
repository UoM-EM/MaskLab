# Changelog

## 0.3.0

- **File formats:** OASIS read and write; compressed GDSII (`.gds.gz`); DXF export; SVG export; *File → Export as* menu. Exports are read back and checked.
- **Background images:** projects store image paths relative to the project file, images are found after moving a folder, and a **Relink image…** button handles missing images (rescaling the alignment automatically for re-saved copies).
- **Windows and Linux:** correct settings and autosave locations, crash-recovery detection, Ctrl key labels, Windows program icon, install scripts for every system (in `install/`), automatic builds on all three systems.
- The macOS install script installs into Applications.
- Tidier folder layout: install scripts in `install/`, icons in `assets/icons/`, source grouped into `formats/`, `geometry/` and `ebeam/`.
- Dark theme by default; *View → Theme* (Dark / Light / Follow system).
- *Move to coordinates* moved directly under *Transform selection*.
- New install and user guides (`docs/`).

## 0.2.0

- Merge, subtract, intersect and XOR; grow/shrink; round corners; layer booleans.
- Move tool (base point → destination) and move to exact coordinates.
- Rulers along the canvas edges; app icon.
- Raith-safe GDSII export: overlaps merged, holes split, vertex limit, safe arrays, single-pixel lines, read-back check.
- Write-field overlay, design rule check, flake outline tracing, pattern generators, dose test matrix, labelled arrays.
- DXF import.
- Autosave with crash recovery, safe saves with `.bak` backups, remembered settings and recent files, lighter undo.

## 0.1.0

- First version: drawing tools, cells and arrays, layers, GDSII and CIF import/export, background images with point-based registration, undo/redo.
