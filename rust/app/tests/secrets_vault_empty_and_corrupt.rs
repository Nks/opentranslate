mod secrets_harness;

use std::fs;

use secrets_harness::{
    START_ISO, build_harness, persisted_harness, read_log, set_input, test_input,
};

use serde_json::json;

#[test]
fn case29_corrupt_file_is_quarantined_and_calls_succeed() {
    let h = persisted_harness();
    h.dir.write_file("{x");
    let presence = h
        .service
        .secrets_test(&test_input(json!({"providerId":"libretranslate"})))
        .unwrap();
    assert!(!presence.present);
    let first = h
        .dir
        .path()
        .join("secrets.json.corrupted-2023-11-14T22-13-20-000Z");
    assert_eq!(fs::read_to_string(&first).unwrap(), "{x");
    assert!(!h.dir.has_file());
    h.service
        .secrets_set(&set_input(
            json!({"providerId":"libretranslate","secret":"s"}),
        ))
        .unwrap();
    assert_eq!(
        h.dir.file_bytes(),
        format!("{{\n  \"libretranslate\": {{\n    \"lastUpdated\": \"{START_ISO}\"\n  }}\n}}")
    );
    h.dir.write_file("{y");
    h.service
        .secrets_set(&set_input(
            json!({"providerId":"libretranslate","secret":"t"}),
        ))
        .unwrap();
    let second = h
        .dir
        .path()
        .join("secrets.json.corrupted-2023-11-14T22-13-20-000Z-1");
    assert_eq!(fs::read_to_string(&second).unwrap(), "{y");
    assert_eq!(fs::read_to_string(&first).unwrap(), "{x");
    assert_eq!(
        h.dir.file_bytes(),
        format!("{{\n  \"libretranslate\": {{\n    \"lastUpdated\": \"{START_ISO}\"\n  }}\n}}")
    );
}

#[test]
fn case31_empty_secret_removes_the_stored_key_and_reports_stored_false() {
    let h = persisted_harness();
    h.service
        .secrets_set(&set_input(
            json!({"providerId":"libretranslate","secret":"hunter2"}),
        ))
        .unwrap();
    let response = h
        .service
        .secrets_set(&set_input(
            json!({"providerId":"libretranslate","secret":"   "}),
        ))
        .unwrap();
    assert_eq!(
        serde_json::to_value(&response).unwrap(),
        json!({"stored": false, "ephemeral": false})
    );
    let presence = h
        .service
        .secrets_test(&test_input(json!({"providerId":"libretranslate"})))
        .unwrap();
    assert_eq!(
        serde_json::to_value(&presence).unwrap(),
        json!({"present": false, "lastUpdated": null})
    );
    assert_eq!(h.dir.file_bytes(), "{}");
    assert_eq!(
        read_log(&h.reads),
        Vec::<String>::new(),
        "set and test never read the secret"
    );
}

#[test]
fn case32_ephemeral_empty_secret_removes_from_memory_and_touches_no_disk() {
    let h = build_harness(true);
    h.service
        .secrets_set(&set_input(
            json!({"providerId":"libretranslate","secret":"s"}),
        ))
        .unwrap();
    let response = h
        .service
        .secrets_set(&set_input(
            json!({"providerId":"libretranslate","secret":""}),
        ))
        .unwrap();
    assert_eq!(
        serde_json::to_value(&response).unwrap(),
        json!({"stored": false, "ephemeral": true})
    );
    let presence = h
        .service
        .secrets_test(&test_input(json!({"providerId":"libretranslate"})))
        .unwrap();
    assert!(!presence.present);
    assert_eq!(h.dir.entries(), 0);
}
