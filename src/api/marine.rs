//! Marine forecast (waves / sea temperature). Returns empty data inland.

use serde::Deserialize;

use crate::api::{Api, Result};
use crate::model::Marine;

const URL: &str = "https://marine-api.open-meteo.com/v1/marine";

#[derive(Debug, Default, Deserialize)]
struct Raw {
    #[serde(default)]
    current: Option<RawCurrent>,
}

#[derive(Debug, Default, Deserialize)]
struct RawCurrent {
    wave_height: Option<f64>,
    wave_period: Option<f64>,
    wave_direction: Option<f64>,
    sea_surface_temperature: Option<f64>,
}

impl Api {
    pub async fn marine(&self, lat: f64, lon: f64) -> Result<Marine> {
        let params = vec![
            ("latitude", format!("{lat:.4}")),
            ("longitude", format!("{lon:.4}")),
            (
                "current",
                "wave_height,wave_period,wave_direction,sea_surface_temperature".into(),
            ),
            ("timezone", "auto".into()),
        ];
        let raw: Raw = self.get_json(URL, &params).await?;
        let c = raw.current.unwrap_or_default();
        Ok(Marine {
            wave_height: c.wave_height.filter(|v| *v > 0.0),
            wave_period: c.wave_period.filter(|v| *v > 0.0),
            wave_dir: c.wave_direction,
            sst: c.sea_surface_temperature,
        })
    }
}
