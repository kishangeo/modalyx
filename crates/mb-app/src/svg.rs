//! Charts as vector drawings (SVG) for publication, and their 300-dpi PNG.
//! Drawn from the plotted numbers, not from the screen: the window size, the theme
//! and the scroll position do not matter.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use std::fmt::Write as _;

pub type Rgb = [u8; 3];

pub enum Kind {
    /// Filled circles of this radius (drawing units).
    Points(f64),
    /// Vertical bars of this width (x units), from zero.
    Bars(f64),
    /// A line through the points, this wide (drawing units); dashed when the flag is set.
    Line(f64, bool),
    /// The area under a line through the points, down to zero, filled: stacked bands drawn top first.
    Area,
}

pub struct Series {
    /// Shown in the legend when not empty.
    pub name: String,
    pub color: Rgb,
    pub kind: Kind,
    pub pts: Vec<[f64; 2]>,
}

#[derive(Default)]
pub struct Chart {
    pub title: String,
    pub x: String,
    pub y: String,
    /// Names of the x positions 0, 1, 2 ... (a category axis) when not empty.
    pub cats: Vec<String>,
    pub series: Vec<Series>,
    /// Vertical reference lines.
    pub vlines: Vec<f64>,
    /// Error bars: x, low, high, line width.
    pub bars: Vec<(f64, f64, f64, f64)>,
    /// Text beside a point.
    pub labels: Vec<(f64, f64, String)>,
    /// Names of fields, small and grey, centred on their point.
    pub names: Vec<(f64, f64, String)>,
    /// Corner names of a ternary: bold, centred on their point.
    pub corners: Vec<(f64, f64, String)>,
    /// No axes, grid or frame, and equal scales on x and y: a ternary diagram drawn in its own coordinates.
    pub plain: bool,
}

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Escaped text with formulas and indices as SVG subscripts and superscripts (see theme::pieces).
pub fn rich(s: &str) -> String {
    use crate::theme::Script;
    crate::theme::pieces(s)
        .into_iter()
        .map(|(t, k)| match k {
            Script::Normal => esc(&t),
            Script::Sub => format!("<tspan baseline-shift=\"sub\" font-size=\"72%\">{}</tspan>", esc(&t)),
            Script::Sup => format!("<tspan baseline-shift=\"super\" font-size=\"72%\">{}</tspan>", esc(&t)),
        })
        .collect()
}

pub fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// Standard base64, for a picture embedded in an SVG.
pub fn b64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for c in bytes.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for k in 0..4 {
            out.push(if k <= c.len() { T[(n >> (18 - 6 * k) & 63) as usize] as char } else { '=' });
        }
    }
    out
}

/// Tick positions with a 1-2-5 step, about six over the range, each with its label.
/// The labels carry the decimals of the step, so an axis reads 19.8, 20.0 and not 19.8, 20.
fn ticks(lo: f64, hi: f64) -> Vec<(f64, String)> {
    let raw = (hi - lo) / 6.0;
    let pow = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0].into_iter().map(|m| m * pow).find(|s| *s >= raw).unwrap_or(pow);
    let dec = (-(step.log10() + 1e-9).floor()).max(0.0) as usize;
    let mut t = (lo / step).ceil() * step;
    let mut out = vec![];
    while t <= hi + 1e-9 * step && out.len() < 50 {
        let v = if t.abs() < 1e-9 * step { 0.0 } else { t };
        out.push((v, format!("{v:.dec$}")));
        t += step;
    }
    out
}

const W: f64 = 560.0;
const H: f64 = 400.0;
const FONT: &str = "font-family=\"Arial, Helvetica, sans-serif\"";

