//! Charts as vector drawings (SVG) for publication, and their PNG at 600 dpi.
//! One panel is 90 mm wide, a journal column; two panels side by side fill a page (180 mm).
//! Drawn from the plotted numbers, not from the screen: the window size, the theme
//! and the scroll position do not matter.
//!
//! Author: Kishan Tiwari <kishantiwari@iitkgp.ac.in>

use std::fmt::Write as _;

pub type Rgb = [u8; 3];

pub enum Kind {
    /// Circles of this radius (drawing units); from 4 up with a dark outline, for a mean.
    Points(f64),
    /// The same with the n-th symbol of SHAPES, so groups stay apart in greyscale.
    Marks(f64, usize),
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
    /// Vertical reference lines; dashed when the flag is set.
    pub vlines: Vec<(f64, bool)>,
    /// Error bars: x, low, high, line width.
    pub bars: Vec<(f64, f64, f64, f64)>,
    /// Horizontal error bars: y, low, high, line width.
    pub hbars: Vec<(f64, f64, f64, f64)>,
    /// Axis limits x low, x high, y low, y high, where the data do not set them. Lines are cut at the frame.
    pub range: Option<[f64; 4]>,
    /// Text beside a point.
    pub labels: Vec<(f64, f64, String)>,
    /// Many points: every label rises at 45 degrees from its own point, so none can be taken for a neighbour's.
    pub tilt: bool,
    /// Names of fields, small and grey, centred on their point.
    pub names: Vec<(f64, f64, String)>,
    /// Corner names of a ternary: bold, centred on their point.
    pub corners: Vec<(f64, f64, String)>,
    /// No axes, grid or frame, and equal scales on x and y: a ternary diagram drawn in its own coordinates.
    pub plain: bool,
    /// The x axis runs from high on the left to low on the right.
    pub flip_x: bool,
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
        out.push((v, format!("{v:.dec$}").replace('-', "\u{2212}")));
        t += step;
    }
    out
}

/// Panel width, and the height of its frame with the axis text: 90 x 72 mm at 96 units per inch.
const W: f64 = 340.0;
const H: f64 = 272.0;
const FONT: &str = "font-family=\"Arial, Helvetica, sans-serif\"";
const INK: &str = "#111111";
pub const SMALL: f64 = 10.0;

/// Colours of the groups in a saved figure: those of Okabe & Ito (2008), told apart with any colour vision.
pub const PALETTE: [Rgb; 8] = [[0, 114, 178], [213, 94, 0], [0, 158, 115], [204, 121, 167], [230, 159, 0], [86, 180, 233], [110, 80, 60], [120, 120, 120]];

/// Width of a text in drawing units, from the letter widths of Arial; indices count at their smaller size.
pub fn width(text: &str, size: f64) -> f64 {
    crate::theme::pieces(text).iter().map(|(t, k)| {
        let em: f64 = t.chars().map(|c| match c {
            'i' | 'l' | 'j' | '.' | ',' | ';' | ':' | '\'' | '|' | 'I' | '!' => 0.26,
            ' ' | 't' | 'f' | 'r' | '(' | ')' | '/' | '-' => 0.31,
            'm' | 'w' | 'M' | 'W' | '%' | '+' | '\u{b1}' => 0.8,
            c if c.is_uppercase() => 0.69,
            _ => 0.556,
        }).sum();
        em * size * if *k == crate::theme::Script::Normal { 1.0 } else { 0.72 }
    }).sum()
}

/// One symbol of the point series: circle, square, triangle, diamond, inverted triangle, of equal area.
fn symbol(s: &mut String, x: f64, y: f64, r: f64, shape: usize, col: &str) {
    let style = if r >= 4.0 { format!("fill=\"{col}\" stroke=\"{INK}\" stroke-width=\"0.9\"") } else { format!("fill=\"{col}\" fill-opacity=\"0.8\" stroke=\"#ffffff\" stroke-width=\"0.5\"") };
    let poly = |s: &mut String, pts: &[(f64, f64)]| {
        let p: Vec<String> = pts.iter().map(|(a, b)| format!("{:.2},{:.2}", x + a * r, y + b * r)).collect();
        let _ = write!(s, "<polygon points=\"{}\" {style} stroke-linejoin=\"round\"/>", p.join(" "));
    };
    match shape % 5 {
        0 => drop(write!(s, "<circle cx=\"{x:.2}\" cy=\"{y:.2}\" r=\"{r:.2}\" {style}/>")),
        1 => poly(s, &[(-0.89, -0.89), (0.89, -0.89), (0.89, 0.89), (-0.89, 0.89)]),
        2 => poly(s, &[(0.0, -1.4), (1.25, 0.78), (-1.25, 0.78)]),
        3 => poly(s, &[(0.0, -1.35), (1.2, 0.0), (0.0, 1.35), (-1.2, 0.0)]),
        _ => poly(s, &[(0.0, 1.4), (1.25, -0.78), (-1.25, -0.78)]),
    }
}

