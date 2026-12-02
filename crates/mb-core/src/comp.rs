//! Component list and composition vectors. The 14 rows and their order are those
//! of the laboratory workbook.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

pub const N: usize = 14;
/// The first 12 rows are the dry oxides; H2O and CO2 follow.
pub const NDRY: usize = 12;
pub const NAMES: [&str; N] = [
    "SiO2", "TiO2", "Al2O3", "Cr2O3", "FeOT", "MnO", "MgO", "CaO", "Na2O", "K2O", "P2O5",
    "Other", "H2O", "CO2",
];
pub const FE: usize = 4;
pub const MG: usize = 6;
pub const OTHER: usize = 11;
pub const H2O: usize = 12;
pub const CO2: usize = 13;

/// wt.% of each component, in `NAMES` order.
pub type Comp = [f64; N];

pub fn index(name: &str) -> Option<usize> {
    NAMES.iter().position(|n| n.eq_ignore_ascii_case(name))
}

/// Build a composition from reported (oxide, wt.%) pairs.
/// Total iron is carried once as FeO equivalent: FeO and FeOT add directly,
/// Fe2O3 adds as 0.89981 x Fe2O3. Do not pass both FeO and FeOT for one analysis.
/// Analytes outside the 14 rows (NiO, BaO, ...) are summed into "Other".
pub fn from_pairs<'a>(pairs: impl IntoIterator<Item = (&'a str, f64)>) -> Comp {
    let mut c = [0.0; N];
    for (k, v) in pairs {
        if !v.is_finite() {
            continue;
        }
        let k = k.trim();
        match k.to_ascii_lowercase().as_str() {
            "feo" | "feot" | "feo*" | "feo(t)" => c[FE] += v,
            "fe2o3" | "fe2o3t" | "fe2o3(t)" => c[FE] += 0.89981 * v,
            _ => c[index(k).unwrap_or(OTHER)] += v,
        }
    }
    c
}

pub fn total(c: &Comp) -> f64 {
    c.iter().sum()
}

pub fn dry_total(c: &Comp) -> f64 {
    c[..NDRY].iter().sum()
}

/// Dry basis of the workbook: the 12 dry rows normalised to 100, H2O = CO2 = 0.
pub fn dry(c: &Comp) -> Option<Comp> {
    let t = dry_total(c);
    if !(t > 0.0) {
        return None;
    }
    let mut d = [0.0; N];
    for i in 0..NDRY {
        d[i] = 100.0 * c[i] / t;
    }
    Some(d)
}

pub fn mean(cs: &[Comp]) -> Comp {
    let mut m = [0.0; N];
    for c in cs {
        for i in 0..N {
            m[i] += c[i] / cs.len() as f64;
        }
    }
    m
}

/// Sample standard deviation (n - 1); None for fewer than two analyses.
pub fn sd(cs: &[Comp]) -> Option<Comp> {
    if cs.len() < 2 {
        return None;
    }
    let m = mean(cs);
    let mut s = [0.0; N];
    for c in cs {
        for i in 0..N {
            s[i] += (c[i] - m[i]).powi(2) / (cs.len() - 1) as f64;
        }
    }
    Some(s.map(f64::sqrt))
}
