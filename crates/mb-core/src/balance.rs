//! Conserved-oxide mass balance and apparent Fe deficit.
//!
//! Reproduces the four calculation tabs of the laboratory workbook
//! (Wet_MB, Dry_MB, Selected_raw, Selected_norm) and adds a closed-system,
//! Fe-inclusive comparator. Symbols follow the workbook Methods tab:
//! B_i bulk wt.%, C_ij phase wt.%, y_j phase mass per unit initial mass,
//! w_j = y_j / sum(y) retained mode.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use crate::comp::{self, Comp, CO2, FE, H2O, N, NAMES, OTHER};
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
    /// Minor oxides balanced on rows of their own (NiO, ZnO ...), after the 14 components.
    #[serde(default)]
    pub extra: Vec<Extra>,
}

/// A minor oxide with its own balance row. Its amount is part of "Other" in every
/// composition; when the row is fitted, that amount is taken out of the Other row.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Extra {
    pub name: String,
    /// Fitted in the full-selector fits (Wet_MB, Dry_MB, closed comparator); otherwise reported only.
    pub fit: bool,
    pub scale: f64,
    /// wt.% in the whole-charge bulk as loaded; filled by `project::run`.
    #[serde(skip)]
    pub bulk: f64,
    /// wt.% in each phase, in the order of the phase slice; filled by `project::run`.
    #[serde(skip)]
    pub phases: Vec<f64>,
    /// Sample SD and number of analyses behind each phase value, for Monte Carlo; filled by `project::run`.
    #[serde(skip)]
    pub spread: Vec<(f64, usize)>,
}

/// One minor-oxide row of a fit, on the fitted basis.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ExtraFit {
    pub name: String,
    pub bulk: f64,
    pub calc: f64,
    pub resid: f64,
    pub fitted: bool,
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
        Spec { selected_dry: true, full, subset, scale: [1.0; N], extra: vec![] }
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
    /// Minor-oxide rows (`Spec::extra`), fitted or reported only.
    #[serde(default)]
    pub extra: Vec<ExtraFit>,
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

pub const SOLVED: &str = "Solved; inspect fit";

impl Fit {
    /// Why the fit should not be reported as it stands; None for one that solved and is plausible.
    /// The limits are wide on purpose: they catch a mistyped composition or a missing phase, not a fit of moderate quality.
    pub fn doubt(&self) -> Option<String> {
        if self.status != SOLVED {
            Some(self.status.clone())
        } else if self.rmse > 1.0 {
            Some("the phases do not add up to the starting material".into())
        } else if !(0.7..=1.1).contains(&self.sum_y) {
            Some("the sum of yields is far from 1".into())
        } else if self.fe_pct.is_some_and(|v| v < -100.0) {
            Some("the phases hold more than twice the iron loaded".into())
        } else {
            None
        }
    }
}

