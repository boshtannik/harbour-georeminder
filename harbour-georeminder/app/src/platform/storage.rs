use std::path::PathBuf;

pub const APP_DIR: &str = "harbour-georeminder";

/// Where JSON documents live on SFOS and on the host.
pub fn data_dir_from_home(home: &str) -> PathBuf {
    PathBuf::from(home)
        .join(".local")
        .join("share")
        .join(APP_DIR)
}

pub fn data_dir() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/home/defaultuser".to_string());
    data_dir_from_home(&home)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_dir_uses_sfos_layout() {
        assert_eq!(
            data_dir_from_home("/home/defaultuser"),
            PathBuf::from("/home/defaultuser/.local/share/harbour-georeminder")
        );
    }

    #[test]
    fn data_dir_works_with_a_test_home() {
        assert_eq!(
            data_dir_from_home("/tmp/opencode/home"),
            PathBuf::from("/tmp/opencode/home/.local/share/harbour-georeminder")
        );
    }

    #[test]
    fn current_home_produces_an_absolute_path() {
        assert!(data_dir().is_absolute());
    }
}
