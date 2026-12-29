//! Classification diagrams of the Phases page: TAS for the silicate melt, Wo-En-Fs for pyroxenes and
//! An-Ab-Or for feldspars, with the analyses and phase means of the project and the field each mean falls in.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use crate::charts::Export;
use crate::svg::{self, Kind, Series};
use crate::theme;
use eframe::egui;
use egui_plot::{Line, Plot, PlotPoint, Points, Text};
use mb_core::comp::{self, Comp};
use mb_core::formula;
use mb_core::project::Project;

/// Name, symbol on the drawing, corners.
type Field = (&'static str, &'static str, &'static [[f64; 2]]);

/// TAS fields of Le Bas et al. (1986), built from the points of Le Bas et al. (1992): SiO2 against Na2O + K2O,
/// wt.% volatile-free. Coordinates as tabulated in pyrolite (MIT License, Copyright (c) 2018 CSIRO).
/// Tephrite and basanite, and trachyte and trachydacite, share a field: they are told apart by other criteria.
/// The symbols are those of the figure of Le Bas et al. (1986).
const TAS: [Field; 15] = [
    ("Picrobasalt", "Pc", &[[41.0, 0.0], [41.0, 3.0], [45.0, 3.0], [45.0, 0.0]]),
    ("Basalt", "B", &[[45.0, 0.0], [45.0, 5.0], [52.0, 5.0], [52.0, 0.0]]),
    ("Basaltic andesite", "O1", &[[52.0, 0.0], [52.0, 5.0], [57.0, 5.9], [57.0, 0.0]]),
    ("Andesite", "O2", &[[57.0, 0.0], [57.0, 5.9], [63.0, 7.0], [63.0, 0.0]]),
    ("Dacite", "O3", &[[63.0, 0.0], [63.0, 7.0], [69.0, 8.0], [77.3, 0.0]]),
    ("Rhyolite", "R", &[[69.0, 8.0], [71.8, 13.5], [85.9, 6.8], [87.5, 4.7], [77.3, 0.0]]),
    ("Trachybasalt", "S1", &[[45.0, 5.0], [49.4, 7.3], [52.0, 5.0]]),
    ("Basaltic trachyandesite", "S2", &[[49.4, 7.3], [53.0, 9.3], [57.0, 5.9], [52.0, 5.0]]),
    ("Trachyandesite", "S3", &[[53.0, 9.3], [57.6, 11.7], [61.0, 8.6], [63.0, 7.0], [57.0, 5.9]]),
    ("Trachyte / trachydacite", "T", &[[57.6, 11.7], [61.0, 13.5], [63.0, 16.2], [71.8, 13.5], [69.0, 8.0], [63.0, 7.0], [61.0, 8.6]]),
    ("Tephrite / basanite", "U1", &[[41.0, 3.0], [41.0, 7.0], [45.0, 9.4], [49.4, 7.3], [45.0, 5.0], [45.0, 3.0]]),
    ("Phonotephrite", "U2", &[[45.0, 9.4], [48.4, 11.5], [53.0, 9.3], [49.4, 7.3]]),
    ("Tephriphonolite", "U3", &[[48.4, 11.5], [52.5, 14.0], [57.6, 11.7], [53.0, 9.3]]),
    ("Phonolite", "Ph", &[[52.5, 14.0], [52.5, 18.0], [57.0, 18.0], [63.0, 16.2], [61.0, 13.5], [57.6, 11.7]]),
    ("Foidite", "F", &[[35.0, 9.0], [37.0, 14.0], [52.5, 18.0], [52.5, 14.0], [48.4, 11.5], [45.0, 9.4], [41.0, 7.0], [41.0, 3.0], [37.0, 3.0]]),
];

/// Ca-Mg-Fe pyroxenes of Morimoto (1988), [Wo, En, Fs] in mol%: Wo 45, 20 and 5 and Mg/(Mg + Fe) = 0.5.
const PYROXENE: [(&str, &[[f64; 3]]); 6] = [
    ("Diopside", &[[50.0, 50.0, 0.0], [45.0, 55.0, 0.0], [45.0, 27.5, 27.5], [50.0, 25.0, 25.0]]),
    ("Hedenbergite", &[[50.0, 25.0, 25.0], [45.0, 27.5, 27.5], [45.0, 0.0, 55.0], [50.0, 0.0, 50.0]]),
    ("Augite", &[[45.0, 55.0, 0.0], [20.0, 80.0, 0.0], [20.0, 0.0, 80.0], [45.0, 0.0, 55.0]]),
    ("Pigeonite", &[[20.0, 80.0, 0.0], [5.0, 95.0, 0.0], [5.0, 0.0, 95.0], [20.0, 0.0, 80.0]]),
    ("Enstatite", &[[5.0, 95.0, 0.0], [0.0, 100.0, 0.0], [0.0, 50.0, 50.0], [5.0, 47.5, 47.5]]),
    ("Ferrosilite", &[[5.0, 47.5, 47.5], [0.0, 50.0, 50.0], [0.0, 0.0, 100.0], [5.0, 0.0, 95.0]]),
];

/// Feldspar names after Deer, Howie & Zussman (1992), [An, Ab, Or] in mol%.
const FELDSPAR: [(&str, &[[f64; 3]]); 8] = [
    ("K-feldspar", &[[0.0, 0.0, 100.0], [50.0, 0.0, 50.0], [27.0073, 45.9854, 27.0073], [0.0, 63.0, 37.0]]),
    ("Anorthoclase", &[[0.0, 63.0, 37.0], [27.0073, 45.9854, 27.0073], [9.0909, 81.8182, 9.0909], [0.0, 90.0, 10.0]]),
    ("Albite", &[[0.0, 90.0, 10.0], [0.0, 100.0, 0.0], [10.0, 90.0, 0.0], [9.0909, 81.8182, 9.0909]]),
    ("Oligoclase", &[[9.0909, 81.8182, 9.0909], [23.0769, 53.8462, 23.0769], [30.0, 70.0, 0.0], [10.0, 90.0, 0.0]]),
    ("Andesine", &[[30.0, 70.0, 0.0], [23.0769, 53.8462, 23.0769], [33.3333, 33.3333, 33.3333], [50.0, 50.0, 0.0]]),
    ("Labradorite", &[[50.0, 50.0, 0.0], [33.3333, 33.3333, 33.3333], [41.1765, 17.6471, 41.1765], [70.0, 30.0, 0.0]]),
    ("Bytownite", &[[70.0, 30.0, 0.0], [41.1765, 17.6471, 41.1765], [47.3684, 5.2632, 47.3684], [90.0, 10.0, 0.0]]),
    ("Anorthite", &[[90.0, 10.0, 0.0], [47.3684, 5.2632, 47.3684], [50.0, 0.0, 50.0], [100.0, 0.0, 0.0]]),
];

/// Where the feldspar names stand, [An, Ab, Or]: the plagioclases in one row clear of their boundaries.
/// Albite and Anorthite are wider than their fields and stand beside the triangle, with a leader.
const FELDSPAR_NAMES: [[f64; 3]; 8] = [
    [17.0, 32.0, 51.0], [11.5, 62.5, 26.0], [-8.5, 103.5, 5.0], [19.0, 74.0, 7.0],
    [37.2, 55.8, 7.0], [55.8, 37.2, 7.0], [74.4, 18.6, 7.0], [81.8, -11.8, 30.0],
];

/// Plane position of [top, left, right] in %: left corner at (0, 0), right at (100, 0), top at (50, 86.6).
fn tri(top: f64, right: f64) -> [f64; 2] {
    [right + top / 2.0, top * 3f64.sqrt() / 2.0]
}
/// Pyroxene [Wo, En, Fs]: En left, Fs right, Wo up.
fn px(v: [f64; 3]) -> [f64; 2] {
    tri(v[0], v[2])
}
/// Feldspar [An, Ab, Or]: Ab left, An right, Or up.
fn fsp(v: [f64; 3]) -> [f64; 2] {
    tri(v[2], v[0])
}

/// Ray casting: is `p` inside the polygon? A point on an edge counts as inside, so an end-member
/// (pure diopside, Or 100) or a composition on a boundary gets a name.
fn inside(p: [f64; 2], poly: &[[f64; 2]]) -> bool {
    let mut c = false;
    for (a, b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        if (a[0] + t * dx - p[0]).hypot(a[1] + t * dy - p[1]) < 1e-6 {
            return true;
        }
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) * (b[0] - a[0]) / (b[1] - a[1]) {
            c = !c;
        }
    }
    c
}

