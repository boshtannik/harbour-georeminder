use log::warn;

use crate::{
    clock::Clock,
    commands::Cmd,
    engine::Engine,
    events::{Event, WatcherStopReason},
    settings::PollInterval,
    traits::{GpsState, LocationSource},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WatcherStatus {
    Watching,
    NotWatching(WatcherStopReason),
}

/// Drives the engine from a location source. No threads and no OS timers:
/// the host/app calls `step` whenever it wakes up, and the watcher decides
/// whether a sample is due according to the poll interval.
pub struct Watcher<C>
where
    C: Clock + Clone + 'static,
{
    engine: Engine,
    clock: C,
    poll_interval: PollInterval,
    status: WatcherStatus,
    next_sample_at: i64,
    last_sample_at: i64,
    samples_taken: u64,
}

impl<C> Watcher<C>
where
    C: Clock + Clone + 'static,
{
    pub fn new(clock: C, poll_interval: PollInterval) -> Self {
        let engine = Engine::new(Box::new(clock.clone()), poll_interval);
        Self {
            engine,
            clock,
            poll_interval,
            status: WatcherStatus::NotWatching(WatcherStopReason::GpsOff),
            next_sample_at: 0,
            last_sample_at: 0,
            samples_taken: 0,
        }
    }

    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    pub fn engine_mut(&mut self) -> &mut Engine {
        &mut self.engine
    }

    pub fn status(&self) -> WatcherStatus {
        self.status
    }

    pub fn poll_interval(&self) -> PollInterval {
        self.poll_interval
    }

    pub fn samples_taken(&self) -> u64 {
        self.samples_taken
    }

    /// Changing the interval takes effect on the next step: no loop restart.
    pub fn set_poll_interval(&mut self, poll_interval: PollInterval) -> Vec<Event> {
        if self.poll_interval == poll_interval {
            return Vec::new();
        }
        self.poll_interval = poll_interval;
        let anchor = if self.samples_taken == 0 {
            self.clock.now_unix_secs()
        } else {
            self.last_sample_at
        };
        self.next_sample_at = anchor + i64::from(poll_interval.secs());
        self.engine.set_poll_interval(poll_interval)
    }

    pub fn set_gps_state(&mut self, state: GpsState) -> Vec<Event> {
        let engine_events = self.engine.set_gps_state(state);
        match state {
            GpsState::On => {
                self.status = WatcherStatus::Watching;
                let now = self.clock.now_unix_secs();
                self.last_sample_at = now;
                self.next_sample_at = now;
                let mut events = engine_events;
                events.push(Event::WatcherStarted {
                    interval_secs: self.poll_interval.secs(),
                });
                events
            }
            GpsState::Off => {
                self.status = WatcherStatus::NotWatching(WatcherStopReason::GpsOff);
                engine_events
            }
            GpsState::NoPermission => {
                self.status = WatcherStatus::NotWatching(WatcherStopReason::NoPermission);
                engine_events
            }
        }
    }

    pub fn stop(&mut self, reason: WatcherStopReason) -> Vec<Event> {
        self.status = WatcherStatus::NotWatching(reason);
        vec![Event::WatcherStopped { reason }]
    }

    /// One wake-up. Returns events from GPS changes, snoozes and crossings.
    pub fn step(&mut self, source: &dyn LocationSource) -> Vec<Event> {
        let mut events = Vec::new();
        let state = source.gps_state();
        if state != self.engine.gps_state() {
            events.extend(self.set_gps_state(state));
        }
        events.extend(self.engine.handle(Cmd::Tick));

        if self.status != WatcherStatus::Watching {
            return events;
        }

        let now = self.clock.now_unix_secs();
        if now < self.next_sample_at {
            return events;
        }
        self.next_sample_at = now + i64::from(self.poll_interval.secs());
        self.last_sample_at = now;

        match source.sample() {
            Ok(sample) => {
                self.samples_taken += 1;
                events.extend(self.engine.observe(sample));
            }
            Err(error) => warn!("location sample failed: {}", error.message()),
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::{
        model::{AlertMode, PointId, RadiusMeters, ReminderId, ReminderSound, Repeat, Trigger},
        traits::{FixedLocationSource, LocationSample},
    };

    #[derive(Clone, Debug)]
    struct SharedClock {
        now: Arc<Mutex<i64>>,
    }

    impl SharedClock {
        fn at(value: i64) -> Self {
            Self {
                now: Arc::new(Mutex::new(value)),
            }
        }

        fn set(&self, value: i64) {
            *self.now.lock().expect("clock lock is healthy") = value;
        }
    }

    impl Clock for SharedClock {
        fn now_unix_secs(&self) -> i64 {
            *self.now.lock().expect("clock lock is healthy")
        }
    }

    fn on_source() -> FixedLocationSource {
        FixedLocationSource::new(LocationSample::new(0.0, 0.0, None), GpsState::On)
    }

    fn add_reminder(watcher: &mut Watcher<SharedClock>) -> ReminderId {
        let point = watcher
            .engine_mut()
            .add_point("Дом".into(), 0.0, 0.0)
            .expect("point added");
        assert_eq!(point, PointId::new(1));
        watcher
            .engine_mut()
            .add_reminder(
                "Покормить собаку".into(),
                point,
                RadiusMeters::new(100).unwrap(),
                Trigger::Arrival,
                Repeat::EveryTime,
                ReminderSound::default(),
                AlertMode::Once,
                false,
            )
            .expect("reminder added")
    }

    #[test]
    fn five_seconds_produces_expected_number_of_samples() {
        let clock = SharedClock::at(1_000);
        let source = on_source();
        let mut watcher = Watcher::new(clock.clone(), PollInterval::S5);
        add_reminder(&mut watcher);

        for offset in 0..=15 {
            clock.set(1_000 + offset);
            watcher.step(&source);
        }
        assert_eq!(watcher.samples_taken(), 4);
        assert_eq!(watcher.status(), WatcherStatus::Watching);
    }

    #[test]
    fn gps_off_means_no_samples_and_not_watching() {
        let clock = SharedClock::at(1_000);
        let source = FixedLocationSource::new(
            LocationSample::new(0.0, 0.0, None),
            GpsState::Off,
        );
        let mut watcher = Watcher::new(clock.clone(), PollInterval::S5);
        add_reminder(&mut watcher);

        let events = watcher.step(&source);
        assert!(events.is_empty());
        assert_eq!(
            watcher.status(),
            WatcherStatus::NotWatching(WatcherStopReason::GpsOff)
        );
        assert_eq!(watcher.samples_taken(), 0);
        assert!(watcher.engine().reminders()[0].state == crate::model::ReminderState::Active);
    }

    #[test]
    fn no_permission_reports_its_own_status() {
        let clock = SharedClock::at(1_000);
        let source = FixedLocationSource::new(
            LocationSample::new(0.0, 0.0, None),
            GpsState::NoPermission,
        );
        let mut watcher = Watcher::new(clock, PollInterval::S5);

        watcher.step(&source);
        assert_eq!(
            watcher.status(),
            WatcherStatus::NotWatching(WatcherStopReason::NoPermission)
        );
    }

    #[test]
    fn interval_change_applies_without_restart() {
        let clock = SharedClock::at(1_000);
        let source = on_source();
        let mut watcher = Watcher::new(clock.clone(), PollInterval::S5);

        clock.set(1_000);
        watcher.step(&source);
        assert_eq!(watcher.samples_taken(), 1);

        watcher.set_poll_interval(PollInterval::S30);
        clock.set(1_005);
        watcher.step(&source);
        assert_eq!(watcher.samples_taken(), 1);

        clock.set(1_030);
        watcher.step(&source);
        assert_eq!(watcher.samples_taken(), 2);
        assert_eq!(watcher.poll_interval(), PollInterval::S30);
    }

    #[test]
    fn gps_restart_resets_crossing_baseline() {
        let clock = SharedClock::at(1_000);
        let mut watcher = Watcher::new(clock.clone(), PollInterval::S5);
        let id = add_reminder(&mut watcher);

        clock.set(1_000);
        watcher.step(&on_source());
        assert_eq!(
            watcher.engine().reminders().len(),
            1,
            "reminder is present before restart"
        );
        assert_eq!(id, ReminderId::new(1));

        watcher.set_gps_state(GpsState::Off);
        clock.set(1_010);
        let events = watcher.step(&on_source());
        assert!(events.iter().any(|e| matches!(e, Event::GpsOn)));
        assert!(events
            .iter()
            .any(|e| matches!(e, Event::ReminderFired { .. })));
    }
}
