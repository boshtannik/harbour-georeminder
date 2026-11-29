//! Rust ↔ QML мост приложения.
//!
//! QML ничего не знает про движок: он читает JSON-свойства (`points`,
//! `reminders`, `history`, `settings`, `nearby`, `card`) и вызывает маленькие
//! методы (`save_point`, `done`, `snooze`, `poll`, …). Вся логика — в сервисе.

use georeminder_core::{
    clock::SystemClock,
    events::{Event, WatcherStopReason},
    geo::{haversine_m, parse_location_input},
    model::{
        AlertMode, PointId, RadiusMeters, ReminderId, ReminderSound, ReminderState, Repeat,
        SnoozeMinutes, Trigger,
    },
    settings::{effective_radius, PollInterval},
    store::JsonStore,
    traits::{GpsState, LocationSample, LocationSource},
    watcher::WatcherStatus,
};
use harbour_georeminder_service::{
    platform::{gps::ConnmanGps, location::QmlLocationSource, storage::data_dir},
    service::{parse_edit_target, parse_positive_id, EditTarget, Service},
};
use qmetaobject::*;
use serde::Serialize;

#[derive(Serialize)]
struct ReminderView {
    id: u64,
    text: String,
    point_id: u64,
    point_name: String,
    radius_m: u32,
    effective_radius_m: u32,
    trigger: String,
    repeat: String,
    sound: String,
    alert_mode: String,
    vibrate: bool,
    state: String,
    until_unix_secs: Option<i64>,
    done_at_unix_secs: Option<i64>,
}

#[derive(Serialize)]
struct NearbyView {
    id: u64,
    name: String,
    distance_m: u64,
}

#[derive(Serialize)]
struct Card {
    seq: u64,
    reminder_id: u64,
    point_name: String,
    text: String,
    title: String,
    effective_radius_m: u32,
    is_test: bool,
    gps_on: bool,
    sound: String,
    alert_mode: String,
    vibrate: bool,
}

#[derive(Serialize)]
struct ParsedLocation {
    ok: bool,
    lat: f64,
    lon: f64,
    label: String,
    error: String,
}

#[derive(Serialize)]
struct PositionView {
    ok: bool,
    lat: f64,
    lon: f64,
}

fn to_json<T: Serialize + ?Sized>(value: &T) -> QString {
    QString::from(serde_json::to_string(value).unwrap_or_else(|_| "null".to_string()))
}

fn trigger_text(trigger: Trigger) -> &'static str {
    match trigger {
        Trigger::Arrival => "arrival",
        Trigger::Departure => "departure",
        Trigger::Both => "both",
    }
}

fn trigger_title(trigger: Trigger) -> &'static str {
    match trigger {
        Trigger::Arrival => "Прибытие",
        Trigger::Departure => "Уход",
        Trigger::Both => "Оба",
    }
}

fn repeat_text(repeat: Repeat) -> &'static str {
    match repeat {
        Repeat::EveryTime => "every_time",
        Repeat::Once => "once",
    }
}

fn status_text(status: WatcherStatus) -> &'static str {
    match status {
        WatcherStatus::Watching => "watching",
        WatcherStatus::NotWatching(reason) => match reason {
            WatcherStopReason::GpsOff => "gps_off",
            WatcherStopReason::NoPermission => "no_permission",
            WatcherStopReason::UserStopped | WatcherStopReason::Shutdown => "stopped",
        },
    }
}

fn parse_trigger(text: &str) -> Option<Trigger> {
    match text {
        "arrival" => Some(Trigger::Arrival),
        "departure" => Some(Trigger::Departure),
        "both" => Some(Trigger::Both),
        _ => None,
    }
}

fn parse_repeat(text: &str) -> Option<Repeat> {
    match text {
        "every_time" => Some(Repeat::EveryTime),
        "once" => Some(Repeat::Once),
        _ => None,
    }
}

fn parse_sound(text: &str) -> ReminderSound {
    ReminderSound::parse(text).unwrap_or_default()
}

fn parse_alert_mode(text: &str) -> Option<AlertMode> {
    AlertMode::parse(text)
}