/// SiO2 and Na2O + K2O, volatile-free.
fn tas(c: &Comp) -> Option<[f64; 2]> {
    let d = comp::dry(c)?;
    Some([d[0], d[8] + d[9]])
}

/// Mean of the corners: where a field's name goes.
fn centre(f: &[[f64; 2]]) -> [f64; 2] {
    f.iter().fold([0.0, 0.0], |a, p| [a[0] + p[0] / f.len() as f64, a[1] + p[1] / f.len() as f64])
}

/// Size of a field name on the saved ternary, in % of the triangle's side.
const FIELD_SIZE: f64 = 3.15;

/// One plotted analysis or phase mean.
struct Pt {
    phase: String,
    /// Analysis name, empty for a phase mean.
    id: String,
    /// The plotted quantities, in the order of `Diagram::cols`.
    vals: Vec<f64>,
    xy: [f64; 2],
    /// Set when the composition lies outside what the diagram classifies.
    outside: Option<String>,
}

struct Diagram {
    id: &'static str,
    title: &'static str,
    note: String,
    x: &'static str,
    y: &'static str,
    cols: &'static [&'static str],
    ternary: bool,
    /// Name, label on the drawing, corners.
    fields: Vec<(&'static str, &'static str, Vec<[f64; 2]>)>,
    /// Where each field's name stands.
    names: Vec<[f64; 2]>,
    corners: Vec<([f64; 2], &'static str)>,
    spots: Vec<Pt>,
    means: Vec<Pt>,
    /// The loaded starting material, on TAS.
    bulk: Option<Pt>,
}

