use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::secrets::backend::InMemoryBackend;
use crate::secrets::metadata::{MetadataDocument, MetadataFile};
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

fn entries(pairs: &[(&str, Value)]) -> Map<String, Value> {
    let mut map = Map::new();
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

#[test]
fn missing_file_reads_empty_and_creates_nothing() {
    let dir = scratch("missing");
    let file = file_over(&dir);
    assert!(matches!(
        file.load().unwrap(),
        MetadataDocument::Entries(map) if map.is_empty()
    ));
    assert!(!dir.exists());
}

#[test]
fn corrupt_file_is_quarantined_and_reads_as_empty_metadata() {
    let dir = scratch("corrupt");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("secrets.json"), "{x").unwrap();
    let file = file_over(&dir);
    assert!(matches!(
        file.load().unwrap(),
        MetadataDocument::Entries(map) if map.is_empty()
    ));
    assert!(!dir.join("secrets.json").exists());
    assert_eq!(
        std::fs::read_to_string(quarantined(&dir, "")).unwrap(),
        "{x"
    );
    let written = entries(&[("google", json!({"lastUpdated": "t"}))]);
    file.persist(&written).unwrap();
    match file.load().unwrap() {
        MetadataDocument::Entries(loaded) => assert_eq!(loaded, written),
        MetadataDocument::NonObject(_) => panic!("reloaded document lost its entries"),
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn repeat_corruptions_get_incremented_suffixes_and_never_overwrite() {
    let dir = scratch("corrupt-repeat");
    std::fs::create_dir_all(&dir).unwrap();
    let file = file_over(&dir);
    for (text, suffix) in [("{x", ""), ("{y", "-1"), ("{z", "-2")] {
        std::fs::write(dir.join("secrets.json"), text).unwrap();
        assert!(matches!(
            file.load().unwrap(),
            MetadataDocument::Entries(map) if map.is_empty()
        ));
        assert_eq!(
            std::fs::read_to_string(quarantined(&dir, suffix)).unwrap(),
            text
        );
    }
    assert!(!dir.join("secrets.json").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn non_object_documents_keep_their_shape() {
    let dir = scratch("non-object");
    std::fs::create_dir_all(&dir).unwrap();
    for text in ["null", "5", "\"hi\"", "[1,2]", "true"] {
        std::fs::write(dir.join("secrets.json"), text).unwrap();
        let file = file_over(&dir);
        let expected: Value = serde_json::from_str(text).unwrap();
        match file.load().unwrap() {
            MetadataDocument::NonObject(shape) => {
                assert_eq!(shape, expected, "case: {text}");
            }
            MetadataDocument::Entries(_) => panic!("document lost its shape: {text}"),
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn persist_writes_stringify_indent_two_bytes_without_trailing_newline() {
    let dir = scratch("bytes");
    let file = file_over(&dir);
    let written = entries(&[
        (
            "google",
            json!({"cipher": "blob", "lastUpdated": "2023-11-14T22:13:20.000Z"}),
        ),
        (
            "libretranslate",
            json!({"lastUpdated": "2023-11-14T22:13:21.000Z"}),
        ),
    ]);
    file.persist(&written).unwrap();
    let raw = std::fs::read_to_string(dir.join("secrets.json")).unwrap();
    let expected = "{\n  \"google\": {\n    \"cipher\": \"blob\",\n    \"lastUpdated\": \"2023-11-14T22:13:20.000Z\"\n  },\n  \"libretranslate\": {\n    \"lastUpdated\": \"2023-11-14T22:13:21.000Z\"\n  }\n}";
    assert_eq!(raw, expected);
    assert!(!dir.join("secrets.json.tmp").exists());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn persist_creates_missing_parent_directories() {
    let base = scratch("nested");
    let dir = base.join("deeper");
    let file = MetadataFile::new(&dir, clock());
    file.persist(&Map::new()).unwrap();
    assert!(dir.join("secrets.json").exists());
    std::fs::remove_dir_all(&base).unwrap();
}

#[test]
fn unreadable_file_reports_an_error_named_failure() {
    let dir = scratch("unreadable");
    std::fs::create_dir_all(dir.join("secrets.json")).unwrap();
    let file = file_over(&dir);
    let error = file.load().unwrap_err();
    assert_eq!(error.category_id(), "unknown");
    assert_eq!(error.error_name(), "Error");
    assert_eq!(error.parts().app_text, "");
    assert!(error.parts().detail.is_some());
    std::fs::remove_dir_all(&dir).unwrap();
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
