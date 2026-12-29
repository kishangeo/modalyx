//! Charts of the Mass balance page: oxide residuals, and the Monte Carlo draws.
//! Every chart can be saved as a vector drawing (SVG) or a 600-dpi picture, both drawn from
//! the numbers and not from the screen; those with many points also as a table.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use crate::svg::{self, Kind, Series};
use crate::theme;
use eframe::egui::{self, RichText};
use egui_plot::{Bar, BarChart, Plot, Points, VLine};
use mb_core::balance::Fit;
use mb_core::comp::{NAMES, NDRY};
use mb_core::mc::McOut;

/// What a chart asks the application to save.
pub enum Export {
    /// A text file (SVG drawing or CSV table): file name and content.
    Data(String, String),
    /// A PNG picture drawn from this SVG: file name, drawing, pixels per drawing unit, printed width in mm
    /// (None: 96 drawing units per inch).
    Png(String, String, f32, Option<f64>),
}

/// The "save" buttons under a chart. `drawing` builds its SVG and `data` its CSV when asked for; files are named after `stem`.
pub fn export_buttons(ui: &mut egui::Ui, stem: &str, drawing: &dyn Fn() -> String, data: Option<&dyn Fn() -> String>, out: &mut Option<Export>) {
    ui.horizontal_wrapped(|ui| {
        if crate::theme::link(ui, "Save SVG").on_hover_text("Vector drawing on white at the width of a journal column (90 mm; two panels 180 mm). It is drawn from the plotted values: window size, theme and scrolling do not matter.").clicked() {
            *out = Some(Export::Data(format!("{stem}.svg"), drawing()));
        }
        if crate::theme::link(ui, "Save PNG (600 dpi)").on_hover_text("The same drawing as a picture at 600 dots per inch, the usual minimum of journals for line drawings.").clicked() {
            *out = Some(Export::Png(format!("{stem}.png"), drawing(), svg::DPI600, None));
        }
        if let Some(build) = data {
            if crate::theme::link(ui, "Save chart data").on_hover_text("CSV table of the plotted values, for your own plotting program.").clicked() {
                *out = Some(Export::Data(format!("{stem}.csv"), build()));
            }
        }
    });
}

/// Mg# with only the Fe2+ of total Fe: `fe3` is Fe3+/total Fe.
fn mg2(c: &mb_core::comp::Comp, fe3: f64) -> Option<f64> {
    let mut c = *c;
    c[mb_core::comp::FE] *= 1.0 - fe3;
    mb_core::formula::mg_number(&c)
}

/// Mg# of olivine in Fe-Mg equilibrium with a melt of Mg# `melt` (both in %): K_D = (Fe/Mg)ol / (Fe/Mg)melt.
fn mg_ol(melt: f64, kd: f64) -> f64 {
    100.0 / (1.0 + kd * (100.0 / melt - 1.0))
}

/// Mean and sample SD of two values or more.
fn spread(v: &[f64]) -> Option<f64> {
    let n = v.len() as f64;
    let mean = v.iter().sum::<f64>() / n;
    (v.len() > 1).then(|| (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0)).sqrt())
}