fn parse_bool(text: &str) -> Option<bool> {
    match text.trim() {
        "true" | "1" => Some(true),
        "false" | "0" => Some(false),
        _ => None,
    }
}

fn parse_snooze(text: &str) -> Option<SnoozeMinutes> {
    match text {
        "1" => Some(SnoozeMinutes::One),
        "5" => Some(SnoozeMinutes::Five),
        "10" => Some(SnoozeMinutes::Ten),
        "15" => Some(SnoozeMinutes::Fifteen),
        _ => None,
    }
}

fn parse_poll(text: &str) -> Option<PollInterval> {
    match text {
        "1" => Some(PollInterval::S1),
        "5" => Some(PollInterval::S5),
        "30" => Some(PollInterval::S30),
        "60" => Some(PollInterval::S60),
        "120" => Some(PollInterval::S120),
        _ => None,
    }
}

/// Мост в QML. Все методы принимают `QString`: QML передаёт числа строками,
/// а парсеры здесь — единственное место, где их можно разобрать без паники.
#[derive(Default, QObject)]
pub struct AppBridge {
    base: qt_base_class!(trait QObject),

    points: qt_property!(QString; NOTIFY points_changed),
    points_changed: qt_signal!(),

    reminders: qt_property!(QString; NOTIFY reminders_changed),
    reminders_changed: qt_signal!(),

    history: qt_property!(QString; NOTIFY history_changed),
    history_changed: qt_signal!(),

    settings: qt_property!(QString; NOTIFY settings_changed),
    settings_changed: qt_signal!(),

    nearby: qt_property!(QString; NOTIFY nearby_changed),
    nearby_changed: qt_signal!(),

    card: qt_property!(QString; NOTIFY card_changed),
    card_changed: qt_signal!(),

    status: qt_property!(QString; NOTIFY status_changed),
    status_changed: qt_signal!(),

    error: qt_property!(QString; NOTIFY error_changed),
    error_changed: qt_signal!(),

    gps_on: qt_property!(bool; NOTIFY gps_on_changed),
    gps_on_changed: qt_signal!(),

    /// сервис создаётся в `init()`, чтобы хост-тесты не тянули Qt.
    service: Option<Service<SystemClock, QmlLocationSource>>,
    location: QmlLocationSource,
    sample: Option<LocationSample>,
    card_seq: u64,

    ping: qt_method!(fn ping(&self) -> QString {
        QString::from("pong")
    }),

    /// Первый запуск: загрузить JSON и сделать один шаг сторожа. Состояние
    /// геолокации задаёт QML через `set_gps_on()` из живого `LocationConfiguration`.
    init: qt_method!(pub fn init(&mut self) {
        if self.service.is_some() {
            return;
        }
        let mut service = Service::new(
            SystemClock,
            self.location.clone(),
            JsonStore::new(data_dir()),
            Default::default(),
        );
        if let Err(error) = service.load() {
            log::warn!("bridge: load failed: {}", error.message());
            self.set_error(&error.message());
        }
        let _ = service.step();
        self.service = Some(service);
        self.publish_all();
    }),

    /// QML дёргает раз в секунду. Состояние геолокации приходит из QML
    /// (`LocationConfiguration`), Rust его не переопределяет.
    poll: qt_method!(fn poll(&mut self) {
        let events = match self.service.as_mut() {
            Some(service) => service.step(),
            None => Vec::new(),
        };
        self.handle_events(&events, false);
        self.publish_all();
    }),

    /// Координаты из QML `PositionSource`.
    push_position: qt_method!(fn push_position(&mut self, args: QString) {
        let value: serde_json::Value = match serde_json::from_str(&args.to_string()) {
            Ok(value) => value,
            Err(error) => {
                log::warn!("bridge: bad position payload: {error}");
                return;
            }
        };
        let (Some(lat), Some(lon)) = (value["lat"].as_f64(), value["lon"].as_f64()) else {
            return;
        };
        let accuracy = value["accuracy"].as_f64().map(|value| value as f32);
        self.sample = Some(LocationSample::new(lat, lon, accuracy));
        // Состояние GPS определяется только Connman и QML-разрешением. Старый
        // сэмпл PositionSource не должен выставлять «включён» сам по себе —
        // из-за этого главный экран лгал и предупреждение не приходило.
        self.location.push_sample(lat, lon, accuracy);
        self.publish_all();
    }),

