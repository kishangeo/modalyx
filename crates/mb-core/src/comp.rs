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

/// True for an analyte that has no row of its own and is summed into "Other" (NiO, BaO, F ...).
pub fn is_minor(name: &str) -> bool {
    let k = name.trim().to_ascii_lowercase();
    !matches!(k.as_str(), "feo" | "feot" | "feo*" | "feo(t)" | "fe2o3" | "fe2o3t" | "fe2o3(t)") && index(name.trim()).is_none()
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

/// Where total iron (FeOT, Fe2O3T ...) stands beside FeO and Fe2O3, only the total is kept.
pub(crate) fn iron_once<S: AsRef<str>>(pairs: &mut Vec<(S, f64)>) {
    for total in ["feo", "fe2o3"] {
        let is_total = |a: &S| { let a = a.as_ref().to_ascii_lowercase(); a.starts_with(total) && a.len() > total.len() };
        if pairs.iter().any(|o| is_total(&o.0) && o.1 > 0.0) {
            pairs.retain(|o| is_total(&o.0) || !o.0.as_ref().to_ascii_lowercase().starts_with("fe"));
            return;
        }
    }
}

/// A typed or read number; a decimal comma counts as a point.
pub fn number(s: &str) -> Option<f64> {
    let s = s.trim().replace('\u{2212}', "-");
    s.parse().or_else(|_| s.replace(',', ".").parse()).ok().filter(|v: &f64| v.is_finite()) // "NaN" and "inf" are no numbers here
}

/// A composition pasted as text, as copied from a spreadsheet: name and value pairs (one per line or
/// several on a line; tab, semicolon or spaces between, or a comma in "SiO2,50.1"), a row of names
/// over a row of values, or bare numbers in the order of `NAMES`. A decimal comma is read; FeO, Fe2O3
/// and minor oxides go as in `from_pairs`; Total is skipped.
pub fn from_text(text: &str) -> Result<Comp, String> {
    let lines: Vec<Vec<&str>> = text
        .lines()
        .map(|l| {
            let t: Vec<&str> = l.split(|c: char| c == ';' || c.is_whitespace()).filter(|t| !t.is_empty()).collect();
            // "SiO2,50.1" from a CSV; a lone "9,5" is a number with a decimal comma.
            if t.len() == 1 && t[0].chars().any(|c| c.is_ascii_alphabetic()) { t[0].split(',').filter(|t| !t.is_empty()).collect() } else { t }
        })
        .filter(|t| !t.is_empty())
        .collect();
    let num = |t: &str| t.replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite());
    if lines.is_empty() {
        return Err("Nothing to read: paste one oxide per line.".into());
    }
    let flat: Vec<&str> = lines.iter().flatten().copied().collect();
    let names = |t: &Vec<&str>| t.iter().all(|x| num(x).is_none());
    let pairs: Vec<(&str, f64)> = if flat.iter().all(|t| num(t).is_some()) {
        // Bare numbers, as a column or a row, in table order.
        if flat.len() > N {
            return Err(format!("{} numbers, but there are only {N} rows ({}).", flat.len(), NAMES.join(", ")));
        }
        flat.iter().zip(NAMES).map(|(v, n)| (n, num(v).unwrap())).collect()
    } else if lines.len() == 2 && names(&lines[0]) && lines[1].len() == lines[0].len() && !names(&lines[1]) {
        // A row of names over a row of values.
        lines[0].iter().zip(&lines[1]).map(|(n, v)| num(v).map(|v| (*n, v)).ok_or(format!("\"{v}\" is not a number."))).collect::<Result<_, _>>()?
    } else {
        // Name, value, name, value ...: one pair per line or several on a line.
        flat.chunks(2)
            .map(|c| match c {
                [n, v] if num(n).is_none() => num(v).map(|v| (*n, v)).ok_or(format!("\"{n} {v}\" is not an oxide name followed by a number.")),
                _ => Err(format!("\"{}\" is not an oxide name followed by a number.", c.join(" "))),
            })
            .collect::<Result<_, _>>()?
    };
    // A name that is no oxide must not end up in Other: a pasted sum or Mg# would count as weight.
    let mut read = vec![];
    for (n, v) in pairs.into_iter().filter(|(n, _)| !["total", "totals", "sum", "mg#", "mg-number"].contains(&n.trim_end_matches(':').to_ascii_lowercase().as_str())) {
        let known = if index(n).is_some() { n.to_string() } else { crate::jeol::analyte(n).ok_or(format!("\"{n}\" is not an oxide. Take that line out, or add its value to Other."))? };
        read.push((known, v));
    }
    iron_once(&mut read);
    Ok(from_pairs(read.iter().map(|(n, v)| (n.as_str(), *v))))
}

