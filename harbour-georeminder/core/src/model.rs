use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{CoreError, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PointId(pub u64);

impl PointId {
    pub fn new(value: u64) -> Self {
        Self(value)
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for PointId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "point#{}", self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ReminderId(pub u64);

impl ReminderId {
    pub fn new(value: u64) -> Self {
        Self(value)
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for ReminderId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "reminder#{}", self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RadiusMeters(u32);

impl RadiusMeters {
    pub const DEFAULT: Self = Self(150);

    pub fn new(value: u32) -> Result<Self> {
        if value == 0 {
            Err(CoreError::new("radius must be greater than zero"))
        } else {
            Ok(Self(value))
        }
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

impl Default for RadiusMeters {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    #[default]
    Arrival,
    Departure,
    Both,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Repeat {
    #[default]
    EveryTime,
    Once,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReminderState {
    Active,
    Snoozed { until_unix_secs: i64 },
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SnoozeMinutes {
    One,
    Five,
    Ten,
    Fifteen,
}

impl SnoozeMinutes {
    pub fn minutes(self) -> u32 {
        match self {
            Self::One => 1,
            Self::Five => 5,
            Self::Ten => 10,
            Self::Fifteen => 15,
        }
    }

    pub fn seconds(self) -> i64 {
        i64::from(self.minutes()) * 60
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub id: PointId,
    pub name: String,
    pub lat: f64,
    pub lon: f64,
}

impl Point {
    pub fn new(id: PointId, name: impl Into<String>, lat: f64, lon: f64) -> Self {
        Self {
            id,
            name: name.into(),
            lat,
            lon,
        }
    }
}

/// Звук срабатывания. Хранится прямо в напоминании, поэтому старые JSON
/// без поля `sound` читаются как `mi_la_la_la`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReminderSound {
    /// Ми + ля, ля, ля — четыре сигнала с равными паузами.
    #[default]
    MiLaLaLa,
    /// Два коротких высоких сигнала.
    DoubleBeep,
    /// Три восходящих ноты.
    Rising,
}

impl ReminderSound {
    pub fn as_str(self) -> &'static str {
        match self {
            ReminderSound::MiLaLaLa => "mi_la_la_la",
            ReminderSound::DoubleBeep => "double_beep",
            ReminderSound::Rising => "rising",
        }
    }

    pub fn file_name(self) -> &'static str {
        match self {
            ReminderSound::MiLaLaLa => "mi_la_la_la.wav",
            ReminderSound::DoubleBeep => "double_beep.wav",
            ReminderSound::Rising => "rising.wav",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        match text.trim() {
            "mi_la_la_la" => Some(ReminderSound::MiLaLaLa),
            "double_beep" => Some(ReminderSound::DoubleBeep),
            "rising" => Some(ReminderSound::Rising),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reminder {
    pub id: ReminderId,
    pub text: String,
    pub point_id: PointId,
    pub radius_m: RadiusMeters,
    pub trigger: Trigger,
    pub repeat: Repeat,
    #[serde(default)]
    pub sound: ReminderSound,
    pub state: ReminderState,
}

impl Reminder {
    pub fn new(
        id: ReminderId,
        text: impl Into<String>,
        point_id: PointId,
        radius_m: RadiusMeters,
        trigger: Trigger,
    ) -> Self {
        Self {
            id,
            text: text.into(),
            point_id,
            radius_m,
            trigger,
            repeat: Repeat::default(),
            sound: ReminderSound::default(),
            state: ReminderState::Active,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_repeat_is_every_time() {
        let reminder = Reminder::new(
            ReminderId::new(1),
            "Покормить собаку",
            PointId::new(2),
            RadiusMeters::DEFAULT,
            Trigger::Arrival,
        );
        assert_eq!(reminder.repeat, Repeat::EveryTime);
        assert_eq!(reminder.state, ReminderState::Active);
    }

    #[test]
    fn default_sound_is_mi_la_la_la() {
        let reminder = Reminder::new(
            ReminderId::new(1),
            "Покормить собаку",
            PointId::new(2),
            RadiusMeters::DEFAULT,
            Trigger::Arrival,
        );
        assert_eq!(reminder.sound, ReminderSound::MiLaLaLa);
        assert_eq!(ReminderSound::default().file_name(), "mi_la_la_la.wav");
    }

    #[test]
    fn sound_ids_are_exhaustive_and_stable() {
        for sound in [
            ReminderSound::MiLaLaLa,
            ReminderSound::DoubleBeep,
            ReminderSound::Rising,
        ] {
            assert_eq!(ReminderSound::parse(sound.as_str()), Some(sound));
        }
        assert_eq!(ReminderSound::parse(""), None);
        assert_eq!(ReminderSound::parse("unknown"), None);
        assert_eq!(
            serde_json::to_value(ReminderSound::Rising).unwrap(),
            serde_json::json!("rising")
        );
    }

    #[test]
    fn old_reminder_json_without_sound_still_loads() {
        let reminder = Reminder::new(
            ReminderId::new(5),
            "Вынести мусор",
            PointId::new(1),
            RadiusMeters::DEFAULT,
            Trigger::Arrival,
        );
        let mut value = serde_json::to_value(&reminder).unwrap();
        value.as_object_mut().unwrap().remove("sound");
        let back: Reminder = serde_json::from_value(value).unwrap();
        assert_eq!(back.sound, ReminderSound::MiLaLaLa);
    }

    #[test]
    fn default_radius_is_one_hundred_fifty_meters() {
        assert_eq!(RadiusMeters::default().get(), 150);
    }

    #[test]
    fn zero_radius_is_rejected() {
        let error = RadiusMeters::new(0).expect_err("zero radius must fail");
        assert_eq!(error.message(), "radius must be greater than zero");
        assert_eq!(RadiusMeters::new(300).unwrap().get(), 300);
    }

    #[test]
    fn snooze_minutes_are_exhaustive() {
        assert_eq!(SnoozeMinutes::One.minutes(), 1);
        assert_eq!(SnoozeMinutes::Five.minutes(), 5);
        assert_eq!(SnoozeMinutes::Ten.minutes(), 10);
        assert_eq!(SnoozeMinutes::Fifteen.minutes(), 15);
        assert_eq!(SnoozeMinutes::Five.seconds(), 300);
    }

    #[test]
    fn point_json_roundtrip() {
        let point = Point::new(PointId::new(7), "Дом", 46.6247, 7.9916);
        let json = serde_json::to_string(&point).unwrap();
        let back: Point = serde_json::from_str(&json).unwrap();
        assert_eq!(point, back);
    }

    #[test]
    fn reminder_json_roundtrip_and_tags_are_stable() {
        let reminder = Reminder::new(
            ReminderId::new(3),
            "Взять ключи",
            PointId::new(7),
            RadiusMeters::new(150).unwrap(),
            Trigger::Departure,
        );
        let value = serde_json::to_value(&reminder).unwrap();
        assert_eq!(value["repeat"].as_str(), Some("every_time"));
        assert_eq!(value["trigger"].as_str(), Some("departure"));
        assert_eq!(value["state"].as_str(), Some("active"));

        let back: Reminder = serde_json::from_value(value).unwrap();
        assert_eq!(reminder, back);
    }

    #[test]
    fn snoozed_state_json_roundtrip() {
        let state = ReminderState::Snoozed {
            until_unix_secs: 1_700_000_600,
        };
        let value = serde_json::to_value(state).unwrap();
        assert_eq!(value["snoozed"]["until_unix_secs"], 1_700_000_600_u64);
        let back: ReminderState = serde_json::from_value(value).unwrap();
        assert_eq!(state, back);
    }
}
