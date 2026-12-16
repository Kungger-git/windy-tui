//! Windy-inspired palette. Every colour goes through `rgb()` so the UI degrades
//! cleanly from truecolor to 256 colours to no colour at all.

use std::sync::OnceLock;

use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Padding};

pub type Rgb = (u8, u8, u8);

#[derive(Clone, Copy, Debug)]
pub struct Caps {
    pub truecolor: bool,
    pub color: bool,
}

fn caps() -> Caps {
    static CAPS: OnceLock<Caps> = OnceLock::new();
    *CAPS.get_or_init(|| {
        let no_color = std::env::var_os("NO_COLOR").is_some();
        let term = std::env::var("TERM").unwrap_or_default();
        let ct = std::env::var("COLORTERM")
            .unwrap_or_default()
            .to_lowercase();
        let color = !no_color && term != "dumb";
        let truecolor = color && (ct.contains("truecolor") || ct.contains("24bit"));
        Caps { truecolor, color }
    })
}

pub fn rgb(c: Rgb) -> Color {
    let caps = caps();
    if !caps.color {
        return Color::Reset;
    }
    if caps.truecolor {
        Color::Rgb(c.0, c.1, c.2)
    } else {
        Color::Indexed(quantize(c))
    }
}

/// Nearest xterm-256 entry for an RGB triple.
pub fn quantize(c: Rgb) -> u8 {
    let (r, g, b) = (c.0 as f64, c.1 as f64, c.2 as f64);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    // Near-grey inputs map better onto the 24-step grey ramp.
    if max - min < 14.0 {
        let idx = (((r + g + b) / 3.0 - 8.0) / 10.0).round().clamp(0.0, 23.0) as u8;
        return 232 + idx;
    }
    let q = |v: f64| (v / 255.0 * 5.0).round() as u8;
    let (qi, qj, qk) = (q(r), q(g), q(b));
    let cube = 16 + 36 * qi + 6 * qj + qk;
    // Compare the cube colour with the grey ramp and keep whichever is closer.
    let cr = [0u8, 95, 135, 175, 215, 255][qi as usize] as f64;
    let cg = [0u8, 95, 135, 175, 215, 255][qj as usize] as f64;
    let cb = [0u8, 95, 135, 175, 215, 255][qk as usize] as f64;
    let dcube = (cr - r).powi(2) + (cg - g).powi(2) + (cb - b).powi(2);
    let gi = (((r + g + b) / 3.0 - 8.0) / 10.0).round().clamp(0.0, 23.0);
    let gv = 8.0 + gi * 10.0;
    let dgrey = (gv - r).powi(2) + (gv - g).powi(2) + (gv - b).powi(2);
    if dgrey < dcube { 232 + gi as u8 } else { cube }
}

// --- base palette -----------------------------------------------------------

pub const BG: Rgb = (11, 27, 43);
pub const PANEL: Rgb = (16, 38, 58);
pub const BORDER: Rgb = (30, 66, 94);
pub const TEXT: Rgb = (230, 242, 248);
pub const DIM: Rgb = (124, 156, 178);
pub const FAINT: Rgb = (72, 100, 122);
pub const ACCENT: Rgb = (56, 189, 248);
pub const TEAL: Rgb = (45, 212, 191);
pub const MAGENTA: Rgb = (244, 114, 182);
pub const AMBER: Rgb = (251, 191, 36);
pub const RED: Rgb = (239, 68, 68);

pub fn bg() -> Color {
    rgb(BG)
}
pub fn panel() -> Color {
    rgb(PANEL)
}
pub fn border() -> Color {
    rgb(BORDER)
}
pub fn text() -> Color {
    rgb(TEXT)
}
pub fn dim() -> Color {
    rgb(DIM)
}
pub fn faint() -> Color {
    rgb(FAINT)
}
pub fn accent() -> Color {
    rgb(ACCENT)
}
pub fn teal() -> Color {
    rgb(TEAL)
}
pub fn magenta() -> Color {
    rgb(MAGENTA)
}
pub fn amber() -> Color {
    rgb(AMBER)
}
pub fn red() -> Color {
    rgb(RED)
}
pub fn orange() -> Color {
    rgb((249, 115, 22))
}

pub fn title_style() -> Style {
    Style::default().fg(faint()).add_modifier(Modifier::BOLD)
}

pub fn panel_block(title: &str) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border()))
        .style(Style::default().bg(bg()))
        .title_top(Line::from(Span::styled(
            format!(" {title} "),
            title_style(),
        )))
        .padding(Padding::horizontal(0))
}

// --- ramps ------------------------------------------------------------------

fn lerp_stops(stops: &[(f64, Rgb)], x: f64) -> Rgb {
    if stops.is_empty() {
        return TEXT;
    }
    let x = x.clamp(stops[0].0, stops[stops.len() - 1].0);
    for w in stops.windows(2) {
        let (a, ca) = w[0];
        let (b, cb) = w[1];
        if x <= b {
            let t = if (b - a).abs() < f64::EPSILON {
                0.0
            } else {
                (x - a) / (b - a)
            };
            let f = |p: u8, q: u8| (p as f64 + (q as f64 - p as f64) * t).round() as u8;
            return (f(ca.0, cb.0), f(ca.1, cb.1), f(ca.2, cb.2));
        }
    }
    stops[stops.len() - 1].1
}

