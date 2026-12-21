# Contributing to MaskLab

Bug reports, feature suggestions and code contributions are welcome.

## Reporting a problem

Open an issue on GitHub with:

- your system (macOS / Windows / Linux, and version),
- what you did, what you expected, and what happened,
- if possible, a small design file (`.masklab`, `.gds`, `.oas` …) that shows the problem. Remove anything confidential first.

For problems with a writer such as a Raith, include which software version loaded the file and what it reported.

## Working on the code

1. Install Rust (see [docs/INSTALL.md](docs/INSTALL.md)).
2. Run the app from source with `cargo run --release`.
3. Run the tests with `cargo test` before sending changes. They cover the file formats (round trips), geometry, boolean operations, the Raith export preparation, and more.
4. Keep changes focused, and describe *why* in the commit message and pull request.

File format changes should come with a round-trip test (write → read → compare). For GDSII and OASIS, also check them against another tool such as KLayout.

The folder and code layout are described in the README.

## Licence

By contributing, you agree that your contributions are licensed under the project's licence, the GNU General Public License v3.0 or later (see [LICENSE](LICENSE)).
