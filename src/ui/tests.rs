//! Render tests: every view must draw without panicking at normal and cramped
//! sizes, and the empty states must degrade into a readable card.

use ratatui::Terminal;
use ratatui::backend::TestBackend;

use crate::api::forecast::GridBundle;
use crate::app::{App, View};
use crate::cli::Cli;
use crate::config::Config;
use crate::model::*;
use crate::wind::WindField;

fn fixture_forecast() -> Forecast {
    let now = chrono::Utc::now().naive_utc();
    let hours = (0..72)
        .map(|i| {
            let t = now - chrono::Duration::hours(24) + chrono::Duration::hours(i);
            Hour {
                time: t,
                temp: 24.0 + (i as f64 * 0.31).sin() * 6.0,
                feels: 25.0,
                code: if i % 11 == 0 {
                    61
                } else if i % 7 == 0 {
                    3
                } else {
                    1
                },
                precip_prob: ((i * 7) % 60) as f64,
                precip: if i % 5 == 0 { 0.8 } else { 0.0 },
                wind: 8.0 + (i as f64 * 0.2).cos() * 4.0,
                dir: (i * 23 % 360) as f64,
                gust: 22.0,
                uv: ((i * 3) % 12) as f64,
                humidity: 65.0,
                dew: 18.0,
                cloud: 40.0,
            }
        })
        .collect::<Vec<_>>();
    let days = (0..8)
        .map(|i| {
            let date = (now + chrono::Duration::days(i)).date();
            Day {
                date,
                code: 2,
                hi: 31.0 - i as f64 * 0.4,
                lo: 24.0 - i as f64 * 0.2,
                sunrise: Some(date.and_hms_opt(6, 12, 0).unwrap()),
                sunset: Some(date.and_hms_opt(17, 31, 0).unwrap()),
                precip: 2.4,
                prob: 55.0,
                uv: 7.5,
                wind_max: 18.0,
                gust_max: 30.0,
                dir: 120.0,
            }
        })
        .collect::<Vec<_>>();
    let minutely = (0..8)
        .map(|i| Minute {
            time: now + chrono::Duration::minutes(15 * i),
            precip: if i % 3 == 0 { 0.3 } else { 0.0 },
            prob: (i * 12) as f64,
        })
        .collect();
    Forecast {
        timezone: "UTC".into(),
        utc_offset_seconds: 0,
        current: Current {
            time: Some(now),
            temp: 29.4,
            feels: 33.1,
            code: 2,
            is_day: true,
            humidity: 71.0,
            wind: 12.5,
            dir: 95.0,
            gust: 24.0,
            precip: 0.0,
            cloud: 40.0,
            pressure: 1011.0,
            visibility: Some(12_000.0),
        },
        hours,
        days,
        minutely,
    }
}

fn fixture_grid() -> GridBundle {
    let (nx, ny) = (25, 13);
    let count = nx * ny;
    let mut u = Vec::with_capacity(count);
    let mut v = Vec::with_capacity(count);
    let mut precip = Vec::with_capacity(count);
    let mut prob = Vec::with_capacity(count);
    for j in 0..ny {
        for i in 0..nx {
            let x = i as f64 / nx as f64;
            let y = j as f64 / ny as f64;
            let speed = 6.0 + 34.0 * (x * 6.0).sin().abs() * (y * 3.0).cos().abs();
            let dir = (x * 360.0 + y * 90.0).to_radians();
            u.push(-speed * dir.sin());
            v.push(-speed * dir.cos());
            precip.push(if (x - 0.6).hypot(y - 0.4) < 0.22 {
                6.0
            } else {
                0.0
            });
            prob.push(if precip[precip.len() - 1] > 0.0 {
                80.0
            } else {
                5.0
            });
        }
    }
    GridBundle {
        wind: WindField {
            nx,
            ny,
            lat_step: 0.12,
            lon_step: 0.12,
            center_lat: 14.6,
            center_lon: 121.0,
            u,
            v,
            valid: vec![true; count],
        },
        precip: Grid {
            nx,
            ny,
            lat_step: 0.12,
            lon_step: 0.12,
            values: precip,
        },
        prob: Grid {
            nx,
            ny,
            lat_step: 0.12,
            lon_step: 0.12,
            values: prob,
        },
    }
}

