//! Open-Meteo forecast client: point forecasts, multi-location compare and the
//! gridded fields that drive the wind / rain views.

use serde::Deserialize;

use crate::api::{Api, ApiError, Result};
use crate::model::{CompareRow, Current, Day, Forecast, GeoPoint, Grid, Hour, Minute, parse_local};
use crate::wind::WindField;

const FORECAST_URL: &str = "https://api.open-meteo.com/v1/forecast";

const CURRENT_FIELDS: &str = "temperature_2m,relative_humidity_2m,apparent_temperature,is_day,\
precipitation,weather_code,cloud_cover,pressure_msl,surface_pressure,wind_speed_10m,\
wind_direction_10m,wind_gusts_10m,visibility";

const HOURLY_FIELDS: &str = "temperature_2m,apparent_temperature,relative_humidity_2m,\
precipitation_probability,precipitation,weather_code,cloud_cover,wind_speed_10m,\
wind_direction_10m,wind_gusts_10m,uv_index,dew_point_2m";

const DAILY_FIELDS: &str = "weather_code,temperature_2m_max,temperature_2m_min,sunrise,sunset,\
uv_index_max,precipitation_sum,precipitation_probability_max,wind_speed_10m_max,\
wind_gusts_10m_max,wind_direction_10m_dominant";

#[derive(Debug, Default, Clone, Deserialize)]
pub struct RawForecast {
    #[serde(default)]
    pub utc_offset_seconds: i64,
    #[serde(default)]
    pub timezone: String,
    #[serde(default)]
    pub current: Option<RawCurrent>,
    #[serde(default)]
    pub hourly: Option<RawHourly>,
    #[serde(default)]
    pub daily: Option<RawDaily>,
    #[serde(default, rename = "minutely_15")]
    pub minutely: Option<RawMinutely>,
}

#[derive(Debug, Default, Clone, Deserialize)]
pub struct RawCurrent {
    #[serde(default)]
    pub time: Option<String>,
    pub temperature_2m: Option<f64>,
    pub relative_humidity_2m: Option<f64>,
    pub apparent_temperature: Option<f64>,
    pub is_day: Option<f64>,
    pub precipitation: Option<f64>,
    pub weather_code: Option<f64>,
    pub cloud_cover: Option<f64>,
    pub pressure_msl: Option<f64>,
    pub surface_pressure: Option<f64>,
    pub wind_speed_10m: Option<f64>,
    pub wind_direction_10m: Option<f64>,
    pub wind_gusts_10m: Option<f64>,
    pub visibility: Option<f64>,
}

#[derive(Debug, Default, Clone, Deserialize)]
pub struct RawHourly {
    #[serde(default)]
    pub time: Vec<String>,
    #[serde(default)]
    pub temperature_2m: Vec<Option<f64>>,
    #[serde(default)]
    pub apparent_temperature: Vec<Option<f64>>,
    #[serde(default)]
    pub relative_humidity_2m: Vec<Option<f64>>,
    #[serde(default)]
    pub precipitation_probability: Vec<Option<f64>>,
    #[serde(default)]
    pub precipitation: Vec<Option<f64>>,
    #[serde(default)]
    pub weather_code: Vec<Option<f64>>,
    #[serde(default)]
    pub cloud_cover: Vec<Option<f64>>,
    #[serde(default)]
    pub wind_speed_10m: Vec<Option<f64>>,
    #[serde(default)]
    pub wind_direction_10m: Vec<Option<f64>>,
    #[serde(default)]
    pub wind_gusts_10m: Vec<Option<f64>>,
    #[serde(default)]
    pub uv_index: Vec<Option<f64>>,
    #[serde(default)]
    pub dew_point_2m: Vec<Option<f64>>,
}

#[derive(Debug, Default, Clone, Deserialize)]
pub struct RawDaily {
    #[serde(default)]
    pub time: Vec<String>,
    #[serde(default)]
    pub weather_code: Vec<Option<f64>>,
    #[serde(default)]
    pub temperature_2m_max: Vec<Option<f64>>,
    #[serde(default)]
    pub temperature_2m_min: Vec<Option<f64>>,
    #[serde(default)]
    pub sunrise: Vec<Option<String>>,
    #[serde(default)]
    pub sunset: Vec<Option<String>>,
    #[serde(default)]
    pub uv_index_max: Vec<Option<f64>>,
    #[serde(default)]
    pub precipitation_sum: Vec<Option<f64>>,
    #[serde(default)]
    pub precipitation_probability_max: Vec<Option<f64>>,
    #[serde(default)]
    pub wind_speed_10m_max: Vec<Option<f64>>,
    #[serde(default)]
    pub wind_gusts_10m_max: Vec<Option<f64>>,
    #[serde(default)]
    pub wind_direction_10m_dominant: Vec<Option<f64>>,
}

