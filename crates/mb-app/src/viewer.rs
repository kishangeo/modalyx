//! BSE image viewer: numbered analysis points on the original image, with the
//! evidence for each point-image association.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use crate::{assign, charts, svg, App, Doc, Ruler};
use eframe::egui;
use mb_core::bse::{Image, Status};
use mb_core::{comp, qc};

const LINKED: egui::Color32 = egui::Color32::from_rgb(90, 230, 110);
const IN_FIELD: egui::Color32 = egui::Color32::from_rgb(255, 215, 60);
const OTHER: egui::Color32 = egui::Color32::from_rgb(150, 160, 175);

/// Path of the built-in demo image.
pub const DEMO: &str = "demo:image001.png";

/// Path prefix of the pictures of a session folder read in the browser: they live in memory.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub const KEPT: &str = "browser:";

thread_local! {
    static PICTURES: std::cell::RefCell<std::collections::HashMap<String, Vec<u8>>> = Default::default();
}

/// Keep a picture in memory under `path`, for `load`.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub fn keep(path: &str, bytes: Vec<u8>) {
    PICTURES.with(|m| m.borrow_mut().insert(path.to_string(), bytes));
}

/// The picture as RGBA pixels.
fn load(path: &str) -> Result<([usize; 2], Vec<u8>), String> {
    let bytes = if path == DEMO {
        include_bytes!("../../../examples/demo_session/image001.png").to_vec()
    } else if let Some(b) = PICTURES.with(|m| m.borrow().get(path).cloned()) {
        b
    } else {
        std::fs::read(path).map_err(|e| format!("Cannot show {path}: {e}"))?
    };
    match image::load_from_memory(&bytes) {
        Ok(im) => {
            let im = im.to_rgba8();
            Ok(([im.width() as usize, im.height() as usize], im.into_raw()))
        }
        // JEOL saves its photos as 8-bit palette TIFF, which the `image` crate does not read.
        Err(e) => palette_tiff(&bytes).ok_or(format!("Cannot show {path}: {e}")),
    }
}

/// Display levels: out = (in - 128) x contrast + 128 + brightness. The file is not changed.
fn levels(rgba: &[u8], bright: f32, contrast: f32) -> Vec<u8> {
    let lut: Vec<u8> = (0..256).map(|v| ((v as f32 - 128.0) * contrast + 128.0 + bright).clamp(0.0, 255.0) as u8).collect();
    rgba.as_chunks::<4>().0.iter().flat_map(|p| [lut[p[0] as usize], lut[p[1] as usize], lut[p[2] as usize], p[3]]).collect()
}

/// Brightness and contrast that stretch the 1st to 99th percentile of the grey values over the full range.
fn auto_levels(rgba: &[u8]) -> (f32, f32) {
    let mut hist = [0usize; 256];
    for p in rgba.as_chunks::<4>().0 {
        hist[p[0] as usize] += 1;
    }
    let n = rgba.len() / 4;
    let at = |frac: f64| {
        let mut seen = 0;
        hist.iter().position(|h| { seen += h; seen as f64 >= frac * n as f64 }).unwrap_or(255) as f32
    };
    let (lo, hi) = (at(0.01), at(0.99));
    let contrast = (255.0 / (hi - lo).max(1.0)).clamp(0.2, 8.0);
    (-128.0 - (lo - 128.0) * contrast, contrast)
}

fn texture(ctx: &egui::Context, path: &str, size: [usize; 2], rgba: &[u8], bright: f32, contrast: f32) -> egui::TextureHandle {
    ctx.load_texture(path, egui::ColorImage::from_rgba_unmultiplied(size, &levels(rgba, bright, contrast)), egui::TextureOptions::LINEAR)
}

/// Shape as well as colour tells the evidence apart: circle = linked, triangle = in field only, square = other date.
fn marker(painter: &egui::Painter, pos: egui::Pos2, r: f32, stroke: egui::Stroke, st: Status) {
    let at = |dx: f32, dy: f32| pos + r * egui::vec2(dx, dy);
    match st {
        Status::InField => {
            painter.add(egui::Shape::closed_line(vec![at(0.0, -1.25), at(1.1, 0.85), at(-1.1, 0.85)], stroke));
        }
        Status::OtherDate => {
            painter.add(egui::Shape::closed_line(vec![at(-1.0, -1.0), at(1.0, -1.0), at(1.0, 1.0), at(-1.0, 1.0)], stroke));
        }
        _ => {
            painter.circle_stroke(pos, r, stroke);
        }
    }
}

/// A 1-2-5 length near `target` micrometres, and its label.
fn scale_length(target: f64) -> (f64, String) {
    let pow = 10f64.powf(target.max(1e-9).log10().floor());
    let len = [5.0, 2.0, 1.0].into_iter().map(|m| m * pow).find(|l| *l <= target).unwrap_or(pow);
    (len, if len >= 1000.0 { format!("{} mm", len / 1000.0) } else { format!("{len} \u{b5}m") })
}

/// True when `p` lies inside the closed outline `poly` (even-odd rule).
fn inside(poly: &[egui::Vec2], p: egui::Vec2) -> bool {
    let mut c = false;
    for (a, b) in poly.iter().zip(poly.iter().cycle().skip(1)) {
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            c = !c;
        }
    }
    c
}

fn length_label(um: f64) -> String {
    if um >= 1000.0 { format!("{:.3} mm", um / 1000.0) } else { format!("{um:.1} \u{b5}m") }
}

