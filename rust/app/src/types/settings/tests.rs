use super::{GoogleAuthMode, GoogleEdition, GoogleSettings, LibreSettings};

#[test]
fn google_settings_debug_never_shows_an_api_key() {
    let settings = GoogleSettings {
        enabled: true,
        auth_mode: GoogleAuthMode::ApiKey,
        project_id: "quiet-project".to_owned(),
        credentials_json_path: "/app/creds.json".to_owned(),
        api_key: Some("zv-secret-value".to_owned()),
        edition: GoogleEdition::Basic,
        location: None,
        request_timeout_ms: 15000,
    };
    let text = format!("{settings:?}");
    assert!(!text.contains("zv-secret-value"), "{text}");
    assert!(text.contains("\"[redacted]\""), "{text}");
    assert!(text.contains("enabled: true"), "{text}");
    assert!(text.contains("auth_mode: ApiKey"), "{text}");
    assert!(text.contains("project_id: \"quiet-project\""), "{text}");
    assert!(
        text.contains("credentials_json_path: \"/app/creds.json\""),
        "{text}"
    );
    assert!(text.contains("edition: Basic"), "{text}");
    assert!(text.contains("location: None"), "{text}");
    assert!(text.contains("request_timeout_ms: 15000"), "{text}");

    let without_key = GoogleSettings {
        api_key: None,
        ..settings
    };
    assert!(!format!("{without_key:?}").contains("[redacted]"));
}

#[test]
fn libre_settings_debug_never_shows_an_api_key() {
    let settings = LibreSettings {
        enabled: true,
        endpoint: "https://libretranslate.example".to_owned(),
        api_key: Some("zv-secret-value".to_owned()),
        request_timeout_ms: 15000,
        allow_self_signed_tls: false,
    };
    let text = format!("{settings:?}");
    assert!(!text.contains("zv-secret-value"), "{text}");
    assert!(text.contains("\"[redacted]\""), "{text}");
    assert!(text.contains("enabled: true"), "{text}");
    assert!(
        text.contains("endpoint: \"https://libretranslate.example\""),
        "{text}"
    );
    assert!(text.contains("request_timeout_ms: 15000"), "{text}");
    assert!(text.contains("allow_self_signed_tls: false"), "{text}");

    let without_key = LibreSettings {
        api_key: None,
        ..settings
    };
    assert!(!format!("{without_key:?}").contains("[redacted]"));
}
