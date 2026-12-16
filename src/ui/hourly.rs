//! Hourly: a scrollable table with a live detail line for the highlighted hour.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, BorderType, Paragraph};

use crate::app::App;
use crate::model::{Hour, weather};
use crate::theme;
use crate::ui::widgets;

fn fit(s: &str, width: usize, right: bool) -> String {
    let count = s.chars().count();
    if count >= width {
        s.chars().take(width).collect()
    } else if right {
        format!("{}{}", " ".repeat(width - count), s)
    } else {
        format!("{}{}", s, " ".repeat(width - count))
    }
}

fn header_line() -> Line<'static> {
    let text = format!(
        "{} {} {} {} {} {} {} {} {}",
        fit("time", 6, false),
        fit("sky", 18, false),
        fit("temp", 6, true),
        fit("feels", 6, true),
        fit("rain", 6, true),
        fit("mm", 7, true),
        fit("wind", 16, false),
        fit("uv", 5, true),
        fit("hum", 5, true),
    );
    Line::from(Span::styled(
        text,
        Style::default()
            .fg(theme::faint())
            .add_modifier(Modifier::BOLD),
    ))
}

fn hour_line(h: &Hour, app: &App, selected: bool, past: bool) -> Line<'static> {
    let w = weather(h.code);
    let (fg, bg) = if selected {
        (theme::text(), theme::panel())
    } else if past {
        (theme::faint(), theme::bg())
    } else {
        (theme::text(), theme::bg())
    };
    let cell = Style::default().fg(fg).bg(bg);
    let mut spans = vec![
        Span::styled(
            fit(&widgets::fmt_hour(h.time).to_string(), 6, false),
            if selected {
                cell.add_modifier(Modifier::BOLD)
            } else {
                cell
            },
        ),
        Span::styled(
            fit(&format!("{} {}", w.icon, w.label), 18, false),
            Style::default()
                .fg(if past { theme::faint() } else { theme::dim() })
                .bg(bg),
        ),
        Span::styled(
            fit(&app.units.fmt_temp(h.temp), 6, true),
            Style::default().fg(theme::temp_color(h.temp)).bg(bg),
        ),
        Span::styled(
            fit(&app.units.fmt_temp(h.feels), 6, true),
            Style::default().fg(theme::dim()).bg(bg),
        ),
        Span::styled(
            fit(&format!("{:.0}%", h.precip_prob), 6, true),
            Style::default().fg(theme::prob_color(h.precip_prob)).bg(bg),
        ),
        Span::styled(
            fit(&app.units.fmt_precip(h.precip), 7, true),
            Style::default()
                .fg(if h.precip > 0.0 {
                    theme::accent()
                } else {
                    theme::faint()
                })
                .bg(bg),
        ),
        Span::styled(
            fit(
                &format!(
                    " {} {} {}",
                    crate::model::wind_arrow(h.dir),
                    app.units.wind(h.wind).round(),
                    crate::model::cardinal(h.dir)
                ),
                16,
                false,
            ),
            Style::default().fg(theme::wind_color(h.wind)).bg(bg),
        ),
        Span::styled(
            fit(&format!("{:.1}", h.uv), 5, true),
            Style::default().fg(theme::uv_color(h.uv)).bg(bg),
        ),
        Span::styled(" ", Style::default().bg(bg)),
        Span::styled(
            fit(&format!("{:.0}%", h.humidity), 5, true),
            Style::default()
                .fg(theme::humidity_color(h.humidity))
                .bg(bg),
        ),
    ];
    if selected {
        spans.insert(
            0,
            Span::styled("▍", Style::default().fg(theme::accent()).bg(bg)),
        );
    } else {
        spans.insert(0, Span::styled(" ", Style::default().bg(bg)));
    }
    Line::from(spans)
}

pub fn render(f: &mut Frame, area: Rect, app: &App) {
    let Some(fc) = &app.forecast else {
        super::placeholder(f, area, app, "the hourly forecast");
        return;
    };
    let block = Block::default()
        .borders(ratatui::widgets::Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::border()))
        .title_top(Line::from(Span::styled(" hourly ", theme::title_style())))
        .title_top(
            Line::from(Span::styled(
                format!(" {} hours · past 24 h kept for context ", fc.hours.len()),
                Style::default().fg(theme::faint()),
            ))
            .right_aligned(),
        );
    let inner = block.inner(area);
    f.render_widget(block, area);
    if inner.height < 3 {
        return;
    }

    let rows = Layout::vertical([Constraint::Length(2), Constraint::Min(1)]).split(inner);
    let sel = app.hourly_sel.min(fc.hours.len().saturating_sub(1));
    let h = &fc.hours[sel];
    let w = weather(h.code);
    let now = app.local_now();

    let detail = Line::from(vec![
        Span::styled(
            widgets::fmt_time(h.time),
            Style::default()
                .fg(theme::text())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("  {} {}", w.icon, w.label),
            Style::default().fg(theme::dim()),
        ),
        Span::styled("   ", Style::default()),
        Span::styled(
            app.units.fmt_temp(h.temp),
            Style::default()
                .fg(theme::temp_color(h.temp))
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("  feels {}", app.units.fmt_temp(h.feels)),
            Style::default().fg(theme::faint()),
        ),
        Span::styled(
            format!(
                "  rain {:.0}% {}",
                h.precip_prob,
                app.units.fmt_precip(h.precip)
            ),
            Style::default().fg(theme::prob_color(h.precip_prob)),
        ),
        Span::styled(
            format!(
                "  wind {} {}",
                crate::model::wind_arrow(h.dir),
                app.units.fmt_wind(h.wind)
            ),
            Style::default().fg(theme::wind_color(h.wind)),
        ),
        Span::styled(
            format!("  row {}/{}", sel + 1, fc.hours.len()),
            Style::default().fg(theme::faint()),
        ),
    ]);
    f.render_widget(Paragraph::new(detail), rows[0]);

    let body = Layout::vertical([Constraint::Length(1), Constraint::Min(1)]).split(rows[1]);
    f.render_widget(Paragraph::new(header_line()), body[0]);

    let visible = body[1].height as usize;
    if visible == 0 {
        return;
    }
    let len = fc.hours.len();
    let offset = sel
        .saturating_sub(visible / 2)
        .min(len.saturating_sub(visible));
    let lines: Vec<Line> = fc.hours[offset..(offset + visible).min(len)]
        .iter()
        .enumerate()
        .map(|(i, hour)| {
            let idx = offset + i;
            hour_line(hour, app, idx == sel, hour.time < now)
        })
        .collect();
    f.render_widget(Paragraph::new(Text::from(lines)), body[1]);
}