fn panel(s: &mut String, c: &Chart, x0: f64) {
    let legend: Vec<&Series> = c.series.iter().filter(|q| !q.name.is_empty()).collect();
    let (l, r, t, b) = (x0 + 72.0, x0 + W - if legend.is_empty() { 18.0 } else { 150.0 }, 34.0, H - if c.cats.len() > 6 { 78.0 } else { 54.0 });
    // Data range: bars reach zero and take their width; a flat range gets room.
    let (mut xl, mut xh, mut yl, mut yh) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    for q in &c.series {
        let half = if let Kind::Bars(w) = q.kind { w / 2.0 } else { 0.0 };
        for p in &q.pts {
            (xl, xh, yl, yh) = (xl.min(p[0] - half), xh.max(p[0] + half), yl.min(p[1]), yh.max(p[1]));
        }
        if half > 0.0 || matches!(q.kind, Kind::Area) {
            (yl, yh) = (yl.min(0.0), yh.max(0.0));
        }
    }
    for e in &c.bars {
        (xl, xh, yl, yh) = (xl.min(e.0), xh.max(e.0), yl.min(e.1), yh.max(e.2));
    }
    for v in &c.vlines {
        (xl, xh) = (xl.min(*v), xh.max(*v));
    }
    // Field and corner names stay inside the frame.
    for (x, y, _) in c.names.iter().chain(&c.corners) {
        (xl, xh, yl, yh) = (xl.min(*x), xh.max(*x), yl.min(*y), yh.max(*y));
    }
    if !c.cats.is_empty() {
        (xl, xh) = (xl.min(-0.5), xh.max(c.cats.len() as f64 - 0.5));
    }
    let pad = |lo: &mut f64, hi: &mut f64| {
        if !lo.is_finite() || !hi.is_finite() {
            (*lo, *hi) = (0.0, 1.0);
        }
        let d = if *hi > *lo { 0.06 * (*hi - *lo) } else { lo.abs().max(1.0) * 0.5 };
        (*lo, *hi) = (*lo - d, *hi + d);
    };
    pad(&mut xl, &mut xh);
    pad(&mut yl, &mut yh);
    if c.plain {
        // One drawing unit per data unit on both axes: widen the range of the axis with room to spare.
        let k = ((xh - xl) / (r - l)).max((yh - yl) / (b - t));
        let (cx, cy) = ((xl + xh) / 2.0, (yl + yh) / 2.0);
        (xl, xh, yl, yh) = (cx - k * (r - l) / 2.0, cx + k * (r - l) / 2.0, cy - k * (b - t) / 2.0, cy + k * (b - t) / 2.0);
    }
    let px = |x: f64| l + (x - xl) / (xh - xl) * (r - l);
    let py = |y: f64| b - (y - yl) / (yh - yl) * (b - t);
    let _ = write!(s, "<text x=\"{:.1}\" y=\"20\" {FONT} font-size=\"13\" font-weight=\"bold\">{}</text>", l, rich(&c.title));
    // Grid and axis numbers.
    for (v, label) in if c.plain { vec![] } else { ticks(yl, yh) } {
        let _ = write!(s, "<line x1=\"{l:.1}\" x2=\"{r:.1}\" y1=\"{0:.1}\" y2=\"{0:.1}\" stroke=\"#e2e2e2\"/><text x=\"{1:.1}\" y=\"{2:.1}\" {FONT} font-size=\"11\" text-anchor=\"end\">{3}</text>", py(v), l - 6.0, py(v) + 4.0, label);
    }
    if c.plain {
    } else if c.cats.is_empty() {
        for (v, label) in ticks(xl, xh) {
            let _ = write!(s, "<line x1=\"{0:.1}\" x2=\"{0:.1}\" y1=\"{b:.1}\" y2=\"{1:.1}\" stroke=\"#222\"/><text x=\"{0:.1}\" y=\"{2:.1}\" {FONT} font-size=\"11\" text-anchor=\"middle\">{3}</text>", px(v), b + 5.0, b + 18.0, label);
        }
    } else {
        for (k, name) in c.cats.iter().enumerate() {
            let x = px(k as f64);
            if c.cats.len() > 6 {
                let _ = write!(s, "<text {FONT} font-size=\"11\" text-anchor=\"end\" transform=\"translate({x:.1} {:.1}) rotate(-40)\">{}</text>", b + 14.0, rich(name));
            } else {
                let _ = write!(s, "<text x=\"{x:.1}\" y=\"{:.1}\" {FONT} font-size=\"11\" text-anchor=\"middle\">{}</text>", b + 18.0, rich(name));
            }
        }
    }
    if yl < 0.0 && yh > 0.0 && !c.plain {
        let _ = write!(s, "<line x1=\"{l:.1}\" x2=\"{r:.1}\" y1=\"{0:.1}\" y2=\"{0:.1}\" stroke=\"#888\"/>", py(0.0));
    }
    for q in &c.series {
        let col = hex(q.color);
        if let (Kind::Area, Some(a), Some(z)) = (&q.kind, q.pts.first(), q.pts.last()) {
            let pts: Vec<String> = q.pts.iter().chain(&[[z[0], 0.0], [a[0], 0.0]]).map(|p| format!("{:.2},{:.2}", px(p[0]), py(p[1].max(yl).min(yh)))).collect();
            let _ = write!(s, "<polygon points=\"{}\" fill=\"{col}\"/>", pts.join(" "));
            continue;
        }
        if let Kind::Line(w, dashed) = q.kind {
            let pts: Vec<String> = q.pts.iter().map(|p| format!("{:.2},{:.2}", px(p[0]), py(p[1]))).collect();
            let dash = if dashed { " stroke-dasharray=\"5 3\"" } else { "" };
            let _ = write!(s, "<polyline points=\"{}\" fill=\"none\" stroke=\"{col}\" stroke-width=\"{w}\"{dash}/>", pts.join(" "));
            continue;
        }
        for p in &q.pts {
            match q.kind {
                Kind::Points(rad) => {
                    let _ = write!(s, "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{rad}\" fill=\"{col}\" fill-opacity=\"0.85\"/>", px(p[0]), py(p[1]));
                }
                Kind::Line(..) | Kind::Area => {}
                Kind::Bars(w) => {
                    let (y0, y1) = (py(0.0f64.max(yl).min(yh)), py(p[1]));
                    let _ = write!(s, "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{col}\"/>", px(p[0] - w / 2.0), y0.min(y1), px(p[0] + w / 2.0) - px(p[0] - w / 2.0), (y0 - y1).abs());
                }
            }
        }
    }
    for (x, lo, hi, w) in &c.bars {
        let _ = write!(s, "<line x1=\"{0:.2}\" x2=\"{0:.2}\" y1=\"{1:.2}\" y2=\"{2:.2}\" stroke=\"#222\" stroke-width=\"{w}\"/>", px(*x), py(*lo), py(*hi));
    }
    for v in &c.vlines {
        let _ = write!(s, "<line x1=\"{0:.2}\" x2=\"{0:.2}\" y1=\"{t:.1}\" y2=\"{b:.1}\" stroke=\"#222\" stroke-dasharray=\"5 3\"/>", px(*v));
    }
    for (x, y, text) in &c.names {
        let _ = write!(s, "<text x=\"{:.1}\" y=\"{:.1}\" {FONT} font-size=\"9\" fill=\"#666\" text-anchor=\"middle\">{}</text>", px(*x), py(*y) + 3.0, rich(text));
    }
    for (x, y, text) in &c.corners {
        let _ = write!(s, "<text x=\"{:.1}\" y=\"{:.1}\" {FONT} font-size=\"12\" font-weight=\"bold\" fill=\"#222\" text-anchor=\"middle\">{}</text>", px(*x), py(*y) + 4.0, rich(text));
    }
    for (x, y, text) in &c.labels {
        let _ = write!(s, "<text x=\"{:.1}\" y=\"{:.1}\" {FONT} font-size=\"11\">{}</text>", px(*x) + 7.0, py(*y) - 6.0, rich(text));
    }
    if !c.plain {
        let _ = write!(s, "<rect x=\"{l:.1}\" y=\"{t:.1}\" width=\"{:.1}\" height=\"{:.1}\" fill=\"none\" stroke=\"#222\"/>", r - l, b - t);
    }
    let _ = write!(s, "<text x=\"{:.1}\" y=\"{:.1}\" {FONT} font-size=\"12\" text-anchor=\"middle\">{}</text>", (l + r) / 2.0, H - 8.0, rich(&c.x));
    let _ = write!(s, "<text {FONT} font-size=\"12\" text-anchor=\"middle\" transform=\"translate({:.1} {:.1}) rotate(-90)\">{}</text>", x0 + 16.0, (t + b) / 2.0, rich(&c.y));
    for (k, q) in legend.iter().enumerate() {
        let y = t + 10.0 + 18.0 * k as f64;
        let _ = write!(s, "<circle cx=\"{:.1}\" cy=\"{y:.1}\" r=\"4.5\" fill=\"{}\"/><text x=\"{:.1}\" y=\"{:.1}\" {FONT} font-size=\"11\">{}</text>", r + 14.0, hex(q.color), r + 24.0, y + 4.0, rich(&q.name));
    }
}

