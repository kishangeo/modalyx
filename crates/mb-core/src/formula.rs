//! Atoms per formula unit on an oxygen basis and simple endmember proportions.
//! Formulae take all Fe as Fe2+ (total iron as FeO); `droop` estimates Fe3+ from the cation excess.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use crate::comp::Comp;

/// Molar mass, cations and oxygens per oxide formula for the first 11 rows of `comp::NAMES`.
const OX: [(f64, f64, f64); 11] = [
    (60.084, 1.0, 2.0),  // SiO2
    (79.866, 1.0, 2.0),  // TiO2
    (101.961, 2.0, 3.0), // Al2O3
    (151.990, 2.0, 3.0), // Cr2O3
    (71.844, 1.0, 1.0),  // FeO
    (70.937, 1.0, 1.0),  // MnO
    (40.304, 1.0, 1.0),  // MgO
    (56.077, 1.0, 1.0),  // CaO
    (61.979, 2.0, 1.0),  // Na2O
    (94.196, 2.0, 1.0),  // K2O
    (141.945, 2.0, 5.0), // P2O5
];
const SI: usize = 0;
const AL: usize = 2;
const FE: usize = 4;
const MN: usize = 5;
const MG: usize = 6;
const CA: usize = 7;
const NA: usize = 8;
const K: usize = 9;

/// Cations per `oxygens` oxygens (Si, Ti, Al, Cr, Fe, Mn, Mg, Ca, Na, K, P) and their sum.
pub fn apfu(c: &Comp, oxygens: f64) -> Option<([f64; 11], f64)> {
    let mut cat = [0.0; 11];
    let mut o = 0.0;
    for i in 0..11 {
        let mol = c[i].max(0.0) / OX[i].0;
        cat[i] = mol * OX[i].1;
        o += mol * OX[i].2;
    }
    if !(o > 0.0) {
        return None;
    }
    for v in &mut cat {
        *v *= oxygens / o;
    }
    Some((cat, cat.iter().sum()))
}

/// Oxygen basis and ideal cation sum for the anhydrous choices that have one.
pub fn ideal(choice: &str) -> Option<(f64, f64)> {
    Some(match choice {
        "Olivine" => (4.0, 3.0),
        "Orthopyroxene" | "Clinopyroxene" => (6.0, 4.0),
        "Garnet" => (12.0, 8.0),
        "Plagioclase" | "Alkali feldspar" => (8.0, 5.0),
        "Mg-Al spinel" => (4.0, 3.0),
        "Ilmenite" => (3.0, 2.0),
        "Rutile" | "Quartz" => (2.0, 1.0),
        "Nepheline" => (4.0, 3.0),
        _ => return None,
    })
}

/// Stoichiometric Fe3+/total Fe after Droop (1987): F = 2X(1 - T/S) Fe3+ per X oxygens,
/// with T the ideal cation sum and S the cation sum found with all Fe as FeO.
/// For spinels, pyroxenes and garnets; None for other choices or without Fe. Clamped to 0..1:
/// a cation deficit (S < T) gives 0. It assumes full sites, no vacancies and a complete analysis.
pub fn droop(choice: &str, c: &Comp) -> Option<f64> {
    let (x, t) = match choice {
        "Orthopyroxene" | "Clinopyroxene" => (6.0, 4.0),
        "Garnet" => (12.0, 8.0),
        "Mg-Al spinel" | "Chromite/Cr-spinel" | "Magnetite series" => (4.0, 3.0),
        _ => return None,
    };
    let (a, s) = apfu(c, x)?;
    let fe = a[FE] * t / s;
    (fe > 0.0).then(|| (2.0 * x * (1.0 - t / s) / fe).clamp(0.0, 1.0))
}

/// Relative departure of the cation sum from the ideal; None when the choice has no fixed formula.
pub fn stoich_error(choice: &str, c: &Comp) -> Option<f64> {
    let (o, ideal) = ideal(choice)?;
    let (_, sum) = apfu(c, o)?;
    Some((sum - ideal) / ideal)
}

/// Molar Mg# = 100 Mg / (Mg + Fe_total).
pub fn mg_number(c: &Comp) -> Option<f64> {
    let (mg, fe) = (c[MG] / OX[MG].0, c[FE] / OX[FE].0);
    (mg + fe > 0.0).then_some(100.0 * mg / (mg + fe))
}