/// A line cut at the frame: the parts inside the box `x0, x1, y0, y1` (Liang-Barsky, segment by segment).
fn clip(pts: &[[f64; 2]], b: [f64; 4]) -> Vec<Vec<[f64; 2]>> {
    let mut out: Vec<Vec<[f64; 2]>> = vec![];
    for w in pts.windows(2) {
        let (p, d) = (w[0], [w[1][0] - w[0][0], w[1][1] - w[0][1]]);
        let (mut t0, mut t1) = (0.0f64, 1.0f64);
        for (dir, room) in [(-d[0], p[0] - b[0]), (d[0], b[1] - p[0]), (-d[1], p[1] - b[2]), (d[1], b[3] - p[1])] {
            if dir == 0.0 {
                if room < 0.0 { t1 = -1.0 }
            } else if dir < 0.0 {
                t0 = t0.max(room / dir)
            } else {
                t1 = t1.min(room / dir)
            }
        }
        if t0 > t1 {
            continue;
        }
        let at = |t: f64| [p[0] + t * d[0], p[1] + t * d[1]];
        match out.last_mut() {
            Some(l) if t0 == 0.0 && l.last() == Some(&p) => l.push(at(t1)),
            _ => out.push(vec![at(t0), at(t1)]),
        }
    }
    out
}

/// Small steps between the numbered ticks: a step of 1 or 5 in five, a step of 2 in four.
fn minor(t: &[(f64, String)], lo: f64, hi: f64) -> Vec<f64> {
    let [a, b, ..] = t else { return vec![] };
    let step = b.0 - a.0;
    let n = if (step / 10f64.powf(step.log10().floor()) - 2.0).abs() < 0.01 { 4 } else { 5 };
    let h = step / n as f64;
    (0..200).map(|k| a.0 - step + k as f64 * h).skip_while(|v| *v < lo - 1e-9 * step).take_while(|v| *v <= hi + 1e-9 * step).collect()
}

/// The legend entries of a chart in rows that fit the frame: (x from the left edge, series) per row.
fn legend(c: &Chart, room: f64) -> Vec<Vec<(f64, &Series)>> {
    let (mut rows, mut x): (Vec<Vec<(f64, &Series)>>, f64) = (vec![], 0.0);
    for q in c.series.iter().filter(|q| !q.name.is_empty()) {
        let w = 20.0 + width(&q.name, SMALL) + 9.0;
        if rows.is_empty() || (x + w - 9.0 > room && x > 0.0) {
            rows.push(vec![]);
            x = 0.0;
        }
        rows.last_mut().expect("a row").push((x, q));
        x += w;
    }
    rows
}

/// Where everything of one panel goes.
struct Frame {
    l: f64,
    r: f64,
    x: [f64; 2],
    y: [f64; 2],
    /// Height of the legend rows above the frame, of the frame, and of the axis text below it.
    top: f64,
    height: f64,
    below: f64,
}