/// One or more charts side by side as one drawing, on white.
pub fn chart(panels: &[Chart]) -> String {
    let w = W * panels.len() as f64;
    let mut s = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{H}\" viewBox=\"0 0 {w} {H}\"><rect width=\"{w}\" height=\"{H}\" fill=\"#ffffff\"/>");
    for (k, c) in panels.iter().enumerate() {
        panel(&mut s, c, W * k as f64);
    }
    s + "</svg>"
}

/// Liberation Sans (SIL Open Font License 1.1, assets/fonts): the letter widths of the first font named
/// in FONT, so a PNG is drawn alike on every system and lays out like the SVG.
pub(crate) const SANS: [&[u8]; 2] = [include_bytes!("../assets/fonts/LiberationSans-Regular.ttf"), include_bytes!("../assets/fonts/LiberationSans-Bold.ttf")];

/// The drawing as a PNG picture, `scale` pixels per drawing unit (300 dpi = 3.125: the drawing is laid out at 96 per inch).
/// Only the bundled font is used, never one of the system.
pub fn png(svg: &str, scale: f32) -> Result<Vec<u8>, String> {
    use resvg::{tiny_skia, usvg};
    let mut opt = usvg::Options::default();
    for f in SANS {
        opt.fontdb_mut().load_font_data(f.to_vec());
    }
    opt.fontdb_mut().set_sans_serif_family("Liberation Sans");
    opt.font_family = "Liberation Sans".into();
    let tree = usvg::Tree::from_str(svg, &opt).map_err(|e| e.to_string())?;
    let size = tree.size();
    let (w, h) = ((size.width() * scale).round() as u32, (size.height() * scale).round() as u32);
    // ponytail: one pixmap in memory; a picture beyond about 100 megapixels is refused instead of tiled.
    if w == 0 || h == 0 || w as u64 * h as u64 > 100_000_000 {
        return Err(format!("Picture of {w} x {h} pixels cannot be drawn"));
    }
    let mut pix = tiny_skia::Pixmap::new(w, h).ok_or("no memory for the picture")?;
    resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pix.as_mut());
    pix.encode_png().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chart_as_svg_and_png() {
        assert_eq!((b64(b"M"), b64(b"Ma"), b64(b"Man")), ("TQ==".to_string(), "TWE=".to_string(), "TWFu".to_string()));
        assert_eq!(ticks(0.0, 10.0).iter().map(|t| t.1.as_str()).collect::<Vec<_>>(), ["0", "2", "4", "6", "8", "10"]);
        assert_eq!(ticks(19.75, 20.3).iter().map(|t| t.1.as_str()).collect::<Vec<_>>(), ["19.8", "19.9", "20.0", "20.1", "20.2", "20.3"]);
        let c = Chart {
            title: "Residuals <test>".into(),
            cats: vec!["SiO2".into(), "FeOT".into()],
            series: vec![Series { name: String::new(), color: [200, 90, 30], kind: Kind::Bars(0.6), pts: vec![[0.0, 0.2], [1.0, -1.5]] }],
            ..Default::default()
        };
        let s = chart(&[c]);
        assert!(s.contains("&lt;test&gt;") && s.matches("<rect").count() == 4 && s.contains(">FeO<tspan baseline-shift=\"super\" font-size=\"72%\">T</tspan><") && s.contains("SiO<tspan baseline-shift=\"sub\""));
        let png = png(&s, 3.125).unwrap();
        let im = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!((im.width(), im.height()), (1750, 1250));
        // The negative bar is drawn in its colour; the title is drawn as text (dark pixels in the title line).
        assert!(im.pixels().any(|p| p.0 == [200, 90, 30, 255]));
        assert!((0..1750).any(|x| (20..70).any(|y| im.get_pixel(x, y).0[0] < 100)), "no text drawn");
        // Both faces are bundled: bold text takes more ink than regular text.
        let ink = |weight: &str| {
            let t = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="40"><text x="5" y="30" {FONT} font-size="24" font-weight="{weight}">Fe deficit</text></svg>"#);
            image::load_from_memory(&super::png(&t, 1.0).unwrap()).unwrap().to_rgba8().pixels().filter(|p| p.0[3] > 128).count()
        };
        let (regular, bold) = (ink("normal"), ink("bold"));
        assert!(regular > 100 && bold as f64 > 1.15 * regular as f64, "{regular} {bold}");
        // The same drawing gives the same picture, whatever fonts the system has.
        assert_eq!(png, super::png(&s, 3.125).unwrap());
    }

    #[test]
    fn line_series_are_polylines() {
        let line = |dashed| Series { name: String::new(), color: [40, 160, 60], kind: Kind::Line(2.0, dashed), pts: vec![[50.0, 80.0], [60.0, 85.0], [70.0, 89.0]] };
        let s = chart(&[Chart { series: vec![line(false), line(true)], ..Default::default() }]);
        assert_eq!((s.matches("<polyline").count(), s.matches("stroke-dasharray=\"5 3\"").count()), (2, 1));
        let im = image::load_from_memory(&png(&s, 1.0).unwrap()).unwrap().to_rgba8();
        assert!(im.pixels().any(|p| p.0 == [40, 160, 60, 255]), "line not drawn");
        // A filled band reaches down to zero.
        let s = chart(&[Chart { series: vec![Series { name: "Melt".into(), color: [200, 30, 30], kind: Kind::Area, pts: vec![[1.0, 40.0], [2.0, 60.0]] }], ..Default::default() }]);
        assert_eq!(s.matches("<polygon").count(), 1);
        assert!(image::load_from_memory(&png(&s, 1.0).unwrap()).unwrap().to_rgba8().pixels().any(|p| p.0 == [200, 30, 30, 255]));
    }
}
