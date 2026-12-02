//! Conserved-oxide mass balance and apparent Fe deficit.
//!
//! Reproduces the four calculation tabs of the laboratory workbook
//! (Wet_MB, Dry_MB, Selected_raw, Selected_norm) and adds a closed-system,
//! Fe-inclusive comparator. Symbols follow the workbook Methods tab:
//! B_i bulk wt.%, C_ij phase wt.%, y_j phase mass per unit initial mass,
//! w_j = y_j / sum(y) retained mode.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use crate::comp::{self, Comp, CO2, FE, H2O, N, NAMES};
use crate::solve::{bounded_ls, det};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    /// Entered (wet) concentrations, full selector, Fe excluded, sum(y) free.
    Wet,
    /// All 12 dry rows normalised to 100, full selector, Fe excluded, sum(y) free.
    Dry,
    /// Subset selector on the selected basis, no subset normalisation.
    SelectedRaw,
    /// Subset closed to 100, q >= 0, sum(q) = 1, then y_j = q_j S_B / S_j.
    SelectedNorm,
    /// Comparator only: dry basis, Fe included, sum(y) = 1 (closed system).
    ClosedFe,
}

impl Mode {
    pub const ALL: [Mode; 5] =
        [Mode::Wet, Mode::Dry, Mode::SelectedRaw, Mode::SelectedNorm, Mode::ClosedFe];
    pub fn label(self) -> &'static str {
        match self {
            Mode::Wet => "Wet_MB",
            Mode::Dry => "Dry_MB",
            Mode::SelectedRaw => "Selected_raw",
            Mode::SelectedNorm => "Selected_norm",
            Mode::ClosedFe => "Closed, Fe included",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Phase {
    pub name: String,
    pub comp: Comp,
    pub active: bool,
    /// Take part in Fe restoration (workbook Fe_restore row 17).
    pub restore: bool,
    /// Optional target k = (FeOT/MgO)_phase / (FeOT/MgO)_melt.
    pub k_override: Option<f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Spec {
    /// Basis of Selected_raw / Selected_norm (workbook Inputs B5): true = Dry.
    pub selected_dry: bool,
    pub full: [bool; N],
    pub subset: [bool; N],
    /// Scalar oxide scales a_i; 1 = ordinary least squares. A scale <= 0 drops the row.
    pub scale: [f64; N],
}

impl Default for Spec {
    /// Workbook defaults: full fit on every dry row except FeOT; subset Si-Al-Mg-Ca-Na.
    fn default() -> Self {
        let mut full = [true; N];
        full[FE] = false;
        full[H2O] = false;
        full[CO2] = false;
        let mut subset = [false; N];
        for n in ["SiO2", "Al2O3", "MgO", "CaO", "Na2O"] {
            subset[comp::index(n).unwrap()] = true;
        }
        Spec { selected_dry: true, full, subset, scale: [1.0; N] }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Fit {
    pub mode: Mode,
    pub dry_basis: bool,
    /// Index of each fitted (active) phase in the input slice.
    pub idx: Vec<usize>,
    pub names: Vec<String>,
    /// Mass yield y_j, g phase per g initial mass on the stated basis.
    pub y: Vec<f64>,
    /// Retained mode w_j = y_j / sum(y).
    pub modes: Vec<f64>,
    pub sum_y: f64,
    /// Objective: sum_i ((calc_i - target_i) / a_i)^2 in the fitted space.
    pub wss: f64,
    /// sqrt(sum of unweighted squared residuals / n fitted) in the fitted space.
    pub rmse: f64,
    pub n_fit: usize,
    pub fitted: [bool; N],
    /// Bulk and phase compositions on the fitted basis.
    pub bulk: Comp,
    pub comps: Vec<Comp>,
    pub calc: Comp,
    /// calc - bulk for every component, including held-out ones (FeOT among them).
    pub resid: Comp,
    /// Signed apparent deficit D = B_FeOT - sum(y_j C_FeOT,j), g FeO equivalent per 100 g initial.
    pub fe_d: f64,
    /// 100 D / B_FeOT; None when the initial FeOT is zero.
    pub fe_pct: Option<f64>,
    /// D x 55.845 / 71.844, g Fe per 100 g initial.
    pub fe_elem: f64,
    /// Determinant of the scaled Gram matrix of active phase vectors (rank screen).
    pub gram_det: f64,
    pub status: String,
    pub notes: Vec<String>,
}

pub fn fit(bulk: &Comp, phases: &[Phase], spec: &Spec, mode: Mode) -> Result<Fit, String> {
    let idx: Vec<usize> = (0..phases.len()).filter(|&j| phases[j].active).collect();
    if idx.is_empty() {
        return Err("No active phase".into());
    }
    if idx.len() > 16 {
        return Err("More than 16 active phases".into());
    }
    let dry_basis = match mode {
        Mode::Wet => false,
        Mode::Dry | Mode::ClosedFe => true,
        Mode::SelectedRaw | Mode::SelectedNorm => spec.selected_dry,
    };
    let conv = |c: &Comp, what: &str| -> Result<Comp, String> {
        if dry_basis {
            comp::dry(c).ok_or(format!("{what}: dry oxide total is zero"))
        } else {
            Ok(*c)
        }
    };
    let b = conv(bulk, "Starting bulk")?;
    let comps: Vec<Comp> =
        idx.iter().map(|&j| conv(&phases[j].comp, &phases[j].name)).collect::<Result<_, _>>()?;
    let names: Vec<String> = idx.iter().map(|&j| phases[j].name.clone()).collect();

    let mut fitted = match mode {
        Mode::SelectedRaw | Mode::SelectedNorm => spec.subset,
        _ => spec.full,
    };
    fitted[FE] = mode == Mode::ClosedFe; // FeOT never enters a deficit fit
    for i in 0..N {
        if !(spec.scale[i] > 0.0) || (dry_basis && (i == H2O || i == CO2)) {
            fitted[i] = false;
        }
    }
    let rows: Vec<usize> = (0..N).filter(|&i| fitted[i]).collect();
    if rows.is_empty() {
        return Err("No oxide selected for fitting".into());
    }
    let np = idx.len();
    let all: Vec<usize> = (0..np).collect();

    // Columns and target in the fitted space (subset-normalised for Selected_norm).
    let (cols, target, back): (Vec<Vec<f64>>, Vec<f64>, Vec<f64>) = if mode == Mode::SelectedNorm {
        let sb: f64 = rows.iter().map(|&i| b[i]).sum();
        if !(sb > 0.0) {
            return Err("Starting bulk contains none of the selected oxides".into());
        }
        let mut cols = vec![];
        let mut back = vec![];
        for (j, c) in comps.iter().enumerate() {
            let sj: f64 = rows.iter().map(|&i| c[i]).sum();
            if !(sj > 0.0) {
                return Err(format!(
                    "{} contains none of the selected oxides: deactivate it or change the subset",
                    names[j]
                ));
            }
            cols.push(rows.iter().map(|&i| 100.0 * c[i] / sj).collect());
            back.push(sb / sj);
        }
        (cols, rows.iter().map(|&i| 100.0 * b[i] / sb).collect(), back)
    } else {
        (
            comps.iter().map(|c| rows.iter().map(|&i| c[i]).collect()).collect(),
            rows.iter().map(|&i| b[i]).collect(),
            vec![1.0; np],
        )
    };
    let a: Vec<Vec<f64>> = (0..rows.len())
        .map(|r| (0..np).map(|j| cols[j][r] / spec.scale[rows[r]]).collect())
        .collect();
    let t: Vec<f64> = (0..rows.len()).map(|r| target[r] / spec.scale[rows[r]]).collect();
    let closed = matches!(mode, Mode::SelectedNorm | Mode::ClosedFe);
    let sol = bounded_ls(&a, &t, np, closed.then_some(&all[..]))
        .ok_or("No feasible non-negative solution")?;

    let rmse = ((0..rows.len())
        .map(|r| ((0..np).map(|j| cols[j][r] * sol.x[j]).sum::<f64>() - target[r]).powi(2))
        .sum::<f64>()
        / rows.len() as f64)
        .sqrt();
    let y: Vec<f64> = (0..np).map(|j| sol.x[j] * back[j]).collect();
    let sum_y: f64 = y.iter().sum();
    let modes = y.iter().map(|v| if sum_y > 0.0 { v / sum_y } else { 0.0 }).collect();
    let mut calc = [0.0; N];
    let mut resid = [0.0; N];
    for i in 0..N {
        calc[i] = (0..np).map(|j| y[j] * comps[j][i]).sum();
        resid[i] = calc[i] - b[i];
    }
    let fe_d = b[FE] - calc[FE];

    // Scaled Gram matrix (cosines between weighted phase vectors), as in the workbook.
    let dot = |p: usize, q: usize| -> f64 { (0..rows.len()).map(|r| a[r][p] * a[r][q]).sum() };
    let mut gram = vec![vec![0.0; np]; np];
    let mut notes = vec![];
    for p in 0..np {
        for q in 0..np {
            let d = (dot(p, p) * dot(q, q)).sqrt();
            gram[p][q] = if p == q { 1.0 } else if d > 0.0 { dot(p, q) / d } else { 0.0 };
            if p < q && gram[p][q] > 0.9995 {
                notes.push(format!(
                    "{} and {} are indistinguishable on the fitted oxides: their combined amount ({:.4}) is constrained, the individual amounts are not.",
                    names[p], names[q], y[p] + y[q]
                ));
            }
        }
    }
    let gram_det = det(gram);
    for j in 0..np {
        if y[j] == 0.0 {
            notes.push(format!("{} is fitted at zero (boundary solution).", names[j]));
        }
    }
    if !dry_basis {
        notes.push("Wet basis: entered H2O and CO2 are treated as measured. Unknown dissolved volatiles or a free fluid make a wet balance incomplete; use the dry basis then.".into());
    }
    if b[FE] > 0.0 && comps.iter().any(|c| c[FE] > 50.0) && mode != Mode::ClosedFe {
        notes.push("An Fe-dominated phase is present: excluding Fe from the fit removes most of the leverage on its amount.".into());
    }
    let status = if rows.len() < np {
        "Too few oxides".to_string()
    } else if gram_det.abs() < 1e-12 {
        "Phases not resolved".to_string()
    } else {
        "Solved; inspect fit".to_string()
    };
    Ok(Fit {
        mode,
        dry_basis,
        idx,
        names,
        y,
        modes,
        sum_y,
        wss: sol.ss,
        rmse,
        n_fit: rows.len(),
        fitted,
        bulk: b,
        comps,
        calc,
        resid,
        fe_d,
        fe_pct: (b[FE] > 0.0).then(|| 100.0 * fe_d / b[FE]),
        fe_elem: fe_d * 55.845 / 71.844,
        gram_det,
        status,
        notes,
    })
}

/// Residual table as text lines "oxide, target, calculated, calc - target, fitted".
pub fn residual_rows(f: &Fit) -> Vec<(String, f64, f64, f64, bool)> {
    (0..N).map(|i| (NAMES[i].to_string(), f.bulk[i], f.calc[i], f.resid[i], f.fitted[i])).collect()
}
