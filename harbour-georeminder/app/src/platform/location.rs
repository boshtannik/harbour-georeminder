use std::sync::{Arc, Mutex};

use georeminder_core::{
    traits::{GpsState, LocationSample, LocationSource},
    CoreError, Result,
};

/// The QML `PositionSource` pushes samples into this adapter; the core
/// watches it through the ordinary `LocationSource` trait.
#[derive(Clone, Debug, Default)]
pub struct QmlLocationSource {
    sample: Arc<Mutex<Option<LocationSample>>>,
    gps_state: Arc<Mutex<GpsState>>,
}

impl QmlLocationSource {
    pub fn push_sample(&self, lat: f64, lon: f64, accuracy_m: Option<f32>) {
        *self.sample.lock().expect("sample lock is healthy") =
            Some(LocationSample::new(lat, lon, accuracy_m));
    }

    pub fn set_gps_state(&self, state: GpsState) {
        *self.gps_state.lock().expect("gps lock is healthy") = state;
    }

    pub fn has_sample(&self) -> bool {
        self.sample.lock().expect("sample lock is healthy").is_some()
    }
}

impl LocationSource for QmlLocationSource {
    fn sample(&self) -> Result<LocationSample> {
        self.sample
            .lock()
            .expect("sample lock is healthy")
            .ok_or_else(|| CoreError::new("no position from QML yet"))
    }

    fn gps_state(&self) -> GpsState {
        *self.gps_state.lock().expect("gps lock is healthy")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_without_sample_and_off_gps() {
        let source = QmlLocationSource::default();
        assert!(!source.has_sample());
        assert_eq!(source.gps_state(), GpsState::Off);
        assert!(source.sample().is_err());
    }

    #[test]
    fn accepts_samples_from_qml() {
        let source = QmlLocationSource::default();
        source.set_gps_state(GpsState::On);
        source.push_sample(46.6247, 7.9916, Some(12.5));

        assert!(source.has_sample());
        assert_eq!(source.gps_state(), GpsState::On);
        let sample = source.sample().unwrap();
        assert_eq!(sample.lat, 46.6247);
        assert_eq!(sample.lon, 7.9916);
        assert_eq!(sample.accuracy_m, Some(12.5));
    }

    #[test]
    fn clones_share_the_same_position() {
        let source = QmlLocationSource::default();
        let bridge = source.clone();
        source.push_sample(1.0, 2.0, None);
        assert_eq!(bridge.sample().unwrap().lat, 1.0);
    }
}
