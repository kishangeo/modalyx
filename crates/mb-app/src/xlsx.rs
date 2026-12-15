//! Excel export: raw analyses, phase statistics and the report sections, one sheet each.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use crate::Doc;
use mb_core::comp::{self, Comp, NAMES};
use mb_core::project::{self, Results};
use mb_core::{formula, qc};
use rust_xlsxwriter::{DocProperties, Format, Formula, Workbook, XlsxError};

/// Project oxide order of the lab workbooks.
const ORDER: [&str; 11] = ["SiO2", "TiO2", "Cr2O3", "Al2O3", "FeO", "MnO", "NiO", "MgO", "CaO", "Na2O", "K2O"];
/// `Comp` components in the same order (NiO sits in Other).
const CORDER: [usize; 14] = [0, 1, 3, 2, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13];

type Rows = Vec<Vec<String>>;

fn sheet(wb: &mut Workbook, name: &str, rows: &Rows) -> Result<(), XlsxError> {
    let bold = Format::new().set_bold();
    let ws = wb.add_worksheet();
    ws.set_name(name)?;
    for (r, row) in rows.iter().enumerate() {
        // Header rows: several cells, all of them text.
        let header = row.len() > 1 && row.iter().all(|x| x.parse::<f64>().is_err());
        for (c, cell) in row.iter().enumerate() {
            let (r, c) = (r as u32, c as u16);
            match cell.parse::<f64>() {
                Ok(v) if v.is_finite() => ws.write_number(r, c, v)?,
                _ if cell.is_empty() => continue,
                _ if header => ws.write_string_with_format(r, c, cell, &bold)?,
                _ => ws.write_string(r, c, cell)?,
            };
        }
    }
    ws.set_column_width(0, 34)?;
    Ok(())
}

fn raw(doc: &Doc) -> Rows {
    let mut cols: Vec<String> = ORDER.iter().map(|s| s.to_string()).collect();
    for s in &doc.spots {
        for (n, _) in &s.spot.oxides {
            if !cols.iter().any(|c| c.eq_ignore_ascii_case(n)) {
                cols.push(n.clone());
            }
        }
    }
    let mut head: Vec<String> =
        ["Spot", "Sample", "Group", "No", "Phase", "Population", "Included", "Reason", "Total rule"].map(String::from).to_vec();
    head.extend(cols.iter().cloned());
    head.extend(["Total".to_string(), "Comment".to_string()]);
    let mut rows = vec![head];
    for s in &doc.spots {
        let sp = &s.spot;
        let mut r = vec![
            sp.id(),
            sp.sample.clone(),
            sp.group.clone(),
            sp.no.to_string(),
            s.phase.clone(),
            s.population.clone(),
            if s.include { "yes" } else { "no" }.to_string(),
            s.reason.clone(),
            qc::total_flag(&s.phase, sp.total).label().to_string(),
        ];
        for c in &cols {
            r.push(sp.oxides.iter().find(|(n, _)| n.eq_ignore_ascii_case(c)).map_or(String::new(), |(_, v)| v.to_string()));
        }
        r.push(sp.total.to_string());
        r.push(sp.comment.clone());
        rows.push(r);
    }
    rows
}

