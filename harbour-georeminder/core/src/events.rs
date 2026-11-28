use serde::{Deserialize, Serialize};

use crate::model::{PointId, ReminderId, Trigger};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WatcherStopReason {
    GpsOff,
    NoPermission,
    UserStopped,
    Shutdown,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Event {
    ReminderFired {
        reminder_id: ReminderId,
        point_id: PointId,
        trigger: Trigger,
        effective_radius_m: u32,
    },
    ReminderDone {
        reminder_id: ReminderId,
    },
    ReminderSnoozed {
        reminder_id: ReminderId,
        until_unix_secs: i64,
    },
    GpsOff,
    GpsOn,
    /// Points, reminders or settings changed; the UI should reload its lists.
    DataChanged,
    WatcherStarted {
        interval_secs: u32,
    },
    WatcherStopped {
        reason: WatcherStopReason,
    },
}

impl Event {
    pub fn is_firing(&self) -> bool {
        match self {
            Event::ReminderFired { .. } => true,
            Event::ReminderDone { .. } => false,
            Event::ReminderSnoozed { .. } => false,
            Event::GpsOff => false,
            Event::GpsOn => false,
            Event::DataChanged => false,
            Event::WatcherStarted { .. } => false,
            Event::WatcherStopped { .. } => false,
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Event::ReminderFired { .. } => "reminder_fired",
            Event::ReminderDone { .. } => "reminder_done",
            Event::ReminderSnoozed { .. } => "reminder_snoozed",
            Event::GpsOff => "gps_off",
            Event::GpsOn => "gps_on",
            Event::DataChanged => "data_changed",
            Event::WatcherStarted { .. } => "watcher_started",
            Event::WatcherStopped { .. } => "watcher_stopped",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_event_variants_are_covered_without_catch_all() {
        let events = [
            Event::ReminderFired {
                reminder_id: ReminderId::new(2),
                point_id: PointId::new(1),
                trigger: Trigger::Arrival,
                effective_radius_m: 150,
            },
            Event::ReminderDone {
                reminder_id: ReminderId::new(2),
            },
            Event::ReminderSnoozed {
                reminder_id: ReminderId::new(2),
                until_unix_secs: 1_700_000_300,
            },
            Event::GpsOff,
            Event::GpsOn,
            Event::DataChanged,
            Event::WatcherStarted { interval_secs: 5 },
            Event::WatcherStopped {
                reason: WatcherStopReason::GpsOff,
            },
        ];

        let expected = [
            "reminder_fired",
            "reminder_done",
            "reminder_snoozed",
            "gps_off",
            "gps_on",
            "data_changed",
            "watcher_started",
            "watcher_stopped",
        ];

        for (event, expected_kind) in events.iter().zip(expected) {
            assert_eq!(event.kind(), expected_kind);

            let json = serde_json::to_string(event).unwrap();
            let back: Event = serde_json::from_str(&json).unwrap();
            assert_eq!(event, &back);
            assert_eq!(
                serde_json::to_value(event).unwrap()["kind"].as_str(),
                Some(expected_kind)
            );
        }
    }

    #[test]
    fn only_firing_event_is_recognised_as_firing() {
        let event = Event::ReminderFired {
            reminder_id: ReminderId::new(2),
            point_id: PointId::new(1),
            trigger: Trigger::Departure,
            effective_radius_m: 300,
        };
        assert!(event.is_firing());

        let other = Event::GpsOff;
        assert!(!other.is_firing());
    }
}