/// Rhodes diagram: Mg# of olivine against Mg# of the melt (Fe2+ of the melt from Fe3+/total Fe of Fit
/// settings), with the equilibrium curves of the olivine K_D and its range. Phase means are large points,
/// their analyses small ones at the melt mean. The same for orthopyroxene and clinopyroxene, each with its own
/// K_D; nothing without a melt.
pub fn rhodes(ui: &mut egui::Ui, p: &mb_core::project::Project, out: &mut Option<Export>) {
    let Some(melt) = p.melt.and_then(|m| p.phases.get(m)) else { return };
    let Some(x) = mg2(&melt.phase.comp, p.cipw_fe3) else { return };
    for (mineral, id) in [("Olivine", "rhodes_diagram"), ("Orthopyroxene", "rhodes_opx"), ("Clinopyroxene", "rhodes_cpx")] {
        let min: Vec<_> = p.phases.iter().filter(|e| e.choice == mineral).collect();
        let Some((_, mid, half, source)) = mb_core::qc::kd_check(mineral, 0.3) else { continue };
        if min.is_empty() {
            continue;
        }
        let low = mineral.to_lowercase();
        let c = theme::pal(ui);
        ui.add_space(14.0);
        theme::section(ui, &if mineral == "Olivine" { "Olivine\u{2013}melt equilibrium (Rhodes diagram)".to_string() } else { format!("{mineral}\u{2013}melt equilibrium") });
        ui.label(theme::sci(ui, &format!(
            "Mg# of {low} (all Fe) against Mg# of the melt {} (Fe2+ only, melt Fe3+/total Fe = {} from Fit settings). The curves are K_D(Fe2+\u{2013}Mg) = {mid:.2} \u{b1} {half:.2} ({source}); points below them have {low} too rich in Fe for the melt, as when Fe was lost from the melt after the crystals grew; points above them have {low} too magnesian for it, as in relict cores.",
            melt.phase.name, p.cipw_fe3
        )));
        let (lo, hi) = ((x - 15.0).max(1.0), (x + 15.0).min(99.0));
        let curve = |kd: f64| -> Vec<[f64; 2]> { (0..=40).map(|k| lo + (hi - lo) * k as f64 / 40.0).map(|m| [m, mg_ol(m, kd)]).collect() };
        let means: Vec<(String, [f64; 2])> = min.iter().filter_map(|e| Some((e.phase.name.clone(), [x, mb_core::formula::mg_number(&e.phase.comp)?]))).collect();
        // Each analysis with its name, for the hover.
        let spots: Vec<(String, [f64; 2])> = min.iter().flat_map(|e| e.spots.iter().enumerate().filter_map(|(k, s)| Some((e.spot_ids.get(k).cloned().unwrap_or_default(), [x, mb_core::formula::mg_number(s)?])))).collect();
        theme::ink(ui, |ui| plot(id, 260.0).x_grid_spacer(egui_plot::uniform_grid_spacer(nice_steps)).x_axis_formatter(nice_tick).y_grid_spacer(egui_plot::uniform_grid_spacer(nice_steps)).y_axis_formatter(nice_tick).show_x(true).x_axis_label("Mg# melt").y_axis_label(format!("Mg# {low}")).label_formatter(|name, v| if name.is_empty() { format!("Mg# melt {:.1}, mineral {:.1}", v.x, v.y) } else { format!("{name}: Mg# {:.1}", v.y) }).show(ui, |pu| {
            pu.line(egui_plot::Line::new(curve(mid)).color(c.good).width(1.5_f32).name(format!("K_D {mid:.2}")));
            for kd in [mid - half, mid + half] {
                pu.line(egui_plot::Line::new(curve(kd)).color(c.good).width(1.0_f32).style(egui_plot::LineStyle::dashed_loose()));
            }
            for (name, pt) in &spots {
                pu.points(Points::new(vec![*pt]).radius(2.5_f32).color(c.teal.gamma_multiply(0.6)).name(name));
            }
            for (name, pt) in &means {
                pu.points(Points::new(vec![*pt]).radius(6.0_f32).color(c.iron).name(format!("{name} (mean)")));
            }
        }));
        // 1 SD of the analyses: of the melt across, of each mineral up.
        let melt_sd = spread(&melt.spots.iter().filter_map(|s| mg2(s, p.cipw_fe3)).collect::<Vec<_>>());
        let sds: Vec<Option<f64>> = min.iter().map(|e| spread(&e.spots.iter().filter_map(mb_core::formula::mg_number).collect::<Vec<_>>())).collect();
        let drawing = || {
            let line = [70, 70, 70];
            let mut series = vec![Series { name: format!("K_D {mid:.2}"), color: line, kind: Kind::Line(1.3, false), pts: curve(mid) }];
            for (kd, name) in [(mid - half, format!("\u{b1}{half:.2}")), (mid + half, String::new())] {
                series.push(Series { name, color: line, kind: Kind::Line(0.9, true), pts: curve(kd) });
            }
            series.push(Series { name: "analyses".into(), color: svg::PALETTE[5], kind: Kind::Points(2.4), pts: spots.iter().map(|s| s.1).collect() });
            series.push(Series { name: "mean \u{b1} 1 SD".into(), color: svg::PALETTE[1], kind: Kind::Points(4.6), pts: means.iter().map(|m| m.1).collect() });
            // The frame holds the points and the curves within 10 units of the melt's Mg#, with a little room.
            let ys: Vec<f64> = spots.iter().chain(&means).map(|s| s.1[1]).chain([mg_ol((x - 10.0).max(lo), mid), mg_ol((x + 10.0).min(hi), mid)]).collect();
            let (yl, yh) = ys.iter().fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
            svg::chart(&[svg::Chart {
                title: format!("Fe-Mg exchange between {low} and melt. K_D(Fe2+-Mg) = {mid:.2} \u{b1} {half:.2} ({source}); melt Fe3+/total Fe = {}", p.cipw_fe3),
                x: "Mg# of melt".into(),
                y: format!("Mg# of {low}"),
                series,
                range: Some([lo, hi, yl - 1.5, (yh + 1.5).min(100.0)]),
                bars: means.iter().zip(&sds).filter_map(|(m, sd)| sd.map(|s| (m.1[0], m.1[1] - s, m.1[1] + s, 1.0))).collect(),
                hbars: means.iter().filter_map(|m| melt_sd.map(|s| (m.1[1], x - s, x + s, 1.0))).collect(),
                labels: means.iter().map(|m| (m.1[0], m.1[1], m.0.clone())).collect(),
                ..Default::default()
            }])
        };
        let data = || {
            let mut rows = vec![["phase", "analysis", "Mg# of melt", "Mg# of mineral", "1 SD of melt", "1 SD of mineral"].map(String::from).to_vec()];
            let opt = |v: Option<f64>| v.map_or(String::new(), |v| format!("{v:.3}"));
            for (m, sd) in means.iter().zip(&sds) {
                rows.push(vec![m.0.clone(), "mean".into(), format!("{x:.3}"), format!("{:.3}", m.1[1]), opt(melt_sd), opt(*sd)]);
            }
            for e in &min {
                for (k, s) in e.spots.iter().enumerate() {
                    rows.push(vec![e.phase.name.clone(), e.spot_ids.get(k).cloned().unwrap_or_default(), format!("{x:.3}"), opt(mb_core::formula::mg_number(s)), String::new(), String::new()]);
                }
            }
            for kd in [mid, mid - half, mid + half] {
                rows.extend(curve(kd).iter().map(|q| vec![format!("equilibrium, K_D = {kd:.3}"), String::new(), format!("{:.3}", q[0]), format!("{:.3}", q[1]), String::new(), String::new()]));
            }
            mb_core::project::csv(rows)
        };
        export_buttons(ui, id, &drawing, Some(&data), out);
    }
}

