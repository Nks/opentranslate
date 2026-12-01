use crate::error::CoreError;
use crate::types::settings::{SettingsPatch, SettingsSnapshot};

/// Wall-clock seam; the harness pins it so `createdAt` and retention cutoffs are reproducible.
pub trait Clock: Send + Sync {
    fn now_ms(&self) -> i64;
    fn now_iso(&self) -> String;
}

/// Id seam; the harness pins it so history row ids are reproducible.
pub trait IdSource: Send + Sync {
    fn uuid_v4(&self) -> String;
}

/// The settings seam the history handlers need; the settings store is ported separately.
pub trait SettingsStore: Send + Sync {
    /// Reads the current snapshot; failures surface as the core's unknown-category errors.
    ///
    /// # Errors
    /// Propagates the settings layer's failures unchanged.
    fn load(&self) -> Result<SettingsSnapshot, CoreError>;

    /// Applies a settings patch through the settings write path.
    ///
    /// # Errors
    /// Propagates validation and write failures, such as the non-boolean `historyEnabled` reject.
    fn save(&self, patch: &SettingsPatch) -> Result<(), CoreError>;
}

const MS_PER_DAY: i64 = 86_400_000;

pub(crate) const RETENTION_30_DAYS_MS: i64 = 30 * MS_PER_DAY;

/// Formats epoch milliseconds exactly as JavaScript `Date.toISOString` renders it.
#[must_use]
pub fn iso_utc(ms: i64) -> String {
    let days = ms.div_euclid(MS_PER_DAY);
    let part_of_day = ms.rem_euclid(MS_PER_DAY);
    let (year, month, day) = civil_from_days(days);
    let hour = part_of_day / 3_600_000;
    let minute = part_of_day % 3_600_000 / 60_000;
    let second = part_of_day % 60_000 / 1_000;
    let millis = part_of_day % 1_000;
    let year_text = if (0..=9999).contains(&year) {
        format!("{year:04}")
    } else if year < 0 {
        format!("-{:06}", -year)
    } else {
        format!("+{year:06}")
    };
    format!("{year_text}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}Z")
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = if month <= 2 { year + 1 } else { year };
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::{RETENTION_30_DAYS_MS, iso_utc};

    #[test]
    fn retention_window_is_exactly_30_days_of_milliseconds() {
        assert_eq!(RETENTION_30_DAYS_MS, 2_592_000_000);
    }

    #[test]
    fn iso_utc_matches_to_isostring_samples() {
        let cases: [(i64, &str); 8] = [
            (0, "1970-01-01T00:00:00.000Z"),
            (1_700_000_000_000, "2023-11-14T22:13:20.000Z"),
            (-1, "1969-12-31T23:59:59.999Z"),
            (-2_592_000_000, "1969-12-02T00:00:00.000Z"),
            (
                1_700_000_000_000 - RETENTION_30_DAYS_MS,
                "2023-10-15T22:13:20.000Z",
            ),
            (253_402_300_799_999, "9999-12-31T23:59:59.999Z"),
            (253_402_300_800_000, "+010000-01-01T00:00:00.000Z"),
            (-62_167_219_200_000, "0000-01-01T00:00:00.000Z"),
        ];
        for (ms, expected) in cases {
            assert_eq!(iso_utc(ms), expected, "case: {ms}");
        }
    }

    #[test]
    fn iso_utc_renders_extended_years_like_to_isostring() {
        assert_eq!(iso_utc(-62_167_219_200_001), "-000001-12-31T23:59:59.999Z");
        assert_eq!(
            iso_utc(8_640_000_000_000_000),
            "+275760-09-13T00:00:00.000Z"
        );
    }
}
