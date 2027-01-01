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
    } else if path.starts_with(KEPT) {
        return Err("The browser keeps the project but not its photos. Import the session folder again to see this one; names, notes and decisions stay as they are.".into());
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

/// A picture without a JEOL text file (magnification 0): its frame is the whole picture, placed by the
/// centre and width the user types on the Images page. None when the bytes are no picture.
pub fn plain(path: String, name: &str, bytes: &[u8]) -> Option<Image> {
    let size = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok().and_then(|r| r.into_dimensions().ok());
    let [w, h] = size.map(|(w, h)| [w as usize, h as usize]).or_else(|| palette_tiff(bytes).map(|p| p.0))?;
    #[cfg(target_arch = "wasm32")]
    keep(&path, bytes.to_vec());
    Some(Image { path, name: name.into(), full: [w as f64, h as f64], ..Default::default() })
}

/// "x80" for a JEOL image; a picture placed by hand has no magnification.
fn mag(im: &Image) -> String {
    if im.mag > 0.0 { format!("x{}", im.mag) } else { "placed by hand".into() }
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

/// A picture larger than the graphics card takes (stitched mosaics), reduced to fit: drawing it whole would end the program.
fn shrink((size, rgba): ([usize; 2], Vec<u8>), max: usize) -> ([usize; 2], Vec<u8>) {
    let long = size[0].max(size[1]);
    if long <= max {
        return (size, rgba);
    }
    let new = size.map(|n| (n * max / long).max(1));
    let Some(im) = image::RgbaImage::from_raw(size[0] as u32, size[1] as u32, rgba) else { return ([1, 1], vec![0; 4]) };
    (new, image::imageops::thumbnail(&im, new[0] as u32, new[1] as u32).into_raw())
}

fn texture(ctx: &egui::Context, path: &str, size: [usize; 2], rgba: &[u8], bright: f32, contrast: f32) -> egui::TextureHandle {
    ctx.load_texture(path, egui::ColorImage::from_rgba_unmultiplied(size, &levels(rgba, bright, contrast)), egui::TextureOptions::LINEAR)
}

/// A circle of the beam's size. Line style as well as colour tells the evidence apart: full line = linked,
/// dashed = in field only, dotted = other date.
fn marker(painter: &egui::Painter, pos: egui::Pos2, r: f32, stroke: egui::Stroke, st: Status) {
    let (dash, gap) = match st {
        Status::InField => (4.0, 3.0),
        Status::OtherDate => (1.5, 3.0),
        _ => {
            painter.circle_stroke(pos, r, stroke);
            return;
        }
    };
    let ring: Vec<egui::Pos2> = (0..=64).map(|k| pos + r * egui::Vec2::angled(k as f32 * std::f32::consts::TAU / 64.0)).collect();
    painter.extend(egui::Shape::dashed_line(&ring, stroke, dash, gap));
}

/// Beam diameter of an analysis in micrometres: from its files, else the one given for the project (0 when neither is known).
fn beam(doc: &Doc, i: usize) -> f64 {
    doc.spots[i].spot.beam_um.unwrap_or(doc.beam_um)
}

/// Scan rotation as recorded (0), reversed (1) or not applied (2), for every image of the day of `im` with its rotation.
fn set_rotation(images: &mut [Image], im: &Image, mode: u8) {
    let day = |o: &Image| o.time.get(..10).unwrap_or("").to_string();
    for o in images.iter_mut().filter(|o| o.rotation == im.rotation && day(o) == day(im)) {
        (o.reverse_rotation, o.ignore_rotation, o.settled) = (mode == 1, mode == 2, true);
    }
}

/// Ranks from 0, equal values sharing their mean rank.
fn ranks(v: &[f64]) -> Vec<f64> {
    v.iter().map(|x| v.iter().filter(|y| *y < x).count() as f64 + 0.5 * (v.iter().filter(|y| *y == x).count() as f64 - 1.0)).collect()
}

/// What the photo check compares: per mineral point the pixel position, the radius to average over and the mean
/// atomic number. It holds every input of `photo_check` but the photo, so an unchanged list means an unchanged result.
fn check_points(doc: &Doc, im: &Image, size: [usize; 2]) -> Vec<[f64; 4]> {
    let w = size[0] as f64;
    let frame_h = (w * im.full[1] / im.full[0]).min(size[1] as f64);
    visible(doc, im, true, None)
        .into_iter()
        .filter(|(i, _, st, _)| {
            let row = &doc.spots[*i];
            let melt = qc::is_melt(&row.phase) || (row.phase == "Unidentified" && row.hint.first().is_some_and(|h| qc::is_melt(&h.0)));
            !melt && matches!(st, Status::LinkedInField | Status::InField)
        })
        .map(|(i, [u, v], ..)| [u * w, v * frame_h, (w / 400.0).max(0.5 * beam(doc, i) / um_per_pixel(im, w)).min(w / 20.0), mb_core::bse::mean_z(&doc.spots[i].spot.comp())])
        .collect()
}

/// How well the photo agrees with the points drawn on it: the rank correlation between its grey level under each
/// point and the mean atomic number of the analysis, with the number of points. None with fewer than six points
/// or compositions too alike to tell. Melts are left out: quenched, they are a mesh of dark and bright crystals
/// finer than the spot. It needs nothing from the instrument's files, so it tests any session.
fn photo_check(points: &[[f64; 4]], size: [usize; 2], rgba: &[u8]) -> Option<(usize, f64)> {
    let (mut grey, mut z) = (vec![], vec![]);
    for &[x, y, r, mean_z] in points {
        let (mut sum, mut n) = (0.0, 0.0);
        for py in (y - r).max(0.0) as usize..=((y + r) as usize).min(size[1] - 1) {
            for px in (x - r).max(0.0) as usize..=((x + r) as usize).min(size[0] - 1) {
                (sum, n) = (sum + rgba[4 * (py * size[0] + px)] as f64, n + 1.0);
            }
        }
        if n > 0.0 {
            grey.push(sum / n);
            z.push(mean_z);
        }
    }
    let spread = z.iter().fold(f64::MIN, |a, b| a.max(*b)) - z.iter().fold(f64::MAX, |a, b| a.min(*b));
    if z.len() < 6 || spread < 0.5 {
        return None;
    }
    let (a, b) = (ranks(&grey), ranks(&z));
    let mid = (z.len() as f64 - 1.0) / 2.0;
    let dot = |p: &[f64], q: &[f64]| p.iter().zip(q).map(|(x, y)| (x - mid) * (y - mid)).sum::<f64>();
    let r = dot(&a, &b) / (dot(&a, &a) * dot(&b, &b)).sqrt();
    r.is_finite().then_some((z.len(), r))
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
    if !(um > 0.0) { "no scale".into() } else if um >= 1000.0 { format!("{:.3} mm", um / 1000.0) } else { format!("{um:.1} \u{b5}m") }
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
/// except on an image no position file names points for (an overview): it shows the points of its own session
/// that no other image claims. A point with its own image is not scattered over every picture it happens to fall on.
fn visible(doc: &Doc, im: &Image, linked_only: bool, sel: Option<usize>) -> Vec<(usize, [f64; 2], Status, Option<bool>)> {
    let status: Vec<Status> = doc.spots.iter().map(|r| im.status(&r.spot)).collect();
    let overview = linked_only && !status.contains(&Status::LinkedInField);
    let claimed = |i: usize| doc.images.iter().any(|o| o.status(&doc.spots[i].spot) == Status::LinkedInField);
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
                Status::InField => !linked_only || verdict == Some(true) || sel == Some(i) || (overview && !claimed(i)),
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
/// colour of their phase, as on screen, and the legend names the phases. `shrunk`: file pixels per pixel of `rgba`.
fn annotated(doc: &Doc, im: &Image, size: [usize; 2], mut rgba: Vec<u8>, shrunk: f32, linked_only: bool, by_phase: bool) -> Result<String, String> {
    use std::fmt::Write as _;
    // The calibrated frame only: the instrument's label bar under some photos would repeat the scale bar.
    let rows = ((size[0] as f64 * im.full[1] / im.full[0]).round() as usize).min(size[1]);
    rgba.truncate(4 * size[0] * rows);
    let size = [size[0], rows];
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
    for (st, text) in [(Status::LinkedInField, "placed by the position file"), (Status::InField, "placed by stage position"), (Status::OtherDate, "stage position, other session")] {
        if shown.iter().any(|p| p.2 == st) {
            items.push((Some(st), if by_phase { grey } else { colour(st) }, text.into()));
        }
    }
    // The beam sizes on the picture, as circles drawn to scale.
    let mut beams: Vec<f64> = shown.iter().map(|p| beam(doc, p.0)).filter(|d| *d > 0.0).collect();
    beams.sort_by(f64::total_cmp);
    beams.dedup();
    let um = um_per_pixel(im, w);
    let smallest = 4.5 * u;
    if !beams.is_empty() && um > 0.0 {
        let list: Vec<String> = beams.iter().map(|d| format!("{d}")).collect();
        let small = beams[0] / 2.0 / um < smallest;
        items.push((None, egui::Color32::TRANSPARENT, format!("circles: beam diameter {} \u{b5}m{}", list.join(", "), if small { " (small ones enlarged)" } else { "" })));
    }
    let caption = if im.mag > 0.0 { format!("{}  \u{d7}{}", crate::file_name(&im.name), im.mag) } else { crate::file_name(&im.name).to_string() };
    let text_w = |t: &str| svg::width(t, 15.0 * u);
    let widths: Vec<f64> = items.iter().map(|i| 30.0 * u + text_w(&i.2)).collect();
    let rows = legend_rows(&widths, 20.0 * u, w - 30.0 * u - text_w(&caption), w - 20.0 * u);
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
        let dash = match st {
            Status::InField => format!(" stroke-dasharray=\"{:.1} {:.1}\"", 4.0 * u, 2.6 * u),
            Status::OtherDate => format!(" stroke-dasharray=\"{:.1} {:.1}\"", 1.6 * u, 2.4 * u),
            _ => String::new(),
        };
        // A dark edge keeps a pale circle visible on bright grains.
        for (c, wd, d) in [("#000000".to_string(), 3.4, ""), (hexc(col), 1.8, dash.as_str())] {
            let _ = write!(s, "<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"{r:.1}\" fill=\"none\" stroke=\"{c}\" stroke-width=\"{:.2}\"{}{d}/>", wd * u, if wd > 2.0 { " stroke-opacity=\"0.55\"" } else { "" });
        }
    };
    let radius = |i: usize| (beam(doc, i) / 2.0 / um).clamp(smallest, w / 4.0);
    // Numbers stand clear of the circles, of each other and of the scale bar. Placed in units where their size is svg::SMALL.
    let k = 15.0 * u / svg::SMALL;
    let at: Vec<(f64, f64, f64, f64)> = shown.iter().map(|(i, [fu, fv], ..)| (fu * w / k, fv * frame_h / k, svg::width(&doc.spots[*i].spot.no.to_string(), svg::SMALL), radius(*i) / k)).collect();
    let mut taken: Vec<[f64; 4]> = at.iter().map(|q| [q.0 - q.3, q.1 - q.3, q.0 + q.3, q.1 + q.3]).collect();
    taken.push([0.0, (frame_h - 60.0 * u) / k, 0.22 * w / k, frame_h / k]);
    let places = svg::place_labels(&at, &taken, [0.0, w / k, 0.0, frame_h / k]);
    for ((i, [fu, fv], st, verdict), (tx, ty)) in shown.iter().zip(&places) {
        let (x, y) = (fu * w, fv * frame_h);
        if *verdict == Some(true) {
            let _ = write!(s, "<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"{:.1}\" fill=\"none\" stroke=\"#ffffff\" stroke-width=\"{:.2}\"/>", radius(*i) + 4.0 * u, 1.3 * u);
        }
        mark(&mut s, x, y, radius(*i), *st, colour_of(*i, *st));
        let _ = write!(s, "<text x=\"{:.1}\" y=\"{:.1}\" {font} font-size=\"{:.1}\" font-weight=\"bold\" fill=\"{}\" stroke=\"#000000\" stroke-width=\"{:.2}\" stroke-linejoin=\"round\" paint-order=\"stroke\">{}</text>", tx * k, ty * k, 15.0 * u, hexc(colour_of(*i, *st)), 2.8 * u, doc.spots[*i].spot.no);
    }
    if um.is_finite() && um > 0.0 {
        let (len, label) = scale_length(0.16 * w * um);
        let (bar, x, y) = (len / um, 22.0 * u, frame_h - 20.0 * u);
        // White with a dark edge: readable on any photo without a box over it.
        for (col, o) in [("#000000", 1.5 * u), ("#ffffff", 0.0)] {
            let _ = write!(s, "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" fill=\"{col}\"/>", x - o, y - 4.0 * u - o, bar + 2.0 * o, 5.0 * u + 2.0 * o);
        }
        let _ = write!(s, "<text x=\"{:.1}\" y=\"{:.1}\" {font} font-size=\"{:.1}\" font-weight=\"bold\" fill=\"#ffffff\" stroke=\"#000000\" stroke-width=\"{:.2}\" stroke-linejoin=\"round\" paint-order=\"stroke\" text-anchor=\"middle\">{}</text>", x + bar / 2.0, y - 11.0 * u, 18.0 * u, 3.2 * u, svg::esc(&label));
        for (k, r) in doc.rulers.iter().filter(|r| r.image == im.name).enumerate() {
            let r = Ruler { image: String::new(), a: r.a.map(|v| v / shrunk), b: r.b.map(|v| v / shrunk) };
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
                None if *col == egui::Color32::TRANSPARENT => {}
                None => drop(write!(s, "<circle cx=\"{x:.1}\" cy=\"{y:.1}\" r=\"{:.1}\" fill=\"{}\"/>", 5.0 * u, hexc(*col))),
            }
            let _ = write!(s, "<text x=\"{:.1}\" y=\"{:.1}\" {font} font-size=\"{:.1}\" fill=\"#111111\">{}</text>", x + if *col == egui::Color32::TRANSPARENT { -6.0 } else { 12.5 } * u, y + 5.0 * u, 15.0 * u, svg::esc(text));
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
            ui.label("A picture from another instrument (PNG, TIFF, JPEG or BMP) can be placed by hand: add it, then type the stage position of its centre and its width. The points come from the stage X and Y columns of the table.");
            if ui.button("Add a picture").clicked() {
                self.pick(crate::Pick::Table, ui.ctx());
            }
            return;
        }
        self.img = self.img.min(self.doc.images.len() - 1);
        let describe = |im: &Image, doc: &Doc| {
            format!("{}   {}   {} linked, {} more in field", im.name, mag(im), count(im, doc, Status::LinkedInField), count(im, doc, Status::InField))
        };
        egui::ScrollArea::horizontal().id_salt("image tools").show(ui, |ui| ui.horizontal_wrapped(|ui| {
            let (current, narrow) = (describe(&self.doc.images[self.img], &self.doc), crate::theme::narrow(ui));
            let combo = crate::theme::combo("image").selected_text(current).width(ui.available_width().min(520.0));
            // On a phone the rows wrap; a long name would widen them past the edge.
            (if narrow { combo.truncate() } else { combo }).show_ui(ui, |ui| {
                for k in 0..self.doc.images.len() {
                    let label = describe(&self.doc.images[k], &self.doc);
                    crate::theme::pick(ui, &mut self.img, k, label);
                }
            });
            // A wrapping row must not part a word from its box or buttons.
            let together = |ui: &mut egui::Ui, width: f32| if ui.available_size_before_wrap().x < width { ui.end_row() };
            together(ui, 260.0);
            crate::theme::slider(ui, &mut self.zoom, 0.02..=4.0, false, Some(2));
            ui.label("zoom").on_hover_text(crate::theme::keys("Ctrl + scroll zooms at the pointer."));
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
                    let im = im.clone();
                    set_rotation(&mut self.doc.images, &im, mode);
                }
            }
            crate::theme::check(ui, &mut self.linked_only, "linked points only").on_hover_text("Shows the points this image's position file names, where the instrument marked them. An image that names none (an overview) shows the points of its own session that no other image names. Untick to see every analysis whose stage position falls in the field, other sessions included.");
            crate::theme::check(ui, &mut self.by_phase, "colour by phase").on_hover_text("Colours the points by the phase they are named as, so a point named olivine that sits on glass stands out. The line still tells how the point was placed: full linked, dashed in the field, dotted another day.");
            if crate::theme::link(ui, "add a picture").on_hover_text("A picture from another instrument (PNG, TIFF, JPEG or BMP), placed by typing the stage position of its centre and its width.").clicked() {
                self.pick(crate::Pick::Table, ui.ctx());
            }
            if self.doc.spots.iter().any(|r| r.spot.beam_um.is_none()) {
                together(ui, 130.0);
                ui.label("  beam");
                crate::theme::num(ui, None, crate::theme::drag(&mut self.doc.beam_um, 0.0..=200.0).speed(0.2).max_decimals(1).suffix(" \u{b5}m")).on_hover_text("Beam diameter of the analyses whose files do not give it. Each point is drawn as a circle of this size, to scale; 0 draws small circles of one size.");
            }
            // Stray points: yellow and grey ones you have not judged. Removing hides them on this image only.
            let here = self.doc.images[self.img].name.clone();
            let im = &self.doc.images[self.img];
            let shown = visible(&self.doc, im, self.linked_only, None);
            // Yellow points with the box ticked need a word: this image names no points of its own.
            if self.linked_only && shown.iter().any(|p| p.2 == Status::InField && p.3.is_none()) && !shown.iter().any(|p| p.2 == Status::LinkedInField) {
                ui.weak("no linked points on this image: showing the points of its session that no other image names");
            }
            if self.linked_only && shown.is_empty() {
                let n = count(im, &self.doc, Status::InField);
                if n > 0 {
                    ui.weak(format!("no points of its own: the {n} analyses in this field are marked on their own images (untick \"linked points only\" to see them here)"));
                }
            }
            let stray: Vec<String> = shown.iter().filter(|p| matches!(p.2, Status::InField | Status::OtherDate) && p.3.is_none()).map(|p| self.doc.spots[p.0].spot.id()).collect();
            let removed: Vec<String> = self.doc.decisions.iter().filter(|d| d.image == here && !d.confirmed).map(|d| d.spot.clone()).collect();
            if !stray.is_empty()
                && ui
                    .button(format!("remove stray points ({})", stray.len()))
                    .on_hover_text(crate::theme::keys("Takes the yellow and grey points you have not confirmed off this image. The analyses stay in the project and on the other images. Ctrl+Z or restore brings them back."))
                    .clicked()
            {
                self.status = format!("{} stray points removed from {here}.", stray.len());
                set_removed(&mut self.doc.decisions, stray, &here, true);
            }
            if !removed.is_empty() && ui.button(format!("restore removed ({})", removed.len())).on_hover_text("Shows the points you removed from this image again.").clicked() {
                set_removed(&mut self.doc.decisions, removed, &here, false);
            }
            together(ui, 200.0);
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
            let odd: Vec<usize> = (0..flags.len()).filter(|&i| flags[i].is_some() || crate::spots::misfit(&self.doc.spots[i])).collect();
            if !odd.is_empty() {
                let open = odd.iter().filter(|&&i| self.doc.spots[i].include && self.doc.spots[i].reason.trim().is_empty()).count();
                ui.label(if open == odd.len() { format!("  to check ({open})") } else { format!("  to check ({}, {open} to review)", odd.len()) })
                    .on_hover_text("Analyses that stand apart from the others of their phase or do not fit its formula. To review: still included and without a Reason / note, as counted on the Analyses page.");
                let mut step = None;
                // N and P do the same, unless a text field has the keys.
                let typing = ui.ctx().wants_keyboard_input();
                let key = |k| !typing && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, k));
                let (n, p) = (key(egui::Key::N), key(egui::Key::P));
                if crate::theme::link(ui, "\u{25c0} previous").on_hover_text("P key").clicked() || p {
                    step = Some(false);
                }
                if crate::theme::link(ui, "next \u{25b6}").on_hover_text("N key").clicked() || n {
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
                    let why = flags[i].map_or("does not fit the formula of its phase".to_string(), |(ox, z)| format!("{} {z:+.1} modified z", mb_core::comp::NAMES[ox]));
                    let place = match mb_core::bse::best(&self.doc.images, spot) {
                        Some(im) => {
                            self.img = im;
                            ""
                        }
                        None => " It is on none of the images.",
                    };
                    self.status = format!("To check, {} of {n}: {} ({why}).{place}", k + 1, spot.id());
                }
            }
            together(ui, 320.0);
            for (label, vector) in [("Save annotated SVG", true), ("Save annotated PNG", false)] {
                if ui.button(label).on_hover_text("The whole image as shown here, whatever the zoom, without the instrument's label bar: points and numbers, scale bar, measured distances and a legend. SVG keeps the marks as vectors over the photo; PNG has at least the photo's own resolution and prints 180 mm wide at 300 dpi or better.").clicked() {
                    let im = &self.doc.images[self.img];
                    let stem = crate::file_name(&im.name).rsplit_once('.').map_or(crate::file_name(&im.name), |x| x.0).to_string();
                    match self.pix.as_ref().ok_or("The picture is not loaded.".to_string()).and_then(|(size, rgba)| annotated(&self.doc, im, *size, levels(rgba, self.bright, self.contrast), self.shrunk, self.linked_only, self.by_phase)) {
                        Ok(drawing) if vector => self.export = Some(charts::Export::Data(format!("{stem}_annotated.svg"), drawing)),
                        Ok(drawing) => {
                            // A journal page is 180 mm wide: 2126 pixels at 300 dpi.
                            let w = self.pix.as_ref().map_or(2126, |p| p.0[0]).max(1) as f32;
                            self.export = Some(charts::Export::Png(format!("{stem}_annotated.png"), drawing, (2126.0 / w).ceil().clamp(1.0, 4.0), Some(180.0)));
                        }
                        Err(e) => self.status = e,
                    }
                }
            }
        }));
        // A row of their own: sliders do not wrap, and an overfull row would widen the whole page.
        egui::ScrollArea::horizontal().id_salt("image levels").show(ui, |ui| ui.horizontal_wrapped(|ui| {
            let narrow = crate::theme::narrow(ui);
            let before = (self.bright, self.contrast);
            ui.label("brightness");
            crate::theme::slider(ui, &mut self.bright, -255.0..=255.0, false, Some(0));
            if narrow {
                ui.end_row();
            }
            ui.label("contrast");
            crate::theme::slider(ui, &mut self.contrast, 0.2..=8.0, true, Some(2));
            if narrow {
                ui.end_row();
            }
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
            if ui.available_size_before_wrap().x > 270.0 {
                ui.weak("display only; the file is not changed");
            }
        }));
        // A picture without a JEOL text file: its place on the stage is typed here.
        if self.doc.images[self.img].mag == 0.0 {
            ui.horizontal_wrapped(|ui| {
                let im = &mut self.doc.images[self.img];
                ui.label("Placed by hand: centre at stage X");
                crate::theme::num(ui, None, crate::theme::drag(&mut im.stage[0], -1000.0..=1000.0).speed(0.01).max_decimals(4).suffix(" mm"));
                ui.label("Y");
                crate::theme::num(ui, None, crate::theme::drag(&mut im.stage[1], -1000.0..=1000.0).speed(0.01).max_decimals(4).suffix(" mm"));
                ui.label("width");
                let mut width = im.pixel_um * im.full[0];
                if crate::theme::num(ui, None, crate::theme::drag(&mut width, 0.0..=100_000.0).speed(1.0).max_decimals(2).suffix(" \u{b5}m")).changed() {
                    im.pixel_um = width / im.full[0];
                }
                ui.weak(if im.pixel_um > 0.0 { "use mirror X or Y if the points sit mirrored" } else { "type the width of the field to place the points" })
                    .on_hover_text("The stage position of the picture's centre and the width of its field, as the instrument gave them. The points are placed from their stage X and Y; mirror X and Y turn the picture to the instrument's axes.");
            });
        }
        let im = self.doc.images[self.img].clone();
        if im.mag > 0.0 {
            ui.label(format!(
                "{} {}; {:.4} \u{b5}m/pixel; scan rotation {}\u{b0}; centre X {:.4} Y {:.4} mm; position file names {} points.",
                im.signal, im.time, im.pixel_um, im.rotation + 0.0, im.stage[0], im.stage[1], im.links.len()
            ));
        }
        ui.horizontal_wrapped(|ui| {
            // On the white page the marker colours are too pale to read as text: the same hues, darker.
            let dark = ui.visuals().dark_mode;
            let key = |c: egui::Color32| if dark { c } else { egui::Color32::from_rgb(c.r() / 2, c.g() / 2, c.b() / 2) };
            if self.by_phase {
                for (name, c) in crate::spots::phase_colors(&self.doc.spots, true) {
                    ui.colored_label(key(c), format!("\u{25cf} {name}"));
                }
                ui.label("full line: linked by the position file; dashed: in the field only; dotted: another day; white ring: confirmed by you");
            } else {
                ui.colored_label(key(LINKED), "green, full line: named by this image's position file and inside the field");
                ui.colored_label(key(IN_FIELD), "yellow, dashed: inside the calibrated field only (no acquisition link)");
                ui.colored_label(key(OTHER), "grey, dotted: in the field by coordinates but analysed more than 12 h from the image");
                ui.label("white ring: confirmed by you");
            }
            let shown: Vec<Option<f64>> = visible(&self.doc, &im, self.linked_only, None).iter().map(|p| self.doc.spots[p.0].spot.beam_um).collect();
            let (lo, hi) = shown.iter().flatten().fold((f64::MAX, 0.0_f64), |(a, b), d| (a.min(*d), b.max(*d)));
            let from = if hi == 0.0 { String::new() } else { format!(" ({} \u{b5}m, read from the files{})", if lo == hi { format!("{lo}") } else { format!("{lo} to {hi}") }, if shown.contains(&None) { "; the others as typed in" } else { "" }) };
            ui.label(format!("circle size: the beam diameter to scale{from}, never smaller than it can be seen"));
        });
        let warn = ui.visuals().warn_fg_color;
        let conflicts = count(&im, &self.doc, Status::LinkedOutside);
        if conflicts > 0 {
            ui.colored_label(warn, format!("{conflicts} points are named by the position file but fall outside the calibrated field: review the stage calibration or the link."));
        }
        if im.rotation % 360.0 != 0.0 && im.ignore_rotation {
            ui.label(format!("The recorded scan rotation of {}\u{b0} is not applied: the files of this session show that the microscope did not turn the scan, or you chose so above.", im.rotation));
        } else if im.rotation % 360.0 != 0.0 && !im.settled {
            ui.colored_label(warn, "Rotated scan: if the points sit turned about the centre (in the resin, off their grains), choose rotation \"not applied\" above.");
        }
        if self.tex.as_ref().map(|t| t.0.as_str()) != Some(im.path.as_str()) {
            let loaded = load(&im.path).map(|p| {
                let long = p.0[0].max(p.0[1]);
                let p = shrink(p, ui.input(|i| i.max_texture_side));
                self.shrunk = long as f32 / p.0[0].max(p.0[1]).max(1) as f32;
                p
            });
            self.tex = Some((im.path.clone(), loaded.as_ref().map(|(size, rgba)| texture(ui.ctx(), &im.path, *size, rgba, self.bright, self.contrast)).map_err(|e| e.clone())));
            self.pix = loaded.ok();
            self.fit = true;
            self.lasso.clear();
        }
        // The photo itself as witness: grey levels under the points against their mean atomic numbers.
        if let Some((size, rgba)) = &self.pix {
            // For a rotated scan also what the other reading of the rotation would give. The pixels are read again
            // only when the image or a point has changed, not on every frame.
            let turned = if im.rotation % 360.0 != 0.0 { check_points(&self.doc, &Image { ignore_rotation: !im.ignore_rotation, reverse_rotation: false, ..im.clone() }, *size) } else { vec![] };
            let points = [check_points(&self.doc, &im, *size), turned];
            if self.photo.as_ref().is_none_or(|p| p.0 != im.path || p.1 != points) {
                let found = points.each_ref().map(|p| photo_check(p, *size, rgba));
                self.photo = Some((im.path.clone(), points, found));
            }
            let [now, other] = self.photo.as_ref().map_or([None; 2], |p| p.2);
            let mut turn = false;
            if let Some((n, r)) = now {
                let mut text = format!("Photo check: the grey level under the {n} mineral points follows their mean atomic number with a rank correlation of {r:.2} (1 is perfect, 0.5 or more passes)");
                if let Some((_, q)) = other {
                    text += &format!(" ({q:.2} with the rotation {})", if im.ignore_rotation { "as recorded" } else { "\"not applied\"" });
                }
                let better = other.is_some_and(|o| o.1 > r + 0.3 && o.1 > 0.5);
                let tip = "Backscattered electrons are brighter where the mean atomic number is higher, so points in their right places give a correlation well above 0. The check uses only the photo and the analyses. Melts are left out, because quench crystals are finer than the spot. Expect a lower value when the points lie on one mineral only or when the contrast was set to saturate.";
                if better || r < 0.5 {
                    ui.colored_label(warn, format!("{text}. Check the placement{}.", if better { ": the other rotation setting fits the photo better" } else { ": the points may sit a few micrometres off their grains on this frame" })).on_hover_text(tip);
                    turn = better && ui.button("Use the other rotation setting").on_hover_text(crate::theme::keys("Switches the rotation between \"as recorded\" and \"not applied\" for every image of the same day with the same recorded rotation. Ctrl+Z, or the rotation switch above, takes it back.")).clicked();
                } else {
                    ui.weak(format!("{text}.")).on_hover_text(tip);
                }
            }
            if turn {
                set_rotation(&mut self.doc.images, &im, if im.ignore_rotation { 0 } else { 2 });
            }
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
                self.status = format!("{} removed from {}. {}", ids.join(", "), im.name, crate::theme::keys("Ctrl+Z brings it back."));
                set_removed(&mut self.doc.decisions, ids, &im.name, true);
            }
        }
        if crate::theme::narrow(ui) {
            // On a phone the whole page scrolls: the picture at a fixed height, the details below it.
            ui.allocate_ui(egui::vec2(ui.available_width(), 340.0), |ui| self.ui_picture(ui, &im, sel));
            self.ui_point(ui, &im, sel);
        } else {
            egui::SidePanel::right("spot").resizable(true).default_width(300.0).show_inside(ui, |ui| egui::ScrollArea::vertical().show(ui, |ui| self.ui_point(ui, &im, sel)));
            self.ui_picture(ui, &im, sel);
        }
    }

    /// The chosen analysis and the evidence for its place on this image.
    fn ui_point(&mut self, ui: &mut egui::Ui, im: &Image, sel: Option<usize>) {
        let Some(i) = sel else {
            ui.label("Click a point to see the analysis and the evidence for its place on this image.");
            return;
        };
        let Doc { spots, images, decisions, .. } = &mut self.doc;
        let r = &mut spots[i];
        crate::theme::section(ui, &r.spot.id());
        ui.label(format!("{}\n{}\n{}", r.spot.comment, r.spot.time, r.spot.source));
        ui.label(format!("Total {:.2} wt.% ({})", r.spot.total, qc::total_flag(&r.phase, r.spot.total).label()));
        if let Some(d) = r.spot.beam_um {
            ui.label(format!("Beam diameter {d} \u{b5}m"));
        }
        crate::theme::combo("viewer phase").selected_text(r.phase.clone()).width(200.0).show_ui(ui, |ui| {
            for (name, _) in qc::CHOICES {
                if crate::theme::item(ui, r.phase == name, name).clicked() {
                    assign(r, name);
                }
            }
        });
        if let Some(m) = mb_core::mineral::name(&r.phase, &r.spot.comp()) {
            ui.label(format!("Mineral: {m}"));
        }
        for w in r.spot.unread_note().into_iter().chain(mb_core::mineral::warning(&r.phase, &r.spot.comp())) {
            ui.colored_label(ui.visuals().warn_fg_color, format!("The analysis {w}."));
        }
        if let Some((choice, why)) = r.hint.first().cloned() {
            ui.horizontal(|ui| {
                ui.label(format!("Suggested: {}", crate::with_species(&choice, &r.spot.comp()))).on_hover_text(why);
                if r.phase != choice && crate::theme::link(ui, "use").clicked() {
                    assign(r, &choice);
                }
            });
        }
        if crate::theme::check(ui, &mut r.include, "Include in the phase mean").changed() && r.include {
            if let Some(m) = crate::spots::put_back(r) {
                self.status = m;
            }
        }
        ui.add(egui::TextEdit::singleline(&mut r.reason).margin(egui::Margin::symmetric(6, 5)).hint_text("Reason / note").desired_width(220.0));
        ui.separator();
        ui.strong("On the image shown");
        let id = r.spot.id();
        let at = decisions.iter().position(|d| d.spot == id && d.image == im.name);
        let state = at.map(|k| decisions[k].confirmed);
        let mut set = None;
        ui.horizontal_wrapped(|ui| {
            if ui.add(egui::Button::new("Belongs here").selected(state == Some(true)).corner_radius(6)).clicked() {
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
            if ui.link(format!("{} {}", other.name, mag(other))).on_hover_text(st.label()).clicked() {
                self.img = k;
            }
            ui.weak(st.label());
        }
    }

    /// The photo with the points, measured distances and the lasso.
    fn ui_picture(&mut self, ui: &mut egui::Ui, im: &Image, sel: Option<usize>) {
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
            self.zoom = (room.x / size.x).min(room.y / size.y).clamp(0.02, 4.0);
            self.fit = false;
        }
        // Lasso and distances are kept in pixels of the picture file, whatever this graphics card shows of it.
        let (tool, zoom, px) = (self.tool, self.zoom, self.zoom / self.shrunk);
        let file_w = (tex.size_vec2().x * self.shrunk) as f64;
        // With a tool in hand a drag draws; it must not pan the image.
        let mut view = egui::ScrollArea::both().drag_to_scroll(tool == 0).show(ui, |ui| {
            let (rect, resp) = ui.allocate_exact_size(tex.size_vec2() * zoom, if tool == 0 { egui::Sense::click() } else { egui::Sense::click_and_drag() });
            // Points drawn on this image, for the lasso.
            let mut drawn: Vec<(usize, egui::Pos2)> = vec![];
            let painter = ui.painter_at(rect);
            painter.image(tex.id(), rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
            // A photo with its label bar attached is taller than the calibrated frame: the frame is the top part.
            let frame_h = (rect.width() * (im.full[1] / im.full[0]) as f32).min(rect.height());
            let mut hit: Option<(usize, Status)> = None;
            let mut near = f32::MAX;
            let phases = self.by_phase.then(|| crate::spots::phase_colors(&self.doc.spots, true));
            let shown = visible(&self.doc, im, self.linked_only, sel);
            // Numbers stand clear of the circles and of each other, as in the saved picture.
            let radius = |i: usize| ((beam(&self.doc, i) / 2.0 / um_per_pixel(im, rect.width() as f64)) as f32).clamp(5.0, rect.width() / 4.0);
            let k = 13.0 / crate::svg::SMALL;
            let at: Vec<(f64, f64, f64, f64)> = shown.iter().map(|(i, [u, v], ..)| (u * rect.width() as f64 / k, v * frame_h as f64 / k, crate::svg::width(&self.doc.spots[*i].spot.no.to_string(), crate::svg::SMALL), radius(*i) as f64 / k)).collect();
            let circles: Vec<[f64; 4]> = at.iter().map(|q| (q, q.3 + 2.0)).map(|(q, r)| [q.0 - r, q.1 - r, q.0 + r, q.1 + r]).collect();
            // Every label is compared with every other in each frame: with hundreds of points on one picture that is slow
            // and no place is free anyway, so each number then sits at the upper right of its circle.
            let places = if at.len() <= 200 { crate::svg::place_labels(&at, &circles, [0.0, rect.width() as f64 / k, 0.0, frame_h as f64 / k]) } else { at.iter().map(|q| (q.0 + 0.71 * q.3 + 3.5, q.1 - 0.71 * q.3 - 1.5)).collect() };
            for ((i, [u, v], st, verdict), (tx, ty)) in shown.into_iter().zip(places) {
                let r = &self.doc.spots[i];
                let col = phases.as_ref().and_then(|p| p.iter().find(|q| q.0 == r.phase)).map_or(colour(st), |q| q.1);
                let pos = rect.min + egui::vec2(u as f32 * rect.width(), v as f32 * frame_h);
                let chosen = sel == Some(i) || self.picked.contains(&i);
                drawn.push((i, pos));
                // A point just chosen comes into view: its details have taken room from the image.
                if sel == Some(i) && ui.data_mut(|d| std::mem::replace(d.get_temp_mut_or(egui::Id::new("point in view"), None), sel)) != sel && !ui.clip_rect().contains(pos) {
                    ui.scroll_to_rect(egui::Rect::from_center_size(pos, egui::Vec2::splat(40.0)), Some(egui::Align::Center));
                }
                let ring = radius(i);
                if verdict == Some(true) {
                    painter.circle_stroke(pos, ring + 5.0, egui::Stroke::new(1.5_f32, egui::Color32::WHITE));
                }
                // A dark edge keeps circles and numbers visible on bright grains.
                let edge = egui::Color32::from_black_alpha(150);
                painter.circle_stroke(pos, if chosen { ring + 3.0 } else { ring }, egui::Stroke::new(if chosen { 4.5_f32 } else { 3.3 }, edge));
                marker(&painter, pos, if chosen { ring + 3.0 } else { ring }, egui::Stroke::new(if chosen { 2.5_f32 } else { 1.5 }, col), st);
                let foot = rect.min + egui::vec2((tx * k) as f32, (ty * k) as f32 + 3.0);
                for d in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    painter.text(foot + egui::Vec2::from(d), egui::Align2::LEFT_BOTTOM, r.spot.no.to_string(), egui::FontId::proportional(13.0), edge);
                }
                painter.text(foot, egui::Align2::LEFT_BOTTOM, r.spot.no.to_string(), egui::FontId::proportional(13.0), col);
                // Anywhere on the circle counts; where circles overlap, the nearest centre.
                // A finger that lifts leaves no hover position in the frame of its tap: the place of the press counts then.
                if let Some(d) = resp.hover_pos().or(resp.interact_pointer_pos()).map(|h| h.distance(pos)).filter(|d| *d <= ring.max(9.0) && *d < near) {
                    (hit, near) = (Some((i, st)), d);
                }
            }
            // Scale bar, kept in view at the lower left of the calibrated frame.
            let um_per_px = um_per_pixel(im, rect.width() as f64);
            if um_per_px.is_finite() && um_per_px > 0.0 {
                let (len, label) = scale_length(140.0 * um_per_px);
                let w = (len / um_per_px) as f32;
                let vis = rect.intersect(ui.clip_rect());
                let a = egui::pos2(vis.left() + 18.0, vis.bottom().min(rect.top() + frame_h) - 16.0);
                painter.rect_filled(egui::Rect::from_min_max(a + egui::vec2(-8.0, -24.0), a + egui::vec2(w + 8.0, 8.0)), egui::CornerRadius::same(4), egui::Color32::from_black_alpha(170));
                painter.line_segment([a, a + egui::vec2(w, 0.0)], egui::Stroke::new(3.0_f32, egui::Color32::WHITE));
                painter.text(a + egui::vec2(w / 2.0, -4.0), egui::Align2::CENTER_BOTTOM, label, egui::FontId::proportional(13.0), egui::Color32::WHITE);
            }
            let to_img = |p: egui::Pos2| (p - rect.min) / px;
            let to_screen = |v: egui::Vec2| rect.min + v * px;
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
                let um = (b - a).length() as f64 * um_per_pixel(im, file_w);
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
                let phase = crate::with_species(&r.phase, &c);
                let text = format!("{}\n{phase}\ntotal {:.2} wt.%{mg}\n{ox}\n{}", r.spot.id(), r.spot.total, st.label());
                resp.on_hover_text(crate::theme::sci(ui, &text));
            }
        });
        // Ctrl + scroll, or two fingers: the spot under the pointer stays where it is.
        let by = ui.input(|i| i.zoom_delta());
        if let Some(at) = ui.input(|i| i.pointer.hover_pos()).filter(|p| by != 1.0 && view.inner_rect.contains(*p)) {
            let new = (self.zoom * by).clamp(0.02, 4.0);
            let p = at - view.inner_rect.min;
            view.state.offset = ((view.state.offset + p) * (new / self.zoom) - p).max(egui::Vec2::ZERO);
            view.state.store(ui.ctx(), view.id);
            self.zoom = new;
            ui.ctx().request_repaint();
        }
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
    fn the_photo_zooms_about_the_pointer() {
        let mut app = App::default();
        app.demo();
        let ctx = egui::Context::default();
        crate::theme::fonts(&ctx);
        for _ in 0..3 {
            frame(&ctx, &mut app, vec![]);
        }
        let before = app.zoom;
        frame(&ctx, &mut app, vec![egui::Event::PointerMoved(egui::pos2(300.0, 600.0)), egui::Event::Zoom(1.5)]);
        assert!((app.zoom / before - 1.5).abs() < 1e-3, "{before} {}", app.zoom);
        // Beside the photo nothing happens.
        frame(&ctx, &mut app, vec![egui::Event::PointerMoved(egui::pos2(300.0, 20.0)), egui::Event::Zoom(1.5)]);
        assert!((app.zoom / before - 1.5).abs() < 1e-3);
    }

    #[test]
    fn a_tap_selects_a_point() {
        let mut app = App::default();
        app.demo();
        let ctx = egui::Context::default();
        crate::theme::fonts(&ctx);
        frame(&ctx, &mut app, vec![]);
        frame(&ctx, &mut app, vec![]);
        app.sel = None;
        // Taps over the lower part of the picture, each lifting off within the frame of its release, until one meets a circle.
        let tap = |p: egui::Pos2, pressed| egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        for k in 0..600 {
            let p = egui::pos2(40.0 + 14.0 * (k % 30) as f32, 500.0 + 14.0 * (k / 30) as f32);
            frame(&ctx, &mut app, vec![egui::Event::PointerMoved(p), tap(p, true)]);
            frame(&ctx, &mut app, vec![tap(p, false), egui::Event::PointerGone]);
            if app.sel.is_some() {
                return;
            }
        }
        panic!("no tap selected a point");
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
        // The same drag on a picture shown at half its size covers twice the file's pixels.
        app.shrunk = 2.0;
        drag(&ctx, &mut app, &[(100.0, 500.0), (200.0, 500.0), (300.0, 500.0)]);
        let half = app.doc.rulers.pop().expect("ruler");
        assert!(((half.b[0] - half.a[0]) - 400.0 / app.zoom).abs() < 1.0);
        app.shrunk = 1.0;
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
        let s = annotated(&app.doc, &im, size, rgba.clone(), 1.0, false, false).unwrap();
        assert!(s.contains("data:image/png;base64,iVBOR") && s.contains("\u{b5}m") && s.contains(">3: "));
        // A number per point, the scale bar and three distances have the dark edge.
        assert_eq!(s.matches("paint-order").count(), n + 4);
        // Of a picture reduced to half, the ruler ends lie at half their file pixels.
        let end = |k: f32| format!("x1=\"{:.1}\"", app.doc.rulers[0].a[0] / k);
        let reduced = annotated(&app.doc, &im, size, rgba.clone(), 2.0, false, false).unwrap();
        assert!(s.contains(&end(1.0)) && reduced.contains(&end(2.0)) && !reduced.contains(&end(1.0)));
        // The beam circle is to scale: a 100 um beam is as wide as 100 um on the picture, and the legend names it.
        app.doc.beam_um = 100.0;
        let b = annotated(&app.doc, &im, size, rgba.clone(), 1.0, false, false).unwrap();
        let r = 50.0 / um_per_pixel(&im, size[0] as f64);
        assert!(b.contains(&format!("r=\"{r:.1}\"")) && b.contains("beam diameter 100 \u{b5}m"), "{r}");
        app.doc.beam_um = 0.0;
        // Coloured by phase: the legend names the phase of a point on the picture.
        let first = &app.doc.spots[visible(&app.doc, &im, false, None)[0].0].phase;
        let t = annotated(&app.doc, &im, size, rgba.clone(), 1.0, false, true).unwrap();
        assert!(t.contains(&format!(">{}</text>", svg::esc(first))) && !s.contains(&format!(">{}</text>", svg::esc(first))), "{first}");
        let png = svg::png(&s, 1.0, Some(180.0)).unwrap();
        let out = image::load_from_memory(&png).unwrap();
        assert_eq!(out.width() as usize, size[0]);
        assert!(out.height() as usize > size[1]);
    }

    #[test]
    fn overviews_show_only_unclaimed_points_and_the_photo_confirms_places() {
        use mb_core::bse::Link;
        let image = |name: &str, links| Image { name: name.into(), mag: 100.0, pixel_um: 10.0, full: [100.0, 100.0], time: "2024/02/10 05:00:00".into(), links, ..Default::default() };
        // Eight points down the diagonal: olivine from Fo-rich (dark) to Fe-rich (bright).
        let spots = (0..8u32).map(|k| {
            let fe = 7.0 * k as f64;
            let spot = crate::Spot { group: "G".into(), sample: "S".into(), no: k + 1, oxides: vec![("SiO2".into(), 40.0), ("MgO".into(), 60.0 - fe), ("FeO".into(), fe)], total: 100.0, stage: Some([-(0.1 * k as f64 - 0.35), 0.1 * k as f64 - 0.35, 0.0]), time: "2024/02/10 06:00:00".into(), ..Default::default() };
            crate::SpotRow { spot, phase: "Olivine".into(), ..Default::default() }
        }).collect::<Vec<_>>();
        let links = (1..=6).map(|no| Link { group: "G".into(), sample: "S".into(), no, offset: [0.0; 2] }).collect();
        let doc = Doc { spots, images: vec![image("close-up", links), image("overview", vec![])], ..Default::default() };
        let ids = |k: usize, only| visible(&doc, &doc.images[k], only, None).iter().map(|p| p.0).collect::<Vec<_>>();
        assert_eq!((ids(0, true).len(), ids(1, true), ids(1, false).len()), (6, vec![6, 7], 8));
        // A photo that brightens from left to right agrees with the points; its mirror image contradicts them.
        let photo = |flip: bool| (0..100 * 100).flat_map(|p| { let x = (p % 100) as u8; let g = 2 * if flip { 99 - x } else { x }; [g, g, g, 255] }).collect::<Vec<u8>>();
        let r = |flip| photo_check(&check_points(&doc, &doc.images[0], [100, 100]), [100, 100], &photo(flip)).unwrap();
        assert!(r(false) == (6, 1.0) && r(true).1 == -1.0, "{:?} {:?}", r(false), r(true));
        // An olivine short of cations is to be reviewed although a group of two has no statistical outliers.
        let mut two = doc.spots[..2].to_vec();
        let pure = vec![("SiO2".to_string(), 42.7), ("MgO".to_string(), 57.3)];
        two.iter_mut().for_each(|r| (r.include, r.spot.oxides) = (true, pure.clone()));
        assert!(crate::spots::to_review(&two).is_empty());
        two[1].spot.oxides[0].1 = 48.0;
        assert_eq!(crate::spots::to_review(&two), [1]);
        // The rotation is set for the images of the same day and rotation only.
        let turned = |rotation, day: &str| Image { rotation, time: format!("{day} 05:00:00"), ..image("t", vec![]) };
        let mut images = vec![turned(90.0, "2024/02/10"), turned(90.0, "2024/02/10"), turned(90.0, "2024/02/11"), turned(0.0, "2024/02/10")];
        let first = images[0].clone();
        set_rotation(&mut images, &first, 2);
        assert_eq!(images.iter().map(|i| i.ignore_rotation).collect::<Vec<_>>(), [true, true, false, false]);
    }

    #[test]
    fn levels_and_scale_bar() {
        let (size, rgba) = shrink(([400, 100], vec![90; 160_000]), 100);
        assert!(size == [100, 25] && rgba.len() == 10_000 && rgba.iter().all(|v| *v == 90));
        assert_eq!(shrink(([2, 1], vec![7; 8]), 100).0, [2, 1]);
        assert_eq!(length_label(0.0), "no scale");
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