fn finals(doc: &Doc) -> Rows {
    // `total` is false for rows (SD, min, max) where a sum means nothing.
    let line = |label: &str, c: &Comp, total: bool| -> Vec<String> {
        let mut l: Vec<String> = std::iter::once(label.to_string()).chain(CORDER.iter().map(|&i| c[i].to_string())).collect();
        if total {
            l.push(comp::total(c).to_string());
        }
        l
    };
    let mut rows: Rows = vec![];
    for e in &doc.project.phases {
        rows.push(vec![e.phase.name.clone(), e.choice.clone(), format!("n = {}", e.spots.len()), formula::summary(&e.choice, &e.phase.comp)]);
        let mut head: Vec<String> = std::iter::once("wt.%".to_string()).chain(CORDER.iter().map(|&i| NAMES[i].to_string())).collect();
        head.push("Total".into());
        rows.push(head);
        rows.push(line("Mean", &e.phase.comp, true));
        if let Some(sd) = &e.sd {
            rows.push(line("SD", sd, false));
        }
        if !e.spots.is_empty() {
            let fold = |f: fn(f64, f64) -> f64| {
                let mut c = e.spots[0];
                for s in &e.spots {
                    for i in 0..c.len() {
                        c[i] = f(c[i], s[i]);
                    }
                }
                c
            };
            rows.push(line("Min", &fold(f64::min), false));
            rows.push(line("Max", &fold(f64::max), false));
            // Minor analytes have no column of their own in the balance (they sit in Other).
            for (name, mean, sd, n) in &e.minor {
                rows.push(vec![format!("{name} mean (wt.%)"), mean.to_string(), sd.map_or(String::new(), |s| format!("SD {s:.4}")), format!("n = {n}")]);
            }
            rows.push(vec!["Analyses".into(), e.spot_ids.join("; ")]);
        }
        rows.push(vec![]);
    }
    rows
}

/// The fit that feeds restoration with live formulas: change a yield or a composition in Excel and the
/// calculated bulk, the residuals and the Fe deficit follow. Each formula carries its value, so viewers
/// that do not calculate show the numbers too.
fn audit(wb: &mut Workbook, f: &mb_core::balance::Fit) -> Result<(), XlsxError> {
    let bold = Format::new().set_bold();
    let ws = wb.add_worksheet();
    ws.set_name("Audit")?;
    let np = f.names.len() as u16;
    // A1 notation: columns B.. hold the phases, then target, calculated, residual, fitted.
    let col = |c: u16| -> String {
        let (hi, lo) = (c / 26, (b'A' + (c % 26) as u8) as char);
        if hi == 0 { lo.to_string() } else { format!("{}{lo}", (b'A' + hi as u8 - 1) as char) }
    };
    let (first, last, target, calc) = (col(1), col(np), col(np + 1), col(np + 2));
    let live = |text: String, value: f64| Formula::new(text).set_result(value.to_string());
    ws.write_string(0, 0, format!("{}: {} basis. Live formulas: edit a yield or a composition and the rest follows.", f.mode.label(), if f.dry_basis { "dry" } else { "wet" }))?;
    ws.write_string_with_format(1, 0, "Component", &bold)?;
    for (j, n) in f.names.iter().enumerate() {
        ws.write_string_with_format(1, j as u16 + 1, n, &bold)?;
        ws.write_number(2, j as u16 + 1, f.y[j])?;
    }
    for (k, h) in ["Target (loaded)", "Calculated", "Calculated - target", "Fitted"].iter().enumerate() {
        ws.write_string_with_format(1, np + 1 + k as u16, *h, &bold)?;
    }
    ws.write_string_with_format(2, 0, "Yield y (g per g initial)", &bold)?;
    ws.write_formula(2, np + 1, live(format!("=SUM({first}3:{last}3)"), f.y.iter().sum()))?;
    ws.write_string(2, np + 2, "sum of yields")?;
    let n = NAMES.len();
    for i in 0..n {
        let (r, row) = (3 + i as u32, 4 + i);
        ws.write_string(r, 0, NAMES[i])?;
        for j in 0..f.names.len() {
            ws.write_number(r, j as u16 + 1, f.comps[j][i])?;
        }
        ws.write_number(r, np + 1, f.bulk[i])?;
        // The cached value is the same sum the formula makes.
        let sum: f64 = (0..f.names.len()).map(|j| f.y[j] * f.comps[j][i]).sum();
        ws.write_formula(r, np + 2, live(format!("=SUMPRODUCT(${first}$3:${last}$3,{first}{row}:{last}{row})"), sum))?;
        ws.write_formula(r, np + 3, live(format!("={calc}{row}-{target}{row}"), sum - f.bulk[i]))?;
        ws.write_string(r, np + 4, if f.fitted[i] { "yes" } else { "no" })?;
    }
    let (r, row) = (3 + n as u32, 4 + n);
    ws.write_string_with_format(r, 0, "Total", &bold)?;
    for c in 1..=np + 2 {
        let total: f64 = match c {
            c if c <= np => comp::total(&f.comps[c as usize - 1]),
            c if c == np + 1 => comp::total(&f.bulk),
            _ => (0..f.names.len()).map(|j| f.y[j] * comp::total(&f.comps[j])).sum(),
        };
        ws.write_formula(r, c, live(format!("=SUM({0}4:{0}{1})", col(c), row - 1), total))?;
    }
    let fe = 4 + comp::FE;
    let d = f.bulk[comp::FE] - (0..f.names.len()).map(|j| f.y[j] * f.comps[j][comp::FE]).sum::<f64>();
    let pct = if f.bulk[comp::FE] != 0.0 { 100.0 * d / f.bulk[comp::FE] } else { 0.0 };
    for (k, (label, text, value)) in [
        ("Fe deficit D (g FeO eq. per 100 g initial)", format!("={target}{fe}-{calc}{fe}"), d),
        ("Fe deficit (% of initial Fe)", format!("=IF({target}{fe}=0,0,100*({target}{fe}-{calc}{fe})/{target}{fe})"), pct),
        ("Fe deficit (g Fe per 100 g initial)", format!("=({target}{fe}-{calc}{fe})*55.845/71.844"), d * 55.845 / 71.844),
    ]
    .into_iter()
    .enumerate()
    {
        ws.write_string(r + 2 + k as u32, 0, label)?;
        ws.write_formula(r + 2 + k as u32, 1, live(text, value))?;
    }
    ws.set_column_width(0, 40)?;
    Ok(())
}

