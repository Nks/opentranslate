mod settings_common;

use opentranslate_core::settings::{SettingsWriteReason, block_texts};
use opentranslate_core::types::settings::Theme;
use serde_json::{Value, json};
use settings_common::{Fixture, default_file, internal_message};

const FAKE_KEY: &str = "old-inline-value";

#[test]
fn an_inline_key_leaves_the_settings_file_at_load_and_the_rest_stays() {
    let fixture = Fixture::new();
    let mut seeded = default_file();
    seeded["app"]["theme"] = json!("dark");
    seeded["providers"]["google"]["apiKey"] = json!(FAKE_KEY);
    seeded["providers"]["google"]["unknownFutureField"] = json!({ "kept": true });
    seeded["providers"]["libretranslate"]["apiKey"] = json!(FAKE_KEY);
    fixture.seed(&seeded);
    let snapshot = fixture.get();
    assert_eq!(snapshot.app.theme, Theme::Dark);
    let swept_text = fixture.read_text();
    let swept: Value = serde_json::from_str(&swept_text).expect("swept json");
    let mut expected = seeded.clone();
    expected["providers"]["google"]
        .as_object_mut()
        .expect("map")
        .remove("apiKey");
    expected["providers"]["libretranslate"]
        .as_object_mut()
        .expect("map")
        .remove("apiKey");
    assert_eq!(swept, expected);
    assert!(
        !swept_text.contains("apiKey") && !swept_text.contains(FAKE_KEY),
        "the key must leave the file: {swept_text}"
    );
    assert_eq!(fixture.file_mode(), 0o600);
    fixture.get();
    assert_eq!(fixture.read_text(), swept_text);
    let leftovers: Vec<String> = fixture
        .entries()
        .into_iter()
        .filter(|name| name.contains(".tmp-"))
        .collect();
    assert!(leftovers.is_empty(), "temp leftovers: {leftovers:?}");
}

#[test]
fn a_newer_settings_file_with_an_inline_key_is_left_byte_for_byte() {
    let fixture = Fixture::new();
    let seeded =
        format!(r#"{{"schemaVersion":2,"providers":{{"google":{{"apiKey":"{FAKE_KEY}"}}}}}}"#);
    fixture.seed_text(&seeded);
    let snapshot = fixture.get();
    assert_eq!(snapshot.app.debounce_ms, 350);
    let block = fixture.block().expect("a newer file blocks writes");
    assert_eq!(block.reason, SettingsWriteReason::NewerVersion);
    assert_eq!(
        std::fs::read(fixture.file_path()).expect("file"),
        seeded.as_bytes()
    );
    let (_app_text, message) = block_texts(&block);
    assert!(
        !message.contains(FAKE_KEY),
        "the block message must not carry the key: {message}"
    );
}

#[test]
fn a_settings_file_without_a_key_is_not_rewritten_at_load() {
    let fixture = Fixture::new();
    fixture.seed(&default_file());
    let before = std::fs::read(fixture.file_path()).expect("seed bytes");
    fixture.get();
    fixture.get();
    assert_eq!(
        std::fs::read(fixture.file_path()).expect("bytes after load"),
        before
    );
    assert_eq!(fixture.block(), None);
}

#[test]
fn key_field_text_in_values_is_not_treated_as_an_inline_key() {
    let fixture = Fixture::new();
    let seeded = json!({
        "app": { "theme": "light" },
        "providers": {
            "libretranslate": { "enabled": true, "endpoint": "https://x.example/apiKey" },
            "google": { "projectId": "apiKey" }
        }
    });
    fixture.seed(&seeded);
    let before = std::fs::read(fixture.file_path()).expect("seed bytes");
    let snapshot = fixture.get();
    assert_eq!(snapshot.app.theme, Theme::Light);
    assert_eq!(
        std::fs::read(fixture.file_path()).expect("bytes after load"),
        before
    );
    assert!(fixture.block().is_none());
}

#[test]
fn a_sweep_that_cannot_write_leaves_the_store_writable_and_the_next_save_drops_the_key() {
    let fixture = Fixture::new();
    let mut seeded = default_file();
    seeded["providers"]["libretranslate"]["apiKey"] = json!(FAKE_KEY);
    fixture.seed(&seeded);
    fixture.set_dir_mode(0o500);
    let snapshot = fixture.get();
    assert_eq!(snapshot.app.debounce_ms, 350);
    assert!(
        fixture.block().is_none(),
        "a failed sweep must not block the store"
    );
    assert!(
        fixture.read_text().contains(FAKE_KEY),
        "the file must stay as it is while the sweep cannot write"
    );
    let message = internal_message(
        fixture
            .update(json!({ "app": { "debounceMs": 400 } }))
            .expect_err("the unwritable folder must fail the save itself"),
    );
    assert!(
        !message.contains(FAKE_KEY) && !message.contains("apiKey"),
        "the save error must not carry the key: {message}"
    );
    fixture.set_dir_mode(0o700);
    fixture
        .update(json!({ "app": { "debounceMs": 400 } }))
        .expect("the save runs once the folder is writable again");
    assert!(fixture.block().is_none());
    let saved_text = fixture.read_text();
    assert!(
        !saved_text.contains("apiKey") && !saved_text.contains(FAKE_KEY),
        "the next save must drop the key: {saved_text}"
    );
    assert!(saved_text.contains("\"debounceMs\": 400"), "{saved_text}");
}
