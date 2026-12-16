//! The "Now" view: one hero card, six metric cards, two strips.

use ratatui::Frame;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Paragraph, Sparkline};

use crate::app::App;
use crate::model::{Forecast, weather};
use crate::theme;
use crate::ui::widgets;

fn icon_color(code: u8) -> ratatui::style::Color {
    match code {
        0 | 1 => theme::amber(),
        2 | 3 => theme::dim(),
        45 | 48 => theme::faint(),
        71..=77 | 85 | 86 => theme::text(),
        95..=99 => theme::magenta(),
        _ => theme::accent(),
    }
}

fn uv_band(uv: f64) -> &'static str {
    match uv {
        u if u < 3.0 => "low",
        u if u < 6.0 => "moderate",
        u if u < 8.0 => "high",
        u if u < 11.0 => "very high",
        _ => "extreme",
    }
}

pub fn render(f: &mut Frame, area: Rect, app: &App) {
    let Some(fc) = &app.forecast else {
        super::placeholder(f, area, app, "current conditions");
        return;
    };
    let rows = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(10),
        Constraint::Length(8),
    ])
    .split(area);

    banner(f, rows[0], app);
    let cols =
        Layout::horizontal([Constraint::Percentage(40), Constraint::Percentage(60)]).split(rows[1]);
    hero(f, cols[0], app, fc);
    metrics(f, cols[1], app, fc);
    strip(f, rows[2], app, fc);
}

fn banner(f: &mut Frame, area: Rect, app: &App) {
    let Some(alert) = app.alerts.first() else {
        return;
    };
    let text = Line::from(vec![
        Span::styled(" ! ", Style::default().fg(theme::bg()).bg(theme::amber())),
        Span::styled(
            format!(" {} · {}", alert.event, alert.severity),
            Style::default()
                .fg(theme::amber())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            alert
                .headline
                .as_ref()
                .map(|h| format!("  {h}"))
                .unwrap_or_default(),
            Style::default().fg(theme::dim()),
        ),
    ]);
    f.render_widget(Paragraph::new(text), area);
}

fn hero(f: &mut Frame, area: Rect, app: &App, fc: &Forecast) {
    let block = theme::panel_block("now");
    let inner = block.inner(area);
    f.render_widget(block, area);
    if inner.height < 8 {
        return;
    }

    let cur = &fc.current;
    let w = weather(cur.code);
    let temp = app.units.temp(cur.temp);
    let temp_text = format!("{temp:.0}°");
    let digits = widgets::big_text(&temp_text, theme::temp_color(cur.temp));

    let rows = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(digits.len() as u16),
        Constraint::Min(0),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .split(inner);

    let condition = Line::from(vec![
        Span::styled(
            format!("{}  ", w.icon),
            Style::default().fg(icon_color(cur.code)),
        ),
        Span::styled(
            w.label.to_string(),
            Style::default()
                .fg(theme::text())
                .add_modifier(Modifier::BOLD),
        ),
    ]);
    f.render_widget(Paragraph::new(condition), rows[0]);

    let now = app.local_now();
    let clock = Line::from(Span::styled(
        format!(
            "{} {:02}:{:02} local",
            ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
                [chrono::Datelike::weekday(&now).num_days_from_monday() as usize],
            chrono::Timelike::hour(&now),
            chrono::Timelike::minute(&now)
        ),
        Style::default().fg(theme::faint()),
    ));
    f.render_widget(Paragraph::new(clock), rows[1]);
    f.render_widget(Paragraph::new(Text::from(digits)), rows[2]);

    let details = Line::from(vec![
        Span::styled("feels ", Style::default().fg(theme::faint())),
        Span::styled(
            app.units.fmt_temp(cur.feels),
            Style::default().fg(theme::text()),
        ),
        Span::styled("   high ", Style::default().fg(theme::faint())),
        Span::styled(
            fc.today()
                .map(|d| app.units.fmt_temp(d.hi))
                .unwrap_or_else(|| "—".into()),
            Style::default().fg(theme::temp_color(fc.today().map(|d| d.hi).unwrap_or(0.0))),
        ),
        Span::styled("  low ", Style::default().fg(theme::faint())),
        Span::styled(
            fc.today()
                .map(|d| app.units.fmt_temp(d.lo))
                .unwrap_or_else(|| "—".into()),
            Style::default().fg(theme::temp_color(fc.today().map(|d| d.lo).unwrap_or(0.0))),
        ),
    ]);
    f.render_widget(Paragraph::new(details), rows[4]);

    let wind = Line::from(vec![
        Span::styled(
            format!(
                "{} {}",
                crate::model::wind_arrow(cur.dir),
                crate::model::cardinal(cur.dir)
            ),
            Style::default()
                .fg(theme::teal())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("  {}", app.units.fmt_wind(cur.wind)),
            Style::default().fg(theme::dim()),
        ),
        Span::styled(
            format!("  gusts {}", app.units.fmt_wind(cur.gust)),
            Style::default().fg(theme::faint()),
        ),
    ]);
    f.render_widget(Paragraph::new(wind), rows[5]);
}