fn fixture_app(loaded: bool) -> App {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
    let cli = Cli {
        lat: Some(14.6),
        lon: Some(121.0),
        city: None,
        units: None,
        view: None,
        json: false,
        offline: true,
    };
    let dir = std::env::temp_dir().join(format!(
        "windy-tui-snap-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let mut app = App::with_state(
        &cli,
        crate::api::Api::new(),
        tx,
        Config::default(),
        crate::cache::Cache::with_dir(dir),
        false,
    );
    if loaded {
        app.forecast = Some(fixture_forecast());
        app.grid = Some(fixture_grid());
        app.air = Some(AirQuality {
            pm2_5: Some(12.0),
            pm10: Some(24.0),
            o3: Some(45.0),
            no2: Some(18.0),
            so2: Some(4.0),
            co: Some(220.0),
            european_aqi: Some(34.0),
            us_aqi: Some(41.0),
            pollen: vec![("Grass".into(), 12.0)],
            ..Default::default()
        });
        app.marine = Some(Marine {
            wave_height: Some(1.2),
            wave_period: Some(7.0),
            wave_dir: Some(210.0),
            sst: Some(27.5),
        });
        app.alerts = vec![Alert {
            event: "Wind Advisory".into(),
            severity: "Moderate".into(),
            headline: Some("gusts to 55 km/h".into()),
            area: None,
        }];
        app.compare = vec![
            CompareRow {
                point: app.loc.clone(),
                temp: 29.4,
                feels: 33.1,
                code: 2,
                wind: 12.5,
                dir: 95.0,
                hi: 31.0,
                lo: 24.0,
                prob: 40.0,
            },
            CompareRow {
                point: GeoPoint {
                    name: "Cebu".into(),
                    lat: 10.3,
                    lon: 123.9,
                    ..Default::default()
                },
                temp: 31.0,
                feels: 36.0,
                code: 1,
                wind: 18.0,
                dir: 45.0,
                hi: 33.0,
                lo: 26.0,
                prob: 20.0,
            },
        ];
        app.status = crate::app::Status::Live;
    }
    app
}

fn draw(app: &App, w: u16, h: u16) -> String {
    let backend = TestBackend::new(w, h);
    let mut terminal = Terminal::new(backend).expect("terminal");
    terminal.draw(|f| super::render(f, app)).expect("draw");
    let buffer = terminal.backend().buffer().clone();
    let area = buffer.area;
    let mut out = String::new();
    for y in 0..area.height {
        for x in 0..area.width {
            out.push_str(buffer[(x, y)].symbol());
        }
        out.push('\n');
    }
    out
}

#[test]
fn every_view_renders_at_100x32() {
    let mut app = fixture_app(true);
    for view in View::ALL {
        app.view = view;
        let screen = draw(&app, 100, 32);
        assert!(!screen.trim().is_empty(), "{:?} rendered nothing", view);
        assert!(screen.contains("windy"), "{:?} lost the header", view);
        assert!(
            screen.contains(view.title()) || view == View::Current,
            "{:?} lost its tab",
            view
        );
    }
}

#[test]
fn every_view_survives_a_cramped_terminal() {
    let mut app = fixture_app(true);
    for view in View::ALL {
        app.view = view;
        for (w, h) in [(60, 18), (40, 12), (20, 8)] {
            let _ = draw(&app, w, h);
        }
    }
}

#[test]
fn empty_state_is_a_card_not_a_panic() {
    let mut app = fixture_app(false);
    app.status = crate::app::Status::Error("offline".into());
    app.view = View::Current;
    let screen = draw(&app, 90, 28);
    assert!(
        screen.contains("connection failed"),
        "missing error state:\n{screen}"
    );
}

#[test]
fn wind_view_draws_particles_and_legend() {
    let mut app = fixture_app(true);
    app.view = View::Wind;
    let screen = draw(&app, 110, 34);
    assert!(screen.contains("prevailing"), "no field stats:\n{screen}");
    assert!(screen.contains("wind"), "no wind panel");
}

#[test]
fn hour_selection_stays_inside_the_list() {
    let mut app = fixture_app(true);
    app.view = View::Hourly;
    for _ in 0..500 {
        app.handle(crate::app::Event::Key(
            ratatui::crossterm::event::KeyEvent::from(ratatui::crossterm::event::KeyCode::Char(
                'j',
            )),
        ));
    }
    let screen = draw(&app, 100, 30);
    assert!(screen.contains("row 72/72"), "selection escaped:\n{screen}");
}

#[test]
fn help_and_search_overlays_draw() {
    let mut app = fixture_app(true);
    app.help = true;
    let screen = draw(&app, 100, 32);
    assert!(screen.contains("jump to a view"));

    app.help = false;
    app.handle(crate::app::Event::Key(
        ratatui::crossterm::event::KeyEvent::from(ratatui::crossterm::event::KeyCode::Char('/')),
    ));
    let screen = draw(&app, 100, 32);
    assert!(screen.contains("find a place"));
}

/// `cargo test preview -- --ignored --nocapture` prints every view for eyeballing.
#[test]
#[ignore]
fn preview() {
    let mut app = fixture_app(true);
    app.cfg.favorites = vec![GeoPoint {
        name: "Cebu".into(),
        lat: 10.3,
        lon: 123.9,
        ..Default::default()
    }];
    for view in View::ALL {
        app.view = view;
        println!("=== {:?} ===\n{}", view, draw(&app, 110, 34));
    }
}
