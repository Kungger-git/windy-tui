//! Canonical domain types. Everything here is metric; `Units` converts for display.

use chrono::{NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct GeoPoint {
    pub name: String,
    #[serde(default)]
    pub admin1: Option<String>,
    #[serde(default)]
    pub country: Option<String>,
    #[serde(default)]
    pub country_code: Option<String>,
    pub lat: f64,
    pub lon: f64,
    #[serde(default)]
    pub timezone: Option<String>,
    #[serde(default)]
    pub utc_offset_seconds: i64,
}

impl GeoPoint {
    pub fn label(&self) -> String {
        match (&self.country, &self.country_code) {
            (Some(c), _) if !c.is_empty() => format!("{}, {}", self.name, c),
            (_, Some(cc)) if cc != "Unknown" => format!("{}, {}", self.name, cc),
            _ => self.name.clone(),
        }
    }

    /// Coarse key used to tag in-flight fetches with the location they belong to.
    pub fn key(&self) -> String {
        format!("{:.3},{:.3}", self.lat, self.lon)
    }
}

// ---------------------------------------------------------------------------
// Weather codes (WMO 4677)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct Weather {
    pub label: &'static str,
    pub icon: &'static str,
}

pub fn weather(code: u8) -> Weather {
    use Weather as W;
    match code {
        0 => W {
            label: "Clear sky",
            icon: "☀",
        },
        1 => W {
            label: "Mainly clear",
            icon: "☀",
        },
        2 => W {
            label: "Partly cloudy",
            icon: "☁",
        },
        3 => W {
            label: "Overcast",
            icon: "☁",
        },
        45 | 48 => W {
            label: "Fog",
            icon: "≡",
        },
        51 => W {
            label: "Light drizzle",
            icon: "☂",
        },
        53 => W {
            label: "Drizzle",
            icon: "☂",
        },
        55 => W {
            label: "Dense drizzle",
            icon: "☂",
        },
        56 | 57 => W {
            label: "Freezing drizzle",
            icon: "❄",
        },
        61 => W {
            label: "Light rain",
            icon: "☂",
        },
        63 => W {
            label: "Rain",
            icon: "☂",
        },
        65 => W {
            label: "Heavy rain",
            icon: "☂",
        },
        66 | 67 => W {
            label: "Freezing rain",
            icon: "❄",
        },
        71 => W {
            label: "Light snow",
            icon: "❄",
        },
        73 => W {
            label: "Snow",
            icon: "❄",
        },
        75 => W {
            label: "Heavy snow",
            icon: "❄",
        },
        77 => W {
            label: "Snow grains",
            icon: "❄",
        },
        80 => W {
            label: "Light showers",
            icon: "☂",
        },
        81 => W {
            label: "Showers",
            icon: "☂",
        },
        82 => W {
            label: "Violent showers",
            icon: "☂",
        },
        85 | 86 => W {
            label: "Snow showers",
            icon: "❄",
        },
        95 => W {
            label: "Thunderstorm",
            icon: "⚡",
        },
        96 | 99 => W {
            label: "Storm with hail",
            icon: "⚡",
        },
        _ => W {
            label: "Unknown",
            icon: "·",
        },
    }
}

pub fn cardinal(deg: f64) -> &'static str {
    const NAMES: [&str; 8] = ["N", "NE", "E", "SE", "S", "SW", "W", "NW"];
    let d = deg.rem_euclid(360.0);
    NAMES[(((d + 22.5) / 45.0) as usize) % 8]
}

/// Arrow pointing *where the wind is going* (meteorological direction is "from").
pub fn wind_arrow(deg: f64) -> &'static str {
    const ARROWS: [&str; 8] = ["↑", "↗", "→", "↘", "↓", "↙", "←", "↖"];
    let d = (deg + 180.0).rem_euclid(360.0);
    ARROWS[(((d + 22.5) / 45.0) as usize) % 8]
}

