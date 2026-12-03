use std::path::{Path, PathBuf};
use std::sync::Arc;

#[cfg(unix)]
use std::fs::Permissions;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;

use crate::error::CoreError;
use crate::secrets::backend::InMemoryBackend;
use crate::secrets::metadata::{MetadataEntries, MetadataEntry, MetadataFile};
use crate::secrets::store::SecretStore;
use crate::secrets::tests::FixedClock;
use crate::secrets::vault::Vault;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "translator-rn-secrets-metadata-cases-ut-{}-{}",
        name,
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

fn clock() -> Arc<FixedClock> {
    Arc::new(FixedClock::new(1_700_000_000_000))
}

fn file_over(dir: &Path) -> MetadataFile {
    MetadataFile::new(dir, clock())
}

fn vault_over(dir: &Path) -> Vault {
    Vault::new(Arc::new(InMemoryBackend::accepting()), dir, clock(), None)
}

fn entry(cipher: Option<&str>, last_updated: Option<&str>) -> MetadataEntry {
    MetadataEntry {
        cipher: cipher.map(str::to_owned),
        last_updated: last_updated.map(str::to_owned),
    }
}

fn entries(pairs: &[(&str, MetadataEntry)]) -> MetadataEntries {
    let mut map = MetadataEntries::new();
    for (key, value) in pairs {
        map.insert((*key).to_owned(), value.clone());
    }
    map
}

fn quarantined(dir: &Path, suffix: &str) -> PathBuf {
    dir.join(format!(
        "secrets.json.corrupted-2023-11-14T22-13-20-000Z{suffix}"
    ))
}

fn assert_cause_failure(error: &CoreError, base: &str, case: &str) {
    assert_eq!(error.category_id(), "unknown", "case: {case}");
    assert_eq!(error.error_name(), "Error", "case: {case}");
    assert_eq!(
        error.parts().app_text,
        error.parts().message,
        "case: {case}"
    );
    assert_eq!(error.parts().detail, None, "case: {case}");
    assert!(
        error
            .parts()
            .app_text
            .strip_prefix(&format!("{base}: "))
            .is_some_and(|cause| !cause.is_empty()),
        "case: {case}, text: {}",
        error.parts().app_text
    );
}

#[test]
fn missing_file_reads_empty_and_creates_nothing() {
    let dir = scratch("missing");
    let file = file_over(&dir);
    assert!(file.load().unwrap().is_empty());
    assert!(!dir.exists());
}

