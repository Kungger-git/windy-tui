//! Small drawing primitives shared by every view.

use chrono::{Datelike, NaiveDate, NaiveDateTime, Timelike};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};

use crate::theme;

pub fn fmt_time(t: NaiveDateTime) -> String {
    format!("{:02}:{:02}", t.hour(), t.minute())
}

pub fn fmt_hour(t: NaiveDateTime) -> String {
    format!("{:02}:00", t.hour())
}

pub fn fmt_day(date: NaiveDate, today: NaiveDate) -> String {
    let delta = (date - today).num_days();
    if delta == 0 {
        "Today".into()
    } else if delta == 1 {
        "Tmrw".into()
    } else {
        use chrono::Weekday;
        let wd: Weekday = date.weekday();
        format!(
            "{} {:02}",
            ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][wd.num_days_from_monday() as usize],
            date.day()
        )
    }
}

/// 3x5 pixel font rendered two columns wide per pixel. Used for the hero temp.
fn pattern(ch: char) -> Option<[&'static str; 5]> {
    Some(match ch {
        '0' => ["111", "101", "101", "101", "111"],
        '1' => ["010", "110", "010", "010", "111"],
        '2' => ["111", "001", "111", "100", "111"],
        '3' => ["111", "001", "111", "001", "111"],
        '4' => ["101", "101", "111", "001", "001"],
        '5' => ["111", "100", "111", "001", "111"],
        '6' => ["111", "100", "111", "101", "111"],
        '7' => ["111", "001", "001", "001", "001"],
        '8' => ["111", "101", "111", "101", "111"],
        '9' => ["111", "101", "111", "001", "111"],
        '-' => ["000", "000", "111", "000", "000"],
        '°' => ["111", "101", "111", "000", "000"],
        '.' => ["000", "000", "000", "000", "010"],
        _ => return None,
    })
}

pub fn big_text(s: &str, color: Color) -> Vec<Line<'static>> {
    let chars: Vec<char> = s.chars().filter(|c| pattern(*c).is_some()).collect();
    let span_for = |run: &str, block: bool| -> Span<'static> {
        if block {
            Span::styled(
                run.to_string(),
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            )
        } else {
            Span::raw(run.to_string())
        }
    };

    (0..5)
        .map(|row| {
            let mut out = String::new();
            for (i, ch) in chars.iter().enumerate() {
                let pat = pattern(*ch).unwrap();
                for col in 0..3 {
                    out.push_str(if pat[row].as_bytes()[col] == b'1' {
                        "██"
                    } else {
                        "  "
                    });
                }
                if i + 1 < chars.len() {
                    out.push(' ');
                }
            }
            let trimmed = out.trim_end();
            // Coalesce runs of identical glyphs into a single span.
            let mut spans: Vec<Span<'static>> = Vec::new();
            let mut run = String::new();
            let mut block = false;
            for c in trimmed.chars() {
                let is_block = c == '█';
                if !run.is_empty() && is_block != block {
                    spans.push(span_for(&run, block));
                    run.clear();
                }
                block = is_block;
                run.push(c);
            }
            if !run.is_empty() {
                spans.push(span_for(&run, block));
            }
            Line::from(spans)
        })
        .collect()
}

/// `███░░░░` style meter.
pub fn meter_spans(pct: f64, width: usize, color: Color) -> Vec<Span<'static>> {
    let pct = pct.clamp(0.0, 100.0);
    let filled = ((pct / 100.0) * width as f64).round() as usize;
    vec![
        Span::styled("█".repeat(filled), Style::default().fg(color)),
        Span::styled(
            "░".repeat(width.saturating_sub(filled)),
            Style::default().fg(theme::faint()),
        ),
    ]
}