fn frame(c: &Chart) -> Frame {
    let slanted = !c.cats.is_empty() && c.cats.iter().any(|n| width(n, SMALL) > 250.0 / c.cats.len() as f64);
    let (l, r) = if c.plain { (14.0, W - 14.0) } else { (50.0, W - 10.0) };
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
    for e in &c.hbars {
        (xl, xh, yl, yh) = (xl.min(e.1), xh.max(e.2), yl.min(e.0), yh.max(e.0));
    }
    for v in &c.vlines {
        (xl, xh) = (xl.min(v.0), xh.max(v.0));
    }
    // Field and corner names stay inside the frame.
    for (x, y, _) in c.names.iter().chain(&c.corners) {
        (xl, xh, yl, yh) = (xl.min(*x), xh.max(*x), yl.min(*y), yh.max(*y));
    }
    let area = c.series.iter().any(|q| matches!(q.kind, Kind::Area));
    let from_zero = yl == 0.0 && c.series.iter().any(|q| matches!(q.kind, Kind::Area | Kind::Bars(_)));
    let pad = |lo: &mut f64, hi: &mut f64, f: f64| {
        if !lo.is_finite() || !hi.is_finite() {
            (*lo, *hi) = (0.0, 1.0);
        }
        // Values that agree to the last digits count as one value.
        let d = if *hi - *lo > 1e-9 * hi.abs().max(lo.abs()) { f * (*hi - *lo) } else { lo.abs().max(1.0) * 0.05 };
        // Quantities that are never negative do not get an axis that is, beyond a sliver for the symbols at zero.
        let low = if *lo >= 0.0 { (*lo - d).max(-0.35 * d) } else { *lo - d };
        (*lo, *hi) = (low, *hi + d);
    };
    // Stacked bands fill the frame from side to side and from zero up.
    let wide = xh > xl;
    pad(&mut xl, &mut xh, if area { 0.0 } else if c.labels.is_empty() { 0.07 } else { 0.12 });
    if area && !wide {
        (xl, xh) = (xl - 0.5, xh + 0.5);
    }
    let full = area && (yh - 100.0).abs() < 0.5;
    pad(&mut yl, &mut yh, if full { 0.0 } else { 0.08 });
    if from_zero {
        yl = 0.0;
    }
    if !c.cats.is_empty() && !area {
        (xl, xh) = (-0.6, c.cats.len() as f64 - 0.4);
    }
    if let Some([a, b, d, e]) = c.range {
        (xl, xh, yl, yh) = (a, b, d, e);
    }
    let top = match legend(c, r - l).len() { 0 => 10.0, n => 8.0 + 15.0 * n as f64 + 3.0 };
    let mut height = H - 46.0;
    if c.plain {
        // Equal scales on both axes: the frame takes the height the drawing needs.
        height = (yh - yl) * (r - l) / (xh - xl);
    }
    if c.tilt {
        // Room over the highest and beside the last point for its label.
        let need = 12.0 + 0.72 * c.labels.iter().map(|q| width(&q.2, SMALL) + SMALL).fold(0.0, f64::max);
        let more = |span: f64, length: f64| span * (need / length).min(0.6) / (1.0 - (need / length).min(0.6));
        yh += more(yh - yl, height);
        xh += 0.6 * more(xh - xl, r - l);
    }
    let names = c.cats.iter().map(|n| width(n, SMALL)).fold(0.0, f64::max);
    let ticks = if slanted { 12.0 + 0.72 * (names + SMALL) } else { 17.0 };
    let below = if c.plain { 6.0 } else { ticks + if c.x.is_empty() { 4.0 } else { 18.0 } };
    Frame { l, r, x: [xl, xh], y: [yl, yh], top, height, below }
}

/// A free place for each label: the first of eight positions around its point that touches no symbol, no other
/// label and no frame edge. A label is x, y, text width and the radius of its symbol, for text of size SMALL.
/// Returns the text start and baseline.
pub fn place_labels(labels: &[(f64, f64, f64, f64)], taken: &[[f64; 4]], frame: [f64; 4]) -> Vec<(f64, f64)> {
    let mut boxes = taken.to_vec();
    labels.iter().map(|&(x, y, w, r)| {
        let h = SMALL;
        // Beyond a large symbol, by what its radius exceeds the usual one.
        let g = (r - 5.0).max(0.0);
        let d = 0.71 * g;
        let at = [(7.0 + d, -5.0 - d), (8.0 + g, 3.5), (7.0 + d, 13.0 + d), (-7.0 - w - d, -5.0 - d), (-8.0 - w - g, 3.5), (-7.0 - w - d, 13.0 + d), (-w / 2.0, -10.0 - g), (-w / 2.0, 18.0 + g), (12.0 + g, -16.0 - g), (-12.0 - w - g, -16.0 - g), (12.0 + g, 24.0 + g), (-12.0 - w - g, 24.0 + g)];
        let rect = |(dx, dy): (f64, f64)| [x + dx - 1.0, y + dy - h * 0.8, x + dx + w + 1.0, y + dy + h * 0.25];
        // Overlapping area with what is there, and what would stick out of the frame, counted heavily.
        let cost = |b: [f64; 4]| -> f64 {
            let hit: f64 = boxes.iter().map(|o| (b[2].min(o[2]) - b[0].max(o[0])).max(0.0) * (b[3].min(o[3]) - b[1].max(o[1])).max(0.0)).sum();
            hit + 50.0 * ((frame[0] + 2.0 - b[0]).max(0.0) + (b[2] - frame[1] + 2.0).max(0.0) + (frame[2] + 2.0 - b[1]).max(0.0) + (b[3] - frame[3] + 2.0).max(0.0))
        };
        let best = at.into_iter().min_by(|a, b| cost(rect(*a)).total_cmp(&cost(rect(*b)))).unwrap_or((7.0, -5.0));
        boxes.push(rect(best));
        (x + best.0, y + best.1)
    }).collect()
}

