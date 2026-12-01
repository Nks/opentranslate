mod secrets_harness;

use secrets_harness::{
    HOUR_MS, START_ISO, build_harness, name_and_category, persisted_harness, set_input, test_input,
};

use opentranslate_core::SecretStore;
use serde_json::{Value, json};

#[test]
fn case25_stored_set_then_test_answers_and_the_file_holds_only_metadata() {
    let h = persisted_harness();
    let response = h
        .service
        .secrets_set(&set_input(
            json!({"providerId":"libretranslate","secret":"hunter2"}),
        ))
        .unwrap();
    assert!(response.stored);
    assert!(!response.ephemeral);
    let presence = h
        .service
        .secrets_test(&test_input(json!({"providerId":"libretranslate"})))
        .unwrap();
    assert!(presence.present);
    assert_eq!(presence.last_updated.as_deref(), Some(START_ISO));
    assert_eq!(
        h.dir.file_bytes(),
        format!("{{\n  \"libretranslate\": {{\n    \"lastUpdated\": \"{START_ISO}\"\n  }}\n}}")
    );
    assert!(!h.dir.file_bytes().contains("hunter2"));
    assert!(!h.dir.path().join("secrets.json.tmp").exists());
}

#[test]
fn case26_test_on_fresh_dir_is_absent_and_creates_nothing() {
    let h = persisted_harness();
    let presence = h
        .service
        .secrets_test(&test_input(json!({"providerId":"libretranslate"})))
        .unwrap();
    assert_eq!(
        serde_json::to_value(&presence).unwrap(),
        json!({"present": false, "lastUpdated": null})
    );
    assert!(!h.dir.has_file());
}

#[test]
fn case27_ephemeral_vault_stores_reads_and_never_touches_disk() {
    let h = build_harness(true);
    let response = h
        .service
        .secrets_set(&set_input(
            json!({"providerId":"libretranslate","secret":"s"}),
        ))
        .unwrap();
    assert_eq!((response.stored, response.ephemeral), (true, true));
    let presence = h
        .service
        .secrets_test(&test_input(json!({"providerId":"libretranslate"})))
        .unwrap();
    assert_eq!(
        (presence.present, presence.last_updated.as_deref()),
        (true, Some(START_ISO))
    );
    assert_eq!(h.dir.entries(), 0);
    h.vault.delete("libretranslate").unwrap();
    let after = h
        .service
        .secrets_test(&test_input(json!({"providerId":"libretranslate"})))
        .unwrap();
    assert!(!after.present);
    assert_eq!(h.dir.entries(), 0);
}

#[test]
fn case28_unknown_provider_ids_reject_before_any_storage() {
    let h = persisted_harness();
    let error = h
        .service
        .secrets_set(&set_input(json!({"providerId":"bogus","secret":"x"})))
        .unwrap_err();
    let (name, category) = name_and_category(&error);
    assert_eq!((name.as_str(), category), ("Error", "unknown"));
    assert_eq!(error.parts().app_text, "Unknown provider: bogus");
    assert!(h.vault.is_available());
    let test_error = h
        .service
        .secrets_test(&test_input(json!({"providerId":"bogus"})))
        .unwrap_err();
    assert_eq!(test_error.parts().app_text, "Unknown provider: bogus");
    assert!(!h.dir.has_file());
}

#[test]
fn case30_no_response_and_no_file_ever_carries_the_secret() {
    let h = persisted_harness();
    let response = h
        .service
        .secrets_set(&set_input(
            json!({"providerId":"libretranslate","secret":"topsecret"}),
        ))
        .unwrap();
    let presence = h
        .service
        .secrets_test(&test_input(json!({"providerId":"libretranslate"})))
        .unwrap();
    for text in [
        serde_json::to_string(&response).unwrap(),
        serde_json::to_string(&presence).unwrap(),
        h.dir.file_bytes(),
    ] {
        assert!(!text.contains("topsecret"));
    }
}

#[test]
fn loose_provider_ids_reject_with_their_javascript_property_key_text() {
    let h = persisted_harness();
    for (payload, expected) in [
        (
            json!({"providerId":42,"secret":"x"}),
            "Unknown provider: 42",
        ),
        (json!({"secret":"x"}), "Unknown provider: undefined"),
    ] {
        let error = h
            .service
            .secrets_set(&set_input(payload.clone()))
            .unwrap_err();
        assert_eq!(error.parts().app_text, expected, "case: {payload}");
    }
    for (probe, expected) in [
        (json!({"providerId":"42"}), "Unknown provider: 42"),
        (json!({"providerId":42}), "Unknown provider: 42"),
        (
            json!({"providerId":"undefined"}),
            "Unknown provider: undefined",
        ),
        (json!({}), "Unknown provider: undefined"),
    ] {
        let error = h
            .service
            .secrets_test(&test_input(probe.clone()))
            .unwrap_err();
        assert_eq!(error.parts().app_text, expected, "case: {probe}");
    }
    assert!(!h.dir.has_file());
}

