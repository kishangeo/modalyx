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
    /// Earlier analyses of the project with the same sample and number, so that every one has a name of its own.
    #[serde(default, skip_serializing_if = "is_first")]
    pub copy: u32,
    /// Oxides in the instrument's own order and naming, wt.%, as reported.
    #[serde(deserialize_with = "or_left_out")]
    pub oxides: Vec<(String, f64)>,
    /// As-reported, unnormalised total.
    #[serde(deserialize_with = "or_zero")]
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
        match self.copy {
            0 => format!("{}/{}", self.sample, self.no),
            k => format!("{}/{} ({})", self.sample, self.no, k + 1),
        }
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

/// The label of a statistic of a worked table: "Mean", "Average (n = 5)", "Std. dev.", "2SD". "Average glass" is none:
/// published tables give such rows as compositions.
fn is_summary(cell: &str) -> bool {
    const WORDS: [&str; 26] = [
        "mean", "average", "avg", "sd", "stdev", "stddev", "stdv", "standarddeviation", "1s", "2s", "1sd", "2sd", "1\u{3c3}", "2\u{3c3}", "\u{3c3}", "1sigma", "2sigma", "\u{b1}", "min", "max", "minimum", "maximum", "median", "rsd", "detectionlimit", "detectionlimits",
    ];
    let c = cell.to_lowercase().replace(['.', ' ', '_', '%'], "");
    WORDS.iter().filter_map(|w| c.strip_prefix(w)).any(|r| r.is_empty() || r.starts_with("n=") || r.strip_prefix('(').is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit() || c == ')') || r.starts_with("n=") || r.starts_with("wt") || r.starts_with("ppm")))
}

/// Null, as versions up to 0.4.29 wrote a value that was no number, is read as 0.
fn or_zero<'de, D: serde::Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    Ok(Option::<f64>::deserialize(d)?.unwrap_or(0.0))
}

fn is_first(copy: &u32) -> bool {
    *copy == 0
}

