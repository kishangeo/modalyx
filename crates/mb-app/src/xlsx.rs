//! Excel export: raw analyses, phase statistics and the report sections, one sheet each.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use crate::Doc;
use mb_core::comp::{self, Comp, NAMES};
use mb_core::project::{self, Results};
use mb_core::{formula, mineral, qc};
use rust_xlsxwriter::{Format, FormatAlign, FormatBorder, Formula, Workbook, Worksheet, XlsxError};

/// Project oxide order of the lab workbooks.
const ORDER: [&str; 11] = ["SiO2", "TiO2", "Cr2O3", "Al2O3", "FeO", "MnO", "NiO", "MgO", "CaO", "Na2O", "K2O"];
/// `Comp` components in the same order (NiO sits in Other).
const CORDER: [usize; 14] = [0, 1, 3, 2, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13];

type Rows = Vec<Vec<String>>;

/// The one font of the workbook; every cell format starts from it.
fn base() -> Format {
    Format::new().set_font_name("Arial").set_font_size(10)
}

/// Column headings between two rules, as in a printed table.
fn heading() -> Format {
    base().set_bold().set_text_wrap().set_align(FormatAlign::VerticalCenter).set_border_top(FormatBorder::Thin).set_border_bottom(FormatBorder::Thin)
}

/// Text with formulas set properly (SiO2 with its subscript), in the format `f`.
fn text(ws: &mut Worksheet, r: u32, c: u16, s: &str, f: &Format) -> Result<(), XlsxError> {
    use crate::theme::Script;
    let parts = crate::theme::pieces(s);
    if parts.len() < 2 || s.len() > 400 {
        ws.write_string_with_format(r, c, s, f)?;
        return Ok(());
    }
    let rich: Vec<(Format, &str)> = parts.iter().map(|(t, k)| {
        let f = match k {
            Script::Normal => f.clone(),
            Script::Sub => f.clone().set_font_script(rust_xlsxwriter::FormatScript::Subscript),
            Script::Sup => f.clone().set_font_script(rust_xlsxwriter::FormatScript::Superscript),
        };
        (f, t.as_str())
    }).collect();
    let rich: Vec<(&Format, &str)> = rich.iter().map(|(f, t)| (f, *t)).collect();
    ws.write_rich_string_with_format(r, c, &rich, f)?;
    Ok(())
}

/// Number format of a column: whole numbers stay whole, the others share one number of decimals (at most `cap`).
fn decimals<'a>(cells: impl Iterator<Item = &'a String>, cap: usize) -> usize {
    cells.filter(|c| c.parse::<f64>().is_ok_and(f64::is_finite)).filter_map(|c| c.split_once('.')).map(|(_, d)| d.len()).max().unwrap_or(0).min(cap)
}

/// Page setup shared by every sheet: landscape, as wide as one page, sheet name and page number in the footer.
fn page(ws: &mut Worksheet) {
    ws.set_screen_gridlines(false).set_landscape().set_print_fit_to_pages(1, 0).set_paper_size(9).set_footer("&L&9&A&R&9&P / &N");
}

