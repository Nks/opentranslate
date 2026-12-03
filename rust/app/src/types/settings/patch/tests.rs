use std::collections::HashMap;

use super::{ProviderSettingsPatch, SettingsPatch};
use crate::types::providers::ProviderValue;

#[test]
fn patch_debug_never_shows_an_api_key() {
    let patch = SettingsPatch {
        app: None,
        providers: HashMap::from([(
            "google".to_owned(),
            ProviderSettingsPatch {
                values: HashMap::from([
                    ("apiKey".to_owned(), ProviderValue::text("zv-secret-value")),
                    ("enabled".to_owned(), ProviderValue::from(true)),
                    (
                        "requestTimeoutMs".to_owned(),
                        ProviderValue::from(15000_u32),
                    ),
                    ("projectNumber".to_owned(), ProviderValue::Clear),
                ]),
            },
        )]),
    };
    let text = format!("{patch:?}");
    assert!(!text.contains("zv-secret-value"), "{text}");
    assert!(text.contains("\"[redacted]\""), "{text}");
    assert!(text.contains("apiKey"), "{text}");
    assert!(text.contains("app: None"), "{text}");
    assert!(text.contains("enabled"), "{text}");
    assert!(text.contains("Boolean { value: true }"), "{text}");
    assert!(text.contains("Number { value: 15000 }"), "{text}");
    assert!(text.contains("Clear"), "{text}");

    let without_key = SettingsPatch {
        app: None,
        providers: HashMap::from([(
            "google".to_owned(),
            ProviderSettingsPatch {
                values: HashMap::from([("enabled".to_owned(), ProviderValue::from(false))]),
            },
        )]),
    };
    assert!(!format!("{without_key:?}").contains("[redacted]"));
}
