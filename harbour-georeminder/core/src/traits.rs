use serde::{Deserialize, Serialize};

pub use crate::clock::{Clock, FakeClock, SystemClock};
use crate::{
    events::Event,
    history::HistoryEntry,
    model::{Point, Reminder},
    Result,
};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct LocationSample {
    pub lat: f64,
    pub lon: f64,
    pub accuracy_m: Option<f32>,
}

impl LocationSample {
    pub fn new(lat: f64, lon: f64, accuracy_m: Option<f32>) -> Self {
        Self {
            lat,
            lon,
            accuracy_m,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GpsState {
    On,
    #[default]
    Off,
    NoPermission,
}

pub trait LocationSource {
    fn sample(&self) -> Result<LocationSample>;
    fn gps_state(&self) -> GpsState;
}

#[derive(Clone, Debug)]
pub struct FixedLocationSource {
    pub sample: LocationSample,
    pub gps_state: GpsState,
}

impl FixedLocationSource {
    pub fn new(sample: LocationSample, gps_state: GpsState) -> Self {
        Self { sample, gps_state }
    }
}

impl LocationSource for FixedLocationSource {
    fn sample(&self) -> Result<LocationSample> {
        Ok(self.sample)
    }

    fn gps_state(&self) -> GpsState {
        self.gps_state
    }
}

pub trait Store {
    fn load_points(&self) -> Result<Vec<Point>>;
    fn save_points(&self, points: &[Point]) -> Result<()>;
    fn load_reminders(&self) -> Result<Vec<Reminder>>;
    fn save_reminders(&self, reminders: &[Reminder]) -> Result<()>;
    fn load_history(&self) -> Result<Vec<HistoryEntry>>;
    fn save_history(&self, entries: &[HistoryEntry]) -> Result<()>;
}

pub trait Notifier {
    fn notify(&self, event: &Event);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_location_source_returns_sample_and_gps_state() {
        let sample = LocationSample::new(46.6247, 7.9916, Some(12.5));
        let source = FixedLocationSource::new(sample, GpsState::Off);

        assert_eq!(source.sample().unwrap(), sample);
        assert_eq!(source.gps_state(), GpsState::Off);
    }

    #[test]
    fn location_sample_json_roundtrip() {
        let sample = LocationSample::new(46.6247, 7.9916, None);
        let json = serde_json::to_string(&sample).unwrap();
        let back: LocationSample = serde_json::from_str(&json).unwrap();
        assert_eq!(sample, back);
    }

    #[test]
    fn notifier_receives_events() {
        use std::cell::RefCell;

        struct RecordingNotifier {
            seen: RefCell<Vec<Event>>,
        }

        impl Notifier for RecordingNotifier {
            fn notify(&self, event: &Event) {
                self.seen.borrow_mut().push(event.clone());
            }
        }

        let notifier = RecordingNotifier {
            seen: RefCell::new(Vec::new()),
        };
        notifier.notify(&Event::GpsOff);
        assert_eq!(notifier.seen.borrow().as_slice(), &[Event::GpsOff]);
    }
}