    /// QML сообщает о состоянии геолокации (разрешение/PositionSource).
    set_gps_on: qt_method!(fn set_gps_on(&mut self, on: bool) {
        let state = if on { GpsState::On } else { GpsState::Off };
        self.location.set_gps_state(state);
        self.publish_all();
    }),

    /// Оставлено для совместимости; QML больше его не вызывает — статус
    /// приходит из системного переключателя через `set_gps_on`.
    enable_gps: qt_method!(fn enable_gps(&mut self) -> QString {
        match ConnmanGps.set_powered(true) {
            Ok(()) => {
                self.location.set_gps_state(GpsState::On);
                self.publish_all();
                QString::from("ok")
            }
            Err(error) => {
                log::warn!("bridge: enable_gps failed: {}", error.message());
                self.set_error(&error.message());
                QString::from("error")
            }
        }
    }),

    gps_settings_url: qt_method!(fn gps_settings_url(&self) -> QString {
        QString::from(ConnmanGps::settings_url())
    }),

    /// `geo:` из внешней карты или ручной ввод → `{ok,lat,lon,label,error}`.
    parse_location: qt_method!(fn parse_location(&mut self, args: QString) -> QString {
        match parse_location_input(&args.to_string()) {
            Ok(coords) => to_json(&ParsedLocation {
                ok: true,
                lat: coords.lat,
                lon: coords.lon,
                label: coords.label.unwrap_or_default(),
                error: String::new(),
            }),
            Err(error) => to_json(&ParsedLocation {
                ok: false,
                lat: 0.0,
                lon: 0.0,
                label: String::new(),
                error: error.message().to_string(),
            }),
        }
    }),

    /// Для кнопки «Моё местоположение» в редакторе локации.
    current_position: qt_method!(fn current_position(&self) -> QString {
        match self.sample {
            Some(sample) => to_json(&PositionView {
                ok: true,
                lat: sample.lat,
                lon: sample.lon,
            }),
            None => to_json(&PositionView {
                ok: false,
                lat: 0.0,
                lon: 0.0,
            }),
        }
    }),

    /// Пустая строка `id` = новая локация.
    save_point: qt_method!(fn save_point(&mut self, id: QString, name: QString, lat: QString, lon: QString) -> QString {
        let name = name.to_string();
        let lat_value = match lat.to_string().trim().parse::<f64>() {
            Ok(value) => value,
            Err(_) => return self.fail("Неверная широта"),
        };
        let lon_value = match lon.to_string().trim().parse::<f64>() {
            Ok(value) => value,
            Err(_) => return self.fail("Неверная долгота"),
        };
        let events = match self.service.as_mut() {
            Some(service) => match parse_edit_target(&id.to_string()) {
                EditTarget::New => {
                    service.dispatch(georeminder_core::commands::Cmd::AddPoint {
                        name,
                        lat: lat_value,
                        lon: lon_value,
                    })
                }
                EditTarget::Existing(raw_id) => {
                    service.dispatch(georeminder_core::commands::Cmd::UpdatePoint {
                        id: PointId::new(raw_id),
                        name,
                        lat: lat_value,
                        lon: lon_value,
                    })
                }
            },
            None => Vec::new(),
        };
        if events.is_empty() {
            return self.fail("Не удалось сохранить локацию");
        }
        self.publish_all();
        QString::from("ok")
    }),

    delete_point: qt_method!(fn delete_point(&mut self, id: QString) -> QString {
        let Some(raw_id) = parse_positive_id(&id.to_string()) else {
            return self.fail("Неверный номер локации");
        };
        if let Some(service) = self.service.as_mut() {
            service.dispatch(georeminder_core::commands::Cmd::DeletePoint {
                id: PointId::new(raw_id),
            });
        }
        self.publish_all();
        QString::from("ok")
    }),