#[derive(Debug, Default, Clone, Deserialize)]
pub struct RawMinutely {
    #[serde(default)]
    pub time: Vec<String>,
    #[serde(default)]
    pub precipitation: Vec<Option<f64>>,
    #[serde(default)]
    pub precipitation_probability: Vec<Option<f64>>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum OneOrMany<T> {
    One(Box<T>),
    Many(Vec<T>),
}

fn f(v: &[Option<f64>], i: usize, default: f64) -> f64 {
    v.get(i).copied().flatten().unwrap_or(default)
}

fn code(v: &[Option<f64>], i: usize) -> u8 {
    f(v, i, 0.0).round().clamp(0.0, 255.0) as u8
}

impl Forecast {
    pub fn from_raw(raw: RawForecast) -> Self {
        let mut fc = Forecast {
            timezone: raw.timezone.clone(),
            utc_offset_seconds: raw.utc_offset_seconds,
            ..Default::default()
        };

        if let Some(c) = &raw.current {
            fc.current = Current {
                time: c.time.as_deref().and_then(parse_local),
                temp: c.temperature_2m.unwrap_or(f64::NAN),
                feels: c
                    .apparent_temperature
                    .unwrap_or(c.temperature_2m.unwrap_or(f64::NAN)),
                code: c.weather_code.unwrap_or(0.0).round() as u8,
                is_day: c.is_day.unwrap_or(1.0) > 0.5,
                humidity: c.relative_humidity_2m.unwrap_or(0.0),
                wind: c.wind_speed_10m.unwrap_or(0.0),
                dir: c.wind_direction_10m.unwrap_or(0.0),
                gust: c.wind_gusts_10m.unwrap_or(0.0),
                precip: c.precipitation.unwrap_or(0.0),
                cloud: c.cloud_cover.unwrap_or(0.0),
                pressure: c.pressure_msl.or(c.surface_pressure).unwrap_or(1013.0),
                visibility: c.visibility,
            };
        }

        if let Some(h) = &raw.hourly {
            fc.hours = h
                .time
                .iter()
                .enumerate()
                .filter_map(|(i, t)| {
                    Some(Hour {
                        time: parse_local(t)?,
                        temp: f(&h.temperature_2m, i, f64::NAN),
                        feels: f(
                            &h.apparent_temperature,
                            i,
                            f(&h.temperature_2m, i, f64::NAN),
                        ),
                        code: code(&h.weather_code, i),
                        precip_prob: f(&h.precipitation_probability, i, 0.0),
                        precip: f(&h.precipitation, i, 0.0),
                        wind: f(&h.wind_speed_10m, i, 0.0),
                        dir: f(&h.wind_direction_10m, i, 0.0),
                        gust: f(&h.wind_gusts_10m, i, 0.0),
                        uv: f(&h.uv_index, i, 0.0),
                        humidity: f(&h.relative_humidity_2m, i, 0.0),
                        dew: f(&h.dew_point_2m, i, f64::NAN),
                        cloud: f(&h.cloud_cover, i, 0.0),
                    })
                })
                .collect();
        }

        if let Some(d) = &raw.daily {
            fc.days = d
                .time
                .iter()
                .enumerate()
                .filter_map(|(i, t)| {
                    Some(Day {
                        date: chrono::NaiveDate::parse_from_str(t, "%Y-%m-%d").ok()?,
                        code: code(&d.weather_code, i),
                        hi: f(&d.temperature_2m_max, i, f64::NAN),
                        lo: f(&d.temperature_2m_min, i, f64::NAN),
                        sunrise: d
                            .sunrise
                            .get(i)
                            .and_then(|v| v.as_deref())
                            .and_then(parse_local),
                        sunset: d
                            .sunset
                            .get(i)
                            .and_then(|v| v.as_deref())
                            .and_then(parse_local),
                        precip: f(&d.precipitation_sum, i, 0.0),
                        prob: f(&d.precipitation_probability_max, i, 0.0),
                        uv: f(&d.uv_index_max, i, 0.0),
                        wind_max: f(&d.wind_speed_10m_max, i, 0.0),
                        gust_max: f(&d.wind_gusts_10m_max, i, 0.0),
                        dir: f(&d.wind_direction_10m_dominant, i, 0.0),
                    })
                })
                .collect();
        }

        if let Some(m) = &raw.minutely {
            fc.minutely = m
                .time
                .iter()
                .enumerate()
                .filter_map(|(i, t)| {
                    Some(Minute {
                        time: parse_local(t)?,
                        precip: f(&m.precipitation, i, 0.0),
                        prob: f(&m.precipitation_probability, i, 0.0),
                    })
                })
                .collect();
        }

        // Fall back to the nearest hour when `current` is unavailable.
        if fc.current.time.is_none() {
            if let Some(h) = fc.hours.first() {
                let (dir, speed) = (h.dir, h.wind);
                fc.current = Current {
                    time: Some(h.time),
                    temp: h.temp,
                    feels: h.feels,
                    code: h.code,
                    is_day: true,
                    humidity: h.humidity,
                    wind: speed,
                    dir,
                    gust: h.gust,
                    precip: h.precip,
                    cloud: h.cloud,
                    pressure: 1013.0,
                    visibility: None,
                };
            }
        }

        fc
    }
}

impl Api {
    pub async fn forecast(&self, point: &GeoPoint) -> Result<Forecast> {
        let params = vec![
            ("latitude", format!("{:.4}", point.lat)),
            ("longitude", format!("{:.4}", point.lon)),
            ("current", CURRENT_FIELDS.into()),
            ("hourly", HOURLY_FIELDS.into()),
            ("daily", DAILY_FIELDS.into()),
            (
                "minutely_15",
                "precipitation,precipitation_probability".into(),
            ),
            ("timezone", "auto".into()),
            ("past_days", "1".into()),
            ("forecast_days", "7".into()),
            ("wind_speed_unit", "kmh".into()),
        ];
        let raw: OneOrMany<RawForecast> = self.get_json(FORECAST_URL, &params).await?;
        let raw = match raw {
            OneOrMany::One(b) => *b,
            OneOrMany::Many(mut v) => {
                if v.is_empty() {
                    return Err(ApiError::Bad("empty forecast response".into()));
                }
                v.remove(0)
            }
        };
        Ok(Forecast::from_raw(raw))
    }

