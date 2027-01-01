//! Tables for a manuscript, copied to the clipboard as Markdown or LaTeX:
//! phase compositions as mean ± 1 SD, and the mass-balance summary.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use mb_core::comp::{self, N, NAMES};
use mb_core::project::{Project, Results};

type Rows = Vec<Vec<String>>;

/// Phase compositions: one column per phase, "mean ± SD" where the phase has an SD; oxides that no phase holds are left out.
pub fn phases(p: &Project) -> Rows {
    let mut rows = vec![std::iter::once(if p.phases.iter().any(|e| e.sd.is_some()) { "wt.%, mean \u{b1} 1 SD" } else { "wt.%" }.to_string())
        .chain(p.phases.iter().map(|e| if e.spots.is_empty() { e.phase.name.clone() } else { format!("{} (n = {}{})", e.phase.name, e.spots.len(), if e.any_edited() { "; edited by hand" } else { "" }) }))
        .collect::<Vec<_>>()];
    for i in (0..N).filter(|&i| p.phases.iter().any(|e| e.phase.comp[i] > 0.0)) {
        rows.push(
            std::iter::once(NAMES[i].to_string())
                .chain(p.phases.iter().map(|e| match e.sd_of(i) {
                    Some(sd) => format!("{:.2} \u{b1} {:.2}", e.phase.comp[i], sd),
                    None => format!("{:.2}", e.phase.comp[i]),
                }))
                .collect(),
        );
    }
    rows.push(std::iter::once("Total".to_string()).chain(p.phases.iter().map(|e| format!("{:.2}", comp::total(&e.phase.comp)))).collect());
    rows.push(std::iter::once("Mg#".to_string()).chain(p.phases.iter().map(|e| mb_core::formula::mg_number(&e.phase.comp).map_or("\u{2013}".into(), |m| format!("{m:.1}")))).collect());
    let names: Vec<Option<String>> = p.phases.iter().map(|e| mb_core::mineral::name(&e.choice, &e.phase.comp)).collect();
    if names.iter().any(Option::is_some) {
        rows.push(std::iter::once("Mineral".to_string()).chain(names.into_iter().map(|n| n.unwrap_or("\u{2013}".into()))).collect());
    }
    rows
}

/// The fit that feeds restoration: yields and modes per phase, then the headline numbers.
/// With Monte Carlo the mode and the Fe deficit carry their 68 % interval.
pub fn summary(p: &Project, r: &Results) -> Rows {
    let Some(f) = r.fits.iter().find(|(m, _)| *m == p.source).and_then(|(_, f)| f.as_ref().ok()) else { return vec![] };
    let mc = r.mc.as_ref().and_then(|m| m.as_ref().ok());
    let band = |q: &mb_core::mc::Quant, k: f64| format!(" ({:.1} to {:.1})", k * q.lo68, k * q.hi68);
    let mut rows = vec![vec!["Phase".to_string(), "Yield (g/g)".into(), if mc.is_some() { "Mode (wt.%; 68 % interval)".into() } else { "Mode (wt.%)".into() }]];
    for j in 0..f.names.len() {
        let b = mc.and_then(|m| m.names.iter().position(|n| *n == f.names[j]).map(|k| band(&m.modes[k], 100.0))).unwrap_or_default();
        rows.push(vec![f.names[j].clone(), format!("{:.3}", f.y[j]), format!("{:.1}{b}", 100.0 * f.modes[j])]);
    }
    rows.push(vec!["Sum of yields".into(), format!("{:.3}", f.sum_y), String::new()]);
    rows.push(vec!["RMSE (wt.%)".into(), format!("{:.3}", f.rmse), String::new()]);
    rows.push(vec!["Fe deficit (% of initial Fe)".into(), f.fe_pct.map_or("n/a".into(), |v| format!("{v:.1}{}", mc.map(|m| band(&m.fe_pct, 1.0)).unwrap_or_default())), String::new()]);
    rows.push(vec!["Fit".into(), f.mode.label().to_string(), String::new()]);
    rows
}