/// Uncompressed 8-bit palette or greyscale TIFF (first image only) to RGBA.
fn palette_tiff(b: &[u8]) -> Option<([usize; 2], Vec<u8>)> {
    let le = match b.get(..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let u16_ = |o: usize| b.get(o..o + 2).map(|v| if le { u16::from_le_bytes([v[0], v[1]]) } else { u16::from_be_bytes([v[0], v[1]]) } as usize);
    let u32_ = |o: usize| {
        b.get(o..o + 4).map(|v| if le { u32::from_le_bytes([v[0], v[1], v[2], v[3]]) } else { u32::from_be_bytes([v[0], v[1], v[2], v[3]]) } as usize)
    };
    let ifd = u32_(4)?;
    // Values of one tag: SHORT (3) or LONG (4), inline when they fit in four bytes.
    let values = |tag: usize| -> Option<Vec<usize>> {
        (0..u16_(ifd)?).map(|k| ifd + 2 + 12 * k).find(|&e| u16_(e) == Some(tag)).and_then(|e| {
            let (ty, n) = (u16_(e + 2)?, u32_(e + 4)?);
            let w = if ty == 3 { 2 } else { 4 };
            let at = if n * w <= 4 { e + 8 } else { u32_(e + 8)? };
            (0..n).map(|k| if ty == 3 { u16_(at + 2 * k) } else { u32_(at + 4 * k) }).collect()
        })
    };
    let one = |tag: usize, default: usize| values(tag).and_then(|v| v.first().copied()).unwrap_or(default);
    let (w, h) = (one(256, 0), one(257, 0));
    if w == 0 || h == 0 || one(258, 1) != 8 || one(259, 1) != 1 || one(277, 1) != 1 {
        return None;
    }
    let mut idx = Vec::with_capacity(w * h);
    for (o, n) in values(273)?.into_iter().zip(values(279)?) {
        idx.extend_from_slice(b.get(o..o + n)?);
    }
    if idx.len() < w * h {
        return None;
    }
    let map = values(320).filter(|m| m.len() == 768);
    let mut rgba = Vec::with_capacity(w * h * 4);
    for &i in &idx[..w * h] {
        let i = i as usize;
        match &map {
            Some(m) => rgba.extend([(m[i] >> 8) as u8, (m[256 + i] >> 8) as u8, (m[512 + i] >> 8) as u8, 255]),
            None => rgba.extend([i as u8, i as u8, i as u8, 255]),
        }
    }
    Some(([w, h], rgba))
}

/// Take analyses off image `image` (removed = true) or put removed ones back. The analyses stay in the
/// project and on every other image; a "belongs here" verdict is left alone when restoring.
fn set_removed(decisions: &mut Vec<crate::Decision>, ids: impl IntoIterator<Item = String>, image: &str, removed: bool) {
    for id in ids {
        let at = decisions.iter().position(|d| d.spot == id && d.image == image);
        match (at, removed) {
            (Some(k), true) => decisions[k].confirmed = false,
            (None, true) => decisions.push(crate::Decision { spot: id, image: image.to_string(), confirmed: false, reason: String::new() }),
            (Some(k), false) if !decisions[k].confirmed => {
                decisions.remove(k);
            }
            _ => {}
        }
    }
}

/// The analyses drawn on `im`: index, place as fractions of the calibrated frame, evidence and the user's verdict.
/// Rejected points are left out (unless selected). With `linked_only` so are unlinked ones the user has not confirmed,
/// except on an image no position file names points for: it shows the points of its own session.
fn visible(doc: &Doc, im: &Image, linked_only: bool, sel: Option<usize>) -> Vec<(usize, [f64; 2], Status, Option<bool>)> {
    let status: Vec<Status> = doc.spots.iter().map(|r| im.status(&r.spot)).collect();
    let session = !linked_only || !status.contains(&Status::LinkedInField);
    doc.spots
        .iter()
        .enumerate()
        .filter_map(|(i, r)| {
            let st = status[i];
            let id = r.spot.id();
            let verdict = doc.decisions.iter().find(|d| d.spot == id && d.image == im.name).map(|d| d.confirmed);
            let show = match st {
                _ if verdict == Some(false) && sel != Some(i) => false,
                Status::LinkedInField => true,
                Status::InField => session || verdict == Some(true),
                Status::OtherDate => !linked_only || verdict == Some(true),
                _ => false,
            };
            Some((i, im.place(&r.spot).filter(|_| show)?, st, verdict))
        })
        .collect()
}

fn colour(st: Status) -> egui::Color32 {
    match st {
        Status::LinkedInField => LINKED,
        Status::InField => IN_FIELD,
        _ => OTHER,
    }
}

/// Micrometres per picture pixel: the calibrated pixel size times frame width over picture width.
fn um_per_pixel(im: &Image, picture_width: f64) -> f64 {
    im.pixel_um * im.full[0] / picture_width
}

/// The picture with everything the viewer draws on it, as a drawing: the photo (with the display levels),
/// analysis points and numbers, scale bar, measured distances and a legend strip under the photo.
/// Vector marks stay sharp at any size; the photo keeps its own pixels. With `by_phase` the marks take the
/// colour of their phase, as on screen, and the legend names the phases.
fn annotated(doc: &Doc, im: &Image, size: [usize; 2], rgba: Vec<u8>, linked_only: bool, by_phase: bool) -> Result<String, String> {
    use std::fmt::Write as _;
    let (w, h) = (size[0] as f64, size[1] as f64);
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_raw(size[0] as u32, size[1] as u32, rgba).ok_or("picture size")?.write_to(&mut png, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    // All sizes follow the picture: u is one thousandth of its width.
    let u = (w / 1000.0).max(0.5);
    let shown = visible(doc, im, linked_only, None);
    let phases = by_phase.then(|| crate::spots::phase_colors(&doc.spots, true));
    // Legend: only the phases and the kinds of point that are on the picture, in as many rows as the width needs.
    let grey = egui::Color32::from_rgb(0x55, 0x55, 0x55);
    let mut items: Vec<(Option<Status>, egui::Color32, String)> = phases.iter().flatten().filter(|q| shown.iter().any(|p| doc.spots[p.0].phase == q.0)).map(|q| (None, q.1, q.0.clone())).collect();
    for (st, text) in [(Status::LinkedInField, "linked by the position file"), (Status::InField, "inside the field only"), (Status::OtherDate, "in the field, other session")] {
        if shown.iter().any(|p| p.2 == st) {
            items.push((Some(st), if by_phase { grey } else { colour(st) }, text.into()));
        }
    }
    let caption = format!("{}  x{}", crate::file_name(&im.name), im.mag);
    let widths: Vec<f64> = items.iter().map(|i| (if i.0.is_some() { 24.0 } else { 22.0 } + 7.6 * i.2.len() as f64) * u).collect();
    let rows = legend_rows(&widths, 20.0 * u, w - (30.0 + 7.6 * caption.len() as f64) * u, w - 20.0 * u);
    let strip = 58.0 * u + 26.0 * u * (rows.len() - 1) as f64;
    let frame_h = (w * im.full[1] / im.full[0]).min(h);
    let font = "font-family=\"Arial, Helvetica, sans-serif\"";
    let mut s = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"{w}\" height=\"{0}\" viewBox=\"0 0 {w} {0}\"><rect width=\"{w}\" height=\"{0}\" fill=\"#ffffff\"/><image width=\"{w}\" height=\"{h}\" xlink:href=\"data:image/png;base64,{1}\"/>",
        h + strip,
        svg::b64(&png.into_inner())
    );
    let hexc = |c: egui::Color32| svg::hex([c.r(), c.g(), c.b()]);
    let colour_of = |i: usize, st: Status| phases.as_ref().and_then(|p| p.iter().find(|q| q.0 == doc.spots[i].phase)).map_or(colour(st), |q| q.1);
    let mark = |s: &mut String, x: f64, y: f64, r: f64, st: Status, col: egui::Color32| {
        let style = format!("fill=\"none\" stroke=\"{}\" stroke-width=\"{:.2}\"", hexc(col), 1.8 * u);
        let _ = match st {
            Status::InField => write!(s, "<polygon points=\"{:.1},{:.1} {:.1},{:.1} {:.1},{:.1}\" {style}/>", x, y - 1.25 * r, x + 1.1 * r, y + 0.85 * r, x - 1.1 * r, y + 0.85 * r),
            Status::OtherDate => write!(s, "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" {style}/>", x - r, y - r, 2.0 * r, 2.0 * r),
            _ => write!(s, "<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"{r:.1}\" {style}/>"),
        };
    };
    for (i, [fu, fv], st, verdict) in &shown {
        let (x, y) = (fu * w, fv * frame_h);
        if *verdict == Some(true) {
            let _ = write!(s, "<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"{:.1}\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"{:.2}\"/>", 11.0 * u, 1.5 * u);
        }
        mark(&mut s, x, y, 6.0 * u, *st, colour_of(*i, *st));
        let _ = write!(s, "<text x=\"{:.1}\" y=\"{:.1}\" {font} font-size=\"{:.1}\" fill=\"{}\" stroke=\"#000000\" stroke-width=\"{:.2}\" paint-order=\"stroke\">{}</text>", x + 8.0 * u, y - 6.0 * u, 15.0 * u, hexc(colour_of(*i, *st)), 2.5 * u, doc.spots[*i].spot.no);
    }
    let um = um_per_pixel(im, w);
    if um.is_finite() && um > 0.0 {
        let (len, label) = scale_length(0.16 * w * um);
        let (bar, x, y) = (len / um, 22.0 * u, frame_h - 20.0 * u);
        let _ = write!(s, "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\"{:.1}\" fill=\"#000000\" fill-opacity=\"0.67\"/>", x - 10.0 * u, y - 30.0 * u, bar + 20.0 * u, 40.0 * u, 4.0 * u);
        let _ = write!(s, "<line x1=\"{x:.1}\" x2=\"{:.1}\" y1=\"{y:.1}\" y2=\"{y:.1}\" stroke=\"#ffffff\" stroke-width=\"{:.1}\"/>", x + bar, 4.0 * u);
        let _ = write!(s, "<text x=\"{:.1}\" y=\"{:.1}\" {font} font-size=\"{:.1}\" fill=\"#ffffff\" text-anchor=\"middle\">{}</text>", x + bar / 2.0, y - 8.0 * u, 16.0 * u, svg::esc(&label));
        for (k, r) in doc.rulers.iter().filter(|r| r.image == im.name).enumerate() {
            let len = ((r.b[0] - r.a[0]).hypot(r.b[1] - r.a[1])) as f64 * um;
            for (col, wd) in [("#000000", 5.0), ("#ffffff", 2.4)] {
                let _ = write!(s, "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\" stroke=\"{col}\" stroke-width=\"{:.2}\" stroke-linecap=\"round\"/>", r.a[0], r.a[1], r.b[0], r.b[1], wd * u);
            }
            let _ = write!(s, "<text x=\"{:.1}\" y=\"{:.1}\" {font} font-size=\"{:.1}\" fill=\"#ffffff\" stroke=\"#000000\" stroke-width=\"{:.2}\" paint-order=\"stroke\" text-anchor=\"middle\">{}: {}</text>", (r.a[0] + r.b[0]) as f64 / 2.0, (r.a[1] + r.b[1]) as f64 / 2.0 - 9.0 * u, 16.0 * u, 3.0 * u, k + 1, svg::esc(&length_label(len)));
        }
    }
    for (r, row) in rows.iter().enumerate() {
        let y = h + 29.0 * u + 26.0 * u * r as f64;
        for &(x, k) in row {
            let (st, col, text) = &items[k];
            match st {
                Some(st) => mark(&mut s, x, y, 6.0 * u, *st, *col),
                None => drop(write!(s, "<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"{:.1}\" fill=\"{}\"/>", 5.0 * u, hexc(*col))),
            }
            let _ = write!(s, "<text x=\"{:.1}\" y=\"{:.1}\" {font} font-size=\"{:.1}\" fill=\"#111111\">{}</text>", x + if st.is_some() { 12.0 } else { 10.0 } * u, y + 5.0 * u, 15.0 * u, svg::esc(text));
        }
    }
    let _ = write!(s, "<text x=\"{:.1}\" y=\"{:.1}\" {font} font-size=\"{:.1}\" fill=\"#111111\" text-anchor=\"end\">{}</text>", w - 16.0 * u, h + 34.0 * u, 15.0 * u, svg::esc(&caption));
    Ok(s + "</svg>")
}

/// Legend entries of these widths in rows: each row starts at `start`; the first ends at `first` (the image
/// name sits to its right), the others at `rest`. Returns the left edge and index of each entry, row by row.
fn legend_rows(widths: &[f64], start: f64, first: f64, rest: f64) -> Vec<Vec<(f64, usize)>> {
    let mut rows = vec![vec![]];
    let mut x = start;
    for (k, wd) in widths.iter().enumerate() {
        let end = if rows.len() == 1 { first } else { rest };
        if x + wd > end && x > start {
            rows.push(vec![]);
            x = start;
        }
        rows.last_mut().expect("a row").push((x, k));
        x += wd;
    }
    rows
}

fn count(im: &Image, doc: &Doc, st: Status) -> usize {
    doc.spots.iter().filter(|r| im.status(&r.spot) == st).count()
}

impl App {
    pub(crate) fn ui_images(&mut self, ui: &mut egui::Ui) {
        if self.doc.images.is_empty() {
            ui.label("No images yet. \"Import JEOL session folder\" on the Analyses page also collects every BSE image that has a JEOL sidecar (.txt) with a stage position, its .ipr calibration and its *_PosInfo.xml point list.");
            ui.label("Imported a table from another instrument? Then this step is optional: the images only help to check where each point sits, and the balance does not need them.");
            return;
        }
        self.img = self.img.min(self.doc.images.len() - 1);
        let describe = |im: &Image, doc: &Doc| {
            format!("{}   x{}   {} linked, {} more in field", im.name, im.mag, count(im, doc, Status::LinkedInField), count(im, doc, Status::InField))
        };
        egui::ScrollArea::horizontal().id_salt("image tools").show(ui, |ui| ui.horizontal_wrapped(|ui| {
            let current = describe(&self.doc.images[self.img], &self.doc);
            crate::theme::combo("image").selected_text(current).width(ui.available_width().min(520.0)).show_ui(ui, |ui| {
                for k in 0..self.doc.images.len() {
                    let label = describe(&self.doc.images[k], &self.doc);
                    crate::theme::pick(ui, &mut self.img, k, label);
                }
            });
            crate::theme::slider(ui, &mut self.zoom, 0.2..=4.0, false, None);
            ui.label("zoom");
            if ui.button("fit").on_hover_text("Show the whole image.").clicked() {
                self.fit = true;
            }
            let im = &mut self.doc.images[self.img];
            crate::theme::check(ui, &mut im.flip_x, "mirror X").on_hover_text("Default (JEOL JXA-8530F): image x runs against stage X.");
            crate::theme::check(ui, &mut im.flip_y, "mirror Y").on_hover_text("Default: image y runs with stage Y.");
            if im.rotation % 360.0 != 0.0 {
                let before = if im.ignore_rotation { 2 } else { im.reverse_rotation as u8 };
                let mut mode = before;
                ui.label(format!("  rotation {}\u{b0}", im.rotation));
                crate::theme::segmented(ui, &mut mode, &[
                    (0, "as recorded", ""),
                    (1, "reversed", "Apply the recorded scan rotation in the opposite sense."),
                    (2, "not applied", "Some sessions record a scan rotation the microscope did not apply. Modalyx finds them from the calibration files and the points; \
                     this is the switch for one it missed (points that sit turned about the image centre). The choice is made for every image of the same day with the same recorded rotation."),
                ]);
                if mode != before {
                    let (rot, day) = (im.rotation, im.time.get(..10).unwrap_or("").to_string());
                    for o in self.doc.images.iter_mut().filter(|o| o.rotation == rot && o.time.get(..10).unwrap_or("") == day) {
                        (o.reverse_rotation, o.ignore_rotation, o.settled) = (mode == 1, mode == 2, true);
                    }
                }
            }
            crate::theme::check(ui, &mut self.linked_only, "linked points only").on_hover_text("Shows the points this image's position file names, where the instrument marked them. An image that names none shows the points of its own session that fall in its field. Untick to see every analysis whose stage position falls in the field, other sessions included.");
            crate::theme::check(ui, &mut self.by_phase, "colour by phase").on_hover_text("Colours the points by the phase they are named as, so a point named olivine that sits on glass stands out. The shape still tells how the point was placed: circle linked, triangle in the field, square another day.");
            // Stray points: yellow and grey ones you have not judged. Removing hides them on this image only.
            let here = self.doc.images[self.img].name.clone();
            let im = &self.doc.images[self.img];
            let stray: Vec<String> = visible(&self.doc, im, self.linked_only, None).iter().filter(|p| matches!(p.2, Status::InField | Status::OtherDate) && p.3.is_none()).map(|p| self.doc.spots[p.0].spot.id()).collect();
            let removed: Vec<String> = self.doc.decisions.iter().filter(|d| d.image == here && !d.confirmed).map(|d| d.spot.clone()).collect();
            if !stray.is_empty()
                && ui
                    .button(format!("remove stray points ({})", stray.len()))
                    .on_hover_text("Takes the yellow and grey points you have not confirmed off this image. The analyses stay in the project and on the other images. Ctrl+Z or restore brings them back.")
                    .clicked()
            {
                self.status = format!("{} stray points removed from {here}.", stray.len());
                set_removed(&mut self.doc.decisions, stray, &here, true);
            }
            if !removed.is_empty() && ui.button(format!("restore removed ({})", removed.len())).on_hover_text("Shows the points you removed from this image again.").clicked() {
                set_removed(&mut self.doc.decisions, removed, &here, false);
            }
            ui.label("  tool");
            crate::theme::segmented(ui, &mut self.tool, &[
                (0, "pick", "Click a point to see its analysis."),
                (1, "ruler", "Drag on the image to measure a distance."),
                (2, "lasso", "Drag around points to select their analyses; Ctrl or Shift adds to the selection."),
            ]);
            let name = self.doc.images[self.img].name.clone();
            if self.doc.rulers.iter().any(|r| r.image == name) && crate::theme::link(ui, "clear rulers").on_hover_text("Removes the measured distances of this image. Up to three are kept per image; a fourth replaces the oldest.").clicked() {
                self.doc.rulers.retain(|r| r.image != name);
            }
            // Step through the analyses that stand apart from the others of their phase, on whichever image shows them.
            let flags = crate::spots::outlier_flags(&self.doc.spots);
            let odd: Vec<usize> = (0..flags.len()).filter(|&i| flags[i].is_some()).collect();
            if !odd.is_empty() {
                let open = odd.iter().filter(|&&i| self.doc.spots[i].include && self.doc.spots[i].reason.trim().is_empty()).count();
                ui.label(if open == odd.len() { format!("  outliers ({open})") } else { format!("  outliers ({}, {open} to review)", odd.len()) })
                    .on_hover_text("Analyses that stand apart from the others of their phase. To review: still included and without a Reason / note, as counted on the Analyses page.");
                let mut step = None;
                if crate::theme::link(ui, "\u{25c0} previous").clicked() {
                    step = Some(false);
                }
                if crate::theme::link(ui, "next \u{25b6}").clicked() {
                    step = Some(true);
                }
                if let Some(forward) = step {
                    let n = odd.len();
                    let k = match self.sel.and_then(|s| odd.iter().position(|&i| i == s)) {
                        Some(k) => (k + if forward { 1 } else { n - 1 }) % n,
                        None if forward => 0,
                        None => n - 1,
                    };
                    let i = odd[k];
                    (self.sel, self.anchor, self.picked) = (Some(i), Some(i), [i].into());
                    let spot = &self.doc.spots[i].spot;
                    let (oxide, z) = flags[i].unwrap_or_default();
                    let place = match mb_core::bse::best(&self.doc.images, spot) {
                        Some(im) => {
                            self.img = im;
                            ""
                        }
                        None => " It is on none of the images.",
                    };
                    self.status = format!("Outlier {} of {n}: {} ({} {z:+.1} modified z).{place}", k + 1, spot.id(), mb_core::comp::NAMES[oxide]);
                }
            }
            ui.label("Save annotated image:");
            for (label, vector) in [("SVG", true), ("PNG", false)] {
                if ui.button(label).on_hover_text("The whole image as shown here, whatever the zoom: points and numbers, scale bar, measured distances and a legend. SVG keeps the marks as vectors over the photo; PNG has the photo's own resolution.").clicked() {
                    let im = &self.doc.images[self.img];
                    let stem = crate::file_name(&im.name).rsplit_once('.').map_or(crate::file_name(&im.name), |x| x.0).to_string();
                    match self.pix.as_ref().ok_or("The picture is not loaded.".to_string()).and_then(|(size, rgba)| annotated(&self.doc, im, *size, levels(rgba, self.bright, self.contrast), self.linked_only, self.by_phase)) {
                        Ok(drawing) if vector => self.export = Some(charts::Export::Data(format!("{stem}_annotated.svg"), drawing)),
                        Ok(drawing) => self.export = Some(charts::Export::Png(format!("{stem}_annotated.png"), drawing, 1.0)),
                        Err(e) => self.status = e,
                    }
                }
            }
        }));
        // A row of their own: sliders do not wrap, and an overfull row would widen the whole page.
        egui::ScrollArea::horizontal().id_salt("image levels").show(ui, |ui| ui.horizontal(|ui| {
            let before = (self.bright, self.contrast);
            ui.label("brightness");
            crate::theme::slider(ui, &mut self.bright, -255.0..=255.0, false, Some(0));
            ui.label("contrast");
            crate::theme::slider(ui, &mut self.contrast, 0.2..=8.0, true, Some(2));
            if ui.button("auto").on_hover_text("Stretch the grey levels of this image over the full range. Display only: the file is not changed.").clicked() {
                if let Some((_, rgba)) = &self.pix {
                    (self.bright, self.contrast) = auto_levels(rgba);
                }
            }
            if ui.button("reset").clicked() {
                (self.bright, self.contrast) = (0.0, 1.0);
            }
            if before != (self.bright, self.contrast) {
                if let (Some((path, Ok(_))), Some((size, rgba))) = (&self.tex, &self.pix) {
                    let t = texture(ui.ctx(), path, *size, rgba, self.bright, self.contrast);
                    self.tex = Some((path.clone(), Ok(t)));
                }
            }
            if ui.available_width() > 240.0 {
                ui.weak("display only; the file is not changed");
            }
        }));
        let im = self.doc.images[self.img].clone();
        ui.label(format!(
            "{} {}; {:.4} \u{b5}m/pixel; scan rotation {}\u{b0}; centre X {:.4} Y {:.4} mm; position file names {} points.",
            im.signal, im.time, im.pixel_um, im.rotation + 0.0, im.stage[0], im.stage[1], im.links.len()
        ));
        ui.horizontal_wrapped(|ui| {
            // On the white page the marker colours are too pale to read as text: the same hues, darker.
            let dark = ui.visuals().dark_mode;
            let key = |c: egui::Color32| if dark { c } else { egui::Color32::from_rgb(c.r() / 2, c.g() / 2, c.b() / 2) };
            if self.by_phase {
                for (name, c) in crate::spots::phase_colors(&self.doc.spots, true) {
                    ui.colored_label(key(c), format!("\u{25cf} {name}"));
                }
                ui.label("circle: linked by the position file; triangle: in the field only; square: another day; white ring: confirmed by you");
            } else {
                ui.colored_label(key(LINKED), "green circle: named by this image's position file and inside the field");
                ui.colored_label(key(IN_FIELD), "yellow triangle: inside the calibrated field only (no acquisition link)");
                ui.colored_label(key(OTHER), "grey square: in the field by coordinates but analysed more than 12 h from the image");
                ui.label("white ring: confirmed by you");
            }
        });
        let warn = ui.visuals().warn_fg_color;
        let conflicts = count(&im, &self.doc, Status::LinkedOutside);
        if conflicts > 0 {
            ui.colored_label(warn, format!("{conflicts} points are named by the position file but fall outside the calibrated field: review the stage calibration or the link."));
        }
        if im.rotation % 360.0 != 0.0 && im.ignore_rotation {
            ui.label(format!("The recorded scan rotation of {}\u{b0} is not applied: the files of this session show the microscope did not turn the scan.", im.rotation));
        } else if im.rotation % 360.0 != 0.0 && !im.settled {
            ui.colored_label(warn, "Rotated scan: if the points sit turned about the centre (in the resin, off their grains), choose rotation \"not applied\" above.");
        }
        if self.tex.as_ref().map(|t| t.0.as_str()) != Some(im.path.as_str()) {
            let loaded = load(&im.path);
            self.tex = Some((im.path.clone(), loaded.as_ref().map(|(size, rgba)| texture(ui.ctx(), &im.path, *size, rgba, self.bright, self.contrast)).map_err(|e| e.clone())));
            self.pix = loaded.ok();
            self.fit = true;
            self.lasso.clear();
        }
        if self.tool == 2 || self.picked.len() > 1 {
            self.bulk_bar(ui, "Lasso: drag around points to select their analyses, then name, include, exclude or remove them together.");
            if !self.picked.is_empty() && ui.button(format!("Remove the {} selected from this image", self.picked.len())).on_hover_text("Delete key. The analyses stay in the project and on other images.").clicked() {
                let ids: Vec<String> = self.picked.iter().filter_map(|&i| self.doc.spots.get(i)).map(|r| r.spot.id()).collect();
                set_removed(&mut self.doc.decisions, ids, &im.name, true);
            }
        }
        ui.separator();

        let sel = self.sel.filter(|&i| i < self.doc.spots.len());
        // Delete takes the selected point (or the lasso selection) off this image, unless a text field has the keys.
        if !ui.ctx().wants_keyboard_input() && ui.input(|k| k.key_pressed(egui::Key::Delete)) {
            let ids: Vec<usize> = if self.picked.is_empty() { sel.into_iter().collect() } else { self.picked.iter().copied().collect() };
            let ids: Vec<String> = ids.into_iter().filter_map(|i| self.doc.spots.get(i)).map(|r| r.spot.id()).collect();
            if !ids.is_empty() {
                self.status = format!("{} removed from {}. Ctrl+Z brings it back.", ids.join(", "), im.name);
                set_removed(&mut self.doc.decisions, ids, &im.name, true);
            }
        }
        let mut goto = None;
        egui::SidePanel::right("spot").resizable(true).default_width(300.0).show_inside(ui, |ui| { egui::ScrollArea::vertical().show(ui, |ui| {
            let Some(i) = sel else {
                ui.label("Click a point to see the analysis and the evidence for its place on this image.");
                return;
            };
            let Doc { spots, images, decisions, .. } = &mut self.doc;
            let r = &mut spots[i];
            crate::theme::section(ui, &r.spot.id());
            ui.label(format!("{}\n{}\n{}", r.spot.comment, r.spot.time, r.spot.source));
            ui.label(format!("Total {:.2} wt.% ({})", r.spot.total, qc::total_flag(&r.phase, r.spot.total).label()));
            crate::theme::combo("viewer phase").selected_text(r.phase.clone()).width(200.0).show_ui(ui, |ui| {
                for (name, _) in qc::CHOICES {
                    if crate::theme::item(ui, r.phase == name, name).clicked() {
                        assign(r, name);
                    }
                }
            });
            if let Some((choice, why)) = r.hint.first().cloned() {
                ui.horizontal(|ui| {
                    ui.label(format!("Suggested: {choice}")).on_hover_text(why);
                    if r.phase != choice && crate::theme::link(ui, "use").clicked() {
                        assign(r, &choice);
                    }
                });
            }
            crate::theme::check(ui, &mut r.include, "Include in the phase mean");
            ui.add(egui::TextEdit::singleline(&mut r.reason).margin(egui::Margin::symmetric(6, 5)).hint_text("Reason / note").desired_width(220.0));
            ui.separator();
            ui.strong("On the image shown");
            let id = r.spot.id();
            let at = decisions.iter().position(|d| d.spot == id && d.image == im.name);
            let state = at.map(|k| decisions[k].confirmed);
            let mut set = None;
            ui.horizontal_wrapped(|ui| {
                if ui.add(egui::Button::new("Belongs here").selected(state == Some(true))).clicked() {
                    set = Some(Some(true));
                }
                if state == Some(false) {
                    if ui.button("Restore to this image").clicked() {
                        set = Some(None);
                    }
                } else if ui.button("Remove from this image").on_hover_text("Delete key. The analysis stays in the project and on other images.").clicked() {
                    set = Some(Some(false));
                }
                if state == Some(true) && crate::theme::link(ui, "clear").clicked() {
                    set = Some(None);
                }
            });
            match (set, at) {
                (Some(Some(v)), Some(k)) => decisions[k].confirmed = v,
                (Some(Some(v)), None) => decisions.push(crate::Decision { spot: id, image: im.name.clone(), confirmed: v, reason: String::new() }),
                (Some(None), Some(k)) => {
                    decisions.remove(k);
                }
                _ => {}
            }
            if let Some(d) = decisions.iter_mut().find(|d| d.spot == r.spot.id() && d.image == im.name) {
                ui.add(egui::TextEdit::singleline(&mut d.reason).margin(egui::Margin::symmetric(6, 5)).hint_text("Why (kept with the project)").desired_width(220.0));
            }
            ui.separator();
            egui::Grid::new("spot oxides").striped(true).show(ui, |ui| {
                for (k, v) in &r.spot.oxides {
                    ui.label(k);
                    ui.label(format!("{v:.3}"));
                    ui.end_row();
                }
            });
            ui.separator();
            ui.strong("Images");
            if let Some(p) = r.spot.stage {
                ui.label(format!("Stage X {:.4} Y {:.4} Z {:.4} mm", p[0], p[1], p[2]));
            }
            for (k, other) in images.iter().enumerate() {
                let st = other.status(&r.spot);
                if matches!(st, Status::Outside | Status::NoPosition) {
                    continue;
                }
                if ui.link(format!("{} x{}", other.name, other.mag)).on_hover_text(st.label()).clicked() {
                    goto = Some(k);
                }
                ui.weak(st.label());
            }
        }); });
        if let Some(k) = goto {
            self.img = k;
        }

        let Some((_, tex)) = &self.tex else { return };
        let tex = match tex {
            Ok(t) => t,
            Err(e) => {
                ui.colored_label(ui.visuals().error_fg_color, e);
                return;
            }
        };
        if self.fit {
            let (room, size) = (ui.available_size(), tex.size_vec2());
            self.zoom = (room.x / size.x).min(room.y / size.y).clamp(0.2, 4.0);
            self.fit = false;
        }
        let (tool, zoom) = (self.tool, self.zoom);
        let tex_w = tex.size_vec2().x as f64;
        // With a tool in hand a drag draws; it must not pan the image.
        egui::ScrollArea::both().drag_to_scroll(tool == 0).show(ui, |ui| {
            let (rect, resp) = ui.allocate_exact_size(tex.size_vec2() * zoom, if tool == 0 { egui::Sense::click() } else { egui::Sense::click_and_drag() });
            // Points drawn on this image, for the lasso.
            let mut drawn: Vec<(usize, egui::Pos2)> = vec![];
            let painter = ui.painter_at(rect);
            painter.image(tex.id(), rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
            // A photo with its label bar attached is taller than the calibrated frame: the frame is the top part.
            let frame_h = (rect.width() * (im.full[1] / im.full[0]) as f32).min(rect.height());
            let mut hit = None;
            let phases = self.by_phase.then(|| crate::spots::phase_colors(&self.doc.spots, true));
            for (i, [u, v], st, verdict) in visible(&self.doc, &im, self.linked_only, sel) {
                let r = &self.doc.spots[i];
                let col = phases.as_ref().and_then(|p| p.iter().find(|q| q.0 == r.phase)).map_or(colour(st), |q| q.1);
                let pos = rect.min + egui::vec2(u as f32 * rect.width(), v as f32 * frame_h);
                let chosen = sel == Some(i) || self.picked.contains(&i);
                drawn.push((i, pos));
                if verdict == Some(true) {
                    painter.circle_stroke(pos, 10.0, egui::Stroke::new(1.5_f32, egui::Color32::WHITE));
                }
                marker(&painter, pos, if chosen { 8.0 } else { 5.0 }, egui::Stroke::new(if chosen { 2.5_f32 } else { 1.5 }, col), st);
                painter.text(pos + egui::vec2(7.0, -5.0), egui::Align2::LEFT_BOTTOM, r.spot.no.to_string(), egui::FontId::proportional(13.0), col);
                if resp.hover_pos().is_some_and(|h| h.distance(pos) < 9.0) {
                    hit = Some((i, st));
                }
            }
            // Scale bar, kept in view at the lower left of the calibrated frame.
            let um_per_px = um_per_pixel(&im, rect.width() as f64);
            if um_per_px.is_finite() && um_per_px > 0.0 {
                let (len, label) = scale_length(140.0 * um_per_px);
                let w = (len / um_per_px) as f32;
                let vis = rect.intersect(ui.clip_rect());
                let a = egui::pos2(vis.left() + 18.0, vis.bottom().min(rect.top() + frame_h) - 16.0);
                painter.rect_filled(egui::Rect::from_min_max(a + egui::vec2(-8.0, -24.0), a + egui::vec2(w + 8.0, 8.0)), egui::CornerRadius::same(4), egui::Color32::from_black_alpha(170));
                painter.line_segment([a, a + egui::vec2(w, 0.0)], egui::Stroke::new(3.0_f32, egui::Color32::WHITE));
                painter.text(a + egui::vec2(w / 2.0, -4.0), egui::Align2::CENTER_BOTTOM, label, egui::FontId::proportional(13.0), egui::Color32::WHITE);
            }
            let to_img = |p: egui::Pos2| (p - rect.min) / zoom;
            let to_screen = |v: egui::Vec2| rect.min + v * zoom;
            let moving = tool != 0 && (resp.drag_started() || resp.dragged() || resp.drag_stopped());
            if let Some(p) = resp.interact_pointer_pos().or_else(|| ui.input(|i| i.pointer.latest_pos())).filter(|_| moving) {
                let p = to_img(p);
                if resp.drag_started() {
                    // The drag is recognised a few pixels after the press: start where the button went down.
                    let start = ui.input(|i| i.pointer.press_origin()).map_or(p, to_img);
                    if tool == 1 {
                        // Three distances per image: a fourth replaces the oldest.
                        let mine: Vec<usize> = (0..self.doc.rulers.len()).filter(|&k| self.doc.rulers[k].image == im.name).collect();
                        if mine.len() >= 3 {
                            self.doc.rulers.remove(mine[0]);
                        }
                        self.doc.rulers.push(Ruler { image: im.name.clone(), a: start.into(), b: p.into() });
                    } else {
                        self.lasso = vec![start];
                    }
                }
                if tool == 1 {
                    if let Some(r) = self.doc.rulers.iter_mut().rev().find(|r| r.image == im.name) {
                        r.b = p.into();
                    }
                } else if self.lasso.last() != Some(&p) {
                    self.lasso.push(p);
                }
            }
            if resp.drag_stopped() && tool == 2 {
                let outline = std::mem::take(&mut self.lasso);
                if outline.len() > 2 {
                    let found: Vec<usize> = drawn.iter().filter(|(_, pos)| inside(&outline, to_img(*pos))).map(|d| d.0).collect();
                    if !ui.input(|i| i.modifiers.command || i.modifiers.shift) {
                        self.picked.clear();
                    }
                    self.picked.extend(found.iter().copied());
                    self.anchor = found.first().copied().or(self.anchor);
                    self.sel = found.first().copied().or(self.sel);
                    self.status = format!("{} analyses inside the lasso; {} selected.", found.len(), self.picked.len());
                }
            }
            if self.lasso.len() > 1 {
                painter.add(egui::Shape::closed_line(self.lasso.iter().map(|v| to_screen(*v)).collect(), egui::Stroke::new(1.5_f32, egui::Color32::WHITE)));
            }
            for (k, r) in self.doc.rulers.iter().filter(|r| r.image == im.name).enumerate() {
                let (a, b) = (egui::Vec2::from(r.a), egui::Vec2::from(r.b));
                let um = (b - a).length() as f64 * um_per_pixel(&im, tex_w);
                let (a, b) = (to_screen(a), to_screen(b));
                painter.line_segment([a, b], egui::Stroke::new(4.0_f32, egui::Color32::from_black_alpha(170)));
                painter.line_segment([a, b], egui::Stroke::new(2.0_f32, egui::Color32::WHITE));
                for end in [a, b] {
                    painter.circle_filled(end, 3.5, egui::Color32::WHITE);
                }
                let mid = a + (b - a) / 2.0 + egui::vec2(0.0, -8.0);
                let label = painter.layout_no_wrap(format!("{}: {}", k + 1, length_label(um)), egui::FontId::proportional(14.0), egui::Color32::WHITE);
                let bg = egui::Rect::from_center_size(mid - egui::vec2(0.0, label.size().y / 2.0), label.size() + egui::vec2(10.0, 4.0));
                painter.rect_filled(bg, egui::CornerRadius::same(4), egui::Color32::from_black_alpha(190));
                painter.galley(bg.min + egui::vec2(5.0, 2.0), label, egui::Color32::WHITE);
            }
            if let Some((i, st)) = hit {
                let r = &self.doc.spots[i];
                if resp.clicked() {
                    // The same analysis becomes the selected row of the Analyses table.
                    (self.sel, self.anchor, self.picked) = (Some(i), Some(i), [i].into());
                }
                let c = r.spot.comp();
                let mg = mb_core::formula::mg_number(&c).map_or(String::new(), |m| format!(", Mg# {m:.1}"));
                let ox = [0, comp::MG, comp::FE].map(|k| format!("{} {:.2}", comp::NAMES[k], c[k])).join(", ");
                let text = format!("{}\n{}\ntotal {:.2} wt.%{mg}\n{ox}\n{}", r.spot.id(), r.phase, r.spot.total, st.label());
                resp.on_hover_text(crate::theme::sci(ui, &text));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remove_and_restore_on_one_image() {
        let mut d = vec![crate::Decision { spot: "a/1".into(), image: "im".into(), confirmed: true, reason: String::new() }];
        set_removed(&mut d, ["a/1".to_string(), "a/2".to_string()], "im", true);
        assert_eq!(d.iter().filter(|x| !x.confirmed).count(), 2);
        // Restoring drops the removals; a point confirmed again in between stays confirmed.
        d[0].confirmed = true;
        set_removed(&mut d, ["a/1".to_string(), "a/2".to_string()], "im", false);
        assert_eq!(d.len(), 1);
        assert!(d[0].confirmed);
    }

    /// The viewer driven without a window: one call is one frame with these pointer events.
    fn frame(ctx: &egui::Context, app: &mut App, events: Vec<egui::Event>) {
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0));
        let _ = ctx.run(egui::RawInput { screen_rect: Some(screen), events, ..Default::default() }, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| app.ui_images(ui));
        });
    }

    fn drag(ctx: &egui::Context, app: &mut App, path: &[(f32, f32)]) {
        let button = |p: (f32, f32), pressed| egui::Event::PointerButton { pos: p.into(), button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        frame(ctx, app, vec![egui::Event::PointerMoved(path[0].into())]);
        frame(ctx, app, vec![button(path[0], true)]);
        for p in &path[1..] {
            frame(ctx, app, vec![egui::Event::PointerMoved((*p).into())]);
        }
        frame(ctx, app, vec![button(path[path.len() - 1], false)]);
    }

    #[test]
    fn lasso_selects_and_ruler_measures() {
        let mut app = App::default();
        app.demo();
        let ctx = egui::Context::default();
        crate::theme::fonts(&ctx);
        app.tool = 2;
        frame(&ctx, &mut app, vec![]);
        frame(&ctx, &mut app, vec![]);
        // Around the lower part of the page: some of the 25 points, not all.
        drag(&ctx, &mut app, &[(30.0, 500.0), (30.0, 790.0), (900.0, 790.0), (900.0, 500.0)]);
        let n = app.picked.len();
        assert!(n > 0 && n < 25, "{n} picked; {}", app.status);
        assert!(app.lasso.is_empty() && app.status.contains("inside the lasso"));
        // A horizontal ruler: its length is the dragged distance in image pixels times the pixel size.
        app.tool = 1;
        frame(&ctx, &mut app, vec![]);
        drag(&ctx, &mut app, &[(100.0, 500.0), (200.0, 500.0), (300.0, 500.0)]);
        let r = app.doc.rulers.last().expect("ruler").clone();
        assert!(((r.b[0] - r.a[0]) - 200.0 / app.zoom).abs() < 0.5 && (r.b[1] - r.a[1]).abs() < 1e-3);
        // Three are kept per image: the fourth replaces the first.
        for y in [520.0, 540.0, 560.0] {
            drag(&ctx, &mut app, &[(100.0, y), (150.0, y), (200.0, y)]);
        }
        assert_eq!(app.doc.rulers.len(), 3);
        assert!(!app.doc.rulers.contains(&r));
        // The annotated picture: the photo, one mark and number per point shown, the scale bar, three distances and the legend.
        let im = app.doc.images[0].clone();
        let (size, rgba) = app.pix.clone().expect("picture");
        let n = visible(&app.doc, &im, false, None).len();
        assert!(n > 0);
        let s = annotated(&app.doc, &im, size, rgba.clone(), false, false).unwrap();
        assert!(s.contains("data:image/png;base64,iVBOR") && s.contains("\u{b5}m") && s.contains(">3: "));
        assert_eq!(s.matches("paint-order").count(), n + 3);
        // Coloured by phase: the legend names the phase of a point on the picture.
        let first = &app.doc.spots[visible(&app.doc, &im, false, None)[0].0].phase;
        let t = annotated(&app.doc, &im, size, rgba.clone(), false, true).unwrap();
        assert!(t.contains(&format!(">{}</text>", svg::esc(first))) && !s.contains(&format!(">{}</text>", svg::esc(first))), "{first}");
        let png = svg::png(&s, 1.0).unwrap();
        let out = image::load_from_memory(&png).unwrap();
        assert_eq!(out.width() as usize, size[0]);
        assert!(out.height() as usize > size[1]);
    }

    #[test]
    fn levels_and_scale_bar() {
        // Unchanged at brightness 0 and contrast 1; alpha is never touched.
        assert_eq!(levels(&[10, 128, 250, 77], 0.0, 1.0), vec![10, 128, 250, 77]);
        assert_eq!(levels(&[100, 128, 156, 9], 0.0, 2.0), vec![72, 128, 184, 9]);
        // Auto levels map the darkest and brightest grey of a two-level picture to 0 and 255.
        let pic: Vec<u8> = (0..200).flat_map(|k| if k % 2 == 0 { [60, 60, 60, 255] } else { [180, 180, 180, 255] }).collect();
        let (b, c) = auto_levels(&pic);
        let out = levels(&pic, b, c);
        assert_eq!((out[0], out[4]), (0, 255));
        assert_eq!(scale_length(140.0), (100.0, "100 \u{b5}m".to_string()));
        assert_eq!(scale_length(65.0), (50.0, "50 \u{b5}m".to_string()));
        assert_eq!(scale_length(2600.0), (2000.0, "2 mm".to_string()));
        // Lasso: a square outline holds its centre and not a point beside it.
        let square = [egui::vec2(0.0, 0.0), egui::vec2(10.0, 0.0), egui::vec2(10.0, 10.0), egui::vec2(0.0, 10.0)];
        assert!(inside(&square, egui::vec2(5.0, 5.0)) && !inside(&square, egui::vec2(15.0, 5.0)));
        assert_eq!((length_label(12.34), length_label(1500.0)), ("12.3 \u{b5}m".to_string(), "1.500 mm".to_string()));
        // The legend wraps: five 300-wide entries in a 1000-wide strip take two rows, the first cut short by the name.
        let rows = legend_rows(&[300.0; 5], 20.0, 700.0, 980.0);
        assert_eq!(rows.iter().map(Vec::len).collect::<Vec<_>>(), vec![2, 3]);
        assert_eq!(rows[1][0], (20.0, 2));
    }
}
