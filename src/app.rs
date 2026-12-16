//! Application state and the event loop glue. Views are pure functions over
//! this state; all mutation happens here so the UI stays testable.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use tokio::sync::mpsc::UnboundedSender;

use crate::api::forecast::GridBundle;
use crate::api::{Api, Resp, now_epoch};
use crate::cache::{Cache, human_age};
use crate::cli::{Cli, ViewArg};
use crate::config::Config;
use crate::model::*;
use crate::wind::Particles;

const TTL_FORECAST: i64 = 600;
const BACKOFF_START: i64 = 40;
const BACKOFF_MAX: i64 = 900;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Current,
    Hourly,
    Daily,
    Wind,
    Rain,
    Air,
    Compare,
}

impl View {
    pub const ALL: [View; 7] = [
        View::Current,
        View::Hourly,
        View::Daily,
        View::Wind,
        View::Rain,
        View::Air,
        View::Compare,
    ];

    pub fn title(self) -> &'static str {
        match self {
            View::Current => "Now",
            View::Hourly => "Hourly",
            View::Daily => "7-Day",
            View::Wind => "Wind",
            View::Rain => "Rain",
            View::Air => "Air",
            View::Compare => "Compare",
        }
    }

    pub fn num(self) -> usize {
        Self::ALL.iter().position(|v| *v == self).unwrap_or(0) + 1
    }

    pub fn next(self) -> Self {
        let i = Self::ALL.iter().position(|v| *v == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }

    pub fn prev(self) -> Self {
        let i = Self::ALL.iter().position(|v| *v == self).unwrap_or(0);
        Self::ALL[(i + Self::ALL.len() - 1) % Self::ALL.len()]
    }

    pub fn from_arg(v: ViewArg) -> Self {
        match v {
            ViewArg::Current => View::Current,
            ViewArg::Hourly => View::Hourly,
            ViewArg::Daily => View::Daily,
            ViewArg::Wind => View::Wind,
            ViewArg::Rain => View::Rain,
            ViewArg::Air => View::Air,
            ViewArg::Compare => View::Compare,
        }
    }

    pub fn needs_grid(self) -> bool {
        matches!(self, View::Wind | View::Rain)
    }
}

#[derive(Clone, Debug)]
pub enum Status {
    Connecting,
    Live,
    Stale(i64),
    Cached(i64),
    Offline(i64),
    Error(String),
}

