//! Rain map: 6-hour accumulation heatmap plus the 2-hour nowcast strip.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::Paragraph;

use crate::app::App;
use crate::theme;
use crate::ui::widgets;

pub fn render(f: &mut Frame, area: Rect, app: &App) {
    if app.grid.is_none() {
        super::placeholder(f, area, app, "the rain map");
        return;
    }
    let rows = Layout::vertical([Constraint::Min(6), Constraint::Length(7)]).split(area);
    let cols = Layout::horizontal([Constraint::Min(24), Constraint::Length(30)]).split(rows[0]);
    heatmap(f, cols[0], app);
    side(f, cols[1], app);
    nowcast(f, rows[1], app);
}

fn heatmap(f: &mut Frame, area: Rect, app: &App) {
    let Some(grid) = &app.grid else { return };
    let block = theme::panel_block("rain · next 6 h");
    let inner = block.inner(area);
    f.render_widget(block, area);
    if inner.height == 0 || inner.width == 0 {
        return;
    }

    let g = &grid.precip;
    let cell_w = (inner.width as usize / g.nx.max(1)).clamp(1, 4);
    let max = g.max().max(0.1);
    let mut lines = Vec::with_capacity(inner.height as usize);
    for row in 0..inner.height as usize {
        let j = row * g.ny / inner.height.max(1) as usize;
        let mut spans: Vec<Span> = Vec::with_capacity(g.nx);
        for i in 0..g.nx {
            let v = g.at(i, j.min(g.ny - 1));
            if v < 0.005 {
                spans.push(Span::styled(
                    "·".repeat(cell_w),
                    Style::default().fg(theme::rgb((26, 52, 74))),
                ));
            } else {
                spans.push(Span::styled(
                    "█".repeat(cell_w),
                    Style::default().fg(theme::precip_color(v.min(max))),
                ));
            }
        }
        lines.push(Line::from(spans));
    }
    f.render_widget(Paragraph::new(Text::from(lines)), inner);
}

fn side(f: &mut Frame, area: Rect, app: &App) {
    let Some(grid) = &app.grid else { return };
    let block = theme::panel_block("rain field");
    let inner = block.inner(area);
    f.render_widget(block, area);

    let max = grid.precip.max();
    let wet = grid.precip.values.iter().filter(|v| **v > 0.05).count();
    let total = grid.precip.values.len().max(1);
    let wettest = grid.prob.values.iter().copied().fold(0.0, f64::max);
    let lines = vec![
        Line::from(Span::styled(
            "heaviest cell",
            Style::default().fg(theme::faint()),
        )),
        Line::from(Span::styled(
            app.units.fmt_precip(max),
            Style::default()
                .fg(theme::precip_color(max))
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(
            format!("{:.0}% of area wet", 100.0 * wet as f64 / total as f64),
            Style::default().fg(theme::text()),
        )),
        Line::from(Span::styled(
            format!("peak probability {wettest:.0}%"),
            Style::default().fg(theme::prob_color(wettest)),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "intensity",
            Style::default().fg(theme::faint()),
        )),
        theme::precip_legend(inner.width.saturating_sub(2) as usize),
        Line::from(Span::styled(
            "dry      1       5      18+ mm",
            Style::default().fg(theme::faint()),
        )),
        Line::from(""),
        Line::from(Span::styled(
            "sum of hourly precipitation",
            Style::default().fg(theme::dim()),
        )),
        Line::from(Span::styled(
            "over the 6 h window, gridded",
            Style::default().fg(theme::dim()),
        )),
    ];
    f.render_widget(Paragraph::new(Text::from(lines)), inner);
}

fn nowcast(f: &mut Frame, area: Rect, app: &App) {
    let Some(fc) = &app.forecast else { return };
    let block = theme::panel_block("nowcast · 15 min resolution");
    let inner = block.inner(area);
    f.render_widget(block, area);
    if inner.height < 2 || inner.width < 8 {
        return;
    }

    let now = app.local_now();
    let slots: Vec<&crate::model::Minute> = fc
        .minutely
        .iter()
        .filter(|m| {
            m.time >= now - chrono::Duration::minutes(15)
                && m.time <= now + chrono::Duration::hours(2)
        })
        .collect();

    if slots.is_empty() {
        f.render_widget(
            Paragraph::new(Span::styled(
                "no minutely nowcast for this place — rely on the hourly view",
                Style::default().fg(theme::faint()),
            )),
            inner,
        );
        return;
    }

    let rows = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(1),
    ])
    .split(inner);

    let width = inner.width as usize;
    let show = slots.len().min(width);
    let probs: Vec<f64> = slots[..show].iter().map(|m| m.prob).collect();
    let mm: Vec<f64> = slots[..show].iter().map(|m| m.precip).collect();

    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("now", Style::default().fg(theme::faint())),
            Span::styled("  ▸  2 h", Style::default().fg(theme::faint())),
            Span::raw(" "),
            Span::styled(
                format!("{} slots", show),
                Style::default().fg(theme::faint()),
            ),
        ])),
        rows[0],
    );
    f.render_widget(
        Paragraph::new(Line::from(widgets::bars(&probs, 100.0, theme::prob_color))),
        rows[1],
    );
    let peak = probs.iter().cloned().fold(0.0, f64::max);
    let total: f64 = mm.iter().sum();
    f.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("peak ", Style::default().fg(theme::faint())),
            Span::styled(
                format!("{peak:.0}%"),
                Style::default().fg(theme::prob_color(peak)),
            ),
            Span::styled("   expected ", Style::default().fg(theme::faint())),
            Span::styled(
                app.units.fmt_precip(total),
                Style::default().fg(theme::accent()),
            ),
            Span::styled("   bars = probability", Style::default().fg(theme::faint())),
        ])),
        rows[2],
    );
}