pub fn fit(bulk: &Comp, phases: &[Phase], spec: &Spec, mode: Mode) -> Result<Fit, String> {
    let idx: Vec<usize> = (0..phases.len()).filter(|&j| phases[j].active).collect();
    if idx.is_empty() {
        return Err("No active phase".into());
    }
    if let Some(&j) = idx.iter().find(|&&j| !(comp::total(&phases[j].comp) > 0.0)) {
        return Err(format!("{}: enter the composition, remove the phase or untick In the balance", phases[j].name));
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

    // Minor-oxide rows, on the fitted basis: they scale with the dry total like every dry row.
    let factor = |c: &Comp| if dry_basis { 100.0 / comp::dry_total(c) } else { 1.0 };
    let full_selector = !matches!(mode, Mode::SelectedRaw | Mode::SelectedNorm);
    // (bulk, value in each fitted phase, fitted, scale)
    let ex: Vec<(f64, Vec<f64>, bool, f64)> = spec
        .extra
        .iter()
        .map(|e| {
            let per = idx.iter().map(|&j| e.phases.get(j).copied().unwrap_or(0.0) * factor(&phases[j].comp)).collect();
            (e.bulk * factor(bulk), per, full_selector && e.fit && e.scale > 0.0, e.scale)
        })
        .collect();
    let exf: Vec<&(f64, Vec<f64>, bool, f64)> = ex.iter().filter(|e| e.2).collect();
    let mut notes = vec![];
    // A fitted minor oxide leaves the Other row, which then balances the rest of Other.
    let rest = |c: &Comp, i: usize, minor: f64| if i == OTHER { (c[i] - minor).max(0.0) } else { c[i] };
    let b_minor: f64 = exf.iter().map(|e| e.0).sum();
    let c_minor: Vec<f64> = (0..np).map(|j| exf.iter().map(|e| e.1[j]).sum()).collect();
    if b_minor > b[OTHER] + 1e-9 || (0..np).any(|j| c_minor[j] > comps[j][OTHER] + 1e-9) {
        notes.push("A minor oxide with its own row exceeds the Other of a composition: Other must include the minor oxides. The rest of Other was taken as zero there.".into());
    }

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
            (0..np).map(|j| rows.iter().map(|&i| rest(&comps[j], i, c_minor[j])).chain(exf.iter().map(|e| e.1[j])).collect()).collect(),
            rows.iter().map(|&i| rest(&b, i, b_minor)).chain(exf.iter().map(|e| e.0)).collect(),
            vec![1.0; np],
        )
    };
    // One scale per fitted row: the selected components, then the fitted minor oxides.
    let scales: Vec<f64> = rows.iter().map(|&i| spec.scale[i]).chain(exf.iter().map(|e| e.3)).take(target.len()).collect();
    let nr = target.len();
    let a: Vec<Vec<f64>> = (0..nr).map(|r| (0..np).map(|j| cols[j][r] / scales[r]).collect()).collect();
    let t: Vec<f64> = (0..nr).map(|r| target[r] / scales[r]).collect();
    let closed = matches!(mode, Mode::SelectedNorm | Mode::ClosedFe);
    let sol = bounded_ls(&a, &t, np, closed.then_some(&all[..]))
        .ok_or("No feasible non-negative solution")?;

    // A row that is zero in the bulk and in every phase is fitted exactly whatever the yields:
    // it would only dilute the RMSE, so it is not counted (n_fit counts the rows that carry information).
    let n_fit = (0..nr).filter(|&r| target[r] != 0.0 || (0..np).any(|j| cols[j][r] != 0.0)).count();
    let rmse = ((0..nr)
        .map(|r| ((0..np).map(|j| cols[j][r] * sol.x[j]).sum::<f64>() - target[r]).powi(2))
        .sum::<f64>()
        / n_fit.max(1) as f64)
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
    let extra: Vec<ExtraFit> = spec
        .extra
        .iter()
        .zip(&ex)
        .map(|(e, x)| {
            let calc: f64 = (0..np).map(|j| y[j] * x.1[j]).sum();
            ExtraFit { name: e.name.clone(), bulk: x.0, calc, resid: calc - x.0, fitted: x.2 }
        })
        .collect();

    // Scaled Gram matrix (cosines between weighted phase vectors), as in the workbook.
    let dot = |p: usize, q: usize| -> f64 { (0..nr).map(|r| a[r][p] * a[r][q]).sum() };
    let mut gram = vec![vec![0.0; np]; np];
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
    let status = if n_fit < np {
        "Too few oxides".to_string()
    } else if gram_det.abs() < 1e-12 {
        "Phases not resolved".to_string()
    } else {
        SOLVED.to_string()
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
        n_fit,
        fitted,
        bulk: b,
        comps,
        calc,
        resid,
        extra,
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
    (0..N)
        .map(|i| (NAMES[i].to_string(), f.bulk[i], f.calc[i], f.resid[i], f.fitted[i]))
        .chain(f.extra.iter().map(|e| (e.name.clone(), e.bulk, e.calc, e.resid, e.fitted)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A minor oxide on its own row: exact when consistent, and it carries weight when fitted.
    #[test]
    fn minor_oxide_rows() {
        let c = |pairs: &[(&str, f64)]| comp::from_pairs(pairs.iter().copied());
        let ol = c(&[("SiO2", 40.0), ("MgO", 45.0), ("FeO", 14.0), ("NiO", 0.4), ("ZnO", 0.6)]);
        let melt = c(&[("SiO2", 50.0), ("Al2O3", 15.0), ("CaO", 10.0), ("MgO", 10.0), ("FeO", 10.0), ("NiO", 0.05), ("ZnO", 0.45), ("H2O", 4.5)]);
        let phases: Vec<Phase> =
            [("Olivine", ol), ("Melt", melt)].map(|(n, comp)| Phase { name: n.into(), comp, active: true, restore: true, k_override: None }).into();
        let mut bulk = [0.0; N];
        for i in 0..N {
            bulk[i] = 0.3 * ol[i] + 0.7 * melt[i];
        }
        bulk[FE] += 2.0; // iron that is no longer in the phases
        let nio = 0.3 * 0.4 + 0.7 * 0.05;
        let mut spec = Spec::default();
        spec.extra = vec![Extra { name: "NiO".into(), fit: true, scale: 1.0, bulk: nio, phases: vec![0.4, 0.05], spread: vec![] }];
        let base = Spec::default();
        for mode in [Mode::Wet, Mode::Dry] {
            let (f, f0) = (fit(&bulk, &phases, &spec, mode).unwrap(), fit(&bulk, &phases, &base, mode).unwrap());
            assert_eq!((f.n_fit, f.extra.len(), f.extra[0].fitted), (f0.n_fit + 1, 1, true));
            assert!(f.rmse < 1e-9 && f.extra[0].resid.abs() < 1e-9, "{mode:?} {} {}", f.rmse, f.extra[0].resid);
            assert!(f.y.iter().zip(&f0.y).all(|(a, b)| (a - b).abs() < 1e-9));
            assert!(f.notes.iter().all(|n| !n.contains("exceeds")));
        }
        // Reported only: not a fitted row, and not fitted in the subset fits.
        spec.extra[0].fit = false;
        let f = fit(&bulk, &phases, &spec, Mode::Wet).unwrap();
        assert!(!f.extra[0].fitted && f.extra[0].resid.abs() < 1e-9 && f.n_fit == 5);
        // Oxides that are zero everywhere (TiO2, Cr2O3, MnO, Na2O, K2O, P2O5 here) are not counted.
        spec.extra[0].fit = true;
        assert!(!fit(&bulk, &phases, &spec, Mode::SelectedRaw).unwrap().extra[0].fitted);
        // A wrong bulk value shows as a residual of that row; a small scale gives the row weight on the yields.
        spec.extra[0].bulk = nio + 0.1;
        let f = fit(&bulk, &phases, &spec, Mode::Wet).unwrap();
        assert!(f.extra[0].resid < -0.05 && f.rmse > 1e-3);
        spec.extra[0].scale = 0.01;
        let g = fit(&bulk, &phases, &spec, Mode::Wet).unwrap();
        assert!(g.extra[0].resid.abs() < f.extra[0].resid.abs() && (g.y[0] - f.y[0]).abs() > 1e-3);
        // More of the minor oxide than Other holds is flagged.
        spec.extra[0].bulk = 5.0;
        assert!(fit(&bulk, &phases, &spec, Mode::Wet).unwrap().notes.iter().any(|n| n.contains("exceeds")));
        assert_eq!(residual_rows(&f).len(), N + 1);
    }
}
