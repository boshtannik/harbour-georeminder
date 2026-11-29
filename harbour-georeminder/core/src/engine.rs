use std::collections::HashMap;

use log::warn;

use crate::{
    clock::Clock,
    commands::Cmd,
    events::{Event, WatcherStopReason},
    geo::{haversine_m, validate_coords},
    model::{
        AlertMode, Point, PointId, RadiusMeters, Reminder, ReminderId, ReminderSound, ReminderState,
        Repeat, SnoozeMinutes, Trigger,
    },
    settings::{effective_radius, PollInterval},
    traits::{GpsState, LocationSample},
    CoreError, Result,
};

/// Minimal gap between two crossing-driven firings of the same reminder.
const DEBOUNCE_SECS: i64 = 2;

/// Pure state machine. Knows nothing about Qt, files or the platform.
pub struct Engine {
    clock: Box<dyn Clock>,
    poll_interval: PollInterval,
    points: Vec<Point>,
    reminders: Vec<Reminder>,
    inside: HashMap<ReminderId, bool>,
    armed: HashMap<ReminderId, bool>,
    last_fired: HashMap<ReminderId, i64>,
    gps_state: GpsState,
    last_now: i64,
    next_point_id: u64,
    next_reminder_id: u64,
}

impl Engine {
    pub fn new(clock: Box<dyn Clock>, poll_interval: PollInterval) -> Self {
        Self {
            clock,
            poll_interval,
            points: Vec::new(),
            reminders: Vec::new(),
            inside: HashMap::new(),
            armed: HashMap::new(),
            last_fired: HashMap::new(),
            gps_state: GpsState::Off,
            last_now: 0,
            next_point_id: 1,
            next_reminder_id: 1,
        }
    }

    pub fn with_data(
        clock: Box<dyn Clock>,
        poll_interval: PollInterval,
        points: Vec<Point>,
        reminders: Vec<Reminder>,
    ) -> Self {
        let mut engine = Self::new(clock, poll_interval);
        engine.replace_data(points, reminders);
        engine
    }

    /// Replace persisted data and forget all runtime crossing state.
    pub fn replace_data(&mut self, points: Vec<Point>, reminders: Vec<Reminder>) {
        self.next_point_id = points.iter().map(|p| p.id.get() + 1).max().unwrap_or(1);
        self.next_reminder_id = reminders
            .iter()
            .map(|r| r.id.get() + 1)
            .max()
            .unwrap_or(1);
        self.points = points;
        self.reminders = reminders;
        self.inside.clear();
        self.armed.clear();
        self.last_fired.clear();
    }

    pub fn points(&self) -> &[Point] {
        &self.points
    }

    pub fn reminders(&self) -> &[Reminder] {
        &self.reminders
    }

    pub fn poll_interval(&self) -> PollInterval {
        self.poll_interval
    }

    pub fn gps_state(&self) -> GpsState {
        self.gps_state
    }

    /// Time never moves backwards from the engine's point of view.
    fn now(&mut self) -> i64 {
        let now = self.clock.now_unix_secs().max(self.last_now);
        self.last_now = now;
        now
    }

    fn firing_event(&self, reminder: &Reminder) -> Event {
        Event::ReminderFired {
            reminder_id: reminder.id,
            point_id: reminder.point_id,
            trigger: reminder.trigger,
            effective_radius_m: effective_radius(reminder.radius_m, self.poll_interval),
        }
    }

    pub fn set_poll_interval(&mut self, poll_interval: PollInterval) -> Vec<Event> {
        if self.poll_interval == poll_interval {
            return Vec::new();
        }
        self.poll_interval = poll_interval;
        vec![Event::DataChanged]
    }

    /// GPS transitions re-baseline the crossing state: the first sample after
    /// a gap only establishes "inside", it does not replay an old crossing.
    pub fn set_gps_state(&mut self, state: GpsState) -> Vec<Event> {
        if self.gps_state == state {
            return Vec::new();
        }
        self.gps_state = state;
        self.inside.clear();
        self.armed.clear();
        self.last_fired.clear();
        match state {
            GpsState::On => vec![Event::GpsOn],
            GpsState::Off => vec![Event::GpsOff],
            GpsState::NoPermission => {
                vec![Event::WatcherStopped {
                    reason: WatcherStopReason::NoPermission,
                }]
            }
        }
    }