/// Text with a white edge, readable over lines and fills.
const HALO: &str = "stroke=\"#ffffff\" stroke-width=\"2.4\" stroke-linejoin=\"round\" paint-order=\"stroke\"";

fn panel(s: &mut String, c: &Chart, x0: f64, top: f64, letter: Option<char>) {
    let f = frame(c);
    let (l, r, t, b) = (x0 + f.l, x0 + f.r, top, top + f.height);
    let ([xl, xh], [yl, yh]) = (f.x, f.y);
    let px = |x: f64| if c.flip_x { r - (x - xl) / (xh - xl) * (r - l) } else { l + (x - xl) / (xh - xl) * (r - l) };
    let py = |y: f64| b - (y - yl) / (yh - yl) * (b - t);
    if let Some(k) = letter {
        let _ = write!(s, "<text x=\"{:.1}\" y=\"{:.1}\" {FONT} font-size=\"12\" font-weight=\"bold\" fill=\"{INK}\">({k})</text>", x0 + 4.0, t - 2.0);
    }
    let dash = |d: bool| if d { " stroke-dasharray=\"5 3\"" } else { "" };
    for q in &c.series {
        let col = hex(q.color);
        if let (Kind::Area, Some(a), Some(z)) = (&q.kind, q.pts.first(), q.pts.last()) {
            let pts: Vec<String> = q.pts.iter().chain(&[[z[0], 0.0], [a[0], 0.0]]).map(|p| format!("{:.2},{:.2}", px(p[0]), py(p[1].max(yl).min(yh)))).collect();
            let _ = write!(s, "<polygon points=\"{}\" fill=\"{col}\" stroke=\"#ffffff\" stroke-width=\"0.8\"/>", pts.join(" "));
            continue;
        }
        if let Kind::Line(w, dashed) = q.kind {
            for part in clip(&q.pts, [xl, xh, yl, yh]) {
                let pts: Vec<String> = part.iter().map(|p| format!("{:.2},{:.2}", px(p[0]), py(p[1]))).collect();
                let _ = write!(s, "<polyline points=\"{}\" fill=\"none\" stroke=\"{col}\" stroke-width=\"{w}\" stroke-linejoin=\"round\"{}/>", pts.join(" "), dash(dashed));
            }
            continue;
        }
        for p in q.pts.iter().filter(|_| matches!(q.kind, Kind::Bars(_))) {
            let Kind::Bars(w) = q.kind else { continue };
            let (y0, y1) = (py(0.0f64.max(yl).min(yh)), py(p[1]));
            let (xa, xb) = (px(p[0] - w / 2.0), px(p[0] + w / 2.0));
            let _ = write!(s, "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{:.2}\" height=\"{:.2}\" fill=\"{col}\" stroke=\"#ffffff\" stroke-width=\"0.4\"/>", xa.min(xb), y0.min(y1), (xb - xa).abs(), (y0 - y1).abs());
        }
    }
    for (x, y, text) in &c.names {
        let _ = write!(s, "<text x=\"{:.1}\" y=\"{:.1}\" {FONT} font-size=\"8.5\" fill=\"#5a5a5a\" text-anchor=\"middle\">{}</text>", px(*x), py(*y) + 3.0, rich(text));
    }
    for (v, d) in &c.vlines {
        let _ = write!(s, "<line x1=\"{0:.2}\" x2=\"{0:.2}\" y1=\"{t:.1}\" y2=\"{b:.1}\" stroke=\"{INK}\" stroke-width=\"1.1\"{1}/>", px(*v), dash(*d));
    }
    // What labels keep clear of: the symbols, and the lines as a row of small boxes.
    let mut taken: Vec<[f64; 4]> = vec![];
    for q in c.series.iter().filter(|q| matches!(q.kind, Kind::Line(..))) {
        for seg in clip(&q.pts, [xl, xh, yl, yh]).iter().flat_map(|l| l.windows(2)) {
            let (p, d) = ([px(seg[0][0]), py(seg[0][1])], [px(seg[1][0]) - px(seg[0][0]), py(seg[1][1]) - py(seg[0][1])]);
            let n = (d[0].hypot(d[1]) / 4.0).ceil().max(1.0);
            taken.extend((0..n as usize).map(|k| k as f64 / n).map(|t| [p[0] + t * d[0] - 2.0, p[1] + t * d[1] - 2.0, p[0] + t * d[0] + 2.0, p[1] + t * d[1] + 2.0]));
        }
    }
    let mut points = |s: &mut String, large: bool| {
        for q in &c.series {
            let (rad, shape) = match q.kind {
                Kind::Points(r) => (r, 0),
                Kind::Marks(r, k) => (r, k),
                _ => continue,
            };
            for p in q.pts.iter().filter(|_| (rad >= 4.0) == large) {
                let (x, y) = (px(p[0]), py(p[1]));
                symbol(s, x, y, rad, shape, &hex(q.color));
                taken.push([x - rad, y - rad, x + rad, y + rad]);
            }
        }
    };
    // The analyses, then the error bars with caps (the thick inner interval has none), then the means over them.
    points(s, false);
    // A bar longer than the frame is cut at it and loses its cap there: the reader sees that it goes on.
    let part = |s: &mut String, at: f64, (a, z): (f64, f64), (p, q): (f64, f64), w: f64, upright: bool| {
        let mut d = if upright { format!("M{at:.2} {:.2}V{:.2}", a.clamp(p, q), z.clamp(p, q)) } else { format!("M{:.2} {at:.2}H{:.2}", a.clamp(p, q), z.clamp(p, q)) };
        for e in [a, z].into_iter().filter(|e| w < 2.0 && (p..=q).contains(e)) {
            let _ = if upright { write!(d, "M{:.2} {e:.2}h6", at - 3.0) } else { write!(d, "M{e:.2} {:.2}v6", at - 3.0) };
        }
        let _ = write!(s, "<path d=\"{d}\" fill=\"none\" stroke=\"{INK}\" stroke-width=\"{w}\"/>");
    };
    for (x, lo, hi, w) in &c.bars {
        part(s, px(*x), (py(*lo), py(*hi)), (t, b), *w, true);
    }
    for (y, lo, hi, w) in &c.hbars {
        part(s, py(*y), (px(*lo), px(*hi)), (l, r), *w, false);
    }
    points(s, true);
    // Axes: ticks inward on all four sides, with small ticks between the numbers; no grid.
    if !c.plain {
        let (tx, ty) = (if c.cats.is_empty() { ticks(xl, xh) } else { vec![] }, ticks(yl, yh));
        let mut d = String::new();
        for (v, len) in minor(&tx, xl, xh).into_iter().map(|v| (v, 2.5)).chain(tx.iter().map(|v| (v.0, 5.0))) {
            let _ = write!(d, "M{0:.2} {b:.2}v-{len}M{0:.2} {t:.2}v{len}", px(v));
        }
        for (v, len) in minor(&ty, yl, yh).into_iter().map(|v| (v, 2.5)).chain(ty.iter().map(|v| (v.0, 5.0))) {
            let _ = write!(d, "M{l:.2} {0:.2}h{len}M{r:.2} {0:.2}h-{len}", py(v));
        }
        let _ = write!(s, "<path d=\"{d}\" fill=\"none\" stroke=\"{INK}\" stroke-width=\"0.8\"/>");
        for (v, label) in &ty {
            let _ = write!(s, "<text x=\"{:.1}\" y=\"{:.1}\" {FONT} font-size=\"{SMALL}\" fill=\"{INK}\" text-anchor=\"end\">{label}</text>", l - 5.0, py(*v) + 3.5);
        }
        for (v, label) in &tx {
            let _ = write!(s, "<text x=\"{:.1}\" y=\"{:.1}\" {FONT} font-size=\"{SMALL}\" fill=\"{INK}\" text-anchor=\"middle\">{label}</text>", px(*v).min(x0 + W - 1.0 - width(label, SMALL) / 2.0), b + 13.0);
        }
        let slanted = c.cats.iter().any(|n| width(n, SMALL) > 250.0 / c.cats.len() as f64);
        for (k, name) in c.cats.iter().enumerate() {
            let x = px(k as f64);
            let _ = if slanted {
                write!(s, "<text {FONT} font-size=\"{SMALL}\" fill=\"{INK}\" text-anchor=\"end\" transform=\"translate({:.1} {:.1}) rotate(-45)\">{}</text>", x + 3.0, b + 11.0, rich(name))
            } else {
                write!(s, "<text x=\"{x:.1}\" y=\"{:.1}\" {FONT} font-size=\"{SMALL}\" fill=\"{INK}\" text-anchor=\"middle\">{}</text>", b + 13.0, rich(name))
            };
        }
        if yl < 0.0 && yh > 0.0 && c.series.iter().any(|q| matches!(q.kind, Kind::Bars(_))) {
            let _ = write!(s, "<line x1=\"{l:.1}\" x2=\"{r:.1}\" y1=\"{0:.2}\" y2=\"{0:.2}\" stroke=\"{INK}\" stroke-width=\"0.8\"/>", py(0.0));
        }
        let _ = write!(s, "<rect x=\"{l:.1}\" y=\"{t:.1}\" width=\"{:.1}\" height=\"{:.1}\" fill=\"none\" stroke=\"{INK}\"/>", r - l, b - t);
    }
    for (x, y, text) in &c.corners {
        let _ = write!(s, "<text x=\"{:.1}\" y=\"{:.1}\" {FONT} font-size=\"12\" font-weight=\"bold\" fill=\"{INK}\" text-anchor=\"middle\">{}</text>", px(*x), py(*y) + 4.0, rich(text));
    }
    let radius = |x: f64, y: f64| taken.iter().filter(|b| (b[0] + b[2] - 2.0 * x).abs() < 0.1 && (b[1] + b[3] - 2.0 * y).abs() < 0.1).map(|b| (b[2] - b[0]) / 2.0).fold(0.0, f64::max);
    let at: Vec<(f64, f64, f64, f64)> = c.labels.iter().map(|q| (px(q.0), py(q.1), width(&q.2, SMALL), radius(px(q.0), py(q.1)))).collect();
    if c.tilt {
        for (q, p) in c.labels.iter().zip(&at) {
            let d = 0.71 * p.3 + 2.0;
            let _ = write!(s, "<text {FONT} font-size=\"{SMALL}\" fill=\"{INK}\" {HALO} transform=\"translate({:.1} {:.1}) rotate(-45)\">{}</text>", p.0 + d + 2.0, p.1 - d + 2.0, rich(&q.2));
        }
    }
    let placed = if c.tilt { vec![] } else { place_labels(&at, &taken, [l, r, t, b]) };
    for (q, (x, y)) in c.labels.iter().zip(placed) {
        let _ = write!(s, "<text x=\"{x:.1}\" y=\"{y:.1}\" {FONT} font-size=\"{SMALL}\" fill=\"{INK}\" {HALO}>{}</text>", rich(&q.2));
    }
    if !c.x.is_empty() {
        let _ = write!(s, "<text x=\"{:.1}\" y=\"{:.1}\" {FONT} font-size=\"11.5\" fill=\"{INK}\" text-anchor=\"middle\">{}</text>", (l + r) / 2.0, b + f.below - 5.0, rich(&c.x));
    }
    if !c.y.is_empty() {
        let _ = write!(s, "<text {FONT} font-size=\"11.5\" fill=\"{INK}\" text-anchor=\"middle\" transform=\"translate({:.1} {:.1}) rotate(-90)\">{}</text>", x0 + 13.0, (t + b) / 2.0, rich(&c.y));
    }
    // The legend sits above the frame, where it covers nothing; each key is drawn as its series is.
    let rows = legend(c, f.r - f.l);
    let indent = if letter.is_some() && c.plain { 10.0 } else { 0.0 };
    for (k, row) in rows.iter().enumerate() {
        let y = t - 10.0 - 15.0 * (rows.len() - 1 - k) as f64;
        for (dx, q) in row {
            let (x, col) = (l + indent + dx, hex(q.color));
            match q.kind {
                Kind::Line(w, d) => drop(write!(s, "<line x1=\"{x:.1}\" x2=\"{:.1}\" y1=\"{y:.1}\" y2=\"{y:.1}\" stroke=\"{col}\" stroke-width=\"{w}\"{}/>", x + 16.0, dash(d))),
                Kind::Area | Kind::Bars(_) => drop(write!(s, "<path d=\"M{:.1} {:.1}h10v8h-10z\" fill=\"{col}\"/>", x + 4.0, y - 4.0)),
                Kind::Points(r) => symbol(s, x + 10.0, y, r.min(5.0), 0, &col),
                Kind::Marks(r, n) => symbol(s, x + 10.0, y, r.min(5.0), n, &col),
            }
            let _ = write!(s, "<text x=\"{:.1}\" y=\"{:.1}\" {FONT} font-size=\"{SMALL}\" fill=\"{INK}\">{}</text>", x + 20.0, y + 3.5, rich(&q.name));
        }
    }
}