    /// Current conditions + today's high/low for several places in one call.
    pub async fn compare(&self, points: &[GeoPoint]) -> Result<Vec<CompareRow>> {
        if points.is_empty() {
            return Ok(Vec::new());
        }
        let lat = points
            .iter()
            .map(|p| format!("{:.4}", p.lat))
            .collect::<Vec<_>>()
            .join(",");
        let lon = points
            .iter()
            .map(|p| format!("{:.4}", p.lon))
            .collect::<Vec<_>>()
            .join(",");
        let params = vec![
            ("latitude", lat),
            ("longitude", lon),
            (
                "current",
                "temperature_2m,apparent_temperature,weather_code,wind_speed_10m,wind_direction_10m"
                    .into(),
            ),
            (
                "daily",
                "temperature_2m_max,temperature_2m_min,precipitation_probability_max".into(),
            ),
            ("timezone", "auto".into()),
            ("forecast_days", "1".into()),
            ("wind_speed_unit", "kmh".into()),
        ];
        let raw: OneOrMany<RawForecast> = self.get_json(FORECAST_URL, &params).await?;
        let raws = match raw {
            OneOrMany::One(b) => vec![*b],
            OneOrMany::Many(v) => v,
        };
        Ok(raws
            .into_iter()
            .enumerate()
            .filter_map(|(i, r)| {
                let point = points.get(i)?.clone();
                let fc = Forecast::from_raw(r);
                let today = fc.today();
                Some(CompareRow {
                    point,
                    temp: fc.current.temp,
                    feels: fc.current.feels,
                    code: fc.current.code,
                    wind: fc.current.wind,
                    dir: fc.current.dir,
                    hi: today.map(|d| d.hi).unwrap_or(f64::NAN),
                    lo: today.map(|d| d.lo).unwrap_or(f64::NAN),
                    prob: today.map(|d| d.prob).unwrap_or(0.0),
                })
            })
            .collect())
    }