    /// Пустая строка `id` = новое напоминание.
    save_reminder: qt_method!(fn save_reminder(
        &mut self,
        id: QString,
        text: QString,
        point_id: QString,
        radius: QString,
        trigger: QString,
        repeat: QString,
        sound: QString,
        alert_mode: QString,
        vibrate: QString,
    ) -> QString {
        let text = text.to_string();
        let Some(raw_point_id) = parse_positive_id(&point_id.to_string()) else {
            return self.fail("Выберите локацию");
        };
        let radius_value = match radius.to_string().trim().parse::<u32>() {
            Ok(value) => match RadiusMeters::new(value) {
                Ok(radius) => radius,
                Err(error) => return self.fail(error.message()),
            },
            Err(_) => return self.fail("Неверный радиус"),
        };
        let trigger = match parse_trigger(&trigger.to_string()) {
            Some(value) => value,
            None => return self.fail("Неверный триггер"),
        };
        let repeat = match parse_repeat(&repeat.to_string()) {
            Some(value) => value,
            None => return self.fail("Неверный повтор"),
        };
        let sound = parse_sound(&sound.to_string());
        let Some(alert_mode) = parse_alert_mode(&alert_mode.to_string()) else {
            return self.fail("Неверный режим сигнала");
        };
        let Some(vibrate) = parse_bool(&vibrate.to_string()) else {
            return self.fail("Неверная вибрация");
        };
        let events = match self.service.as_mut() {
            Some(service) => match parse_edit_target(&id.to_string()) {
                EditTarget::New => {
                    service.dispatch(georeminder_core::commands::Cmd::AddReminder {
                        text,
                        point_id: PointId::new(raw_point_id),
                        radius_m: radius_value,
                        trigger,
                        repeat,
                        sound,
                        alert_mode,
                        vibrate,
                    })
                }
                EditTarget::Existing(raw_id) => {
                    service.dispatch(georeminder_core::commands::Cmd::UpdateReminder {
                        id: ReminderId::new(raw_id),
                        text,
                        point_id: PointId::new(raw_point_id),
                        radius_m: radius_value,
                        trigger,
                        repeat,
                        sound,
                        alert_mode,
                        vibrate,
                    })
                }
            },
            None => Vec::new(),
        };
        if events.is_empty() {
            return self.fail("Не удалось сохранить напоминание");
        }
        self.publish_all();
        QString::from("ok")
    }),

    delete_reminder: qt_method!(fn delete_reminder(&mut self, id: QString) -> QString {
        let Some(raw_id) = parse_positive_id(&id.to_string()) else {
            return self.fail("Неверный номер напоминания");
        };
        if let Some(service) = self.service.as_mut() {
            service.dispatch(georeminder_core::commands::Cmd::DeleteReminder {
                id: ReminderId::new(raw_id),
            });
        }
        self.publish_all();
        QString::from("ok")
    }),

    /// «Проверить» на несохранённой форме: карточка без записи и без истории.
    preview_card: qt_method!(fn preview_card(
        &mut self,
        text: QString,
        point_name: QString,
        radius: QString,
        trigger: QString,
        sound: QString,
        alert_mode: QString,
        vibrate: QString,
    ) {
        let trigger = parse_trigger(&trigger.to_string()).unwrap_or(Trigger::Arrival);
        let radius = radius.to_string().trim().parse::<u32>().unwrap_or(150);
        let sound = parse_sound(&sound.to_string());
        let alert_mode = parse_alert_mode(&alert_mode.to_string()).unwrap_or_default();
        let vibrate = parse_bool(&vibrate.to_string()).unwrap_or(false);
        let multiplier = self
            .service
            .as_ref()
            .map(|service| service.settings().poll_interval)
            .unwrap_or_default();
        self.card_seq += 1;
        let card = Card {
            seq: self.card_seq,
            reminder_id: 0,
            point_name: point_name.to_string(),
            text: text.to_string(),
            title: format!("{} · {}", point_name.to_string(), trigger_title(trigger)),
            effective_radius_m: effective_radius(
                RadiusMeters::new(radius).unwrap_or_default(),
                multiplier,
            ),
            is_test: true,
            gps_on: self.location.gps_state() == GpsState::On,
            sound: sound.as_str().to_string(),
            alert_mode: alert_mode.as_str().to_string(),
            vibrate,
        };
        self.publish_card(&card);
    }),