/// A table or a report section as one sheet: headings between rules, numbers aligned on one number of decimals
/// per column (at most `cap`; the cell keeps the full value), columns as wide as their content, the heading row fixed.
fn sheet(wb: &mut Workbook, name: &str, rows: &Rows, cap: usize) -> Result<(), XlsxError> {
    let ws = wb.add_worksheet();
    ws.set_name(name)?;
    page(ws);
    // Names stay names: "0045" and "5E3" would lose their form as numbers.
    let number = |s: &String| s.parse::<f64>().ok().filter(|v| v.is_finite() && !s.contains(['E', '+']) && !s.trim_start_matches('-').strip_prefix('0').is_some_and(|t| t.starts_with(|c: char| c.is_ascii_digit())));
    // Header rows: several cells, all of them text.
    let header = |row: &Vec<String>| (row.len() > 2 || (row.len() == 2 && row[0].ends_with("%)"))) && row.iter().all(|x| x.parse::<f64>().is_err()) && row[0] != "Note";
    let one_table = rows.first().is_some_and(header) && !rows[1..].iter().any(header);
    let cols = rows.iter().map(Vec::len).max().unwrap_or(0);
    // Columns of names: a sample called 1.10 or 12e3 stays as it is written.
    let names: Vec<bool> = (0..cols).map(|c| one_table && rows[0].get(c).is_some_and(|h| matches!(h.as_str(), "Spot" | "Sample" | "Sample_ID" | "Group" | "Run" | "File" | "Phase" | "Population" | "Standard" | "Image" | "Comment"))).collect();
    let number = |c: usize, s: &String| number(s).filter(|_| !names[c] || !s.contains(['.', 'e']));
    // A table too wide to read on one sheet of paper prints over several, each with the first column.
    if one_table && cols > 26 {
        ws.set_print_fit_to_pages(cols.div_ceil(16) as u16, 0).set_repeat_columns(0, 0)?;
    }
    let places: Vec<usize> = (0..cols).map(|c| if names[c] { 0 } else { decimals(rows.iter().filter_map(|r| r.get(c)), cap) }).collect();
    let (plain, head, title) = (base().set_indent(1), heading(), base().set_bold().set_font_size(12));
    let (first, top) = (base(), base().set_align(FormatAlign::Top));
    for (r, row) in rows.iter().enumerate() {
        let is_head = header(row);
        let long = row.len() == 2 && row[1].chars().count() > 60;
        for (c, cell) in row.iter().enumerate() {
            let (r, at) = (r as u32, c as u16);
            // One cell holds 32767 characters: the names of thousands of analyses are cut, not the workbook refused.
            let cut = (cell.len() > 32000).then(|| cell.chars().take(32000).collect::<String>() + " ...");
            let cell = cut.as_ref().unwrap_or(cell);
            match number(c, cell) {
                _ if cell.is_empty() && !is_head => continue,
                // A remark or a list is set as a paragraph across the sheet; the project text stays in its cell.
                None if c == 1 && long => {
                    let n = cell.chars().count();
                    if n > 3000 {
                        ws.write_string_with_format(r, at, cell, &base().set_align(FormatAlign::Fill))?;
                    } else {
                        ws.merge_range(r, 1, r, 8, cell, &plain.clone().set_text_wrap().set_align(FormatAlign::Top))?;
                        ws.set_row_height(r, 13.5 * n.div_ceil(90) as f64)?;
                    }
                    continue;
                }
                Some(v) if cell.contains('e') => ws.write_number_with_format(r, at, v, &base().set_num_format("0.00E+00"))?,
                Some(v) if !cell.contains('.') && (!one_table || places[c] == 0) => ws.write_number_with_format(r, at, v, &base().set_num_format("0"))?,
                Some(v) => ws.write_number_with_format(r, at, v, &base().set_num_format(if places[c] == 0 { "0".to_string() } else { format!("0.{}", "0".repeat(places[c])) }))?,
                // Headings of number columns stand over their numbers, at the right.
                None if is_head => {
                    let over = rows[r as usize + 1..].iter().find_map(|q| q.get(c).filter(|x| !x.is_empty())).is_some_and(|x| number(c, x).is_some());
                    text(ws, r, at, cell, &if over { head.clone().set_align(FormatAlign::Right) } else if c > 0 { head.clone().set_indent(1) } else { head.clone() })?;
                    continue;
                }
                None if row.len() == 1 => {
                    text(ws, r, at, cell, &title)?;
                    continue;
                }
                None => {
                    text(ws, r, at, cell, if c > 0 { &plain } else if long { &top } else { &first })?;
                    continue;
                }
            };
        }
    }
    for c in 0..cols {
        // A heading wraps, so it counts by its longest word; a long remark runs on into the empty cells beside it.
        let width = rows.iter().filter_map(|row| {
            let s = row.get(c).filter(|_| row.len() > 1)?;
            Some(match number(c, s) {
                Some(v) => format!("{v:.*}", places[c]).len(),
                None if header(row) => s.split(' ').map(|w| w.chars().count()).max().unwrap_or(0).max(s.chars().count().div_ceil(3)),
                None => s.chars().count(),
            })
        }).filter(|n| *n <= 70).max().unwrap_or(0);
        ws.set_column_width(c as u16, (width as f64 + 2.5).clamp(8.0, 64.0))?;
    }
    if one_table {
        ws.set_freeze_panes(1, 1)?;
        ws.set_repeat_rows(0, 0)?;
        ws.autofilter(0, 0, rows.len() as u32 - 1, cols as u16 - 1)?;
    }
    Ok(())
}

