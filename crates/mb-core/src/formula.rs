//! Atoms per formula unit on an oxygen basis and simple endmember proportions.
//! All Fe is taken as Fe2+ (total iron as FeO); nothing here estimates Fe3+.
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

/// Relative departure of the cation sum from the ideal; None when the choice has no fixed formula.
pub fn stoich_error(choice: &str, c: &Comp) -> Option<f64> {
    let (o, ideal) = ideal(choice)?;
    let (_, sum) = apfu(c, o)?;
    Some((sum - ideal) / ideal)
}

/// Molar Mg# = 100 Mg / (Mg + Fe_total).
pub fn mg_number(c: &Comp) -> Option<f64> {
    let (mg, fe) = (c[MG] / OX[MG].0, c[FE] / OX[FE].0);
    (mg + fe > 0.0).then(|| 100.0 * mg / (mg + fe))
}

/// One-line formula summary for the review tables.
pub fn summary(choice: &str, c: &Comp) -> String {
    let Some((o, ideal)) = ideal(choice) else {
        return mg_number(c).map_or(String::new(), |m| format!("Mg# {m:.1}"));
    };
    let Some((a, sum)) = apfu(c, o) else { return String::new() };
    let pct = |x: f64, t: f64| if t > 0.0 { 100.0 * x / t } else { 0.0 };
    let detail = match choice {
        "Olivine" => format!("Fo {:.1}", pct(a[MG], a[MG] + a[FE])),
        "Orthopyroxene" | "Clinopyroxene" => {
            let t = a[MG] + a[FE] + a[CA];
            format!("En {:.1} Fs {:.1} Wo {:.1}", pct(a[MG], t), pct(a[FE], t), pct(a[CA], t))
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
            let t = a[CA] + a[NA] + a[K];
            format!("An {:.1} Ab {:.1} Or {:.1}", pct(a[CA], t), pct(a[NA], t), pct(a[K], t))
        }
        _ => format!("Si {:.3} Al {:.3}", a[SI], a[AL]),
    };
    format!("{detail}; cations {sum:.3} per {o:.0} O (ideal {ideal:.0}); all Fe as Fe2+")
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
    }
}
