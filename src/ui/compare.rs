//! Multi-city comparison, baobab-style columns but as rows so names fit.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::Paragraph;

use crate::app::App;
use crate::model::{CompareRow, weather};
use crate::theme;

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
    let block = theme::panel_block("compare · enter opens · f saves · x removes");
    let inner = block.inner(area);
    f.render_widget(block, area);
    if inner.height < 3 {
        return;
    }

    let rows = Layout::vertical([Constraint::Length(2), Constraint::Min(1)]).split(inner);
    let count = app.compare.len();
    let note = if app.cfg.favorites.is_empty() {
        "no favorites yet — press f somewhere nice".to_string()
    } else {
        format!("{count} places · {} saved", app.cfg.favorites.len())
    };
    f.render_widget(
        Paragraph::new(Line::from(Span::styled(
            note,
            Style::default().fg(theme::faint()),
        ))),
        rows[0],
    );

    let header = Line::from(Span::styled(
        format!(
            "{} {} {} {} {} {} {}",
            pad("place", 26, false),
            pad("now", 6, true),
            pad("feels", 6, true),
            pad("sky", 18, false),
            pad("wind", 14, true),
            pad("hi/lo", 11, true),
            pad("rain", 5, true),
        ),
        Style::default()
            .fg(theme::faint())
            .add_modifier(Modifier::BOLD),
    ));
    let body = Layout::vertical([Constraint::Length(1), Constraint::Min(1)]).split(rows[1]);
    f.render_widget(Paragraph::new(header), body[0]);

    let lines: Vec<Line> = app
        .compare
        .iter()
        .enumerate()
        .map(|(i, r)| row(r, app, i == app.compare_sel))
        .collect();
    f.render_widget(Paragraph::new(Text::from(lines)), body[1]);
}

fn row(r: &CompareRow, app: &App, selected: bool) -> Line<'static> {
    let bg = if selected {
        theme::panel()
    } else {
        theme::bg()
    };
    let w = weather(r.code);
    let name = if r.point.key() == app.loc.key() {
        format!("{} ●", r.point.name)
    } else {
        r.point.name.clone()
    };
    let mut spans = vec![
        Span::styled(
            pad(&name, 26, false),
            Style::default()
                .fg(theme::text())
                .bg(bg)
                .add_modifier(if selected {
                    Modifier::BOLD
                } else {
                    Modifier::empty()
                }),
        ),
        Span::styled(
            pad(&app.units.fmt_temp(r.temp), 6, true),
            Style::default().fg(theme::temp_color(r.temp)).bg(bg),
        ),
        Span::styled(
            pad(&app.units.fmt_temp(r.feels), 6, true),
            Style::default().fg(theme::dim()).bg(bg),
        ),
        Span::styled(
            pad(&format!(" {} {}", w.icon, w.label), 18, false),
            Style::default().fg(theme::dim()).bg(bg),
        ),
        Span::styled(
            pad(
                &format!(
                    "{} {}",
                    crate::model::wind_arrow(r.dir),
                    app.units.wind(r.wind).round()
                ),
                14,
                true,
            ),
            Style::default().fg(theme::wind_color(r.wind)).bg(bg),
        ),
        Span::styled(
            pad(
                &format!("{}/{}", app.units.fmt_temp(r.hi), app.units.fmt_temp(r.lo)),
                11,
                true,
            ),
            Style::default()
                .fg(theme::temp_color((r.hi + r.lo) / 2.0))
                .bg(bg),
        ),
        Span::styled(
            pad(&format!("{:.0}%", r.prob), 5, true),
            Style::default().fg(theme::prob_color(r.prob)).bg(bg),
        ),
    ];
    spans.insert(
        0,
        Span::styled(
            if selected { "▍" } else { " " },
            Style::default().fg(theme::accent()).bg(bg),
        ),
    );
    Line::from(spans)
}
