//! CIPW norm, transcribed cell by cell from Kurt Hollocher's norm workbook
//! (calculation steps after Johannsen, 1931) so that the weight norm matches the
//! lab's 'CIPW workings' sheets to the printed two decimals, including the
//! workbook's rounding of the corrected analysis before the molar step.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use crate::comp::{self, Comp};
use serde::{Deserialize, Serialize};

/// Weight-per-cent inputs, in workbook row order (C6:C21).
pub const PCT: [&str; 16] =
    ["SiO2", "TiO2", "Al2O3", "Fe2O3", "FeO", "MnO", "MgO", "CaO", "Na2O", "K2O", "P2O5", "CO2", "SO3", "S", "F", "Cl"];
/// ppm inputs (C22:C26).
pub const PPM: [&str; 5] = ["Sr", "Ba", "Ni", "Cr", "Zr"];
/// Molecular weights, column R (the last five are SrO, BaO, NiO, Cr2O3, ZrO2).
const MW: [f64; 21] = [
    60.0843, 79.8988, 101.9613, 159.6922, 71.8464, 70.9374, 40.3044, 56.0794, 61.9789, 94.196, 141.9445, 44.0098,
    80.0582, 32.06, 18.9984, 35.453, 103.6194, 153.3294, 74.6994, 151.9902, 123.2188,
];
/// ppm element to wt.% oxide (I22:I26).
const PPM_OX: [f64; 5] = [1.183, 1.117, 1.273, 1.462, 1.351];

/// Normative minerals in the order of the workbook's output column (K6:K36).
pub const MINERALS: [&str; 31] = [
    "Quartz", "Plagioclase", "Orthoclase", "Nepheline", "Leucite", "Kalsilite", "Corundum", "Diopside", "Hypersthene",
    "Wollastonite", "Olivine", "Larnite", "Acmite", "K2SiO3", "Na2SiO3", "Rutile", "Ilmenite", "Magnetite", "Hematite",
    "Apatite", "Zircon", "Perovskite", "Chromite", "Sphene", "Pyrite", "Halite", "Fluorite", "Anhydrite", "Na2SO4",
    "Calcite", "Na2CO3",
];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Input {
    pub pct: [f64; 16],
    pub ppm: [f64; 5],
    /// Fe3+/(total Fe); 0 keeps the analysed FeO and Fe2O3 as entered (workbook G7).
    pub fe3: f64,
    /// Recalculate the analysis to 100 % before the norm (workbook G6 = "Y").
    pub normalise: bool,
}

