mod settings_common;

use serde_json::json;
use settings_common::Fixture;

#[test]
fn response_numbers_use_js_number_spelling() {
    let fixture = Fixture::new();
    let snapshot = fixture
        .update(json!({
            "app": {"debounceMs": 600.0},
            "providers": {"libretranslate": {"requestTimeoutMs": 15000.0}}
        }))
        .expect("update");
    let wire = serde_json::to_string(&snapshot).expect("serializable");
    assert!(!wire.contains("600.0"));
    assert!(!wire.contains("15000.0"));
    assert!(wire.contains("\"debounceMs\":600"));
    let text = fixture.read_text();
    assert!(text.contains("\"debounceMs\": 600,"));
    assert!(text.contains("\"requestTimeoutMs\": 15000,"));
}
