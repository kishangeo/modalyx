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
    /// Diameter of the electron beam in micrometres, when the files give it.
    #[serde(default)]
    pub beam_um: Option<f64>,
    /// Oxide cells of a table that are no number (`FeO "n.a."`) though other rows have one there: they count as 0.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unread: Vec<String>,
}

/// Beam diameter (um) set for one point: `$XM_AP_PROBE_DIAMETER%0` of its `Pos_000N/data001.cnd`.
pub fn beam_diameter(cnd: &str) -> Option<f64> {
    cnd.lines().find_map(|l| l.trim().strip_prefix("$XM_AP_PROBE_DIAMETER%0")?.trim().parse().ok()).filter(|d| *d > 0.0)
}

impl Spot {
    pub fn id(&self) -> String {
        format!("{}/{}", self.sample, self.no)
    }
    pub fn comp(&self) -> Comp {
        comp::from_pairs(self.oxides.iter().map(|(k, v)| (k.as_str(), *v)))
    }
    /// What to say about cells that could not be read.
    pub fn unread_note(&self) -> Option<String> {
        (!self.unread.is_empty()).then(|| format!("has no number for {}, which counts as 0", self.unread.join(", ")))
    }
}

/// The usual marks for "below detection": these are zeros, not unreadable cells.
fn below_detection(cell: &str) -> bool {
    let c = cell.to_lowercase().replace(['.', ' '], "");
    c.starts_with('<') || c.chars().all(|c| "-\u{2013}\u{2014}".contains(c)) || ["bdl", "bd", "dl", "lod", "nd", "tr"].contains(&c.as_str())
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

/// Units of a weight-percent column.
const MASS: [&str; 9] = ["(Mass%)", "(mass%)", "(wt%)", "(wt.%)", "(Wt%)", "wt.%", "wt%", "Wt%", "WT%"];

/// An element wt.% column as its oxide: (oxide, oxide wt.% per element wt.%), all Fe as FeO.
/// Only with a mass unit, so that atom %, cations per formula unit and k-ratios under bare element names are never read as weights.
fn element(header: &str) -> Option<(&'static str, f64)> {
    const F: [(&str, &str, f64); 14] = [
        ("Si", "SiO2", 2.13931), ("Ti", "TiO2", 1.66848), ("Al", "Al2O3", 1.88944), ("Cr", "Cr2O3", 1.46154), ("Fe", "FeO", 1.28649),
        ("Mn", "MnO", 1.29122), ("Mg", "MgO", 1.65826), ("Ca", "CaO", 1.39920), ("Na", "Na2O", 1.34796), ("K", "K2O", 1.20460),
        ("P", "P2O5", 2.29133), ("Ni", "NiO", 1.27259), ("Ba", "BaO", 1.11650), ("Sr", "SrO", 1.18260),
    ];
    let n = header.trim();
    let n = MASS.iter().find_map(|u| n.strip_suffix(u))?.trim();
    F.iter().find(|e| e.0 == n).map(|e| (e.1, e.2))
}

/// A header row without any oxide column: its element wt.% columns are converted to oxides.
/// Beside oxide columns they are left out, as they would count twice.
fn elements_only(h: &[String]) -> bool {
    !h.iter().any(|c| analyte(c).is_some_and(|a| a.contains('O')))
}

/// The analyte named by a column header, or None when the column is not an oxide wt.% column.
/// Taken: an oxide formula (SiO2, Fe2O3, H2O ...), total-iron spellings, and F, Cl, S;
/// a wt.% unit after the name is allowed. Element wt.%, atom %, k-ratios, beam and
/// stage columns of instrument exports are left out: they must not reach the total.
fn analyte(header: &str) -> Option<&str> {
    let mut n = header.trim();
    n = n.strip_prefix("Oxide ").unwrap_or(n);
    for unit in MASS {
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

/// What a column of a table is read as.
#[derive(Clone, Debug, PartialEq)]
enum Col {
    No,
    Comment,
    Sample,
    Group,
    Time,
    Total,
    Stage(usize),
    Beam,
    /// Analyte and the factor its values are multiplied by (1 for an oxide, the oxide factor for an element).
    Oxide(String, f64),
    Ignored,
}

/// `mass_only`: a table with `(Mass%)` headers (a JEOL `*_all.csv`), where only those columns are oxide wt.%;
/// point, sample, total, time and stage columns carry no unit there and are read as in any table.
/// `elements`: the header row has no oxide column, so element wt.% columns are read as oxides.
fn column(header: &str, mass_only: bool, elements: bool) -> Col {
    let lower = header.to_ascii_lowercase();
    // Spaces do not matter: "DataSet / Point" and "Sample Name" are the same columns.
    match lower.trim_end_matches("(mass%)").replace(' ', "").as_str() {
        "no." | "no" | "point" | "spot" | "id" | "point#" | "#" => Col::No,
        "comment" | "phase" | "label" => Col::Comment,
        "dataset/point" | "sample" | "samplename" | "name" => Col::Sample,
        "group" => Col::Group,
        "date" | "time" | "date/time" => Col::Time,
        "total" | "total(wt.%)" | "total(wt%)" | "totalwt.%" | "totalwt%" => Col::Total,
        "x" => Col::Stage(0),
        "y" => Col::Stage(1),
        "z" => Col::Stage(2),
        s if ["beam", "probe", "spot"].iter().any(|b| s.starts_with(b)) && ["diam", "size"].iter().any(|d| s.contains(d)) => Col::Beam,
        _ if mass_only && !header.ends_with("(Mass%)") => Col::Ignored,
        _ => match element(header).filter(|_| elements) {
            Some((ox, k)) => Col::Oxide(ox.to_string(), k),
            None => analyte(header).map_or(Col::Ignored, |a| Col::Oxide(a.to_string(), 1.0)),
        },
    }
}

/// The cells of a line; a separator inside double quotes belongs to the cell.
fn cells(l: &str, sep: char) -> Vec<String> {
    let mut quoted = false;
    l.trim_start_matches('\u{feff}')
        .split(|c| {
            quoted ^= c == '"';
            c == sep && !quoted
        })
        .map(|s| s.trim().trim_matches('"').trim().to_string())
        .collect()
}

/// What separates the cells of a table: tab, semicolon (the CSV of Excel where the comma is the decimal sign)
/// or comma, whichever splits a header row into oxides.
fn separator(text: &str) -> char {
    ['\t', ';', ','].into_iter().find(|&sep| text.lines().any(|l| { let c = cells(l, sep); c.len() > 2 && is_header(&c) })).unwrap_or(',')
}

fn is_header(f: &[String]) -> bool {
    f.iter().any(|c| c.to_ascii_lowercase().starts_with("sio2") || element(c).is_some_and(|e| e.0 == "SiO2"))
}

/// The columns of every header row of a table and what `parse_table` reads each as
/// ("" for a column that is ignored), for a preview before the import. Repeats are left out.
pub fn table_columns(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    let sep = separator(text);
    for h in text.lines().map(|l| cells(l, sep)).filter(|f| is_header(f)) {
        let mass_only = h.iter().any(|c| c.ends_with("(Mass%)"));
        let elements = elements_only(&h);
        for name in h.iter().filter(|n| !n.is_empty()) {
            let role = match column(name, mass_only, elements) {
                Col::No => "point number".to_string(),
                Col::Comment => "comment".into(),
                Col::Sample => "sample name".into(),
                Col::Group => "group".into(),
                Col::Time => "date and time".into(),
                Col::Total => "reported total".into(),
                Col::Stage(k) => format!("stage {} (mm; values above 1000 are taken as \u{b5}m)", ["X", "Y", "Z"][k]),
                Col::Beam => "beam diameter (\u{b5}m)".into(),
                Col::Oxide(a, k) if k != 1.0 => format!("{a} (wt.%, element wt.% \u{d7} {k})"),
                Col::Oxide(a, _) => format!("{a} (wt.%)"),
                Col::Ignored => String::new(),
            };
            if !out.iter().any(|o| o.0 == *name) {
                out.push((name.clone(), role));
            }
        }
    }
    out
}

/// A JEOL `*_mass.csv` / summary table, a Cameca-style point table, or any tidy CSV/TSV
/// whose header row names the oxides. With JEOL `*_all.csv` only the `(Mass%)` columns are taken.
pub fn parse_table(text: &str, source: &str) -> Vec<Spot> {
    let (mut group, mut sample) = (String::new(), String::new());
    let mut header: Option<Vec<String>> = None;
    let mut spots: Vec<Spot> = vec![];
    let sep = separator(text);
    for line in text.lines() {
        let f = cells(line, sep);
        // A sheet can hold several blocks, each under its own header row.
        if is_header(&f) {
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
        let elements = elements_only(h);
        let mut s = Spot { group: group.clone(), sample: sample.clone(), source: source.to_string(), ..Default::default() };
        let mut xyz = [f64::NAN; 3];
        for (name, cell) in h.iter().zip(&f) {
            let num = crate::comp::number(cell);
            match column(name, mass_only, elements) {
                Col::No => s.no = cell.parse().unwrap_or(spots.len() as u32 + 1),
                Col::Comment => s.comment = cell.clone(),
                Col::Sample if !cell.is_empty() => s.sample = cell.clone(),
                Col::Group if !cell.is_empty() => s.group = cell.clone(),
                Col::Time => s.time = cell.clone(),
                Col::Total => s.total = num.unwrap_or(f64::NAN),
                Col::Stage(k) => xyz[k] = num.unwrap_or(f64::NAN),
                Col::Beam => s.beam_um = num.filter(|d| *d > 0.0),
                Col::Oxide(a, k) => {
                    if let Some(v) = num {
                        s.oxides.push((a, v * k));
                    } else if !below_detection(cell) {
                        s.unread.push(format!("{a} \"{cell}\""));
                    }
                }
                Col::Sample | Col::Group | Col::Ignored => {}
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
    // An oxide without a number in any row was not analysed: nothing to warn about.
    let read: std::collections::BTreeSet<String> = spots.iter().flat_map(|s| s.oxides.iter().map(|o| o.0.clone())).collect();
    for s in &mut spots {
        s.unread.retain(|u| u.split(" \"").next().is_some_and(|a| read.contains(a)));
    }
    // No stage travels a metre: positions beyond 1000 are micrometres.
    if spots.iter().filter_map(|s| s.stage).flatten().any(|v| v.abs() > 1000.0) {
        for v in spots.iter_mut().filter_map(|s| s.stage.as_mut()).flatten() {
            *v /= 1000.0;
        }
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
    fn cells_that_are_no_number_are_named() {
        let s = parse_table("Sample,SiO2,Al2O3,FeO,MgO,CaO,Cr2O3,NiO\nA,50,15,9,8,11,0.2,n.a.\nB,50,15,n.a.,8,11,bdl,n.a.\nC,50,15,#VALUE!,NaN,11,<0.02,\nD,50,15,9,8,,-,n.a.\n", "t");
        assert_eq!(s.iter().map(|s| s.unread.len()).collect::<Vec<_>>(), [0, 1, 2, 0]);
        assert!(s[1].unread_note().unwrap().contains("FeO \"n.a.\"") && s[2].total == 76.0);
    }

    #[test]
    fn mass_percent_headers_keep_total_and_sample() {
        let t = "DataSet/Point,Comment,SiO2(Mass%),MgO(Mass%),FeO(Mass%),SiO2(Mole%),Total,X,Y,Z\nA7,ol,39.65,45.0,15.3,30.1,97.1,1,2,3\n";
        let s = parse_table(t, "t");
        assert_eq!((s[0].total, s[0].sample.as_str(), s[0].oxides.len(), s[0].stage), (97.1, "A7", 3, Some([1.0, 2.0, 3.0])));
        let cols = table_columns(t);
        assert!(cols.iter().any(|c| c.1 == "reported total") && cols.iter().any(|c| c.0 == "SiO2(Mole%)" && c.1.is_empty()));
    }

    #[test]
    fn reads_semicolons_decimal_commas_and_quoted_cells() {
        let t = "\u{feff}Point;Comment;SiO2;MgO;FeO;Total;X;Y;Z\r\n1;ol, core;39,62;44,5;15,31;99,43;12345;20110;55\r\n";
        let s = parse_table(t, "t");
        assert_eq!((s[0].comment.as_str(), s[0].oxides[0].1, s[0].total, s[0].stage), ("ol, core", 39.62, 99.43, Some([12.345, 20.11, 0.055])));
        let s = parse_table("Point,Comment,SiO2,MgO,FeO\n1,\"ol; core, rim\",40,45,15\n", "t");
        assert_eq!((s[0].comment.as_str(), s[0].oxides[0].1), ("ol; core, rim", 40.0));
    }

    #[test]
    fn element_columns_are_read_as_oxides() {
        let t = "Point,Comment,Si wt%,Mg wt%,Fe wt%,O wt%,Si At%,Total\n1,ol,18.71,26.84,11.89,42.56,14.3,100.0\n";
        let s = parse_table(t, "t");
        let c = s[0].comp();
        assert!((c[0] - 40.03).abs() < 0.01 && (c[6] - 44.51).abs() < 0.01 && (c[crate::comp::FE] - 15.30).abs() < 0.01 && s[0].total == 100.0, "{c:?}");
        assert!(table_columns(t).iter().any(|c| c.0 == "Fe wt%" && c.1.starts_with("FeO (wt.%, element")));
        // Beside oxides an element column is left out; a bare symbol is never read as a weight.
        assert_eq!(parse_table("Point,SiO2,MgO,FeO,Si wt%\n1,40,45,15,18.7\n", "t")[0].oxides.len(), 3);
        assert!(parse_table("Point,Si,Mg,Fe\n1,1.0,1.8,0.2\n", "t").is_empty());
    }

    #[test]
    fn reads_the_beam_diameter() {
        assert_eq!(beam_diameter("$XM_AP_MODE%0 1\n$XM_AP_PROBE_DIAMETER%0 20.0\n"), Some(20.0));
        assert_eq!((beam_diameter("$XM_AP_PROBE_DIAMETER%0 0.0"), beam_diameter("")), (None, None));
        let s = parse_table("Spot,SiO2,MgO,FeO,Beam diameter (um),Beam X\na,40,45,14,5,512\nb,40,45,14,,512\n", "t");
        assert_eq!((s[0].beam_um, s[1].beam_um), (Some(5.0), None));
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
        let cols = table_columns(t);
        let role = |h: &str| cols.iter().find(|c| c.0 == h).map(|c| c.1.as_str());
        assert_eq!((role("SiO2 wt%"), role("Si WT%"), role("Beam X"), role("X"), role("Point#")), (Some("SiO2 (wt.%)"), Some(""), Some(""), Some("stage X (mm; values above 1000 are taken as \u{b5}m)"), Some("point number")));
        let cols = table_columns("DataSet / Point,Sample Name,SiO2
");
        assert_eq!((cols[0].1.as_str(), cols[1].1.as_str()), ("sample name", "sample name"));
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