fn card(
    f: &mut Frame,
    area: Rect,
    label: &str,
    value: String,
    color: ratatui::style::Color,
    sub: String,
) {
    let block = theme::panel_block(label);
    let inner = block.inner(area);
    f.render_widget(block, area);
    let lines = vec![
        Line::from(Span::styled(
            value,
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(sub, Style::default().fg(theme::faint()))),
    ];
    let v = Layout::vertical([
        Constraint::Fill(1),
        Constraint::Length(2),
        Constraint::Fill(1),
    ])
    .split(inner);
    f.render_widget(Paragraph::new(Text::from(lines)), v[1]);
}

fn metrics(f: &mut Frame, area: Rect, app: &App, fc: &Forecast) {
    let cur = &fc.current;
    let rows = Layout::vertical([
        Constraint::Percentage(33),
        Constraint::Percentage(34),
        Constraint::Percentage(33),
    ])
    .split(area);

    let uv = fc
        .hours
        .iter()
        .find(|h| h.time >= app.local_now())
        .map(|h| h.uv)
        .unwrap_or(0.0);
    let dew = fc
        .hours
        .iter()
        .find(|h| h.time >= app.local_now())
        .map(|h| h.dew)
        .unwrap_or_else(|| cur.temp - (100.0 - cur.humidity) / 5.0);
    let vis = cur.visibility;

    let cells: [(Rect, &str, String, ratatui::style::Color, String); 6] = [
        (
            Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)])
                .split(rows[0])[0],
            "wind",
            app.units.fmt_wind(cur.wind),
            theme::wind_color(cur.wind),
            format!(
                "{} {} · gusts {}",
                crate::model::wind_arrow(cur.dir),
                crate::model::cardinal(cur.dir),
                app.units.wind(cur.gust).round()
            ),
        ),
        (
            Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)])
                .split(rows[0])[1],
            "humidity",
            format!("{:.0}%", cur.humidity),
            theme::humidity_color(cur.humidity),
            format!("dew {}", app.units.fmt_temp(dew)),
        ),
        (
            Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)])
                .split(rows[1])[0],
            "pressure",
            app.units.fmt_pressure(cur.pressure),
            theme::text(),
            "sea level".into(),
        ),
        (
            Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)])
                .split(rows[1])[1],
            "uv index",
            format!("{uv:.1}"),
            theme::uv_color(uv),
            uv_band(uv).into(),
        ),
        (
            Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)])
                .split(rows[2])[0],
            "cloud",
            format!("{:.0}%", cur.cloud),
            theme::dim(),
            weather(cur.code).label.to_lowercase(),
        ),
        (
            Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)])
                .split(rows[2])[1],
            "visibility",
            app.units.fmt_visibility(vis),
            theme::teal(),
            "horizontal".into(),
        ),
    ];
    for (rect, label, value, color, sub) in cells {
        card(f, rect, label, value, color, sub);
    }
}

fn strip(f: &mut Frame, area: Rect, app: &App, fc: &Forecast) {
    let cols =
        Layout::horizontal([Constraint::Percentage(58), Constraint::Percentage(42)]).split(area);
    temp_strip(f, cols[0], app, fc);
    rain_strip(f, cols[1], app, fc);
}

