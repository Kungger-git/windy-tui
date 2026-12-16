//! Animated wind map: braille particles advected through the sampled field.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::symbols::Marker;
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::Paragraph;
use ratatui::widgets::canvas::{Canvas, Line as CLine, Points};

use crate::app::App;
use crate::theme;
use crate::wind::WindField;

const BUCKETS: usize = 7;

fn bucket(speed: f64, max: f64) -> usize {
    (((speed / max) * BUCKETS as f64) as usize).min(BUCKETS - 1)
}

pub fn render(f: &mut Frame, area: Rect, app: &App) {
    let Some(grid) = &app.grid else {
        super::placeholder(f, area, app, "the wind field");
        return;
    };
    let cols = Layout::horizontal([Constraint::Min(24), Constraint::Length(30)]).split(area);
    map(f, cols[0], app, &grid.wind);
    side(f, cols[1], app, &grid.wind);
}

fn map(f: &mut Frame, area: Rect, app: &App, field: &WindField) {
    let mean = field.mean_speed();
    let title = format!("wind · {:.0} km/h mean · 10 fps", mean);
    let block = theme::panel_block(&title);
    let mut heads: Vec<Vec<(f64, f64)>> = vec![Vec::new(); BUCKETS];
    let mut tails: Vec<Vec<(f64, f64)>> = vec![Vec::new(); BUCKETS];
    let max = field.max_speed();
    for p in &app.particles.items {
        let b = bucket(p.speed, max);
        heads[b].push((p.x, 1.0 - p.y));
        if let Some((px, py)) = p.prev {
            tails[b].push((px, 1.0 - py));
        }
    }

    let canvas = Canvas::default()
        .block(block)
        .marker(Marker::Braille)
        .x_bounds([0.0, 1.0])
        .y_bounds([0.0, 1.0])
        .paint(move |ctx| {
            // Crosshair on the user's location (always the field centre).
            ctx.draw(&CLine {
                x1: 0.5,
                y1: 0.47,
                x2: 0.5,
                y2: 0.53,
                color: theme::faint(),
            });
            ctx.draw(&CLine {
                x1: 0.47,
                y1: 0.5,
                x2: 0.53,
                y2: 0.5,
                color: theme::faint(),
            });

            for (b, pts) in tails.iter().enumerate() {
                if pts.is_empty() {
                    continue;
                }
                let speed = max * (b as f64 / BUCKETS as f64);
                let (r, g, bl) = theme::wind_rgb(speed);
                let dim = theme::rgb((r / 3, g / 3, bl / 3));
                ctx.draw(&Points {
                    coords: pts,
                    color: dim,
                });
            }
            for (b, pts) in heads.iter().enumerate() {
                if pts.is_empty() {
                    continue;
                }
                let speed = max * ((b as f64 + 0.5) / BUCKETS as f64);
                ctx.draw(&Points {
                    coords: pts,
                    color: theme::wind_color(speed),
                });
            }
        });
    f.render_widget(canvas, area);
}

fn side(f: &mut Frame, area: Rect, app: &App, field: &WindField) {
    let block = theme::panel_block("field");
    let inner = block.inner(area);
    f.render_widget(block, area);

    let mut u = 0.0;
    let mut v = 0.0;
    for (a, b) in field.u.iter().zip(field.v.iter()) {
        u += a;
        v += b;
    }
    let n = field.u.len().max(1) as f64;
    let (mu, mv) = (u / n, v / n);
    // Direction from the vector mean (only meaningful when winds agree);
    // speed from the scalar mean, which never cancels out.
    let agreement = (mu * mu + mv * mv).sqrt();
    let mean_dir = (-mu).atan2(-mv).to_degrees().rem_euclid(360.0);
    let mean_speed = field.mean_speed();
    let max = field.max_speed();
    let (lat0, lat1, lon0, lon1) = field.bounds();

    let mut lines = vec![
        Line::from(Span::styled(
            "prevailing",
            Style::default().fg(theme::faint()),
        )),
        Line::from(if agreement < 1.0 {
            vec![
                Span::styled("variable", Style::default().fg(theme::dim())),
                Span::styled(
                    format!("   avg {:.0} km/h", mean_speed),
                    Style::default().fg(theme::text()),
                ),
            ]
        } else {
            vec![
                Span::styled(
                    format!(
                        "{} {}",
                        crate::model::wind_arrow(mean_dir),
                        crate::model::cardinal(mean_dir)
                    ),
                    Style::default()
                        .fg(theme::teal())
                        .add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("   avg {:.0} km/h", mean_speed),
                    Style::default().fg(theme::text()),
                ),
            ]
        }),
        Line::from(""),
        Line::from(Span::styled("peak", Style::default().fg(theme::faint()))),
        Line::from(Span::styled(
            format!("{:.0} km/h", max),
            Style::default()
                .fg(theme::wind_color(max))
                .add_modifier(Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled(
            format!("{}×{} grid · 0.12°", field.nx, field.ny),
            Style::default().fg(theme::dim()),
        )),
        Line::from(Span::styled(
            format!("{lat0:5.1}–{lat1:4.1}°N  {lon0:5.1}–{lon1:4.1}°E"),
            Style::default().fg(theme::dim()),
        )),
        Line::from(""),
        Line::from(Span::styled("speed", Style::default().fg(theme::faint()))),
        theme::wind_legend(inner.width.saturating_sub(2) as usize),
        Line::from(Span::styled(
            "0            40          120+",
            Style::default().fg(theme::faint()),
        )),
        Line::from(""),
        Line::from(Span::styled(
            app.units.fmt_wind(mean_speed),
            Style::default().fg(theme::dim()),
        )),
        Line::from(Span::styled(
            "particles lag the model, not the weather",
            Style::default().fg(theme::faint()),
        )),
    ];
    if app.grid.is_none() {
        lines.push(Line::from(Span::styled(
            "loading grid…",
            Style::default().fg(theme::amber()),
        )));
    }
    f.render_widget(Paragraph::new(Text::from(lines)), inner);
}
