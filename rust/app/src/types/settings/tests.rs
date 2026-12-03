use super::{GoogleAuthMode, GoogleEdition, GoogleSettings, LibreSettings};

#[test]
fn google_settings_carry_no_key_field_and_print_their_own_fields() {
    let settings = GoogleSettings {
        enabled: true,
        auth_mode: GoogleAuthMode::ApiKey,
        project_id: "quiet-project".to_owned(),
        credentials_json_path: "/app/creds.json".to_owned(),
        edition: GoogleEdition::Basic,
        location: None,
        request_timeout_ms: 15000,
    };
    let text = format!("{settings:?}");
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
    assert!(
        !text.contains("api_key") && !text.contains("apiKey"),
        "{text} gained a key field"
    );
}

#[test]
fn libre_settings_carry_no_key_field_and_print_their_own_fields() {
    let settings = LibreSettings {
        enabled: true,
        endpoint: "https://libretranslate.example".to_owned(),
        request_timeout_ms: 15000,
        allow_self_signed_tls: false,
    };
    let text = format!("{settings:?}");
    assert!(text.contains("enabled: true"), "{text}");
    assert!(
        text.contains("endpoint: \"https://libretranslate.example\""),
        "{text}"
    );
    assert!(text.contains("request_timeout_ms: 15000"), "{text}");
    assert!(text.contains("allow_self_signed_tls: false"), "{text}");
    assert!(
        !text.contains("api_key") && !text.contains("apiKey"),
        "{text} gained a key field"
    );
}
