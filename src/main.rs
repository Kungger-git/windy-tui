//! windy-tui — a minimal, beautiful terminal weather app inspired by windy.com.

mod api;
mod app;
mod cache;
mod cli;
mod config;
mod model;
mod net;
mod theme;
mod ui;
mod wind;

use std::time::Duration;

use anyhow::{Context, Result};
use clap::Parser;
use ratatui::crossterm::event::{self, KeyEventKind};
use tokio::sync::mpsc;

use crate::api::Api;
use crate::app::{App, Event};
use crate::cli::Cli;

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    if cli.json {
        headless(&cli).await
    } else {
        run_tui(cli).await
    }
}

async fn run_tui(cli: Cli) -> Result<()> {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut app = App::new(&cli, Api::new(), tx.clone());

    // Keys are read on a dedicated thread so a blocked poll can never stall
    // animation, and so `tokio::select!` stays responsive to network events.
    std::thread::spawn(move || {
        loop {
            match event::poll(Duration::from_millis(80)) {
                Ok(true) => {
                    let Ok(ev) = event::read() else { break };
                    if let event::Event::Key(key) = ev {
                        if key.kind != KeyEventKind::Release && tx.send(Event::Key(key)).is_err() {
                            break;
                        }
                    }
                }
                Ok(false) => {}
                Err(_) => break,
            }
        }
    });

    let mut terminal = ratatui::init();
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        ratatui::restore();
        hook(info);
    }));

    let mut ticker = tokio::time::interval(Duration::from_millis(100));
    ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    let result = loop {
        if let Err(e) = terminal.draw(|f| ui::render(f, &app)) {
            break Err(e.into());
        }
        tokio::select! {
            maybe = rx.recv() => {
                if let Some(ev) = maybe {
                    app.handle(ev);
                }
            }
            _ = ticker.tick() => app.handle(Event::Tick),
        }
        if app.quit {
            break Ok(());
        }
    };

    ratatui::restore();
    result
}

async fn resolve_point(cli: &Cli, api: &Api) -> Result<model::GeoPoint> {
    if let (Some(lat), Some(lon)) = (cli.lat, cli.lon) {
        let base = api::geocode::fallback_point(lat, lon);
        return Ok(api.reverse(lat, lon).await.unwrap_or(base));
    }
    if let Some(city) = &cli.city {
        let results = api.search(city).await.context("geocoding failed")?;
        return results
            .into_iter()
            .next()
            .with_context(|| format!("no match for {city:?}"));
    }
    api.locate_by_ip()
        .await
        .context("could not determine location; pass --lat/--lon")
}

async fn headless(cli: &Cli) -> Result<()> {
    let api = Api::new();
    let cache = cache::Cache::new();

    // Offline snapshots are served straight from cache when possible.
    let cached_point = config::Config::load().last;
    if cli.offline {
        let point = cached_point.context("no cached location; run once without --offline")?;
        let key = point.key();
        let forecast: model::Forecast = cache
            .read(&format!("forecast_{key}"))
            .map(|(f, _)| f)
            .context("no cached forecast for the last location")?;
        let snapshot = snapshot(&point, &forecast, None);
        println!("{}", serde_json::to_string_pretty(&snapshot)?);
        return Ok(());
    }

    let point = resolve_point(cli, &api).await?;
    let forecast = api
        .forecast(&point)
        .await
        .context("forecast request failed")?;
    let air = api.air_quality(point.lat, point.lon).await.ok();
    let snapshot = snapshot(&point, &forecast, air.as_ref());
    println!("{}", serde_json::to_string_pretty(&snapshot)?);
    Ok(())
}

fn snapshot(
    point: &model::GeoPoint,
    fc: &model::Forecast,
    air: Option<&model::AirQuality>,
) -> serde_json::Value {
    let now = chrono::Utc::now().naive_utc() + chrono::Duration::seconds(fc.utc_offset_seconds);
    let upcoming: Vec<serde_json::Value> = fc
        .hours
        .iter()
        .filter(|h| h.time >= now)
        .take(24)
        .map(|h| {
            serde_json::json!({
                "time": h.time.to_string(),
                "temp_c": h.temp,
                "feels_c": h.feels,
                "weather_code": h.code,
                "precip_prob": h.precip_prob,
                "precip_mm": h.precip,
                "wind_kmh": h.wind,
                "wind_dir": h.dir,
                "humidity": h.humidity,
            })
        })
        .collect();

    serde_json::json!({
        "location": {
            "name": point.name,
            "country": point.country,
            "lat": point.lat,
            "lon": point.lon,
            "timezone": fc.timezone,
        },
        "current": {
            "time": fc.current.time.map(|t| t.to_string()),
            "temp_c": fc.current.temp,
            "feels_c": fc.current.feels,
            "weather_code": fc.current.code,
            "condition": model::weather(fc.current.code).label,
            "humidity": fc.current.humidity,
            "wind_kmh": fc.current.wind,
            "wind_dir": fc.current.dir,
            "gust_kmh": fc.current.gust,
            "pressure_hpa": fc.current.pressure,
            "cloud_cover": fc.current.cloud,
            "visibility_m": fc.current.visibility,
        },
        "hourly": upcoming,
        "daily": fc.days.iter().filter(|d| d.date >= now.date()).take(7).map(|d| serde_json::json!({
            "date": d.date.to_string(),
            "weather_code": d.code,
            "hi_c": d.hi,
            "lo_c": d.lo,
            "precip_mm": d.precip,
            "precip_prob": d.prob,
            "wind_max_kmh": d.wind_max,
            "uv_max": d.uv,
            "sunrise": d.sunrise.map(|t| t.to_string()),
            "sunset": d.sunset.map(|t| t.to_string()),
        })).collect::<Vec<_>>(),
        "air_quality": air.map(|a| serde_json::json!({
            "european_aqi": a.european_aqi,
            "us_aqi": a.us_aqi,
            "pm2_5": a.pm2_5,
            "pm10": a.pm10,
            "ozone": a.o3,
            "nitrogen_dioxide": a.no2,
        })),
        "moon": {
            "phase": model::moon_phase(now.date()).phase,
            "illumination": model::moon_phase(now.date()).illumination,
        },
        "source": "open-meteo",
        "units": "metric",
    })
}