/// Grid steps of 1, 2 or 5 times a power of ten, about six across the axis. The default steps are
/// powers of ten only, which leaves a narrow range with a single labelled tick. The third step repeats the
/// second: a larger one would draw every tenth line darker, a mark that means nothing.
pub(crate) fn nice_steps(input: egui_plot::GridInput) -> [f64; 3] {
    let raw = ((input.bounds.1 - input.bounds.0) / 6.0).max(1e-12);
    let p = 10f64.powf(raw.log10().floor());
    let s = p * match raw / p {
        m if m < 1.5 => 1.0,
        m if m < 3.0 => 2.0,
        m if m < 7.5 => 5.0,
        _ => 10.0,
    };
    [s, s, s / 5.0]
}

/// Screen distance at which a grid line has full strength: far, so the lines stay lighter than the data.
pub(crate) const GRID: std::ops::RangeInclusive<f32> = 8.0..=900.0;

/// Tick labels with the decimals of the labelled step, so an axis reads 19.8, 20.0 and not 19.8, 20.
pub(crate) fn nice_tick(mark: egui_plot::GridMark, range: &std::ops::RangeInclusive<f64>) -> String {
    let s = nice_steps(egui_plot::GridInput { bounds: (*range.start(), *range.end()), base_step_size: 0.0 })[1];
    // The fine lines between carry no number.
    if mark.step_size < 0.9 * s {
        return String::new();
    }
    format!("{:.*}", (-(s.log10() + 1e-9).floor()).max(0.0) as usize, mark.value)
}