    done: qt_method!(fn done(&mut self, id: QString) -> QString {
        let Some(raw_id) = parse_positive_id(&id.to_string()) else {
            return self.fail("Неверный номер напоминания");
        };
        if let Some(service) = self.service.as_mut() {
            service.dispatch(georeminder_core::commands::Cmd::Done {
                id: ReminderId::new(raw_id),
            });
        }
        self.dismiss_card();
        self.publish_all();
        QString::from("ok")
    }),

    /// «Вернуть в работу»: выполненное разовое напоминание снова активно.
    reactivate_reminder: qt_method!(fn reactivate_reminder(&mut self, id: QString) -> QString {
        let Some(raw_id) = parse_positive_id(&id.to_string()) else {
            return self.fail("Неверный номер напоминания");
        };
        if let Some(service) = self.service.as_mut() {
            service.dispatch(georeminder_core::commands::Cmd::Reactivate {
                id: ReminderId::new(raw_id),
            });
        }
        self.publish_all();
        QString::from("ok")
    }),

    snooze: qt_method!(fn snooze(&mut self, id: QString, minutes: QString) -> QString {
        let Some(raw_id) = parse_positive_id(&id.to_string()) else {
            return self.fail("Неверный номер напоминания");
        };
        let Some(value) = parse_snooze(&minutes.to_string()) else {
            return self.fail("Неверное время отложки");
        };
        if let Some(service) = self.service.as_mut() {
            service.dispatch(georeminder_core::commands::Cmd::Snooze {
                id: ReminderId::new(raw_id),
                minutes: value,
            });
        }
        self.dismiss_card();
        self.publish_all();
        QString::from("ok")
    }),

    dismiss_card: qt_method!(fn dismiss_card(&mut self) {
        self.card = QString::from("null");
        self.card_changed();
    }),

    set_poll: qt_method!(fn set_poll(&mut self, seconds: QString) -> QString {
        let Some(interval) = parse_poll(&seconds.to_string()) else {
            return self.fail("Неверная частота слежения");
        };
        if let Some(service) = self.service.as_mut() {
            service.set_poll_interval(interval);
        }
        self.publish_all();
        QString::from("ok")
    }),

    set_warn_gps_off: qt_method!(fn set_warn_gps_off(&mut self, value: bool) {
        if let Some(service) = self.service.as_mut() {
            service.set_warn_gps_off(value);
        }
        self.publish_all();
    }),

    clear_history: qt_method!(fn clear_history(&mut self) {
        if let Some(service) = self.service.as_mut() {
            service.clear_history();
        }
        self.publish_all();
    }),

    clear_error: qt_method!(fn clear_error(&mut self) {
        self.error = QString::default();
        self.error_changed();
    }),
}

impl AppBridge {
    fn fail(&mut self, message: &str) -> QString {
        log::warn!("bridge: {message}");
        self.set_error(message);
        QString::from("error")
    }

    fn set_error(&mut self, value: &str) {
        let value = QString::from(value);
        if self.error != value {
            self.error = value;
            self.error_changed();
        }
    }

    fn publish_card(&mut self, card: &Card) {
        self.card = to_json(card);
        self.card_changed();
    }

