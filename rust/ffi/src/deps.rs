use std::fs::File;
use std::io::Read;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;

use opentranslate_core::deps::{Clock, CoreEvents, DataDir, IdSource, PathDataDir, TokioSleeper};
use opentranslate_core::settings::SettingsPlatform;
use opentranslate_core::{Core, CoreDeps, CoreError, SecretStore, SecretsVault};

const RANDOM_DEVICE: &str = "/dev/urandom";

pub(crate) struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> i64 {
        let elapsed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
    }

    fn now_iso(&self) -> String {
        let millis = self.now_ms();
        let seconds = millis.div_euclid(1000);
        let fraction = millis.rem_euclid(1000);
        let days = seconds.div_euclid(86_400);
        let seconds_of_day = seconds.rem_euclid(86_400);
        let (year, month, day) = civil_from_days(days);
        let hour = seconds_of_day / 3600;
        let minute = seconds_of_day % 3600 / 60;
        let second = seconds_of_day % 60;
        let year = i32::try_from(year).unwrap_or(i32::MAX);
        format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{fraction:03}Z")
    }
}

fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let shifted = days_since_epoch + 719_468;
    let era = if shifted >= 0 {
        shifted
    } else {
        shifted - 146_096
    } / 146_097;
    let day_of_era = u32::try_from(shifted - era * 146_097).unwrap_or(u32::MAX);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = i64::from(year_of_era) + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    };
    let year = if month <= 2 { year + 1 } else { year };
    (year, month, day)
}

#[derive(Default)]
pub(crate) struct UuidV4Source {
    counter: AtomicU64,
}

impl IdSource for UuidV4Source {
    fn uuid_v4(&self) -> String {
        let mut bytes = [0_u8; 16];
        if !fill_random(&mut bytes) {
            self.fill_counter_fallback(&mut bytes);
        }
        bytes[6] = (bytes[6] & 0x0f) | 0x40;
        bytes[8] = (bytes[8] & 0x3f) | 0x80;
        let [
            a0,
            a1,
            a2,
            a3,
            b0,
            b1,
            c0,
            c1,
            d0,
            d1,
            e0,
            e1,
            e2,
            e3,
            e4,
            e5,
        ] = bytes;
        format!(
            "{a0:02x}{a1:02x}{a2:02x}{a3:02x}-{b0:02x}{b1:02x}-{c0:02x}{c1:02x}-{d0:02x}{d1:02x}-{e0:02x}{e1:02x}{e2:02x}{e3:02x}{e4:02x}{e5:02x}"
        )
    }
}

impl UuidV4Source {
    fn fill_counter_fallback(&self, bytes: &mut [u8; 16]) {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let counter = self.counter.fetch_add(1, Ordering::SeqCst);
        bytes[..8].copy_from_slice(&u64::try_from(nanos).unwrap_or(u64::MAX).to_le_bytes());
        bytes[8..].copy_from_slice(&counter.to_le_bytes());
    }
}

fn fill_random(bytes: &mut [u8; 16]) -> bool {
    let Ok(mut file) = File::open(RANDOM_DEVICE) else {
        return false;
    };
    file.read_exact(bytes).is_ok()
}

pub(crate) fn build_core(data_dir: &Path, events: Arc<dyn CoreEvents>) -> Result<Core, CoreError> {
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let keyring_vault = SecretsVault::keyring(data_dir, Arc::clone(&clock), None);
    let vault = if keyring_vault.is_available() {
        keyring_vault
    } else {
        SecretsVault::ephemeral(data_dir, Arc::clone(&clock), None)
    };
    assemble_core(data_dir, clock, vault, events)
}

#[cfg(feature = "test-vault")]
pub(crate) fn build_core_with_test_vault(
    data_dir: &Path,
    events: Arc<dyn CoreEvents>,
) -> Result<Core, CoreError> {
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let vault = SecretsVault::in_memory(data_dir, Arc::clone(&clock), None);
    assemble_core(data_dir, clock, vault, events)
}

fn assemble_core(
    data_dir: &Path,
    clock: Arc<dyn Clock>,
    vault: SecretsVault,
    events: Arc<dyn CoreEvents>,
) -> Result<Core, CoreError> {
    let data: Arc<dyn DataDir> = Arc::new(PathDataDir::new(data_dir));
    Core::new(CoreDeps {
        clock,
        ids: Arc::new(UuidV4Source::default()),
        data_dir: data,
        vault,
        platform: current_platform(),
        events,
        sleeper: Arc::new(TokioSleeper),
    })
}

#[must_use]
pub(crate) fn current_platform() -> SettingsPlatform {
    if cfg!(target_os = "macos") {
        SettingsPlatform::Darwin
    } else {
        SettingsPlatform::Linux
    }
}

#[cfg(test)]
mod tests {
    use super::{SystemClock, UuidV4Source, civil_from_days, current_platform};
    use opentranslate_core::deps::{Clock, IdSource};

    #[test]
    fn settings_platform_follows_the_build_target() {
        let expected = if cfg!(target_os = "macos") {
            "darwin"
        } else {
            "linux"
        };
        assert_eq!(current_platform().as_str(), expected);
    }

    #[test]
    fn now_iso_renders_the_injected_clock_shape() {
        let text = SystemClock.now_iso();
        let bytes: Vec<char> = text.chars().collect();
        assert_eq!(bytes.len(), 24);
        assert_eq!(bytes[4], '-');
        assert_eq!(bytes[7], '-');
        assert_eq!(bytes[10], 'T');
        assert_eq!(bytes[13], ':');
        assert_eq!(bytes[16], ':');
        assert_eq!(bytes[19], '.');
        assert_eq!(bytes[23], 'Z');
    }

    #[test]
    fn civil_from_days_matches_known_dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
        assert_eq!(civil_from_days(19_542), (2023, 7, 4));
        assert_eq!(civil_from_days(19_543), (2023, 7, 5));
        assert_eq!(civil_from_days(20_089), (2025, 1, 1));
    }

    #[test]
    fn uuid_is_lowercase_v4_and_unique() {
        let source = UuidV4Source::default();
        let first = source.uuid_v4();
        let second = source.uuid_v4();
        assert_ne!(first, second);
        assert_eq!(first.len(), 36);
        assert_eq!(first.chars().nth(14), Some('4'));
        assert!(first.chars().all(|ch| ch.is_ascii_hexdigit() || ch == '-'));
        assert_eq!(first, first.to_lowercase());
    }

    #[test]
    fn now_ms_is_the_epoch_in_milliseconds() {
        assert!(SystemClock.now_ms() > 1_700_000_000_000);
    }
}