/// True when a label standing to the upper right of a point meets no label drawn before it; its place is then taken.
pub(crate) fn fits(taken: &mut Vec<egui::Rect>, at: egui::Pos2, text: &str) -> bool {
    let r = egui::Rect::from_min_size(at - egui::vec2(0.0, 15.0), egui::vec2(6.6 * text.chars().count() as f32 + 6.0, 14.0));
    let free = !taken.iter().any(|t| t.intersects(r));
    if free {
        taken.push(r);
    }
    free
}

/// The x axis of every chart. The library leaves out numbers whose steps are closer than 60 points, which empties
/// the axis of a chart in a narrow column; numbers that would touch are still left out.
pub(crate) fn x_axes() -> Vec<egui_plot::AxisHints<'static>> {
    vec![egui_plot::AxisHints::new_x().label_spacing(30.0..=31.0)]
}

/// A plot that leaves the mouse wheel to the page.
fn plot(id: &str, height: f32) -> Plot<'_> {
    Plot::new(id).custom_x_axes(x_axes()).height(height).allow_scroll(false).allow_zoom(false).allow_drag(false).allow_boxed_zoom(false).show_x(false).grid_spacing(GRID)
}

/// Calculated minus loaded, per oxide: which oxide carries the misfit. Fe is not fitted, so its bar is the deficit.
/// A click on a bar puts that oxide in `drill`, for the table of phase contributions.
pub fn residuals(ui: &mut egui::Ui, f: &Fit, drill: &mut Option<String>, out: &mut Option<Export>) {
    let c = theme::pal(ui);
    // The dry components, then the minor oxides that have rows of their own.
    let rows: Vec<(&str, f64, bool)> = (0..NDRY)
        // An oxide that nothing holds says nothing here.
        .filter(|&i| f.bulk[i] > 0.0 || f.calc[i].abs() > 1e-9)
        .map(|i| (NAMES[i], f.resid[i], f.fitted[i]))
        .chain(f.extra.iter().map(|e| (e.name.as_str(), e.resid, e.fitted)))
        .filter(|r| r.2 || r.1.abs() > 1e-9)
        .collect();
    let bars: Vec<Bar> =
        rows.iter().enumerate().map(|(k, r)| Bar::new(k as f64, r.1).width(0.6).name(r.0).fill(if r.2 { c.blue } else { c.iron })).collect();
    let names: Vec<String> = rows.iter().map(|r| r.0.to_string()).collect();
    ui.label(theme::sci_job("Calculated minus loaded, wt.%. Purple: fitted oxides. Orange: not fitted (FeOT is the deficit). Click a bar to see what each phase contributes.", 13.0, c.weak, false));
    // The axis keeps room for the names but writes blanks; the names are drawn below with their subscripts.
    let axis: Vec<String> = names.iter().map(|n| " ".repeat(n.len())).collect();
    let resp = theme::ink(ui, |ui| plot("residual chart", 190.0)
        // Labels from 12 pixels apart: a range below 1 wt.% would otherwise show only its zero.
        .custom_y_axes(vec![egui_plot::AxisHints::new_y().label_spacing(egui::Rangef::new(12.0, 18.0))])
        .show_grid([false, true])
        .y_grid_spacer(egui_plot::uniform_grid_spacer(nice_steps))
        .y_axis_formatter(nice_tick)
        .x_axis_formatter(move |mark, _| {
            let k = mark.value.round();
            if (mark.value - k).abs() < 1e-6 && k >= 0.0 { axis.get(k as usize).cloned().unwrap_or_default() } else { String::new() }
        })
        .show(ui, |pu| pu.bar_chart(BarChart::new(bars))));
    let ink = ui.visuals().text_color();
    let size = if theme::narrow(ui) { 8.5 } else { 12.0 }; // asked for here: inside `ui.fonts` it would lock up
    for (k, n) in names.iter().enumerate() {
        let x = resp.transform.position_from_point(&egui_plot::PlotPoint::new(k as f64, 0.0)).x;
        let g = ui.fonts(|f| f.layout_job(theme::sci_job(n, size, ink, false)));
        ui.painter().galley(egui::pos2(x - g.size().x / 2.0, resp.transform.frame().bottom() + 4.0), g, ink);
    }
    if let Some(at) = resp.response.interact_pointer_pos().filter(|_| resp.response.clicked()) {
        let k = resp.transform.value_from_position(at).x.round();
        *drill = names.get(k as usize).filter(|_| k >= 0.0).cloned();
    }
    let drawing = || {
        let bars = |fitted: bool, color| Series {
            name: if fitted { "fitted" } else { "not fitted" }.into(),
            color,
            kind: Kind::Bars(0.6),
            pts: rows.iter().enumerate().filter(|(_, r)| r.2 == fitted).map(|(k, r)| [k as f64, r.1]).collect(),
        };
        svg::chart(&[svg::Chart {
            title: format!("Oxide residuals ({})", f.mode.label()),
            y: "Calculated \u{2212} loaded (wt.%)".into(),
            cats: names.clone(),
            series: vec![bars(true, svg::PALETTE[0]), bars(false, svg::PALETTE[1])].into_iter().filter(|s| !s.pts.is_empty()).collect(),
            ..Default::default()
        }])
    };
    let data = || {
        let head = ["oxide", "loaded (wt.%)", "calculated (wt.%)", "calculated - loaded (wt.%)", "fitted"].map(String::from).to_vec();
        mb_core::project::csv(std::iter::once(head).chain(mb_core::balance::residual_rows(f).into_iter().map(|(n, b, c, r, fit)| vec![n, format!("{b:.4}"), format!("{c:.4}"), format!("{r:.4}"), if fit { "yes" } else { "no" }.into()])))
    };
    export_buttons(ui, "oxide_residuals", &drawing, Some(&data), out);
}

