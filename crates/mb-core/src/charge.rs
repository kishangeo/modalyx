//! Charge geometry: single, layered A|B and sandwich A|B|A or A|B|C.
//! Materials and positions are separate, so one material can fill both outer layers.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use crate::balance::{fit, Fit, Mode, Phase, Spec};
use crate::comp::{self, Comp, N};
use crate::solve::bounded_ls;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Geometry {
    Single,
    Bilayer,
    SandwichABA,
    SandwichABC,
}

impl Geometry {
    pub const ALL: [Geometry; 4] =
        [Geometry::Single, Geometry::Bilayer, Geometry::SandwichABA, Geometry::SandwichABC];
    /// Material index at each position, top to bottom.
    pub fn layers(self) -> &'static [usize] {
        match self {
            Geometry::Single => &[0],
            Geometry::Bilayer => &[0, 1],
            Geometry::SandwichABA => &[0, 1, 0],
            Geometry::SandwichABC => &[0, 1, 2],
        }
    }
    pub fn n_materials(self) -> usize {
        self.layers().iter().max().unwrap() + 1
    }
    pub fn label(self) -> &'static str {
        match self {
            Geometry::Single => "Single charge (A)",
            Geometry::Bilayer => "Layered (A | B)",
            Geometry::SandwichABA => "Sandwich (A | B | A)",
            Geometry::SandwichABC => "Sandwich (A | B | C)",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Material {
    pub name: String,
    /// As-loaded composition, wt.% of the weighed (wet) material, H2O and CO2 included.
    pub comp: Comp,
    /// Minor oxides that have balance rows of their own (name, wt.% as loaded). Part of Other.
    #[serde(default)]
    pub minor: Vec<(String, f64)>,
    /// 1 SD of each component of `comp` (wt.%, absolute); zero = taken as exact.
    #[serde(default)]
    pub sd: Comp,
}

impl Material {
    /// A material that is weighed in must have a composition, and one that adds up to a plausible total:
    /// 0 is an empty form, far above 100 wt.% a typing error (a mass, or a misplaced decimal point).
    pub fn check(&self) -> Result<(), String> {
        let t = comp::total(&self.comp);
        if !(t > 0.0) {
            return Err(format!("{}: enter the composition", self.name));
        }
        if t > 110.0 {
            return Err(format!("{}: the composition adds up to {t:.1} wt.%; check it (wt.% of the loaded material, near 100)", self.name));
        }
        Ok(())
    }

    pub fn minor_of(&self, name: &str) -> f64 {
        self.minor.iter().find(|m| m.0.eq_ignore_ascii_case(name)).map_or(0.0, |m| m.1)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Charge {
    pub geometry: Geometry,
    /// Always three slots; the geometry decides how many are used.
    pub materials: Vec<Material>,
    /// Weighed mass loaded at each position (any one unit), top to bottom.
    pub masses: [f64; 3],
    /// False: solve the load fractions from the chemistry.
    pub loads_known: bool,
    /// 1 SD of each weighed layer mass, in the unit of `masses`; zero = taken as exact.
    #[serde(default)]
    pub weigh_sd: f64,
}

impl Default for Charge {
    fn default() -> Self {
        Charge {
            geometry: Geometry::Single,
            materials: ["A", "B", "C"]
                .iter()
                .map(|n| Material { name: format!("Starting material {n}"), comp: [0.0; N], minor: vec![], sd: [0.0; N] })
                .collect(),
            masses: [1.0; 3],
            loads_known: true,
            weigh_sd: 0.0,
        }
    }
}

impl Charge {
    /// True when an uncertainty of a used starting composition or of the weighing is entered.
    /// Several layers that count as weighed but still hold the 1.00 each starts with: probably never entered.
    pub fn masses_untouched(&self) -> bool {
        self.geometry != Geometry::Single && self.loads_known && self.masses[..self.geometry.layers().len()].iter().all(|m| *m == 1.0)
    }

    pub fn uncertain(&self) -> bool {
        let nk = self.geometry.n_materials();
        (nk > 1 && self.weigh_sd > 0.0) || self.materials.iter().take(nk).any(|m| m.sd.iter().any(|v| *v > 0.0))
    }

    /// One Monte Carlo draw of the whole-charge bulk: every starting composition and
    /// every weighed mass gets an independent normal error.
    pub fn draw(&self, rng: &mut crate::mc::Rng) -> Option<Comp> {
        let mut c = self.clone();
        for m in &mut c.materials {
            m.comp = crate::mc::jitter(rng, &m.comp, &m.sd);
        }
        if self.weigh_sd > 0.0 {
            for l in 0..self.geometry.layers().len() {
                c.masses[l] = (c.masses[l] + self.weigh_sd * rng.normal()).max(0.0);
            }
        }
        c.bulk().ok().map(|b| b.0)
    }

    /// Whole-charge bulk from weighed loads: component masses are summed before any
    /// normalisation, B_i = sum(m_l B_i,mat(l)) / sum(m_l). Also returns the wet mass
    /// fraction of each material.
    pub fn bulk(&self) -> Result<(Comp, Vec<f64>), String> {
        let layers = self.geometry.layers();
        let mt: f64 = layers.iter().enumerate().map(|(l, _)| self.masses[l]).sum();
        if !(mt > 0.0) || layers.iter().enumerate().any(|(l, _)| self.masses[l] < 0.0) {
            return Err("Loaded masses must be non-negative and sum to more than zero".into());
        }
        let mut b = [0.0; N];
        let mut s = vec![0.0; self.geometry.n_materials()];
        for (l, &k) in layers.iter().enumerate() {
            if self.masses[l] > 0.0 {
                self.materials[k].check()?;
            }
            s[k] += self.masses[l] / mt;
            for i in 0..N {
                b[i] += self.masses[l] / mt * self.materials[k].comp[i];
            }
        }
        if !(comp::total(&b) > 0.0) {
            return Err("Enter the starting composition".into());
        }
        Ok((b, s))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Joint {
    /// Best-fit mass fraction of each starting material on the fitted basis.
    pub s: Vec<f64>,
    /// Range of each fraction whose fit stays within `tol` of the best RMSE.
    pub range: Vec<(f64, f64)>,
    pub bulk: Comp,
    pub dry_basis: bool,
    pub notes: Vec<String>,
}

/// Unknown loads: solve sum_k s_k B_ik = sum_j y_j C_ij on the conserved oxides with
/// s >= 0, sum(s) = 1, y >= 0, then profile each s_k over a grid to get its feasible range.
pub fn joint(
    charge: &Charge,
    phases: &[Phase],
    spec: &Spec,
    tol: f64,
) -> Result<Joint, String> {
    let nk = charge.geometry.n_materials();
    if nk < 2 {
        return Err("A single starting material has no load fraction to solve".into());
    }
    // Load fractions come from the 14 components; minor-oxide rows join the fits afterwards.
    let spec = &Spec { extra: vec![], ..spec.clone() };
    let mode = if spec.selected_dry { Mode::Dry } else { Mode::Wet };
    let mats: Vec<Comp> = (0..nk)
        .map(|k| {
            let m = &charge.materials[k];
            m.check()?;
            if spec.selected_dry {
                comp::dry(&m.comp).ok_or(format!("{}: enter the composition", m.name))
            } else if comp::total(&m.comp) > 0.0 {
                Ok(m.comp)
            } else {
                Err(format!("{}: enter the composition", m.name))
            }
        })
        .collect::<Result<_, _>>()?;
    let mix = |s: &[f64]| -> Comp {
        let mut b = [0.0; N];
        for k in 0..nk {
            for i in 0..N {
                b[i] += s[k] * mats[k][i];
            }
        }
        b
    };
    // Optimum: one bounded least-squares problem in (s, y) with target zero.
    let probe: Fit = fit(&mix(&vec![1.0 / nk as f64; nk]), phases, spec, mode)?;
    let rows: Vec<usize> = (0..N).filter(|&i| probe.fitted[i]).collect();
    let np = probe.idx.len();
    if nk + np > 16 {
        return Err("Too many unknowns for the joint solve".into());
    }
    let a: Vec<Vec<f64>> = rows
        .iter()
        .map(|&i| {
            (0..nk)
                .map(|k| mats[k][i] / spec.scale[i])
                .chain((0..np).map(|j| -probe.comps[j][i] / spec.scale[i]))
                .collect()
        })
        .collect();
    let eq: Vec<usize> = (0..nk).collect();
    if nk + np > 16 {
        return Err(format!("{nk} starting materials and {np} phases are more than the 16 unknowns the fit handles"));
    }
    let sol = bounded_ls(&a, &vec![0.0; rows.len()], nk + np, Some(&eq))
        .ok_or("No feasible load fractions")?;
    let s: Vec<f64> = sol.x[..nk].to_vec();
    let best = fit(&mix(&s), phases, spec, mode)?;

    // Profile on a 1 % grid over the simplex.
    let mut range = vec![(f64::INFINITY, f64::NEG_INFINITY); nk];
    let steps = 100usize;
    let mut visit = |g: &[f64]| {
        if let Ok(f) = fit(&mix(g), phases, spec, mode) {
            if f.rmse <= best.rmse + tol {
                for k in 0..nk {
                    range[k].0 = range[k].0.min(g[k]);
                    range[k].1 = range[k].1.max(g[k]);
                }
            }
        }
    };
    for i in 0..=steps {
        let s0 = i as f64 / steps as f64;
        if nk == 2 {
            visit(&[s0, 1.0 - s0]);
        } else {
            for j in 0..=(steps - i) {
                let s1 = j as f64 / steps as f64;
                visit(&[s0, s1, (1.0 - s0 - s1).max(0.0)]);
            }
        }
    }
    for k in 0..nk {
        range[k].0 = range[k].0.min(s[k]);
        range[k].1 = range[k].1.max(s[k]);
    }

    let mut notes = vec![format!(
        "Load fractions solved from chemistry on the {} basis (fit tolerance {tol} wt.% RMSE). They are mass fractions of the {} starting materials.",
        if spec.selected_dry { "dry" } else { "wet" },
        if spec.selected_dry { "dry" } else { "wet" },
    )];
    for k in 0..nk {
        if range[k].1 - range[k].0 > 0.2 {
            notes.push(format!(
                "{} is poorly constrained by chemistry ({:.0}-{:.0} %): weighed layer masses would resolve it.",
                charge.materials[k].name,
                100.0 * range[k].0,
                100.0 * range[k].1
            ));
        }
    }
    if charge.geometry == Geometry::SandwichABA {
        notes.push("A | B | A: only the total mass of A enters the whole-charge balance. Chemistry cannot split it between the two outer layers.".into());
    }
    Ok(Joint { s, range, bulk: mix(&sol.x[..nk]), dry_basis: spec.selected_dry, notes })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weighed_material_needs_a_plausible_composition() {
        let mut c = Charge { geometry: Geometry::Bilayer, ..Charge::default() };
        c.materials[0].comp[0] = 50.0;
        c.materials[0].comp[1] = 50.0;
        // B is weighed in but empty.
        assert!(c.bulk().unwrap_err().contains("Starting material B"));
        c.materials[1].comp = c.materials[0].comp;
        assert!(c.bulk().is_ok());
        // A misplaced decimal point: far above 100 wt.%.
        c.materials[1].comp[0] = 1e6;
        assert!(c.bulk().unwrap_err().contains("adds up to"));
        // Weighed at zero mass: its composition does not matter.
        c.masses[1] = 0.0;
        assert!(c.bulk().is_ok());
    }
}
