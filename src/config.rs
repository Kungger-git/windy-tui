//! Config lives at `$XDG_CONFIG_HOME/windy-tui/config.toml` (or platform
//! equivalent). Missing or malformed files fall back to defaults, never panic.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::model::{GeoPoint, Units};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Config {
    #[serde(default)]
    pub units: Units,
    #[serde(default)]
    pub favorites: Vec<GeoPoint>,
    #[serde(default)]
    pub last: Option<GeoPoint>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            units: Units::Metric,
            favorites: Vec::new(),
            last: None,
        }
    }
}

impl Config {
    pub fn path() -> Option<PathBuf> {
        directories::ProjectDirs::from("dev", "kungger", "windy-tui")
            .map(|p| p.config_dir().join("config.toml"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::path() else {
            return Self::default();
        };
        let Ok(raw) = fs::read_to_string(path) else {
            return Self::default();
        };
        toml::from_str(&raw).unwrap_or_default()
    }

    pub fn save(&self) {
        let Some(path) = Self::path() else { return };
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(toml) = toml::to_string_pretty(self) {
            let _ = fs::write(path, toml);
        }
    }

    pub fn add_favorite(&mut self, point: &GeoPoint) {
        if self.favorites.iter().any(|f| f.key() == point.key()) {
            return;
        }
        self.favorites.push(point.clone());
        if self.favorites.len() > 12 {
            self.favorites.remove(0);
        }
    }

    pub fn remove_favorite(&mut self, key: &str) {
        self.favorites.retain(|f| f.key() != key);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(name: &str) -> GeoPoint {
        GeoPoint {
            name: name.into(),
            lat: 1.0,
            lon: 2.0,
            ..Default::default()
        }
    }

    #[test]
    fn favorites_dedupe_and_cap() {
        let mut cfg = Config::default();
        for i in 0..20 {
            let mut p = point(&format!("c{i}"));
            p.lat = i as f64;
            cfg.add_favorite(&p);
        }
        assert_eq!(cfg.favorites.len(), 12);
        cfg.add_favorite(&point("dup"));
        let before = cfg.favorites.len();
        cfg.add_favorite(&point("dup"));
        assert_eq!(cfg.favorites.len(), before);
    }

    #[test]
    fn toml_round_trip() {
        let mut cfg = Config {
            units: Units::Imperial,
            ..Default::default()
        };
        cfg.add_favorite(&point("Manila"));
        let s = toml::to_string_pretty(&cfg).unwrap();
        let back: Config = toml::from_str(&s).unwrap();
        assert_eq!(back.units, Units::Imperial);
        assert_eq!(back.favorites.len(), 1);
    }
}
