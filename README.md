# Modalyx

EPMA spot analyses to phase compositions, phase modes and a signed Fe deficit, for
single, layered (A | B) and sandwich (A | B | A, A | B | C) experiments, on wet or dry bases.

[![DOI](https://zenodo.org/badge/DOI/10.5281/zenodo.25866796.svg)](https://doi.org/10.5281/zenodo.25866796)

Author: Kishan Tiwari (kishantiwari@iitkgp.ac.in)

## How to cite

Tiwari, K. (2027). Modalyx: phase mass balance and Fe deficit from electron microprobe analyses of experimental
charges (Version 0.4.31) [Computer software]. Zenodo. https://doi.org/10.5281/zenodo.25866796

To cite whichever version is newest instead, use https://doi.org/10.5281/zenodo.24786204.
GitHub's "Cite this repository" button gives the same reference from `CITATION.cff`.

## User manual

The full manual with screenshots is in [docs/manual.md](docs/manual.md), inside the application under Manual, and as a PDF on the website ([modalyx-manual.pdf](https://modalyx-geo.vercel.app/modalyx-manual.pdf)).
`examples/demo_session` is a synthetic JEOL session to practise on (25 invented analyses and a drawn BSE image);
`examples/demo_project.json` is its finished project. Both are written by `examples/make_demo_session.py`.
The same session is built into the program: press Demo session in the sidebar, in the desktop or the web version.

## Features

- Import of JEOL session folders, CSV tables and Excel workbooks, including point tables from other microprobe software; a preview of how each column of a table is read before it is imported; phase suggestions from the mineral formula and the RockMin ID mineral reference (Tiwari and Ghosh, 2026).
- Analyses table with sorting, filtering, multi-row selection, bulk naming, outlier flags and a chemistry chart.
- Secondary standards: analyses named Standard stay out of the phase means and are compared with a reference composition (recovery and drift).
- BSE image viewer with analysis points, scale bar, ruler, lasso selection, brightness and contrast.
- Minor oxides (NiO, ZnO ...) reported per phase and, on request, balanced on rows of their own.
- Mass balance with Fe left out of the fit (five fits side by side), Fe restoration with an Fe-Mg K_D equilibrium check, and the CIPW norm of the melt.
- Monte Carlo uncertainty of the phase means, or of phase heterogeneity, with charts of the draws.
- Run series: several saved projects compared in one table and chart.
- Undo and redo, keyboard shortcuts, and a warning before unsaved changes are discarded.
- Export to CSV and Excel, charts as PNG or CSV; a command line for batch use.

Changes between versions are listed in [CHANGELOG.md](CHANGELOG.md).

## Layout

| Path | Content |
|---|---|
| `crates/mb-core` | Numerical engine, no interface code. Compiles natively and to WebAssembly. |
| `crates/mb-app` | Desktop and web interface (egui), plus the command line. |
| `crates/mb-core/data` | Mineral percentile reference from RockMin ID (Tiwari and Ghosh, 2026). |
| `private_fixtures` | Laboratory reference cases. Not tracked by git. |
| `crates/mb-app/src/diagrams.rs` | TAS field coordinates of Le Bas et al. (1986) as tabulated in pyrolite (MIT License, Copyright (c) 2018 CSIRO). |
| `crates/mb-app/assets/fonts` | Liberation Sans for PNG figures, under the SIL Open Font License 1.1 (`OFL-LiberationSans.txt`). |

## Build and run

```powershell
cargo test --workspace
```

The tests run on Windows, macOS and Linux, and the web build is checked, on every push (`.github/workflows/ci.yml`). They include project files written by versions 0.1.0 to 0.3.0 and the full report of the demo project, Monte Carlo included, stored in `crates/mb-app/tests/examples/demo_report.csv`. After a deliberate change of the results, rewrite that file with `MODALYX_BLESS=1 cargo test -p modalyx --test cli` and check its difference before committing.

```powershell
cargo run --release -p modalyx
```

Web build (needs `rustup target add wasm32-unknown-unknown` and `cargo install trunk`):

```powershell
trunk build --release crates/mb-app/index.html
```

The web version runs entirely in the browser; no data leaves the computer.

## Command line

```powershell
modalyx-cli run project.json --mc
```

prints the full report as CSV from a project saved in the interface. `modalyx-cli` is the console front of the same program, so its output can be redirected or piped. Add `--xlsx out.xlsx` for the
Excel workbook (sheets Tables, Raw data, Final, Inputs, Wet_MB, Dry_MB, Selected_raw, Selected_norm, Closed_Fe,
Fe_restore, Monte_Carlo, CIPW, Manifest); the interface has the same export on the Mass balance tab.

`modalyx <session folder> --images` imports a session and opens the BSE image viewer: analysis points
are drawn on every calibrated image (JEOL .txt sidecar, .ipr, *_PosInfo.xml), with the explicit acquisition
link and the calibrated position reported separately. Desktop only.

The CIPW norm of the melt follows Kurt Hollocher's norm workbook (steps after Johannsen, 1931) and is
checked against the lab's 'CIPW workings' sheets to the printed two decimals.

```powershell
modalyx-cli import "path\to\session folder"
```

lists every analysis below a JEOL session folder (or of a CSV or Excel table) with its suggested phase and total-rule flag.

```powershell
modalyx-cli series run1.json run2.json run3.json --xlsx series.xlsx > series.csv
```

writes the run series table (P, T, duration, Fe deficit, sum of yields, RMSE and modes of every run) as CSV and, with --xlsx, as a workbook with the phases of every run and the Thermobar columns.

## Methods

The equations reproduce the mass-balance spreadsheet used in the author's laboratory
(sheets Wet_MB, Dry_MB, Selected_raw, Selected_norm, Fe_restore). `crates/mb-core/tests/reference.rs`
checks the engine against the hand-calculated synthetic case and, when the private fixture is
present, against a laboratory run to 1e-6 relative.

| Quantity | Definition |
|---|---|
| Yield | y_j, g phase per g initial mass; not forced to sum to one |
| Retained mode | w_j = y_j / sum(y) |
| Fe deficit | D = B_FeOT - sum(y_j C_FeOT,j); percent = 100 D / B_FeOT; g Fe = D x 55.845 / 71.844 |
| Total rule | 98.5-101.5 wt.% inclusive for nominally anhydrous minerals only |

Phase suggestions use the mineral reference of [RockMin ID](https://rockminid.github.io). When the suggestions
are used, cite Tiwari and Ghosh (2026), SoftwareX 36, 103264, https://doi.org/10.1016/j.softx.2026.103264.

## Installer

After `cargo build --release`, run `cargo packager --release` in `crates/mb-app`: the Windows setup program is written to `target/installer`.

The macOS disk image (ARM and x86-64 in one) and the Linux package and archive are built on GitHub by `.github/workflows/installers.yml`: start it under Actions, or push a tag `v*`, then fetch the results with `gh run download <run id> -D target/installer`. Neither is signed.

## Website

`site/` holds the website: `index.html` and `style.css` are written by hand. After the installers are built and fetched, `python tools/build_site.py` adds the manual as a page, its screenshots, the web version (`site/app`) and the installers (`site/download`); these parts are not tracked by git. Publish with `vercel deploy site --prod`.

