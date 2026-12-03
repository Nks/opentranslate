#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use opentranslate_core::history::iso_utc;
use opentranslate_core::types::secrets::{SecretsSetRequest, SecretsTestRequest};
use opentranslate_core::{Clock, CoreError, SecretReadObserver, SecretsService, SecretsVault};

pub const START_MS: i64 = 1_700_000_000_000;
pub const START_ISO: &str = "2023-11-14T22:13:20.000Z";
pub const HOUR_MS: i64 = 3_600_000;

static COUNTER: AtomicU64 = AtomicU64::new(0);

pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "translator-rn-secrets-it-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn file_bytes(&self) -> String {
        fs::read_to_string(self.0.join("secrets.json")).unwrap()
    }

    pub fn write_file(&self, text: &str) {
        fs::write(self.0.join("secrets.json"), text).unwrap();
    }

    pub fn entries(&self) -> usize {
        fs::read_dir(&self.0).unwrap().count()
    }

    pub fn has_file(&self) -> bool {
        self.0.join("secrets.json").exists()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub struct FixedClock(AtomicI64);

impl FixedClock {
    pub fn new(ms: i64) -> Self {
        Self(AtomicI64::new(ms))
    }

    pub fn advance_ms(&self, ms: i64) {
        self.0.fetch_add(ms, Ordering::SeqCst);
    }
}

impl Clock for FixedClock {
    fn now_ms(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }

    fn now_iso(&self) -> String {
        iso_utc(self.0.load(Ordering::SeqCst))
    }
}

pub struct Harness {
    pub dir: TempDir,
    pub service: SecretsService,
    pub vault: Arc<SecretsVault>,
    pub clock: Arc<FixedClock>,
    pub reads: Arc<Mutex<Vec<String>>>,
}

pub fn persisted_harness() -> Harness {
    build_harness(false)
}

pub fn build_harness(ephemeral: bool) -> Harness {
    let dir = TempDir::new();
    let clock = Arc::new(FixedClock::new(START_MS));
    let reads = Arc::new(Mutex::new(Vec::new()));
    let reported = reads.clone();
    let observer: SecretReadObserver =
        Arc::new(move |provider_id: &str| reported.lock().unwrap().push(provider_id.to_owned()));
    let vault = Arc::new(if ephemeral {
        SecretsVault::ephemeral(dir.path(), clock.clone(), Some(observer))
    } else {
        SecretsVault::in_memory(dir.path(), clock.clone(), Some(observer))
    });
    Harness {
        service: SecretsService::new(vault.clone()),
        dir,
        vault,
        clock,
        reads,
    }
}

pub fn read_log(reads: &Arc<Mutex<Vec<String>>>) -> Vec<String> {
    reads.lock().unwrap().clone()
}

pub fn set_input(provider_id: &str, secret: &str) -> SecretsSetRequest {
    SecretsSetRequest {
        provider_id: provider_id.to_owned(),
        secret: secret.to_owned(),
    }
}

pub fn test_input(provider_id: &str) -> SecretsTestRequest {
    SecretsTestRequest {
        provider_id: provider_id.to_owned(),
    }
}

pub fn name_and_category(error: &CoreError) -> (String, &'static str) {
    (error.error_name().to_owned(), error.category_id())
}