/// What each phase contributes to one of the fourteen components: yield times its content.
pub fn contributions(ui: &mut egui::Ui, f: &Fit, oxide: &str) {
    let Some(i) = NAMES.iter().position(|n| *n == oxide) else {
        ui.label(theme::sci(ui, &format!("{oxide} is a minor-oxide row: its phase values are on the Phases page.")));
        return;
    };
    egui::Grid::new("contributions").striped(true).show(ui, |ui| {
        for h in ["Phase", &format!("{oxide} in the phase (wt.%)"), "Yield", "Contribution (wt.%)", "Share of calculated (%)"] {
            crate::theme::head(ui, h);
        }
        ui.end_row();
        for j in 0..f.names.len() {
            let part = f.y[j] * f.comps[j][i];
            ui.label(&f.names[j]);
            ui.label(format!("{:.3}", f.comps[j][i]));
            ui.label(format!("{:.4}", f.y[j]));
            ui.label(format!("{part:.3}"));
            ui.label(if f.calc[i] != 0.0 { format!("{:.1}", 100.0 * part / f.calc[i]) } else { "-".into() });
            ui.end_row();
        }
        for (label, v) in [("Calculated", f.calc[i]), ("Loaded (target)", f.bulk[i]), ("Calculated - loaded", f.resid[i])] {
            ui.strong(label);
            ui.label("");
            ui.label("");
            ui.label(format!("{v:+.3}"));
            ui.end_row();
        }
    });
}

