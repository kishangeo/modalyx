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
//! A linked point is drawn where the instrument itself draws it: the stage position turned by the scan
//! rotation, plus the `ImageOffset` of the position file (mm, in the image's own axes). Checked against the
//! instrument's point screenshots of 34 point sets: median distance 0.6 um with the offset, 6 um without.
//!
//! The scan rotation is read from the `.txt` sidecar; the `.ipr` writes the rotation the microscope
//! applied, with the opposite sign. Some sessions record a rotation in the `.txt` that was not applied
//! (the `.ipr` says 0, close-ups register on the overviews without it, and the phase chemistry of the
//! points agrees): `settle` finds those from the files, `ignore_rotation` is the knob.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use crate::jeol::Spot;
use serde::{Deserialize, Serialize};

/// Mean atomic number of a composition in wt.%, by mass; what is missing from 100 % counts as oxygen (volatiles).
/// The grey level of a BSE image follows it, which lets a photo confirm where points were placed.
pub fn mean_z(c: &crate::comp::Comp) -> f64 {
    const Z: [f64; crate::comp::N] = [10.80, 16.39, 10.65, 18.95, 21.99, 21.17, 10.41, 16.58, 10.23, 17.13, 11.06, 14.0, 7.22, 7.45];
    let total: f64 = c.iter().sum();
    (c.iter().zip(Z).map(|(v, z)| v * z).sum::<f64>() + 8.0 * (100.0 - total).max(0.0)) / total.max(100.0)
}

/// A point named by an image's `*_PosInfo.xml`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Link {
    /// Project folder and `*_QNT` folder of the DataString path (stg.qnt group and sample).
    pub group: String,
    pub sample: String,
    pub no: u32,
    /// `ImageOffset` as written: mm in the image's own axes, from where the stage position alone
    /// puts the point to where the instrument draws it.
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
    /// The rotation choice is made, by the calibration file, the points or the user: `settle` keeps it.
    #[serde(default)]
    pub settled: bool,
}

/// Analyses further than this from the image, in time, are taken to be from another mount or session.
pub const SESSION_HOURS: f64 = 12.0;

/// Where the recorded rotation was not applied, a mark the operator set by hand is taken as the place of
/// the analysis when it lies this close (um) to the stage position; further off, the stage position is.
/// (Marks that agree lie within 20 um and the rest beyond 27 um in the one such session at hand.)
const MARK_UM: f64 = 20.0;

/// More than SESSION_HOURS apart (a run through midnight stays one session); the calendar date decides when one
/// of the times holds no hour. Times that cannot be read, or that agree in one of their readings, are not apart.
fn apart(a: &str, b: &str) -> bool {
    let (a, b) = (readings(a), readings(b));
    let near = |x: &(i64, Option<i64>), y: &(i64, Option<i64>)| match (x.1, y.1) {
        (Some(p), Some(q)) => ((x.0 - y.0) * 1440 + p - q).abs() as f64 <= SESSION_HOURS * 60.0,
        _ => x.0 == y.0,
    };
    !a.is_empty() && !b.is_empty() && !a.iter().any(|x| b.iter().any(|y| near(x, y)))
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(f64::total_cmp);
    v[v.len() / 2]
}