/// What the Monte Carlo draws vary: (phases with two or more analyses, phases with an entered SD, starting bulk).
pub fn varied(p: &Project) -> (bool, bool, bool) {
    let on = || p.phases.iter().filter(|e| e.phase.active);
    (
        on().any(|e| e.spots.len() >= 2),
        on().any(|e| e.spots.len() < 2 && e.sd.is_some()),
        p.charge.uncertain() && (p.charge.loads_known || p.charge.geometry.n_materials() == 1),
    )
}

/// A Methods paragraph for a manuscript, from what this project actually used: the phases and their
/// analyses, the oxides fitted and their basis, the scales, Monte Carlo and the melt Fe3+/total Fe.
/// `left_out`: analyses of these phases that were excluded. Empty when the fit that feeds restoration did not solve.
pub fn methods(p: &Project, r: &Results, left_out: usize) -> String {
    let Some(f) = r.fits.iter().find(|(m, _)| *m == p.source).and_then(|(_, f)| f.as_ref().ok()) else { return String::new() };
    let list = |v: Vec<String>| match v.len() {
        0 => String::new(),
        1 => v[0].clone(),
        n => format!("{} and {}", v[..n - 1].join(", "), v[n - 1]),
    };
    let phases = list(f.names.iter().map(|n| match p.phases.iter().find(|e| e.phase.name == *n).map(|e| e.spots.len()) {
        Some(k) if k > 0 => format!("{n} (mean of {k} analyses{})", if p.phases.iter().any(|e| e.phase.name == *n && e.any_edited()) { ", some values entered by hand" } else { "" }),
        _ => format!("{n} (entered composition)"),
    }).collect());
    // Fitted rows that hold something: an oxide at zero everywhere says nothing in a Methods section.
    let held = |i: usize| f.fitted[i] && (f.bulk[i] > 0.0 || f.comps.iter().any(|c| c[i] > 0.0));
    // Minor oxides fitted on rows of their own (NiO ...) count among the fitted oxides.
    let fitted = list((0..N).filter(|&i| held(i)).map(|i| NAMES[i].to_string()).chain(f.extra.iter().filter(|e| e.fitted).map(|e| e.name.clone())).collect());
    let mut s = format!(
        "Phase proportions were calculated with Modalyx {} (Tiwari, 2027; https://doi.org/10.5281/zenodo.24786204) by non-negative least-squares mass balance of {phases} against the bulk composition of the charge as loaded. The fit ({}) used {fitted}, on the {} compositions",
        env!("CARGO_PKG_VERSION"),
        f.mode.label(),
        if f.dry_basis { "volatile-free (dry) recalculated" } else { "analysed" },
    );
    if f.mode == mb_core::balance::Mode::SelectedNorm {
        s += " brought to 100 % of these oxides";
    }
    let scaled: Vec<String> = (0..N).filter(|&i| held(i) && p.spec.scale[i] != 1.0).map(|i| format!("{} {}", NAMES[i], p.spec.scale[i])).collect();
    if !scaled.is_empty() {
        s += &format!(", with row scales of {}", list(scaled));
    }
    if left_out > 0 {
        s += &format!("; {left_out} further {} of these phases {} excluded (give the reason)", if left_out == 1 { "analysis" } else { "analyses" }, if left_out == 1 { "was" } else { "were" });
    }
    s += &format!(". The sum of yields is {:.3} and the RMSE {:.3} wt.%.", f.sum_y, f.rmse);
    // A layered charge: its bulk is the weighed loads, or, when the loads are unknown, a fitted mixture.
    let ch = &p.charge;
    if ch.geometry != mb_core::charge::Geometry::Single {
        let names: Vec<String> = ch.materials.iter().take(ch.geometry.n_materials()).map(|m| m.name.clone()).collect();
        s += &match &r.joint {
            Some(Ok(j)) => format!(
                " The charge was layered ({}); as the loads were not known, the mass fractions of {} were fitted together with the phase proportions ({}).",
                ch.geometry.label(),
                list(names.clone()),
                names.iter().zip(&j.s).map(|(n, v)| format!("{n} {v:.3}")).collect::<Vec<_>>().join(", ")
            ),
            _ => format!(" The charge was layered ({}); its bulk is the weighed loads of {}.", ch.geometry.label(), list(names)),
        };
    }
    if let Some(fe) = f.fe_pct {
        s += &format!(" Iron was not fitted; the apparent Fe deficit, the share of the loaded Fe that the phases do not account for, is {fe:.1} %.");
    }
    if let Some(Ok(m)) = &r.mc {
        s += &format!(
            " The 95 % interval of the Fe deficit is {:.1} to {:.1} % ({} Monte Carlo draws, seed {}; intervals of the modes are 68 %). In each draw {}the starting composition {}.",
            m.fe_pct.lo95,
            m.fe_pct.hi95,
            m.attempted,
            p.seed,
            {
                let (analysed, typed, _) = varied(p);
                let mut t = String::new();
                if analysed {
                    t += &format!("the composition of each phase with two or more analyses varied within {}, ", if p.mc_single { "the standard deviation of its analyses (one analysis per phase)" } else { "the standard error of its mean" });
                }
                if typed {
                    t += "the composition of each phase with an entered standard deviation varied within it, ";
                }
                if !t.is_empty() {
                    t += "and ";
                }
                t
            },
            if varied(p).2 { "and weighed masses varied within their entered standard deviations" } else { "was held fixed" }
        );
    }
    if p.melt.is_some() {
        s += &format!(" The melt was taken to have Fe3+/total Fe = {} for its CIPW norm and the Fe2+–Mg exchange coefficients.", p.cipw_fe3);
    }
    s
}