/// The whole workbook as bytes (works in the browser too).
/// A workbook of ready tables, one sheet each (the run series).
pub fn tables(list: &[(&str, Rows)]) -> Result<Vec<u8>, XlsxError> {
    let mut wb = Workbook::new();
    wb.set_properties(&DocProperties::new().set_author("Modalyx user"));
    for (name, rows) in list {
        sheet(&mut wb, name, rows)?;
    }
    wb.save_to_buffer()
}

pub fn workbook(doc: &Doc, r: &Results) -> Result<Vec<u8>, XlsxError> {
    let mut wb = Workbook::new();
    wb.set_properties(&DocProperties::new().set_author("Modalyx user"));
    if !doc.spots.is_empty() {
        sheet(&mut wb, "Raw data", &raw(doc))?;
    }
    sheet(&mut wb, "Final", &finals(doc))?;
    if !crate::standards::names(doc).is_empty() {
        sheet(&mut wb, "Standards", &crate::standards::table(doc))?;
    }
    // Structural formula of every included mineral analysis on its ideal oxygen basis (all Fe as Fe2+).
    let mut rows: Rows = vec![["Spot", "Phase", "Oxygens", "Si", "Ti", "Al", "Cr", "Fe", "Mn", "Mg", "Ca", "Na", "K", "P", "Cation sum", "Ideal cations", "Fe3+/total Fe (Droop 1987)", "End-members"]
        .map(String::from)
        .to_vec()];
    for s in doc.spots.iter().filter(|s| s.include) {
        let c = s.spot.comp();
        // Chromite and magnetite have no fixed all-ferrous formula, but they are spinels: 3 cations per 4 oxygens.
        let spinel = matches!(s.phase.as_str(), "Chromite/Cr-spinel" | "Magnetite series").then_some((4.0, 3.0));
        let Some((ox, ideal)) = formula::ideal(&s.phase).or(spinel) else { continue };
        let Some((cat, sum)) = formula::apfu(&c, ox) else { continue };
        let mut r = vec![s.spot.id(), s.phase.clone(), ox.to_string()];
        r.extend(cat.iter().map(|v| format!("{v:.4}")));
        r.extend([format!("{sum:.4}"), ideal.to_string(), formula::droop(&s.phase, &c).map_or(String::new(), |f| format!("{f:.3}")), formula::summary(&s.phase, &c)]);
        rows.push(r);
    }
    if rows.len() > 1 {
        sheet(&mut wb, "Mineral formulae", &rows)?;
    }
    if !doc.images.is_empty() {
        // Every place a point was found: explicit acquisition link and calibrated position, kept apart.
        let mut rows: Rows = vec![["Spot", "Image", "Magnification", "Association (metadata)", "x (pixel)", "y (pixel)", "User verdict", "Reason"].map(String::from).to_vec()];
        for s in &doc.spots {
            for im in &doc.images {
                let st = im.status(&s.spot);
                if matches!(st, mb_core::bse::Status::Outside | mb_core::bse::Status::NoPosition) {
                    continue;
                }
                let [u, v] = s.spot.stage.map_or([f64::NAN; 2], |p| im.locate(p));
                let d = doc.decisions.iter().find(|d| d.spot == s.spot.id() && d.image == im.name);
                rows.push(vec![
                    s.spot.id(),
                    im.name.clone(),
                    im.mag.to_string(),
                    st.label().into(),
                    format!("{:.1}", u * im.full[0]),
                    format!("{:.1}", v * im.full[1]),
                    d.map_or("", |d| if d.confirmed { "confirmed" } else { "rejected" }).to_string(),
                    d.map_or(String::new(), |d| d.reason.clone()),
                ]);
            }
        }
        sheet(&mut wb, "Images", &rows)?;
    }
    // Report sections become sheets named after the lab workbook tabs.
    let mut name = "Inputs".to_string();
    let mut rows: Rows = vec![];
    for row in project::report_rows(&doc.project, r) {
        let next = match row.first().map(String::as_str) {
            Some(h) if row.len() == 1 && h.starts_with("Fit: ") => Some(h[5..].replace("Closed, Fe included", "Closed_Fe")),
            Some(h) if row.len() == 1 && h.starts_with("Fe restoration") => Some("Fe_restore".into()),
            Some(h) if row.len() == 1 && h.starts_with("Monte Carlo") => Some("Monte_Carlo".into()),
            Some(h) if row.len() == 1 && h.starts_with("CIPW norm") => Some("CIPW".into()),
            _ => None,
        };
        if let Some(n) = next {
            sheet(&mut wb, &name, &rows)?;
            name = n;
            rows.clear();
        }
        rows.push(row);
    }
    sheet(&mut wb, &name, &rows)?;
    if let Some(f) = r.fits.iter().find(|(m, _)| *m == doc.project.source).and_then(|(_, f)| f.as_ref().ok()) {
        audit(&mut wb, f)?;
    }
    let included = doc.spots.iter().filter(|s| s.include).count();
    let manifest: Rows = [
        ("Author", "Modalyx user".to_string()),
        ("Software", project::SOFTWARE.to_string()),
        ("Application version", env!("CARGO_PKG_VERSION").to_string()),
        ("Run ID", doc.project.meta.run_id.clone()),
        ("Fit feeding restoration", doc.project.source.label().to_string()),
        ("Monte Carlo seed", doc.project.seed.to_string()),
        ("Monte Carlo draws", doc.project.draws.to_string()),
        ("Analyses imported", doc.spots.len().to_string()),
        ("Analyses included", included.to_string()),
        ("Phases", doc.project.phases.len().to_string()),
        // ponytail: one cell holds 32767 characters; a longer project is cut, save the .json for the full record
        ("Project (JSON)", serde_json::to_string(&doc.project).unwrap_or_default().chars().take(32000).collect()),
    ]
    .into_iter()
    .map(|(k, v)| vec![k.to_string(), v])
    .collect();
    sheet(&mut wb, "Manifest", &manifest)?;
    wb.save_to_buffer()
}