/// One or more charts side by side as one drawing, on white. The title is not drawn: a journal figure carries
/// it in the caption, so it is kept as the title of the file.
pub fn chart(panels: &[Chart]) -> String {
    let w = W * panels.len() as f64;
    let frames: Vec<Frame> = panels.iter().map(frame).collect();
    let top = frames.iter().map(|f| f.top).fold(if panels.len() > 1 { 18.0 } else { 0.0 }, f64::max);
    let h = (top + frames.iter().map(|f| f.height + f.below).fold(0.0, f64::max)).ceil();
    let title = panels.iter().map(|c| c.title.as_str()).filter(|t| !t.is_empty()).collect::<Vec<_>>().join("; ");
    let mut s = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\" viewBox=\"0 0 {w} {h}\"><title>{}</title><rect width=\"{w}\" height=\"{h}\" fill=\"#ffffff\"/>", esc(&title));
    for (k, c) in panels.iter().enumerate() {
        panel(&mut s, c, W * k as f64, top, (panels.len() > 1).then_some((b'a' + k as u8) as char));
    }
    s + "</svg>"
}

/// Writes the resolution into a PNG (pHYs, after the header), so Word and the journals' checks read its printed size.
fn with_dpi(png: Vec<u8>, dpi: f64) -> Vec<u8> {
    if png.len() < 33 {
        return png;
    }
    let mut chunk = b"pHYs".to_vec();
    let ppm = (dpi / 0.0254).round() as u32;
    chunk.extend(ppm.to_be_bytes());
    chunk.extend(ppm.to_be_bytes());
    chunk.push(1);
    let crc = !chunk.iter().fold(!0u32, |c, b| (0..8).fold(c ^ *b as u32, |c, _| if c & 1 == 1 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 }));
    let mut out = png[..33].to_vec();
    out.extend(9u32.to_be_bytes());
    out.extend(chunk);
    out.extend(crc.to_be_bytes());
    out.extend(&png[33..]);
    out
}