    /// One gridded request powering both the wind map and the rain map.
    pub async fn grid(&self, lat: f64, lon: f64, nx: usize, ny: usize) -> Result<GridBundle> {
        // ~0.11° is Open-Meteo's native model spacing; finer requests just snap.
        let lat_step = 0.12;
        let lon_step = lat_step / (lat.to_radians().cos().abs().clamp(0.25, 1.0));
        let mut pts: Vec<(f64, f64)> = Vec::with_capacity(nx * ny);
        for j in 0..ny {
            for i in 0..nx {
                let dy = (j as f64) - (ny as f64 - 1.0) / 2.0;
                let dx = (i as f64) - (nx as f64 - 1.0) / 2.0;
                pts.push((lat + dy * lat_step, lon + dx * lon_step));
            }
        }

        let mut wind = WindField {
            nx,
            ny,
            lat_step,
            lon_step,
            center_lat: lat,
            center_lon: lon,
            u: vec![0.0; nx * ny],
            v: vec![0.0; nx * ny],
            valid: vec![false; nx * ny],
        };
        let mut precip = Grid {
            nx,
            ny,
            lat_step,
            lon_step,
            values: vec![0.0; nx * ny],
        };
        let mut prob = Grid {
            nx,
            ny,
            lat_step,
            lon_step,
            values: vec![0.0; nx * ny],
        };

        for (chunk_idx, chunk) in pts.chunks(150).enumerate() {
            let lat_q = chunk
                .iter()
                .map(|p| format!("{:.4}", p.0))
                .collect::<Vec<_>>()
                .join(",");
            let lon_q = chunk
                .iter()
                .map(|p| format!("{:.4}", p.1))
                .collect::<Vec<_>>()
                .join(",");
            let params = vec![
                ("latitude", lat_q),
                ("longitude", lon_q),
                ("current", "wind_speed_10m,wind_direction_10m".into()),
                ("hourly", "precipitation,precipitation_probability".into()),
                ("forecast_hours", "6".into()),
                ("timezone", "GMT".into()),
                ("wind_speed_unit", "kmh".into()),
            ];
            let raw: OneOrMany<RawForecast> = self.get_json(FORECAST_URL, &params).await?;
            let raws = match raw {
                OneOrMany::One(b) => vec![*b],
                OneOrMany::Many(v) => v,
            };
            if raws.len() < chunk.len() {
                return Err(ApiError::Bad(format!(
                    "grid chunk {chunk_idx}: {} points for {} cells",
                    raws.len(),
                    chunk.len()
                )));
            }
            for (k, r) in raws.into_iter().take(chunk.len()).enumerate() {
                let idx = chunk_idx * 150 + k;
                if idx >= nx * ny {
                    break;
                }
                let (speed, dir) = match &r.current {
                    Some(c) => (
                        c.wind_speed_10m.unwrap_or(0.0),
                        c.wind_direction_10m.unwrap_or(0.0),
                    ),
                    None => (0.0, 0.0),
                };
                let rad = dir.to_radians();
                wind.u[idx] = -speed * rad.sin();
                wind.v[idx] = -speed * rad.cos();
                wind.valid[idx] = true;

                if let Some(h) = &r.hourly {
                    let sum: f64 = h.precipitation.iter().map(|v| v.unwrap_or(0.0)).sum();
                    let maxp: f64 = h
                        .precipitation_probability
                        .iter()
                        .filter_map(|v| *v)
                        .fold(0.0, f64::max);
                    precip.values[idx] = sum;
                    prob.values[idx] = maxp;
                }
            }
        }
        precip.fill_gaps();
        prob.fill_gaps();
        Ok(GridBundle { wind, precip, prob })
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct GridBundle {
    pub wind: WindField,
    pub precip: Grid,
    pub prob: Grid,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_minimal_payload() {
        let json = r#"{
            "utc_offset_seconds": 28800,
            "timezone": "Asia/Manila",
            "current": {"time":"2026-12-16T13:00","temperature_2m":29.4,"apparent_temperature":33.1,
                        "relative_humidity_2m":71,"weather_code":2,"wind_speed_10m":12.5,
                        "wind_direction_10m":95,"is_day":1,"precipitation":0.0},
            "hourly": {"time":["2026-12-16T13:00","2026-12-16T14:00"],"temperature_2m":[29.4,null],
                       "weather_code":[2,3],"precipitation_probability":[10,20],
                       "precipitation":[0.0,0.4],"wind_speed_10m":[12.5,14.0],
                       "wind_direction_10m":[95,100]},
            "daily": {"time":["2026-12-16"],"weather_code":[2],"temperature_2m_max":[31.2],
                      "temperature_2m_min":[24.8],"sunrise":["2026-12-16T06:12"],
                      "sunset":["2026-12-16T17:31"],"precipitation_probability_max":[40]}
        }"#;
        let raw: OneOrMany<RawForecast> = serde_json::from_str(json).unwrap();
        let fc = match raw {
            OneOrMany::One(b) => Forecast::from_raw(*b),
            OneOrMany::Many(_) => panic!("expected a single object"),
        };
        assert_eq!(fc.current.temp, 29.4);
        assert_eq!(fc.hours.len(), 2);
        assert_eq!(fc.hours[1].code, 3);
        assert!(fc.hours[1].temp.is_nan());
        assert_eq!(fc.days[0].hi, 31.2);
        assert_eq!(
            fc.days[0].sunset.unwrap().to_string(),
            "2026-12-16 17:31:00"
        );
        assert_eq!(fc.timezone, "Asia/Manila");
    }

    #[test]
    fn parses_multi_point_payload() {
        let json = r#"[{"current":{"temperature_2m":1.0}},{"current":{"temperature_2m":2.0}}]"#;
        let raw: OneOrMany<RawForecast> = serde_json::from_str(json).unwrap();
        match raw {
            OneOrMany::Many(v) => assert_eq!(v.len(), 2),
            OneOrMany::One(_) => panic!("expected an array"),
        }
    }
}
