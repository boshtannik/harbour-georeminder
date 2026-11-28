use std::time::{SystemTime, UNIX_EPOCH};

pub trait Clock: Send + Sync {
    fn now_unix_secs(&self) -> i64;
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_unix_secs(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs() as i64)
            .unwrap_or(0)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FakeClock {
    pub now_unix_secs: i64,
}

impl FakeClock {
    pub fn at(now_unix_secs: i64) -> Self {
        Self { now_unix_secs }
    }
}

impl Clock for FakeClock {
    fn now_unix_secs(&self) -> i64 {
        self.now_unix_secs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fake_clock_returns_its_value() {
        let clock = FakeClock::at(1_700_000_000);
        assert_eq!(clock.now_unix_secs(), 1_700_000_000);
    }

    #[test]
    fn fake_clock_can_be_moved_backwards() {
        let mut clock = FakeClock::at(100);
        clock.now_unix_secs = 50;
        assert_eq!(clock.now_unix_secs(), 50);
    }

    #[test]
    fn system_clock_is_after_epoch() {
        assert!(SystemClock.now_unix_secs() > 0);
    }
}