impl Status {
    pub fn text(&self) -> String {
        match self {
            Status::Connecting => "connecting…".into(),
            Status::Live => "live".into(),
            Status::Stale(age) => format!("stale · {}", human_age(*age)),
            Status::Cached(age) => format!("cached · {}", human_age(*age)),
            Status::Offline(age) => format!("offline · {}", human_age(*age)),
            Status::Error(e) => format!("retrying · {e}"),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Search {
    pub query: String,
    pub results: Vec<GeoPoint>,
    pub sel: usize,
    pub loading: bool,
    pub generation: u64,
}

pub enum Event {
    Key(KeyEvent),
    Tick,
    Forecast(Resp<Forecast>),
    Air(Resp<AirQuality>),
    Marine(Resp<Marine>),
    Alerts(Resp<Vec<Alert>>),
    Grid(Resp<GridBundle>),
    Compare(Resp<Vec<CompareRow>>),
    Search(u64, Vec<GeoPoint>),
    SearchFail(u64, String),
    Located(std::result::Result<GeoPoint, String>),
    ReverseLocated(GeoPoint),
    CityResolved(GeoPoint),
}

pub struct App {
    pub api: Api,
    pub tx: UnboundedSender<Event>,
    pub cache: Cache,
    pub cfg: Config,
    pub units: Units,
    pub loc: GeoPoint,
    pub view: View,
    pub forecast: Option<Forecast>,
    pub air: Option<AirQuality>,
    pub marine: Option<Marine>,
    pub alerts: Vec<Alert>,
    pub grid: Option<GridBundle>,
    pub compare: Vec<CompareRow>,
    pub particles: Particles,
    pub status: Status,
    pub fetched_at: Option<i64>,
    pub loading: bool,
    pub next_fetch_at: i64,
    pub failures: u32,
    pub hourly_sel: usize,
    pub compare_sel: usize,
    pub search: Option<Search>,
    pub help: bool,
    pub quit: bool,
    pub toast: Option<(String, u64)>,
    pub tick: u64,
    pub offline: bool,
    pub locating: bool,
    pub last_grid_key: Option<String>,
    pub search_generation: u64,
    /// When false, config/state writes are skipped (used by tests).
    pub persist: bool,
}

impl App {
    pub fn new(cli: &Cli, api: Api, tx: UnboundedSender<Event>) -> Self {
        Self::with_state(cli, api, tx, Config::load(), Cache::new(), true)
    }

    pub fn with_state(
        cli: &Cli,
        api: Api,
        tx: UnboundedSender<Event>,
        cfg: Config,
        cache: Cache,
        persist: bool,
    ) -> Self {
        let units = cli.units.map(Units::from).unwrap_or(cfg.units);
        let view = cli.view.map(View::from_arg).unwrap_or(View::Current);
        let last_location = cfg.last.clone();
        let mut app = Self {
            api,
            tx,
            cache,
            cfg,
            units,
            loc: GeoPoint {
                name: "Locating".into(),
                lat: 0.0,
                lon: 0.0,
                ..Default::default()
            },
            view,
            forecast: None,
            air: None,
            marine: None,
            alerts: Vec::new(),
            grid: None,
            compare: Vec::new(),
            particles: Particles::new(1600),
            status: Status::Connecting,
            fetched_at: None,
            loading: false,
            next_fetch_at: 0,
            failures: 0,
            hourly_sel: 0,
            compare_sel: 0,
            search: None,
            help: false,
            quit: false,
            toast: None,
            tick: 0,
            offline: cli.offline,
            locating: false,
            last_grid_key: None,
            search_generation: 0,
            persist,
        };
        if let Some(city) = cli.city.clone() {
            if !cli.offline {
                app.spawn_city(city);
            }
        } else if let (Some(lat), Some(lon)) = (cli.lat, cli.lon) {
            app.set_location(crate::api::geocode::fallback_point(lat, lon), false);
            if !cli.offline {
                app.spawn_reverse(lat, lon);
            }
        } else if let Some(last) = last_location {
            app.set_location(last, false);
        } else {
            app.locate();
        }
        app
    }

    // -- location ----------------------------------------------------------

    pub fn locate(&mut self) {
        self.locating = true;
        let api = self.api.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            let res = api.locate_by_ip().await.map_err(|e| e.to_string());
            let _ = tx.send(Event::Located(res));
        });
    }

    fn spawn_reverse(&self, lat: f64, lon: f64) {
        let api = self.api.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            if let Ok(p) = api.reverse(lat, lon).await {
                let _ = tx.send(Event::ReverseLocated(p));
            }
        });
    }

    fn spawn_city(&self, city: String) {
        let api = self.api.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            if let Ok(results) = api.search(&city).await {
                if let Some(best) = results.into_iter().next() {
                    let _ = tx.send(Event::CityResolved(best));
                }
            }
        });
    }

    pub fn set_location(&mut self, point: GeoPoint, remember: bool) {
        self.loc = point;
        self.locating = false;
        self.forecast = None;
        self.grid = None;
        self.air = None;
        self.marine = None;
        self.alerts.clear();
        self.hourly_sel = 0;
        self.particles = Particles::new(1600);
        self.status = Status::Connecting;
        self.cfg.last = Some(self.loc.clone());
        if remember && self.persist {
            self.cfg.save();
        }
        self.hydrate_from_cache();
        if !self.offline {
            self.refresh_all();
        } else if self.forecast.is_some() {
            self.status = Status::Offline(self.cache_age("forecast"));
        }
    }

    fn hydrate_from_cache(&mut self) {
        let key = self.loc.key();
        if let Some((fc, at)) = self.cache.read::<Forecast>(&format!("forecast_{key}")) {
            self.forecast = Some(fc);
            self.fetched_at = Some(at);
            self.status = Status::Cached(now_epoch() - at);
        }
        self.air = self
            .cache
            .read::<AirQuality>(&format!("air_{key}"))
            .map(|(v, _)| v);
        self.marine = self
            .cache
            .read::<Marine>(&format!("marine_{key}"))
            .map(|(v, _)| v);
        if let Some((g, _)) = self.cache.read::<GridBundle>(&format!("grid_{key}")) {
            self.grid = Some(g);
        }
    }

    fn cache_age(&self, prefix: &str) -> i64 {
        let key = format!("{prefix}_{}", self.loc.key());
        self.cache
            .read::<serde_json::Value>(&key)
            .map(|(_, at)| now_epoch() - at)
            .unwrap_or(0)
    }

    // -- fetching ----------------------------------------------------------

    pub fn refresh_all(&mut self) {
        if self.locating {
            return;
        }
        self.spawn_forecast();
        self.spawn_air();
        self.spawn_grid();
        self.spawn_alerts();
        self.spawn_marine();
        if self.view == View::Compare {
            self.spawn_compare();
        }
        self.next_fetch_at = now_epoch() + TTL_FORECAST;
        self.loading = true;
    }

    fn spawn_forecast(&mut self) {
        let api = self.api.clone();
        let tx = self.tx.clone();
        let loc = self.loc.clone();
        let key = loc.key();
        tokio::spawn(async move {
            let at = now_epoch();
            let msg = match api.forecast(&loc).await {
                Ok(f) => Resp::ok(key, at, f),
                Err(e) => Resp::err(key, at, e),
            };
            let _ = tx.send(Event::Forecast(msg));
        });
    }

    fn spawn_air(&mut self) {
        let api = self.api.clone();
        let tx = self.tx.clone();
        let (lat, lon) = (self.loc.lat, self.loc.lon);
        let key = self.loc.key();
        tokio::spawn(async move {
            let at = now_epoch();
            let msg = match api.air_quality(lat, lon).await {
                Ok(a) => Resp::ok(key, at, a),
                Err(e) => Resp::err(key, at, e),
            };
            let _ = tx.send(Event::Air(msg));
        });
    }

    fn spawn_marine(&mut self) {
        let api = self.api.clone();
        let tx = self.tx.clone();
        let (lat, lon) = (self.loc.lat, self.loc.lon);
        let key = self.loc.key();
        tokio::spawn(async move {
            let at = now_epoch();
            let msg = match api.marine(lat, lon).await {
                Ok(m) => Resp::ok(key, at, m),
                Err(e) => Resp::err(key, at, e),
            };
            let _ = tx.send(Event::Marine(msg));
        });
    }

    fn spawn_alerts(&mut self) {
        let api = self.api.clone();
        let tx = self.tx.clone();
        let key = self.loc.key();
        let (lat, lon) = (self.loc.lat, self.loc.lon);
        let cc = self.loc.country_code.clone();
        tokio::spawn(async move {
            let at = now_epoch();
            let msg = match api.alerts(lat, lon, cc.as_deref()).await {
                Ok(a) => Resp::ok(key, at, a),
                Err(_) => Resp::ok(key, at, Vec::new()),
            };
            let _ = tx.send(Event::Alerts(msg));
        });
    }

    pub fn spawn_grid(&mut self) {
        if self.grid.is_some() && self.last_grid_key.as_deref() == Some(self.loc.key().as_str()) {
            return;
        }
        let api = self.api.clone();
        let tx = self.tx.clone();
        let loc = self.loc.clone();
        let key = loc.key();
        tokio::spawn(async move {
            let at = now_epoch();
            let msg = match api.grid(loc.lat, loc.lon, 25, 13).await {
                Ok(g) => Resp::ok(key, at, g),
                Err(e) => Resp::err(key, at, e),
            };
            let _ = tx.send(Event::Grid(msg));
        });
    }

    pub fn spawn_compare(&mut self) {
        let points = self.compare_points();
        if points.is_empty() {
            return;
        }
        let api = self.api.clone();
        let tx = self.tx.clone();
        let key = self.loc.key();
        tokio::spawn(async move {
            let at = now_epoch();
            let msg = match api.compare(&points).await {
                Ok(rows) => Resp::ok(key, at, rows),
                Err(e) => Resp::err(key, at, e),
            };
            let _ = tx.send(Event::Compare(msg));
        });
    }

    pub fn compare_points(&self) -> Vec<GeoPoint> {
        let mut points = vec![self.loc.clone()];
        for f in &self.cfg.favorites {
            if points.len() >= 6 {
                break;
            }
            if !points.iter().any(|p| p.key() == f.key()) {
                points.push(f.clone());
            }
        }
        points
    }

    // -- input -------------------------------------------------------------

    pub fn handle(&mut self, ev: Event) {
        match ev {
            Event::Key(k) => self.on_key(k),
            Event::Tick => self.on_tick(),
            Event::Forecast(r) => {
                self.loading = false;
                if r.key != self.loc.key() {
                    return;
                }
                match r.result {
                    Ok(f) => {
                        let key = format!("forecast_{}", self.loc.key());
                        self.cache.write(&key, &f);
                        self.hourly_sel = self.default_hour_index(&f);
                        self.forecast = Some(f);
                        self.fetched_at = Some(r.at);
                        self.failures = 0;
                        self.status = Status::Live;
                        self.next_fetch_at = r.at + TTL_FORECAST;
                        self.sync_offset();
                    }
                    Err(e) => self.on_fetch_error(e),
                }
            }
            Event::Air(r) => {
                if r.key != self.loc.key() {
                    return;
                }
                if let Ok(a) = r.result {
                    let key = format!("air_{}", self.loc.key());
                    self.cache.write(&key, &a);
                    self.air = Some(a);
                }
            }
            Event::Marine(r) => {
                if r.key != self.loc.key() {
                    return;
                }
                if let Ok(m) = r.result {
                    let key = format!("marine_{}", self.loc.key());
                    self.cache.write(&key, &m);
                    self.marine = Some(m);
                }
            }
            Event::Alerts(r) => {
                if r.key == self.loc.key() {
                    if let Ok(a) = r.result {
                        self.alerts = a;
                    }
                }
            }
            Event::Grid(r) => {
                if r.key != self.loc.key() {
                    return;
                }
                match r.result {
                    Ok(g) => {
                        let key = format!("grid_{}", self.loc.key());
                        self.cache.write(&key, &g);
                        self.grid = Some(g);
                        self.last_grid_key = Some(self.loc.key());
                    }
                    Err(_) => {
                        // Grids are decorative; a failure never blocks the UI.
                    }
                }
            }
            Event::Compare(r) => {
                if r.key == self.loc.key() {
                    if let Ok(rows) = r.result {
                        self.compare = rows;
                    }
                }
            }
            Event::Search(generation, results) => {
                if let Some(s) = &mut self.search {
                    if s.generation == generation {
                        s.results = results;
                        s.sel = 0;
                        s.loading = false;
                    }
                }
            }
            Event::SearchFail(generation, _err) => {
                if let Some(s) = &mut self.search {
                    if s.generation == generation {
                        s.loading = false;
                    }
                }
            }
            Event::Located(Ok(p)) => {
                let had = self.forecast.is_some();
                self.set_location(p, !had);
                if !had {
                    self.toast("located by IP");
                }
            }
            Event::Located(Err(e)) => {
                self.locating = false;
                if self.forecast.is_none() {
                    self.status = Status::Error(format!("location: {e}"));
                    self.toast("could not detect location — press /");
                }
            }
            Event::ReverseLocated(p) => {
                if p.name != self.loc.name && self.loc.name.contains(',') {
                    self.loc.name = p.name;
                    self.loc.country = p.country;
                    self.loc.admin1 = p.admin1;
                    self.loc.country_code = p.country_code;
                    self.cfg.last = Some(self.loc.clone());
                    if self.persist {
                        self.cfg.save();
                    }
                }
            }
            Event::CityResolved(p) => {
                self.set_location(p, true);
                self.toast("found city");
            }
        }
    }

    fn on_fetch_error(&mut self, err: String) {
        self.failures = self.failures.saturating_add(1);
        let backoff = (BACKOFF_START * 2i64.pow(self.failures.min(6) - 1)).min(BACKOFF_MAX);
        self.next_fetch_at = now_epoch() + backoff;
        if self.forecast.is_some() {
            self.status = Status::Stale(self.fetched_at.map(|t| now_epoch() - t).unwrap_or(0));
        } else {
            self.status = Status::Error(err);
        }
    }

    fn on_tick(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        if self.view == View::Wind {
            if let Some(g) = &self.grid {
                self.particles.advance(&g.wind, 0.02);
            }
        }
        if let Some((_, until)) = &self.toast {
            if (self.tick / 10) >= *until {
                self.toast = None;
            }
        }
        // Check the network every 2s of ticks, never on every frame.
        if self.tick % 20 == 0
            && !self.offline
            && !self.locating
            && now_epoch() >= self.next_fetch_at
        {
            if let Some(g) = &self.grid {
                if self.view == View::Wind && g.wind.mean_speed() < 0.01 {
                    self.spawn_grid();
                }
            }
            self.refresh_all();
        }
        if self.view.needs_grid() && self.grid.is_none() && !self.offline {
            self.spawn_grid();
        }
        if self.view == View::Compare && self.compare.is_empty() && !self.offline {
            self.spawn_compare();
        }
    }

    fn on_key(&mut self, key: KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.quit = true;
            return;
        }
        if self.search.is_some() {
            self.on_search_key(key);
            return;
        }
        if self.help {
            if matches!(
                key.code,
                KeyCode::Esc | KeyCode::Char('?') | KeyCode::Char('q')
            ) {
                self.help = false;
            }
            return;
        }
        match key.code {
            KeyCode::Char('q') => self.quit = true,
            KeyCode::Char('?') => self.help = true,
            KeyCode::Char('/') => self.open_search(),
            KeyCode::Char('r') => {
                self.failures = 0;
                self.refresh_all();
                self.toast("refreshing");
            }
            KeyCode::Char('u') => {
                self.units = self.units.toggle();
                self.cfg.units = self.units;
                if self.persist {
                    self.cfg.save();
                }
                self.toast(if self.units == Units::Metric {
                    "metric"
                } else {
                    "imperial"
                });
            }
            KeyCode::Char('f') => self.toggle_favorite(),
            KeyCode::Char('x') => self.remove_selected_favorite(),
            KeyCode::Char('c') => self.goto(View::Compare),
            KeyCode::Char('g') => self.hourly_sel = 0,
            KeyCode::Char('G') => {
                if let Some(fc) = &self.forecast {
                    self.hourly_sel = fc.hours.len().saturating_sub(1);
                }
            }
            KeyCode::Tab => self.goto(self.view.next()),
            KeyCode::BackTab => self.goto(self.view.prev()),
            KeyCode::Char(c @ '1'..='7') => {
                let idx = c as usize - '1' as usize;
                self.goto(View::ALL[idx]);
            }
            KeyCode::Char('h') | KeyCode::Char('H') | KeyCode::Left => {
                if self.view == View::Hourly {
                    self.hourly_sel = self.hourly_sel.saturating_sub(1);
                } else {
                    self.goto(self.view.prev());
                }
            }
            KeyCode::Char('l') | KeyCode::Char('L') | KeyCode::Right => {
                if self.view == View::Hourly {
                    let max = self
                        .forecast
                        .as_ref()
                        .map(|f| f.hours.len().saturating_sub(1))
                        .unwrap_or(0);
                    self.hourly_sel = (self.hourly_sel + 1).min(max);
                } else {
                    self.goto(self.view.next());
                }
            }
            KeyCode::Char('j') | KeyCode::Down => match self.view {
                View::Hourly => {
                    let max = self
                        .forecast
                        .as_ref()
                        .map(|f| f.hours.len().saturating_sub(1))
                        .unwrap_or(0);
                    self.hourly_sel = (self.hourly_sel + 1).min(max);
                }
                View::Compare if !self.compare.is_empty() => {
                    self.compare_sel = (self.compare_sel + 1).min(self.compare.len() - 1);
                }
                _ => {}
            },
            KeyCode::Char('k') | KeyCode::Up => match self.view {
                View::Hourly => self.hourly_sel = self.hourly_sel.saturating_sub(1),
                View::Compare => self.compare_sel = self.compare_sel.saturating_sub(1),
                _ => {}
            },
            KeyCode::PageDown => {
                self.hourly_sel = (self.hourly_sel + 8).min(
                    self.forecast
                        .as_ref()
                        .map(|f| f.hours.len().saturating_sub(1))
                        .unwrap_or(0),
                )
            }
            KeyCode::PageUp => self.hourly_sel = self.hourly_sel.saturating_sub(8),
            KeyCode::Enter => {
                // Convenience: Enter on Compare jumps to the selected place.
                if self.view == View::Compare {
                    if let Some(row) = self.compare.get(self.compare_sel) {
                        let p = row.point.clone();
                        self.set_location(p, true);
                        self.goto(View::Current);
                    }
                }
            }
            _ => {}
        }
    }

    fn goto(&mut self, view: View) {
        self.view = view;
        match view {
            View::Compare => {
                self.spawn_compare();
                if self.compare_sel >= self.compare.len() {
                    self.compare_sel = 0;
                }
            }
            View::Wind | View::Rain => {
                if self.grid.is_none() && !self.offline {
                    self.last_grid_key = None;
                    self.spawn_grid();
                }
                if view == View::Wind {
                    if let Some(g) = &self.grid {
                        let n = ((g.wind.nx * g.wind.ny) as f64 * 0.6) as usize;
                        self.particles.resize(n.clamp(200, 2600));
                    }
                }
            }
            View::Air if self.air.is_none() && !self.offline => self.spawn_air(),
            _ => {}
        }
    }

    fn open_search(&mut self) {
        self.search = Some(Search {
            loading: false,
            ..Default::default()
        });
    }

    fn on_search_key(&mut self, key: KeyEvent) {
        let Some(search) = &mut self.search else {
            return;
        };
        match key.code {
            KeyCode::Esc => self.search = None,
            KeyCode::Up => search.sel = search.sel.saturating_sub(1),
            KeyCode::Down => {
                if !search.results.is_empty() {
                    search.sel = (search.sel + 1).min(search.results.len() - 1);
                }
            }
            KeyCode::Backspace => {
                search.query.pop();
                self.trigger_search();
            }
            KeyCode::Enter => {
                if let Some(p) = search.results.get(search.sel).cloned() {
                    self.search = None;
                    self.set_location(p, true);
                }
            }
            KeyCode::Char(c) => {
                search.query.push(c);
                self.trigger_search();
            }
            _ => {}
        }
    }

    fn trigger_search(&mut self) {
        let Some(search) = &mut self.search else {
            return;
        };
        let q = search.query.trim().to_string();
        if q.len() < 2 {
            search.results.clear();
            search.loading = false;
            return;
        }
        self.search_generation += 1;
        let generation = self.search_generation;
        search.generation = generation;
        search.loading = true;
        let api = self.api.clone();
        let tx = self.tx.clone();
        tokio::spawn(async move {
            // A short settle delay keeps typing from hammering the geocoder.
            tokio::time::sleep(std::time::Duration::from_millis(250)).await;
            match api.search(&q).await {
                Ok(r) => {
                    let _ = tx.send(Event::Search(generation, r));
                }
                Err(e) => {
                    let _ = tx.send(Event::SearchFail(generation, e.to_string()));
                }
            }
        });
    }

    fn toggle_favorite(&mut self) {
        let key = self.loc.key();
        if self.cfg.favorites.iter().any(|f| f.key() == key) {
            self.cfg.remove_favorite(&key);
            self.toast("removed from favorites");
        } else {
            self.cfg.add_favorite(&self.loc);
            self.toast("saved to favorites");
        }
        if self.persist {
            self.cfg.save();
        }
    }

    fn remove_selected_favorite(&mut self) {
        if self.view != View::Compare {
            return;
        }
        if let Some(row) = self.compare.get(self.compare_sel) {
            let key = row.point.key();
            if key == self.loc.key() {
                self.toast("that's your current location");
                return;
            }
            self.cfg.remove_favorite(&key);
            if self.persist {
                self.cfg.save();
            }
            self.compare.remove(self.compare_sel);
            self.compare_sel = self.compare_sel.min(self.compare.len().saturating_sub(1));
            self.toast("favorite removed");
        }
    }

    pub fn toast(&mut self, msg: &str) {
        let until = (self.tick / 10) + 25;
        self.toast = Some((msg.to_string(), until));
    }

    // -- helpers for views -------------------------------------------------

    pub fn local_now(&self) -> chrono::NaiveDateTime {
        let offset = self
            .forecast
            .as_ref()
            .map(|f| f.utc_offset_seconds)
            .unwrap_or(self.loc.utc_offset_seconds);
        chrono::Utc::now().naive_utc() + chrono::Duration::seconds(offset)
    }

    fn default_hour_index(&self, fc: &Forecast) -> usize {
        let now = self.local_now();
        fc.hours
            .iter()
            .position(|h| h.time >= now - chrono::Duration::hours(1))
            .unwrap_or(0)
    }

    fn sync_offset(&mut self) {
        if let Some(fc) = &self.forecast {
            self.hourly_sel = self.hourly_sel.min(fc.hours.len().saturating_sub(1));
        }
    }

    pub fn is_busy(&self) -> bool {
        self.loading || matches!(self.status, Status::Connecting)
    }

    pub fn spinner(&self) -> &'static str {
        const FRAMES: [&str; 4] = ["◐", "◓", "◑", "◒"];
        FRAMES[(self.tick / 3) as usize % 4]
    }

    pub fn favorite_marker(&self) -> bool {
        self.cfg.favorites.iter().any(|f| f.key() == self.loc.key())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::mpsc::unbounded_channel;

    fn app() -> App {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static N: AtomicUsize = AtomicUsize::new(0);
        let (tx, _rx) = unbounded_channel();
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
            "windy-tui-app-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::SeqCst)
        ));
        App::with_state(
            &cli,
            Api::new(),
            tx,
            Config::default(),
            Cache::with_dir(dir),
            false,
        )
    }

    #[test]
    fn view_cycle_is_stable() {
        let mut v = View::Current;
        for _ in 0..7 {
            v = v.next();
        }
        assert_eq!(v, View::Current);
        assert_eq!(View::Wind.prev(), View::Daily);
        assert_eq!(View::Compare.num(), 7);
    }

    #[test]
    fn keys_switch_views_and_quit() {
        let mut a = app();
        a.handle(Event::Key(KeyEvent::from(KeyCode::Char('4'))));
        assert_eq!(a.view, View::Wind);
        a.handle(Event::Key(KeyEvent::from(KeyCode::Tab)));
        assert_eq!(a.view, View::Rain);
        a.handle(Event::Key(KeyEvent::from(KeyCode::BackTab)));
        assert_eq!(a.view, View::Wind);
        a.handle(Event::Key(KeyEvent::from(KeyCode::Char('q'))));
        assert!(a.quit);
    }

    #[test]
    fn search_filters_short_queries() {
        let mut a = app();
        a.handle(Event::Key(KeyEvent::from(KeyCode::Char('/'))));
        a.handle(Event::Key(KeyEvent::from(KeyCode::Char('m'))));
        let s = a.search.as_ref().unwrap();
        assert_eq!(s.query, "m");
        assert!(s.results.is_empty());
        a.handle(Event::Key(KeyEvent::from(KeyCode::Esc)));
        assert!(a.search.is_none());
    }

    #[test]
    fn units_toggle_persists_locally() {
        let mut a = app();
        assert_eq!(a.units, Units::Metric);
        a.handle(Event::Key(KeyEvent::from(KeyCode::Char('u'))));
        assert_eq!(a.units, Units::Imperial);
        assert_eq!(a.cfg.units, Units::Imperial);
    }

    #[test]
    fn stale_responses_for_other_locations_are_ignored() {
        let mut a = app();
        let resp = Resp::<Forecast> {
            key: "0.000,0.000".into(),
            at: 1,
            result: Ok(Forecast::default()),
        };
        a.handle(Event::Forecast(resp));
        assert!(a.forecast.is_none());
    }
}
