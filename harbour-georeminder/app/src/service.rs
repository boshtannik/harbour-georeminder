use log::warn;

use georeminder_core::{
    clock::Clock,
    commands::Cmd,
    events::{Event, WatcherStopReason},
    history::{History, HistoryAction, HistoryEntry},
    model::{Point, Reminder, ReminderId},
    settings::{PollInterval, Settings},
    store::JsonStore,
    traits::{GpsState, LocationSource, Store},
    watcher::{Watcher, WatcherStatus},
    Result,
};

/// Идентификатор из формы: пустое поле и `0` означают новую запись.
/// Движок выдаёт id начиная с единицы, поэтому `0` не может быть существующей
/// записью — раньше это превращало создание локации в редактирование id 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditTarget {
    New,
    Existing(u64),
}

/// Разбор id из QString-моста. Неположительные и битые значения не считаются
/// существующей записью.
pub fn parse_positive_id(text: &str) -> Option<u64> {
    text.trim().parse::<u64>().ok().filter(|id| *id > 0)
}

/// Единое место, где форма решает: добавить запись или изменить существующую.
pub fn parse_edit_target(text: &str) -> EditTarget {
    match parse_positive_id(text) {
        Some(id) => EditTarget::Existing(id),
        None => EditTarget::New,
    }
}

/// Headless application service. Wires the pure core to storage, history and
/// a pluggable location source. The QML bridge (M6) will talk only to this.
pub struct Service<C, S>
where
    C: Clock + Clone + 'static,
    S: LocationSource,
{
    clock: C,
    source: S,
    store: JsonStore,
    watcher: Watcher<C>,
    history: History,
    settings: Settings,
}

