use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::{model::RadiusMeters, CoreError, Result};

pub const KEY_POLL_INTERVAL: &str = "poll_interval_secs";
pub const KEY_WARN_GPS_OFF: &str = "warn_gps_off";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PollInterval {
    S1,
    S5,
    #[default]
    S30,
    S60,
    S120,
}

impl PollInterval {
    pub fn secs(self) -> u32 {
        match self {
            PollInterval::S1 => 1,
            PollInterval::S5 => 5,
            PollInterval::S30 => 30,
            PollInterval::S60 => 60,
            PollInterval::S120 => 120,
        }
    }

    /// Safety margin for coarser sampling: the slower we poll, the wider
    /// the zone, so a crossing is still caught between two samples.
    pub fn radius_multiplier(self) -> f64 {
        match self {
            PollInterval::S1 => 1.0,
            PollInterval::S5 => 1.0,
            PollInterval::S30 => 1.5,
            PollInterval::S60 => 2.0,
            PollInterval::S120 => 3.0,
        }
    }

    fn from_secs_text(text: &str) -> Result<Self> {
        match text.trim() {
            "1" => Ok(PollInterval::S1),
            "5" => Ok(PollInterval::S5),
            "30" => Ok(PollInterval::S30),
            "60" => Ok(PollInterval::S60),
            "120" => Ok(PollInterval::S120),
            _ => Err(CoreError::new("unsupported poll interval")),
        }
    }
}

pub fn effective_radius(base: RadiusMeters, poll: PollInterval) -> u32 {
    (f64::from(base.get()) * poll.radius_multiplier()).round() as u32
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub poll_interval: PollInterval,
    pub warn_gps_off: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            poll_interval: PollInterval::default(),
            warn_gps_off: true,
        }
    }
}

impl Settings {
    /// Missing keys fall back to defaults; a present but invalid value is an error.
    pub fn from_map(values: &HashMap<String, String>) -> Result<Self> {
        let mut settings = Settings::default();

        if let Some(text) = values.get(KEY_POLL_INTERVAL) {
            settings.poll_interval = PollInterval::from_secs_text(text)?;
        }

        if let Some(text) = values.get(KEY_WARN_GPS_OFF) {
            settings.warn_gps_off = match text.trim() {
                "true" => true,
                "false" => false,
                _ => return Err(CoreError::new("invalid boolean setting")),
            };
        }

        Ok(settings)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(entries: &[(&str, &str)]) -> HashMap<String, String> {
        entries
            .iter()
            .map(|(key, value)| ((*key).to_string(), (*value).to_string()))
            .collect()
    }

    #[test]
    fn default_poll_interval_is_thirty_secs() {
        assert_eq!(PollInterval::default(), PollInterval::S30);
        assert_eq!(PollInterval::default().secs(), 30);
    }

    #[test]
    fn poll_interval_values_are_exhaustive() {
        assert_eq!(PollInterval::S1.secs(), 1);
        assert_eq!(PollInterval::S5.secs(), 5);
        assert_eq!(PollInterval::S30.secs(), 30);
        assert_eq!(PollInterval::S60.secs(), 60);
        assert_eq!(PollInterval::S120.secs(), 120);
    }

    #[test]
    fn radius_multipliers_are_exhaustive() {
        assert_eq!(PollInterval::S1.radius_multiplier(), 1.0);
        assert_eq!(PollInterval::S5.radius_multiplier(), 1.0);
        assert_eq!(PollInterval::S30.radius_multiplier(), 1.5);
        assert_eq!(PollInterval::S60.radius_multiplier(), 2.0);
        assert_eq!(PollInterval::S120.radius_multiplier(), 3.0);
    }

    #[test]
    fn effective_radius_table_for_default_base() {
        let base = RadiusMeters::default();
        assert_eq!(effective_radius(base, PollInterval::S1), 150);
        assert_eq!(effective_radius(base, PollInterval::S5), 150);
        assert_eq!(effective_radius(base, PollInterval::S30), 225);
        assert_eq!(effective_radius(base, PollInterval::S60), 300);
        assert_eq!(effective_radius(base, PollInterval::S120), 450);
    }

    #[test]
    fn effective_radius_rounds_fractional_result() {
        let base = RadiusMeters::new(151).unwrap();
        assert_eq!(effective_radius(base, PollInterval::S30), 227);
    }

    #[test]
    fn defaults_are_thirty_secs_and_warn_gps_on() {
        assert_eq!(
            Settings::default(),
            Settings {
                poll_interval: PollInterval::S30,
                warn_gps_off: true,
            }
        );
    }

    #[test]
    fn missing_keys_use_defaults() {
        let settings = Settings::from_map(&map(&[("other_key", "value")])).unwrap();
        assert_eq!(settings, Settings::default());
    }

    #[test]
    fn valid_settings_are_parsed() {
        let settings = Settings::from_map(&map(&[
            (KEY_POLL_INTERVAL, "30"),
            (KEY_WARN_GPS_OFF, "false"),
        ]))
        .unwrap();
        assert_eq!(settings.poll_interval, PollInterval::S30);
        assert!(!settings.warn_gps_off);
    }

    #[test]
    fn invalid_poll_interval_is_an_error() {
        let error = Settings::from_map(&map(&[(KEY_POLL_INTERVAL, "7")])).unwrap_err();
        assert_eq!(error.message(), "unsupported poll interval");
    }

    #[test]
    fn invalid_boolean_is_an_error() {
        let error = Settings::from_map(&map(&[(KEY_WARN_GPS_OFF, "maybe")])).unwrap_err();
        assert_eq!(error.message(), "invalid boolean setting");
    }

    #[test]
    fn settings_json_roundtrip() {
        let settings = Settings {
            poll_interval: PollInterval::S60,
            warn_gps_off: false,
        };
        let value = serde_json::to_value(settings).unwrap();
        assert_eq!(value["poll_interval"].as_str(), Some("s60"));
        let back: Settings = serde_json::from_value(value).unwrap();
        assert_eq!(settings, back);
    }
}
