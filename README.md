# MaskLab

A fast, native mask-layout editor for electron-beam and optical lithography, written in Rust.
It runs on **macOS, Windows and Linux**.

MaskLab is built for day-to-day device design in nanofabrication. Its key feature is **background images registered to the design**: load a micrograph of your sample, align it to your markers, and draw devices directly onto the real flakes and features.

![MaskLab with a sample micrograph registered to the design](docs/images/screenshot.png)

## Download

[![Download for macOS](https://img.shields.io/badge/Download-macOS-555555?style=for-the-badge&logo=apple&logoColor=white)](https://github.com/UoM-EM/MaskLab/releases/latest/download/MaskLab-macOS.zip)
[![Download for Windows](https://img.shields.io/badge/Download-Windows-0078D6?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/UoM-EM/MaskLab/releases/latest/download/MaskLab-Windows.zip)
[![Download for Linux](https://img.shields.io/badge/Download-Linux-E95420?style=for-the-badge&logo=linux&logoColor=white)](https://github.com/UoM-EM/MaskLab/releases/latest/download/MaskLab-Linux-x86_64.tar.gz)

[![Latest release](https://img.shields.io/github/v/release/UoM-EM/MaskLab?label=latest%20version)](https://github.com/UoM-EM/MaskLab/releases/latest) · [All releases and release notes](https://github.com/UoM-EM/MaskLab/releases)

| System | After downloading |
|---|---|
| **macOS** (Apple Silicon + Intel) | Unzip and drag **MaskLab.app** into Applications. The first time, right-click it → **Open**. If macOS says it's damaged or can't be verified: **System Settings → Privacy & Security → Open Anyway**. |
| **Windows** 10/11 | Unzip and run **MaskLab.exe**. If SmartScreen warns, click **More info → Run anyway**. |
| **Linux** (x86-64) | Extract and run `./MaskLab/masklab`. |

To build it yourself instead, or to get Start Menu and applications-menu entries, see [Install from source](#install-from-source).

## Features

- **Drawing:** rectangles, polygons, paths (including zero-width single-pixel lines), circles, polygon text, cells and arrays, and exact numeric editing.
- **Shape operations:** merge, subtract, intersect and XOR, grow/shrink (bias), round corners, and layer booleans.
- **Moving:** drag, a base-point → destination move tool, move by dx/dy, and move to exact coordinates.
- **Background images:** 2-point or least-squares registration with an RMS error readout, and one-click flake outline tracing. Alignments are saved with the project.
- **E-beam tools:** write-field overlay, a design rule check, pattern generators (markers, pads with tapers, rings, verniers, resolution gratings), a dose test matrix and labelled arrays.
- **Raith-safe GDSII export:** overlaps merged, holes split, vertex limits applied and arrays made safe. Every file is read back and checked.
- **File formats:** GDSII, compressed GDSII, OASIS, CIF, DXF and SVG.
- **Safety nets:** autosave with crash recovery, safe saves with `.bak` backups, and undo/redo.

## Install from source

You build MaskLab from source with Rust. This is one command after a one-time Rust install, and the first build takes a few minutes.

| System | One-time setup | Build and install |
|---|---|---|
| **macOS** | `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \| sh` | `./install/macos.sh` → installs into **Applications** |
| **Windows** | Run `rustup-init.exe` from [rustup.rs](https://rustup.rs) (accept the C++ Build Tools) | Double-click `install\windows.bat` → adds MaskLab to the **Start Menu** |
| **Linux** | `curl … sh.rustup.rs \| sh` plus a few system packages | `./install/linux.sh` → adds MaskLab to your **applications menu** |

To update, quit MaskLab, get the latest code (`git pull`) and run the same build command again. Settings and projects are kept.

Full step-by-step instructions, including updating, uninstalling and troubleshooting, are in **[docs/INSTALL.md](docs/INSTALL.md)**.

No Rust needed? Use the [Download](#download) buttons above.

## Using MaskLab

Read the **[User guide](docs/USER_GUIDE.md)** for the interface, tools, keyboard shortcuts (⌘ on macOS, Ctrl on Windows/Linux), background-image registration, shape operations, Raith export and file formats. In the app, **Help → Controls & shortcuts** gives a quick reference.

To try it, open `examples/demo.cif` (Hall-bar devices and alignment crosses) and add `examples/flake.png` (a mock micrograph) as a background image.

## File formats

| Format | Open | Save |
|---|---|---|
| MaskLab project `.masklab` (design + aligned images) | ✓ | ✓ |
| GDSII `.gds` (plain, or Raith-safe) | ✓ | ✓ |
| Compressed GDSII `.gds.gz` | ✓ | ✓ |
| OASIS `.oas` | ✓ | ✓ |
| CIF `.cif` | ✓ | ✓ |
| DXF `.dxf` | ✓ | ✓ |
| SVG `.svg` (picture of a cell) | – | ✓ |

GDSII and OASIS support has been cross-checked against KLayout in both directions.

## Folder layout

```
MaskLab/
├── README.md, LICENSE, CHANGELOG.md, CONTRIBUTING.md, CITATION.cff
├── install/            build-and-install scripts
│   ├── macos.sh          → Applications
│   ├── windows.bat       → Start Menu (double-click; runs windows.ps1)
│   ├── windows.ps1
│   └── linux.sh          → applications menu
├── docs/               INSTALL.md, USER_GUIDE.md, images/
├── examples/           demo design (demo.cif) and mock micrograph (flake.png)
├── assets/icons/       app icon in every size
├── src/                source code (see below)
├── Cargo.toml, Cargo.lock, build.rs    Rust project files
└── .github/workflows/  automatic builds and releases
```

## Building from source (developers)

```
cargo run --release          # run without installing
cargo test                   # format round-trip and geometry tests
```

| Folder / file | Purpose |
|---|---|
| `src/main.rs` | program entry point |
| `src/app.rs`, `src/app/tools.rs` | the editor interface (egui) |
| `src/model.rs` | library / cells / shapes / references |
| `src/settings.rs` | settings, autosave/recovery, safe file writing |
| `src/formats/` | GDSII, OASIS, CIF, DXF, SVG |
| `src/geometry/` | points and transforms, triangulation, registration fits; merge/subtract/intersect/XOR and grow/shrink (i_overlay engine) |
| `src/ebeam/` | Raith-safe export, design rule check, pattern generators, flake tracing, polygon font |

## Citing MaskLab

If MaskLab helps your research, please cite it. GitHub's **"Cite this repository"** button (from [CITATION.cff](CITATION.cff)) gives the reference in APA and BibTeX formats.

## Contributing

Bug reports and suggestions are welcome as GitHub issues. See [CONTRIBUTING.md](CONTRIBUTING.md). Changes between versions are listed in [CHANGELOG.md](CHANGELOG.md).

## Disclaimer

MaskLab is research software. Always check exported pattern files in your exposure tool's own software (for example, the Raith viewer) before writing on a real sample.

## License

Copyright (C) 2026 the MaskLab authors.

MaskLab is free software: you can redistribute it and/or modify it under the terms of the GNU General Public License as published by the Free Software Foundation, either version 3 of the License, or (at your option) any later version.

MaskLab is distributed in the hope that it will be useful, but WITHOUT ANY WARRANTY; without even the implied warranty of MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the [LICENSE](LICENSE) file for details.

The third-party libraries used (egui/eframe, i_overlay, image, rfd, serde, flate2, winresource) are under MIT or Apache-2.0 licences. The fonts built into the interface by egui (Ubuntu Light, Hack, Noto Emoji, emoji-icon-font) are under the Ubuntu Font Licence 1.0, MIT/Bitstream Vera, and SIL Open Font License 1.1. All of these are compatible with distributing MaskLab under the GPL.