/// A field name inside a sentence: lower case, but K-feldspar keeps its capital.
fn lower(name: &str) -> String {
    if name.as_bytes().get(1) == Some(&b'-') { name.to_string() } else { name.to_lowercase() }
}

impl Diagram {
    /// From inside a field to its name, for a name that stands outside it.
    fn leaders(&self) -> Vec<Vec<[f64; 2]>> {
        self.fields.iter().zip(&self.names).filter(|(f, at)| !inside(**at, &f.2)).map(|(f, at)| {
            let half = svg::width(f.1, FIELD_SIZE) / 2.0 + 0.8;
            // Level with the name, to the middle of the field at that height.
            let xs: Vec<f64> = (0..400).map(|i| i as f64 / 4.0).filter(|x| inside([*x, at[1]], &f.2)).collect();
            let mid = xs.iter().sum::<f64>() / xs.len().max(1) as f64;
            vec![[mid, at[1]], [if mid > at[0] { at[0] + half } else { at[0] - half }, at[1]]]
        }).collect()
    }

    fn field_of(&self, p: &Pt) -> String {
        p.outside.clone().unwrap_or_else(|| self.fields.iter().find(|f| inside(p.xy, &f.2)).map_or("outside the fields".into(), |f| lower(f.0)))
    }

    /// "Cpx 3: Wo 42.1, En 45.0, Fs 12.9": the point and its numbers, for the hover text.
    fn describe(&self, p: &Pt) -> String {
        let vals: Vec<String> = self.cols.iter().zip(&p.vals).map(|(c, v)| format!("{c} {v:.2}")).collect();
        format!("{} ({}): {}", if p.id.is_empty() { "mean" } else { &p.id }, p.phase, vals.join(", "))
    }

