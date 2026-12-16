//! Floating search palette and help sheet.

use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, BorderType, Clear, Paragraph};

use crate::app::App;
use crate::theme;

fn centered(area: Rect, w: u16, h: u16) -> Rect {
    let w = w.min(area.width);
    let h = h.min(area.height);
    let v = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(h),
        Constraint::Fill(1),
    ])
    .split(area);
    Layout::horizontal([
        Constraint::Fill(1),
        Constraint::Length(w),
        Constraint::Fill(1),
    ])
    .split(v[1])[1]
}

pub fn search(f: &mut Frame, area: Rect, app: &App) {
    let Some(search) = &app.search else { return };
    let rect = centered(area, 64, 18);
    f.render_widget(Clear, rect);
    let block = Block::default()
        .borders(ratatui::widgets::Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::accent()))
        .style(Style::default().bg(theme::panel()))
        .title_top(Line::from(Span::styled(
            " find a place ",
            Style::default().fg(theme::accent()),
        )));
    let inner = block.inner(rect);
    f.render_widget(block, rect);
    if inner.height < 4 {
        return;
    }

    let rows = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(1),
        Constraint::Length(1),
    ])
    .split(inner);

    let input = Line::from(vec![
        Span::styled(" / ", Style::default().fg(theme::accent())),
        Span::styled(
            if search.query.is_empty() {
                "type a city…".to_string()
            } else {
                search.query.clone()
            },
            Style::default()
                .fg(if search.query.is_empty() {
                    theme::faint()
                } else {
                    theme::text()
                })
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("▏", Style::default().fg(theme::accent())),
    ]);
    f.render_widget(
        Paragraph::new(Text::from(vec![input, Line::from("")])),
        rows[0],
    );

    if search.loading && search.results.is_empty() {
        f.render_widget(
            Paragraph::new(Span::styled(
                "searching…",
                Style::default().fg(theme::dim()),
            )),
            rows[1],
        );
    } else if search.results.is_empty() && !search.query.is_empty() {
        f.render_widget(
            Paragraph::new(Span::styled(
                "no matches",
                Style::default().fg(theme::faint()),
            )),
            rows[1],
        );
    } else {
        let lines: Vec<Line> = search
            .results
            .iter()
            .enumerate()
            .take(rows[1].height as usize)
            .map(|(i, p)| {
                let selected = i == search.sel;
                let mut sub = String::new();
                if let Some(a) = &p.admin1 {
                    sub.push_str(a);
                }
                if let Some(c) = &p.country {
                    if !sub.is_empty() {
                        sub.push_str(", ");
                    }
                    sub.push_str(c);
                }
                Line::from(vec![
                    Span::styled(
                        if selected { " ▸ " } else { "   " },
                        Style::default().fg(theme::accent()),
                    ),
                    Span::styled(
                        format!("{:<26}", p.name),
                        Style::default()
                            .fg(if selected {
                                theme::text()
                            } else {
                                theme::dim()
                            })
                            .bg(if selected {
                                theme::rgb((22, 50, 72))
                            } else {
                                theme::panel()
                            })
                            .add_modifier(if selected {
                                Modifier::BOLD
                            } else {
                                Modifier::empty()
                            }),
                    ),
                    Span::styled(sub, Style::default().fg(theme::faint())),
                ])
            })
            .collect();
        f.render_widget(Paragraph::new(Text::from(lines)), rows[1]);
    }

    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            "enter open · ↑↓ move · esc cancel",
            Style::default().fg(theme::faint()),
        ))),
        rows[2],
    );
}

pub fn help(f: &mut Frame, area: Rect) {
    let rect = centered(area, 66, 22);
    f.render_widget(Clear, rect);
    let block = Block::default()
        .borders(ratatui::widgets::Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::accent()))
        .style(Style::default().bg(theme::panel()))
        .title_top(Line::from(Span::styled(
            " windy-tui ",
            Style::default()
                .fg(theme::accent())
                .add_modifier(Modifier::BOLD),
        )))
        .title_bottom(Line::from(Span::styled(
            " data: open-meteo · alerts: nws (us) · ip: ipapi.co ",
            Style::default().fg(theme::faint()),
        )));
    let inner = block.inner(rect);
    f.render_widget(block, rect);

    let keys: [(&str, &str); 16] = [
        ("1 - 7", "jump to a view"),
        ("tab / ⇧tab", "cycle views"),
        ("h l ← →", "previous / next view"),
        ("j k ↑ ↓", "move inside a view"),
        ("g G", "first / last hour"),
        ("/", "search a place"),
        ("enter", "open selected place"),
        ("u", "metric ⇄ imperial"),
        ("f", "save / unsave place"),
        ("x", "remove favorite"),
        ("r", "refresh now"),
        ("?", "this sheet"),
        ("q", "quit"),
        ("esc", "close overlays"),
        ("--city", "start somewhere else"),
        ("--json", "print a snapshot"),
    ];
    let mut lines = vec![
        Line::from(vec![
            Span::styled("views  ", Style::default().fg(theme::faint())),
            Span::styled(
                "now · hourly · 7-day · wind · rain · air · compare",
                Style::default().fg(theme::dim()),
            ),
        ]),
        Line::from(""),
    ];
    for (k, d) in keys {
        lines.push(Line::from(vec![
            Span::styled(format!(" {:<10}", k), Style::default().fg(theme::accent())),
            Span::styled(d, Style::default().fg(theme::dim())),
        ]));
    }
    f.render_widget(
        Paragraph::new(Text::from(lines)).alignment(Alignment::Left),
        inner,
    );
}
