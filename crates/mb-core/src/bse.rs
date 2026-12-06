//! BSE images of a JEOL session: where each analysed point falls on each image.
//!
//! Two separate questions are answered for a (spot, image) pair:
//! - explicit link: the image's `*_PosInfo.xml` names the point (acquisition metadata);
//! - spatial match: the spot's stage position falls inside the calibrated field of view.
//!
//! Stage-to-pixel convention (JEOL JXA-8530F, checked against the instrument's own
//! "datapoints" screenshot of one session): image x runs against stage X,
//! image y runs with stage Y, the image centre is the recorded stage position.
//! `flip_x` / `flip_y` are the knobs for an instrument set up the other way.
//!
//! The scan rotation is read from the `.txt` sidecar: the `.ipr` writes the same rotation with
//! the opposite sign (all 217 rotated images of the PRL sessions 2023-2026). Some sessions record
//! a rotation the microscope did not apply (342 degrees, 5-6 Feb 2024: image registration against
//! the overview and the phase chemistry of the points both say "no rotation"); `ignore_rotation`
//! is the knob for those.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use crate::jeol::Spot;
use serde::{Deserialize, Serialize};

/// A point named by an image's `*_PosInfo.xml`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Link {
    /// Project folder and `*_QNT` folder of the DataString path (stg.qnt group and sample).
    pub group: String,
    pub sample: String,
    pub no: u32,
    /// `ImageOffset` as written (recorded, not applied: its convention is undocumented).
    pub offset: [f64; 2],
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Image {
    pub path: String,
    pub name: String,
    pub mag: f64,
    /// Micrometres per pixel of the full-size frame.
    pub pixel_um: f64,
    /// Scan rotation in degrees as recorded.
    pub rotation: f64,
    /// Stage X, Y (mm) of the image centre.
    pub stage: [f64; 2],
    /// Full-size frame in pixels, without the label bar.
    pub full: [f64; 2],
    pub signal: String,
    pub time: String,
    pub links: Vec<Link>,
    pub flip_x: bool,
    pub flip_y: bool,
    /// Apply the recorded scan rotation in the opposite sense.
    #[serde(default)]
    pub reverse_rotation: bool,
    /// The recorded scan rotation was not applied by the microscope.
    #[serde(default)]
    pub ignore_rotation: bool,
}

/// Analyses further than this from the image, in time, are taken to be from another mount or session.
pub const SESSION_HOURS: f64 = 12.0;

/// Minutes since 0000-03-01 of a "YYYY/MM/DD HH:MM[:SS]" time (any separators); None for other layouts.
fn minutes(t: &str) -> Option<i64> {
    let n: Vec<i64> = t.split(|c: char| !c.is_ascii_digit()).filter(|s| !s.is_empty()).map(|s| s.parse().ok()).collect::<Option<_>>()?;
    let (y, m, d, hh, mm) = (*n.first()?, *n.get(1)?, *n.get(2)?, *n.get(3)?, *n.get(4)?);
    if y < 1900 || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Days from the civil date (H. Hinnant's algorithm).
    let y = if m <= 2 { y - 1 } else { y };
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let days = y * 365 + y / 4 - y / 100 + y / 400 + doy;
    Some(days * 1440 + hh * 60 + mm)
}

/// Scan rotation (degrees) written in a JEOL image sidecar.
pub fn sidecar_rotation(txt: &str) -> Option<f64> {
    key(txt, "SM_SCAN_ROTATION")?.parse().ok()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Status {
    /// Named by the image's position file and inside the field.
    LinkedInField,
    /// Inside the calibrated field, not named by a position file.
    InField,
    /// Named by the position file but outside the calibrated field: review.
    LinkedOutside,
    /// Inside the field by coordinates, but analysed in another session than the image: probably another mount.
    OtherDate,
    Outside,
    /// The spot has no stage position.
    NoPosition,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::LinkedInField => "explicit acquisition link; inside calibrated field",
            Status::InField => "inside calibrated field; no explicit link",
            Status::LinkedOutside => "conflict: explicit link but outside calibrated field",
            Status::OtherDate => "inside field by coordinates, but analysed more than 12 hours from the image (likely another mount)",
            Status::Outside => "outside field",
            Status::NoPosition => "insufficient metadata: no stage position",
        }
    }
}

fn key<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.lines().find_map(|l| l.trim_start_matches('$').strip_prefix(name)?.strip_prefix(' ')).map(str::trim)
}

fn nums(s: &str) -> Vec<f64> {
    s.split_whitespace().filter_map(|v| v.parse().ok()).collect()
}

