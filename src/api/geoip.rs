//! Keyless IP geolocation with a small provider chain. Browsers get location
//! from a mix of signals; a CLI has to settle for IP, so we try three providers
//! and take the first that answers in a usable way.

use serde_json::Value;

use crate::api::{Api, Result};
use crate::model::GeoPoint;

pub struct IpProvider {
    pub url: &'static str,
}

pub const PROVIDERS: &[IpProvider] = &[
    IpProvider {
        url: "https://ipapi.co/json/",
    },
    IpProvider {
        url: "https://ipwho.is/",
    },
    IpProvider {
        url: "http://ip-api.com/json/",
    },
];

fn field(v: &Value, keys: &[&str]) -> Option<String> {
    keys.iter()
        .find_map(|k| v.get(*k).and_then(|x| x.as_str()).map(str::to_string))
}

fn num(v: &Value, keys: &[&str]) -> Option<f64> {
    keys.iter().find_map(|k| {
        v.get(*k).and_then(|x| {
            x.as_f64()
                .or_else(|| x.as_str().and_then(|s| s.parse::<f64>().ok()))
        })
    })
}

fn parse(v: &Value) -> Option<GeoPoint> {
    // Each provider signals failure differently.
    if v.get("success").and_then(Value::as_bool) == Some(false) {
        return None;
    }
    if v.get("status").and_then(Value::as_str) == Some("fail") {
        return None;
    }
    if v.get("error").is_some() {
        return None;
    }
    let lat = num(v, &["latitude", "lat"])?;
    let lon = num(v, &["longitude", "lon"])?;
    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        return None;
    }
    let name = field(v, &["city", "region", "regionName"]).filter(|s| !s.is_empty())?;
    Some(GeoPoint {
        name,
        admin1: field(v, &["region", "regionName"]).filter(|s| !s.is_empty()),
        country: field(v, &["country_name", "country"]).filter(|s| !s.is_empty()),
        country_code: field(v, &["country_code", "countryCode"]).filter(|s| !s.is_empty()),
        lat,
        lon,
        timezone: field(v, &["timezone"]),
        utc_offset_seconds: 0,
    })
}

impl Api {
    pub async fn locate_by_ip(&self) -> Result<GeoPoint> {
        let mut last = String::from("no provider answered");
        for p in PROVIDERS {
            match self.get_json::<Value>(p.url, &[]).await {
                Ok(v) => match parse(&v) {
                    Some(geo) => return Ok(geo),
                    None => last = format!("{}: unusable payload", p.url),
                },
                Err(e) => last = format!("{e}"),
            }
        }
        Err(crate::api::ApiError::Bad(last))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ipapi_shape() {
        let v: Value = serde_json::from_str(
            r#"{"ip":"1.2.3.4","city":"Bagong Silangan","region":"Metro Manila",
                "country_name":"Philippines","country_code":"PH","latitude":14.7,
                "longitude":121.1,"timezone":"Asia/Manila"}"#,
        )
        .unwrap();
        let p = parse(&v).unwrap();
        assert_eq!(p.name, "Bagong Silangan");
        assert_eq!(p.country_code.as_deref(), Some("PH"));
        assert_eq!(p.lat, 14.7);
    }

    #[test]
    fn parses_ipapi_io_style_and_rejects_errors() {
        let ok: Value = serde_json::from_str(
            r#"{"success":true,"city":"Cebu","region":"Central Visayas",
                "country":"Philippines","country_code":"PH","latitude":"10.3","longitude":"123.9"}"#,
        )
        .unwrap();
        assert_eq!(parse(&ok).unwrap().name, "Cebu");

        let bad: Value =
            serde_json::from_str(r#"{"success":false,"message":"rate limited"}"#).unwrap();
        assert!(parse(&bad).is_none());

        let short: Value = serde_json::from_str(r#"{"status":"fail"}"#).unwrap();
        assert!(parse(&short).is_none());
    }
}
