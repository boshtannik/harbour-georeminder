pub mod clock;
pub mod commands;
pub mod engine;
pub mod events;
pub mod geo;
pub mod history;
pub mod model;
pub mod settings;
pub mod store;
pub mod traits;
pub mod watcher;

use std::fmt;

pub type Result<T> = std::result::Result<T, CoreError>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreError {
    message: String,
}

impl CoreError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for CoreError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_error_keeps_message() {
        let error = CoreError::new("bad radius");
        assert_eq!(error.message(), "bad radius");
        assert_eq!(error.to_string(), "bad radius");
    }
}