/// JEOL image sidecar (`image005.txt`) plus, when present, its `.ipr` calibration.
/// `None` when the text is not an image sidecar with a stage position.
pub fn parse_sidecar(txt: &str, ipr: Option<&str>) -> Option<Image> {
    let ipr = ipr.unwrap_or("");
    let stage = nums(key(ipr, "XM_VIEW_IMG_STAGE_POS%0").or(key(txt, "CM_STAGE_POS"))?);
    let mag: f64 = key(txt, "CM_MAG")?.parse().ok()?;
    let full = nums(key(txt, "CM_FULL_SIZE").unwrap_or("1280 960"));
    if stage.len() < 2 || full.len() < 2 || mag <= 0.0 || full[0] <= 0.0 || full[1] <= 0.0 {
        return None;
    }
    // Without the .ipr the pixel pitch follows from the magnification (120 mm reference width).
    let pixel_um = key(ipr, "XM_VIEW_IMG_PIXEL_SIZE%0").and_then(|v| v.parse().ok()).unwrap_or(120_000.0 / (mag * full[0]));
    let from_ipr = key(ipr, "XM_VIEW_IMG_SCAN_ROTATION%0").and_then(|v| v.parse::<f64>().ok()).map(|r| -r);
    let rotation = sidecar_rotation(txt).or(from_ipr).unwrap_or(0.0);
    Some(Image {
        mag,
        pixel_um,
        rotation,
        stage: [stage[0], stage[1]],
        full: [full[0], full[1]],
        signal: key(txt, "CM_SIGNAL").unwrap_or("").to_string(),
        time: format!("{} {}", key(txt, "CM_DATE").unwrap_or(""), key(txt, "CM_TIME").unwrap_or("")),
        ..Default::default()
    })
}

/// Points named in a `*_PosInfo.xml` (DataString `...;project\QNT folder;point;0`).
pub fn parse_posinfo(xml: &str) -> Vec<Link> {
    let tag = |block: &str, t: &str| -> Option<String> {
        let a = block.find(&format!("<{t}>"))? + t.len() + 2;
        let b = block[a..].find(&format!("</{t}>"))? + a;
        Some(block[a..b].trim().to_string())
    };
    let mut out = vec![];
    for block in xml.split("<AnalysisPositionData>").skip(1) {
        let Some(data) = tag(block, "DataString") else { continue };
        let f: Vec<&str> = data.split(';').collect();
        if f.len() < 5 {
            continue;
        }
        let mut path = f[3].rsplit(['\\', '/']);
        let sample = path.next().unwrap_or("").to_string();
        let group = path.next().unwrap_or("").to_string();
        let off = nums(&tag(block, "ImageOffset").unwrap_or_default());
        out.push(Link { group, sample, no: f[4].trim().parse().unwrap_or(0), offset: [*off.first().unwrap_or(&0.0), *off.get(1).unwrap_or(&0.0)] });
    }
    out
}

impl Image {
    /// Position as fractions (0..1 from the top-left) of the full-size frame.
    pub fn locate(&self, stage: [f64; 3]) -> [f64; 2] {
        let (dx, dy) = ((stage[0] - self.stage[0]) * 1000.0, (stage[1] - self.stage[1]) * 1000.0);
        let angle = if self.ignore_rotation { 0.0 } else if self.reverse_rotation { -self.rotation } else { self.rotation };
        let (s, c) = angle.to_radians().sin_cos();
        let (rx, ry) = (c * dx - s * dy, s * dx + c * dy);
        let sx = if self.flip_x { 1.0 } else { -1.0 };
        let sy = if self.flip_y { -1.0 } else { 1.0 };
        [0.5 + sx * rx / (self.pixel_um * self.full[0]), 0.5 + sy * ry / (self.pixel_um * self.full[1])]
    }

    pub fn linked(&self, s: &Spot) -> bool {
        self.links.iter().any(|l| l.no == s.no && l.sample == s.sample && (l.group.is_empty() || s.group.is_empty() || l.group == s.group))
    }

    /// Analysed more than SESSION_HOURS from the image (a run through midnight stays one session);
    /// the calendar date decides when a time cannot be read.
    fn other_session(&self, s: &Spot) -> bool {
        match (minutes(&s.time), minutes(&self.time)) {
            (Some(a), Some(b)) => (a - b).abs() as f64 > SESSION_HOURS * 60.0,
            _ => s.time.len() >= 10 && self.time.len() >= 10 && s.time[..10] != self.time[..10],
        }
    }

    pub fn status(&self, s: &Spot) -> Status {
        let linked = self.linked(s);
        let inside = s.stage.map(|p| self.locate(p)).map(|[u, v]| (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v));
        match (linked, inside) {
            (true, Some(true)) => Status::LinkedInField,
            (false, Some(true)) if self.other_session(s) => Status::OtherDate,
            (false, Some(true)) => Status::InField,
            (true, _) => Status::LinkedOutside,
            (false, Some(false)) => Status::Outside,
            (false, None) => Status::NoPosition,
        }
    }
}