// ---------------------------------------------------------------------------
// Forecast
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Current {
    pub time: Option<NaiveDateTime>,
    pub temp: f64,
    pub feels: f64,
    pub code: u8,
    pub is_day: bool,
    pub humidity: f64,
    pub wind: f64,
    pub dir: f64,
    pub gust: f64,
    pub precip: f64,
    pub cloud: f64,
    pub pressure: f64,
    pub visibility: Option<f64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Hour {
    pub time: NaiveDateTime,
    pub temp: f64,
    pub feels: f64,
    pub code: u8,
    pub precip_prob: f64,
    pub precip: f64,
    pub wind: f64,
    pub dir: f64,
    pub gust: f64,
    pub uv: f64,
    pub humidity: f64,
    pub dew: f64,
    pub cloud: f64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Day {
    pub date: NaiveDate,
    pub code: u8,
    pub hi: f64,
    pub lo: f64,
    pub sunrise: Option<NaiveDateTime>,
    pub sunset: Option<NaiveDateTime>,
    pub precip: f64,
    pub prob: f64,
    pub uv: f64,
    pub wind_max: f64,
    pub gust_max: f64,
    pub dir: f64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Minute {
    pub time: NaiveDateTime,
    pub precip: f64,
    pub prob: f64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Forecast {
    pub timezone: String,
    pub utc_offset_seconds: i64,
    pub current: Current,
    pub hours: Vec<Hour>,
    pub days: Vec<Day>,
    pub minutely: Vec<Minute>,
}

impl Forecast {
    /// The day matching local wall-clock today. We request one past day for
    /// hourly context, so `days[0]` is *yesterday* and must not be used.
    pub fn today(&self) -> Option<&Day> {
        let now =
            chrono::Utc::now().naive_utc() + chrono::Duration::seconds(self.utc_offset_seconds);
        let date = now.date();
        self.days
            .iter()
            .find(|d| d.date == date)
            .or_else(|| self.days.first())
    }
}

// ---------------------------------------------------------------------------
// Air quality / marine / alerts
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AirQuality {
    pub time: Option<NaiveDateTime>,
    pub pm2_5: Option<f64>,
    pub pm10: Option<f64>,
    pub o3: Option<f64>,
    pub no2: Option<f64>,
    pub so2: Option<f64>,
    pub co: Option<f64>,
    pub european_aqi: Option<f64>,
    pub us_aqi: Option<f64>,
    pub pollen: Vec<(String, f64)>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Marine {
    pub wave_height: Option<f64>,
    pub wave_period: Option<f64>,
    pub wave_dir: Option<f64>,
    pub sst: Option<f64>,
}

impl Marine {
    pub fn is_empty(&self) -> bool {
        self.wave_height.is_none() && self.sst.is_none()
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Alert {
    pub event: String,
    pub severity: String,
    pub headline: Option<String>,
    pub area: Option<String>,
}

// ---------------------------------------------------------------------------
// Scalar grid (rain map)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Grid {
    pub nx: usize,
    pub ny: usize,
    pub lat_step: f64,
    pub lon_step: f64,
    pub values: Vec<f64>,
}

impl Grid {
    pub fn at(&self, ix: usize, iy: usize) -> f64 {
        self.values.get(iy * self.nx + ix).copied().unwrap_or(0.0)
    }

    pub fn max(&self) -> f64 {
        self.values
            .iter()
            .copied()
            .filter(|v| v.is_finite())
            .fold(0.0, f64::max)
    }

    /// Sanitise and apply one gentle 3x3 pass so coarse model cells read as a
    /// smooth field rather than a checkerboard.
    pub fn fill_gaps(&mut self) {
        let (nx, ny) = (self.nx, self.ny);
        if nx < 3 || ny < 3 {
            for v in &mut self.values {
                if !v.is_finite() {
                    *v = 0.0;
                }
            }
            return;
        }
        let mut out = self.values.clone();
        for j in 0..ny {
            for i in 0..nx {
                let mut acc = 0.0;
                let mut w = 0.0;
                for dj in -1isize..=1 {
                    for di in -1isize..=1 {
                        let x = i as isize + di;
                        let y = j as isize + dj;
                        if x < 0 || y < 0 || x >= nx as isize || y >= ny as isize {
                            continue;
                        }
                        let weight = if di == 0 && dj == 0 { 4.0 } else { 1.0 };
                        let v = self.at(x as usize, y as usize);
                        if v.is_finite() {
                            acc += v * weight;
                            w += weight;
                        }
                    }
                }
                out[j * nx + i] = if w > 0.0 { acc / w } else { 0.0 };
            }
        }
        self.values = out;
    }
}

// ---------------------------------------------------------------------------
// Multi-location
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CompareRow {
    pub point: GeoPoint,
    pub temp: f64,
    pub feels: f64,
    pub code: u8,
    pub wind: f64,
    pub dir: f64,
    pub hi: f64,
    pub lo: f64,
    pub prob: f64,
}

// ---------------------------------------------------------------------------
// Units
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Units {
    #[default]
    Metric,
    Imperial,
}

impl Units {
    pub fn toggle(self) -> Self {
        match self {
            Units::Metric => Units::Imperial,
            Units::Imperial => Units::Metric,
        }
    }

    pub fn temp_unit(self) -> &'static str {
        match self {
            Units::Metric => "°C",
            Units::Imperial => "°F",
        }
    }

    pub fn wind_unit(self) -> &'static str {
        match self {
            Units::Metric => "km/h",
            Units::Imperial => "mph",
        }
    }

    pub fn precip_unit(self) -> &'static str {
        match self {
            Units::Metric => "mm",
            Units::Imperial => "in",
        }
    }

    pub fn pressure_unit(self) -> &'static str {
        match self {
            Units::Metric => "hPa",
            Units::Imperial => "inHg",
        }
    }

    pub fn temp(self, celsius: f64) -> f64 {
        match self {
            Units::Metric => celsius,
            Units::Imperial => celsius * 9.0 / 5.0 + 32.0,
        }
    }

    pub fn wind(self, kmh: f64) -> f64 {
        match self {
            Units::Metric => kmh,
            Units::Imperial => kmh * 0.621_371,
        }
    }

    pub fn precip(self, mm: f64) -> f64 {
        match self {
            Units::Metric => mm,
            Units::Imperial => mm / 25.4,
        }
    }

    pub fn pressure(self, hpa: f64) -> f64 {
        match self {
            Units::Metric => hpa,
            Units::Imperial => hpa * 0.029_53,
        }
    }

    pub fn fmt_temp(self, celsius: f64) -> String {
        format!("{:.0}°", self.temp(celsius))
    }

    pub fn fmt_wind(self, kmh: f64) -> String {
        format!("{:.0} {}", self.wind(kmh), self.wind_unit())
    }

    pub fn fmt_precip(self, mm: f64) -> String {
        if self == Units::Metric {
            format!("{:.1} mm", mm)
        } else {
            format!("{:.2} {}", self.precip(mm), self.precip_unit())
        }
    }

    pub fn fmt_pressure(self, hpa: f64) -> String {
        if self == Units::Metric {
            format!("{:.0} {}", hpa, self.pressure_unit())
        } else {
            format!("{:.2} {}", self.pressure(hpa), self.pressure_unit())
        }
    }

    pub fn fmt_visibility(self, meters: Option<f64>) -> String {
        match meters {
            None => "—".into(),
            Some(m) if self == Units::Metric => {
                if m >= 10_000.0 {
                    format!("{:.0} km", m / 1000.0)
                } else {
                    format!("{:.1} km", m / 1000.0)
                }
            }
            Some(m) => format!("{:.1} mi", m / 1609.344),
        }
    }
}

// ---------------------------------------------------------------------------
// Moon phase (local, no network)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct Moon {
    /// 0.0 = new, 0.5 = full
    pub phase: f64,
    pub glyph: &'static str,
    pub name: &'static str,
    pub illumination: f64,
}

pub fn moon_phase(date: NaiveDate) -> Moon {
    // Days since the new moon of 2000-01-06 18:14 UTC.
    let days = date.and_hms_opt(12, 0, 0).unwrap().and_utc().timestamp() as f64 / 86_400.0;
    let synodic = 29.530_588_853;
    let phase = ((days - 10_751.759_722_222) / synodic).rem_euclid(1.0);
    let distance = (phase - 0.5).abs();
    let illumination = (1.0 - distance * 2.0) * 100.0;
    let steps: [(&str, &str); 8] = [
        ("○", "New"),
        ("◔", "Waxing crescent"),
        ("◑", "First quarter"),
        ("◕", "Waxing gibbous"),
        ("●", "Full"),
        ("◕", "Waning gibbous"),
        ("◑", "Last quarter"),
        ("◔", "Waning crescent"),
    ];
    let idx = ((phase * 8.0 + 0.5) as usize) % 8;
    Moon {
        phase,
        glyph: steps[idx].0,
        name: steps[idx].1,
        illumination: illumination.max(0.0),
    }
}

pub fn parse_local(s: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M")
        .ok()
        .or_else(|| {
            NaiveDate::parse_from_str(s, "%Y-%m-%d")
                .ok()
                .and_then(|d| d.and_hms_opt(0, 0, 0))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_round_trip() {
        assert!((Units::Imperial.temp(0.0) - 32.0).abs() < 1e-9);
        assert!((Units::Imperial.temp(100.0) - 212.0).abs() < 1e-9);
        assert!((Units::Imperial.wind(100.0) - 62.1371).abs() < 1e-3);
        assert_eq!(Units::Metric.toggle(), Units::Imperial);
    }

    #[test]
    fn arrows_and_cardinals() {
        assert_eq!(cardinal(0.0), "N");
        assert_eq!(cardinal(350.0), "N");
        assert_eq!(cardinal(90.0), "E");
        assert_eq!(wind_arrow(0.0), "↓"); // from the north blows south
        assert_eq!(wind_arrow(90.0), "←"); // from the east blows west
    }

    #[test]
    fn weather_codes_are_stable() {
        assert_eq!(weather(0).icon, "☀");
        assert_eq!(weather(66).label, "Freezing rain");
        assert_eq!(weather(200).label, "Unknown");
    }

    #[test]
    fn moon_cycles() {
        let m = moon_phase(NaiveDate::from_ymd_opt(2026, 12, 16).unwrap());
        assert!((0.0..=1.0).contains(&m.phase));
        assert!(m.illumination <= 100.0);
    }
}