    fn show(&self, ui: &mut egui::Ui, out: &mut Option<Export>) {
        let c = theme::pal(ui);
        ui.add_space(10.0);
        ui.label(egui::RichText::new(self.title).strong());
        let mut names: Vec<String> = self.means.iter().map(|m| format!("{}: {}", m.phase, self.field_of(m))).collect();
        names.extend(self.bulk.iter().map(|b| format!("starting bulk: {}", self.field_of(b))));
        ui.label(theme::sci(ui, &format!("{} {}.", self.note, names.join("; "))));
        let closed = |f: &[[f64; 2]]| f.iter().chain(f.first()).copied().collect::<Vec<_>>();
        let mut plot = Plot::new(self.id).custom_x_axes(crate::charts::x_axes()).height(if self.ternary { 300.0 } else { 320.0 }).allow_scroll(false).allow_zoom(false).allow_drag(false).allow_boxed_zoom(false)
            // As in the saved figure: grid lines would hide the field boundaries.
            .show_grid(false);
        // Hovering a point names it with its own numbers; plane coordinates of a ternary mean nothing.
        // egui_plot hovers only with show_x or show_y on: the ternary keeps y, with its guide line invisible.
        let ternary = self.ternary;
        plot = plot.label_formatter(move |name, v| if !name.is_empty() || ternary { name.to_string() } else { format!("SiO\u{2082} {:.1}, Na\u{2082}O + K\u{2082}O {:.1} wt.%", v.x, v.y) });
        plot = if self.ternary { plot.show_axes(false).data_aspect(1.0).show_x(false).cursor_color(egui::Color32::TRANSPARENT) } else { plot.include_x(34.0).include_x(91.0).x_axis_label(theme::sci(ui, self.x)).y_axis_label(theme::sci(ui, self.y)).x_grid_spacer(egui_plot::uniform_grid_spacer(crate::charts::nice_steps)).y_grid_spacer(egui_plot::uniform_grid_spacer(crate::charts::nice_steps)).x_axis_formatter(crate::charts::nice_tick).y_axis_formatter(crate::charts::nice_tick) };
        theme::ink(ui, |ui| plot.show(ui, |pu| {
            for pts in self.leaders() {
                pu.line(Line::new(pts).color(c.weak.gamma_multiply(0.6)).width(1.0_f32));
            }
            for ((_, label, f), at) in self.fields.iter().zip(&self.names) {
                pu.line(Line::new(closed(f)).color(c.weak.gamma_multiply(0.6)).width(1.0_f32));
                pu.text(Text::new(PlotPoint::from(*at), egui::RichText::new(*label).size(10.0)).color(c.weak));
            }
            for (p, name) in &self.corners {
                pu.text(Text::new(PlotPoint::from(*p), egui::RichText::new(*name).size(12.0).strong().color(c.text)));
            }
            for p in &self.spots {
                pu.points(Points::new(vec![p.xy]).radius(2.5_f32).color(c.teal.gamma_multiply(0.7)).name(self.describe(p)));
            }
            // Means and the starting bulk carry their names, as in the saved figure; the field lines stop behind them.
            let tag = |text: &str| egui::RichText::new(format!("  {text}")).size(11.0).background_color(c.field);
            for p in &self.means {
                pu.text(Text::new(PlotPoint::from(p.xy), tag(&p.phase).color(c.iron)).anchor(egui::Align2::LEFT_BOTTOM).color(c.iron));
                pu.points(Points::new(vec![p.xy]).radius(6.0_f32).color(c.iron).name(self.describe(p)));
            }
            if let Some(p) = &self.bulk {
                pu.text(Text::new(PlotPoint::from(p.xy), tag("starting bulk").color(c.text)).anchor(egui::Align2::LEFT_TOP).color(c.text));
                pu.points(Points::new(vec![p.xy]).radius(7.0_f32).shape(egui_plot::MarkerShape::Diamond).color(c.text).name(self.describe(p)));
            }
        }));
        let drawing = || self.svg();
        let data = || self.csv();
        crate::charts::export_buttons(ui, self.id, &drawing, Some(&data), out);
    }