/// Liberation Sans (SIL Open Font License 1.1, assets/fonts): the letter widths of the first font named
/// in FONT, so a PNG is drawn alike on every system and lays out like the SVG.
pub(crate) const SANS: [&[u8]; 2] = [include_bytes!("../assets/fonts/LiberationSans-Regular.ttf"), include_bytes!("../assets/fonts/LiberationSans-Bold.ttf")];

/// Pixels per drawing unit of a saved chart: 600 dpi, the usual minimum for line art (the drawing is laid out at 96 per inch).
pub const DPI600: f32 = 6.25;

/// The drawing as a PNG picture, `scale` pixels per drawing unit, marked to print `mm` wide (None: at 96 units per inch).
/// Only the bundled font is used, never one of the system.
pub fn png(svg: &str, scale: f32, mm: Option<f64>) -> Result<Vec<u8>, String> {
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
    let dpi = mm.map_or(96.0 * scale as f64, |mm| w as f64 / (mm / 25.4));
    pix.encode_png().map(|p| with_dpi(p, dpi)).map_err(|e| e.to_string())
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
            y: "Calculated".into(),
            cats: vec!["SiO2".into(), "FeOT".into()],
            series: vec![Series { name: String::new(), color: [200, 90, 30], kind: Kind::Bars(0.6), pts: vec![[0.0, 0.2], [1.0, -1.5]] }],
            ..Default::default()
        };
        let s = chart(&[c]);
        assert!(s.contains("&lt;test&gt;") && s.matches("<rect").count() == 4 && s.contains(">\u{2212}1.0<") && s.contains(">FeO<tspan baseline-shift=\"super\" font-size=\"72%\">T</tspan><") && s.contains("SiO<tspan baseline-shift=\"sub\""));
        let png = png(&s, DPI600, None).unwrap();
        let im = image::load_from_memory(&png).unwrap().to_rgba8();
        // 90 mm wide at 600 dpi, and the file says so (23622 pixels per metre).
        assert_eq!(im.width(), 2125);
        assert!(png.windows(13).any(|w| w[..4] == *b"pHYs" && w[4..8] == 23622u32.to_be_bytes() && w[12] == 1));
        // The negative bar is drawn in its colour; the axis title is drawn as text (dark pixels at the left edge).
        assert!(im.pixels().any(|p| p.0 == [200, 90, 30, 255]));
        assert!((20..100).any(|x| (0..im.height()).any(|y| im.get_pixel(x, y).0[0] < 100)), "no text drawn");
        // Both faces are bundled: bold text takes more ink than regular text.
        let ink = |weight: &str| {
            let t = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="40"><text x="5" y="30" {FONT} font-size="24" font-weight="{weight}">Fe deficit</text></svg>"#);
            image::load_from_memory(&super::png(&t, 1.0, None).unwrap()).unwrap().to_rgba8().pixels().filter(|p| p.0[3] > 128).count()
        };
        let (regular, bold) = (ink("normal"), ink("bold"));
        assert!(regular > 100 && bold as f64 > 1.15 * regular as f64, "{regular} {bold}");
        // The same drawing gives the same picture, whatever fonts the system has.
        assert_eq!(png, super::png(&s, DPI600, None).unwrap());
    }

    #[test]
    fn error_bars_stay_inside_the_frame() {
        let dot = Series { name: String::new(), color: [0; 3], kind: Kind::Points(3.0), pts: vec![[5.0, 5.0]] };
        let s = chart(&[Chart { series: vec![dot], hbars: vec![(5.0, -100.0, 6.0, 1.0)], range: Some([0.0, 10.0, 0.0, 10.0]), ..Default::default() }]);
        let bar = s.split("<path d=\"").map(|p| p.split('"').next().unwrap()).find(|p| p.contains('H')).unwrap();
        // Cut on the left, where it has no cap; the right end is inside and keeps its own.
        assert_eq!(bar.matches("v6").count(), 1, "{bar}");
        let left: f64 = bar[1..].split(' ').next().unwrap().parse().unwrap();
        assert!(left > 20.0, "{bar}");
    }

    #[test]
    fn line_series_are_polylines() {
        let line = |dashed| Series { name: String::new(), color: [40, 160, 60], kind: Kind::Line(2.0, dashed), pts: vec![[50.0, 80.0], [60.0, 85.0], [70.0, 89.0]] };
        // Reversed x: the point with the larger x is drawn further left.
        let cx = |flip_x| {
            let s = chart(&[Chart { series: vec![Series { name: String::new(), color: [0; 3], kind: Kind::Points(3.0), pts: vec![[1.0, 1.0], [9.0, 2.0]] }], flip_x, ..Default::default() }]);
            s.split("<circle cx=\"").skip(1).map(|p| p.split('"').next().unwrap().parse::<f64>().unwrap()).collect::<Vec<_>>()
        };
        assert!(cx(false)[0] < cx(false)[1] && cx(true)[0] > cx(true)[1]);
        let s = chart(&[Chart { series: vec![line(false), line(true)], ..Default::default() }]);
        assert_eq!((s.matches("<polyline").count(), s.matches("stroke-dasharray=\"5 3\"").count()), (2, 1));
        let im = image::load_from_memory(&png(&s, 1.0, None).unwrap()).unwrap().to_rgba8();
        assert!(im.pixels().any(|p| p.0 == [40, 160, 60, 255]), "line not drawn");
        // Lines end at the frame, the key of a dashed line is dashed, and labels of near points do not overlap.
        assert_eq!(clip(&[[0.0, 0.0], [10.0, 10.0]], [2.0, 8.0, 0.0, 5.0]), vec![vec![[2.0, 2.0], [5.0, 5.0]]]);
        assert!(clip(&[[0.0, 9.0], [10.0, 9.0]], [2.0, 8.0, 0.0, 5.0]).is_empty());
        let s = chart(&[Chart { series: vec![Series { name: "K_D".into(), ..line(true) }], ..Default::default() }]);
        assert_eq!(s.matches("stroke-dasharray=\"5 3\"").count(), 2);
        let at = place_labels(&[(100.0, 100.0, 40.0, 4.0), (103.0, 101.0, 40.0, 4.0)], &[[96.0, 96.0, 104.0, 104.0], [99.0, 97.0, 107.0, 105.0]], [50.0, 330.0, 10.0, 230.0]);
        assert!((at[0].1 - at[1].1).abs() >= SMALL || (at[0].0 - at[1].0).abs() >= 40.0, "{at:?}");
        // Tilted labels start at their own points and leave room above.
        let runs = |tilt| Chart { tilt, series: vec![Series { name: String::new(), color: [0, 0, 0], kind: Kind::Points(3.0), pts: vec![[1.0, 1.0], [2.0, 1.0]] }], labels: vec![(1.0, 1.0, "KT-1".into()), (2.0, 1.0, "KT-2".into())], ..Default::default() };
        let (plain, tilted) = (frame(&runs(false)), frame(&runs(true)));
        assert!(tilted.y[1] > plain.y[1] && tilted.x[1] > plain.x[1]);
        assert_eq!(chart(&[runs(true)]).matches("rotate(-45)").count(), 2);
        // A filled band reaches down to zero.
        let s = chart(&[Chart { series: vec![Series { name: "Melt".into(), color: [200, 30, 30], kind: Kind::Area, pts: vec![[1.0, 40.0], [2.0, 60.0]] }], ..Default::default() }]);
        assert_eq!(s.matches("<polygon").count(), 1);
        assert!(image::load_from_memory(&png(&s, 1.0, None).unwrap()).unwrap().to_rgba8().pixels().any(|p| p.0 == [200, 30, 30, 255]));
    }
}