#[test]
fn non_string_secret_rejects_when_persisted_and_stores_when_ephemeral() {
    let h = persisted_harness();
    let error = h
        .service
        .secrets_set(&set_input(
            json!({"providerId":"libretranslate","secret":7}),
        ))
        .unwrap_err();
    let (name, category) = name_and_category(&error);
    assert_eq!((name.as_str(), category), ("TypeError", "unknown"));
    assert_eq!(error.parts().app_text, "");
    assert!(!h.dir.has_file());

    let e = build_harness(true);
    let response = e
        .service
        .secrets_set(&set_input(
            json!({"providerId":"libretranslate","secret":7}),
        ))
        .unwrap();
    assert_eq!((response.stored, response.ephemeral), (true, true));
    let presence = e
        .service
        .secrets_test(&test_input(json!({"providerId":"libretranslate"})))
        .unwrap();
    assert!(presence.present);
    assert_eq!(e.dir.entries(), 0);
}

#[test]
fn adr005_electron_blob_reports_absent_until_the_secret_is_reentered() {
    let h = persisted_harness();
    h.dir.write_file(
        "{\"libretranslate\":{\"cipher\":\"safe-storage-bytes\",\"lastUpdated\":\"2024-01-01T00:00:00.000Z\"},\"other-provider\":{\"cipher\":\"other-blob\",\"lastUpdated\":\"kept\"}}",
    );
    let absent = h
        .service
        .secrets_test(&test_input(json!({"providerId":"libretranslate"})))
        .unwrap();
    assert_eq!(
        serde_json::to_value(&absent).unwrap(),
        json!({"present": false, "lastUpdated": null})
    );
    h.service
        .secrets_set(&set_input(
            json!({"providerId":"libretranslate","secret":"new"}),
        ))
        .unwrap();
    assert_eq!(
        h.dir.file_bytes(),
        "{\n  \"libretranslate\": {\n    \"lastUpdated\": \"2023-11-14T22:13:20.000Z\"\n  },\n  \"other-provider\": {\n    \"cipher\": \"other-blob\",\n    \"lastUpdated\": \"kept\"\n  }\n}"
    );
    let present = h
        .service
        .secrets_test(&test_input(json!({"providerId":"libretranslate"})))
        .unwrap();
    assert!(present.present);
    assert_eq!(present.last_updated.as_deref(), Some(START_ISO));
}

#[test]
fn file_key_order_follows_first_insertion_and_resets_keep_position_and_time() {
    let h = persisted_harness();
    h.vault.set("other-provider", "a").unwrap();
    h.service
        .secrets_set(&set_input(
            json!({"providerId":"libretranslate","secret":"b"}),
        ))
        .unwrap();
    h.clock.advance_ms(HOUR_MS);
    h.vault.set("other-provider", "c").unwrap();
    let parsed: Value = serde_json::from_str(&h.dir.file_bytes()).unwrap();
    let keys: Vec<&String> = parsed.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["other-provider", "libretranslate"]);
    assert_eq!(
        parsed["other-provider"]["lastUpdated"],
        "2023-11-14T23:13:20.000Z"
    );
    assert_eq!(parsed["libretranslate"]["lastUpdated"], START_ISO);
    let presence = h
        .service
        .secrets_test(&test_input(json!({"providerId":"libretranslate"})))
        .unwrap();
    assert_eq!(presence.last_updated.as_deref(), Some(START_ISO));
}

#[test]
fn present_secret_with_missing_metadata_answers_null_last_updated() {
    let h = persisted_harness();
    h.service
        .secrets_set(&set_input(
            json!({"providerId":"libretranslate","secret":"s"}),
        ))
        .unwrap();
    h.dir.write_file(r#"{"libretranslate":{}}"#);
    let presence = h
        .service
        .secrets_test(&test_input(json!({"providerId":"libretranslate"})))
        .unwrap();
    assert_eq!(
        serde_json::to_value(&presence).unwrap(),
        json!({"present": true, "lastUpdated": null})
    );
}

#[test]
fn clock_drives_last_updated_on_every_set() {
    let h = persisted_harness();
    h.service
        .secrets_set(&set_input(
            json!({"providerId":"libretranslate","secret":"a"}),
        ))
        .unwrap();
    h.clock.advance_ms(86_400_000);
    h.service
        .secrets_set(&set_input(
            json!({"providerId":"libretranslate","secret":"b"}),
        ))
        .unwrap();
    let presence = h
        .service
        .secrets_test(&test_input(json!({"providerId":"libretranslate"})))
        .unwrap();
    assert_eq!(
        presence.last_updated.as_deref(),
        Some("2023-11-15T22:13:20.000Z")
    );
}