/// Ternary proportions in %: pyroxene [Wo, En, Fs] with Fs = Fe + Mn (Morimoto 1988), feldspar [An, Ab, Or];
/// None for other choices or an analysis without these cations.
pub fn ternary(choice: &str, c: &Comp) -> Option<[f64; 3]> {
    let m = |i: usize| c[i].max(0.0) / OX[i].0 * OX[i].1;
    let v = match choice {
        "Orthopyroxene" | "Clinopyroxene" => [m(CA), m(MG), m(FE) + m(MN)],
        "Plagioclase" | "Alkali feldspar" => [m(CA), m(NA), m(K)],
        _ => return None,
    };
    let t: f64 = v.iter().sum();
    (t > 0.0).then(|| v.map(|x| 100.0 * x / t))
}

/// Morimoto (1988) Q/(Q + J) of a pyroxene, Q = Ca + Mg + Fe and J = 2 Na (cations): below 0.8 it is
/// a Ca-Na or Na pyroxene, outside the Wo-En-Fs fields.
pub fn quad_fraction(c: &Comp) -> Option<f64> {
    let m = |i: usize| c[i].max(0.0) / OX[i].0 * OX[i].1;
    let (q, j) = (m(CA) + m(MG) + m(FE), 2.0 * m(NA));
    (q + j > 0.0).then_some(q / (q + j))
}

/// One-line formula summary for the review tables.
pub fn summary(choice: &str, c: &Comp) -> String {
    let fe3 = droop(choice, c).map_or(String::new(), |f| format!("; Fe3+/total Fe {f:.2} from stoichiometry (Droop 1987)"));
    let Some((o, ideal)) = ideal(choice) else {
        return mg_number(c).map_or(String::new(), |m| format!("Mg# {m:.1}{fe3}"));
    };
    let Some((a, sum)) = apfu(c, o) else { return String::new() };
    let pct = |x: f64, t: f64| if t > 0.0 { 100.0 * x / t } else { 0.0 };
    let detail = match choice {
        "Olivine" => format!("Fo {:.1}", pct(a[MG], a[MG] + a[FE])),
        "Orthopyroxene" | "Clinopyroxene" => {
            ternary(choice, c).map_or(String::new(), |[wo, en, fs]| format!("En {en:.1} Fs {fs:.1} Wo {wo:.1}"))
        }
        "Garnet" => {
            let t = a[MG] + a[FE] + a[CA] + a[MN];
            format!(
                "Prp {:.1} Alm {:.1} Grs {:.1} Sps {:.1}",
                pct(a[MG], t),
                pct(a[FE], t),
                pct(a[CA], t),
                pct(a[MN], t)
            )
        }
        "Plagioclase" | "Alkali feldspar" => {
            ternary(choice, c).map_or(String::new(), |[an, ab, or]| format!("An {an:.1} Ab {ab:.1} Or {or:.1}"))
        }
        _ => format!("Si {:.3} Al {:.3}", a[SI], a[AL]),
    };
    format!("{detail}; cations {sum:.3} per {o:.0} O (ideal {ideal:.0}); all Fe as Fe2+{fe3}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::comp::from_pairs;

    #[test]
    fn ideal_endmembers() {
        // Forsterite Mg2SiO4 and diopside CaMgSi2O6.
        let fo = from_pairs([("SiO2", 42.71), ("MgO", 57.29)]);
        assert!(stoich_error("Olivine", &fo).unwrap().abs() < 1e-3);
        assert!(summary("Olivine", &fo).starts_with("Fo 100.0"));
        let di = from_pairs([("SiO2", 55.49), ("MgO", 18.61), ("CaO", 25.90)]);
        assert!(stoich_error("Clinopyroxene", &di).unwrap().abs() < 1e-3);
        assert!(summary("Clinopyroxene", &di).starts_with("En 50.0 Fs 0.0 Wo 50.0"));
        // Magnetite Fe3O4 reported as FeO: two of three Fe are ferric. Fayalite-free diopside has no Fe; hedenbergite has none ferric.
        let mt = from_pairs([("FeO", 93.09)]);
        assert!((droop("Magnetite series", &mt).unwrap() - 2.0 / 3.0).abs() < 1e-3);
        let hd = from_pairs([("SiO2", 48.44), ("FeO", 28.96), ("CaO", 22.60)]);
        assert!(droop("Clinopyroxene", &hd).unwrap() < 0.01);
        assert_eq!(droop("Clinopyroxene", &di), None);
        assert_eq!(droop("Olivine", &fo), None);
    }
}