    pub fn add_point(&mut self, name: String, lat: f64, lon: f64) -> Result<PointId> {
        validate_coords(lat, lon)?;
        let id = PointId::new(self.next_point_id);
        self.next_point_id += 1;
        self.points.push(Point::new(id, name, lat, lon));
        Ok(id)
    }

    pub fn update_point(&mut self, id: PointId, name: String, lat: f64, lon: f64) -> Result<()> {
        validate_coords(lat, lon)?;
        let point = self
            .points
            .iter_mut()
            .find(|p| p.id == id)
            .ok_or_else(|| CoreError::new("point not found"))?;
        point.name = name;
        point.lat = lat;
        point.lon = lon;
        Ok(())
    }

    pub fn delete_point(&mut self, id: PointId) -> Result<()> {
        let index = self
            .points
            .iter()
            .position(|p| p.id == id)
            .ok_or_else(|| CoreError::new("point not found"))?;
        self.points.remove(index);
        self.reminders.retain(|r| r.point_id != id);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn add_reminder(
        &mut self,
        text: String,
        point_id: PointId,
        radius_m: RadiusMeters,
        trigger: Trigger,
        repeat: Repeat,
        sound: ReminderSound,
        alert_mode: AlertMode,
        vibrate: bool,
    ) -> Result<ReminderId> {
        if !self.points.iter().any(|p| p.id == point_id) {
            return Err(CoreError::new("point not found"));
        }
        let id = ReminderId::new(self.next_reminder_id);
        self.next_reminder_id += 1;
        let mut reminder = Reminder::new(id, text, point_id, radius_m, trigger);
        reminder.repeat = repeat;
        reminder.sound = sound;
        reminder.alert_mode = alert_mode;
        reminder.vibrate = vibrate;
        self.reminders.push(reminder);
        Ok(id)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update_reminder(
        &mut self,
        id: ReminderId,
        text: String,
        point_id: PointId,
        radius_m: RadiusMeters,
        trigger: Trigger,
        repeat: Repeat,
        sound: ReminderSound,
        alert_mode: AlertMode,
        vibrate: bool,
    ) -> Result<()> {
        if !self.points.iter().any(|p| p.id == point_id) {
            return Err(CoreError::new("point not found"));
        }
        let reminder = self
            .reminders
            .iter_mut()
            .find(|r| r.id == id)
            .ok_or_else(|| CoreError::new("reminder not found"))?;
        reminder.text = text;
        reminder.point_id = point_id;
        reminder.radius_m = radius_m;
        reminder.trigger = trigger;
        reminder.repeat = repeat;
        reminder.sound = sound;
        reminder.alert_mode = alert_mode;
        reminder.vibrate = vibrate;
        Ok(())
    }

    pub fn delete_reminder(&mut self, id: ReminderId) -> Result<()> {
        let index = self
            .reminders
            .iter()
            .position(|r| r.id == id)
            .ok_or_else(|| CoreError::new("reminder not found"))?;
        self.reminders.remove(index);
        self.inside.remove(&id);
        self.armed.remove(&id);
        self.last_fired.remove(&id);
        Ok(())
    }

    /// Manual "Проверить": emits a card but never changes tracking state.
    fn test_fire(&self, id: ReminderId) -> Vec<Event> {
        match self.reminders.iter().find(|r| r.id == id) {
            Some(reminder) => vec![self.firing_event(reminder)],
            None => {
                warn!("test_fire: reminder {} not found", id);
                Vec::new()
            }
        }
    }

    fn done(&mut self, id: ReminderId) -> Vec<Event> {
        let index = match self.reminders.iter().position(|r| r.id == id) {
            Some(index) => index,
            None => {
                warn!("done: reminder {} not found", id);
                return Vec::new();
            }
        };
        let now = self.now();

        match self.reminders[index].repeat {
            Repeat::Once => {
                self.reminders[index].state = ReminderState::Done;
                self.reminders[index].done_at_unix_secs = Some(now);
                self.inside.remove(&id);
                self.armed.remove(&id);
            }
            Repeat::EveryTime => {
                self.reminders[index].state = ReminderState::Active;
                self.reminders[index].done_at_unix_secs = None;
                self.armed.insert(id, true);
            }
        }

        vec![Event::ReminderDone { reminder_id: id }, Event::DataChanged]
    }

    /// «Вернуть в работу»: разовое напоминание снова активно и ждёт нового
    /// пересечения. Сбрасываем позицию, чтобы текущее нахождение в зоне не
    /// считалось старым пересечением.
    fn reactivate(&mut self, id: ReminderId) -> Vec<Event> {
        let index = match self.reminders.iter().position(|r| r.id == id) {
            Some(index) => index,
            None => {
                warn!("reactivate: reminder {} not found", id);
                return Vec::new();
            }
        };
        self.reminders[index].state = ReminderState::Active;
        self.reminders[index].done_at_unix_secs = None;
        self.inside.remove(&id);
        self.armed.insert(id, true);
        self.last_fired.remove(&id);
        vec![Event::DataChanged]
    }

    fn snooze(&mut self, id: ReminderId, minutes: SnoozeMinutes) -> Vec<Event> {
        let now = self.now();
        let until_unix_secs = now + minutes.seconds();
        let index = match self.reminders.iter().position(|r| r.id == id) {
            Some(index) => index,
            None => {
                warn!("snooze: reminder {} not found", id);
                return Vec::new();
            }
        };
        self.reminders[index].state = ReminderState::Snoozed { until_unix_secs };
        // Deliberately leave last_fired untouched: snooze does not reset debounce.
        vec![
            Event::ReminderSnoozed {
                reminder_id: id,
                until_unix_secs,
            },
            Event::DataChanged,
        ]
    }

    /// Time-based re-show of snoozed cards. Independent of GPS.
    fn tick(&mut self) -> Vec<Event> {
        let now = self.now();
        let due: Vec<ReminderId> = self
            .reminders
            .iter()
            .filter(|reminder| {
                matches!(
                    reminder.state,
                    ReminderState::Snoozed { until_unix_secs } if until_unix_secs <= now
                )
            })
            .map(|reminder| reminder.id)
            .collect();

        let mut events = Vec::new();
        for id in due {
            let index = self
                .reminders
                .iter()
                .position(|r| r.id == id)
                .expect("due id came from the reminder list");
            events.push(self.firing_event(&self.reminders[index]));
            self.reminders[index].state = ReminderState::Active;
            self.armed.insert(id, false);
        }
        events
    }

    /// Feed a fresh GPS sample. One boundary crossing = at most one event.
    pub fn observe(&mut self, sample: LocationSample) -> Vec<Event> {
        if self.gps_state != GpsState::On {
            return Vec::new();
        }
        let now = self.now();
        let mut events = Vec::new();

        for index in 0..self.reminders.len() {
            let (id, point_id, radius_m, trigger, state) = {
                let reminder = &self.reminders[index];
                (
                    reminder.id,
                    reminder.point_id,
                    reminder.radius_m,
                    reminder.trigger,
                    reminder.state,
                )
            };

            let point = match self.points.iter().find(|p| p.id == point_id) {
                Some(point) => point,
                None => {
                    warn!("observe: point {} not found", point_id);
                    continue;
                }
            };

            let distance_m = haversine_m(point.lat, point.lon, sample.lat, sample.lon);
            let effective_m = effective_radius(radius_m, self.poll_interval);
            let is_inside = distance_m <= f64::from(effective_m);
            let was_inside = self.inside.get(&id).copied().unwrap_or(false);
            self.inside.insert(id, is_inside);

            if was_inside == is_inside {
                continue;
            }

            let entering = is_inside;
            let trigger_matches = match trigger {
                Trigger::Arrival => entering,
                Trigger::Departure => !entering,
                Trigger::Both => true,
            };
            if !trigger_matches {
                self.armed.insert(id, true);
                continue;
            }
            if state != ReminderState::Active {
                continue;
            }
            if !self.armed.get(&id).copied().unwrap_or(true) {
                continue;
            }
            if self
                .last_fired
                .get(&id)
                .is_some_and(|last| now - last < DEBOUNCE_SECS)
            {
                continue;
            }

            events.push(self.firing_event(&self.reminders[index]));
            self.last_fired.insert(id, now);
            self.armed.insert(id, false);
        }

        events
    }

    pub fn handle(&mut self, cmd: Cmd) -> Vec<Event> {
        match cmd {
            Cmd::AddPoint { name, lat, lon } => match self.add_point(name, lat, lon) {
                Ok(_) => vec![Event::DataChanged],
                Err(error) => {
                    warn!("add_point failed: {}", error.message());
                    Vec::new()
                }
            },
            Cmd::UpdatePoint { id, name, lat, lon } => {
                match self.update_point(id, name, lat, lon) {
                    Ok(()) => vec![Event::DataChanged],
                    Err(error) => {
                        warn!("update_point failed: {}", error.message());
                        Vec::new()
                    }
                }
            }
            Cmd::DeletePoint { id } => match self.delete_point(id) {
                Ok(()) => vec![Event::DataChanged],
                Err(error) => {
                    warn!("delete_point failed: {}", error.message());
                    Vec::new()
                }
            },
            Cmd::AddReminder {
                text,
                point_id,
                radius_m,
                trigger,
                repeat,
                sound,
                alert_mode,
                vibrate,
            } => match self.add_reminder(
                text,
                point_id,
                radius_m,
                trigger,
                repeat,
                sound,
                alert_mode,
                vibrate,
            ) {
                Ok(_) => vec![Event::DataChanged],
                Err(error) => {
                    warn!("add_reminder failed: {}", error.message());
                    Vec::new()
                }
            },
            Cmd::UpdateReminder {
                id,
                text,
                point_id,
                radius_m,
                trigger,
                repeat,
                sound,
                alert_mode,
                vibrate,
            } => match self.update_reminder(
                id,
                text,
                point_id,
                radius_m,
                trigger,
                repeat,
                sound,
                alert_mode,
                vibrate,
            ) {
                Ok(()) => vec![Event::DataChanged],
                Err(error) => {
                    warn!("update_reminder failed: {}", error.message());
                    Vec::new()
                }
            },
            Cmd::DeleteReminder { id } => match self.delete_reminder(id) {
                Ok(()) => vec![Event::DataChanged],
                Err(error) => {
                    warn!("delete_reminder failed: {}", error.message());
                    Vec::new()
                }
            },
            Cmd::TestFire { id } => self.test_fire(id),
            Cmd::Done { id } => self.done(id),
            Cmd::Reactivate { id } => self.reactivate(id),
            Cmd::Snooze { id, minutes } => self.snooze(id, minutes),
            Cmd::Tick => self.tick(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::clock::FakeClock;

    const START: i64 = 1_700_000_000;

    /// A clock whose time the test can advance after the engine owns a copy.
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
    }

    impl Clock for SharedClock {
        fn now_unix_secs(&self) -> i64 {
            *self.now.lock().expect("clock lock is healthy")
        }
    }

    struct Harness {
        engine: Engine,
        clock: SharedClock,
    }

    impl Harness {
        fn new() -> Self {
            let clock = SharedClock::at(START);
            let mut engine = Engine::new(Box::new(clock.clone()), PollInterval::S5);
            engine.set_gps_state(GpsState::On);
            Self { engine, clock }
        }

        fn advance(&mut self, secs: i64) {
            let mut now = self.clock.now.lock().expect("clock lock is healthy");
            *now += secs;
        }

        fn add_point_and_reminder(&mut self, trigger: Trigger, repeat: Repeat) -> ReminderId {
            let point = self
                .engine
                .add_point("Дом".into(), 0.0, 0.0)
                .expect("point added");
            self.engine
                .add_reminder(
                    "Покормить собаку".into(),
                    point,
                    RadiusMeters::new(100).unwrap(),
                    trigger,
                    repeat,
                    ReminderSound::default(),
                    AlertMode::Once,
                    false,
                )
                .expect("reminder added")
        }
    }

    fn firing_ids(events: &[Event]) -> Vec<ReminderId> {
        events
            .iter()
            .filter_map(|event| match event {
                Event::ReminderFired { reminder_id, .. } => Some(*reminder_id),
                _ => None,
            })
            .collect()
    }

    fn inside() -> LocationSample {
        LocationSample::new(0.0, 0.0, None)
    }

    fn outside() -> LocationSample {
        LocationSample::new(0.01, 0.0, None)
    }

    #[test]
    fn arrival_fires_once() {
        let mut h = Harness::new();
        let id = h.add_point_and_reminder(Trigger::Arrival, Repeat::EveryTime);

        assert_eq!(firing_ids(&h.engine.observe(inside())), vec![id]);
        assert!(h.engine.observe(LocationSample::new(0.0001, 0.0, None)).is_empty());
    }

    #[test]
    fn departure_fires_once() {
        let mut h = Harness::new();
        let id = h.add_point_and_reminder(Trigger::Departure, Repeat::EveryTime);

        assert!(h.engine.observe(inside()).is_empty());
        assert_eq!(firing_ids(&h.engine.observe(outside())), vec![id]);
        assert!(h.engine.observe(outside()).is_empty());
    }

    #[test]
    fn both_fires_on_both_crossings_after_done() {
        let mut h = Harness::new();
        let id = h.add_point_and_reminder(Trigger::Both, Repeat::EveryTime);

        assert_eq!(firing_ids(&h.engine.observe(inside())), vec![id]);
        h.engine.handle(Cmd::Done { id });
        h.advance(5);
        assert_eq!(firing_ids(&h.engine.observe(outside())), vec![id]);
    }

    #[test]
    fn once_deactivates_after_done() {
        let mut h = Harness::new();
        let id = h.add_point_and_reminder(Trigger::Arrival, Repeat::Once);

        assert_eq!(firing_ids(&h.engine.observe(inside())), vec![id]);
        h.engine.handle(Cmd::Done { id });
        assert_eq!(h.engine.reminders()[0].state, ReminderState::Done);

        h.advance(10);
        assert!(h.engine.observe(outside()).is_empty());
        h.advance(10);
        assert!(h.engine.observe(inside()).is_empty());
    }

    #[test]
    fn done_stores_time_and_reactivate_restores_active() {
        let mut h = Harness::new();
        let id = h.add_point_and_reminder(Trigger::Arrival, Repeat::Once);

        assert_eq!(firing_ids(&h.engine.observe(inside())), vec![id]);
        h.advance(7);
        h.engine.handle(Cmd::Done { id });
        assert_eq!(h.engine.reminders()[0].state, ReminderState::Done);
        assert_eq!(h.engine.reminders()[0].done_at_unix_secs, Some(START + 7));

        h.engine.handle(Cmd::Reactivate { id });
        assert_eq!(h.engine.reminders()[0].state, ReminderState::Active);
        assert_eq!(h.engine.reminders()[0].done_at_unix_secs, None);

        // После «Вернуть в работу» следующее пересечение снова даёт карточку.
        assert!(h.engine.observe(outside()).is_empty());
        assert_eq!(firing_ids(&h.engine.observe(inside())), vec![id]);
    }

    #[test]
    fn every_time_rearms_only_after_leaving() {
        let mut h = Harness::new();
        let id = h.add_point_and_reminder(Trigger::Arrival, Repeat::EveryTime);

        assert_eq!(firing_ids(&h.engine.observe(inside())), vec![id]);
        h.engine.handle(Cmd::Done { id });

        h.advance(5);
        assert!(h.engine.observe(inside()).is_empty());
        h.advance(5);
        assert!(h.engine.observe(outside()).is_empty());
        h.advance(5);
        assert_eq!(firing_ids(&h.engine.observe(inside())), vec![id]);
    }

    #[test]
    fn snooze_fires_again_inside() {
        let mut h = Harness::new();
        let id = h.add_point_and_reminder(Trigger::Arrival, Repeat::EveryTime);

        assert_eq!(firing_ids(&h.engine.observe(inside())), vec![id]);
        let snoozed = h.engine.handle(Cmd::Snooze {
            id,
            minutes: SnoozeMinutes::Five,
        });
        assert!(snoozed
            .iter()
            .any(|event| matches!(event, Event::ReminderSnoozed { .. })));

        h.advance(300);
        assert_eq!(firing_ids(&h.engine.handle(Cmd::Tick)), vec![id]);
        assert_eq!(h.engine.reminders()[0].state, ReminderState::Active);
        assert!(h.engine.observe(inside()).is_empty());
    }

    #[test]
    fn snooze_boundary_exact_and_minus_one_second() {
        let mut early = Harness::new();
        let id = early.add_point_and_reminder(Trigger::Arrival, Repeat::EveryTime);
        early.engine.observe(inside());
        early.engine.handle(Cmd::Snooze {
            id,
            minutes: SnoozeMinutes::Five,
        });
        early.advance(299);
        assert!(early.engine.handle(Cmd::Tick).is_empty());

        let mut exact = Harness::new();
        let id = exact.add_point_and_reminder(Trigger::Arrival, Repeat::EveryTime);
        exact.engine.observe(inside());
        exact.engine.handle(Cmd::Snooze {
            id,
            minutes: SnoozeMinutes::Five,
        });
        exact.advance(300);
        assert_eq!(firing_ids(&exact.engine.handle(Cmd::Tick)), vec![id]);
    }

    #[test]
    fn debounce_suppresses_second_crossing() {
        let mut h = Harness::new();
        let id = h.add_point_and_reminder(Trigger::Both, Repeat::EveryTime);

        assert_eq!(firing_ids(&h.engine.observe(inside())), vec![id]);
        h.engine.handle(Cmd::Done { id });
        h.advance(1);
        assert!(h.engine.observe(outside()).is_empty());

        h.advance(5);
        assert_eq!(firing_ids(&h.engine.observe(inside())), vec![id]);
    }

    #[test]
    fn gps_off_no_events() {
        let mut h = Harness::new();
        let id = h.add_point_and_reminder(Trigger::Arrival, Repeat::EveryTime);
        h.engine.set_gps_state(GpsState::Off);

        assert!(h.engine.observe(inside()).is_empty());
        assert_eq!(h.engine.set_gps_state(GpsState::On), vec![Event::GpsOn]);
        assert_eq!(firing_ids(&h.engine.observe(inside())), vec![id]);
    }

    #[test]
    fn test_fire_does_not_mutate_state() {
        let mut h = Harness::new();
        let id = h.add_point_and_reminder(Trigger::Arrival, Repeat::Once);

        assert_eq!(firing_ids(&h.engine.handle(Cmd::TestFire { id })), vec![id]);
        assert_eq!(h.engine.reminders()[0].state, ReminderState::Active);
        assert_eq!(firing_ids(&h.engine.observe(inside())), vec![id]);
        h.engine.handle(Cmd::Done { id });
        assert_eq!(h.engine.reminders()[0].state, ReminderState::Done);
    }

    #[test]
    fn time_going_backwards_does_not_fire_snooze() {
        let mut h = Harness::new();
        let id = h.add_point_and_reminder(Trigger::Arrival, Repeat::EveryTime);
        h.engine.observe(inside());
        h.engine.handle(Cmd::Snooze {
            id,
            minutes: SnoozeMinutes::Five,
        });

        h.advance(120);
        h.advance(-60);
        assert!(h.engine.handle(Cmd::Tick).is_empty());

        h.advance(240);
        assert_eq!(firing_ids(&h.engine.handle(Cmd::Tick)), vec![id]);
    }

    #[test]
    fn event_reports_effective_radius() {
        let clock = FakeClock::at(START);
        let mut engine = Engine::new(Box::new(clock), PollInterval::S60);
        engine.set_gps_state(GpsState::On);
        let point = engine.add_point("Дом".into(), 0.0, 0.0).unwrap();
        let id = engine
            .add_reminder(
                "Покормить собаку".into(),
                point,
                RadiusMeters::default(),
                Trigger::Arrival,
                Repeat::EveryTime,
                ReminderSound::default(),
                AlertMode::Once,
                false,
            )
            .unwrap();

        let events = engine.observe(inside());
        match &events[0] {
            Event::ReminderFired {
                effective_radius_m, ..
            } => assert_eq!(*effective_radius_m, 300),
            other => panic!("unexpected event: {other:?}"),
        }
        assert_eq!(id, ReminderId::new(1));
    }
}