    fn handle_events(&mut self, events: &[Event], is_test: bool) {
        for event in events {
            let Event::ReminderFired {
                reminder_id,
                trigger,
                effective_radius_m,
                ..
            } = event
            else {
                continue;
            };
            self.card_seq += 1;
            let seq = self.card_seq;
            let card = {
                let Some(service) = self.service.as_ref() else {
                    break;
                };
                let Some(reminder) = service
                    .reminders()
                    .iter()
                    .find(|reminder| reminder.id == *reminder_id)
                else {
                    break;
                };
                let point_name = service
                    .points()
                    .iter()
                    .find(|point| point.id == reminder.point_id)
                    .map(|point| point.name.clone())
                    .unwrap_or_default();
                Card {
                    seq,
                    reminder_id: reminder_id.get(),
                    point_name: point_name.clone(),
                    text: reminder.text.clone(),
                    title: format!("{} · {}", point_name, trigger_title(*trigger)),
                    effective_radius_m: *effective_radius_m,
                    is_test,
                    gps_on: self.location.gps_state() == GpsState::On,
                    sound: reminder.sound.as_str().to_string(),
                    alert_mode: reminder.alert_mode.as_str().to_string(),
                    vibrate: reminder.vibrate,
                }
            };
            self.publish_card(&card);
        }
    }

    fn publish_all(&mut self) {
        let Some(service) = self.service.as_ref() else {
            return;
        };

        let points_json =
            serde_json::to_string(service.points()).unwrap_or_else(|_| "[]".to_string());

        let reminders: Vec<ReminderView> = service
            .reminders()
            .iter()
            .map(|reminder| {
                let point_name = service
                    .points()
                    .iter()
                    .find(|point| point.id == reminder.point_id)
                    .map(|point| point.name.clone())
                    .unwrap_or_default();
                let (state, until) = match reminder.state {
                    ReminderState::Active => ("active", None),
                    ReminderState::Snoozed { until_unix_secs } => ("snoozed", Some(until_unix_secs)),
                    ReminderState::Done => ("done", None),
                };
                ReminderView {
                    id: reminder.id.get(),
                    text: reminder.text.clone(),
                    point_id: reminder.point_id.get(),
                    point_name,
                    radius_m: reminder.radius_m.get(),
                    effective_radius_m: effective_radius(
                        reminder.radius_m,
                        service.settings().poll_interval,
                    ),
                    trigger: trigger_text(reminder.trigger).to_string(),
                    repeat: repeat_text(reminder.repeat).to_string(),
                    sound: reminder.sound.as_str().to_string(),
                    alert_mode: reminder.alert_mode.as_str().to_string(),
                    vibrate: reminder.vibrate,
                    state: state.to_string(),
                    until_unix_secs: until,
                    done_at_unix_secs: reminder.done_at_unix_secs,
                }
            })
            .collect();
        let reminders_json =
            serde_json::to_string(&reminders).unwrap_or_else(|_| "[]".to_string());
        let history_json = serde_json::to_string(service.history().entries())
            .unwrap_or_else(|_| "[]".to_string());
        let settings_json =
            serde_json::to_string(service.settings()).unwrap_or_else(|_| "{}".to_string());

        let nearby = self.sample.and_then(|sample| {
            service
                .points()
                .iter()
                .map(|point| NearbyView {
                    id: point.id.get(),
                    name: point.name.clone(),
                    distance_m: haversine_m(point.lat, point.lon, sample.lat, sample.lon).round()
                        as u64,
                })
                .min_by_key(|view| view.distance_m)
        });
        let nearby_json = serde_json::to_string(&nearby).unwrap_or_else(|_| "null".to_string());

        let status = status_text(service.status()).to_string();
        let gps_on = self.location.gps_state() == GpsState::On;

        if self.points.to_string() != points_json {
            self.points = QString::from(points_json);
            self.points_changed();
        }
        if self.reminders.to_string() != reminders_json {
            self.reminders = QString::from(reminders_json);
            self.reminders_changed();
        }
        if self.history.to_string() != history_json {
            self.history = QString::from(history_json);
            self.history_changed();
        }
        if self.settings.to_string() != settings_json {
            self.settings = QString::from(settings_json);
            self.settings_changed();
        }
        if self.nearby.to_string() != nearby_json {
            self.nearby = QString::from(nearby_json);
            self.nearby_changed();
        }
        let status_value = QString::from(status);
        if self.status != status_value {
            self.status = status_value;
            self.status_changed();
        }
        if self.gps_on != gps_on {
            self.gps_on = gps_on;
            self.gps_on_changed();
        }
    }
}
