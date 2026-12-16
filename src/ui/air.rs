//! Air quality, pollutants, pollen, sun arc and the marine annex.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::symbols::Marker;
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::Paragraph;
use ratatui::widgets::canvas::{Canvas, Line as CLine, Points};

use crate::app::App;
use crate::model::{AirQuality, moon_phase};
use crate::theme;

pub fn render(f: &mut Frame, area: Rect, app: &App) {
    let Some(air) = &app.air else {
        super::placeholder(f, area, app, "air quality");
        return;
    };
    let rows = Layout::vertical([Constraint::Min(8), Constraint::Length(10)]).split(area);
    let cols =
        Layout::horizontal([Constraint::Percentage(42), Constraint::Percentage(58)]).split(rows[0]);
    gauge(f, cols[0], app, air);
    pollutants(f, cols[1], air);
    let bottom =
        Layout::horizontal([Constraint::Percentage(52), Constraint::Percentage(48)]).split(rows[1]);
    sun(f, bottom[0], app);
    extras(f, bottom[1], app, air);
}

fn gauge(f: &mut Frame, area: Rect, app: &App, air: &AirQuality) {
    let block = theme::panel_block("air quality · european aqi");
    let inner = block.inner(area);
    f.render_widget(block, area);
    if inner.height < 3 {
        return;
    }

    let aqi = air.european_aqi.or(air.us_aqi).unwrap_or(0.0);
    let (band, advice) = air.aqi_band();
    let color = theme::aqi_color(aqi);

    let mut lines: Vec<Line> = Vec::new();
    if inner.height >= 9 {
        lines.extend(crate::ui::widgets::big_text(&format!("{aqi:.0}"), color));
        lines.push(Line::from(""));
    } else {
        lines.push(Line::from(Span::styled(
            format!("{aqi:.0}"),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        )));
    }
    lines.push(Line::from(vec![
        Span::styled(
            band,
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ),
        Span::styled(format!("  {advice}"), Style::default().fg(theme::dim())),
    ]));
    lines.push(Line::from(""));
    lines.push(band_bar(inner.width.saturating_sub(2) as usize, aqi));
    lines.push(Line::from(Span::styled(
        "0        20        40        60        80       100+",
        Style::default().fg(theme::faint()),
    )));
    if let Some(us) = air.us_aqi {
        lines.push(Line::from(Span::styled(
            format!("us aqi {us:.0}"),
            Style::default().fg(theme::faint()),
        )));
    }
    let _ = app;
    f.render_widget(Paragraph::new(Text::from(lines)), inner);
}

fn band_bar(width: usize, aqi: f64) -> Line<'static> {
    let width = width.max(4);
    let mut spans = Vec::with_capacity(width);
    let marker = (((aqi / 100.0).clamp(0.0, 1.0)) * (width - 1) as f64).round() as usize;
    for i in 0..width {
        let v = (i as f64 / (width - 1) as f64) * 100.0;
        let bg = theme::aqi_color(v);
        if i == marker {
            spans.push(Span::styled(
                "▲",
                Style::default()
                    .fg(theme::bg())
                    .bg(bg)
                    .add_modifier(Modifier::BOLD),
            ));
        } else {
            spans.push(Span::styled(" ", Style::default().bg(bg)));
        }
    }
    Line::from(spans)
}

fn pollutants(f: &mut Frame, area: Rect, air: &AirQuality) {
    let block = theme::panel_block("pollutants · µg/m³");
    let inner = block.inner(area);
    f.render_widget(block, area);

    let rows: [(&str, Option<f64>, f64); 6] = [
        ("PM2.5", air.pm2_5, 50.0),
        ("PM10", air.pm10, 100.0),
        ("O₃", air.o3, 160.0),
        ("NO₂", air.no2, 100.0),
        ("SO₂", air.so2, 50.0),
        ("CO", air.co, 2000.0),
    ];
    let meter_w = (inner.width as usize).saturating_sub(22).clamp(6, 22);
    let mut lines = Vec::new();
    for (name, value, scale) in rows {
        let (txt, pct, color) = match value {
            Some(v) => (
                format!("{v:.1}"),
                (v / scale) * 100.0,
                theme::aqi_color((v / scale) * 100.0),
            ),
            None => ("—".into(), 0.0, theme::faint()),
        };
        let mut spans = vec![Span::styled(
            format!("{name:<6}"),
            Style::default().fg(theme::dim()),
        )];
        spans.extend(crate::ui::widgets::meter_spans(pct, meter_w, color));
        spans.push(Span::styled(
            format!("  {txt:>7}"),
            Style::default().fg(if value.is_some() {
                theme::text()
            } else {
                theme::faint()
            }),
        ));
        lines.push(Line::from(spans));
    }

    if !air.pollen.is_empty() {
        lines.push(Line::from(""));
        let pollen = air
            .pollen
            .iter()
            .map(|(k, v)| format!("{k} {v:.0}"))
            .collect::<Vec<_>>()
            .join("   ");
        lines.push(Line::from(Span::styled(
            format!("pollen  {pollen} grains/m³"),
            Style::default().fg(theme::faint()),
        )));
    } else {
        lines.push(Line::from(Span::styled(
            "pollen  not covered for this region",
            Style::default().fg(theme::faint()),
        )));
    }
    f.render_widget(Paragraph::new(Text::from(lines)), inner);
}

