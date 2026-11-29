use std::sync::Mutex;

use georeminder_core::{
    events::Event,
    traits::Notifier,
};

/// Everything QML needs to show `Nemo.Notifications` and pick a sound.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotificationRequest {
    pub title: String,
    pub body: String,
    pub hint: String,
}

impl NotificationRequest {
    pub fn new(title: impl Into<String>, body: impl Into<String>, hint: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            body: body.into(),
            hint: hint.into(),
        }
    }
}

/// Builds a banner from a firing event and the names known to the service.
pub fn request_for_firing(event: &Event, point_name: &str, text: &str) -> Option<NotificationRequest> {
    match event {
        Event::ReminderFired { trigger, .. } => {
            let (when, hint) = match trigger {
                georeminder_core::model::Trigger::Arrival => ("Прибытие", "arrival"),
                georeminder_core::model::Trigger::Departure => ("Уход", "departure"),
                georeminder_core::model::Trigger::Both => ("Локация", "crossing"),
            };
            Some(NotificationRequest::new(
                format!("{point_name} · {when}"),
                text,
                hint,
            ))
        }
        _ => None,
    }
}

/// Headless notifier: records events so the M6 bridge can drain them into
/// QML signals. The `Notifier` trait comes from the pure core.
#[derive(Debug, Default)]
pub struct EventSink {
    events: Mutex<Vec<Event>>,
}

impl EventSink {
    pub fn drain(&self) -> Vec<Event> {
        std::mem::take(&mut self.events.lock().expect("sink lock is healthy"))
    }

    pub fn len(&self) -> usize {
        self.events.lock().expect("sink lock is healthy").len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Notifier for EventSink {
    fn notify(&self, event: &Event) {
        self.events
            .lock()
            .expect("sink lock is healthy")
            .push(event.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use georeminder_core::model::{PointId, ReminderId, Trigger};

    fn firing(trigger: Trigger) -> Event {
        Event::ReminderFired {
            reminder_id: ReminderId::new(1),
            point_id: PointId::new(1),
            trigger,
            effective_radius_m: 150,
        }
    }

    #[test]
    fn firing_becomes_a_notification() {
        let request = request_for_firing(&firing(Trigger::Departure), "Дом", "Взять ключи").unwrap();
        assert_eq!(request.title, "Дом · Уход");
        assert_eq!(request.body, "Взять ключи");
        assert_eq!(request.hint, "departure");
    }

    #[test]
    fn other_events_do_not_become_notifications() {
        assert!(request_for_firing(&Event::GpsOff, "Дом", "Взять ключи").is_none());
    }

    #[test]
    fn sink_collects_and_drains() {
        let sink = EventSink::default();
        sink.notify(&Event::GpsOn);
        sink.notify(&Event::GpsOff);
        assert_eq!(sink.len(), 2);
        assert_eq!(sink.drain().len(), 2);
        assert!(sink.is_empty());
    }
}
