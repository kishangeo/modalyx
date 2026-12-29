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

/// `c` with a normal error of `sd` on every component that has one, floored at zero.
pub fn jitter(rng: &mut Rng, c: &Comp, sd: &Comp) -> Comp {
    let mut o = *c;
    for i in 0..N {
        if sd[i] > 0.0 {
            o[i] = (c[i] + sd[i] * rng.normal()).max(0.0);
        }
    }
    o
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

/// How often a nominal 95 % percentile interval of a resampled mean holds the true mean (normal scatter);
/// see the test `few_analyses_are_covered_less`.
pub const FEW: &str = "for the mean of one oxide, the 95 % interval holds the true value about 50 % of the time with 2 analyses, 70 % with 3 and 80 % with 4";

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
    /// Feasible draws, kept for the charts only: Fe deficit (%) and, per phase, the retained mode (fraction).
    #[serde(skip)]
    pub fe_draws: Vec<f64>,
    #[serde(skip)]
    pub mode_draws: Vec<Vec<f64>>,
}

/// Uncertainty in the phase means (not phase heterogeneity). Per phase and draw:
/// with two or more approved analyses, whole analyses are resampled with
/// replacement and averaged; otherwise the mean is perturbed by `sd` if given;
/// otherwise the phase is held fixed. `bulk_draw` gives the starting bulk of a draw
/// (analytical and weighing errors of the starting materials); None holds it fixed.
///
/// With `single`, one analysis is drawn per phase instead of a resampled mean: the
/// intervals then show what phase heterogeneity (zoning, mixed populations) does to
/// the result, which is wider than the uncertainty of the means.
#[allow(clippy::too_many_arguments)]
pub fn run(
    bulk: &Comp,
    bulk_draw: Option<&dyn Fn(&mut Rng) -> Option<Comp>>,
    phases: &[Phase],
    spots: &[Vec<Comp>],
    sds: &[Option<Comp>],
    spec: &Spec,
    mode: Mode,
    seed: u64,
    draws: usize,
    single: bool,
) -> Result<McOut, String> {
    let central = fit(bulk, phases, spec, mode)?;
    let np = central.idx.len();
    let varies = |j: usize| spots.get(j).map_or(0, |s| s.len()) >= 2 || matches!(sds.get(j), Some(Some(_)));
    if bulk_draw.is_none() && !central.idx.iter().any(|&j| varies(j)) {
        return Err("Nothing to propagate: Monte Carlo needs a phase with two or more approved analyses, or an entered standard deviation: of a typed phase on the Phases page, or of the starting composition on the Charge page".into());
    }
    let mut rng = Rng(seed);
    let mut modes = vec![vec![]; np];
    let (mut sum_y, mut fe, mut boundary) = (vec![], vec![], 0usize);
    let mut drawn = phases.to_vec();
    let mut spec_d = spec.clone();
    let minor_varies = spec.extra.iter().any(|e| e.spread.iter().any(|s| s.0 > 0.0 && s.1 >= 2));
    for _ in 0..draws {
        for (j, p) in phases.iter().enumerate() {
            let sp = spots.get(j).map_or(&[][..], |v| &v[..]);
            drawn[j].comp = if sp.len() >= 2 {
                let pick: Vec<Comp> =
                    (0..if single { 1 } else { sp.len() }).map(|_| sp[(rng.uniform() * sp.len() as f64) as usize]).collect();
                comp::mean(&pick)
            } else if let Some(Some(sd)) = sds.get(j) {
                jitter(&mut rng, &p.comp, sd)
            } else {
                p.comp
            };
        }
        // ponytail: a minor oxide is drawn from its own mean and SD, not with the major oxides of the same
        // analyses (the project keeps only the statistics); store the minor values per analysis to resample them together.
        for (e, e0) in spec_d.extra.iter_mut().zip(&spec.extra) {
            for (j, &(sd, n)) in e0.spread.iter().enumerate() {
                if sd > 0.0 && n >= 2 {
                    let se = if single { sd } else { sd / (n as f64).sqrt() };
                    e.phases[j] = (e0.phases[j] + se * rng.normal()).max(0.0);
                }
            }
        }
        let Some(b) = bulk_draw.map_or(Some(*bulk), |d| d(&mut rng)) else { continue };
        let Ok(f) = fit(&b, &drawn, &spec_d, mode) else { continue };
        let Some(pct) = f.fe_pct else { continue };
        for j in 0..np {
            modes[j].push(f.modes[j]);
        }
        sum_y.push(f.sum_y);
        fe.push(pct);
        boundary += f.y.contains(&0.0) as usize;
    }
    let feasible = fe.len();
    let (fe_draws, mode_draws) = (fe.clone(), modes.clone());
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
    // With every phase held fixed the note about the held phases says it all.
    if central.idx.iter().any(|&j| varies(j)) {
    notes.push(if single {
        "One analysis per phase and draw: the intervals show the effect of phase heterogeneity and are wider than the uncertainty of the means.".to_string()
    } else {
        "Intervals describe uncertainty in the phase means, not phase heterogeneity.".to_string()
    });
    }
    let few: Vec<String> = central.idx.iter().filter(|&&j| (2..5).contains(&spots.get(j).map_or(0, Vec::len))).map(|&j| format!("{} ({})", phases[j].name, spots[j].len())).collect();
    if !single && !few.is_empty() {
        notes.push(format!("Few analyses: {}. Resampling so few gives intervals that are too narrow: {FEW}. Measure more points, or treat the intervals as a lower limit.", few.join(", ")));
    }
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
    if !spec.extra.is_empty() {
        notes.push(if minor_varies {
            "Minor-oxide rows vary with the uncertainty of their phase means, drawn apart from the major oxides.".to_string()
        } else {
            "Minor-oxide rows are held at their phase means in every draw (no scatter is known for them).".to_string()
        });
    }
    notes.push(if bulk_draw.is_none() {
        "Starting bulk held fixed: weighing and bulk-analysis errors are not in the intervals (enter them on the Charge page).".to_string()
    } else {
        "The starting bulk varies with the entered uncertainties of the starting compositions and the weighed masses.".to_string()
    });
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
        fe_draws,
        mode_draws,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::balance::Extra;

    /// The percentages of `FEW`, and the note that carries them.
    #[test]
    fn few_analyses_are_covered_less() {
        let mut rng = Rng(3);
        for (n, share) in [(2, 0.50), (3, 0.70), (4, 0.80)] {
            let hits = (0..4000).filter(|_| {
                let x: Vec<f64> = (0..n).map(|_| rng.normal()).collect();
                let q = quant((0..300).map(|_| (0..n).map(|_| x[(rng.uniform() * n as f64) as usize]).sum::<f64>() / n as f64).collect());
                q.lo95 <= 0.0 && q.hi95 >= 0.0
            }).count();
            assert!((hits as f64 / 4000.0 - share).abs() < 0.03, "{n}: {hits}");
        }
        let c = |si: f64, mg: f64| comp::from_pairs([("SiO2", si), ("MgO", mg), ("FeO", 100.0 - si - mg)]);
        let phases: Vec<Phase> = [("Olivine", c(40.0, 45.0)), ("Melt", c(55.0, 20.0))].map(|(n, comp)| Phase { name: n.into(), comp, active: true, restore: true, k_override: None }).into();
        let spots = vec![vec![c(39.8, 45.1), c(40.2, 44.9)], (0..6).map(|k| c(54.5 + 0.2 * k as f64, 20.0)).collect()];
        let notes = |single| run(&c(47.0, 33.0), None, &phases, &spots, &[], &Spec::default(), Mode::Dry, 7, 100, single).unwrap().notes.join(" ");
        assert!(notes(false).contains("Few analyses: Olivine (2). ") && !notes(true).contains("Few analyses"), "{}", notes(false));
    }

    /// A fitted minor-oxide row with scatter widens the intervals; without scatter it is held fixed.
    #[test]
    fn minor_oxide_rows_vary() {
        let c = |pairs: &[(&str, f64)]| comp::from_pairs(pairs.iter().copied());
        let ol = c(&[("SiO2", 40.0), ("MgO", 45.0), ("FeO", 14.0), ("NiO", 0.4)]);
        let melt = c(&[("SiO2", 50.0), ("Al2O3", 15.0), ("CaO", 10.0), ("MgO", 10.0), ("FeO", 10.0), ("NiO", 0.05)]);
        let phases: Vec<Phase> =
            [("Olivine", ol), ("Melt", melt)].map(|(n, comp)| Phase { name: n.into(), comp, active: true, restore: true, k_override: None }).into();
        let mut bulk = [0.0; N];
        for i in 0..N {
            bulk[i] = 0.3 * ol[i] + 0.7 * melt[i];
        }
        let spots = vec![vec![ol, ol], vec![melt, melt]];
        let mut spec = Spec::default();
        spec.extra = vec![Extra { name: "NiO".into(), fit: true, scale: 0.01, bulk: 0.155, phases: vec![0.4, 0.05], spread: vec![(0.0, 2), (0.0, 2)] }];
        let width = |spec: &Spec| {
            let m = run(&bulk, None, &phases, &spots, &[], spec, Mode::Dry, 7, 300, false).unwrap();
            (m.modes[0].hi95 - m.modes[0].lo95, m.notes.join(" "))
        };
        let (w0, n0) = width(&spec);
        assert!(w0 < 1e-12 && n0.contains("held at their phase means"), "{w0} {n0}");
        spec.extra[0].spread = vec![(0.05, 4), (0.0, 2)];
        let (w1, n1) = width(&spec);
        assert!(w1 > 1e-4 && n1.contains("vary with the uncertainty"), "{w1} {n1}");
    }
}
