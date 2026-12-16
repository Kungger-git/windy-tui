pub mod air;
pub mod alerts;
pub mod forecast;
pub mod geocode;
pub mod geoip;
pub mod marine;

use std::time::Duration;

use serde::de::DeserializeOwned;

pub const USER_AGENT: &str = concat!(
    "windy-tui/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/Kungger-git/windy-tui)"
);

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("{0}")]
    Net(#[from] reqwest::Error),
    #[error("{0}")]
    Bad(String),
}

pub type Result<T> = std::result::Result<T, ApiError>;

/// Boxed error used by the custom DNS resolver.
pub type BoxError = Box<dyn std::error::Error + Send + Sync>;

/// A result tagged with the location key it was requested for, so that a slow
/// response for a location you already navigated away from can be discarded.
#[derive(Debug, Clone)]
pub struct Resp<T> {
    pub key: String,
    pub at: i64,
    pub result: std::result::Result<T, String>,
}

impl<T> Resp<T> {
    pub fn ok(key: String, at: i64, value: T) -> Self {
        Self {
            key,
            at,
            result: Ok(value),
        }
    }

    pub fn err(key: String, at: i64, err: impl std::fmt::Display) -> Self {
        Self {
            key,
            at,
            result: Err(err.to_string()),
        }
    }
}

#[derive(Clone)]
pub struct Api {
    client: reqwest::Client,
}

impl Api {
    pub fn new() -> Self {
        let builder = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            // Grid requests can be chunky; DNS is already guarded by net.rs.
            .timeout(Duration::from_secs(30))
            .connect_timeout(Duration::from_secs(12))
            .tcp_nodelay(true)
            .pool_idle_timeout(Duration::from_secs(90));
        let client = crate::net::configure(builder).build().unwrap_or_default();
        Self { client }
    }

    pub(crate) async fn get_json<T: DeserializeOwned>(
        &self,
        url: &str,
        params: &[(&str, String)],
    ) -> Result<T> {
        let resp = self.client.get(url).query(params).send().await?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            let snippet: String = body.chars().take(160).collect();
            return Err(ApiError::Bad(format!("{status}: {snippet}")));
        }
        Ok(resp.json::<T>().await?)
    }
}

impl Default for Api {
    fn default() -> Self {
        Self::new()
    }
}

pub fn now_epoch() -> i64 {
    chrono::Utc::now().timestamp()
}