impl Input {
    /// Volatile-free melt analysis with all Fe as FeO split by `fe3`, normalised to 100 %.
    /// Cr2O3 passes through unchanged; "Other", H2O and CO2 are left out.
    pub fn from_comp(c: &Comp, fe3: f64) -> Input {
        let mut pct = [0.0; 16];
        for (k, name) in PCT.iter().enumerate() {
            if let Some(i) = comp::index(name) {
                pct[k] = c[i];
            }
        }
        pct[4] = c[comp::FE];
        pct[11] = 0.0; // CO2: norm on the volatile-free basis
        let cr = comp::index("Cr2O3").map_or(0.0, |i| c[i]);
        Input { pct, ppm: [0.0, 0.0, 0.0, cr * 1e4 / PPM_OX[3], 0.0], fe3, normalise: true }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Norm {
    /// Corrected analysis (column I): 16 wt.% rows then the five ppm rows as oxides.
    pub corrected: Vec<f64>,
    /// Normative weight %, rounded to two decimals as the workbook prints it, in `MINERALS` order.
    pub wt: Vec<f64>,
    pub total: f64,
    /// Normative volume %, same order and rounding, and the density (g/cc) of the normative assemblage.
    pub vol: Vec<f64>,
    pub density: f64,
    /// 100 Ca/(Ca+Na) of normative plagioclase.
    pub an: f64,
    /// 100 Mg/(Mg+Fe2+) of the rock and of the normative silicates.
    pub mg_rock: f64,
    pub mg_sil: f64,
    /// Differentiation index: Q + Pl + Or + Ne + Lc + Kp.
    pub di: f64,
}

/// Excel's ROUND(v, 2): a binary value a hair under a half (0.065 stored as 0.06499...) still rounds up.
fn r2(v: f64) -> f64 {
    (v * 100.0 + 1e-9 * v.signum()).round() / 100.0
}

/// `need` is taken by `first` while `have` lasts; returns (made with `have`, left of `need`).
/// Encodes the workbook's repeated "A / Both / B" switch.
fn split(need: f64, have: f64) -> (f64, f64) {
    if need <= 0.0 {
        (0.0, 0.0)
    } else if have >= need {
        (need, 0.0)
    } else if have > 0.0 {
        (have, need - have)
    } else {
        (0.0, need)
    }
}

pub fn norm(x: &Input) -> Norm {
    let c = &x.pct;
    // Correction factors (G9:G12)
    let fet = c[3] / 1.11134 + c[4];
    let (fe2o3, feo) = if x.fe3 > 0.0 { (fet * x.fe3 * 1.11134, fet * (1.0 - x.fe3)) } else { (c[3], c[4]) };
    let sum: f64 = c.iter().sum();
    let denom = sum - (c[3] + c[4]) + fe2o3 + feo;
    let g12 = if x.normalise { 100.0 / denom } else { sum / denom };
    let mut i = [0.0; 21];
    for k in 0..16 {
        i[k] = r2(c[k] * g12);
    }
    i[3] = r2(fe2o3 * g12);
    i[4] = r2(feo * g12);
    for k in 0..5 {
        i[16 + k] = r2(x.ppm[k] / 10000.0 * PPM_OX[k]);
    }
    let m: Vec<f64> = (0..21).map(|k| i[k] / MW[k]).collect();
    let (mut si, ti, mut al, mut fe3, mut na, k2o, p, co2, so3, s, f, cl, cr, zr) =
        (m[0], m[1], m[2], m[3], m[8], m[9], m[10], m[11], m[12], m[13], m[14], m[15], m[19], m[20]);
    // 2: Mn and Ni join Fe, Sr and Ba join Ca
    let mut fe = m[4] + m[5] + m[18];
    let mut mg = m[6];
    let mut ca = m[7] + m[16] + m[17];
    // 3a apatite
    let ap = p / 1.5;
    ca = if ca >= 3.333 * p { ca - 3.333 * p } else { 0.0 };
    let mw_ap = if f <= ap / 3.0 && ap > 0.0 { f / (ap / 3.0) * 512.3122 + (1.0 - f / (ap / 3.0)) * 493.3138 } else { 512.3122 };
    let f = if f >= ap { f - ap } else { 0.0 };
    // 3b halite, 3g fluorite
    let hl = cl;
    na = if na > cl { na - cl } else { 0.0 };
    let fl = f / 2.0;
    ca = if ca >= fl { ca - fl } else { 0.0 };
    // 3c thenardite / anhydrite (the workbook gives Na first call on SO3)
    let (th, anh) = if so3 <= 0.0 {
        (0.0, 0.0)
    } else if na >= so3 {
        (so3, 0.0)
    } else if na > 0.0 {
        (so3 - ca, ca)
    } else {
        (0.0, so3)
    };
    ca -= anh;
    na -= th;
    // 3d pyrite
    let py = s * 0.5;
    fe = if fe >= py { fe - py } else { 0.0 };
    // 3e chromite, then magnesiochromite
    let (cm, mcm) = split(cr, fe);
    fe = if fe >= cm { fe - cm } else { 0.0 };
    mg -= mcm;
    // 3f ilmenite; Ti left over waits for Ca (sphene) after anorthite
    let (il, ti) = split(ti, fe);
    fe -= il;
    // 3h calcite, then Na2CO3
    let (cc, nc) = split(co2, ca);
    ca -= cc;
    na = if nc > na { 0.0 } else { na - nc };
    // 3i zircon
    si -= zr;
    // 4a 4b orthoclase, K2SiO3
    let (or, ks) = split(k2o, al);
    al -= or;
    // 4c 4g albite; Na left over goes to acmite / Na2SiO3
    let (ab, nax) = split(na, al);
    al = if al >= na && al > 0.0 { al - na } else { 0.0 };
    // 4d-f anorthite, corundum
    let an = if al > 0.0 && ca > 0.0 { al.min(ca) } else { 0.0 };
    let cor = al - an;
    ca -= an;
    // 3f cont: sphene, rutile
    let (sph, ru) = split(ti, ca);
    ca -= sph;
    // 5a 5b acmite, Na2SiO3
    let (ac, ns) = split(nax, fe3);
    fe3 -= ac;
    // 5c 5d magnetite, hematite
    let (mt, hm) = split(fe3, fe);
    fe -= mt;
    // 6: Fe and Mg pooled
    let mgn = if mg > 0.0 { mg / (mg + fe) } else { 0.0 };
    let fm = fe + mg;
    let mw_fm = mgn * MW[6] + (1.0 - mgn) * MW[4];
    // 7 diopside, wollastonite, hypersthene
    let (di, wo) = split(ca, fm);
    let hy = fm - di;
    // 8a silica left after the provisional silicates
    // (the workbook takes zircon silica off a second time here, AM5; kept for an identical result)
    let q0 = si - zr - ks - 2.0 * an - sph - ns - 4.0 * ac - 2.0 * di - hy - 6.0 * ab - 6.0 * or - wo;
    let q = q0.max(0.0);
    // 8c hypersthene -> olivine
    let (hy_f, ol_c) = if hy <= 0.0 {
        (0.0, 0.0)
    } else if q0 >= 0.0 {
        (hy, 0.0)
    } else if hy + 2.0 * q0 > 0.0 {
        (hy + 2.0 * q0, q0.abs())
    } else {
        (0.0, hy * 0.5)
    };
    let d = q0 + hy - (hy_f + ol_c);
    // 8d sphene -> perovskite
    let (sph_f, pf) = desil(sph, d, 1.0, 1.0);
    let d = d + sph - sph_f;
    // 8e albite -> nepheline
    let (ab_f, ne) = desil(ab, d, 4.0, 1.0);
    let d = d + 6.0 * ab - 6.0 * ab_f - 2.0 * ne;
    // 8f orthoclase -> leucite
    let (or_f, lc) = desil(or, d, 2.0, 1.0);
    let d = d + 6.0 * or - 6.0 * or_f - 4.0 * lc;
    // 8g2 wollastonite -> larnite
    let (wo_f, ln_w) = desil(wo, d, 0.5, 0.5);
    let d = d + wo - wo_f - ln_w;
    // 8g1 diopside -> larnite + olivine
    let (di_f, half) = desil(di, d, 1.0, 0.5);
    let (ol, ln) = (half + ol_c, half + ln_w);
    let d = d + 2.0 * di + ol_c + ln_w - ln - 2.0 * di_f - ol;
    // 8h leucite -> kalsilite
    let (lc_f, kp) = desil(lc, d, 2.0, 1.0);

    let (s_, t_, a_, f3_, fo_, mgo, cao, n_, k_) = (MW[0], MW[1], MW[2], MW[3], MW[4], MW[6], MW[7], MW[8], MW[9]);
    // (output row, mole proportion x molecular weight, density g/cc): workbook columns AY and AZ.
    let fm_d = |mg_end: f64, fe_end: f64| mgn * mg_end + (1.0 - mgn) * fe_end;
    let parts = [
        (0, q * s_, 2.65),
        (1, an * (cao + a_ + 2.0 * s_), 2.76),
        (1, ab_f * (n_ + a_ + 6.0 * s_), 2.62),
        (2, or_f * (k_ + a_ + 6.0 * s_), 2.56),
        (3, ne * (n_ + a_ + 2.0 * s_), 2.56),
        (4, lc_f * (k_ + a_ + 4.0 * s_), 2.49),
        (5, kp * (k_ + a_ + 2.0 * s_), 6.2), // the workbook's kalsilite density, kept as printed
        (6, cor * a_, 3.98),
        (7, di_f * (cao + mw_fm + 2.0 * s_), fm_d(3.22, 3.56)),
        (8, hy_f * (mw_fm + s_), fm_d(3.21, 3.96)),
        (9, wo_f * (cao + s_), 2.86),
        (10, ol * (2.0 * mw_fm + s_), fm_d(3.22, 4.39)),
        (11, ln * (2.0 * cao + s_), 3.27),
        (12, ac * (n_ + f3_ + 4.0 * s_), 3.6),
        (13, ks * (k_ + s_), 2.5),
        (14, ns * (n_ + s_), 2.4),
        (15, ru * t_, 4.2),
        (16, il * (fo_ + t_), 4.75),
        (17, mt * (fo_ + f3_), 5.2),
        (18, hm * f3_, 5.25),
        (19, ap * mw_ap, 3.2),
        (20, zr * (s_ + MW[20]), 4.56),
        (21, pf * (cao + t_), 4.0),
        (22, cm * (fo_ + MW[19]), 5.09),
        (22, mcm * (mgo + MW[19]), 4.43),
        (23, sph_f * (cao + t_ + s_), 3.5),
        (24, py * (2.0 * MW[13] + fo_), 4.99),
        (25, hl * (n_ + 2.0 * MW[15]) / 2.0, 2.17),
        (26, fl * (cao + 2.0 * MW[14]), 3.18),
        (27, anh * (cao + MW[12]), 2.96),
        (28, th * (n_ + MW[12]), 2.68),
        (29, cc * (cao + MW[11]), 2.71),
        (30, nc * (n_ + MW[11]), 2.53),
    ];
    let (mut wt, mut vol) = (vec![0.0; 31], vec![0.0; 31]);
    let vsum: f64 = parts.iter().map(|p| p.1 / p.2).sum();
    let mut density = 0.0;
    for (k, w, d) in parts {
        wt[k] += w;
        if vsum > 0.0 {
            vol[k] += w / d * 100.0 / vsum;
            density += w / vsum;
        }
    }
    let vol: Vec<f64> = vol.into_iter().map(r2).collect();
    let wt: Vec<f64> = wt.into_iter().map(r2).collect();
    Norm {
        corrected: i.to_vec(),
        total: wt.iter().sum(),
        an: if an == 0.0 { 0.0 } else { 100.0 * an / (an + 2.0 * ab_f) },
        mg_rock: if m[6] > 0.0 { 100.0 * m[6] / (m[6] + m[4]) } else { 0.0 },
        mg_sil: 100.0 * mgn,
        di: wt[..6].iter().sum(),
        wt,
        vol,
        density,
    }
}

/// Silica-deficiency switch of steps 8d-8h: with deficit `d` < 0, `have` of the
/// silica-rich mineral keeps `have + d/per`; the rest becomes `yield_` of the poorer one.
fn desil(have: f64, d: f64, per: f64, yield_: f64) -> (f64, f64) {
    if have <= 0.0 {
        (0.0, 0.0)
    } else if d >= 0.0 {
        (have, 0.0)
    } else if have + d / per > 0.0 {
        (have + d / per, -d / per * yield_)
    } else {
        (0.0, have * yield_)
    }
}
