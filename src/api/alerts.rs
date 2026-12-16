//! Weather alerts. Open-Meteo has no alerts product, so this is best-effort:
//! NWS covers the US, everything else reports "no alert source" and the UI
//! simply hides the banner. See ROADMAP.md for MeteoAlarm/other coverage.

use serde::Deserialize;

use crate::api::{Api, Result};
use crate::model::Alert;

const NWS_URL: &str = "https://api.weather.gov/alerts/active";

#[derive(Debug, Deserialize)]
struct FeatureCollection {
    #[serde(default)]
    features: Vec<Feature>,
}

#[derive(Debug, Deserialize)]
struct Feature {
    #[serde(default)]
    properties: Props,
}

#[derive(Debug, Default, Deserialize)]
struct Props {
    #[serde(default)]
    event: Option<String>,
    #[serde(default)]
    severity: Option<String>,
    #[serde(default)]
    headline: Option<String>,
    #[serde(default)]
    area_desc: Option<String>,
}

impl Api {
    pub async fn alerts(
        &self,
        lat: f64,
        lon: f64,
        country_code: Option<&str>,
    ) -> Result<Vec<Alert>> {
        if country_code != Some("US") {
            return Ok(Vec::new());
        }
        let params = vec![("point", format!("{lat:.4},{lon:.4}"))];
        let fc: FeatureCollection = self.get_json(NWS_URL, &params).await?;
        Ok(fc
            .features
            .into_iter()
            .filter_map(|f| {
                let event = f.properties.event?;
                if event.is_empty() {
                    return None;
                }
                Some(Alert {
                    event,
                    severity: f.properties.severity.unwrap_or_else(|| "Unknown".into()),
                    headline: f.properties.headline,
                    area: f.properties.area_desc,
                })
            })
            .take(3)
            .collect())
    }
}
