# Modalyx

EPMA spot analyses to phase compositions, phase modes and a signed Fe deficit, for
single, layered (A | B) and sandwich (A | B | A, A | B | C) experiments, on wet or dry bases.

Author: Kishan Tiwari (kishantiwari@iitkgp.ac.in)

## Layout

| Path | Content |
|---|---|
| `crates/mb-core` | Numerical engine, no interface code. Compiles natively and to WebAssembly. |
| `crates/mb-app` | Desktop and web interface (egui), plus the command line. |
| `crates/mb-core/data` | GEOROC mineral percentile reference prepared for RockMin ID. |
| `private_fixtures` | Laboratory reference cases. Not tracked by git. |

## Build and run

```powershell
cargo test -p mb-core
```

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
modalyx run project.json --mc
```

prints the full report as CSV from a project saved in the interface. Add `--xlsx out.xlsx` for the
Excel workbook (sheets Raw data, Final, Inputs, Wet_MB, Dry_MB, Selected_raw, Selected_norm, Closed_Fe,
Fe_restore, Monte_Carlo, CIPW, Manifest); the interface has the same export on the Mass balance tab.

`modalyx <session folder> --images` imports a session and opens the BSE image viewer: analysis points
are drawn on every calibrated image (JEOL .txt sidecar, .ipr, *_PosInfo.xml), with the explicit acquisition
link and the calibrated position reported separately. Desktop only.

The CIPW norm of the melt follows Kurt Hollocher's norm workbook (steps after Johannsen, 1931) and is
checked against the lab's 'CIPW workings' sheets to the printed two decimals.

```powershell
modalyx import "path\to\session folder"
```

lists every analysis below a JEOL session folder with its suggested phase and total-rule flag.

## Methods

The equations follow the laboratory mass-balance workbook
(tabs Wet_MB, Dry_MB, Selected_raw, Selected_norm, Fe_restore). `crates/mb-core/tests/reference.rs`
checks the engine against the hand-calculated synthetic case and, when the private fixture is
present, against a laboratory run to 1e-6 relative.

| Quantity | Definition |
|---|---|
| Yield | y_j, g phase per g initial mass; not forced to sum to one |
| Retained mode | w_j = y_j / sum(y) |
| Fe deficit | D = B_FeOT - sum(y_j C_FeOT,j); percent = 100 D / B_FeOT; g Fe = D x 55.845 / 71.844 |
| Total rule | 98.5-101.5 wt.% inclusive for nominally anhydrous minerals only |

Phase suggestions use GEOROC data (DIGIS, Georg-August-Universitaet Goettingen). Cite GEOROC
and the original publications when the reference is used.

## Installer

After `cargo build --release`, run `cargo packager --release` in `crates/mb-app`: the Windows setup program is written to `target/installer`.