    /// The plotted values with the field of each point: analyses, then phase means.
    fn csv(&self) -> String {
        let mut rows = vec![["phase", "analysis"].iter().chain(self.cols).chain(&["field"]).map(|s| s.to_string()).collect::<Vec<_>>()];
        for p in self.spots.iter().chain(&self.means).chain(&self.bulk) {
            let mut row = vec![p.phase.clone(), if p.id.is_empty() { "mean".into() } else { p.id.clone() }];
            row.extend(p.vals.iter().map(|v| format!("{v:.3}")));
            row.push(self.field_of(p));
            rows.push(row);
        }
        mb_core::project::csv(rows)
    }

    /// The diagram as a vector drawing on white; the ternaries without axes, at equal scales.
    fn svg(&self) -> String {
        let closed = |f: &[[f64; 2]]| f.iter().chain(f.first()).copied().collect::<Vec<_>>();
        let mut series: Vec<Series> = self.fields.iter().map(|f| Series { name: String::new(), color: [130, 130, 130], kind: Kind::Line(0.8, false), pts: closed(&f.2) }).collect();
        series.extend(self.leaders().into_iter().map(|pts| Series { name: String::new(), color: [130, 130, 130], kind: Kind::Line(0.6, false), pts }));
        // Each phase has its own symbol: its analyses small and pale, its mean large with an outline.
        let mut order: Vec<&str> = vec![];
        for p in &self.means {
            if !order.contains(&p.phase.as_str()) {
                order.push(&p.phase);
            }
        }
        for (big, list) in [(false, &self.spots), (true, &self.means)] {
            for (k, name) in order.iter().enumerate() {
                let pts: Vec<[f64; 2]> = list.iter().filter(|p| p.phase == *name).map(|p| p.xy).collect();
                if !pts.is_empty() {
                    series.push(Series { name: if big { name.to_string() } else { String::new() }, color: svg::PALETTE[k % 7], kind: Kind::Marks(if big { 4.6 } else { 2.2 }, k), pts });
                }
            }
        }
        if let Some(b) = &self.bulk {
            series.push(Series { name: "starting bulk".into(), color: [255, 255, 255], kind: Kind::Marks(4.8, 3), pts: vec![b.xy] });
        }
        // TAS keeps its usual frame, SiO2 35 to 80 and alkalis 0 to 16, and grows for a point outside it.
        let range = (!self.ternary).then(|| {
            self.spots.iter().chain(&self.means).chain(&self.bulk).fold([35.0, 80.0, 0.0, 16.0], |r: [f64; 4], p| [r[0].min(p.xy[0] - 2.0), r[1].max(p.xy[0] + 2.0), 0.0, r[3].max(p.xy[1] + 1.0)])
        });
        let names = self.fields.iter().zip(&self.names).map(|(f, m)| (m[0], m[1], f.1.to_string())).collect();
        let corners = self.corners.iter().map(|(p, n)| (p[0], p[1], n.to_string())).collect();
        svg::chart(&[svg::Chart { title: self.title.into(), x: self.x.into(), y: self.y.into(), series, names, corners, range, plain: self.ternary, ..Default::default() }])
    }
}

/// Plotted values, plane position and, when it lies outside what the diagram classifies, why.
type At<'a> = &'a dyn Fn(&Comp) -> Option<(Vec<f64>, [f64; 2], Option<String>)>;

