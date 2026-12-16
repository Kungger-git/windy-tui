//! Forward geocoding (Open-Meteo) and reverse geocoding (BigDataCloud, keyless).

use serde::Deserialize;

use crate::api::{Api, Result};
use crate::model::GeoPoint;

const SEARCH_URL: &str = "https://geocoding-api.open-meteo.com/v1/search";
const REVERSE_URL: &str = "https://api.bigdatacloud.net/data/reverse-geocode-client";

#[derive(Debug, Deserialize)]
struct SearchResponse {
    #[serde(default)]
    results: Option<Vec<SearchRow>>,
}

#[derive(Debug, Deserialize)]
struct SearchRow {
    name: String,
    latitude: f64,
    longitude: f64,
    #[serde(default)]
    country: Option<String>,
    #[serde(default)]
    country_code: Option<String>,
    #[serde(default)]
    admin1: Option<String>,
    #[serde(default)]
    timezone: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ReverseResponse {
    #[serde(default)]
    city: Option<String>,
    #[serde(default)]
    locality: Option<String>,
    #[serde(default)]
    principal_subdivision: Option<String>,
    #[serde(default)]
    country_name: Option<String>,
    #[serde(default)]
    country_code: Option<String>,
}

impl Api {
    pub async fn search(&self, query: &str) -> Result<Vec<GeoPoint>> {
        let params = vec![
            ("name", query.to_string()),
            ("count", "8".into()),
            ("language", "en".into()),
            ("format", "json".into()),
        ];
        let resp: SearchResponse = self.get_json(SEARCH_URL, &params).await?;
        Ok(resp
            .results
            .unwrap_or_default()
            .into_iter()
            .map(|r| GeoPoint {
                name: r.name,
                admin1: r.admin1,
                country: r.country,
                country_code: r.country_code,
                lat: r.latitude,
                lon: r.longitude,
                timezone: r.timezone,
                utc_offset_seconds: 0,
            })
            .collect())
    }

    pub async fn reverse(&self, lat: f64, lon: f64) -> Result<GeoPoint> {
        let params = vec![
            ("latitude", format!("{lat:.4}")),
            ("longitude", format!("{lon:.4}")),
            ("localityLanguage", "en".into()),
        ];
        let resp: ReverseResponse = self.get_json(REVERSE_URL, &params).await?;
        let name = resp
            .city
            .filter(|s| !s.is_empty())
            .or(resp.locality.filter(|s| !s.is_empty()))
            .unwrap_or_else(|| format!("{lat:.2}, {lon:.2}"));
        Ok(GeoPoint {
            name,
            admin1: resp.principal_subdivision,
            country: resp.country_name,
            country_code: resp.country_code,
            lat,
            lon,
            timezone: None,
            utc_offset_seconds: 0,
        })
    }
}

pub fn fallback_point(lat: f64, lon: f64) -> GeoPoint {
    GeoPoint {
        name: format!("{lat:.2}, {lon:.2}"),
        lat,
        lon,
        ..Default::default()
    }
}