/// The two tables a paper needs, ready to copy: phase compositions (mean and 1 SD side by side, with Mg# and the
/// mineral name) and the result of the fit.
fn printed(wb: &mut Workbook, doc: &Doc, r: &Results) -> Result<(), XlsxError> {
    let p = &doc.project;
    let ws = wb.add_worksheet();
    ws.set_name("Tables")?;
    page(ws);
    let (head, two) = (heading().set_align(FormatAlign::Center), base().set_num_format("0.00"));
    let close = |f: Format| f.set_border_bottom(FormatBorder::Thin);
    let title = base().set_bold().set_font_size(12);
    let note = base().set_font_size(9).set_italic();
    text(ws, 0, 0, "Compositions of the phases (wt.%)", &title)?;
    ws.merge_range(1, 0, 2, 0, "Component", &heading())?;
    let last = comp::N;
    let shown: Vec<usize> = (0..last).filter(|&i| p.phases.iter().any(|e| e.phase.comp[i] > 0.0)).collect();
    let end = 3 + shown.len() as u32;
    let labels = shown.iter().map(|&i| NAMES[i]).chain(["Total", "Mg#", "Mineral"]);
    for (k, n) in labels.enumerate() {
        text(ws, 3 + k as u32, 0, n, &if k == shown.len() + 2 { close(base().set_align(FormatAlign::VerticalCenter)) } else { base() })?;
    }
    for (j, e) in p.phases.iter().enumerate() {
        let c = 1 + 2 * j as u16;
        let n = if e.spots.is_empty() { "entered".to_string() } else { format!("n = {}{}", e.spots.len(), if e.any_edited() { "; edited by hand" } else { "" }) };
        ws.merge_range(1, c, 1, c + 1, &format!("{} ({n})", e.phase.name), &head)?;
        text(ws, 2, c, "Mean", &heading().set_align(FormatAlign::Right))?;
        text(ws, 2, c + 1, "1 SD", &heading().set_align(FormatAlign::Right))?;
        for (k, &i) in shown.iter().enumerate() {
            ws.write_number_with_format(3 + k as u32, c, e.phase.comp[i], &two)?;
            if let Some(sd) = e.sd_of(i) {
                ws.write_number_with_format(3 + k as u32, c + 1, sd, &two)?;
            }
        }
        ws.write_number_with_format(end, c, comp::total(&e.phase.comp), &two)?;
        if let Some(m) = formula::mg_number(&e.phase.comp) {
            ws.write_number_with_format(end + 1, c, m, &base().set_num_format("0.0"))?;
        }
        let name = mineral::name(&e.choice, &e.phase.comp).unwrap_or_else(|| "\u{2013}".into());
        ws.merge_range(end + 2, c, end + 2, c + 1, &name, &close(base().set_text_wrap().set_align(FormatAlign::Center).set_align(FormatAlign::VerticalCenter)))?;
        // The first two also hold the mass balance below, with its intervals.
        let w = if j == 0 { 20 } else { 13 };
        ws.set_column_width(c, w)?;
        ws.set_column_width(c + 1, w)?;
    }
    ws.set_row_height(end + 2, 28)?;
    ws.set_column_width(0, 30)?;
    text(ws, end + 3, 0, "FeOT: all Fe as FeO. Mg# = 100 Mg/(Mg + Fe) in mol, with all Fe. SD: sample standard deviation of the n analyses, or the value entered for a phase typed in by hand.", &note)?;
    let rows = crate::copy::summary(p, r);
    let top = end + 6;
    if !rows.is_empty() {
        text(ws, top - 1, 0, "Mass balance", &title)?;
        for (k, row) in rows.iter().enumerate() {
            for (c, cell) in row.iter().enumerate() {
                let (r, c) = (top + k as u32, c as u16);
                let f = if k == 0 { heading() } else if k + 1 == rows.len() { close(base()) } else { base() };
                match cell.parse::<f64>() {
                    Ok(v) => drop(ws.write_number_with_format(r, c, v, &f.set_num_format(if cell.split_once('.').is_some_and(|d| d.1.len() == 3) { "0.000" } else { "0.0" }))?),
                    Err(_) => text(ws, r, c, cell, &if c > 0 && k + 1 < rows.len() { f.set_align(FormatAlign::Right) } else { f })?,
                }
            }
        }
    }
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
        ["Spot", "Sample", "Group", "No", "Phase", "Mineral", "Formula check", "Population", "Included", "Reason", "Total rule", "Beam (\u{b5}m)"].map(String::from).to_vec();
    head.extend(cols.iter().map(|c| format!("{c} (wt.%)")));
    head.extend(["Total (wt.%)".to_string(), "Comment".to_string()]);
    let mut rows = vec![head];
    for s in &doc.spots {
        let sp = &s.spot;
        let mut r = vec![
            sp.id(),
            sp.sample.clone(),
            sp.group.clone(),
            sp.no.to_string(),
            s.phase.clone(),
            mineral::name(&s.phase, &sp.comp()).unwrap_or_default(),
            sp.unread_note().into_iter().chain(mineral::warning(&s.phase, &sp.comp())).collect::<Vec<_>>().join("; "),
            s.population.clone(),
            if s.include { "yes" } else { "no" }.to_string(),
            s.reason.clone(),
            qc::total_flag(&s.phase, sp.total).label().to_string(),
            sp.beam_um.map_or(String::new(), |b| b.to_string()),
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
        let mut l: Vec<String> = std::iter::once(label.to_string()).chain(CORDER.iter().map(|&i| format!("{:.4}", c[i]))).collect();
        if total {
            l.push(format!("{:.4}", comp::total(c)));
        }
        l
    };
    let mut rows: Rows = vec![];
    for e in &doc.project.phases {
        let what = mineral::name(&e.choice, &e.phase.comp).unwrap_or_else(|| formula::summary(&e.choice, &e.phase.comp));
        let kind = if e.phase.name == e.choice { String::new() } else { format!(" [{}]", e.choice) };
        rows.push(vec![format!("{}{kind}: n = {}{}{}{what}", e.phase.name, e.spots.len(), if e.any_edited() { " (edited by hand: SD, min and max are those of the analyses)" } else { "" }, if what.is_empty() { "" } else { ", " })]);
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
    let (bold, plain, two, four) = (heading(), base(), base().set_num_format("0.00"), base().set_num_format("0.0000"));
    let (right, mid) = (heading().set_align(FormatAlign::Right), heading().set_align(FormatAlign::Center));
    let ws = wb.add_worksheet();
    ws.set_name("Audit")?;
    page(ws);
    let np = f.names.len() as u16;
    // A1 notation: columns B.. hold the phases, then target, calculated, residual, fitted.
    let col = |c: u16| -> String {
        let (hi, lo) = (c / 26, (b'A' + (c % 26) as u8) as char);
        if hi == 0 { lo.to_string() } else { format!("{}{lo}", (b'A' + hi as u8 - 1) as char) }
    };
    let (first, last, target, calc) = (col(1), col(np), col(np + 1), col(np + 2));
    let live = |text: String, value: f64| Formula::new(text).set_result(value.to_string());
    ws.write_string_with_format(0, 0, format!("{}: {} basis. Live formulas: edit a yield or a composition and the rest follows.", f.mode.label(), if f.dry_basis { "dry" } else { "wet" }), &base().set_bold())?;
    ws.write_string_with_format(1, 0, "Component", &bold)?;
    for (j, n) in f.names.iter().enumerate() {
        ws.write_string_with_format(1, j as u16 + 1, n, &right)?;
        ws.write_number_with_format(2, j as u16 + 1, f.y[j], &four)?;
    }
    for (k, h) in ["Target (loaded)", "Calculated", "Calculated - target", "Fitted"].iter().enumerate() {
        ws.write_string_with_format(1, np + 1 + k as u16, *h, if k == 3 { &mid } else { &right })?;
    }
    ws.write_string_with_format(2, 0, "Yield y (g per g initial)", &plain)?;
    ws.write_formula_with_format(2, np + 1, live(format!("=SUM({first}3:{last}3)"), f.y.iter().sum()), &four)?;
    ws.write_string_with_format(2, np + 2, "sum of yields", &plain)?;
    let n = NAMES.len();
    for i in 0..n {
        let (r, row) = (3 + i as u32, 4 + i);
        text(ws, r, 0, NAMES[i], &plain)?;
        for j in 0..f.names.len() {
            ws.write_number_with_format(r, j as u16 + 1, f.comps[j][i], &two)?;
        }
        ws.write_number_with_format(r, np + 1, f.bulk[i], &two)?;
        // The cached value is the same sum the formula makes.
        let sum: f64 = (0..f.names.len()).map(|j| f.y[j] * f.comps[j][i]).sum();
        ws.write_formula_with_format(r, np + 2, live(format!("=SUMPRODUCT(${first}$3:${last}$3,{first}{row}:{last}{row})"), sum), &two)?;
        ws.write_formula_with_format(r, np + 3, live(format!("={calc}{row}-{target}{row}"), sum - f.bulk[i]), &two)?;
        ws.write_string_with_format(r, np + 4, if f.fitted[i] { "yes" } else { "no" }, &base().set_align(FormatAlign::Center))?;
    }
    let rule = heading().set_num_format("0.00");
    let (r, row) = (3 + n as u32, 4 + n);
    ws.write_string_with_format(r, 0, "Total", &bold)?;
    for c in 1..=np + 2 {
        let total: f64 = match c {
            c if c <= np => comp::total(&f.comps[c as usize - 1]),
            c if c == np + 1 => comp::total(&f.bulk),
            _ => (0..f.names.len()).map(|j| f.y[j] * comp::total(&f.comps[j])).sum(),
        };
        ws.write_formula_with_format(r, c, live(format!("=SUM({0}4:{0}{1})", col(c), row - 1), total), &rule)?;
    }
    let fe = 4 + comp::FE;
    let d = f.bulk[comp::FE] - (0..f.names.len()).map(|j| f.y[j] * f.comps[j][comp::FE]).sum::<f64>();
    let pct = if f.bulk[comp::FE] != 0.0 { 100.0 * d / f.bulk[comp::FE] } else { 0.0 };
    for (k, (label, formula, value)) in [
        ("Fe deficit D (g FeO eq. per 100 g initial)", format!("={target}{fe}-{calc}{fe}"), d),
        ("Fe deficit (% of initial Fe)", format!("=IF({target}{fe}=0,0,100*({target}{fe}-{calc}{fe})/{target}{fe})"), pct),
        ("Fe deficit (g Fe per 100 g initial)", format!("=({target}{fe}-{calc}{fe})*55.845/71.844"), d * 55.845 / 71.844),
    ]
    .into_iter()
    .enumerate()
    {
        ws.write_string_with_format(r + 2 + k as u32, 0, label, &plain)?;
        ws.write_formula_with_format(r + 2 + k as u32, 1, live(formula, value), &two)?;
    }
    ws.set_column_width(0, 42)?;
    for c in 1..=np + 4 {
        ws.set_column_width(c, 13)?;
    }
    ws.set_freeze_panes(2, 1)?;
    Ok(())
}

/// A workbook of ready tables, one sheet each (the run series).
pub fn tables(list: &[(&str, Rows)]) -> Result<Vec<u8>, XlsxError> {
    let mut wb = Workbook::new();
    for (name, rows) in list {
        sheet(&mut wb, name, rows, 4)?;
    }
    wb.save_to_buffer()
}

/// The whole workbook as bytes (works in the browser too).
pub fn workbook(doc: &Doc, r: &Results) -> Result<Vec<u8>, XlsxError> {
    let mut wb = Workbook::new();
    if !doc.project.phases.is_empty() {
        printed(&mut wb, doc, r)?;
    }
    if !doc.spots.is_empty() {
        sheet(&mut wb, "Raw data", &raw(doc), 3)?;
    }
    let means = finals(doc);
    if !means.is_empty() {
        sheet(&mut wb, "Final", &means, 2)?;
    }
    if !crate::standards::names(doc).is_empty() {
        sheet(&mut wb, "Standards", &crate::standards::table(doc), 3)?;
    }
    // Structural formula of every included mineral analysis on its ideal oxygen basis (all Fe as Fe2+).
    let mut rows: Rows = vec![["Spot", "Phase", "Oxygens", "Si", "Ti", "Al", "Cr", "Fe", "Mn", "Mg", "Ca", "Na", "K", "P", "Cation sum", "Ideal cations", "Fe3+/total Fe (Droop 1987)", "End-members", "Mineral", "Formula check"]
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
        r.extend([format!("{sum:.4}"), ideal.to_string(), formula::droop(&s.phase, &c).map_or(String::new(), |f| format!("{f:.3}")), formula::summary(&s.phase, &c), mineral::species(&s.phase, &c).unwrap_or_default().to_string(), mineral::warning(&s.phase, &c).unwrap_or_default()]);
        rows.push(r);
    }
    if rows.len() > 1 {
        sheet(&mut wb, "Mineral formulae", &rows, 3)?;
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
                let at = im.place(&s.spot);
                let d = doc.decisions.iter().find(|d| d.spot == s.spot.id() && d.image == im.name);
                rows.push(vec![
                    s.spot.id(),
                    im.name.clone(),
                    if im.mag > 0.0 { im.mag.to_string() } else { "placed by hand".into() },
                    st.label().into(),
                    at.map_or(String::new(), |p| format!("{:.1}", p[0] * im.full[0])),
                    at.map_or(String::new(), |p| format!("{:.1}", p[1] * im.full[1])),
                    d.map_or("", |d| if d.confirmed { "confirmed" } else { "rejected" }).to_string(),
                    d.map_or(String::new(), |d| d.reason.clone()),
                ]);
            }
        }
        sheet(&mut wb, "Images", &rows, 1)?;
    }
    // Report sections become sheets named after the lab workbook tabs.
    let mut name = "Inputs".to_string();
    let mut rows: Rows = vec![];
    for row in crate::spots::report_rows(doc, r) {
        let next = match row.first().map(String::as_str) {
            Some(h) if row.len() == 1 && h.starts_with("Fit: ") => Some(h[5..].replace("Closed, Fe included", "Closed_Fe")),
            Some(h) if row.len() == 1 && h.starts_with("Fe restoration") => Some("Fe_restore".into()),
            Some(h) if row.len() == 1 && h.starts_with("Monte Carlo") => Some("Monte_Carlo".into()),
            Some(h) if row.len() == 1 && h.starts_with("CIPW norm") => Some("CIPW".into()),
            _ => None,
        };
        if let Some(n) = next {
            sheet(&mut wb, &name, &rows, 4)?;
            name = n;
            rows.clear();
        }
        rows.push(row);
    }
    sheet(&mut wb, &name, &rows, 4)?;
    if let Some(f) = r.fits.iter().find(|(m, _)| *m == doc.project.source).and_then(|(_, f)| f.as_ref().ok()) {
        audit(&mut wb, f)?;
    }
    let included = doc.spots.iter().filter(|s| s.include).count();
    let manifest: Rows = [
        ("Software", project::CITE.to_string()),
        ("Application version", env!("CARGO_PKG_VERSION").to_string()),
        ("Run ID", doc.project.meta.run_id.clone()),
        ("Fit feeding restoration", doc.project.source.label().to_string()),
        ("Monte Carlo seed", doc.project.seed.to_string()),
        ("Monte Carlo draws", doc.project.draws.to_string()),
        ("Analyses imported", doc.spots.len().to_string()),
        ("Analyses included", included.to_string()),
        ("Phases", doc.project.phases.len().to_string()),
        ("Tables", "phase compositions and mass balance, laid out for a paper".into()),
        ("Raw data", "every analysis as reported, with its phase, mineral and formula check".into()),
        ("Final", "mean, SD, minimum and maximum of each phase".into()),
        ("Mineral formulae", "cations per formula unit, all Fe as Fe2+".into()),
        ("Images", "where each analysis falls on each image".into()),
        ("Audit", "the fit with live formulas".into()),
        // ponytail: one cell holds 32767 characters; a longer project is cut, save the .json for the full record
        ("Project (JSON)", serde_json::to_string(&doc.project).unwrap_or_default().chars().take(32000).collect()),
    ]
    .into_iter()
    .map(|(k, v)| vec![k.to_string(), v])
    .collect();
    sheet(&mut wb, "Manifest", &manifest, 4)?;
    wb.save_to_buffer()
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    #[test]
    fn names_keep_their_form_and_a_long_list_is_cut() {
        use calamine::{Data, Reader};
        let row = |a: &str, b: &str, c: &str| vec![a.to_string(), b.to_string(), c.to_string()];
        let rows = vec![row("Sample", "Reason", "SiO2 (wt.%)"), row("1.10", &"R1/1; ".repeat(9000), "50.10"), row("12e3", "", "49"), row("19", "", "1.5e-7")];
        let bytes = super::tables(&[("T", rows)]).expect("a workbook in spite of the long cell");
        let mut wb = calamine::open_workbook_auto_from_rs(std::io::Cursor::new(bytes)).unwrap();
        let t = wb.worksheet_range("T").unwrap();
        let at = |r, c| t.get_value((r, c)).cloned().unwrap();
        assert_eq!((at(1, 0), at(2, 0), at(3, 0)), (Data::String("1.10".into()), Data::String("12e3".into()), Data::Float(19.0)));
        assert_eq!((at(1, 2), at(3, 2)), (Data::Float(50.1), Data::Float(1.5e-7)));
        assert!(at(1, 1).to_string().ends_with(" ..."));
    }
}
