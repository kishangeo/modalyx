//! Excel export: raw analyses, phase statistics and the report sections, one sheet each.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use crate::Doc;
use mb_core::comp::{self, Comp, NAMES};
use mb_core::project::{self, Results};
use mb_core::{formula, qc};
use rust_xlsxwriter::{DocProperties, Format, Workbook, XlsxError};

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
            // NiO has no column of its own in the balance (it sits in Other): report it from the raw analyses.
            let ni: Vec<f64> = doc
                .spots
                .iter()
                .filter(|s| e.spot_ids.contains(&s.spot.id()))
                .filter_map(|s| s.spot.oxides.iter().find(|(n, _)| n.eq_ignore_ascii_case("NiO")).map(|x| x.1))
                .collect();
            if !ni.is_empty() {
                rows.push(vec!["NiO mean (wt.%)".into(), (ni.iter().sum::<f64>() / ni.len() as f64).to_string(), format!("n = {}", ni.len())]);
            }
            rows.push(vec!["Analyses".into(), e.spot_ids.join("; ")]);
        }
        rows.push(vec![]);
    }
    rows
}

/// The whole workbook as bytes (works in the browser too).
pub fn workbook(doc: &Doc, r: &Results) -> Result<Vec<u8>, XlsxError> {
    let mut wb = Workbook::new();
    wb.set_properties(&DocProperties::new().set_author("kishan tiwari"));
    if !doc.spots.is_empty() {
        sheet(&mut wb, "Raw data", &raw(doc))?;
    }
    sheet(&mut wb, "Final", &finals(doc))?;
    // Structural formula of every included mineral analysis on its ideal oxygen basis (all Fe as Fe2+).
    let mut rows: Rows = vec![["Spot", "Phase", "Oxygens", "Si", "Ti", "Al", "Cr", "Fe", "Mn", "Mg", "Ca", "Na", "K", "P", "Cation sum", "Ideal cations", "End-members"]
        .map(String::from)
        .to_vec()];
    for s in doc.spots.iter().filter(|s| s.include) {
        let c = s.spot.comp();
        let Some((ox, ideal)) = formula::ideal(&s.phase) else { continue };
        let Some((cat, sum)) = formula::apfu(&c, ox) else { continue };
        let mut r = vec![s.spot.id(), s.phase.clone(), ox.to_string()];
        r.extend(cat.iter().map(|v| format!("{v:.4}")));
        r.extend([format!("{sum:.4}"), ideal.to_string(), formula::summary(&s.phase, &c)]);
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
    let included = doc.spots.iter().filter(|s| s.include).count();
    let manifest: Rows = [
        ("Author", "Kishan Tiwari".to_string()),
        ("E-mail", "kishantiwari@iitkgp.ac.in".to_string()),
        ("Software", doc.project.software.clone()),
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