/// Envelope bar: a coloured run inside the global min/max, with faint track.
pub fn envelope(
    value: f64,
    inner_lo: f64,
    inner_hi: f64,
    global_lo: f64,
    global_hi: f64,
    width: usize,
) -> Vec<Span<'static>> {
    let span = (global_hi - global_lo).max(0.001);
    let to_col = |v: f64| (((v - global_lo) / span) * width as f64).round() as isize;
    let start = to_col(inner_lo).clamp(0, width as isize) as usize;
    let end = to_col(inner_hi).clamp(0, width as isize) as usize;
    let end = end.max(start + 1).min(width);

    let mut spans = Vec::with_capacity(width);
    for i in 0..width {
        if i >= start && i < end {
            let t = inner_lo
                + (inner_hi - inner_lo) * ((i - start) as f64 / (end - start).max(1) as f64);
            spans.push(Span::styled("━", Style::default().fg(theme::temp_color(t))));
        } else {
            spans.push(Span::styled("·", Style::default().fg(theme::faint())));
        }
    }
    let _ = value;
    spans
}

/// Vertical bars from a series, using eighth-block glyphs.
pub fn bars(values: &[f64], max: f64, color_of: impl Fn(f64) -> Color) -> Vec<Span<'static>> {
    const GLYPHS: [&str; 9] = [" ", "▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];
    let max = max.max(0.001);
    values
        .iter()
        .map(|v| {
            let frac = (v / max).clamp(0.0, 1.0);
            let idx = ((frac * 8.0).round() as usize).min(8);
            Span::styled(GLYPHS[idx], Style::default().fg(color_of(*v)))
        })
        .collect()
}

pub fn chips(items: &[(&str, &str)], active: Option<usize>) -> Line<'static> {
    let mut spans = Vec::new();
    for (i, (key, label)) in items.iter().enumerate() {
        let (fg, bg) = if Some(i) == active {
            (theme::bg(), theme::accent())
        } else {
            (theme::dim(), theme::bg())
        };
        spans.push(Span::styled(
            format!(" {key} {label} "),
            Style::default()
                .fg(fg)
                .bg(if Some(i) == active { bg } else { theme::bg() }),
        ));
        spans.push(Span::raw(" "));
    }
    Line::from(spans)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line_text(l: &Line) -> String {
        l.spans.iter().map(|s| s.content.as_ref()).collect()
    }

    #[test]
    fn big_text_has_five_rows_and_strips_trailing_space() {
        let lines = big_text("21°", Color::Blue);
        assert_eq!(lines.len(), 5);
        for l in &lines {
            let t = line_text(l);
            assert!(!t.ends_with(' '), "trailing space in {t:?}");
            assert!(t.chars().count() <= 20, "row too wide: {t:?}");
        }
        assert!(lines.iter().any(|l| line_text(l).contains("██")));
    }

    #[test]
    fn unknown_characters_are_ignored() {
        let lines = big_text("7x", Color::Blue);
        assert_eq!(lines.len(), 5);
        assert!(line_text(&lines[0]).chars().count() <= 6);
    }

    #[test]
    fn meter_fills_proportionally() {
        let m = meter_spans(50.0, 10, Color::Blue);
        assert_eq!(m[0].content, "█████");
        assert_eq!(m[1].content, "░░░░░");
        let full = meter_spans(100.0, 4, Color::Blue);
        assert_eq!(full[0].content, "████");
    }

    #[test]
    fn envelope_draws_inside_track() {
        let text: String = envelope(20.0, 18.0, 22.0, 10.0, 30.0, 20)
            .iter()
            .map(|s| s.content.as_ref())
            .collect();
        assert_eq!(text.chars().count(), 20);
        assert!(text.contains('━'));
        assert!(text.contains('·'));
        let full: String = envelope(20.0, 10.0, 30.0, 10.0, 30.0, 8)
            .iter()
            .map(|s| s.content.as_ref())
            .collect();
        assert_eq!(full, "━━━━━━━━");
    }

    #[test]
    fn bars_map_to_glyphs() {
        let spans = bars(&[0.0, 0.5, 1.0], 1.0, |_| Color::Blue);
        assert_eq!(spans[0].content, " ");
        assert_eq!(spans[2].content, "█");
    }
}
