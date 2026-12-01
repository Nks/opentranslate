use std::time::Duration;

use crate::history::{Clock, iso_utc};
use crate::http::BoxFuture;
use crate::providers::google::Sleeper;

pub(crate) const FIXED_NOW_MS: i64 = 1_700_000_000_000;

pub(crate) struct FixedClock;

impl Clock for FixedClock {
    fn now_ms(&self) -> i64 {
        FIXED_NOW_MS
    }

    fn now_iso(&self) -> String {
        iso_utc(FIXED_NOW_MS)
    }
}

pub(crate) struct NoopSleeper;

impl Sleeper for NoopSleeper {
    fn sleep(&self, _duration: Duration) -> BoxFuture<'_, ()> {
        Box::pin(async {})
    }
}
