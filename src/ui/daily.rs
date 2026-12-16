//! 7-day view: temperature envelopes make the week readable at a glance.

use ratatui::Frame;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::Paragraph;

use crate::app::App;
use crate::model::weather;
use crate::theme;
use crate::ui::widgets;

fn pad(s: &str, w: usize, right: bool) -> String {
    let n = s.chars().count();
    if n >= w {
        s.chars().take(w).collect()
    } else if right {
        format!("{}{}", " ".repeat(w - n), s)
    } else {
        format!("{}{}", s, " ".repeat(w - n))
    }
}

pub fn render(f: &mut Frame, area: Rect, app: &App) {
    let Some(fc) = &app.forecast else {
        super::placeholder(f, area, app, "the 7-day outlook");
        return;
    };
    let block = theme::panel_block("7-day outlook");
    let inner = block.inner(area);
    f.render_widget(block, area);
    if inner.height < 4 {
        return;
    }

    let global_lo = fc.days.iter().map(|d| d.lo).fold(f64::INFINITY, f64::min);
    let global_hi = fc
        .days
        .iter()
        .map(|d| d.hi)
        .fold(f64::NEG_INFINITY, f64::max);
    let today = app.local_now().date();

    // Column budget: every fixed column. The leftover is the envelope strip,
    // one cell of which is the gap after the low temperature.
    let fixed = 7 + 2 + 18 + 6 + 6 + 6 + 12 + 8;
    let env_w = (inner.width as usize).saturating_sub(fixed).max(8);

    let mut lines: Vec<Line> = Vec::new();
    lines.push(Line::from(vec![
        Span::styled(pad("day", 7, false), Style::default().fg(theme::faint())),
        Span::styled(pad("", 2, false), Style::default().fg(theme::faint())),
        Span::styled(pad("sky", 18, false), Style::default().fg(theme::faint())),
        Span::styled(pad("lo", 6, true), Style::default().fg(theme::faint())),
        Span::styled(
            pad("", env_w.saturating_sub(2), true),
            Style::default().fg(theme::faint()),
        ),
        Span::styled(pad("hi", 6, true), Style::default().fg(theme::faint())),
        Span::styled(pad("rain", 6, true), Style::default().fg(theme::faint())),
        Span::styled(pad("wind", 12, true), Style::default().fg(theme::faint())),
        Span::styled(pad("uv", 8, true), Style::default().fg(theme::faint())),
    ]));

    // `past_days=1` gives us yesterday for hourly context; the outlook starts today.
    let days = fc.days.iter().filter(|d| d.date >= today).take(7);
    for (i, d) in days.enumerate().take(inner.height as usize - 1) {
        let w = weather(d.code);
        let label = pad(&widgets::fmt_day(d.date, today), 7, false);
        let mut spans = vec![
            Span::styled(
                label,
                Style::default()
                    .fg(if i == 0 {
                        theme::accent()
                    } else {
                        theme::text()
                    })
                    .add_modifier(if i == 0 {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            ),
            Span::styled(format!("{} ", w.icon), Style::default().fg(theme::dim())),
            Span::styled(pad(w.label, 18, false), Style::default().fg(theme::dim())),
            Span::styled(
                pad(&app.units.fmt_temp(d.lo), 6, true),
                Style::default().fg(theme::temp_color(d.lo)),
            ),
        ];
        spans.push(Span::raw(pad("", 1, true)));
        spans.extend(widgets::envelope(
            d.hi,
            d.lo,
            d.hi,
            global_lo,
            global_hi,
            env_w.saturating_sub(1),
        ));
        spans.push(Span::styled(
            pad(&app.units.fmt_temp(d.hi), 6, true),
            Style::default().fg(theme::temp_color(d.hi)),
        ));
        spans.push(Span::styled(
            pad(&format!("{:.0}%", d.prob), 6, true),
            Style::default().fg(theme::prob_color(d.prob)),
        ));
        spans.push(Span::styled(
            pad(
                &format!(
                    "{} {}",
                    crate::model::wind_arrow(d.dir),
                    app.units.wind(d.wind_max).round()
                ),
                12,
                true,
            ),
            Style::default().fg(theme::wind_color(d.wind_max)),
        ));
        spans.push(Span::styled(
            pad(&format!("{:.1}", d.uv), 8, true),
            Style::default().fg(theme::uv_color(d.uv)),
        ));
        lines.push(Line::from(spans));
        if i + 1 == inner.height as usize - 1 {
            break;
        }
    }

    let mut footer_spans = vec![
        Span::styled("  ", Style::default()),
        Span::styled("temperature envelope", Style::default().fg(theme::faint())),
        Span::raw("  "),
    ];
    footer_spans.extend(theme::temp_legend_spans(12));
    footer_spans.push(Span::styled(
        "  model best_match · times local",
        Style::default().fg(theme::faint()),
    ));
    lines.push(Line::from(footer_spans));

    f.render_widget(Paragraph::new(Text::from(lines)), inner);
}
