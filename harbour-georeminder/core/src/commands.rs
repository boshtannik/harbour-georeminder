use serde::{Deserialize, Serialize};

use crate::model::{
    AlertMode, PointId, RadiusMeters, ReminderId, ReminderSound, Repeat, SnoozeMinutes, Trigger,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Cmd {
    AddPoint {
        name: String,
        lat: f64,
        lon: f64,
    },
    UpdatePoint {
        id: PointId,
        name: String,
        lat: f64,
        lon: f64,
    },
    DeletePoint {
        id: PointId,
    },
    AddReminder {
        text: String,
        point_id: PointId,
        radius_m: RadiusMeters,
        trigger: Trigger,
        repeat: Repeat,
        sound: ReminderSound,
        alert_mode: AlertMode,
        vibrate: bool,
    },
    UpdateReminder {
        id: ReminderId,
        text: String,
        point_id: PointId,
        radius_m: RadiusMeters,
        trigger: Trigger,
        repeat: Repeat,
        sound: ReminderSound,
        alert_mode: AlertMode,
        vibrate: bool,
    },
    DeleteReminder {
        id: ReminderId,
    },
    TestFire {
        id: ReminderId,
    },
    Done {
        id: ReminderId,
    },
    /// «Вернуть в работу» для разового напоминания, отмеченного выполненным.
    Reactivate {
        id: ReminderId,
    },
    Snooze {
        id: ReminderId,
        minutes: SnoozeMinutes,
    },
    /// Check snoozed reminders against the engine clock.
    Tick,
}

impl Cmd {
    pub fn kind(&self) -> &'static str {
        match self {
            Cmd::AddPoint { .. } => "add_point",
            Cmd::UpdatePoint { .. } => "update_point",
            Cmd::DeletePoint { .. } => "delete_point",
            Cmd::AddReminder { .. } => "add_reminder",
            Cmd::UpdateReminder { .. } => "update_reminder",
            Cmd::DeleteReminder { .. } => "delete_reminder",
            Cmd::TestFire { .. } => "test_fire",
            Cmd::Done { .. } => "done",
            Cmd::Reactivate { .. } => "reactivate",
            Cmd::Snooze { .. } => "snooze",
            Cmd::Tick => "tick",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_command_kinds_are_covered_without_catch_all() {
        let commands = vec![
            Cmd::AddPoint {
                name: "Дом".into(),
                lat: 46.6,
                lon: 7.9,
            },
            Cmd::UpdatePoint {
                id: PointId::new(1),
                name: "Учёба".into(),
                lat: 46.7,
                lon: 7.8,
            },
            Cmd::DeletePoint {
                id: PointId::new(1),
            },
            Cmd::AddReminder {
                text: "Покормить собаку".into(),
                point_id: PointId::new(1),
                radius_m: RadiusMeters::DEFAULT,
                trigger: Trigger::Arrival,
                repeat: Repeat::EveryTime,
                sound: ReminderSound::MiLaLaLa,
                alert_mode: AlertMode::Once,
                vibrate: false,
            },
            Cmd::UpdateReminder {
                id: ReminderId::new(2),
                text: "Взять ключи".into(),
                point_id: PointId::new(1),
                radius_m: RadiusMeters::DEFAULT,
                trigger: Trigger::Departure,
                repeat: Repeat::Once,
                sound: ReminderSound::Rising,
                alert_mode: AlertMode::UntilDismissed,
                vibrate: true,
            },
            Cmd::DeleteReminder {
                id: ReminderId::new(2),
            },
            Cmd::TestFire {
                id: ReminderId::new(2),
            },
            Cmd::Done {
                id: ReminderId::new(2),
            },
            Cmd::Reactivate {
                id: ReminderId::new(2),
            },
            Cmd::Snooze {
                id: ReminderId::new(2),
                minutes: SnoozeMinutes::Five,
            },
            Cmd::Tick,
        ];

        let expected = [
            "add_point",
            "update_point",
            "delete_point",
            "add_reminder",
            "update_reminder",
            "delete_reminder",
            "test_fire",
            "done",
            "reactivate",
            "snooze",
            "tick",
        ];

        for (command, expected_kind) in commands.iter().zip(expected) {
            assert_eq!(command.kind(), expected_kind);

            let json = serde_json::to_string(command).unwrap();
            let back: Cmd = serde_json::from_str(&json).unwrap();
            assert_eq!(command, &back);
            assert_eq!(
                serde_json::to_value(command).unwrap()["kind"].as_str(),
                Some(expected_kind)
            );
        }
    }
}
