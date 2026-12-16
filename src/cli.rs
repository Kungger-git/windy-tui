//! Command-line surface. Everything here is optional; bare `windy-tui` opens
//! the TUI at your current location.

use clap::{Parser, ValueEnum};

use crate::model::Units;

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum ViewArg {
    Current,
    Hourly,
    Daily,
    Wind,
    Rain,
    Air,
    Compare,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub enum UnitsArg {
    Metric,
    Imperial,
}

impl From<UnitsArg> for Units {
    fn from(v: UnitsArg) -> Self {
        match v {
            UnitsArg::Metric => Units::Metric,
            UnitsArg::Imperial => Units::Imperial,
        }
    }
}

#[derive(Debug, Clone, Parser)]
#[command(
    name = "windy-tui",
    version,
    about = "A minimal, beautiful terminal weather app inspired by windy.com",
    long_about = None
)]
pub struct Cli {
    /// Latitude to use instead of IP geolocation.
    #[arg(long, value_name = "DEG")]
    pub lat: Option<f64>,

    /// Longitude to use instead of IP geolocation.
    #[arg(long, value_name = "DEG")]
    pub lon: Option<f64>,

    /// Start at a named place, e.g. --city "Cebu".
    #[arg(long, value_name = "NAME")]
    pub city: Option<String>,

    /// Unit system (defaults to config, then metric).
    #[arg(long, value_enum, value_name = "SYSTEM")]
    pub units: Option<UnitsArg>,

    /// Start on a specific view.
    #[arg(long, value_enum, value_name = "VIEW")]
    pub view: Option<ViewArg>,

    /// Fetch once and print a JSON snapshot, then exit.
    #[arg(long)]
    pub json: bool,

    /// Never touch the network; render whatever is cached.
    #[arg(long)]
    pub offline: bool,
}

impl Cli {
    #[cfg(test)]
    pub fn has_coords(&self) -> bool {
        self.lat.is_some() && self.lon.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn parses_coords_and_flags() {
        let cli = Cli::parse_from(["windy-tui", "--lat", "14.6", "--lon", "121.0", "--json"]);
        assert!(cli.has_coords());
        assert!(cli.json);
        assert_eq!(cli.lat, Some(14.6));
    }
}