/// The diagrams that have something to show: TAS for silicate melts, Wo-En-Fs for pyroxenes, An-Ab-Or for feldspars.
fn diagrams(p: &Project) -> Vec<Diagram> {
    let mut out = vec![];
    let pick = |want: &dyn Fn(&str) -> bool, at: At| {
        let es: Vec<_> = p.phases.iter().filter(|e| want(&e.choice)).collect();
        let pt = |phase: &str, id: &str, c: &Comp| at(c).map(|(vals, xy, outside)| Pt { phase: phase.into(), id: id.into(), vals, xy, outside });
        let spots: Vec<Pt> = es.iter().flat_map(|e| e.spots.iter().enumerate().filter_map(|(k, c)| pt(&e.phase.name, e.spot_ids.get(k).map_or("", |s| s.as_str()), c))).collect();
        let means: Vec<Pt> = es.iter().filter_map(|e| pt(&e.phase.name, "", &e.phase.comp)).collect();
        (spots, means)
    };
    let (spots, means) = pick(&|c| mb_core::qc::is_melt(c) && c != "Carbonate melt", &|c| tas(c).map(|xy| (xy.to_vec(), xy, None)));
    // Loads solved from the chemistry have no weighed bulk: the masses on the form mean nothing then.
    let weighed = p.charge.loads_known || p.charge.geometry.n_materials() == 1;
    let bulk = p.charge.bulk().ok().filter(|_| weighed).and_then(|(b, _)| tas(&b)).map(|xy| Pt { phase: "charge".into(), id: "starting bulk".into(), vals: xy.to_vec(), xy, outside: None });
    if !means.is_empty() {
        out.push(Diagram {
            id: "tas_diagram",
            title: "Total alkali\u{2013}silica (TAS)",
            note: "Melt and glass on the TAS diagram of Le Bas et al. (1986), recalculated to 100 wt.% volatile-free; the diamond is the loaded starting material, when the charge is weighed in. Fields as labelled by Le Bas et al.: Pc picrobasalt, B basalt, O1 basaltic andesite, O2 andesite, O3 dacite, R rhyolite, S1 trachybasalt, S2 basaltic trachyandesite, S3 trachyandesite, T trachyte or trachydacite, U1 tephrite or basanite, U2 phonotephrite, U3 tephriphonolite, Ph phonolite, F foidite. A rock name for an experimental glass is a guide for comparison with natural rocks, not a classification.".into(),
            x: "SiO2 (wt.%)",
            y: "Na2O + K2O (wt.%)",
            cols: &["SiO2", "Na2O + K2O"],
            ternary: false,
            names: TAS.iter().map(|f| centre(f.2)).collect(),
            fields: TAS.iter().map(|f| (f.0, f.1, f.2.to_vec())).collect(),
            corners: vec![],
            spots,
            means,
            bulk,
        });
    }
    let quad = |c: &Comp| {
        let v = formula::ternary("Clinopyroxene", c)?;
        let q = formula::quad_fraction(c)?;
        Some((v.to_vec(), px(v), (q < 0.8).then(|| format!("Na-rich, Q/(Q + J) = {q:.2}: a Ca-Na or Na pyroxene, outside the Wo-En-Fs fields"))))
    };
    let (spots, means) = pick(&|c| c.ends_with("pyroxene"), &quad);
    if !means.is_empty() {
        out.push(Diagram {
            id: "pyroxene_quadrilateral",
            title: "Pyroxene quadrilateral (Wo\u{2013}En\u{2013}Fs)",
            note: "Ca, Mg and Fe + Mn in mol% (all Fe counted, as Morimoto 1988 does), with the fields of Morimoto (1988). They apply to Ca-Mg-Fe pyroxenes, with Q/(Q + J) of at least 0.8 (Q = Ca + Mg + Fe, J = 2 Na).".into(),
            x: "",
            y: "",
            cols: &["Wo", "En", "Fs"],
            ternary: true,
            names: PYROXENE.iter().map(|f| centre(&f.1.iter().map(|v| px(*v)).collect::<Vec<_>>())).collect(),
            fields: PYROXENE.iter().map(|f| (f.0, f.0, f.1.iter().map(|v| px(*v)).collect())).collect(),
            corners: vec![([-4.0, -3.0], "En"), ([104.0, -3.0], "Fs"), ([25.0, 47.0], "Di"), ([75.0, 47.0], "Hd")],
            spots,
            means,
            bulk: None,
        });
    }
    let (spots, means) = pick(&|c| c == "Plagioclase" || c == "Alkali feldspar", &|c| formula::ternary("Plagioclase", c).map(|v| (v.to_vec(), fsp(v), None)));
    if !means.is_empty() {
        out.push(Diagram {
            id: "feldspar_ternary",
            title: "Feldspar ternary (An\u{2013}Ab\u{2013}Or)",
            note: "Ca, Na and K in mol%, with the feldspar names of Deer, Howie & Zussman (1992).".into(),
            x: "",
            y: "",
            cols: &["An", "Ab", "Or"],
            ternary: true,
            names: FELDSPAR_NAMES.iter().map(|v| fsp(*v)).collect(),
            fields: FELDSPAR.iter().map(|f| (f.0, f.0, f.1.iter().map(|v| fsp(*v)).collect())).collect(),
            corners: vec![([-4.0, -3.0], "Ab"), ([104.0, -3.0], "An"), ([50.0, 90.0], "Or")],
            spots,
            means,
            bulk: None,
        });
    }
    out
}

