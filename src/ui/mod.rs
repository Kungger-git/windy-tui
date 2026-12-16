//! View dispatch plus the two chrome rows (header / footer).

pub mod air;
pub mod compare;
pub mod current;
pub mod daily;
pub mod hourly;
pub mod overlays;
pub mod rain;
pub mod widgets;
pub mod wind;

#[cfg(test)]
mod tests;

use chrono::Timelike;
use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, BorderType, Paragraph};

use crate::app::{App, Status, View};
use crate::theme;

pub fn render(f: &mut Frame, app: &App) {
    let area = f.area();
    f.render_widget(
        Block::default().style(Style::default().bg(theme::bg())),
        area,
    );
    let rows = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(4),
        Constraint::Length(1),
    ])
    .split(area);

    header(f, rows[0], app);
    match app.view {
        View::Current => current::render(f, rows[1], app),
        View::Hourly => hourly::render(f, rows[1], app),
        View::Daily => daily::render(f, rows[1], app),
        View::Wind => wind::render(f, rows[1], app),
        View::Rain => rain::render(f, rows[1], app),
        View::Air => air::render(f, rows[1], app),
        View::Compare => compare::render(f, rows[1], app),
    }
    footer(f, rows[2], app);

    if app.help {
        overlays::help(f, area);
    }
    if app.search.is_some() {
        overlays::search(f, area, app);
    }
}

fn status_color(status: &Status) -> ratatui::style::Color {
    match status {
        Status::Live => theme::teal(),
        Status::Connecting => theme::amber(),
        Status::Cached(_) => theme::dim(),
        Status::Stale(_) | Status::Offline(_) => theme::amber(),
        Status::Error(_) => theme::red(),
    }
}