/// The feasible draws as a table: Fe deficit and the retained mode of every phase.
fn draws_csv(m: &McOut) -> String {
    let mut s = format!("draw,Fe deficit (%),{}\n", m.names.iter().map(|n| format!("\"{} mode (wt.%)\"", n.replace('"', "'"))).collect::<Vec<_>>().join(","));
    for (k, fe) in m.fe_draws.iter().enumerate() {
        let modes: Vec<String> = m.mode_draws.iter().map(|d| d.get(k).map_or(String::new(), |v| format!("{:.6}", 100.0 * v))).collect();
        s += &format!("{},{fe:.6},{}\n", k + 1, modes.join(","));
    }
    s
}

fn histogram(values: &[f64], bins: usize, color: egui::Color32) -> Vec<Bar> {
    let (lo, hi) = values.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
    if !lo.is_finite() {
        return vec![];
    }
    // Draws that all agree are one narrow bar, not an empty chart.
    let widen = if hi - lo <= 1e-9 * hi.abs().max(lo.abs()) { 0.01 * lo.abs().max(1.0) } else { 0.0 };
    let (lo, hi) = (lo - widen, hi + widen);
    let w = (hi - lo) / bins as f64;
    let mut count = vec![0usize; bins];
    for v in values {
        count[(((v - lo) / w) as usize).min(bins - 1)] += 1;
    }
    count.iter().enumerate().map(|(k, n)| Bar::new(lo + (k as f64 + 0.5) * w, *n as f64).width(w).fill(color)).collect()
}

