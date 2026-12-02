//! Seeded Monte Carlo uncertainty: every draw is refitted with the deterministic solver.
//! It propagates the stated scatter; it cannot supply missing independent measurements.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use crate::balance::{fit, Mode, Phase, Spec};
use crate::comp::{self, Comp, N};
use serde::{Deserialize, Serialize};

/// splitmix64: tiny, seedable and identical on every platform.
pub struct Rng(pub u64);

impl Rng {
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
        z ^ (z >> 31)
    }
    pub fn uniform(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn normal(&mut self) -> f64 {
        let u = self.uniform().max(1e-300);
        (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * self.uniform()).cos()
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Quant {
    pub median: f64,
    pub lo68: f64,
    pub hi68: f64,
    pub lo95: f64,
    pub hi95: f64,
}

fn quant(mut v: Vec<f64>) -> Quant {
    v.sort_by(f64::total_cmp);
    let q = |p: f64| {
        if v.is_empty() {
            return f64::NAN;
        }
        let x = p * (v.len() - 1) as f64;
        let (i, f) = (x.floor() as usize, x.fract());
        v[i] + f * (v[(i + 1).min(v.len() - 1)] - v[i])
    };
    Quant { median: q(0.5), lo68: q(0.16), hi68: q(0.84), lo95: q(0.025), hi95: q(0.975) }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct McOut {
    pub mode: Mode,
    pub seed: u64,
    pub attempted: usize,
    pub feasible: usize,
    /// Fraction of feasible draws with at least one phase fitted at zero.
    pub boundary: f64,
    pub names: Vec<String>,
    /// Retained modes, as fractions.
    pub modes: Vec<Quant>,
    pub sum_y: Quant,
    pub fe_pct: Quant,
    pub verdict: String,
    pub notes: Vec<String>,
}

/// Uncertainty in the phase means (not phase heterogeneity). Per phase and draw:
/// with two or more approved analyses, whole analyses are resampled with
/// replacement and averaged; otherwise the mean is perturbed by `sd` if given;
/// otherwise the phase is held fixed. `bulk_sd` perturbs the starting bulk.
pub fn run(
    bulk: &Comp,
    bulk_sd: Option<&Comp>,
    phases: &[Phase],
    spots: &[Vec<Comp>],
    sds: &[Option<Comp>],
    spec: &Spec,
    mode: Mode,
    seed: u64,
    draws: usize,
) -> Result<McOut, String> {
    let central = fit(bulk, phases, spec, mode)?;
    let np = central.idx.len();
    let varies = |j: usize| spots.get(j).map_or(0, |s| s.len()) >= 2 || matches!(sds.get(j), Some(Some(_)));
    if bulk_sd.is_none() && !central.idx.iter().any(|&j| varies(j)) {
        return Err("Nothing to propagate: Monte Carlo needs at least one phase with two or more approved analyses or an entered SD.".into());
    }
    let mut rng = Rng(seed);
    let mut modes = vec![vec![]; np];
    let (mut sum_y, mut fe, mut boundary) = (vec![], vec![], 0usize);
    let jitter = |rng: &mut Rng, c: &Comp, sd: &Comp| -> Comp {
        let mut o = *c;
        for i in 0..N {
            if sd[i] > 0.0 {
                o[i] = (c[i] + sd[i] * rng.normal()).max(0.0);
            }
        }
        o
    };
    let mut drawn = phases.to_vec();
    for _ in 0..draws {
        for (j, p) in phases.iter().enumerate() {
            let sp = spots.get(j).map_or(&[][..], |v| &v[..]);
            drawn[j].comp = if sp.len() >= 2 {
                let pick: Vec<Comp> =
                    (0..sp.len()).map(|_| sp[(rng.uniform() * sp.len() as f64) as usize]).collect();
                comp::mean(&pick)
            } else if let Some(Some(sd)) = sds.get(j) {
                jitter(&mut rng, &p.comp, sd)
            } else {
                p.comp
            };
        }
        let b = bulk_sd.map_or(*bulk, |sd| jitter(&mut rng, bulk, sd));
        let Ok(f) = fit(&b, &drawn, spec, mode) else { continue };
        let Some(pct) = f.fe_pct else { continue };
        for j in 0..np {
            modes[j].push(f.modes[j]);
        }
        sum_y.push(f.sum_y);
        fe.push(pct);
        boundary += f.y.iter().any(|v| *v == 0.0) as usize;
    }
    let feasible = fe.len();
    let fe_q = quant(fe);
    let verdict = if feasible < draws / 2 {
        "Most draws failed: examine the inputs before reporting".to_string()
    } else if fe_q.lo95 > 0.0 {
        "Fe deficit (95 % interval above zero)".to_string()
    } else if fe_q.hi95 < 0.0 {
        "Fe excess (95 % interval below zero)".to_string()
    } else {
        "Indistinguishable from zero (95 % interval spans zero); this is not a demonstration of closure".to_string()
    };
    let mut notes = vec![];
    let fixed: Vec<&str> = central
        .idx
        .iter()
        .filter(|&&j| !varies(j))
        .map(|&j| phases[j].name.as_str())
        .collect();
    if !fixed.is_empty() {
        notes.push(format!(
            "Held fixed (one analysis or none, and no SD entered): {}. Their uncertainty is not in the intervals.",
            fixed.join(", ")
        ));
    }
    if bulk_sd.is_none() {
        notes.push("Starting bulk held fixed: weighing and bulk-analysis errors are not in the intervals.".into());
    }
    Ok(McOut {
        mode,
        seed,
        attempted: draws,
        feasible,
        boundary: if feasible > 0 { boundary as f64 / feasible as f64 } else { 0.0 },
        names: central.names,
        modes: modes.into_iter().map(quant).collect(),
        sum_y: quant(sum_y),
        fe_pct: fe_q,
        verdict,
        notes,
    })
}