fn header(f: &mut Frame, area: Rect, app: &App) {
    let time = app.local_now();
    let clock = format!(
        "{} {:02}:{:02}",
        ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
            [chrono::Datelike::weekday(&time).num_days_from_monday() as usize],
        time.hour(),
        time.minute()
    );

    let mut left: Vec<Span> = vec![
        Span::styled(
            "◆ ",
            Style::default()
                .fg(theme::accent())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "windy",
            Style::default()
                .fg(theme::accent())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "tui",
            Style::default()
                .fg(theme::magenta())
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
        Span::styled("  ·  ", Style::default().fg(theme::faint())),
        Span::styled(
            app.loc.label(),
            Style::default()
                .fg(theme::text())
                .add_modifier(Modifier::BOLD),
        ),
    ];
    if app.favorite_marker() {
        left.push(Span::styled(" ★", Style::default().fg(theme::amber())));
    }
    left.push(Span::styled(
        format!("   {clock}"),
        Style::default().fg(theme::dim()),
    ));

    let status_text = app.status.text();
    let right = vec![
        Span::styled(
            if app.is_busy() {
                format!("{} ", app.spinner())
            } else {
                String::new()
            },
            Style::default().fg(theme::accent()),
        ),
        Span::styled("● ", Style::default().fg(status_color(&app.status))),
        Span::styled(status_text, Style::default().fg(theme::dim())),
    ];

    let left_len: usize = left.iter().map(|s| s.content.chars().count()).sum();
    let right_len: usize = right.iter().map(|s| s.content.chars().count()).sum();
    let rule = "─".repeat(area.width as usize);
    let tabs = widgets::chips(
        &View::ALL
            .iter()
            .map(|v| {
                let key: &'static str = ["1", "2", "3", "4", "5", "6", "7"][v.num() - 1];
                (key, v.title())
            })
            .collect::<Vec<_>>(),
        Some(app.view.num() - 1),
    );

    let pad = (area.width as usize).saturating_sub(left_len + right_len + 1);
    let mut top = left;
    top.push(Span::raw(" ".repeat(pad)));
    top.extend(right);

    let text = Text::from(vec![
        Line::from(top),
        tabs,
        Line::from(Span::styled(
            rule,
            Style::default().fg(theme::rgb((24, 52, 74))),
        )),
    ]);
    f.render_widget(
        Paragraph::new(text).style(Style::default().bg(theme::bg())),
        area,
    );
}

fn footer(f: &mut Frame, area: Rect, app: &App) {
    let hints: &[(&str, &str)] = match app.view {
        View::Current => &[
            ("1-7", "views"),
            ("/", "search"),
            ("u", "units"),
            ("f", "save"),
            ("r", "refresh"),
        ],
        View::Hourly => &[
            ("j/k", "hour"),
            ("g/G", "ends"),
            ("/", "search"),
            ("u", "units"),
            ("r", "refresh"),
        ],
        View::Daily => &[
            ("tab", "views"),
            ("/", "search"),
            ("u", "units"),
            ("r", "refresh"),
        ],
        View::Wind => &[("tab", "views"), ("/", "search"), ("r", "refresh")],
        View::Rain => &[("tab", "views"), ("/", "search"), ("r", "refresh")],
        View::Air => &[("tab", "views"), ("u", "units"), ("r", "refresh")],
        View::Compare => &[
            ("j/k", "place"),
            ("enter", "open"),
            ("f", "save"),
            ("x", "remove"),
        ],
    };
    let mut spans = vec![Span::styled(" ?", Style::default().fg(theme::faint()))];
    spans.push(Span::styled(" help", Style::default().fg(theme::faint())));
    for (key, label) in hints {
        spans.push(Span::styled(
            format!("  {key}"),
            Style::default().fg(theme::dim()),
        ));
        spans.push(Span::styled(
            format!(" {label}"),
            Style::default().fg(theme::faint()),
        ));
    }
    spans.push(Span::styled(
        "  q quit",
        Style::default().fg(theme::faint()),
    ));

    let unit = format!("{} · {}", app.units.temp_unit(), app.units.wind_unit());
    let toast = app.toast.as_ref().map(|(m, _)| m.clone());
    let mut right = vec![Span::styled(unit, Style::default().fg(theme::faint()))];
    if let Some(t) = toast {
        right.push(Span::styled(
            format!("  ·  {t}"),
            Style::default().fg(theme::teal()),
        ));
    }
    let used: usize = spans
        .iter()
        .map(|s| s.content.chars().count())
        .sum::<usize>()
        + right
            .iter()
            .map(|s| s.content.chars().count())
            .sum::<usize>();
    let pad = (area.width as usize).saturating_sub(used + 1);
    spans.push(Span::raw(" ".repeat(pad)));
    spans.extend(right);

    f.render_widget(Paragraph::new(Line::from(spans)), area);
}

/// Shared placeholder for "no data yet" / "offline" states.
pub fn placeholder(f: &mut Frame, area: Rect, app: &App, what: &str) {
    let (title, body) = match &app.status {
        Status::Error(e) => (
            "connection failed",
            format!("{e}\n\npress r to retry, / to change place"),
        ),
        _ if app.offline => (
            "offline",
            "no cached data for this place.\npress r after going online, or / to search".into(),
        ),
        _ => ("fetching", format!("loading {what}…")),
    };
    let block = Block::default()
        .borders(ratatui::widgets::Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::border()))
        .title_top(Line::from(Span::styled(
            format!(" {title} "),
            theme::title_style(),
        )));
    let inner = block.inner(area);
    f.render_widget(block, area);

    let lines = vec![
        Line::from(Span::styled(
            app.spinner().to_string(),
            Style::default().fg(theme::accent()),
        )),
        Line::from(""),
        Line::from(Span::styled(body, Style::default().fg(theme::dim()))),
    ];
    let w = inner.width.min(64);
    let h = 5.min(inner.height);
    let v = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(h),
        Constraint::Fill(1),
    ])
    .split(inner);
    let hz = Layout::horizontal([
        Constraint::Fill(1),
        Constraint::Length(w),
        Constraint::Fill(1),
    ])
    .split(v[1]);
    f.render_widget(
        Paragraph::new(Text::from(lines)).alignment(ratatui::layout::Alignment::Center),
        hz[1],
    );
}
