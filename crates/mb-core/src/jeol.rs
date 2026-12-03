//! Readers for JEOL quantitative exports. They work on file text, so the same code
//! serves the desktop folder import and the browser file picker.
//!
//! Only quantified oxide mass % is read. Count-only files are not converted:
//! oxide concentrations are never inferred from counts.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use crate::comp::{self, Comp};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Spot {
    pub group: String,
    pub sample: String,
    pub no: u32,
    /// Oxides in the instrument's own order and naming, wt.%, as reported.
    pub oxides: Vec<(String, f64)>,
    /// As-reported, unnormalised total.
    pub total: f64,
    pub comment: String,
    /// Stage X, Y, Z in mm when the export carries them.
    pub stage: Option<[f64; 3]>,
    pub time: String,
    pub source: String,
}

impl Spot {
    pub fn id(&self) -> String {
        format!("{}/{}", self.sample, self.no)
    }
    pub fn comp(&self) -> Comp {
        comp::from_pairs(self.oxides.iter().map(|(k, v)| (k.as_str(), *v)))
    }
}

/// Split a line on whitespace, keeping "quoted strings" as one field.
fn fields(line: &str) -> Vec<String> {
    let mut out = vec![];
    let mut cur = String::new();
    let mut quoted = false;
    for ch in line.chars() {
        match ch {
            '"' => {
                if quoted {
                    out.push(cur.trim().to_string());
                    cur.clear();
                }
                quoted = !quoted;
            }
            c if c.is_whitespace() && !quoted => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// One `*_QNT` folder: `elem.qnt` names the oxides of each point, `wt.qnt` holds
/// their mass % and total, `stg.qnt` the group, sample and stage position, and
/// `summary.qnt` the comment and acquisition time.
pub fn parse_qnt(elem: &str, wt: &str, stg: Option<&str>, summary: Option<&str>, source: &str) -> Vec<Spot> {
    let mut spots = vec![];
    for (el, w) in elem.lines().zip(wt.lines()) {
        let (e, w) = (fields(el), fields(w));
        let Some(n) = e.get(1).and_then(|v| v.parse::<usize>().ok()) else { continue };
        if e.len() < 2 + n || w.len() < 3 + n || e[0] != w[0] {
            continue;
        }
        let val = |s: &String| s.parse::<f64>().unwrap_or(f64::NAN);
        spots.push(Spot {
            no: e[0].parse().unwrap_or(0),
            oxides: (0..n).map(|i| (e[2 + i].clone(), val(&w[2 + i]))).collect(),
            total: val(&w[2 + n]),
            source: source.to_string(),
            ..Default::default()
        });
    }
    for line in stg.unwrap_or("").lines() {
        // no "group" "sample" no x y z ...
        let f = fields(line);
        if f.len() < 7 {
            continue;
        }
        if let Some(s) = spots.iter_mut().find(|s| s.no.to_string() == f[0]) {
            s.group = f[1].clone();
            s.sample = f[2].clone();
            if let (Ok(x), Ok(y), Ok(z)) = (f[4].parse(), f[5].parse(), f[6].parse()) {
                s.stage = Some([x, y, z]);
            }
        }
    }
    for line in summary.unwrap_or("").lines() {
        // no "comment" total x y z date time
        let f = fields(line);
        if f.len() < 8 {
            continue;
        }
        if let Some(s) = spots.iter_mut().find(|s| s.no.to_string() == f[0]) {
            s.comment = f[1].clone();
            s.time = format!("{} {}", f[f.len() - 2], f[f.len() - 1]);
        }
    }
    spots
}

/// The analyte named by a column header, or None when the column is not an oxide wt.% column.
/// Taken: an oxide formula (SiO2, Fe2O3, H2O ...), total-iron spellings, and F, Cl, S;
/// a wt.% unit after the name is allowed. Element wt.%, atom %, k-ratios, beam and
/// stage columns of instrument exports are left out: they must not reach the total.
fn analyte(header: &str) -> Option<&str> {
    let mut n = header.trim();
    n = n.strip_prefix("Oxide ").unwrap_or(n);
    for unit in ["(Mass%)", "(mass%)", "(wt%)", "(wt.%)", "(Wt%)", "wt.%", "wt%", "Wt%", "WT%"] {
        n = n.strip_suffix(unit).unwrap_or(n).trim();
    }
    if matches!(n.to_ascii_lowercase().as_str(), "feo*" | "feot" | "feo(t)" | "fe2o3t" | "fe2o3(t)" | "f" | "cl" | "s") {
        return Some(n);
    }
    // Element symbol, optional count, O, optional count.
    let b = n.as_bytes();
    if !b.first()?.is_ascii_uppercase() {
        return None;
    }
    let mut i = 1;
    if b.get(i).is_some_and(u8::is_ascii_lowercase) {
        i += 1;
    }
    while b.get(i).is_some_and(u8::is_ascii_digit) {
        i += 1;
    }
    if b.get(i) != Some(&b'O') {
        return None;
    }
    i += 1;
    while b.get(i).is_some_and(u8::is_ascii_digit) {
        i += 1;
    }
    (i == b.len()).then_some(n)
}

/// A JEOL `*_mass.csv` / summary table, a Cameca-style point table, or any tidy CSV/TSV
/// whose header row names the oxides. With JEOL `*_all.csv` only the `(Mass%)` columns are taken.
pub fn parse_table(text: &str, source: &str) -> Vec<Spot> {
    let split = |l: &str| -> Vec<String> {
        let sep = if l.contains('\t') { '\t' } else { ',' };
        l.split(sep).map(|s| s.trim().trim_matches('"').trim().to_string()).collect()
    };
    let (mut group, mut sample) = (String::new(), String::new());
    let mut header: Option<Vec<String>> = None;
    let mut spots = vec![];
    for line in text.lines() {
        let f = split(line);
        // A sheet can hold several blocks, each under its own header row.
        if f.iter().any(|c| c.to_ascii_lowercase().starts_with("sio2")) {
            header = Some(f);
            continue;
        }
        let Some(h) = &header else {
            for cell in &f {
                if let Some(v) = cell.strip_prefix("Group").map(|v| v.trim_start_matches([' ', ':'])) {
                    group = v.trim().to_string();
                }
                if let Some(v) = cell.strip_prefix("Sample").map(|v| v.trim_start_matches([' ', ':'])) {
                    sample = v.trim().to_string();
                }
            }
            continue;
        };
        // Summary rows of a worked table are not analyses.
        if f.iter().any(|c| matches!(c.to_ascii_lowercase().as_str(), "mean" | "average" | "avg" | "sd" | "stdev" | "std" | "std dev" | "min" | "max" | "minimum" | "maximum" | "median")) {
            continue;
        }
        let mass_only = h.iter().any(|c| c.ends_with("(Mass%)"));
        let mut s = Spot { group: group.clone(), sample: sample.clone(), source: source.to_string(), ..Default::default() };
        let mut xyz = [f64::NAN; 3];
        for (name, cell) in h.iter().zip(&f) {
            let lower = name.to_ascii_lowercase();
            let num = cell.parse::<f64>().ok();
            let name = match name.strip_suffix("(Mass%)") {
                Some(n) => n,
                None if mass_only && !matches!(lower.as_str(), "point" | "comment" | "x" | "y" | "z") => continue,
                None => name.as_str(),
            };
            match lower.trim_end_matches("(mass%)") {
                "no." | "no" | "point" | "spot" | "id" | "point#" | "point #" | "#" => s.no = cell.parse().unwrap_or(spots.len() as u32 + 1),
                "comment" | "phase" | "label" => s.comment = cell.clone(),
                "dataset/point" | "sample" | "sample name" | "name" if !cell.is_empty() => s.sample = cell.clone(),
                "group" if !cell.is_empty() => s.group = cell.clone(),
                "date" | "time" | "date/time" => s.time = cell.clone(),
                "total" => s.total = num.unwrap_or(f64::NAN),
                "x" => xyz[0] = num.unwrap_or(f64::NAN),
                "y" => xyz[1] = num.unwrap_or(f64::NAN),
                "z" => xyz[2] = num.unwrap_or(f64::NAN),
                _ => {
                    if let (Some(a), Some(v)) = (analyte(name), num) {
                        s.oxides.push((a.to_string(), v));
                    }
                }
            }
        }
        // A row with one or two numbers under oxide headings is a note or a statistic, not an analysis.
        if s.oxides.len() < 3 {
            continue;
        }
        if s.no == 0 {
            s.no = spots.len() as u32 + 1;
        }
        if !s.total.is_finite() || s.total == 0.0 {
            s.total = s.oxides.iter().map(|(_, v)| v).sum();
        }
        if xyz.iter().all(|v| v.is_finite()) {
            s.stage = Some(xyz);
        }
        spots.push(s);
    }
    spots
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_qnt_folder_text() {
        let elem = "    1  3 FeO MgO SiO2 \n    2  3 FeO MgO SiO2 \n";
        let wt = "    1  3 1.48100 19.30100 54.80600 75.58800 \n    2  3 2.43600 34.94500 57.88800 95.26900 \n";
        let stg = "    1 \"G\" \"G_0001_QNT\"     1   17.4388  -21.7881   11.0745     0     0 \"   \" \n";
        let sum = "   1 \"cpx core\"  75.588 17.4388 -21.7881 11.0745 2024/02/10 04:40:23  \n";
        let s = parse_qnt(elem, wt, Some(stg), Some(sum), "test");
        assert_eq!(s.len(), 2);
        assert_eq!(s[0].oxides[1], ("MgO".to_string(), 19.301));
        assert_eq!(s[0].total, 75.588);
        assert_eq!(s[0].sample, "G_0001_QNT");
        assert_eq!(s[0].stage, Some([17.4388, -21.7881, 11.0745]));
        assert_eq!(s[0].comment, "cpx core");
        assert_eq!(s[0].time, "2024/02/10 04:40:23");
        assert_eq!(s[1].comp()[crate::comp::FE], 2.436);
    }

    #[test]
    fn reads_instrument_point_table() {
        // Cameca-style export: a label per point, element and beam columns beside the oxides.
        let t = "DataSet/Point\tNa2O\tSiO2 wt%\tFeO\tNiO\tTotal\tX\tY\tZ\tBeam X\tSi WT%\tComment\tPoint#\tDate\n\
                 1 / 1 . \t0.5\t40.1\t10.2\t0.3\t51.1\t100\t200\t30\t512\t18.7\tol core\t7\t03/12/2026\n";
        let s = parse_table(t, "test");
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].oxides, vec![("Na2O".into(), 0.5), ("SiO2".into(), 40.1), ("FeO".into(), 10.2), ("NiO".into(), 0.3)]);
        assert_eq!((s[0].sample.as_str(), s[0].no, s[0].comment.as_str(), s[0].total), ("1 / 1 .", 7, "ol core", 51.1));
        assert_eq!(s[0].stage, Some([100.0, 200.0, 30.0]));
        assert_eq!(s[0].time, "03/12/2026");
        // Two blocks with their own headers and column order; the Mean row is not an analysis.
        let t = "Spot,SiO2,MgO,FeO\na,40,45,14\nMean,40,45,14\nNiO mean,0.3,,\n\nSpot,MgO,SiO2,FeO\nb,30,55,12\n";
        let s = parse_table(t, "test");
        assert_eq!(s.len(), 2);
        assert_eq!(s[1].oxides, vec![("MgO".into(), 30.0), ("SiO2".into(), 55.0), ("FeO".into(), 12.0)]);
        for (h, want) in [("H2O", true), ("CO2", true), ("P2O5", true), ("Cl", true), ("No", false), ("Si", false), ("SiO2(Atom%)", false), ("Beam Current", false)] {
            assert_eq!(analyte(h).is_some(), want, "{h}");
        }
    }

    #[test]
    fn reads_mass_csv() {
        let csv = " ,,,\nWeight percent  ,      Group : G1,  Sample : S1  , Page ,1\n ,,,\n   No. , delta-x ,   Na2O  ,   SiO2  ,   FeO   ,  Total  ,Comment  \n1,0,0.835,54.436,1.978,57.249,cpx \n2,-0.05,1.04,54.554,2.12,57.714,cpx \n";
        let s = parse_table(csv, "test");
        assert_eq!(s.len(), 2);
        assert_eq!((s[0].group.as_str(), s[0].sample.as_str()), ("G1", "S1"));
        assert_eq!(s[1].oxides, vec![("Na2O".into(), 1.04), ("SiO2".into(), 54.554), ("FeO".into(), 2.12)]);
        assert_eq!(s[1].total, 57.714);
        assert_eq!(s[1].comment, "cpx");
    }
}
