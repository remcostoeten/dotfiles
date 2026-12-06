#[cfg(not(target_arch = "wasm32"))]
use chrono::Local;
use chrono::{DateTime, FixedOffset, Utc};
use std::sync::{Arc, Mutex};

pub trait Clock: Send + Sync {
    fn now_utc(&self) -> DateTime<Utc>;

    /// Local UTC offset in seconds (e.g. +3600 for CET, +7200 for CEST).
    fn local_offset_secs(&self) -> i32 {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.now_utc()
                .with_timezone(&Local)
                .offset()
                .local_minus_utc()
        }
        #[cfg(target_arch = "wasm32")]
        {
            0
        }
    }

    fn fixed_offset(&self) -> FixedOffset {
        FixedOffset::east_opt(self.local_offset_secs())
            .unwrap_or_else(|| FixedOffset::east_opt(0).unwrap())
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_utc(&self) -> DateTime<Utc> {
        Utc::now()
    }
}

/// Deterministic clock for unit tests (supports time jumps and timezone/DST shifts).
#[derive(Debug, Clone)]
pub struct FixedClock {
    state: Arc<Mutex<(DateTime<Utc>, i32)>>,
}

impl FixedClock {
    pub fn new(now: DateTime<Utc>) -> Self {
        Self::with_offset(now, 0)
    }

    pub fn with_offset(now: DateTime<Utc>, offset_secs: i32) -> Self {
        Self {
            state: Arc::new(Mutex::new((now, offset_secs))),
        }
    }

    pub fn advance(&self, delta: chrono::Duration) {
        let mut guard = self.state.lock().expect("clock lock");
        guard.0 += delta;
    }

    pub fn set_offset_secs(&self, offset_secs: i32) {
        let mut guard = self.state.lock().expect("clock lock");
        guard.1 = offset_secs;
    }
}

impl Clock for FixedClock {
    fn now_utc(&self) -> DateTime<Utc> {
        self.state.lock().expect("clock lock").0
    }

    fn local_offset_secs(&self) -> i32 {
        self.state.lock().expect("clock lock").1
    }
}