/// Tab-separated: pastes as a table into Excel, and into Word (Insert, Table, Convert Text to Table).
pub fn tsv(rows: &Rows) -> String {
    rows.iter().map(|r| r.join("\t") + "\n").collect()
}

/// The three formats of the Copy buttons: 0 Markdown, 1 LaTeX, 2 tab-separated.
pub fn text(rows: &Rows, kind: usize) -> String {
    match kind {
        0 => markdown(rows),
        1 => latex(rows),
        _ => tsv(rows),
    }
}

pub const FORMATS: [&str; 3] = ["Markdown", "LaTeX", "Excel, Word"];

pub fn markdown(rows: &Rows) -> String {
    let line = |r: &Vec<String>| format!("| {} |\n", r.iter().map(|c| c.replace('|', "/")).collect::<Vec<_>>().join(" | "));
    let mut s = String::new();
    for (k, r) in rows.iter().enumerate() {
        s += &line(r);
        if k == 0 {
            s += &format!("|{}\n", " --- |".repeat(r.len()));
        }
    }
    s
}

/// A `tabular` with booktabs rules (\usepackage{booktabs}).
pub fn latex(rows: &Rows) -> String {
    // Formulas keep their indices: SiO$_{\mathrm{2}}$, FeO$^{\mathrm{T}}$.
    let cell = |c: &String| {
        let mut t = String::new();
        for (piece, k) in crate::theme::pieces(c) {
            match k {
                crate::theme::Script::Sub => t += &format!("$_{{\\mathrm{{{piece}}}}}$"),
                crate::theme::Script::Sup => t += &format!("$^{{\\mathrm{{{piece}}}}}$"),
                crate::theme::Script::Normal => {
                    for ch in piece.chars() {
                        match ch {
                            '%' | '&' | '#' | '_' | '$' | '{' | '}' => {
                                t.push('\\');
                                t.push(ch);
                            }
                            '\u{b1}' => t += "$\\pm$",
                            '\\' => t += "\\textbackslash{}",
                            '~' => t += "\\textasciitilde{}",
                            '^' => t += "\\textasciicircum{}",
                            _ => t.push(ch),
                        }
                    }
                }
            }
        }
        t
    };
    let cols = rows.first().map_or(0, |r| r.len());
    let mut s = format!("\\begin{{tabular}}{{l{}}}\n\\toprule\n", "c".repeat(cols.saturating_sub(1)));
    for (k, r) in rows.iter().enumerate() {
        s += &format!("{} \\\\\n", r.iter().map(cell).collect::<Vec<_>>().join(" & "));
        if k == 0 {
            s += "\\midrule\n";
        }
    }
    s + "\\bottomrule\n\\end{tabular}\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_of_the_synthetic_example() {
        let mut app = crate::App::default();
        app.example();
        let p = &mut app.doc.project;
        let mut sd = [0.0; N];
        sd[0] = 0.25;
        p.phases[1].sd = Some(sd);
        let ph = phases(p);
        // SiO2, FeOT and MgO only, then the total, Mg# and the mineral names; the olivine column carries its SD.
        assert_eq!((ph.len(), ph[1][0].as_str(), ph[1][1].as_str(), ph[1][2].as_str()), (7, "SiO2", "60.00", "40.00 \u{b1} 0.25"));
        assert!(ph[6][2].starts_with("forsterite (Fo "), "{:?}", ph[6]);
        let md = markdown(&ph);
        assert!(md.starts_with("| wt.%, mean \u{b1} 1 SD | Melt | Olivine |\n| --- | --- | --- |\n| SiO2 | 60.00 | 40.00 \u{b1} 0.25 |"));
        assert!(super::latex(&ph).contains("SiO$_{\\mathrm{2}}$ & 60.00 & 40.00 $\\pm$ 0.25 \\\\"));
        let tex = latex(&ph);
        assert!(tex.contains("wt.\\%, mean $\\pm$ 1 SD & Melt & Olivine \\\\\n\\midrule") && tex.contains("40.00 $\\pm$ 0.25"));
        assert!(tsv(&ph).starts_with("wt.%, mean \u{b1} 1 SD\tMelt\tOlivine\nSiO2\t60.00\t40.00 \u{b1} 0.25\n"));
        let s = summary(p, &mb_core::project::run(p, false));
        assert_eq!((s[1][1].as_str(), s[2][1].as_str(), s[3][1].as_str(), s[5][1].as_str()), ("0.600", "0.360", "0.960", "23.3"));
        // Characters that LaTeX would take as commands.
        assert!(latex(&vec![vec!["Px_{core} $1 a\\b".into()]]).contains("$1") && latex(&vec![vec!["a{b}$c\\d".into()]]).contains("a\\{b\\}\\$c\\textbackslash{}d"));
        // The Methods paragraph names the version, the phases with their analyses and the Fe deficit.
        let m = methods(p, &mb_core::project::run(p, false), 2);
        assert!(m.contains(env!("CARGO_PKG_VERSION")) && m.contains("Melt (") && m.contains("deficit") && m.contains("23.3 %") && !m.contains("Monte Carlo") && m.contains("2 further analyses"), "{m}");
        // Monte Carlo: the paragraph says whether the starting composition varied.
        let m = methods(p, &mb_core::project::run(p, true), 0);
        assert!(m.contains("95 % interval") && m.contains("starting composition was held fixed"), "{m}");
        p.charge.materials[0].sd[0] = 0.3;
        let m = methods(p, &mb_core::project::run(p, true), 0);
        assert!(m.contains("starting composition and weighed masses varied"), "{m}");
        // A value typed over a mean loses its SD and is marked.
        p.phases[1].spots = vec![p.phases[1].phase.comp; 3];
        p.phases[1].phase.comp[0] = 41.0;
        let ph = phases(p);
        assert_eq!((ph[0][2].as_str(), ph[1][2].as_str()), ("Olivine (n = 3; edited by hand)", "41.00"));
    }
}
