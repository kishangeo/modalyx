//! Fe restoration at fixed non-Fe inventories (workbook tab Fe_restore).
//! A conditional sensitivity model, not a recovered equilibrium assemblage.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use crate::balance::{Fit, Phase};
use crate::comp::{Comp, FE, MG, N};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Restore {
    pub status: String,
    /// Restored melt FeOT/MgO from 60 bracketed bisections.
    pub z: f64,
    /// Analytic root of the linear problem (cross-check).
    pub z_direct: f64,
    pub k: Vec<f64>,
    /// Restored FeOT per old phase mass, R_j.
    pub r: Vec<f64>,
    /// delta_j = R_j - measured FeOT_j; negative values mean redistribution.
    pub delta: Vec<f64>,
    pub y: Vec<f64>,
    pub modes: Vec<f64>,
    pub comps: Vec<Comp>,
    /// sum(y_j R_j) - B_FeOT; zero when the target inventory is met.
    pub fe_closure: f64,
}

/// `phases` is the slice the fit was run on; `melt` indexes into it.
pub fn restore(fit: &Fit, phases: &[Phase], melt: Option<usize>) -> Result<Restore, String> {
    let m = melt
        .and_then(|m| fit.idx.iter().position(|&j| j == m))
        .ok_or("Restoration needs an active melt as the Fe/Mg reference. A melt-free run needs a separate reference pair or an independent allocation.")?;
    let (fe_m, mg_m) = (fit.comps[m][FE], fit.comps[m][MG]);
    if !(fe_m > 0.0 && mg_m > 0.0) {
        return Err("Melt FeOT and MgO must both be above zero".into());
    }
    let np = fit.idx.len();
    let mut k = vec![0.0; np];
    let mut on = vec![false; np];
    for j in 0..np {
        let p = &phases[fit.idx[j]];
        let c = &fit.comps[j];
        let measured = if c[MG] > 0.0 { (c[FE] / c[MG]) / (fe_m / mg_m) } else { 0.0 };
        k[j] = if j == m { 1.0 } else { p.k_override.unwrap_or(measured) };
        if k[j] < 0.0 {
            return Err(format!("{}: k must not be negative", fit.names[j]));
        }
        // A phase without Mg cannot take Fe through an Fe/Mg ratio: it keeps its measured FeOT.
        on[j] = (p.restore || j == m) && c[MG] > 0.0;
    }
    let target = fit.bulk[FE];
    let fixed: f64 = (0..np).filter(|&j| !on[j]).map(|j| fit.y[j] * fit.comps[j][FE]).sum();
    let coef: f64 = (0..np).filter(|&j| on[j]).map(|j| fit.y[j] * fit.comps[j][MG] * k[j]).sum();
    if !(coef > 0.0) {
        return Err("No restorable Fe: every selected phase has zero yield, Mg or k".into());
    }
    if target < fixed {
        return Err("Unbracketed root: the fixed phases alone hold more Fe than the bulk".into());
    }
    let z_direct = (target - fixed) / coef;
    let f = |z: f64| fixed + coef * z - target;
    let (mut lo, mut hi) = (0.0, 1.0);
    while f(hi) < 0.0 {
        hi *= 2.0;
    }
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if f(mid) < 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let z = 0.5 * (lo + hi);

    let mut out = Restore {
        status: "Conditional restoration".into(),
        z,
        z_direct,
        k,
        r: vec![],
        delta: vec![],
        y: vec![],
        modes: vec![],
        comps: vec![],
        fe_closure: 0.0,
    };
    for j in 0..np {
        let c = &fit.comps[j];
        let r = if on[j] { out.k[j] * z * c[MG] } else { c[FE] };
        let d = r - c[FE];
        let t = 1.0 + d / 100.0;
        if !(t > 0.0) {
            return Err(format!("{}: restoration removes the whole phase mass", fit.names[j]));
        }
        let mut nc = [0.0; N];
        for i in 0..N {
            nc[i] = if i == FE { r / t } else { c[i] / t };
        }
        out.r.push(r);
        out.delta.push(d);
        out.y.push(fit.y[j] * t);
        out.comps.push(nc);
        out.fe_closure += fit.y[j] * r;
    }
    out.fe_closure -= target;
    let s: f64 = out.y.iter().sum();
    out.modes = out.y.iter().map(|v| v / s).collect();
    if out.delta.iter().any(|d| *d < -1e-8) {
        out.status = "Redistribution, not addition".into();
    }
    Ok(out)
}