impl<C, S> Service<C, S>
where
    C: Clock + Clone + 'static,
    S: LocationSource,
{
    pub fn new(clock: C, source: S, store: JsonStore, settings: Settings) -> Self {
        let watcher = Watcher::new(clock.clone(), settings.poll_interval);
        Self {
            clock,
            source,
            store,
            watcher,
            history: History::default(),
            settings,
        }
    }

    pub fn load(&mut self) -> Result<()> {
        let points = self.store.load_points()?;
        let reminders = self.store.load_reminders()?;
        self.watcher.engine_mut().replace_data(points, reminders);
        self.history = History::from_entries(self.store.load_history()?);
        self.settings = self.store.load_settings()?;
        self.watcher.set_poll_interval(self.settings.poll_interval);
        Ok(())
    }

    pub fn save(&self) -> Result<()> {
        self.store.save_points(self.watcher.engine().points())?;
        self.store.save_reminders(self.watcher.engine().reminders())?;
        self.store.save_history(self.history.entries())?;
        self.store.save_settings(&self.settings)
    }

    fn persist(&self) {
        if let Err(error) = self.save() {
            warn!("save failed: {}", error.message());
        }
    }

    pub fn step(&mut self) -> Vec<Event> {
        let events = self.watcher.step(&self.source);
        self.record(&events);
        if events
            .iter()
            .any(|event| matches!(event, Event::ReminderFired { .. }))
        {
            self.persist();
        }
        events
    }

    pub fn dispatch(&mut self, cmd: Cmd) -> Vec<Event> {
        // "Проверить" deliberately changes neither history nor stored state.
        let is_test = matches!(&cmd, Cmd::TestFire { .. });
        let events = self.watcher.engine_mut().handle(cmd);
        if is_test {
            return events;
        }
        self.record(&events);
        self.persist();
        events
    }

    fn lookup(&self, id: ReminderId) -> Option<(String, String)> {
        let engine = self.watcher.engine();
        let reminder = engine.reminders().iter().find(|r| r.id == id)?;
        let point = engine
            .points()
            .iter()
            .find(|p| p.id == reminder.point_id)?;
        Some((point.name.clone(), reminder.text.clone()))
    }

    fn record(&mut self, events: &[Event]) {
        let now = self.clock.now_unix_secs();
        for event in events {
            match event {
                Event::ReminderFired { reminder_id, .. } => {
                    if let Some((point, text)) = self.lookup(*reminder_id) {
                        self.history.push(HistoryEntry::new(
                            now,
                            point,
                            text,
                            HistoryAction::Fired,
                        ));
                    }
                }
                Event::ReminderDone { reminder_id } => {
                    if let Some((point, text)) = self.lookup(*reminder_id) {
                        self.history.push(HistoryEntry::new(
                            now,
                            point,
                            text,
                            HistoryAction::Done,
                        ));
                    }
                }
                Event::ReminderSnoozed {
                    reminder_id,
                    until_unix_secs,
                } => {
                    if let Some((point, text)) = self.lookup(*reminder_id) {
                        let minutes = ((*until_unix_secs - now).max(0) / 60) as u32;
                        self.history
                            .push(HistoryEntry::snoozed(now, point, text, minutes));
                    }
                }
                _ => {}
            }
        }
    }

    pub fn set_gps_state(&mut self, state: GpsState) -> Vec<Event> {
        self.watcher.set_gps_state(state)
    }

    pub fn set_poll_interval(&mut self, poll_interval: PollInterval) -> Vec<Event> {
        self.settings.poll_interval = poll_interval;
        let events = self.watcher.set_poll_interval(poll_interval);
        self.persist();
        events
    }

    pub fn set_warn_gps_off(&mut self, value: bool) -> Vec<Event> {
        self.settings.warn_gps_off = value;
        self.persist();
        vec![Event::DataChanged]
    }

    pub fn stop(&mut self, reason: WatcherStopReason) -> Vec<Event> {
        self.watcher.stop(reason)
    }

    pub fn status(&self) -> WatcherStatus {
        self.watcher.status()
    }

    pub fn history(&self) -> &History {
        &self.history
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn points(&self) -> &[Point] {
        self.watcher.engine().points()
    }

    pub fn reminders(&self) -> &[Reminder] {
        self.watcher.engine().reminders()
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
        self.persist();
    }
}

#[cfg(test)]
mod tests {
    use std::{
        path::{Path, PathBuf},
        sync::{atomic::{AtomicU64, Ordering}, Arc, Mutex},
    };

    use georeminder_core::{
        clock::Clock,
        model::{AlertMode, PointId, RadiusMeters, ReminderSound, ReminderState, Repeat, Trigger},
        traits::LocationSample,
    };

    use super::*;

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

    #[derive(Clone, Debug)]
    struct MutableSource {
        sample: Arc<Mutex<LocationSample>>,
        gps: Arc<Mutex<GpsState>>,
    }

    impl MutableSource {
        fn new(gps: GpsState) -> Self {
            Self {
                sample: Arc::new(Mutex::new(LocationSample::new(0.0, 0.0, None))),
                gps: Arc::new(Mutex::new(gps)),
            }
        }

        fn set_sample(&self, lat: f64, lon: f64) {
            *self.sample.lock().expect("sample lock is healthy") =
                LocationSample::new(lat, lon, None);
        }

        fn set_gps(&self, state: GpsState) {
            *self.gps.lock().expect("gps lock is healthy") = state;
        }
    }

    impl LocationSource for MutableSource {
        fn sample(&self) -> Result<LocationSample> {
            Ok(*self.sample.lock().expect("sample lock is healthy"))
        }

        fn gps_state(&self) -> GpsState {
            *self.gps.lock().expect("gps lock is healthy")
        }
    }

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_root() -> PathBuf {
        let path = PathBuf::from("/tmp/opencode")
            .join("georeminder-service-tests")
            .join(format!("{}-{}", std::process::id(), COUNTER.fetch_add(1, Ordering::Relaxed)));
        let _ = std::fs::remove_dir_all(&path);
        path
    }

    type TestService = Service<SharedClock, MutableSource>;

    fn make_service(root: &Path, clock: &SharedClock, source: &MutableSource) -> TestService {
        Service::new(
            clock.clone(),
            source.clone(),
            JsonStore::new(root),
            Settings::default(),
        )
    }

    fn add_reminder(service: &mut TestService) -> ReminderId {
        let point = PointId::new(1);
        let events = service.dispatch(Cmd::AddPoint {
            name: "Дом".into(),
            lat: 0.0,
            lon: 0.0,
        });
        assert!(events
            .iter()
            .any(|event| matches!(event, Event::DataChanged)));
        assert_eq!(service.points()[0].id, point);

        service.dispatch(Cmd::AddReminder {
            text: "Покормить собаку".into(),
            point_id: point,
            radius_m: RadiusMeters::new(100).unwrap(),
            trigger: Trigger::Arrival,
            repeat: Repeat::EveryTime,
            sound: ReminderSound::MiLaLaLa,
            alert_mode: AlertMode::Once,
            vibrate: false,
        });
        service.reminders()[0].id
    }

    #[test]
    fn id_zero_is_not_an_existing_record() {
        assert_eq!(parse_positive_id("0"), None);
        assert_eq!(parse_positive_id(" 0 "), None);
        assert_eq!(parse_positive_id("00"), None);
        assert_eq!(parse_positive_id(""), None);
        assert_eq!(parse_positive_id("abc"), None);
        assert_eq!(parse_positive_id("-1"), None);
        assert_eq!(parse_positive_id(" 7 "), Some(7));
    }

    #[test]
    fn edit_target_treats_zero_and_empty_as_new() {
        // QML передавал "0" для новой записи — это не должно быть редактированием.
        assert_eq!(parse_edit_target("0"), EditTarget::New);
        assert_eq!(parse_edit_target(""), EditTarget::New);
        assert_eq!(parse_edit_target("12"), EditTarget::Existing(12));
    }

    #[test]
    fn update_point_with_zero_id_creates_nothing() {
        let root = temp_root();
        let clock = SharedClock::at(1_000);
        let source = MutableSource::new(GpsState::On);
        let mut service = make_service(&root, &clock, &source);

        let events = service.dispatch(Cmd::UpdatePoint {
            id: PointId::new(0),
            name: "Дом".into(),
            lat: 46.6247,
            lon: 7.9916,
        });
        assert!(events.is_empty());
        assert!(service.points().is_empty());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn new_point_from_zero_id_is_added_and_persisted() {
        let root = temp_root();
        let clock = SharedClock::at(1_000);
        let source = MutableSource::new(GpsState::On);
        let mut service = make_service(&root, &clock, &source);

        // Ровно тот путь, который раньше ломался: id "0" из формы.
        let events = match parse_edit_target("0") {
            EditTarget::New => service.dispatch(Cmd::AddPoint {
                name: "Дом".into(),
                lat: 46.6247,
                lon: 7.9916,
            }),
            EditTarget::Existing(id) => service.dispatch(Cmd::UpdatePoint {
                id: PointId::new(id),
                name: "Дом".into(),
                lat: 46.6247,
                lon: 7.9916,
            }),
        };
        assert!(!events.is_empty(), "создание локации должно менять данные");
        assert_eq!(service.points().len(), 1);
        assert_eq!(service.points()[0].id, PointId::new(1));
        assert_eq!(service.points()[0].name, "Дом");

        let mut reloaded = make_service(&root, &clock, &source);
        reloaded.load().unwrap();
        assert_eq!(reloaded.points().len(), 1);
        assert_eq!(reloaded.points()[0].name, "Дом");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn new_reminder_from_zero_id_is_added_and_persisted() {
        let root = temp_root();
        let clock = SharedClock::at(1_000);
        let source = MutableSource::new(GpsState::On);
        let mut service = make_service(&root, &clock, &source);
        service.dispatch(Cmd::AddPoint {
            name: "Дом".into(),
            lat: 46.6247,
            lon: 7.9916,
        });

        let events = match parse_edit_target("0") {
            EditTarget::New => service.dispatch(Cmd::AddReminder {
                text: "Покормить собаку".into(),
                point_id: PointId::new(1),
                radius_m: RadiusMeters::new(150).unwrap(),
                trigger: Trigger::Arrival,
                repeat: Repeat::EveryTime,
                sound: ReminderSound::Rising,
                alert_mode: AlertMode::UntilDismissed,
                vibrate: true,
            }),
            EditTarget::Existing(id) => service.dispatch(Cmd::UpdateReminder {
                id: ReminderId::new(id),
                text: "Покормить собаку".into(),
                point_id: PointId::new(1),
                radius_m: RadiusMeters::new(150).unwrap(),
                trigger: Trigger::Arrival,
                repeat: Repeat::EveryTime,
                sound: ReminderSound::Rising,
                alert_mode: AlertMode::UntilDismissed,
                vibrate: true,
            }),
        };
        assert!(!events.is_empty(), "создание напоминания должно менять данные");
        assert_eq!(service.reminders().len(), 1);
        assert_eq!(service.reminders()[0].id, ReminderId::new(1));

        let mut reloaded = make_service(&root, &clock, &source);
        reloaded.load().unwrap();
        assert_eq!(reloaded.reminders().len(), 1);
        assert_eq!(reloaded.reminders()[0].text, "Покормить собаку");
        assert_eq!(reloaded.reminders()[0].sound, ReminderSound::Rising);
        assert_eq!(reloaded.reminders()[0].alert_mode, AlertMode::UntilDismissed);
        assert!(reloaded.reminders()[0].vibrate);
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn data_survives_reload() {
        let root = temp_root();
        let clock = SharedClock::at(1_000);
        let source = MutableSource::new(GpsState::On);
        let mut service = make_service(&root, &clock, &source);
        let id = add_reminder(&mut service);
        assert_eq!(service.reminders()[0].state, ReminderState::Active);

        let mut reloaded = make_service(&root, &clock, &source);
        reloaded.load().unwrap();
        assert_eq!(reloaded.reminders().len(), 1);
        assert_eq!(reloaded.reminders()[0].id, id);
        assert_eq!(reloaded.points()[0].name, "Дом");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn crossing_is_recorded_in_history() {
        let root = temp_root();
        let clock = SharedClock::at(1_000);
        let source = MutableSource::new(GpsState::On);
        let mut service = make_service(&root, &clock, &source);
        add_reminder(&mut service);

        let events = service.step();
        assert!(events
            .iter()
            .any(|event| matches!(event, Event::ReminderFired { .. })));
        assert_eq!(service.history().len(), 1);
        assert_eq!(service.history().entries()[0].text, "Покормить собаку");
        assert_eq!(service.history().entries()[0].point_name, "Дом");
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn test_fire_does_not_touch_history() {
        let root = temp_root();
        let clock = SharedClock::at(1_000);
        let source = MutableSource::new(GpsState::On);
        let mut service = make_service(&root, &clock, &source);
        let id = add_reminder(&mut service);

        let events = service.dispatch(Cmd::TestFire { id });
        assert!(events
            .iter()
            .any(|event| matches!(event, Event::ReminderFired { .. })));
        assert!(service.history().is_empty());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn snooze_and_done_are_recorded() {
        let root = temp_root();
        let clock = SharedClock::at(1_000);
        let source = MutableSource::new(GpsState::On);
        let mut service = make_service(&root, &clock, &source);
        let id = add_reminder(&mut service);
        service.step();

        service.dispatch(Cmd::Snooze {
            id,
            minutes: georeminder_core::model::SnoozeMinutes::Five,
        });
        service.dispatch(Cmd::Done { id });

        let actions: Vec<HistoryAction> = service
            .history()
            .entries()
            .iter()
            .map(|entry| entry.action)
            .collect();
        assert_eq!(
            actions,
            vec![
                HistoryAction::Fired,
                HistoryAction::Snoozed,
                HistoryAction::Done
            ]
        );
        assert_eq!(service.history().entries()[1].snooze_minutes, Some(5));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn history_survives_reload_and_clear_is_persisted() {
        let root = temp_root();
        let clock = SharedClock::at(1_000);
        let source = MutableSource::new(GpsState::On);
        let mut service = make_service(&root, &clock, &source);
        let id = add_reminder(&mut service);
        service.step();
        service.dispatch(Cmd::Done { id });
        assert_eq!(service.history().len(), 2);

        let mut reloaded = make_service(&root, &clock, &source);
        reloaded.load().unwrap();
        assert_eq!(reloaded.history().len(), 2);
        assert_eq!(reloaded.history().entries()[0].action, HistoryAction::Fired);

        reloaded.clear_history();
        let mut after_clear = make_service(&root, &clock, &source);
        after_clear.load().unwrap();
        assert!(after_clear.history().is_empty());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn gps_off_reports_status_without_history() {
        let root = temp_root();
        let clock = SharedClock::at(1_000);
        let source = MutableSource::new(GpsState::Off);
        let mut service = make_service(&root, &clock, &source);
        add_reminder(&mut service);

        assert!(service.step().is_empty());
        assert_eq!(
            service.status(),
            WatcherStatus::NotWatching(WatcherStopReason::GpsOff)
        );
        assert!(service.history().is_empty());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn gps_toggle_updates_status() {
        let root = temp_root();
        let clock = SharedClock::at(1_000);
        let source = MutableSource::new(GpsState::On);
        let mut service = make_service(&root, &clock, &source);

        assert_eq!(
            service.status(),
            WatcherStatus::NotWatching(WatcherStopReason::GpsOff)
        );
        service.step();
        assert_eq!(service.status(), WatcherStatus::Watching);

        source.set_gps(GpsState::Off);
        service.step();
        assert_eq!(
            service.status(),
            WatcherStatus::NotWatching(WatcherStopReason::GpsOff)
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn moving_source_triggers_new_crossing() {
        let root = temp_root();
        let clock = SharedClock::at(1_000);
        let source = MutableSource::new(GpsState::On);
        let mut service = make_service(&root, &clock, &source);
        add_reminder(&mut service);
        // Тест проверяет пересечение, а не новый дефолт частоты (30 с).
        service.set_poll_interval(PollInterval::S5);

        service.step();
        clock.set(1_005);
        source.set_sample(0.01, 0.0);
        assert!(service.step().is_empty());

        clock.set(1_010);
        source.set_sample(0.0, 0.0);
        let events = service.step();
        assert!(events
            .iter()
            .any(|event| matches!(event, Event::ReminderFired { .. })));
        assert_eq!(service.history().len(), 2);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
