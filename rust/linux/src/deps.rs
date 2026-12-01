use std::fmt::Write as _;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use opentranslate_core::deps::{PathDataDir, TokioSleeper};
use opentranslate_core::history::iso_utc;
use opentranslate_core::settings::SettingsPlatform;
use opentranslate_core::{
    Clock, Core, CoreDeps, CoreError, CoreEvents, IdSource, SecretStore, SecretsVault,
};

const RANDOM_DEVICE: &str = "/dev/urandom";
const DATA_DIR_NAME: &str = "opentranslate-desktop";

pub struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> i64 {
        let elapsed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
    }

    fn now_iso(&self) -> String {
        iso_utc(self.now_ms())
    }
}

#[derive(Default)]
pub struct UuidV4Source {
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
        let mut hex = String::with_capacity(32);
        for byte in bytes {
            let _ = write!(hex, "{byte:02x}");
        }
        format!(
            "{}-{}-{}-{}-{}",
            &hex[0..8],
            &hex[8..12],
            &hex[12..16],
            &hex[16..20],
            &hex[20..32]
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

#[must_use]
pub fn resolve_data_dir(xdg_config_home: Option<&str>, home: Option<&str>) -> PathBuf {
    let config_root = match xdg_config_home {
        Some(root) if !root.is_empty() => PathBuf::from(root),
        _ => {
            let home = home.map_or_else(|| PathBuf::from("/"), PathBuf::from);
            home.join(".config")
        }
    };
    config_root.join(DATA_DIR_NAME)
}

#[must_use]
pub fn data_dir() -> PathBuf {
    let xdg = std::env::var_os("XDG_CONFIG_HOME").map(|value| value.to_string_lossy().into_owned());
    let home = std::env::var_os("HOME").map(|value| value.to_string_lossy().into_owned());
    resolve_data_dir(xdg.as_deref(), home.as_deref())
}

pub fn build_core(data_dir: &Path, events: Arc<dyn CoreEvents>) -> Result<Core, CoreError> {
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let keyring_vault = SecretsVault::keyring(data_dir, Arc::clone(&clock), None);
    let vault = if keyring_vault.is_available() {
        keyring_vault
    } else {
        SecretsVault::ephemeral(data_dir, Arc::clone(&clock), None)
    };
    Core::new(CoreDeps {
        clock,
        ids: Arc::new(UuidV4Source::default()),
        data_dir: Arc::new(PathDataDir::new(data_dir)),
        vault,
        platform: SettingsPlatform::Linux,
        events,
        sleeper: Arc::new(TokioSleeper),
    })
}

#[cfg(test)]
mod tests {
    use super::{SystemClock, UuidV4Source, resolve_data_dir};
    use opentranslate_core::{Clock, IdSource};
    use std::path::PathBuf;

    #[test]
    fn now_iso_renders_the_history_timestamp_shape() {
        let text = SystemClock.now_iso();
        assert_eq!(text.chars().count(), 24);
        assert_eq!(&text[4..5], "-");
        assert_eq!(&text[10..11], "T");
        assert_eq!(&text[23..24], "Z");
    }

    #[test]
    fn uuids_are_lowercase_v4_and_unique() {
        let source = UuidV4Source::default();
        let first = source.uuid_v4();
        let second = source.uuid_v4();
        assert_ne!(first, second);
        assert_eq!(first.len(), 36);
        assert_eq!(first.chars().nth(14), Some('4'));
        assert!(first.chars().all(|ch| ch.is_ascii_hexdigit() || ch == '-'));
    }

    #[test]
    fn xdg_config_home_wins_for_the_electron_user_data_folder() {
        assert_eq!(
            resolve_data_dir(Some("/tmp/translator-rn-gtkmain-xdg"), Some("/home/dev")),
            PathBuf::from("/tmp/translator-rn-gtkmain-xdg/opentranslate-desktop")
        );
    }

    #[test]
    fn home_falls_back_to_dot_config_contract_8_data_directory() {
        assert_eq!(
            resolve_data_dir(None, Some("/home/dev")),
            PathBuf::from("/home/dev/.config/opentranslate-desktop")
        );
        assert_eq!(
            resolve_data_dir(Some(""), Some("/home/dev")),
            PathBuf::from("/home/dev/.config/opentranslate-desktop")
        );
    }
}