const TEMP_STOPS: &[(f64, Rgb)] = &[
    (-25.0, (126, 146, 255)),
    (-10.0, (56, 189, 248)),
    (2.0, (45, 212, 191)),
    (12.0, (163, 230, 53)),
    (20.0, (251, 191, 36)),
    (28.0, (249, 115, 22)),
    (35.0, (239, 68, 68)),
    (43.0, (190, 24, 93)),
];

const WIND_STOPS: &[(f64, Rgb)] = &[
    (0.0, (34, 64, 96)),
    (8.0, (45, 120, 160)),
    (20.0, (56, 189, 248)),
    (40.0, (45, 212, 191)),
    (60.0, (251, 191, 36)),
    (85.0, (244, 114, 182)),
    (120.0, (239, 68, 68)),
];

const PRECIP_STOPS: &[(f64, Rgb)] = &[
    (0.0, (20, 42, 62)),
    (0.2, (56, 189, 248)),
    (1.5, (45, 212, 191)),
    (4.0, (251, 191, 36)),
    (9.0, (249, 115, 22)),
    (18.0, (190, 24, 93)),
];

const AQI_STOPS: &[(f64, Rgb)] = &[
    (0.0, (45, 212, 191)),
    (20.0, (163, 230, 53)),
    (40.0, (251, 191, 36)),
    (60.0, (249, 115, 22)),
    (80.0, (239, 68, 68)),
    (100.0, (190, 24, 93)),
];

pub fn temp_color(celsius: f64) -> Color {
    rgb(lerp_stops(TEMP_STOPS, celsius))
}
pub fn wind_color(kmh: f64) -> Color {
    rgb(lerp_stops(WIND_STOPS, kmh))
}
pub fn wind_rgb(kmh: f64) -> Rgb {
    lerp_stops(WIND_STOPS, kmh)
}
pub fn precip_color(mm: f64) -> Color {
    rgb(lerp_stops(PRECIP_STOPS, mm))
}
pub fn aqi_color(aqi: f64) -> Color {
    rgb(lerp_stops(AQI_STOPS, aqi))
}

pub fn prob_color(pct: f64) -> Color {
    if pct < 1.0 {
        return faint();
    }
    rgb(lerp_stops(
        &[
            (0.0, (34, 64, 96)),
            (60.0, (56, 189, 248)),
            (100.0, (244, 114, 182)),
        ],
        pct,
    ))
}

pub fn uv_color(uv: f64) -> Color {
    rgb(lerp_stops(
        &[
            (0.0, (45, 212, 191)),
            (3.0, (163, 230, 53)),
            (6.0, (251, 191, 36)),
            (8.0, (249, 115, 22)),
            (11.0, (190, 24, 93)),
        ],
        uv,
    ))
}

pub fn humidity_color(pct: f64) -> Color {
    rgb(lerp_stops(
        &[
            (0.0, (251, 191, 36)),
            (50.0, (45, 212, 191)),
            (100.0, (56, 189, 248)),
        ],
        pct,
    ))
}

/// A crude 1xN gradient strip, useful for legends.
pub fn legend_spans(stops: &[(f64, Rgb)], w: usize) -> Vec<Span<'static>> {
    let mut spans = Vec::with_capacity(w);
    let lo = stops[0].0;
    let hi = stops[stops.len() - 1].0;
    for i in 0..w {
        let x = lo + (hi - lo) * (i as f64 / (w.max(2) - 1) as f64);
        spans.push(Span::styled(
            "█",
            Style::default().fg(rgb(lerp_stops(stops, x))),
        ));
    }
    spans
}

pub fn legend_stops(stops: &[(f64, Rgb)], w: usize) -> Line<'static> {
    Line::from(legend_spans(stops, w))
}

pub fn temp_legend_spans(w: usize) -> Vec<Span<'static>> {
    legend_spans(TEMP_STOPS, w)
}
pub fn wind_legend(w: usize) -> Line<'static> {
    legend_stops(WIND_STOPS, w)
}
pub fn precip_legend(w: usize) -> Line<'static> {
    legend_stops(PRECIP_STOPS, w)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ramp_interpolates_and_clamps() {
        let cold = lerp_stops(TEMP_STOPS, -100.0);
        assert_eq!(cold, (126, 146, 255));
        let hot = lerp_stops(TEMP_STOPS, 100.0);
        assert_eq!(hot, (190, 24, 93));
        let mid = lerp_stops(TEMP_STOPS, 20.0);
        assert_eq!(mid, (251, 191, 36));
    }

    #[test]
    fn quantize_returns_valid_index() {
        for c in [(0, 0, 0), (255, 255, 255), (56, 189, 248), (11, 27, 43)] {
            let idx = quantize(c);
            assert!(idx >= 16);
        }
        // greys go to the grey ramp
        assert!(quantize((128, 128, 128)) >= 232);
    }
}
