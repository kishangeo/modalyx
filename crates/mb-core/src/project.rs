//! A whole analysis as one serialisable value, and the function that runs it.
//! The interface and the command line both call `run`, so a saved project
//! reproduces the same numbers on another machine without the interface.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use crate::balance::{fit, Fit, Mode, Phase, Spec};
use crate::charge::{joint, Charge, Joint};
use crate::cipw::{self, Norm};
use crate::comp::{Comp, N, NAMES};
use crate::mc::{self, McOut};
use crate::restore::{restore, Restore};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PhaseEntry {
    pub phase: Phase,
    /// One of `qc::CHOICES`.
    pub choice: String,
    /// Spatial domain, relict or quench status: recorded, not used by the whole-charge balance.
    pub domain: String,
    /// Approved analyses behind the mean (empty for a directly entered composition).
    pub spots: Vec<Comp>,
    pub spot_ids: Vec<String>,
    /// Sample SD of the mean's analyses, or a user-entered uncertainty.
    pub sd: Option<Comp>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Meta {
    pub run_id: String,
    pub pressure: String,
    pub temperature: String,
    pub duration: String,
    pub capsule: String,
    pub liner: String,
    pub sample_metal_contact: String,
    pub notes: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    pub software: String,
    pub meta: Meta,
    pub charge: Charge,
    pub phases: Vec<PhaseEntry>,
    /// Index of the melt in `phases`: the Fe/Mg reference for restoration.
    pub melt: Option<usize>,
    pub spec: Spec,
    /// Fit that feeds restoration and Monte Carlo (workbook Inputs B6).
    pub source: Mode,
    /// RMSE tolerance (wt.%) that defines the feasible range of unknown load fractions.
    pub joint_tol: f64,
    pub seed: u64,
    pub draws: usize,
    /// Fe3+/(total Fe) used for the CIPW norm of the melt (0 = all Fe as FeO).
    #[serde(default)]
    pub cipw_fe3: f64,
}

impl Default for Project {
    fn default() -> Self {
        Project {
            software: format!("mb-core {}", env!("CARGO_PKG_VERSION")),
            meta: Meta::default(),
            charge: Charge::default(),
            phases: vec![],
            melt: None,
            spec: Spec::default(),
            source: Mode::Dry,
            joint_tol: 0.05,
            seed: 20261202,
            draws: 2000,
            cipw_fe3: 0.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Results {
    pub bulk: Result<Comp, String>,
    /// Wet mass fraction of each material from the weighed loads, when loads are known.
    pub load_fractions: Vec<f64>,
    pub joint: Option<Result<Joint, String>>,
    pub fits: Vec<(Mode, Result<Fit, String>)>,
    pub restore: Option<Result<Restore, String>>,
    pub mc: Option<Result<McOut, String>>,
}

pub fn run(p: &Project, with_mc: bool) -> Results {
    let phases: Vec<Phase> = p.phases.iter().map(|e| e.phase.clone()).collect();
    let mut out = Results {
        bulk: Err(String::new()),
        load_fractions: vec![],
        joint: None,
        fits: vec![],
        restore: None,
        mc: None,
    };
    let unknown = !p.charge.loads_known && p.charge.geometry.n_materials() > 1;
    if unknown {
        let j = joint(&p.charge, &phases, &p.spec, p.joint_tol);
        out.bulk = j.as_ref().map(|j| j.bulk).map_err(|e| e.clone());
        out.joint = Some(j);
    } else {
        match p.charge.bulk() {
            Ok((b, s)) => {
                out.bulk = Ok(b);
                out.load_fractions = s;
            }
            Err(e) => out.bulk = Err(e),
        }
    }
    let Ok(bulk) = out.bulk.clone() else { return out };
    for mode in Mode::ALL {
        // Load fractions solved on one basis give a bulk on that basis only.
        let wet_fit = mode == Mode::Wet || (!p.spec.selected_dry && matches!(mode, Mode::SelectedRaw | Mode::SelectedNorm));
        let r = if unknown && wet_fit == p.spec.selected_dry {
            Err("Not available: the load fractions were solved on the other basis. Enter weighed loads to compare wet and dry.".to_string())
        } else {
            fit(&bulk, &phases, &p.spec, mode)
        };
        out.fits.push((mode, r));
    }
    let source = out.fits.iter().find(|(m, _)| *m == p.source).and_then(|(_, r)| r.as_ref().ok());
    if let Some(f) = source {
        out.restore = Some(restore(f, &phases, p.melt));
        if with_mc {
            let spots: Vec<Vec<Comp>> = p.phases.iter().map(|e| e.spots.clone()).collect();
            let sds: Vec<Option<Comp>> = p.phases.iter().map(|e| e.sd).collect();
            out.mc = Some(mc::run(&bulk, None, &phases, &spots, &sds, &p.spec, p.source, p.seed, p.draws));
        }
    }
    out
}

fn num(v: f64) -> String {
    format!("{v:.6}")
}

/// CIPW norm of every melt-class phase (and of the phase marked as the melt).
pub fn melt_norms(p: &Project) -> Vec<(String, Norm)> {
    p.phases
        .iter()
        .enumerate()
        .filter(|(j, e)| crate::qc::is_melt(&e.choice) || p.melt == Some(*j))
        .map(|(_, e)| (e.phase.name.clone(), cipw::norm(&cipw::Input::from_comp(&e.phase.comp, p.cipw_fe3))))
        .collect()
}

/// Plain CSV report: opens directly in Excel.
pub fn report_csv(p: &Project, r: &Results) -> String {
    let mut s = String::new();
    for cells in report_rows(p, r) {
        let row: Vec<String> = cells
            .into_iter()
            .map(|c| if c.contains([',', '"', '\n']) { format!("\"{}\"", c.replace('"', "\"\"")) } else { c })
            .collect();
        s.push_str(&row.join(","));
        s.push('\n');
    }
    s
}

/// The report as rows of cells: the CSV and the Excel export are both written from this.
pub fn report_rows(p: &Project, r: &Results) -> Vec<Vec<String>> {
    let mut s: Vec<Vec<String>> = vec![];
    let mut line = |cells: Vec<String>| s.push(cells);
    line(vec!["Phase mass balance and Fe deficit report".into()]);
    line(vec!["Author".into(), "Kishan Tiwari".into()]);
    line(vec!["Software".into(), p.software.clone()]);
    for (k, v) in [
        ("Run ID", &p.meta.run_id),
        ("Pressure", &p.meta.pressure),
        ("Temperature", &p.meta.temperature),
        ("Duration", &p.meta.duration),
        ("Capsule", &p.meta.capsule),
        ("Liner", &p.meta.liner),
        ("Sample-metal contact", &p.meta.sample_metal_contact),
        ("Notes", &p.meta.notes),
    ] {
        line(vec![k.into(), v.clone()]);
    }
    line(vec!["Charge".into(), p.charge.geometry.label().into()]);
    line(vec!["Loads".into(), if p.charge.loads_known { "weighed".into() } else { "solved from chemistry".into() }]);
    if let Some(Ok(j)) = &r.joint {
        for (k, m) in p.charge.materials.iter().take(j.s.len()).enumerate() {
            line(vec![format!("Load fraction {}", m.name), num(j.s[k]), num(j.range[k].0), num(j.range[k].1)]);
        }
        for n in &j.notes {
            line(vec!["Note".into(), n.clone()]);
        }
    }
    match &r.bulk {
        Ok(b) => {
            line(vec![]);
            line(std::iter::once("Component".to_string()).chain(NAMES.iter().map(|n| n.to_string())).collect());
            line(std::iter::once("Starting bulk (wt.%)".to_string()).chain(b.iter().map(|v| num(*v))).collect());
        }
        Err(e) => line(vec!["Bulk error".into(), e.clone()]),
    }
    for e in &p.phases {
        line(std::iter::once(format!("{} [{}; n={}]", e.phase.name, e.choice, e.spots.len()))
            .chain(e.phase.comp.iter().map(|v| num(*v)))
            .collect());
    }
    for (mode, f) in &r.fits {
        line(vec![]);
        line(vec![format!("Fit: {}", mode.label())]);
        let f = match f {
            Ok(f) => f,
            Err(e) => {
                line(vec!["Error".into(), e.clone()]);
                continue;
            }
        };
        line(vec!["Status".into(), f.status.clone()]);
        line(vec!["Basis".into(), if f.dry_basis { "dry".into() } else { "wet".into() }]);
        line(vec!["Weighted SS".into(), num(f.wss)]);
        line(vec!["RMSE (fitted space)".into(), num(f.rmse)]);
        line(vec!["Fitted oxides".into(), f.n_fit.to_string()]);
        line(vec!["Sum of yields".into(), num(f.sum_y)]);
        line(vec!["Gram determinant".into(), format!("{:e}", f.gram_det)]);
        line(vec!["Fe deficit D (g FeO eq. per 100 g initial)".into(), num(f.fe_d)]);
        line(vec!["Fe deficit (% of initial Fe)".into(), f.fe_pct.map_or("undefined (no initial Fe)".into(), num)]);
        line(vec!["Fe deficit (g Fe per 100 g initial)".into(), num(f.fe_elem)]);
        line(vec!["Phase".into(), "Yield y".into(), "Retained mode (wt.%)".into()]);
        for j in 0..f.names.len() {
            line(vec![f.names[j].clone(), num(f.y[j]), num(100.0 * f.modes[j])]);
        }
        line(vec!["Oxide".into(), "Target".into(), "Calculated".into(), "Calc - target".into(), "Fitted".into()]);
        for i in 0..N {
            line(vec![NAMES[i].into(), num(f.bulk[i]), num(f.calc[i]), num(f.resid[i]), (f.fitted[i] as u8).to_string()]);
        }
        for n in &f.notes {
            line(vec!["Note".into(), n.clone()]);
        }
    }
    if let Some(res) = &r.restore {
        line(vec![]);
        line(vec![format!("Fe restoration from {} (conditional sensitivity model)", p.source.label())]);
        match res {
            Err(e) => line(vec!["Not run".into(), e.clone()]),
            Ok(x) => {
                let f = r.fits.iter().find(|(m, _)| *m == p.source).and_then(|(_, f)| f.as_ref().ok()).unwrap();
                line(vec!["Status".into(), x.status.clone()]);
                line(vec!["Restored melt FeOT/MgO (bisection)".into(), num(x.z)]);
                line(vec!["Analytic root".into(), num(x.z_direct)]);
                line(vec!["Fe closure".into(), format!("{:e}", x.fe_closure)]);
                line(vec!["Phase".into(), "k".into(), "Fe addition per old mass".into(), "Restored yield".into(), "Restored mode (wt.%)".into()]);
                for j in 0..f.names.len() {
                    line(vec![f.names[j].clone(), num(x.k[j]), num(x.delta[j]), num(x.y[j]), num(100.0 * x.modes[j])]);
                }
                line(std::iter::once("Restored composition".to_string()).chain(NAMES.iter().map(|n| n.to_string())).collect());
                for j in 0..f.names.len() {
                    line(std::iter::once(f.names[j].clone()).chain(x.comps[j].iter().map(|v| num(*v))).collect());
                }
            }
        }
    }
    if let Some(Ok(m)) = &r.mc {
        line(vec![]);
        line(vec![format!("Monte Carlo on {} (uncertainty of the means)", m.mode.label())]);
        line(vec!["Seed".into(), m.seed.to_string()]);
        line(vec!["Draws attempted / feasible".into(), m.attempted.to_string(), m.feasible.to_string()]);
        line(vec!["Boundary fraction".into(), num(m.boundary)]);
        line(vec!["Verdict".into(), m.verdict.clone()]);
        line(vec!["Quantity".into(), "Median".into(), "16 %".into(), "84 %".into(), "2.5 %".into(), "97.5 %".into()]);
        let q = |name: String, q: &mc::Quant, k: f64| {
            vec![name, num(k * q.median), num(k * q.lo68), num(k * q.hi68), num(k * q.lo95), num(k * q.hi95)]
        };
        for j in 0..m.names.len() {
            line(q(format!("{} mode (wt.%)", m.names[j]), &m.modes[j], 100.0));
        }
        line(q("Sum of yields".into(), &m.sum_y, 1.0));
        line(q("Fe deficit (%)".into(), &m.fe_pct, 1.0));
        for n in &m.notes {
            line(vec!["Note".into(), n.clone()]);
        }
    }
    let norms = melt_norms(p);
    if !norms.is_empty() {
        let col = |label: &str, f: &dyn Fn(&(String, Norm)) -> String| -> Vec<String> {
            std::iter::once(label.to_string()).chain(norms.iter().map(f)).collect()
        };
        line(vec![]);
        line(vec![format!(
            "CIPW norm (Hollocher workbook steps after Johannsen 1931; volatile-free, normalised to 100 %; Fe3+/total Fe = {})",
            p.cipw_fe3
        )]);
        line(col("Corrected analysis (wt.%)", &|x| x.0.clone()));
        for (k, name) in cipw::PCT.iter().enumerate().take(11) {
            line(col(name, &|x| num(x.1.corrected[k])));
        }
        line(col("Cr2O3", &|x| num(x.1.corrected[19])));
        line(col("Normative mineral (wt.%)", &|x| x.0.clone()));
        for (k, name) in cipw::MINERALS.iter().enumerate() {
            if norms.iter().any(|(_, n)| n.wt[k] != 0.0) {
                line(col(name, &|x| num(x.1.wt[k])));
            }
        }
        line(col("Total", &|x| num(x.1.total)));
        line(col("Normative mineral (vol.%)", &|x| x.0.clone()));
        for (k, name) in cipw::MINERALS.iter().enumerate() {
            if norms.iter().any(|(_, n)| n.vol[k] != 0.0) {
                line(col(name, &|x| num(x.1.vol[k])));
            }
        }
        line(col("Density of the normative assemblage (g/cc)", &|x| num(x.1.density)));
        line(col("100 Ca/(Ca+Na) in plagioclase", &|x| num(x.1.an)));
        line(col("100 Mg/(Mg+Fe2+) in rock", &|x| num(x.1.mg_rock)));
        line(col("100 Mg/(Mg+Fe2+) in silicates", &|x| num(x.1.mg_sil)));
        line(col("Differentiation index", &|x| num(x.1.di)));
    }
    s
}
