//! The commands that print instead of opening the window: `run`, `import`, `--help`, `--version`.
//! A mistake (a missing file, a project that does not read) prints one line and exits with code 1.
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>
use crate::*;

const HELP: &str = "\
Modalyx: phase modes and the apparent Fe deficit from microprobe analyses of experimental charges.

Usage:
  modalyx                                   opens the window
  modalyx <project.json | folder>           opens the window with the project or session folder
  modalyx <folder> --images                 the same, starting on the Images page
  modalyx-cli run <project.json> [--mc] [--xlsx out.xlsx]
                                            prints the full report as CSV (--mc adds the Monte Carlo
                                            calculation; --xlsx also writes the Excel workbook)
  modalyx-cli import <folder | table.csv | table.xlsx> [--xlsx out.xlsx]
                                            lists every analysis with its suggested phase, mineral name,
                                            formula check, beam diameter, total rule and Mg number (--xlsx accepts every first suggestion, builds
                                            the means and writes the workbook)
  modalyx-cli series <project.json | runs.modalyx-series> ... [--xlsx out.xlsx]
                                            prints the run series table as CSV: one row per run with
                                            P, T, duration, Fe deficit, sum of yields, RMSE and modes
                                            (--xlsx also writes the workbook: table, phases, Thermobar)
  modalyx-cli --version                     prints the version
  modalyx-cli --help                        prints this text

Manual: https://modalyx-geo.vercel.app/manual.html";

/// Exit code of a command-line call, or None when the arguments ask for the window.
pub fn run(args: &[String]) -> Option<i32> {
    let result = match args.get(1).map(String::as_str) {
        Some("-h" | "--help" | "help") => {
            println!("{HELP}");
            Ok(())
        }
        Some("-V" | "--version") => {
            println!("modalyx {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some("run") => report(args),
        Some("import") => import(args),
        Some("series") => series(args),
        _ => return None,
    };
    Some(match result {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("modalyx: {e}");
            1
        }
    })
}

/// Prints a table. A reader that has seen enough (`| head`) closes the pipe, which is no error.
fn say(text: &str) {
    use std::io::Write as _;
    let mut out = std::io::stdout().lock();
    let _ = out.write_all(text.as_bytes()).and_then(|_| out.flush());
}

/// The one file a command works on. Two are often one path with a space in it.
fn only<'a>(files: &[&'a String], missing: &str) -> Result<&'a String, String> {
    match files {
        [] => Err(missing.into()),
        [f] => Ok(f),
        more => Err(format!("one path is expected, not {}: put a path with spaces in quotes ({})", more.len(), more.iter().map(|f| f.as_str()).collect::<Vec<_>>().join(", "))),
    }
}

/// The file named after `--xlsx`, if given; an error if the flag has no file after it.
fn xlsx_out(args: &[String]) -> Result<Option<&String>, String> {
    match args.iter().position(|a| a == "--xlsx") {
        None => Ok(None),
        Some(i) => args.get(i + 1).filter(|f| !f.starts_with("--")).map(Some).ok_or_else(|| "--xlsx needs a file name, for example --xlsx out.xlsx".into()),
    }
}

/// The files of a command, wherever its options stand; an option it does not have is an error.
fn files<'a>(args: &'a [String], options: &[&str]) -> Result<Vec<&'a String>, String> {
    let mut out = vec![];
    let mut rest = args[2..].iter();
    while let Some(a) = rest.next() {
        match a.as_str() {
            "--xlsx" => {
                rest.next();
            }
            o if o.starts_with("--") && !options.contains(&o) => return Err(format!("{o} is not an option of {}; see modalyx-cli --help", args[1])),
            o if o.starts_with("--") => {}
            _ => out.push(a),
        }
    }
    Ok(out)
}

fn write_xlsx(out: &str, doc: &Doc, r: &Results) -> Result<(), String> {
    let bytes = xlsx::workbook(doc, r).map_err(|e| format!("Excel export failed: {e}"))?;
    crate::io::replace_file(std::path::Path::new(out), &bytes).map_err(|e| format!("cannot write {out}: {e}"))
}

fn report(args: &[String]) -> Result<(), String> {
    let out = xlsx_out(args)?;
    let files = files(args, &["--mc"])?;
    let path = only(&files, "run needs a project file: modalyx-cli run project.json")?;
    let body = std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let mut doc: Doc = serde_json::from_str(&body).map_err(|e| format!("{path} is not a Modalyx project file: {e}"))?;
    // The same repairs of older projects as in the window.
    rehint(&mut doc);
    let r = project::run(&doc.project, args.iter().any(|a| a == "--mc"));
    if let Some(out) = out {
        write_xlsx(out, &doc, &r)?;
    }
    say(&project::csv(crate::spots::report_rows(&doc, &r)));
    Ok(())
}

