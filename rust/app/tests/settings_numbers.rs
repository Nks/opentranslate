mod settings_common;

use serde_json::json;
use settings_common::Fixture;

#[test]
fn response_and_file_numbers_stay_plain_integers() {
    let fixture = Fixture::new();
    let snapshot = fixture
        .update(json!({
            "app": {"debounceMs": 600},
            "providers": {"libretranslate": {"requestTimeoutMs": 20_000}}
        }))
        .expect("update");
    let wire = serde_json::to_string(&snapshot).expect("serializable");
    assert!(wire.contains("\"debounceMs\":600"));
    assert!(!wire.contains("600.0"));
    let text = fixture.read_text();
    assert!(text.contains("\"debounceMs\": 600,"));
    assert!(text.contains("\"requestTimeoutMs\": 20000,"));
    assert_eq!(fixture.get().app.debounce_ms, 600);
    assert_eq!(
        fixture.get().providers["libretranslate"]["requestTimeoutMs"],
        json!(20_000)
    );
}

#[test]
fn integer_valued_file_numbers_keep_their_value_and_type() {
    let fixture = Fixture::new();
    fixture.seed_text(
        r#"{"app":{"debounceMs":350,"advanced":{"requestTimeoutMs":15000}},"providers":{"google":{"requestTimeoutMs":15000}}}"#,
    );
    let snapshot = fixture.get();
    assert_eq!(snapshot.app.debounce_ms, 350);
    assert_eq!(snapshot.app.advanced.request_timeout_ms, 15_000);
    assert_eq!(
        snapshot.providers["google"]["requestTimeoutMs"],
        json!(15_000)
    );
}