/// The Classification diagrams section; nothing without a melt, a pyroxene or a feldspar.
pub fn show(ui: &mut egui::Ui, p: &Project, out: &mut Option<Export>) {
    let ds = diagrams(p);
    if ds.is_empty() {
        return;
    }
    ui.add_space(14.0);
    theme::section(ui, "Classification diagrams");
    for d in &ds {
        d.show(ui, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rocks_and_minerals_fall_in_their_fields() {
        let tas_of = |si: f64, alk: f64| TAS.iter().find(|f| inside([si, alk], f.2)).map(|f| f.0);
        assert_eq!(tas_of(48.0, 2.5), Some("Basalt"));
        assert_eq!(tas_of(55.0, 3.0), Some("Basaltic andesite"));
        assert_eq!(tas_of(74.0, 8.0), Some("Rhyolite"));
        assert_eq!(tas_of(43.0, 6.0), Some("Tephrite / basanite"));
        assert_eq!(tas_of(56.0, 15.0), Some("Phonolite"));
        // Each point is in exactly one field: the polygons share edges and do not overlap.
        for si in (36..88).map(|x| x as f64 + 0.37) {
            for alk in (0..18).map(|y| y as f64 + 0.41) {
                assert!(TAS.iter().filter(|f| inside([si, alk], f.2)).count() <= 1, "{si} {alk}");
            }
        }
        // Diopside CaMgSi2O6 sits on Wo 50, augite and pigeonite in theirs.
        let field = |fields: &[(&'static str, &'static [[f64; 3]])], v: [f64; 3], at: fn([f64; 3]) -> [f64; 2]| {
            fields.iter().find(|f| inside(at(v), &f.1.iter().map(|q| at(*q)).collect::<Vec<_>>())).map(|f| f.0)
        };
        assert_eq!(field(&PYROXENE, [40.0, 45.0, 15.0], px), Some("Augite"));
        assert_eq!(field(&PYROXENE, [10.0, 60.0, 30.0], px), Some("Pigeonite"));
        assert_eq!(field(&PYROXENE, [2.0, 85.0, 13.0], px), Some("Enstatite"));
        assert_eq!(field(&FELDSPAR, [60.0, 38.0, 2.0], fsp), Some("Labradorite"));
        assert_eq!(field(&FELDSPAR, [2.0, 30.0, 68.0], fsp), Some("K-feldspar"));
        // End-members sit on an edge and still get their name, which keeps its capital K.
        assert_eq!((field(&PYROXENE, [50.0, 50.0, 0.0], px), field(&FELDSPAR, [0.0, 0.0, 100.0], fsp)), (Some("Diopside"), Some("K-feldspar")));
        assert_eq!((lower("K-feldspar"), lower("Labradorite")), ("K-feldspar".to_string(), "labradorite".to_string()));
        // The synthetic example's weighed starting material is the diamond on TAS.
        let mut app = crate::App::default();
        app.example();
        let ex = diagrams(&app.doc.project);
        let bulk = ex.iter().find(|d| d.id == "tas_diagram").and_then(|d| d.bulk.as_ref()).expect("starting bulk on TAS");
        assert!(ex[0].csv().contains("charge,starting bulk,") && ex[0].svg().contains(">starting bulk<"), "{:?}", bulk.vals);
        // Loads solved from the chemistry: no diamond at the masses left on the form.
        app.doc.project.charge.geometry = mb_core::charge::Geometry::ALL.into_iter().find(|g| g.n_materials() > 1).unwrap();
        app.doc.project.charge.loads_known = false;
        assert!(diagrams(&app.doc.project).iter().all(|d| d.bulk.is_none()));
        // A melt composition reaches the diagram volatile-free.
        let melt = comp::from_pairs([("SiO2", 47.0), ("Na2O", 2.0), ("K2O", 0.5), ("MgO", 45.5), ("H2O", 5.0)]);
        let p = tas(&melt).unwrap();
        assert!((p[0] - 49.474).abs() < 1e-3 && (p[1] - 2.632).abs() < 1e-3, "{p:?}");
        let cpx = formula::ternary("Clinopyroxene", &comp::from_pairs([("SiO2", 55.49), ("MgO", 18.61), ("CaO", 25.90)])).unwrap();
        assert!((cpx[0] - 50.0).abs() < 0.05 && (cpx[1] - 50.0).abs() < 0.05);
        // The Phases page shows a diagram for each kind present, with the field of each mean; a carbonate melt has no TAS.
        let mut p = Project::default();
        for (name, choice, c) in [("Glass", "Silicate glass/melt", melt), ("Carbonatite", "Carbonate melt", melt), ("Plag", "Plagioclase", comp::from_pairs([("SiO2", 52.0), ("Al2O3", 30.0), ("CaO", 13.0), ("Na2O", 4.0)]))] {
            p.phases.push(mb_core::project::PhaseEntry {
                phase: mb_core::balance::Phase { name: name.into(), comp: c, active: true, restore: true, k_override: None },
                choice: choice.into(),
                domain: String::new(),
                spots: vec![c],
                spot_ids: vec![],
                sd: None,
                minor: vec![],
            });
        }
        let d = diagrams(&p);
        assert_eq!(d.iter().map(|d| d.id).collect::<Vec<_>>(), ["tas_diagram", "feldspar_ternary"]);
        assert_eq!((d[0].means.len(), d[0].field_of(&d[0].means[0])), (1, "basalt".to_string()));
        assert_eq!(d[1].field_of(&d[1].means[0]), "labradorite");
        // A feldspar name lies wholly inside its field, or beside the triangle with a leader.
        assert_eq!(d[1].leaders().len(), 2);
        for (f, at) in d[1].fields.iter().zip(&d[1].names).filter(|(f, at)| inside(**at, &f.2)) {
            let (w, h) = (svg::width(f.1, FIELD_SIZE) / 2.0, FIELD_SIZE * 0.4);
            assert!([[-w, -h], [w, -h], [-w, h], [w, h]].iter().all(|q| inside([at[0] + q[0], at[1] + q[1]], &f.2)), "{} crosses its boundary", f.0);
        }
        assert_eq!(d[1].csv().lines().next(), Some("phase,analysis,An,Ab,Or,field"));
        assert!(d[1].csv().lines().nth(2).unwrap().starts_with("Plag,mean,64.") && d[1].csv().ends_with(",labradorite\n"));
        // Omphacite is not named in the quadrilateral.
        let mut q = Project::default();
        let omp = comp::from_pairs([("SiO2", 56.0), ("Al2O3", 10.0), ("MgO", 9.0), ("CaO", 14.0), ("FeOT", 3.0), ("Na2O", 7.0)]);
        q.phases.push(mb_core::project::PhaseEntry { phase: mb_core::balance::Phase { name: "Omp".into(), comp: omp, active: true, restore: true, k_override: None }, choice: "Clinopyroxene".into(), domain: String::new(), spots: vec![], spot_ids: vec![], sd: None, minor: vec![] });
        let d = diagrams(&q);
        assert!(d[0].field_of(&d[0].means[0]).starts_with("Na-rich, Q/(Q + J) = 0."), "{}", d[0].field_of(&d[0].means[0]));
        // Both kinds of drawing render: the ternary has no axis numbers or frame.
        for x in &d {
            let s = x.svg();
            assert_eq!(s.contains("<rect x="), !x.ternary, "{}", x.id);
            assert!(svg::png(&s, 1.5, None).is_ok(), "{}", x.id);
        }
    }
}