/// Batch listing of a session folder with the RockMin ID suggestion and total rule per analysis.
fn import(args: &[String]) -> Result<(), String> {
    let files = files(args, &[])?;
    let path = only(&files, "import needs a session folder or a table: modalyx-cli import folder")?;
    let dir = std::path::Path::new(path);
    let out = xlsx_out(args)?;
    let (mut spots, mut images) = (vec![], vec![]);
    if dir.is_dir() {
        read_folder(dir, &mut spots, &mut images);
    } else {
        // A table, as the window opens it.
        let p = crate::io::table_preview(path, &std::fs::read(dir).map_err(|e| format!("cannot read {path}: {e}"))?)?;
        for (name, role) in &p.cols {
            eprintln!("{name}: {}", if role.is_empty() { "not read" } else { role });
        }
        spots = p.spots;
    }
    if spots.is_empty() {
        return Err(format!("no analyses found in {} (JEOL .qnt or summary .txt files)", dir.display()));
    }
    eprintln!("{} BSE images with calibration", images.len());
    // `--xlsx out.xlsx`: accept the first suggestion of every analysis, build phase means, write the workbook.
    if let Some(out) = out {
        let mut app = App::default();
        app.add_spots(spots.clone());
        app.add_images(images);
        for r in &mut app.doc.spots {
            if let Some(h) = r.hint.first().map(|h| h.0.clone()) {
                assign(r, &h);
            }
        }
        app.build_means();
        write_xlsx(out, &app.doc, &project::run(&app.doc.project, false))?;
    }
    let head = "sample,no,total,suggested,mineral,formula_check,beam_um,total_rule,mg_number,evidence".split(',').map(String::from).collect();
    let mut rows: Vec<Vec<String>> = vec![head];
    for s in &spots {
        let h = hints(s);
        let (choice, why) = h.first().cloned().unwrap_or_default();
        rows.push(vec![
            s.sample.clone(),
            s.no.to_string(),
            format!("{:.3}", s.total),
            choice.clone(),
            mb_core::mineral::name(&choice, &s.comp()).unwrap_or_default(),
            s.unread_note().into_iter().chain(mb_core::mineral::warning(&choice, &s.comp())).collect::<Vec<_>>().join("; "),
            s.beam_um.map_or(String::new(), |b| b.to_string()),
            qc::total_flag(&choice, s.total).label().to_string(),
            formula::mg_number(&s.comp()).map_or(String::new(), |m| format!("{m:.1}")),
            why,
        ]);
    }
    say(&project::csv(rows));
    Ok(())
}

/// The run series table of several projects or saved series, as the Run series page saves it.
fn series(args: &[String]) -> Result<(), String> {
    let out = xlsx_out(args)?;
    let files = files(args, &[])?;
    if files.is_empty() {
        return Err("series needs project files: modalyx-cli series run1.json run2.json".into());
    }
    let mut runs = vec![];
    for path in files {
        let body = std::fs::read(path).map_err(|e| format!("cannot read {path}: {e}"))?;
        runs.extend(series::runs_of(path, &body)?);
    }
    say(&series::csv(&runs));
    if let Some(out) = out {
        let bytes = series::workbook(&runs).map_err(|e| format!("Excel export failed: {e}"))?;
        crate::io::replace_file(std::path::Path::new(out), &bytes).map_err(|e| format!("cannot write {out}: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn mistakes_exit_with_code_1_and_the_window_is_left_alone() {
        assert_eq!(super::run(&args(&["modalyx"])), None);
        assert_eq!(super::run(&args(&["modalyx", "project.json"])), None);
        assert_eq!(super::run(&args(&["modalyx", "--version"])), Some(0));
        assert_eq!(super::run(&args(&["modalyx", "run"])), Some(1));
        assert_eq!(super::run(&args(&["modalyx", "run", "no-such-file.json"])), Some(1));
        assert_eq!(super::run(&args(&["modalyx", "run", "Cargo.toml"])), Some(1));
        assert_eq!(super::run(&args(&["modalyx", "import", "no-such-folder"])), Some(1));
        assert_eq!(super::run(&args(&["modalyx", "import", "src"])), Some(1));
        assert_eq!(super::run(&args(&["modalyx", "series"])), Some(1));
        assert_eq!(super::run(&args(&["modalyx", "series", "Cargo.toml"])), Some(1));
        assert!(super::xlsx_out(&args(&["modalyx", "run", "p.json", "--xlsx"])).is_err());
        // Options may stand before the file; one that does not exist is told.
        assert_eq!(super::files(&args(&["modalyx", "run", "--mc", "--xlsx", "o.xlsx", "p.json"]), &["--mc"]), Ok(vec![&"p.json".to_string()]));
        assert!(super::files(&args(&["modalyx", "run", "p.json", "--xslx"]), &["--mc"]).is_err());
        assert!(super::xlsx_out(&args(&["modalyx", "run", "p.json", "--xlsx", "--mc"])).is_err());
        // A path with a space and no quotes arrives as two.
        let two = args(&["modalyx", "run", "My", "project.json"]);
        assert!(super::only(&super::files(&two, &[]).unwrap(), "").is_err_and(|e| e.contains("quotes")));
    }
}
