//! Air quality + pollen (Open-Meteo air-quality API).

use serde::Deserialize;

use crate::api::{Api, Result};
use crate::model::{AirQuality, parse_local};

const URL: &str = "https://air-quality-api.open-meteo.com/v1/air-quality";

const FIELDS: &str = "pm2_5,pm10,carbon_monoxide,nitrogen_dioxide,sulphur_dioxide,ozone,\
european_aqi,us_aqi,alder_pollen,birch_pollen,grass_pollen,mugwort_pollen,olive_pollen,ragweed_pollen";

#[derive(Debug, Default, Deserialize)]
struct Raw {
    #[serde(default)]
    current: Option<RawCurrent>,
}

#[derive(Debug, Default, Deserialize)]
struct RawCurrent {
    #[serde(default)]
    time: Option<String>,
    pm2_5: Option<f64>,
    pm10: Option<f64>,
    carbon_monoxide: Option<f64>,
    nitrogen_dioxide: Option<f64>,
    sulphur_dioxide: Option<f64>,
    ozone: Option<f64>,
    european_aqi: Option<f64>,
    us_aqi: Option<f64>,
    alder_pollen: Option<f64>,
    birch_pollen: Option<f64>,
    grass_pollen: Option<f64>,
    mugwort_pollen: Option<f64>,
    olive_pollen: Option<f64>,
    ragweed_pollen: Option<f64>,
}

impl Api {
    pub async fn air_quality(&self, lat: f64, lon: f64) -> Result<AirQuality> {
        let params = vec![
            ("latitude", format!("{lat:.4}")),
            ("longitude", format!("{lon:.4}")),
            ("current", FIELDS.into()),
            ("timezone", "auto".into()),
        ];
        let raw: Raw = self.get_json(URL, &params).await?;
        let c = raw.current.unwrap_or_default();
        let mut pollen = Vec::new();
        for (name, v) in [
            ("Alder", c.alder_pollen),
            ("Birch", c.birch_pollen),
            ("Grass", c.grass_pollen),
            ("Mugwort", c.mugwort_pollen),
            ("Olive", c.olive_pollen),
            ("Ragweed", c.ragweed_pollen),
        ] {
            if let Some(v) = v {
                pollen.push((name.to_string(), v));
            }
        }
        Ok(AirQuality {
            time: c.time.as_deref().and_then(parse_local),
            pm2_5: c.pm2_5,
            pm10: c.pm10,
            o3: c.ozone,
            no2: c.nitrogen_dioxide,
            so2: c.sulphur_dioxide,
            co: c.carbon_monoxide,
            european_aqi: c.european_aqi,
            us_aqi: c.us_aqi,
            pollen,
        })
    }
}

impl AirQuality {
    /// A short qualitative band for the gauge caption.
    pub fn aqi_band(&self) -> (&'static str, &'static str) {
        let aqi = self.european_aqi.or(self.us_aqi).unwrap_or(0.0);
        match aqi as u32 {
            0..=20 => ("Good", "Air is clean — get outside."),
            21..=40 => ("Fair", "Acceptable for most people."),
            41..=60 => ("Moderate", "Sensitive groups take care."),
            61..=80 => ("Poor", "Reduce prolonged outdoor effort."),
            81..=100 => ("Very poor", "Limit time outdoors."),
            _ => ("Extreme", "Stay indoors if you can."),
        }
    }
}