/// Distribution of the Fe deficit over the draws, and any two phase modes against each other.
/// `pair` holds the two phases of the scatter.
pub fn monte_carlo(ui: &mut egui::Ui, m: &McOut, pair: &mut (usize, usize), out: &mut Option<Export>) {
    if m.fe_draws.len() < 10 {
        return;
    }
    let c = theme::pal(ui);
    let np = m.mode_draws.len();
    pair.0 = pair.0.min(np.saturating_sub(1));
    pair.1 = pair.1.min(np.saturating_sub(1));
    if np > 1 && pair.0 == pair.1 {
        *pair = (0, 1);
    }
    // Beside each other, or one below the other in a narrow window: the two lists above the right chart need the room.
    let n = if ui.available_width() < 720.0 { 1 } else { 2 };
    ui.columns(n, |col| {
        col[0].label(RichText::new("Fe deficit over the draws (%). Solid line: median. Dashed lines: 2.5 % and 97.5 %.").size(13.0).color(c.weak));
        theme::ink(&mut col[0], |ui| plot("mc fe", 200.0).x_grid_spacer(egui_plot::uniform_grid_spacer(nice_steps)).x_axis_formatter(nice_tick).show(ui, |pu| {
            pu.bar_chart(BarChart::new(histogram(&m.fe_draws, 30, c.iron.gamma_multiply(0.75))));
            // Dashed for the interval, solid for the median: in grey they were lost among the grid lines.
            for (x, dashed) in [(m.fe_pct.lo95, true), (m.fe_pct.median, false), (m.fe_pct.hi95, true)] {
                let l = VLine::new(x).color(c.text).width(1.5_f32);
                pu.vline(if dashed { l.style(egui_plot::LineStyle::dashed_dense()) } else { l });
            }
        }));
        if np > 1 {
            col[n - 1].horizontal_wrapped(|ui| {
                ui.label(RichText::new("Modes against each other (wt.%):").size(13.0).color(c.weak));
                if n == 1 {
                    ui.end_row();
                }
                for (salt, v) in [("mc x", &mut pair.0), ("mc y", &mut pair.1)] {
                    crate::theme::combo(salt).selected_text(m.names[*v].clone()).show_ui(ui, |ui| {
                        for (k, n) in m.names.iter().enumerate() {
                            crate::theme::pick(ui, v, k, n);
                        }
                    });
                }
            });
            // ponytail: at most 3000 points drawn; thin the draws further if a larger run makes this slow.
            let pts: Vec<[f64; 2]> = m.mode_draws[pair.0].iter().zip(&m.mode_draws[pair.1]).take(3000).map(|(a, b)| [100.0 * a, 100.0 * b]).collect();
            theme::ink(&mut col[n - 1], |ui| plot("mc pair", 200.0).x_grid_spacer(egui_plot::uniform_grid_spacer(nice_steps)).x_axis_formatter(nice_tick).y_grid_spacer(egui_plot::uniform_grid_spacer(nice_steps)).y_axis_formatter(nice_tick).x_axis_label(m.names[pair.0].clone()).y_axis_label(m.names[pair.1].clone()).show(ui, |pu| {
                pu.points(Points::new(pts).radius(1.5_f32).color(c.teal.gamma_multiply(0.7)));
            }));
            col[n - 1].label(RichText::new("A narrow diagonal band means the two phases trade off against each other: the fit separates them poorly.").size(13.0).color(c.weak));
        }
    });
    let drawing = || {
        let hist = histogram(&m.fe_draws, 30, c.iron);
        let w = if hist.len() > 1 { hist[1].argument - hist[0].argument } else { 1.0 };
        let mut panels = vec![svg::Chart {
            title: "Fe deficit over the Monte Carlo draws".into(),
            x: "Fe deficit (% of initial Fe)".into(),
            y: "Number of draws".into(),
            series: vec![
                Series { name: String::new(), color: svg::PALETTE[5], kind: Kind::Bars(w), pts: hist.iter().map(|b| [b.argument, b.value]).collect() },
                Series { name: "median".into(), color: [17; 3], kind: Kind::Line(1.1, false), pts: vec![] },
                Series { name: "95 % interval".into(), color: [17; 3], kind: Kind::Line(1.1, true), pts: vec![] },
            ],
            vlines: vec![(m.fe_pct.lo95, true), (m.fe_pct.median, false), (m.fe_pct.hi95, true)],
            ..Default::default()
        }];
        if np > 1 {
            panels.push(svg::Chart {
                title: "Phase modes against each other".into(),
                x: format!("{} (wt.%)", m.names[pair.0]),
                y: format!("{} (wt.%)", m.names[pair.1]),
                series: vec![Series { name: String::new(), color: svg::PALETTE[0], kind: Kind::Points(1.6), pts: m.mode_draws[pair.0].iter().zip(&m.mode_draws[pair.1]).take(3000).map(|(a, b)| [100.0 * a, 100.0 * b]).collect() }],
                ..Default::default()
            });
        }
        svg::chart(&panels)
    };
    export_buttons(ui, "monte_carlo", &drawing, Some(&|| draws_csv(m)), out);
}


#[cfg(test)]
mod tests {
    #[test]
    fn only_the_main_steps_are_numbered() {
        let mark = |step_size| super::nice_tick(egui_plot::GridMark { value: 25.4, step_size }, &(25.2..=25.7));
        assert_eq!((mark(0.1), mark(0.02)), ("25.4".to_string(), String::new()));
    }

    #[test]
    fn olivine_in_equilibrium_with_a_melt_of_mg_number_60() {
        // K_D 0.30: (Fe/Mg)ol = 0.3 x 40/60 = 0.2, so Mg# ol = 1 / 1.2.
        assert!((super::mg_ol(60.0, 0.30) - 100.0 / 1.2).abs() < 1e-9);
    }
}
