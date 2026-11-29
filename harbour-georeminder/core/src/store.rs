use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
};

use serde::{de::DeserializeOwned, Serialize};

use crate::{
    history::HistoryEntry,
    model::{Point, Reminder},
    settings::Settings,
    traits::Store,
    CoreError, Result,
};

const POINTS_FILE: &str = "points.json";
const REMINDERS_FILE: &str = "reminders.json";
const SETTINGS_FILE: &str = "settings.json";
const HISTORY_FILE: &str = "history.json";

/// JSON files under one directory. Writes go to a temporary file first,
/// then rename, so a crash never leaves a half-written document.
pub struct JsonStore {
    root: PathBuf,
}

impl JsonStore {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    fn load<T: DeserializeOwned + Default>(&self, name: &str) -> Result<T> {
        let path = self.path(name);
        match fs::read(&path) {
            Ok(bytes) if bytes.is_empty() => Ok(T::default()),
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|error| {
                CoreError::new(format!("invalid JSON in {}: {error}", path.display()))
            }),
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(T::default()),
            Err(error) => Err(CoreError::new(format!(
                "cannot read {}: {error}",
                path.display()
            ))),
        }
    }

    fn save<T: Serialize + ?Sized>(&self, name: &str, value: &T) -> Result<()> {
        fs::create_dir_all(&self.root).map_err(|error| {
            CoreError::new(format!(
                "cannot create {}: {error}",
                self.root.display()
            ))
        })?;

        let bytes = serde_json::to_vec_pretty(value)
            .map_err(|error| CoreError::new(format!("cannot encode {name}: {error}")))?;
        let final_path = self.path(name);
        let temp_path = final_path.with_extension("json.tmp");

        fs::write(&temp_path, &bytes)
            .map_err(|error| CoreError::new(format!("cannot write {}: {error}", temp_path.display())))?;
        fs::rename(&temp_path, &final_path).map_err(|error| {
            CoreError::new(format!(
                "cannot rename {} to {}: {error}",
                temp_path.display(),
                final_path.display()
            ))
        })
    }

    pub fn load_settings(&self) -> Result<Settings> {
        self.load(SETTINGS_FILE)
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        self.save(SETTINGS_FILE, settings)
    }
}

impl Store for JsonStore {
    fn load_points(&self) -> Result<Vec<Point>> {
        self.load(POINTS_FILE)
    }

    fn save_points(&self, points: &[Point]) -> Result<()> {
        self.save(POINTS_FILE, points)
    }

    fn load_reminders(&self) -> Result<Vec<Reminder>> {
        self.load(REMINDERS_FILE)
    }

    fn save_reminders(&self, reminders: &[Reminder]) -> Result<()> {
        self.save(REMINDERS_FILE, reminders)
    }

    fn load_history(&self) -> Result<Vec<HistoryEntry>> {
        self.load(HISTORY_FILE)
    }

    fn save_history(&self, entries: &[HistoryEntry]) -> Result<()> {
        self.save(HISTORY_FILE, entries)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;
    use crate::model::{PointId, RadiusMeters, ReminderId, Trigger};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_root() -> PathBuf {
        let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = PathBuf::from("/tmp/opencode")
            .join("georeminder-tests")
            .join(format!("{}-{}", std::process::id(), unique));
        let _ = fs::remove_dir_all(&path);
        path
    }

    fn sample_point() -> Point {
        Point::new(PointId::new(7), "Дом", 46.6247, 7.9916)
    }

    fn sample_reminder() -> Reminder {
        Reminder::new(
            ReminderId::new(3),
            "Покормить собаку",
            PointId::new(7),
            RadiusMeters::new(150).unwrap(),
            Trigger::Arrival,
        )
    }

    #[test]
    fn roundtrip_points_and_reminders() {
        let root = temp_root();
        let store = JsonStore::new(&root);
        store.save_points(&[sample_point()]).unwrap();
        store.save_reminders(&[sample_reminder()]).unwrap();

        assert_eq!(store.load_points().unwrap(), vec![sample_point()]);
        assert_eq!(store.load_reminders().unwrap(), vec![sample_reminder()]);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn missing_files_return_empty_defaults() {
        let root = temp_root();
        let store = JsonStore::new(&root);
        assert!(store.load_points().unwrap().is_empty());
        assert!(store.load_reminders().unwrap().is_empty());
        assert_eq!(store.load_settings().unwrap(), Settings::default());
    }

    #[test]
    fn empty_file_returns_defaults() {
        let root = temp_root();
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join(POINTS_FILE), "").unwrap();

        let store = JsonStore::new(&root);
        assert!(store.load_points().unwrap().is_empty());
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn broken_json_is_error_not_panic() {
        let root = temp_root();
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join(POINTS_FILE), "{not json").unwrap();

        let store = JsonStore::new(&root);
        let error = store.load_points().unwrap_err();
        assert!(error.message().contains("invalid JSON"));
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn history_roundtrip_and_missing_file() {
        use crate::history::{HistoryAction, HistoryEntry};

        let root = temp_root();
        let store = JsonStore::new(&root);
        assert!(store.load_history().unwrap().is_empty());

        let entries = vec![HistoryEntry::new(
            1_700_000_100,
            "Дом",
            "Вынести мусор",
            HistoryAction::Done,
        )];
        store.save_history(&entries).unwrap();
        assert_eq!(store.load_history().unwrap(), entries);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn settings_roundtrip() {
        let root = temp_root();
        let store = JsonStore::new(&root);
        let settings = crate::settings::Settings {
            poll_interval: crate::settings::PollInterval::S30,
            warn_gps_off: false,
        };
        store.save_settings(&settings).unwrap();
        assert_eq!(store.load_settings().unwrap(), settings);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn save_renames_temp_file_and_overwrites() {
        let root = temp_root();
        let store = JsonStore::new(&root);
        store.save_points(&[sample_point()]).unwrap();
        assert!(root.join(POINTS_FILE).exists());
        assert!(!root.join("points.json.tmp").exists());

        store.save_points(&[]).unwrap();
        assert!(store.load_points().unwrap().is_empty());
        fs::remove_dir_all(&root).unwrap();
    }
}