/// The day (counted from 0000-03-01) and the minute of a written time, in any usual order: "2026/01/05 10:30:00",
/// "05.01.2026 10:30", "5-Jan-26 2:30 PM", "Mon Jan 5 10:30:00 2026". Where day and month cannot be told apart
/// ("05/01/2026") both readings are given, day first. Empty when no date can be read.
fn readings(t: &str) -> Vec<(i64, Option<i64>)> {
    const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
    let t = t.to_ascii_lowercase();
    // The T of "2026-01-05T10:30".
    let c: Vec<char> = t.chars().collect();
    let digit = |k: Option<usize>| k.and_then(|k| c.get(k)).is_some_and(char::is_ascii_digit);
    let t: String = c.iter().enumerate().map(|(k, &x)| if x == 't' && digit(k.checked_sub(1)) && digit(Some(k + 1)) { ' ' } else { x }).collect();
    let (mut month, mut nums, mut clock) = (None, vec![], None);
    for word in t.split(|c: char| c.is_whitespace() || c == ',') {
        if let Some((h, m)) = word.split_once(':') {
            let m: String = m.chars().take_while(char::is_ascii_digit).collect();
            clock = clock.or(h.parse::<i64>().ok().zip(m.parse::<i64>().ok()));
            continue;
        }
        for part in word.split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()) {
            match part.parse::<i64>() {
                Ok(n) => nums.push(n),
                Err(_) => month = month.or(MONTHS.iter().position(|m| part.starts_with(m)).map(|m| m as i64 + 1)),
            }
        }
    }
    // "2026.01.05 10.30.15"
    if clock.is_none() && month.is_none() && nums.len() >= 5 {
        clock = Some((nums[3], nums[4]));
    }
    let half = |w: &str| t.contains(w) || t.contains(&format!("{}.m", &w[..1]));
    let minute = clock.map(|(h, m)| match h {
        12 if half("am") => m,
        1..=11 if half("pm") => (h + 12) * 60 + m,
        _ => h * 60 + m,
    });
    let tries: Vec<[i64; 3]> = match (month, &nums[..]) {
        (Some(m), &[a, b, ..]) => vec![[b, m, a], [a, m, b]],
        (None, &[a, b, c, ..]) => vec![[a, b, c], [c, b, a], [c, a, b]],
        _ => vec![],
    };
    let mut out: Vec<(i64, Option<i64>)> = vec![];
    for [y, m, d] in tries {
        // "26" is 2026; a year of four digits leaves no doubt which number it is.
        let y = if (0..100).contains(&y) && !nums.iter().any(|n| *n >= 1900) { y + 2000 } else { y };
        if !(1900..3000).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
            continue;
        }
        // Days from the civil date (H. Hinnant's algorithm).
        let y = if m <= 2 { y - 1 } else { y };
        let day = y * 365 + y / 4 - y / 100 + y / 400 + (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
        if !out.iter().any(|o| o.0 == day) {
            out.push((day, minute));
        }
    }
    out
}