fn or_left_out<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<(String, f64)>, D::Error> {
    Ok(Vec::<(String, Option<f64>)>::deserialize(d)?.into_iter().filter_map(|(k, v)| Some((k, v?))).collect())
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
    let wt: Vec<Vec<String>> = wt.lines().map(fields).collect();
    for e in elem.lines().map(fields) {
        // By point number, so that a line missing in one file does not shift the rest.
        let Some(w) = e.first().and_then(|no| wt.iter().find(|w| w.first() == Some(no))) else { continue };
        let Some(n) = e.get(1).and_then(|v| v.parse::<usize>().ok()) else { continue };
        if e.len() < 2 + n || w.len() < 3 + n {
            continue;
        }
        let (mut oxides, mut unread) = (vec![], vec![]);
        for (name, cell) in e[2..].iter().zip(&w[2..2 + n]) {
            match comp::number(cell) {
                Some(v) => oxides.push((name.clone(), v)),
                None if below_detection(cell) => {}
                None => unread.push(format!("{name} \"{cell}\"")),
            }
        }
        spots.push(Spot {
            no: e[0].parse().unwrap_or(0),
            total: comp::number(&w[2 + n]).unwrap_or_else(|| oxides.iter().map(|o| o.1).sum()),
            oxides,
            unread,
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
const MASS: [&str; 17] = ["(mass%)", "(mass %)", "mass %", "(weight%)", "weight%", "weight percent", "(wt%)", "(wt.%)", "(wt %)", "(wt. %)", "[wt%]", "[wt.%]", "mass%", "wt.%", "wt%", "wt. %", "wt %"];

/// A header without its weight unit, or None when it has none.
fn mass_unit(header: &str) -> Option<&str> {
    let (n, low) = (header.trim(), header.trim().to_ascii_lowercase());
    MASS.iter().find(|u| low.ends_with(*u)).map(|u| n[..n.len() - u.len()].trim_end_matches([' ', '_', ',']))
}

/// Oxides that databases write in capitals (SIO2, FE2O3).
const OXIDES: [&str; 27] = [
    "SiO2", "TiO2", "Al2O3", "Cr2O3", "Fe2O3", "FeO", "MnO", "MgO", "CaO", "Na2O", "K2O", "P2O5", "H2O", "CO2", "SO3", "SO2", "NiO", "CoO", "CuO", "ZnO", "BaO", "SrO", "V2O3", "V2O5", "ZrO2", "Nb2O5", "Rb2O",
];

/// An element wt.% column as its oxide: (oxide, oxide wt.% per element wt.%), all Fe as FeO.
/// Only with a mass unit, so that atom %, cations per formula unit and k-ratios under bare element names are never read as weights.
fn element(header: &str) -> Option<(&'static str, f64)> {
    const F: [(&str, &str, f64); 14] = [
        ("Si", "SiO2", 2.13931), ("Ti", "TiO2", 1.66848), ("Al", "Al2O3", 1.88944), ("Cr", "Cr2O3", 1.46154), ("Fe", "FeO", 1.28649),
        ("Mn", "MnO", 1.29122), ("Mg", "MgO", 1.65826), ("Ca", "CaO", 1.39920), ("Na", "Na2O", 1.34796), ("K", "K2O", 1.20460),
        ("P", "P2O5", 2.29133), ("Ni", "NiO", 1.27259), ("Ba", "BaO", 1.11650), ("Sr", "SrO", 1.18260),
    ];
    let header = plain(header);
    let n = mass_unit(&header)?;
    F.iter().find(|e| e.0 == n).map(|e| (e.1, e.2))
}

/// A header row without any oxide column: its element wt.% columns are converted to oxides.
/// Beside oxide columns they are left out, as they would count twice.
fn elements_only(h: &[String]) -> bool {
    !h.iter().any(|c| analyte(c).is_some_and(|a| a.contains('O')))
}

/// A header in the plain spelling: "SiO\u{2082} (wt%)" and "wt% SiO2" as "SiO2 wt%", "Total Fe as FeO" and "\u{3a3}FeO" as "FeOT".
fn plain(header: &str) -> String {
    let h: String = header.trim().chars().map(|c| if ('\u{2080}'..='\u{2089}').contains(&c) { (b'0' + (c as u32 - 0x2080) as u8) as char } else { c }).collect();
    let low = h.to_ascii_lowercase();
    // The unit in front, as some tables print it (longest first, so that nothing of it is left).
    let h = ["(wt. %)", "(wt.%)", "(wt %)", "(wt%)", "wt. %", "wt.%", "wt %", "wt%", "mass%", "mass %", "weight%"].iter().find(|u| low.starts_with(*u) && low.len() > u.len()).map_or(h.clone(), |u| format!("{} wt%", h[u.len()..].trim()));
    let (name, unit) = mass_unit(&h).map_or((h.as_str(), ""), |n| (n, " wt%"));
    let iron = name.to_lowercase().replace([' ', '_', '-', '^', '(', ')', '[', ']', '.', '*'], "");
    match iron.as_str() {
        "tfeo" | "\u{3c3}feo" | "totalfeo" | "feoall" | "totalfeasfeo" | "fetotalasfeo" | "fetasfeo" | "allfeasfeo" => format!("FeOT{unit}"),
        "tfe2o3" | "\u{3c3}fe2o3" | "totalfe2o3" | "fe2o3all" | "totalfeasfe2o3" | "fetotalasfe2o3" | "fetasfe2o3" | "allfeasfe2o3" => format!("Fe2O3T{unit}"),
        // FeO^T, FeO^tot and FeO* are read below; the raised sign is dropped.
        _ if h.contains('^') => h.replace('^', ""),
        _ => h,
    }
}

/// The analyte named by a column header, or None when the column is not an oxide wt.% column.
/// Taken: an oxide formula (SiO2, Fe2O3, H2O ...), total-iron spellings, and F, Cl, S;
/// a wt.% unit after the name is allowed. Element wt.%, atom %, k-ratios, beam and
/// stage columns of instrument exports are left out: they must not reach the total.
pub(crate) fn analyte(header: &str) -> Option<String> {
    oxide(header).or_else(|| {
        // The mark of a footnote: "SiO2a", "FeO*b", "CaO\u{2020}".
        let bare = header.trim().strip_suffix(['a', 'b', 'c', 'd', 'e', '\u{b9}', '\u{b2}', '\u{b3}', '\u{2020}', '\u{2021}', '\u{a7}'])?;
        oxide(bare).filter(|a| a.contains('O'))
    })
}

fn oxide(header: &str) -> Option<String> {
    let header = plain(header);
    let mut n = header.strip_prefix("Oxide ").unwrap_or(&header);
    // "SiO2 (%)" beside an oxide formula is wt.%; "Si %" may be atoms and stays out.
    n = mass_unit(n).or_else(|| n.strip_suffix("(%)").or_else(|| n.strip_suffix('%')).map(str::trim_end)).unwrap_or(n);
    let low = n.to_ascii_lowercase().replace([' ', '_'], "");
    match low.as_str() {
        "feo*" | "feot" | "feo(t)" | "fe2o3t" | "fe2o3(t)" | "f" | "cl" | "s" => return Some(n.into()),
        "feotot" | "feo(tot)" | "feototal" | "feo(total)" | "feotot." | "feo[t]" => return Some("FeOT".into()),
        "fe2o3*" | "fe2o3tot" | "fe2o3(tot)" | "fe2o3total" | "fe2o3(total)" | "fe2o3tot." | "fe2o3[t]" => return Some("Fe2O3T".into()),
        _ => {}
    }
    if let Some(o) = OXIDES.iter().find(|o| o.eq_ignore_ascii_case(n)) {
        return Some(o.to_string());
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
    (i == b.len()).then(|| n.to_string())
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
    /// The axis, and the factor to mm when the header names the unit.
    Stage(usize, Option<f64>),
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
    match lower.trim_end_matches("(mass%)").replace([' ', '_'], "").as_str() {
        "no." | "no" | "point" | "spot" | "id" | "point#" | "#" | "pointno" | "pointno." | "spotno" | "spotno." | "spot#" | "analysis" | "analysisno" | "analysisno." | "analysis#" | "pointid" | "pointnumber" | "pt" | "pt." | "ptno" | "ptno." | "pt#" | "nr" | "nr." | "number" | "spotid" | "spotnumber" | "analysisid" | "analysisnumber" => Col::No,
        "comment" | "comments" | "phase" | "label" | "mineral" | "note" | "notes" | "remark" | "remarks" | "description" | "phasename" | "mineralname" | "mineralphase" | "pointname" | "spotname" | "analysisname" | "location" | "domain" | "texture" => Col::Comment,
        "dataset/point" | "sample" | "samplename" | "name" | "sampleid" | "sampleno" | "sampleno." | "sample#" | "run" | "runno" | "runno." | "runid" | "experiment" | "experimentno" | "experimentno." | "exp" | "exp." | "expno" | "expno." | "mount" | "specimen" => Col::Sample,
        "group" => Col::Group,
        "date" | "time" | "date/time" | "datetime" | "date&time" | "dateandtime" | "timestamp" | "acquisitiondate" | "acquisitiontime" | "analysisdate" | "analysistime" | "dateofanalysis" => Col::Time,
        "total" | "total(wt.%)" | "total(wt%)" | "totalwt.%" | "totalwt%" | "totals" | "sum" | "sum(wt.%)" | "sum(wt%)" | "wt%total" | "wt.%total" | "total%" | "total(%)" | "sum%" | "sum(%)" | "oxidetotal" | "oxidetotals" | "totaloxides" | "sumoxides" | "sumofoxides" | "analyticaltotal" => Col::Total,
        s if ["beam", "probe", "spot"].iter().any(|b| s.starts_with(b)) && ["diam", "size"].iter().any(|d| s.contains(d)) => Col::Beam,
        s if axis(s).is_some() => axis(s).map_or(Col::Ignored, |(k, unit)| Col::Stage(k, unit)),
        _ if mass_only && !header.ends_with("(Mass%)") => Col::Ignored,
        _ => match element(header).filter(|_| elements) {
            Some((ox, k)) => Col::Oxide(ox.to_string(), k),
            None => analyte(header).map_or(Col::Ignored, |a| Col::Oxide(a, 1.0)),
        },
    }
}

/// "x", "x(mm)", "stagex[\u{b5}m]", "x-pos": the stage axis of a header in small letters without spaces, and the
/// factor to mm when it names the unit. "Beam X" is the deflection of the beam and no stage position.
fn axis(header: &str) -> Option<(usize, Option<f64>)> {
    let s: String = header.chars().filter(|c| !"()[]_-.,/".contains(*c)).collect();
    let (s, unit) = [("\u{b5}m", 1e-3), ("\u{3bc}m", 1e-3), ("um", 1e-3), ("microns", 1e-3), ("micron", 1e-3), ("mm", 1.0)].iter().find_map(|(u, f)| s.strip_suffix(u).map(|s| (s, Some(*f)))).unwrap_or((&s, None));
    let s = s.strip_prefix("stage").or_else(|| s.strip_suffix("stage")).unwrap_or(s);
    let s = ["position", "pos", "coordinate", "coord"].iter().find_map(|w| s.strip_suffix(w).or_else(|| s.strip_prefix(w))).unwrap_or(s);
    ["x", "y", "z"].iter().position(|a| *a == s).map(|k| (k, unit))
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
    ['\t', ';', ','].into_iter().find(|&sep| text.lines().any(|l| { let c = cells(l, sep); c.len() > 1 && is_header(&c) })).unwrap_or(',')
}

/// A table with the oxides down its first column and an analysis in each further column, as papers print them,
/// turned the usual way round; None when some row already names the oxides.
fn upright(text: &str) -> Option<String> {
    let sep = separator(text);
    let rows: Vec<Vec<String>> = text.lines().map(|l| cells(l, sep)).collect();
    if rows.iter().any(|r| r.iter().filter(|c| analyte(c).is_some() || element(c).is_some()).count() > 2) {
        return None;
    }
    let name = |r: &Vec<String>, k: usize| r.get(k).is_some_and(|c| analyte(c).is_some() || element(c).is_some());
    let k = (0..3).find(|&k| rows.iter().filter(|r| name(r, k)).count() > 2)?;
    let first = rows.iter().position(|r| name(r, k))?;
    // The row over the oxides names the analyses, whatever it is called, unless a row says it holds the samples.
    let known = |c: &str| column(c, false, false);
    let title = if rows.iter().any(|r| r.get(k).is_some_and(|c| known(c) == Col::Sample)) { None } else { (0..first).rev().find(|&i| rows[i].iter().skip(k + 1).any(|c| !c.is_empty()) && known(&rows[i][k]) == Col::Ignored) };
    // As wide as the oxide rows are filled: a stray cell far to the right makes no columns.
    let width = rows.iter().filter(|r| name(r, k)).filter_map(|r| r.iter().rposition(|c| !c.is_empty())).max()? + 1;
    let line = |j: usize| rows.iter().enumerate().map(|(i, r)| if j == k && title == Some(i) { "Sample".to_string() } else { r.get(j).cloned().unwrap_or_default().replace('\t', " ") }).collect::<Vec<_>>().join("\t");
    Some((k..width).map(line).collect::<Vec<_>>().join("\n"))
}

fn is_header(f: &[String]) -> bool {
    f.iter().any(|c| plain(c).to_ascii_lowercase().starts_with("sio2") || element(c).is_some_and(|e| e.0 == "SiO2"))
}

/// A header row with its empty cells filled from the row above: papers write "Run, Phase, Oxides (wt.%)" over the oxides.
fn header_under(above: &[String], mut f: Vec<String>) -> Vec<String> {
    for (c, a) in f.iter_mut().zip(above) {
        if c.is_empty() && !matches!(column(a, false, false), Col::Ignored | Col::Oxide(..)) {
            *c = a.clone();
        }
    }
    f
}

/// What each column of a header row is read as. Of an oxide in two columns (measured and normalised to 100) the first counts.
fn roles(h: &[String]) -> Vec<Col> {
    let mass_only = h.iter().any(|c| c.ends_with("(Mass%)"));
    let elements = elements_only(h);
    let mut taken: Vec<String> = vec![];
    h.iter()
        .map(|name| match column(name, mass_only, elements) {
            Col::Oxide(a, _) if taken.contains(&a) => Col::Ignored,
            Col::Oxide(a, k) => {
                taken.push(a.clone());
                Col::Oxide(a, k)
            }
            c => c,
        })
        .collect()
}

/// The columns of every header row of a table and what `parse_table` reads each as
/// ("" for a column that is ignored), for a preview before the import. Repeats are left out.
pub fn table_columns(text: &str) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = vec![];
    let turned = upright(text);
    let text = turned.as_deref().unwrap_or(text);
    let sep = separator(text);
    let mut above: Vec<String> = vec![];
    for f in text.lines().map(|l| cells(l, sep)) {
        if !is_header(&f) {
            above = f;
            continue;
        }
        let h = header_under(&above, f);
        for (name, col) in h.iter().zip(roles(&h)).filter(|c| !c.0.is_empty()) {
            let role = match col {
                Col::No => "point number".to_string(),
                Col::Comment => "comment".into(),
                Col::Sample => "sample name".into(),
                Col::Group => "group".into(),
                Col::Time => "date and time".into(),
                Col::Total => "reported total".into(),
                Col::Stage(k, unit) => format!("stage {} ({})", ["X", "Y", "Z"][k], unit.map_or("mm; values above 1000 are taken as \u{b5}m", |f| if f == 1.0 { "mm" } else { "\u{b5}m" })),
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
    let mut header: Option<(Vec<String>, Vec<Col>)> = None;
    let mut above: Vec<String> = vec![];
    // The phase named in a line of its own over a block, and whether an analysis has followed it.
    let (mut title, mut used) = (String::new(), false);
    let mut last_sample = String::new();
    let mut spots: Vec<Spot> = vec![];
    let mut no_unit = false;
    let turned = upright(text);
    let text = turned.as_deref().unwrap_or(text);
    let sep = separator(text);
    for line in text.lines() {
        let f = cells(line, sep);
        // A sheet can hold several blocks, each under its own header row.
        if is_header(&f) {
            let h = header_under(&above, f);
            header = Some((h.clone(), roles(&h)));
            last_sample.clear();
            if used {
                title.clear();
            }
            continue;
        }
        above = f.clone();
        if let [one] = f.iter().filter(|c| !c.is_empty()).collect::<Vec<_>>()[..] {
            if one.split_whitespace().count() <= 4 && crate::phaseid::from_comment(one).is_some() {
                (title, used) = (one.clone(), false);
            }
        }
        let Some((h, roles)) = &header else {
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
        if f.iter().any(|c| is_summary(c)) {
            continue;
        }
        let mut s = Spot { group: group.clone(), sample: sample.clone(), source: source.to_string(), ..Default::default() };
        let mut xyz = [f64::NAN; 3];
        let (mut label, mut named, mut sum) = ("", false, None);
        let mut sample_cell = false;
        for ((name, role), cell) in h.iter().zip(roles).zip(&f) {
            // "40.12 \u{b1} 0.05" and "40.12(5)" are the value before its uncertainty; "40.12*" and "40.12a" have a footnote.
            let num = crate::comp::number(cell).or_else(|| crate::comp::number(cell.split(['\u{b1}', '(']).next()?.trim_end_matches(['*', '%', '\u{2020}', '\u{2021}', '\u{a7}', '\u{b9}', '\u{b2}', '\u{b3}', 'a', 'b', 'c', 'd'])));
            match role.clone() {
                // A point called "ol-3a" keeps its name as the comment, below.
                Col::No => match cell.parse() {
                    Ok(n) => (s.no, label) = (n, ""),
                    Err(_) if s.no == 0 => label = cell,
                    Err(_) => {}
                },
                // Phase and Comment may stand in two columns.
                Col::Comment if cell.is_empty() || s.comment.split("; ").any(|c| c == cell) => {}
                Col::Comment => s.comment = if s.comment.is_empty() { cell.clone() } else { format!("{}; {cell}", s.comment) },
                // A column called Sample counts before one called Run, Experiment or Name.
                Col::Sample if !cell.is_empty() => {
                    let first = ["sample", "dataset"].iter().any(|w| name.to_ascii_lowercase().starts_with(w));
                    if first || !named {
                        s.sample = cell.clone();
                    }
                    named |= first;
                    sample_cell = true;
                }
                Col::Group if !cell.is_empty() => s.group = cell.clone(),
                // Date and time may stand in two columns.
                Col::Time => s.time = format!("{} {cell}", s.time).trim().to_string(),
                // Tables with a formula beside the oxides have a second total or sum, of the cations.
                Col::Total if name.to_ascii_lowercase().starts_with("sum") => sum = sum.or(num),
                Col::Total if s.total == 0.0 || s.total.is_nan() => s.total = num.unwrap_or(f64::NAN),
                Col::Stage(k, unit) => {
                    xyz[k] = num.map_or(f64::NAN, |v| v * unit.unwrap_or(1.0));
                    no_unit |= unit.is_none();
                }
                Col::Beam => s.beam_um = num.filter(|d| *d > 0.0),
                Col::Oxide(a, k) => {
                    if let Some(v) = num {
                        s.oxides.push((a, v * k));
                    } else if !below_detection(cell) {
                        s.unread.push(format!("{a} \"{cell}\""));
                    }
                }
                Col::Sample | Col::Group | Col::Total | Col::Ignored => {}
            }
        }
        // Databases give total iron beside FeO and Fe2O3: it counts once.
        crate::comp::iron_once(&mut s.oxides);
        // A row with one or two numbers under oxide headings is a note or a statistic, not an analysis.
        if s.oxides.len() < 3 {
            continue;
        }
        // "Std" is the standard deviation in one table and a standard in another: the sum of the row tells.
        // The same for the number of analyses and the detection limits (wt.% or ppm).
        let all: f64 = s.oxides.iter().map(|o| o.1).sum();
        let statistic = |c: &str| ["std", "n", "lod", "loq", "mdl", "dl"].iter().any(|w| c.eq_ignore_ascii_case(w));
        if !(40.0..=110.0).contains(&all) && f.iter().zip(roles).any(|(c, r)| !matches!(r, Col::Oxide(..)) && statistic(c)) {
            continue;
        }
        // Small numbers under an analysis in a row without any name are its standard deviations.
        if all < 10.0 && !spots.is_empty() && s.no == 0 && label.is_empty() && s.comment.is_empty() && !sample_cell && roles.iter().any(|r| matches!(r, Col::No | Col::Sample | Col::Comment)) {
            continue;
        }
        // A sample name in merged cells stands in the first row only.
        if sample_cell {
            last_sample = s.sample.clone();
        } else if !last_sample.is_empty() {
            s.sample = last_sample.clone();
        }
        if s.no == 0 {
            s.no = spots.len() as u32 + 1;
        }
        // The name of the point, then the phase over the block, unless the comment names one.
        let mut add = |t: &str| {
            if !t.is_empty() && !s.comment.split("; ").any(|c| c == t) {
                s.comment = if s.comment.is_empty() { t.to_string() } else { format!("{}; {t}", s.comment) };
            }
        };
        if label != s.sample {
            add(label);
        }
        used = true;
        if crate::phaseid::from_comment(&s.comment).is_none() {
            s.comment = [s.comment.as_str(), title.as_str()].iter().filter(|t| !t.is_empty()).copied().collect::<Vec<_>>().join("; ");
        }
        if !s.total.is_finite() || s.total == 0.0 {
            let all: f64 = s.oxides.iter().map(|(_, v)| v).sum();
            s.total = sum.filter(|t| (t - all).abs() < 0.3 * all).unwrap_or(all);
        }
        // The place on a picture needs X and Y only; the height may be missing.
        if xyz[0].is_finite() && xyz[1].is_finite() {
            s.stage = Some([xyz[0], xyz[1], if xyz[2].is_finite() { xyz[2] } else { 0.0 }]);
        }
        spots.push(s);
    }
    // An oxide without a number in any row was not analysed: nothing to warn about.
    let read: std::collections::BTreeSet<String> = spots.iter().flat_map(|s| s.oxides.iter().map(|o| o.0.clone())).collect();
    for s in &mut spots {
        s.unread.retain(|u| u.split(" \"").next().is_some_and(|a| read.contains(a)));
    }
    // No stage travels a metre: positions beyond 1000 are micrometres, where the header names no unit.
    if no_unit && spots.iter().filter_map(|s| s.stage).flatten().any(|v| v.abs() > 1000.0) {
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

    /// A cell without a number must not make a project that cannot be opened again (JSON has no NaN).
    #[test]
    fn unreadable_cells_of_a_session_survive_saving() {
        let elem = " 1 3 FeO MgO SiO2\n 2 3 FeO MgO SiO2\n 3 3 FeO MgO SiO2\n";
        // The line of point 2 is missing: point 3 keeps its own values.
        let s = parse_qnt(elem, " 1 3 ***** 45.0 40.0 *****\n 3 3 9.0 46.0 41.0 96.0\n", None, None, "t");
        assert_eq!(s.iter().map(|s| (s.no, s.total, s.unread.len())).collect::<Vec<_>>(), [(1, 85.0, 1), (3, 96.0, 0)]);
        let back: Vec<Spot> = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back[0].oxides, s[0].oxides);
        // Projects saved with such a value by earlier versions open too.
        let old = r#"{"group":"","sample":"A","no":1,"oxides":[["FeO",null],["MgO",45.0]],"total":null,"comment":"","stage":null,"time":"","source":""}"#;
        let old: Spot = serde_json::from_str(old).unwrap();
        assert_eq!((old.oxides.len(), old.total), (1, 0.0));
    }

    #[test]
    fn labels_statistics_and_standards_of_a_table() {
        let t = "Analysis,Phase,Comment,SiO2,MgO,FeO,Sum\nol-3a,,,40,45,15,100\n7,Olivine,rim,40,45,15,100\nAverage (n = 2),,,40,45,15,100\nStd. dev.,,,0.1,0.2,0.1,\nStd,,,0.1,0.2,0.1,\n9,std,,41,49,10,100\nAverage glass,,,50,8,10,68\n";
        let s = parse_table(t, "t");
        assert_eq!(s.iter().map(|s| (s.no, s.comment.as_str(), s.total)).collect::<Vec<_>>(), [(1, "ol-3a", 100.0), (7, "Olivine; rim", 100.0), (9, "std", 100.0), (4, "Average glass", 68.0)]);
        for (c, want) in [("Mean", true), ("2\u{3c3}", true), ("s.d.", true), ("Mean (5)", true), ("Max", true), ("Maxwell 3", false), ("Minas", false), ("sd-12", false), ("", false)] {
            assert_eq!(is_summary(c), want, "{c}");
        }
    }

    #[test]
    fn cation_sums_and_run_columns_do_not_take_over() {
        let one = |t: &str| parse_table(t, "t").remove(0);
        let s = one("Sample,Run,SiO2,MgO,FeO,Total,Si,Mg,Sum\nA,R7,40,45,14,99.5,1.0,2.0,3.0\n");
        assert_eq!((s.sample.as_str(), s.total), ("A", 99.5));
        let s = one("Run,Sample,SiO2,MgO,FeO,Sum\nR7,A,40,45,14,3.0\n");
        assert_eq!((s.sample.as_str(), s.total), ("A", 99.0));
        let s = one("Run,SiO2,MgO,FeO,Sum\nR7,40,45,14,99.2\n");
        assert_eq!((s.sample.as_str(), s.total), ("R7", 99.2));
    }

    #[test]
    fn cells_that_are_no_number_are_named() {
        let s = parse_table("Sample,SiO2,Al2O3,FeO,MgO,CaO,Cr2O3,NiO\nA,50,15,9,8,11,0.2,n.a.\nB,50,15,n.a.,8,11,bdl,n.a.\nC,50,15,#VALUE!,NaN,11,<0.02,\nD,50,15,9,8,,-,n.a.\n", "t");
        assert_eq!(s.iter().map(|s| s.unread.len()).collect::<Vec<_>>(), [0, 1, 2, 0]);
        assert!(s[1].unread_note().unwrap().contains("FeO \"n.a.\"") && s[2].total == 76.0);
    }

    #[test]
    fn oxide_columns_in_other_spellings() {
        for h in ["SiO\u{2082}", "SiO\u{2082} (wt.%)", "wt% SiO2", "wt.% SiO2", "Wt. % SiO2", "SiO2 (mass %)", "SiO2 Weight%", "SiO2 %", "SiO2(%)"] {
            assert_eq!(analyte(h).as_deref(), Some("SiO2"), "{h}");
        }
        for h in ["TFeO", "\u{3a3}FeO", "Total Fe as FeO", "FeO^T", "T-FeO (wt%)", "FeO*"] {
            assert!(analyte(h).is_some_and(|a| a.starts_with("FeO")), "{h}");
        }
        assert_eq!((analyte("tFe2O3").as_deref(), element("wt% Si").map(|e| e.0)), (Some("Fe2O3T"), Some("SiO2")));
        for h in ["SiO2 mol%", "SiO2 err", "SiO2 1\u{3c3}", "SiO2 err%", "Si %", "Si at%", "wt%", "%", "NiO ppm", "Fe3+/\u{3a3}Fe"] {
            assert!(analyte(h).is_none() && element(h).is_none(), "{h}");
        }
        // Measured and normalised side by side: the first counts, once.
        let s = parse_table("Pt.\tMineral name\twt% SiO\u{2082}\twt% MgO\twt% \u{3a3}FeO\tOxide total\tSiO2\tMgO\tFeOT\n4\tol\t40\t45\t14\t99\t40.4\t45.5\t14.1\n", "t");
        assert_eq!((s[0].no, s[0].comment.as_str(), s[0].total, s[0].oxides.len(), s[0].comp()[0]), (4, "ol", 99.0, 3, 40.0));
    }

    #[test]
    fn tables_laid_out_as_in_papers() {
        let read = |t: &str| parse_table(t, "t").iter().map(|s| format!("{}/{} {} {}", s.sample, s.no, s.comment, s.oxides.len())).collect::<Vec<_>>();
        // Merged cells of the run, a row of deviations without a name, the names of two columns in the row above.
        assert_eq!(read("Run,Phase,Oxides (wt%),,,\n,,SiO2,MgO,FeO,Total\nR1,Ol,40.1,49.3,10.2,99.6\n,,0.2,0.3,0.1,\n,Gl,50.3,9.5,10,69.8\nR2,Ol,40.3,49.5,10,99.8\n"), ["R1/1 Ol 3", "R1/2 Gl 3", "R2/3 Ol 3"]);
        // The phase in a line over its block, before the header or after it; a note is no phase.
        assert_eq!(read("Table 2. Olivine and glass of all the runs\nOlivine,,,\nPoint,SiO2,MgO,FeO\n1,40,49,10\nBasaltic glass,,,\n2,50,9,10\n\nPoint,SiO2,MgO,FeO\n1,41,49,10\n"), ["/1 Olivine 3", "/2 Basaltic glass 3", "/1  3"]);
        // Footnote marks; counts and detection limits; a point with a name and a phase keeps both.
        assert_eq!(read("Spot,Phase,SiO2a,MgO,FeO*b\n12-3,ol,40.1*,49%,10a\nn,,5,5,5\nLOD,,0.02,0.02,0.03\nDetection limit (ppm),,200,150,300\n"), ["/1 ol; 12-3 3"]);
        // A hole keeps its row when it has a number, and a standard its name.
        assert_eq!(read("Point,SiO2,MgO,FeO\n1,40,49,10\n2,0.2,0.1,0.1\nstd,40,49,10\n").len(), 3);
    }

    #[test]
    fn stage_columns_by_other_names() {
        for (x, y, want) in [("X (mm)", "Y (mm)", [12.5, 20.0]), ("Stage X [\u{b5}m]", "Stage Y [\u{b5}m]", [0.0125, 0.02]), ("X-Pos", "Y-Pos", [12.5, 20.0]), ("x_um", "y_um", [0.0125, 0.02]), ("X Position (microns)", "Y Position (microns)", [0.0125, 0.02])] {
            let s = parse_table(&format!("Point,{x},{y},SiO2,MgO,FeO,Date & Time\n1,12.5,20,40,45,15,2026/01/05 10:00\n"), "t");
            assert_eq!((s[0].stage, s[0].time.as_str(), s[0].total), (Some([want[0], want[1], 0.0]), "2026/01/05 10:00", 100.0), "{x}");
        }
        // The deflection of the beam is no stage position, and Y2O3 stays an oxide.
        assert!(axis("beamx").is_none() && axis("y2o3").is_none() && axis("max").is_none() && axis("mm").is_none());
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
    fn tables_as_papers_and_databases_write_them() {
        // Oxides down the side, one analysis per column; a column of standard deviations is no analysis.
        let paper = "Table 2. Phases\nwt.%,Ol-1,1\u{3c3},Cpx 2\nPhase,ol,,cpx\nSiO2,40.12(5),0.05,51.6 \u{b1} 0.2\nMgO,49.0,0.1,16.5\nFeO,10.1,0.1,5.5\nCaO,0.2,b.d.l.,20.4\nTotal,99.42,,94.0\n";
        let s = parse_table(paper, "f");
        assert_eq!(s.iter().map(|s| (s.sample.as_str(), s.comment.as_str(), s.oxides.len(), s.oxides[0].1, s.total)).collect::<Vec<_>>(), [("Ol-1", "ol", 4, 40.12, 99.42), ("Cpx 2", "cpx", 4, 51.6, 94.0)]);
        assert!(table_columns(paper).contains(&("Sample".into(), "sample name".into())));
        // One composition without a name.
        assert_eq!(parse_table("SiO2\t50\nMgO\t30\nFeO\t20\n", "f").iter().map(|s| s.total).collect::<Vec<_>>(), [100.0]);
        // Capitals and units of a database; total iron stands beside its parts and counts once.
        let s = parse_table("SAMPLE NAME,SIO2(WT%),AL2O3(WT%),FE2O3(WT%),FEO(WT%),FEOT(WT%),MGO (wt. %)\nx,50,15,2,8.2,10,8\n", "f");
        assert_eq!((s[0].sample.as_str(), s[0].total, s[0].comp()[crate::comp::FE], s[0].comp()[0], s[0].comp()[2]), ("x", 83.0, 10.0, 50.0, 15.0));
        let s = parse_table("SiO2,FeO tot,MgO,Fe2O3\n50,10,8,\n", "f");
        assert_eq!((s[0].comp()[crate::comp::FE], s[0].oxides.len()), (10.0, 3));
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
        let two = parse_table("Date\tTime\tSiO2\tMgO\tFeO\n2026/12/03\t09:05:10\t40.1\t45.2\t10.2\n", "test");
        assert_eq!(two[0].time, "2026/12/03 09:05:10");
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