fn sun(f: &mut Frame, area: Rect, app: &App) {
    let block = theme::panel_block("sun & moon");
    let inner = block.inner(area);
    f.render_widget(block, area);
    if inner.height < 3 {
        return;
    }
    let rows = Layout::vertical([Constraint::Length(4), Constraint::Min(1)]).split(inner);

    let (rise, set) = app
        .forecast
        .as_ref()
        .and_then(|fc| fc.today())
        .map(|d| (d.sunrise, d.sunset))
        .unwrap_or((None, None));
    let now = app.local_now();
    let (frac, daylight) = match (rise, set) {
        (Some(r), Some(s)) => {
            let total = (s - r).num_minutes().max(1) as f64;
            let f = (now - r).num_minutes() as f64 / total;
            let daylight = format!(
                "{}h {:02}m",
                (s - r).num_hours(),
                (s - r).num_minutes() % 60
            );
            (f, daylight)
        }
        _ => (0.0, "—".into()),
    };

    let canvas = Canvas::default()
        .marker(Marker::Braille)
        .x_bounds([0.0, 1.0])
        .y_bounds([0.0, 1.0])
        .paint(move |ctx| {
            ctx.draw(&CLine {
                x1: 0.0,
                y1: 0.02,
                x2: 1.0,
                y2: 0.02,
                color: theme::rgb((28, 56, 78)),
            });
            let arc: Vec<(f64, f64)> = (0..=48)
                .map(|i| {
                    let x = i as f64 / 48.0;
                    (x, 0.06 + 0.85 * (std::f64::consts::PI * x).sin())
                })
                .collect();
            ctx.draw(&Points {
                coords: &arc,
                color: theme::rgb((40, 74, 98)),
            });
            if frac.is_finite() && (0.0..=1.0).contains(&frac) {
                let x = frac;
                let y = 0.06 + 0.85 * (std::f64::consts::PI * x).sin();
                ctx.draw(&Points {
                    coords: &[(x, y)],
                    color: theme::amber(),
                });
            }
        });
    f.render_widget(canvas, rows[0]);

    let moon = moon_phase(now.date());
    let lines = vec![
        Line::from(vec![
            Span::styled("rise ", Style::default().fg(theme::faint())),
            Span::styled(
                rise.map(crate::ui::widgets::fmt_time)
                    .unwrap_or_else(|| "—".into()),
                Style::default().fg(theme::amber()),
            ),
            Span::styled("  set ", Style::default().fg(theme::faint())),
            Span::styled(
                set.map(crate::ui::widgets::fmt_time)
                    .unwrap_or_else(|| "—".into()),
                Style::default().fg(theme::orange()),
            ),
            Span::styled("  daylight ", Style::default().fg(theme::faint())),
            Span::styled(daylight, Style::default().fg(theme::text())),
        ]),
        Line::from(vec![
            Span::styled(
                format!("{} ", moon.glyph),
                Style::default().fg(theme::text()),
            ),
            Span::styled(moon.name, Style::default().fg(theme::dim())),
            Span::styled(
                format!("  {:.0}% lit", moon.illumination),
                Style::default().fg(theme::faint()),
            ),
            Span::styled(
                format!("  phase {:.2}", moon.phase),
                Style::default().fg(theme::faint()),
            ),
        ]),
    ];
    f.render_widget(Paragraph::new(Text::from(lines)), rows[1]);
}

fn extras(f: &mut Frame, area: Rect, app: &App, _air: &AirQuality) {
    let block = theme::panel_block("details");
    let inner = block.inner(area);
    f.render_widget(block, area);

    let mut lines: Vec<Line> = Vec::new();
    if let Some(fc) = &app.forecast {
        let cur = &fc.current;
        let uv = fc.today().map(|d| d.uv).unwrap_or(0.0);
        lines.push(Line::from(vec![
            Span::styled("uv max ", Style::default().fg(theme::faint())),
            Span::styled(format!("{uv:.1}"), Style::default().fg(theme::uv_color(uv))),
            Span::styled("   pressure ", Style::default().fg(theme::faint())),
            Span::styled(
                app.units.fmt_pressure(cur.pressure),
                Style::default().fg(theme::text()),
            ),
        ]));
        lines.push(Line::from(vec![
            Span::styled("visibility ", Style::default().fg(theme::faint())),
            Span::styled(
                app.units.fmt_visibility(cur.visibility),
                Style::default().fg(theme::teal()),
            ),
            Span::styled("   cloud ", Style::default().fg(theme::faint())),
            Span::styled(
                format!("{:.0}%", cur.cloud),
                Style::default().fg(theme::dim()),
            ),
        ]));
    }
    match &app.marine {
        Some(m) if !m.is_empty() => {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                "marine",
                Style::default().fg(theme::faint()),
            )));
            let mut spans = Vec::new();
            if let Some(h) = m.wave_height {
                spans.push(Span::styled(
                    format!("waves {h:.1} m"),
                    Style::default().fg(theme::accent()),
                ));
            }
            if let Some(p) = m.wave_period {
                spans.push(Span::styled(
                    format!("  {p:.0}s"),
                    Style::default().fg(theme::dim()),
                ));
            }
            if let Some(d) = m.wave_dir {
                spans.push(Span::styled(
                    format!("  {}", crate::model::cardinal(d)),
                    Style::default().fg(theme::faint()),
                ));
            }
            if let Some(t) = m.sst {
                spans.push(Span::styled(
                    format!("  sea {}", app.units.fmt_temp(t)),
                    Style::default().fg(theme::dim()),
                ));
            }
            lines.push(Line::from(spans));
        }
        _ => {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                "marine  no sea within model range",
                Style::default().fg(theme::faint()),
            )));
        }
    }
    f.render_widget(Paragraph::new(Text::from(lines)), inner);
}