/// Minutes since 0000-03-01 of a written date and time (see `readings`); None without a date or an hour.
pub fn minutes(t: &str) -> Option<i64> {
    let (day, minute) = readings(t).into_iter().next()?;
    Some(day * 1440 + minute?)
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
    // The .ipr holds the rotation the microscope applied: 0 beside a rotation in the .txt means "not applied".
    let applied = from_ipr.filter(|_| rotation % 360.0 != 0.0).map(|r| r % 360.0 != 0.0);
    Some(Image {
        mag,
        pixel_um,
        rotation,
        ignore_rotation: applied == Some(false),
        settled: applied.is_some(),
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
    /// The rotation in use: as recorded unless a knob says otherwise.
    fn angle(&self) -> f64 {
        if self.ignore_rotation { 0.0 } else if self.reverse_rotation { -self.rotation } else { self.rotation }
    }

    /// Stage position from the image centre, turned by `angle`: micrometres in the scan axes.
    fn turned(&self, stage: [f64; 3], angle: f64) -> [f64; 2] {
        let (dx, dy) = ((stage[0] - self.stage[0]) * 1000.0, (stage[1] - self.stage[1]) * 1000.0);
        let (s, c) = angle.to_radians().sin_cos();
        [c * dx - s * dy, s * dx + c * dy]
    }

    /// Scan-axis micrometres as fractions (0..1 from the top-left) of the full-size frame.
    fn frac(&self, [rx, ry]: [f64; 2]) -> [f64; 2] {
        let sx = if self.flip_x { 1.0 } else { -1.0 };
        let sy = if self.flip_y { -1.0 } else { 1.0 };
        [0.5 + sx * rx / (self.pixel_um * self.full[0]), 0.5 + sy * ry / (self.pixel_um * self.full[1])]
    }

    /// Where a stage position alone falls, as fractions (0..1 from the top-left) of the full-size frame.
    pub fn locate(&self, stage: [f64; 3]) -> [f64; 2] {
        self.frac(self.turned(stage, self.angle()))
    }

    fn link(&self, s: &Spot) -> Option<&Link> {
        // Folder names as the position file and the analysis file write them: the case can differ.
        self.links.iter().find(|l| l.no == s.no && l.sample.eq_ignore_ascii_case(&s.sample) && (l.group.is_empty() || s.group.is_empty() || l.group.eq_ignore_ascii_case(&s.group)))
    }

    pub fn linked(&self, s: &Spot) -> bool {
        self.link(s).is_some()
    }

    /// Where the analysis is drawn, as fractions of the full-size frame; None without a stage position.
    /// A linked point goes where the instrument drew its mark. Where the rotation in use is not the recorded
    /// one, the mark counts only when it was set by hand (an offset) and agrees with the stage position.
    pub fn place(&self, s: &Spot) -> Option<[f64; 2]> {
        let stage = s.stage?;
        let by_stage = self.turned(stage, self.angle());
        let Some(l) = self.link(s) else { return Some(self.frac(by_stage)) };
        let r = self.turned(stage, self.rotation);
        let mark = [r[0] + l.offset[0] * 1000.0, r[1] + l.offset[1] * 1000.0];
        let agrees = l.offset != [0.0; 2] && (mark[0] - by_stage[0]).hypot(mark[1] - by_stage[1]) <= MARK_UM;
        Some(self.frac(if self.angle() == self.rotation || agrees { mark } else { by_stage }))
    }

    /// The same frame saved twice (as `ZTR_1.tif` and `image003.bmp`): same centre, magnification, rotation and session.
    fn same_frame(&self, o: &Image) -> bool {
        self.mag == o.mag && self.rotation == o.rotation && (self.stage[0] - o.stage[0]).abs() < 1e-4 && (self.stage[1] - o.stage[1]).abs() < 1e-4 && !apart(&self.time, &o.time)
    }

    pub fn status(&self, s: &Spot) -> Status {
        let linked = self.linked(s);
        let inside = self.place(s).map(|[u, v]| (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v));
        match (linked, inside) {
            (true, Some(true)) => Status::LinkedInField,
            (false, Some(true)) if apart(&s.time, &self.time) => Status::OtherDate,
            (false, Some(true)) => Status::InField,
            (true, _) => Status::LinkedOutside,
            (false, Some(false)) => Status::Outside,
            (false, None) => Status::NoPosition,
        }
    }
}

/// Run after every import and project load. Frames saved twice share their point lists (only one of the two
/// has a position file; where both do, the one with offsets is the one the points were placed on). A recorded
/// scan rotation the microscope did not apply is found from marks set by hand: they lie far from the stage
/// positions with the rotation and close without it. The other images of that session follow.
pub fn settle(images: &mut [Image], spots: &[&Spot]) {
    for a in 0..images.len() {
        for b in 0..images.len() {
            if a == b || images[b].links.is_empty() || !images[a].same_frame(&images[b]) {
                continue;
            }
            for l in images[b].links.clone() {
                match images[a].links.iter_mut().find(|m| m.no == l.no && m.sample == l.sample && m.group == l.group) {
                    Some(m) if m.offset == [0.0; 2] => m.offset = l.offset,
                    Some(_) => {}
                    None => images[a].links.push(l),
                }
            }
        }
    }
    for im in images.iter_mut().filter(|i| i.rotation % 360.0 != 0.0 && !i.settled) {
        let (mut offset, mut left) = (vec![], vec![]);
        for l in im.links.iter().filter(|l| l.offset != [0.0; 2]) {
            let Some(stage) = spots.iter().find(|s| im.link(s) == Some(l)).and_then(|s| s.stage) else { continue };
            let (r, plain) = (im.turned(stage, im.rotation), im.turned(stage, 0.0));
            offset.push(l.offset[0].hypot(l.offset[1]) * 1000.0);
            left.push((r[0] + l.offset[0] * 1000.0 - plain[0]).hypot(r[1] + l.offset[1] * 1000.0 - plain[1]));
        }
        if offset.len() >= 4 && median(&mut left) < 0.5 * median(&mut offset) {
            (im.ignore_rotation, im.settled) = (true, true);
        }
    }
    let found: Vec<(f64, String)> = images.iter().filter(|i| i.ignore_rotation && i.settled).map(|i| (i.rotation, i.time.clone())).collect();
    for im in images.iter_mut().filter(|i| !i.settled) {
        if found.iter().any(|(r, t)| *r == im.rotation && !apart(t, &im.time)) {
            im.ignore_rotation = true;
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
        assert!(!apart("123456789\u{e9} 2026", "1234567890 2026")); // a letter of two bytes at the cut
        // Without a readable time the calendar date still decides.
        assert_eq!(im.status(&at("2023/04/09")), Status::InField);
        assert_eq!(im.status(&at("2023/04/10")), Status::OtherDate);
        assert_eq!(best(&[im], &spot(8, Some([-25.0, 23.8, 0.0]))), None);
    }

    #[test]
    fn dates_in_every_usual_layout() {
        let jeol = "2026/01/05 14:30:00";
        for t in ["2026-01-05T14:30:00Z", "05/01/2026 14:30", "1/5/2026 2:30:15 PM", "05.01.2026 14:30", "5-Jan-26 14:30", "Mon Jan 5 14:30:00 2026", "14:30:00 05-01-2026", "2026.01.05 14.30.15", "5 January 2026, 2:30 p.m.", "2026-01-05", "05/01/2026"] {
            assert!(!apart(t, jeol), "{t}");
            assert!(minutes(t).is_none_or(|m| [minutes(jeol).unwrap(), minutes("2026/05/01 14:30").unwrap()].contains(&m)), "{t}");
        }
        for t in ["2026/01/07 14:30", "07/01/2026 14:30", "5-Mar-26 14:30", "5-Jan-2025 14:30", "2026-01-04"] {
            assert!(apart(t, jeol), "{t}");
        }
        assert_eq!(minutes("1/13/2026 12:05 AM").unwrap() - minutes("2026-01-12 23:55").unwrap(), 10);
        // Nothing to compare: not taken for another session.
        assert!(["", "46027.4375", "10:30:00", "run 5", "12", "99/99/2026 10:00"].iter().all(|t| !apart(t, jeol) && minutes(t).is_none()));
    }

    #[test]
    fn rotation_from_txt_and_negated_ipr() {
        // A rotated image whose point screenshot from the instrument puts point 1 at (895, 336) of 1280 x 960.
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

    fn posinfo(points: &[(u32, f64, f64)]) -> String {
        points.iter().map(|(no, x, y)| format!("<AnalysisPositionData><DataString>NEW;E:\\;QNTICON;LAB\\RUN\\P\\P_0001_QNT;{no};0</DataString><ImageOffset>{x} {y}</ImageOffset></AnalysisPositionData>")).collect()
    }

    fn spot(no: u32, x: f64, y: f64) -> Spot {
        Spot { group: "P".into(), sample: "P_0001_QNT".into(), no, stage: Some([x, y, 11.0]), time: "2024/02/10 05:00:00".into(), ..Default::default() }
    }

    #[test]
    fn offset_of_the_position_file_and_frames_saved_twice() {
        // 0.2 um per pixel; the point is 20 um from the centre along stage X.
        let txt = "$CM_MAG 468.75\n$$SM_SCAN_ROTATION 0.00\n$CM_STAGE_POS 10.0000 -20.0000 11.0 0 0 0\n$CM_FULL_SIZE 1280 960\n$CM_DATE 2024/02/10\n$CM_TIME 04:59:11\n";
        let mut tif = parse_sidecar(txt, None).unwrap();
        tif.links = parse_posinfo(&posinfo(&[(1, -0.0072, 0.0004)]));
        let s = spot(1, 10.02, -20.0);
        let (by_stage, drawn) = (tif.locate(s.stage.unwrap()), tif.place(&s).unwrap());
        // The mark is 7.2 um = 36 px to the right of the stage position and 0.4 um = 2 px below it.
        assert!((by_stage[0] * 1280.0 - 540.0).abs() < 1e-6 && ((drawn[0] - by_stage[0]) * 1280.0 - 36.0).abs() < 1e-6 && ((drawn[1] - by_stage[1]) * 960.0 - 2.0).abs() < 1e-6, "{by_stage:?} {drawn:?}");
        // An unlinked point is placed by its stage position alone.
        assert_eq!(tif.place(&spot(2, 10.02, -20.0)), Some(by_stage));
        // An offset can carry a linked point over the edge of the field, or back into it.
        tif.links = parse_posinfo(&posinfo(&[(1, 0.1100, 0.0)]));
        assert_eq!(tif.status(&s), Status::LinkedOutside);
        tif.links = parse_posinfo(&posinfo(&[(1, -0.0072, 0.0004)]));
        // The same frame saved as a .bmp with the .ipr, its position file without offsets and a point more.
        let mut bmp = parse_sidecar(txt, Some("$XM_VIEW_IMG_PIXEL_SIZE%0 0.2000\n$XM_VIEW_IMG_SCAN_ROTATION%0 -0.0000\n")).unwrap();
        bmp.links = parse_posinfo(&posinfo(&[(1, 0.0, 0.0), (3, 0.0, 0.0)]));
        // Another frame of the session, and the first frame's place on another day: neither shares.
        let next = parse_sidecar(&txt.replace("10.0000 -20", "10.3000 -20"), None).unwrap();
        let later = parse_sidecar(&txt.replace("2024/02/10", "2024/02/12"), None).unwrap();
        let mut all = [tif, bmp, next, later];
        settle(&mut all, &[&s]);
        settle(&mut all, &[&s]);
        assert_eq!(all[0].links.len(), 2);
        assert_eq!(all[1].links, all[0].links);
        assert_eq!(all[1].place(&s), Some(drawn));
        assert!(all[2].links.is_empty() && all[3].links.is_empty() && !all[1].ignore_rotation);
    }

    #[test]
    fn recorded_rotation_that_was_not_applied() {
        let txt = "$CM_MAG 300\n$$SM_SCAN_ROTATION 342.00\n$CM_STAGE_POS 17.0000 -21.0000 11.3 0 0 0\n$CM_FULL_SIZE 1280 960\n$CM_DATE 2024/02/10\n$CM_TIME 04:30:00\n";
        // The .ipr of the session's .bmp says the scan was not turned; one that repeats the rotation says it was.
        let bmp = parse_sidecar(txt, Some("$XM_VIEW_IMG_SCAN_ROTATION%0 -0.0000\n")).unwrap();
        assert!(bmp.ignore_rotation && bmp.settled);
        let turned = parse_sidecar(txt, Some("$XM_VIEW_IMG_SCAN_ROTATION%0 -342.0000\n")).unwrap();
        assert!(!turned.ignore_rotation && turned.settled);
        // A .tif of the same night follows the .bmp; the same rotation a week later does not.
        let tif = parse_sidecar(&txt.replace("17.0000", "17.4000"), None).unwrap();
        let week = parse_sidecar(&txt.replace("2024/02/10", "2024/02/17"), None).unwrap();
        let mut all = [bmp, tif, week, turned];
        settle(&mut all, &[]);
        assert_eq!(all.iter().map(|i| i.ignore_rotation).collect::<Vec<_>>(), [true, true, false, false]);

        // Without any .ipr the points tell: the operator moved each mark back by what the rotation had displaced it.
        let mut im = parse_sidecar(txt, None).unwrap();
        let stage = [(1, 17.10, -21.05), (2, 16.92, -20.93), (3, 17.06, -20.90), (4, 16.90, -21.08), (5, 17.12, -20.95)];
        let spots: Vec<Spot> = stage.iter().map(|&(no, x, y)| spot(no, x, y)).collect();
        let back = |s: &Spot, extra: [f64; 2]| {
            let (r, plain) = (im.turned(s.stage.unwrap(), 342.0), im.turned(s.stage.unwrap(), 0.0));
            ((plain[0] - r[0] + extra[0]) / 1000.0, (plain[1] - r[1] + extra[1]) / 1000.0)
        };
        // Marks 1 to 3 sit 5 um from the stage position; mark 4 was left 60 um away; point 5 was never moved.
        let offs: Vec<(u32, f64, f64)> = spots.iter().map(|s| (s.no, back(s, [[-5.0, 0.0], [-5.0, 0.0], [-5.0, 0.0], [60.0, 0.0], [0.0, 0.0]][s.no as usize - 1]))).map(|(n, o)| (n, o.0, o.1)).collect();
        im.links = parse_posinfo(&posinfo(&offs));
        im.links[4].offset = [0.0; 2];
        let mut all = [im];
        settle(&mut all, &spots.iter().collect::<Vec<_>>());
        let im = &all[0];
        assert!(im.ignore_rotation && im.settled);
        let px = |s: &Spot| { let (a, b) = (im.place(s).unwrap(), im.locate(s.stage.unwrap())); ((a[0] - b[0]) * 1280.0 * im.pixel_um, (a[1] - b[1]) * 960.0 * im.pixel_um) };
        // Agreeing marks are kept (5 um to the right of the stage position); the far mark and the unmoved point go by the stage.
        assert!((px(&spots[0]).0 - 5.0).abs() < 1e-6 && px(&spots[0]).1.abs() < 1e-6, "{:?}", px(&spots[0]));
        assert!(px(&spots[3]).0.abs() < 1e-9 && px(&spots[4]).0.abs() < 1e-9 && px(&spots[4]).1.abs() < 1e-9);
        // Set back to "as recorded" by the user, the image shows the instrument's marks again and a later import keeps the choice.
        let mut user = [Image { ignore_rotation: false, ..im.clone() }];
        settle(&mut user, &spots.iter().collect::<Vec<_>>());
        assert!(!user[0].ignore_rotation && user[0].place(&spots[3]) != Some(user[0].locate(spots[3].stage.unwrap())));
        // Small offsets on a truly rotated image are no evidence.
        let mut real = parse_sidecar(txt, None).unwrap();
        real.links = parse_posinfo(&posinfo(&[(1, -0.007, 0.0), (2, -0.006, 0.001), (3, -0.008, 0.0), (4, -0.007, -0.001)]));
        let mut all = [real];
        settle(&mut all, &spots.iter().collect::<Vec<_>>());
        assert!(!all[0].ignore_rotation);
    }
}