#[test]
fn corrupt_file_is_quarantined_and_reads_as_empty_metadata() {
    let dir = scratch("corrupt");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("secrets.json"), "{x").unwrap();
    let file = file_over(&dir);
    assert!(file.load().unwrap().is_empty());
    assert!(!dir.join("secrets.json").exists());
    assert_eq!(
        std::fs::read_to_string(quarantined(&dir, "")).unwrap(),
        "{x"
    );
    let written = entries(&[("google", entry(None, Some("t")))]);
    file.persist(&written).unwrap();
    assert_eq!(file.load().unwrap(), written);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn repeat_corruptions_get_incremented_suffixes_and_never_overwrite() {
    let dir = scratch("corrupt-repeat");
    std::fs::create_dir_all(&dir).unwrap();
    let file = file_over(&dir);
    for (text, suffix) in [("{x", ""), ("{y", "-1"), ("{z", "-2")] {
        std::fs::write(dir.join("secrets.json"), text).unwrap();
        assert!(file.load().unwrap().is_empty(), "case: {text}");
        assert_eq!(
            std::fs::read_to_string(quarantined(&dir, suffix)).unwrap(),
            text
        );
    }
    assert!(!dir.join("secrets.json").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn non_object_roots_are_damage_and_are_quarantined() {
    for (index, text) in ["null", "5", "\"hi\"", "[1,2]", "true"]
        .into_iter()
        .enumerate()
    {
        let dir = scratch(&format!("non-object-{index}"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("secrets.json"), text).unwrap();
        let file = file_over(&dir);
        assert!(file.load().unwrap().is_empty(), "case: {text}");
        assert!(!dir.join("secrets.json").exists(), "case: {text}");
        assert_eq!(
            std::fs::read_to_string(quarantined(&dir, "")).unwrap(),
            text,
            "case: {text}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn non_utf8_bytes_are_damage_and_are_quarantined() {
    let dir = scratch("non-utf8");
    std::fs::create_dir_all(&dir).unwrap();
    let damaged: Vec<u8> = vec![b'{', b'"', 0xFF, 0xFE, b'"'];
    std::fs::write(dir.join("secrets.json"), &damaged).unwrap();
    let file = file_over(&dir);
    assert!(file.load().unwrap().is_empty());
    assert!(!dir.join("secrets.json").exists());
    assert_eq!(std::fs::read(quarantined(&dir, "")).unwrap(), damaged);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[cfg(unix)]
#[test]
fn a_damaged_file_that_cannot_be_set_aside_is_reported_and_left_whole() {
    let dir = scratch("quarantine-refused");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("secrets.json"), "{x").unwrap();
    let file = file_over(&dir);
    std::fs::set_permissions(&dir, Permissions::from_mode(0o500)).unwrap();
    let error = file.load().unwrap_err();
    std::fs::set_permissions(&dir, Permissions::from_mode(0o700)).unwrap();
    assert_cause_failure(
        &error,
        "The damaged secrets file could not be set aside",
        "quarantine refused",
    );
    assert_eq!(
        std::fs::read_to_string(dir.join("secrets.json")).unwrap(),
        "{x"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn unreadable_file_reports_a_plain_app_failure() {
    let dir = scratch("unreadable");
    std::fs::create_dir_all(dir.join("secrets.json")).unwrap();
    let file = file_over(&dir);
    let error = file.load().unwrap_err();
    assert_cause_failure(
        &error,
        "The secrets file could not be read",
        "unreadable file",
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn foreign_blob_entry_reports_absent() {
    let dir = scratch("foreign");
    let vault = vault_over(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("secrets.json"),
        r#"{"google":{"cipher":"electron-safe-storage","lastUpdated":"2024-01-01T00:00:00.000Z"}}"#,
    )
    .unwrap();
    assert_eq!(vault.test("google").unwrap(), (false, None));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn legacy_cipher_entry_survives_a_write_for_another_provider() {
    let dir = scratch("legacy-kept");
    let vault = vault_over(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("secrets.json"),
        r#"{"google":{"cipher":"YWJjKz0rLy9kZQ==","lastUpdated":"2024-01-01T00:00:00.000Z"}}"#,
    )
    .unwrap();
    vault.set("libretranslate", "s").unwrap();
    let raw = std::fs::read_to_string(dir.join("secrets.json")).unwrap();
    assert_eq!(
        raw,
        "{\n  \"google\": {\n    \"cipher\": \"YWJjKz0rLy9kZQ==\",\n    \"lastUpdated\": \"2024-01-01T00:00:00.000Z\"\n  },\n  \"libretranslate\": {\n    \"lastUpdated\": \"2023-11-14T22:13:20.000Z\"\n  }\n}"
    );
    assert_eq!(vault.test("google").unwrap(), (false, None));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn metadata_entry_is_replaced_without_the_secret_field() {
    let dir = scratch("entry-shape");
    let vault = vault_over(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("secrets.json"),
        "{\"google\":{\"cipher\":\"blob\",\"lastUpdated\":\"old\"},\"libretranslate\":{\"lastUpdated\":\"keep\"}}",
    )
    .unwrap();
    vault.set("google", "s").unwrap();
    let raw = std::fs::read_to_string(dir.join("secrets.json")).unwrap();
    assert_eq!(
        raw,
        "{\n  \"google\": {\n    \"lastUpdated\": \"2023-11-14T22:13:20.000Z\"\n  },\n  \"libretranslate\": {\n    \"lastUpdated\": \"keep\"\n  }\n}"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn metadata_is_reread_on_every_call() {
    let dir = scratch("fresh-read");
    let vault = vault_over(&dir);
    vault.set("google", "s").unwrap();
    std::fs::write(
        dir.join("secrets.json"),
        r#"{"google":{"lastUpdated":"hand-edited"}}"#,
    )
    .unwrap();
    assert_eq!(
        vault.test("google").unwrap(),
        (true, Some("hand-edited".to_owned()))
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn the_entry_debug_never_shows_the_cipher() {
    let with_cipher = entry(Some("old-encrypted-blob"), Some("2024-01-01T00:00:00.000Z"));
    let text = format!("{with_cipher:?}");
    assert!(!text.contains("old-encrypted-blob"), "leaked: {text}");
    assert!(text.contains("<redacted>"));
    assert!(text.contains("2024-01-01T00:00:00.000Z"));
    let without_cipher = entry(None, Some("2024-01-01T00:00:00.000Z"));
    assert_eq!(
        format!("{without_cipher:?}"),
        "MetadataEntry { cipher: None, last_updated: Some(\"2024-01-01T00:00:00.000Z\") }"
    );
}
