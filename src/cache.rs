//! Tiny JSON cache. Purpose: instant startup and a readable screen when the
//! network is gone. Every failure is silent — the cache is never authoritative.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

pub struct Cache {
    dir: PathBuf,
}

#[derive(Serialize, Deserialize)]
struct Entry<T> {
    at: i64,
    data: T,
}

pub fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn sanitize(key: &str) -> String {
    key.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

impl Cache {
    pub fn new() -> Self {
        let dir = directories::ProjectDirs::from("dev", "kungger", "windy-tui")
            .map(|p| p.cache_dir().to_path_buf())
            .unwrap_or_else(|| std::env::temp_dir().join("windy-tui-cache"));
        let _ = fs::create_dir_all(&dir);
        Self { dir }
    }

    #[cfg(test)]
    pub fn with_dir(dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(&dir);
        Self { dir }
    }

    fn path(&self, key: &str) -> PathBuf {
        self.dir.join(format!("{}.json", sanitize(key)))
    }

    pub fn read<T: DeserializeOwned>(&self, key: &str) -> Option<(T, i64)> {
        let raw = fs::read_to_string(self.path(key)).ok()?;
        let entry: Entry<T> = serde_json::from_str(&raw).ok()?;
        Some((entry.data, entry.at))
    }

    pub fn write<T: Serialize>(&self, key: &str, data: &T) -> i64 {
        let at = now();
        let entry = Entry { at, data };
        if let Ok(json) = serde_json::to_string(&entry) {
            let _ = fs::write(self.path(key), json);
        }
        at
    }
}

impl Default for Cache {
    fn default() -> Self {
        Self::new()
    }
}

/// Human-friendly age, e.g. "just now", "12m", "3h".
pub fn human_age(seconds: i64) -> String {
    match seconds {
        s if s < 90 => "just now".into(),
        s if s < 3600 => format!("{}m ago", s / 60),
        s if s < 86_400 => format!("{}h ago", s / 3600),
        s => format!("{}d ago", s / 86_400),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_hygiene() {
        let dir = std::env::temp_dir().join(format!("windy-tui-test-{}", now()));
        let cache = Cache::with_dir(dir.clone());
        let key = "forecast_14.600_121.000";
        assert!(cache.read::<Vec<u8>>(key).is_none());
        let at = cache.write(key, &vec![1u8, 2, 3]);
        let (data, at2): (Vec<u8>, i64) = cache.read(key).unwrap();
        assert_eq!(data, vec![1, 2, 3]);
        assert_eq!(at, at2);
        let path = cache.path(key);
        assert_eq!(path.file_name().unwrap(), "forecast_14_600_121_000.json");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn ages_read_naturally() {
        assert_eq!(human_age(10), "just now");
        assert_eq!(human_age(600), "10m ago");
        assert_eq!(human_age(7200), "2h ago");
    }
}