/// Best image for a spot: an explicit link first, then the highest magnification containing it.
pub fn best(images: &[Image], s: &Spot) -> Option<usize> {
    let rank = |i: &Image| match i.status(s) {
        Status::LinkedInField => 3.0e6 + i.mag,
        Status::LinkedOutside => 2.0e6 + i.mag,
        Status::InField => 1.0e6 + i.mag,
        _ => 0.0,
    };
    let (k, r) = images.iter().map(rank).enumerate().max_by(|a, b| a.1.total_cmp(&b.1))?;
    (r > 0.0).then_some(k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sidecar_posinfo_and_orientation() {
        let txt = "$CM_MAG 80\n$$SM_SCAN_ROTATION 0.00\n$CM_SIGNAL COMPO\n$CM_STAGE_POS -20.9939 23.9242 11.4205 0 0 0\n$CM_FULL_SIZE 1280 960\n";
        let mut im = parse_sidecar(txt, None).unwrap();
        assert!((im.pixel_um - 1.171875).abs() < 1e-9);
        let ipr = "$XM_VIEW_IMG_PIXEL_SIZE%0 1.1719\n$XM_VIEW_IMG_STAGE_POS%0 -20.9939 23.9242 11.4205\n";
        assert_eq!(parse_sidecar(txt, Some(ipr)).unwrap().pixel_um, 1.1719);
        assert!(parse_sidecar("some notes", None).is_none());
        im.links = parse_posinfo(
            "<AnalysisPositionData><DataString>NEW;E:\\;QNTICON;LAB\\RUN\\P\\P_0001_QNT;7;0</DataString><ImageOffset>0 0.5</ImageOffset></AnalysisPositionData>",
        );
        assert_eq!(im.links, vec![Link { group: "P".into(), sample: "P_0001_QNT".into(), no: 7, offset: [0.0, 0.5] }]);
        // Larger stage X is further left, larger stage Y further down.
        let [u, v] = im.locate([-20.2819, 23.8336, 11.41]);
        assert!((u * 1280.0 - 32.4).abs() < 0.5 && (v * 960.0 - 402.7).abs() < 0.5, "{u} {v}");
        let spot = |no, stage| Spot { group: "P".into(), sample: "P_0001_QNT".into(), no, stage, ..Default::default() };
        assert_eq!(im.status(&spot(7, Some([-20.2819, 23.8336, 0.0]))), Status::LinkedInField);
        assert_eq!(im.status(&spot(8, Some([-20.2819, 23.8336, 0.0]))), Status::InField);
        assert_eq!(im.status(&spot(7, Some([-25.0, 23.8, 0.0]))), Status::LinkedOutside);
        assert_eq!(im.status(&spot(8, None)), Status::NoPosition);
        im.time = "2023/04/09 17:57:37".into();
        let later = Spot { time: "2024/02/10 06:22:07".into(), ..spot(8, Some([-20.2819, 23.8336, 0.0])) };
        assert_eq!(im.status(&later), Status::OtherDate);
        // A run through midnight is one session; half a day later is another.
        let at = |t: &str| Spot { time: t.into(), ..spot(8, Some([-20.2819, 23.8336, 0.0])) };
        assert_eq!(im.status(&at("2023/04/10 02:39:43")), Status::InField);
        assert_eq!(im.status(&at("2023/04/10 06:30:00")), Status::OtherDate);
        assert_eq!(im.status(&at("2023/04/09 05:00:00")), Status::OtherDate);
        // Without a readable time the calendar date still decides.
        assert_eq!(im.status(&at("2023/04/09")), Status::InField);
        assert_eq!(im.status(&at("2023/04/10")), Status::OtherDate);
        assert_eq!(best(&[im], &spot(8, Some([-25.0, 23.8, 0.0]))), None);
    }

    #[test]
    fn rotation_from_txt_and_negated_ipr() {
        // 19120 ZTL_1 (5 Feb 2024): the instrument's own point screenshot puts point 1 at (895, 336) of 1280 x 960.
        let txt = "$CM_MAG 270\n$$SM_SCAN_ROTATION 342.00\n$CM_STAGE_POS 17.7204 -21.2917 11.3465 0 0 0\n$CM_FULL_SIZE 1280 960\n";
        let mut im = parse_sidecar(txt, Some("$XM_VIEW_IMG_SCAN_ROTATION%0 -342.0000\n")).unwrap();
        assert_eq!(im.rotation, 342.0);
        let [u, v] = im.locate([17.6504, -21.3668, 11.3465]);
        assert!((u * 1280.0 - 895.0).abs() < 6.0 && (v * 960.0 - 336.0).abs() < 6.0, "{u} {v}");
        // Not applied: the point stays where the stage offset alone puts it.
        im.ignore_rotation = true;
        let [u, v] = im.locate([17.6504, -21.3668, 11.3465]);
        assert!((u * 1280.0 - 841.0).abs() < 2.0 && (v * 960.0 - 263.0).abs() < 2.0, "{u} {v}");
        // Only the .ipr: its sign is turned round.
        let bare = "$CM_MAG 95\n$CM_STAGE_POS -21.7793 18.9830 11.0610 0 0 0\n";
        assert_eq!(parse_sidecar(bare, Some("$XM_VIEW_IMG_SCAN_ROTATION%0 -350.0000\n")).unwrap().rotation, 350.0);
        assert_eq!(minutes("2024/03/01 00:00:00").unwrap() - minutes("2024/02/28 23:00:00").unwrap(), 25 * 60);
    }
}
