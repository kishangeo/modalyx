//! BSE image viewer: numbered analysis points on the original image, with the
//! evidence for each point-image association.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use crate::{assign, App, Doc};
use eframe::egui;
use mb_core::bse::{Image, Status};
use mb_core::qc;

const LINKED: egui::Color32 = egui::Color32::from_rgb(90, 230, 110);
const IN_FIELD: egui::Color32 = egui::Color32::from_rgb(255, 215, 60);
const OTHER: egui::Color32 = egui::Color32::from_rgb(150, 160, 175);

fn load(ctx: &egui::Context, path: &str) -> Result<egui::TextureHandle, String> {
    let (size, rgba) = match image::open(path) {
        Ok(im) => {
            let im = im.to_rgba8();
            ([im.width() as usize, im.height() as usize], im.into_raw())
        }
        // JEOL saves its photos as 8-bit palette TIFF, which the `image` crate does not read.
        Err(e) => std::fs::read(path).ok().and_then(|b| palette_tiff(&b)).ok_or(format!("Cannot show {path}: {e}"))?,
    };
    Ok(ctx.load_texture(path, egui::ColorImage::from_rgba_unmultiplied(size, &rgba), egui::TextureOptions::LINEAR))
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

fn count(im: &Image, doc: &Doc, st: Status) -> usize {
    doc.spots.iter().filter(|r| im.status(&r.spot) == st).count()
}

impl App {
    pub(crate) fn ui_images(&mut self, ui: &mut egui::Ui) {
        if self.doc.images.is_empty() {
            ui.label("No images yet. \"Import JEOL session folder\" on the Analyses tab also collects every BSE image that has a JEOL sidecar (.txt) with a stage position, its .ipr calibration and its *_PosInfo.xml point list.");
            #[cfg(target_arch = "wasm32")]
            ui.label("The browser version cannot read session folders: use the Windows application for the image viewer.");
            return;
        }
        self.img = self.img.min(self.doc.images.len() - 1);
        let describe = |im: &Image, doc: &Doc| {
            format!("{}   x{}   {} linked, {} more in field", im.name, im.mag, count(im, doc, Status::LinkedInField), count(im, doc, Status::InField))
        };
        ui.horizontal_wrapped(|ui| {
            let current = describe(&self.doc.images[self.img], &self.doc);
            egui::ComboBox::from_id_salt("image").selected_text(current).width(520.0).show_ui(ui, |ui| {
                for k in 0..self.doc.images.len() {
                    let label = describe(&self.doc.images[k], &self.doc);
                    ui.selectable_value(&mut self.img, k, label);
                }
            });
            ui.add(egui::Slider::new(&mut self.zoom, 0.2..=4.0).text("zoom"));
            let im = &mut self.doc.images[self.img];
            ui.checkbox(&mut im.flip_x, "mirror X").on_hover_text("Default (JEOL JXA-8530F): image x runs against stage X.");
            ui.checkbox(&mut im.flip_y, "mirror Y").on_hover_text("Default: image y runs with stage Y.");
            if im.rotation != 0.0 {
                ui.checkbox(&mut im.reverse_rotation, "reverse rotation").on_hover_text("Apply the recorded scan rotation in the opposite sense.");
            }
            ui.checkbox(&mut self.linked_only, "linked points only");
        });
        let im = self.doc.images[self.img].clone();
        ui.label(format!(
            "{} {}; {:.4} um/pixel; scan rotation {} deg; centre X {:.4} Y {:.4} mm; position file names {} points.",
            im.signal, im.time, im.pixel_um, im.rotation + 0.0, im.stage[0], im.stage[1], im.links.len()
        ));
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(LINKED, "green: named by this image's position file and inside the field");
            ui.colored_label(IN_FIELD, "yellow: inside the calibrated field only (no acquisition link)");
            ui.colored_label(OTHER, "grey: in the field by coordinates but analysed on another date");
            ui.label("white ring: confirmed by you");
        });
        let warn = ui.visuals().warn_fg_color;
        let conflicts = count(&im, &self.doc, Status::LinkedOutside);
        if conflicts > 0 {
            ui.colored_label(warn, format!("{conflicts} points are named by the position file but fall outside the calibrated field: review the stage calibration or the link."));
        }
        if im.rotation != 0.0 {
            ui.colored_label(warn, "Rotated scan: the rotation sense has not been checked against a reference image. Compare landmarks before trusting these positions.");
        }
        if self.tex.as_ref().map(|t| t.0.as_str()) != Some(im.path.as_str()) {
            self.tex = Some((im.path.clone(), load(ui.ctx(), &im.path)));
        }
        ui.separator();

        let sel = self.sel.filter(|&i| i < self.doc.spots.len());
        let mut goto = None;
        egui::SidePanel::right("spot").resizable(true).default_width(300.0).show_inside(ui, |ui| {
            let Some(i) = sel else {
                ui.label("Click a point to see the analysis and the evidence for its place on this image.");
                return;
            };
            let Doc { spots, images, decisions, .. } = &mut self.doc;
            let r = &mut spots[i];
            crate::theme::section(ui, &r.spot.id());
            ui.label(format!("{}\n{}\n{}", r.spot.comment, r.spot.time, r.spot.source));
            ui.label(format!("Total {:.2} wt.% ({})", r.spot.total, qc::total_flag(&r.phase, r.spot.total).label()));
            egui::ComboBox::from_id_salt("viewer phase").selected_text(r.phase.clone()).width(200.0).show_ui(ui, |ui| {
                for (name, _) in qc::CHOICES {
                    if ui.selectable_label(r.phase == name, name).clicked() {
                        assign(r, name);
                    }
                }
            });
            if let Some((choice, why)) = r.hint.first().cloned() {
                ui.horizontal(|ui| {
                    ui.label(format!("Suggested: {choice}")).on_hover_text(why);
                    if r.phase != choice && ui.small_button("use").clicked() {
                        assign(r, &choice);
                    }
                });
            }
            ui.checkbox(&mut r.include, "Include in the phase mean");
            ui.add(egui::TextEdit::singleline(&mut r.reason).hint_text("Reason / note").desired_width(220.0));
            ui.separator();
            ui.strong("Your verdict for the image shown");
            let id = r.spot.id();
            let at = decisions.iter().position(|d| d.spot == id && d.image == im.name);
            let state = at.map(|k| decisions[k].confirmed);
            let mut set = None;
            ui.horizontal(|ui| {
                if ui.selectable_label(state == Some(true), "Belongs here").clicked() {
                    set = Some(Some(true));
                }
                if ui.selectable_label(state == Some(false), "Does not belong").clicked() {
                    set = Some(Some(false));
                }
                if at.is_some() && ui.small_button("clear").clicked() {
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
                ui.add(egui::TextEdit::singleline(&mut d.reason).hint_text("Why (kept with the project)").desired_width(220.0));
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
        });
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
        egui::ScrollArea::both().show(ui, |ui| {
            let (rect, resp) = ui.allocate_exact_size(tex.size_vec2() * self.zoom, egui::Sense::click());
            let painter = ui.painter_at(rect);
            painter.image(tex.id(), rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
            // A photo with its label bar attached is taller than the calibrated frame: the frame is the top part.
            let frame_h = (rect.width() * (im.full[1] / im.full[0]) as f32).min(rect.height());
            let mut hit = None;
            for (i, r) in self.doc.spots.iter().enumerate() {
                let st = im.status(&r.spot);
                let id = r.spot.id();
                let verdict = self.doc.decisions.iter().find(|d| d.spot == id && d.image == im.name).map(|d| d.confirmed);
                let col = match st {
                    _ if verdict == Some(false) && sel != Some(i) => continue,
                    Status::LinkedInField => LINKED,
                    Status::InField if !self.linked_only || verdict == Some(true) => IN_FIELD,
                    Status::OtherDate if !self.linked_only || verdict == Some(true) => OTHER,
                    _ => continue,
                };
                let Some([u, v]) = r.spot.stage.map(|p| im.locate(p)) else { continue };
                let pos = rect.min + egui::vec2(u as f32 * rect.width(), v as f32 * frame_h);
                let chosen = sel == Some(i);
                if verdict == Some(true) {
                    painter.circle_stroke(pos, 10.0, egui::Stroke::new(1.5_f32, egui::Color32::WHITE));
                }
                painter.circle_stroke(pos, if chosen { 8.0 } else { 5.0 }, egui::Stroke::new(if chosen { 2.5_f32 } else { 1.5 }, col));
                painter.text(pos + egui::vec2(7.0, -5.0), egui::Align2::LEFT_BOTTOM, r.spot.no.to_string(), egui::FontId::proportional(13.0), col);
                if resp.hover_pos().is_some_and(|h| h.distance(pos) < 9.0) {
                    hit = Some((i, st));
                }
            }
            if let Some((i, st)) = hit {
                let r = &self.doc.spots[i];
                if resp.clicked() {
                    self.sel = Some(i);
                }
                resp.on_hover_text(format!("{}\n{}\ntotal {:.2} wt.%\n{}", r.spot.id(), r.phase, r.spot.total, st.label()));
            }
        });
    }
}
