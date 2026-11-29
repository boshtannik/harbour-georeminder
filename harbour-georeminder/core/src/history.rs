use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HistoryAction {
    Fired,
    Done,
    Snoozed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub at_unix_secs: i64,
    pub point_name: String,
    pub text: String,
    pub action: HistoryAction,
    pub snooze_minutes: Option<u32>,
}

impl HistoryEntry {
    pub fn new(
        at_unix_secs: i64,
        point_name: impl Into<String>,
        text: impl Into<String>,
        action: HistoryAction,
    ) -> Self {
        Self {
            at_unix_secs,
            point_name: point_name.into(),
            text: text.into(),
            action,
            snooze_minutes: None,
        }
    }

    pub fn snoozed(
        at_unix_secs: i64,
        point_name: impl Into<String>,
        text: impl Into<String>,
        minutes: u32,
    ) -> Self {
        Self {
            snooze_minutes: Some(minutes),
            ..Self::new(at_unix_secs, point_name, text, HistoryAction::Snoozed)
        }
    }
}

/// Chronological log of user-visible events. There is deliberately no
/// "passed by" action: every crossing produces a real card and a real choice.
pub struct History {
    entries: Vec<HistoryEntry>,
    limit: usize,
}

impl Default for History {
    fn default() -> Self {
        Self::with_limit(Self::DEFAULT_LIMIT)
    }
}

impl History {
    pub const DEFAULT_LIMIT: usize = 200;

    pub fn with_limit(limit: usize) -> Self {
        Self {
            entries: Vec::new(),
            limit,
        }
    }

    pub fn push(&mut self, entry: HistoryEntry) {
        if self.limit == 0 {
            return;
        }
        if self.entries.len() == self.limit {
            self.entries.remove(0);
        }
        self.entries.push(entry);
    }

    /// Восстановить ленту из `history.json`. Переданные записи уже укладываются
    /// в лимит на месте сохранения, поэтому повторно их не обрезаем.
    pub fn from_entries(entries: Vec<HistoryEntry>) -> Self {
        Self {
            entries,
            limit: Self::DEFAULT_LIMIT,
        }
    }

    pub fn entries(&self) -> &[HistoryEntry] {
        &self.entries
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(second: i64) -> HistoryEntry {
        HistoryEntry::new(second, "Дом", "Покормить собаку", HistoryAction::Fired)
    }

    #[test]
    fn entries_keep_insertion_order() {
        let mut history = History::default();
        history.push(entry(10));
        history.push(entry(20));
        assert_eq!(history.entries()[0].at_unix_secs, 10);
        assert_eq!(history.entries()[1].at_unix_secs, 20);
    }

    #[test]
    fn clear_empties_history() {
        let mut history = History::default();
        history.push(entry(10));
        assert!(!history.is_empty());
        history.clear();
        assert!(history.is_empty());
        assert_eq!(history.len(), 0);
    }

    #[test]
    fn limit_drops_oldest_entry() {
        let mut history = History::with_limit(2);
        history.push(entry(1));
        history.push(entry(2));
        history.push(entry(3));
        assert_eq!(history.len(), 2);
        assert_eq!(history.entries()[0].at_unix_secs, 2);
        assert_eq!(history.entries()[1].at_unix_secs, 3);
    }

    #[test]
    fn snooze_entry_keeps_minutes() {
        let entry = HistoryEntry::snoozed(10, "Дом", "Взять ключи", 5);
        assert_eq!(entry.action, HistoryAction::Snoozed);
        assert_eq!(entry.snooze_minutes, Some(5));
    }

    #[test]
    fn all_actions_are_covered_without_catch_all() {
        let actions = [
            HistoryAction::Fired,
            HistoryAction::Done,
            HistoryAction::Snoozed,
        ];
        let expected = ["fired", "done", "snoozed"];
        for (action, tag) in actions.iter().zip(expected) {
            let value = serde_json::to_value(action).unwrap();
            assert_eq!(value.as_str(), Some(tag));
            let back: HistoryAction = serde_json::from_value(value).unwrap();
            assert_eq!(&back, action);
        }
    }

    #[test]
    fn history_entry_json_roundtrip() {
        let entry = HistoryEntry::snoozed(10, "Дом", "Взять ключи", 15);
        let json = serde_json::to_string(&entry).unwrap();
        let back: HistoryEntry = serde_json::from_str(&json).unwrap();
        assert_eq!(entry, back);
    }
}