fn temp_strip(f: &mut Frame, area: Rect, app: &App, fc: &Forecast) {
    let block = theme::panel_block("temperature · next 24 h");
    let inner = block.inner(area);
    f.render_widget(block, area);
    if inner.height < 3 {
        return;
    }

    let hours: Vec<&crate::model::Hour> = fc
        .hours
        .iter()
        .filter(|h| h.time >= app.local_now())
        .take(24)
        .collect();
    if hours.is_empty() {
        return;
    }
    let temps: Vec<f64> = hours
        .iter()
        .map(|h| h.temp)
        .filter(|t| t.is_finite())
        .collect();
    if temps.is_empty() {
        return;
    }
    let lo = temps.iter().cloned().fold(f64::INFINITY, f64::min);
    let hi = temps.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
    let span = (hi - lo).max(1.0);
    let data: Vec<u64> = temps
        .iter()
        .map(|t| (((t - lo) / span) * 48.0).round() as u64 + 1)
        .collect();

    let rows = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(1),
    ])
    .split(inner);

    let labels = Line::from(vec![
        Span::styled("now", Style::default().fg(theme::faint())),
        Span::styled("     +6h", Style::default().fg(theme::faint())),
        Span::styled("     +12h", Style::default().fg(theme::faint())),
        Span::styled("     +18h", Style::default().fg(theme::faint())),
    ]);
    f.render_widget(Paragraph::new(labels), rows[0]);

    let spark = Sparkline::default()
        .data(&data)
        .max(49)
        .style(Style::default().fg(theme::accent()));
    f.render_widget(spark, rows[1]);

    let footer = Line::from(vec![
        Span::styled("lo ", Style::default().fg(theme::faint())),
        Span::styled(
            app.units.fmt_temp(lo),
            Style::default().fg(theme::temp_color(lo)),
        ),
        Span::styled("   hi ", Style::default().fg(theme::faint())),
        Span::styled(
            app.units.fmt_temp(hi),
            Style::default().fg(theme::temp_color(hi)),
        ),
    ]);
    f.render_widget(Paragraph::new(footer), rows[2]);
}

fn rain_strip(f: &mut Frame, area: Rect, app: &App, fc: &Forecast) {
    let block = theme::panel_block("rain · next 2 h");
    let inner = block.inner(area);
    f.render_widget(block, area);
    if inner.height < 3 || inner.width < 8 {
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
    let rows = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(1),
        Constraint::Length(1),
    ])
    .split(inner);

    let sub = Line::from(Span::styled(
        format!("{} slots · 15 min", slots.len()),
        Style::default().fg(theme::faint()),
    ));
    f.render_widget(Paragraph::new(sub), rows[0]);

    if slots.is_empty() {
        f.render_widget(
            Paragraph::new(Span::styled(
                "no nowcast for this place",
                Style::default().fg(theme::faint()),
            )),
            rows[1],
        );
        return;
    }

    let max_slots = inner.width as usize;
    let slice: Vec<&crate::model::Minute> = if slots.len() > max_slots {
        slots[..max_slots].to_vec()
    } else {
        slots.clone()
    };
    let probs: Vec<f64> = slice.iter().map(|m| m.prob).collect();
    let spans = widgets::bars(&probs, 100.0, theme::prob_color);
    f.render_widget(Paragraph::new(Line::from(spans)), rows[1]);

    let max_prob = probs.iter().cloned().fold(0.0, f64::max);
    let total: f64 = slice.iter().map(|m| m.precip).sum();
    let text = Line::from(vec![
        Span::styled("max ", Style::default().fg(theme::faint())),
        Span::styled(
            format!("{max_prob:.0}%"),
            Style::default().fg(theme::prob_color(max_prob)),
        ),
        Span::styled("   total ", Style::default().fg(theme::faint())),
        Span::styled(
            app.units.fmt_precip(total),
            Style::default().fg(theme::accent()),
        ),
    ]);
    f.render_widget(Paragraph::new(text), rows[2]);
}