/// `from_text`, which also takes a third column of standard deviations ("SiO2 49.95 0.22", "SiO2 49.95 \u{b1} 0.22"),
/// with or without a heading row.
pub fn from_text_sd(text: &str) -> Result<(Comp, Option<Comp>), String> {
    let clean = text.replace('\u{b1}', " ").replace("+/-", " ");
    let rows: Vec<Vec<&str>> = clean.lines().map(|l| l.split(|c: char| c == ';' || c.is_whitespace()).filter(|t| !t.is_empty()).collect()).filter(|t: &Vec<&str>| !t.is_empty()).collect();
    let body = &rows[rows.iter().take_while(|t| t.iter().all(|x| number(x).is_none())).count()..];
    if body.is_empty() || !body.iter().all(|t| t.len() == 3 && number(t[0]).is_none() && number(t[1]).is_some() && number(t[2]).is_some()) {
        return from_text(text).map(|c| (c, None));
    }
    let column = |k: usize| from_text(&body.iter().map(|t| format!("{} {}\n", t[0], t[k])).collect::<String>());
    Ok((column(1)?, Some(column(2)?)))
}

/// Mean, sample SD and count of every minor analyte (`is_minor`) over a set of analyses,
/// each given as its reported (analyte, wt.%) pairs. An analyte not measured in an analysis
/// is left out of that analyte's count, not taken as zero.
pub fn minor_stats(analyses: &[&[(String, f64)]]) -> Vec<(String, f64, Option<f64>, usize)> {
    let mut out: Vec<(String, Vec<f64>)> = vec![];
    for a in analyses {
        for (k, v) in a.iter().filter(|(k, v)| is_minor(k) && v.is_finite()) {
            match out.iter_mut().find(|o| o.0.eq_ignore_ascii_case(k.trim())) {
                Some(o) => o.1.push(*v),
                None => out.push((k.trim().to_string(), vec![*v])),
            }
        }
    }
    out.into_iter()
        .map(|(k, v)| {
            let n = v.len();
            let m = v.iter().sum::<f64>() / n as f64;
            let sd = (n > 1).then(|| (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n - 1) as f64).sqrt());
            (k, m, sd, n)
        })
        .collect()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pasted_compositions() {
        let c = from_text("SiO2\t50.1\nFeO 9,5\nMgO; 8\nTotal 67.6\nNa2O,3.2\n").unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((c[0], c[FE], c[MG], c[8]), (50.1, 9.5, 8.0, 3.2));
        let c = from_text("SiO2\t50.1\nFeO\t9.5\n").unwrap();
        assert_eq!((c[0], c[FE]), (50.1, 9.5));
        let c = from_text("50\n1,2\n15\n").unwrap();
        assert_eq!((c[0], c[1], c[2], c[3]), (50.0, 1.2, 15.0, 0.0));
        let c = from_text("SiO2 48,0 TiO2 1,1 MgO 9,0 Total 58,1").unwrap();
        assert_eq!((c[0], c[1], c[MG]), (48.0, 1.1, 9.0));
        let c = from_text("SiO2\tAl2O3\tTotal\n50\t15\t65\n").unwrap();
        assert_eq!((c[0], c[2]), (50.0, 15.0));
        let c = from_text("50\t1.2\t15").unwrap();
        assert_eq!(c[2], 15.0);
        // Names of a database, total iron beside its parts, and lines that are no oxides.
        let c = from_text("SIO2(WT%) 50\nFe2O3 2\nFeO 8.2\nFeOT 10\nSum: 99\nMg# 62\nNiO 0.3").unwrap();
        assert_eq!((c[0], c[FE], c[OTHER]), (50.0, 10.0, 0.3));
        assert!(from_text("SiO2 50\nLOI 1.2").unwrap_err().contains("LOI"));
        assert!(from_text("").is_err() && from_text("SiO2\n").is_err() && from_text(&"1\n".repeat(15)).is_err());
    }

    #[test]
    fn minor_analytes_are_reported_apart() {
        let a = vec![("SiO2".to_string(), 40.0), ("NiO".to_string(), 0.30), ("FeO".to_string(), 10.0)];
        let b = vec![("SiO2".to_string(), 41.0), ("NiO".to_string(), 0.50), ("BaO".to_string(), 0.02)];
        let s = minor_stats(&[&a, &b]);
        assert_eq!(s.len(), 2);
        assert_eq!((s[0].0.as_str(), s[0].3), ("NiO", 2));
        assert!((s[0].1 - 0.40).abs() < 1e-12 && (s[0].2.unwrap() - 0.02f64.sqrt()).abs() < 1e-12);
        assert_eq!((s[1].0.as_str(), s[1].2, s[1].3), ("BaO", None, 1));
        // They still reach the balance, inside Other.
        assert!((from_pairs(b.iter().map(|(k, v)| (k.as_str(), *v)))[OTHER] - 0.52).abs() < 1e-12);
    }

    #[test]
    fn pasted_mean_and_sd() {
        for t in ["SiO2 49.95 0.22\nMgO 6.72 0.1", "oxide\tmean\t1SD\nSiO2\t49,95\t0,22\nMgO\t6,72\t0,1", "SiO2 49.95 \u{b1} 0.22\nMgO 6.72+/-0.1"] {
            let (c, sd) = from_text_sd(t).unwrap();
            let sd = sd.unwrap();
            assert_eq!((c[0], sd[0], c[6], sd[6]), (49.95, 0.22, 6.72, 0.1), "{t}");
        }
        let (c, sd) = from_text_sd("SiO2 MgO FeO\n40 45 14").unwrap();
        assert_eq!((c[6], sd), (45.0, None));
    }
}
