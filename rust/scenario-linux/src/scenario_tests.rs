use crate::scenario::{Step, WaitSpec, parse_scenarios};

const MINIMAL: &str = r#"[{
    "id": "x-01", "title": "t", "spec": "1", "sources": ["s"], "tags": [],
    "steps": [{ "do": "launch", "fresh": true }]
}]"#;

#[test]
fn parses_minimal_scenario() {
    let scenarios = parse_scenarios(MINIMAL, "x.json").expect("valid");
    assert_eq!(scenarios.len(), 1);
    assert_eq!(scenarios[0].id, "x-01");
    assert_eq!(scenarios[0].steps.len(), 1);
    assert!(matches!(
        scenarios[0].steps[0],
        Step::Launch { fresh: true }
    ));
}

#[test]
fn rejects_unknown_verb() {
    let text = MINIMAL.replace("\"launch\"", "\"fly\"");
    let error = parse_scenarios(&text, "x.json").expect_err("invalid");
    assert!(error.contains("unknown verb"));
    assert!(error.contains("fly"), "{error}");
    assert!(error.contains("x-01"), "{error}");
}

#[test]
fn build_step_rejects_a_verb_without_an_arm() {
    let error =
        crate::step_load::build_step("fly", &serde_json::Map::new(), "scenario x-01 step 0")
            .expect_err("no verb arm");
    assert!(error.contains("unknown verb"), "{error}");
    assert!(error.contains("fly"), "{error}");
    assert!(error.contains("x-01"), "{error}");
}

#[test]
fn expect_file_exists_parses_its_own_verb() {
    let text = r#"[{
        "id": "x", "title": "t", "spec": "1", "sources": [], "tags": [],
        "steps": [{ "do": "expect-file-exists", "name": "notes.txt" }]
    }]"#;
    let scenarios = parse_scenarios(text, "x.json").expect("valid");
    assert!(matches!(
        &scenarios[0].steps[0],
        Step::ExpectFileExists { name } if name == "notes.txt"
    ));
}

#[test]
fn rejects_unknown_field() {
    let text = MINIMAL.replace("\"fresh\": true", "\"fresh\": true, \"extra\": 1");
    let error = parse_scenarios(&text, "x.json").expect_err("invalid");
    assert!(error.contains("unknown field"));
}

#[test]
fn wait_requires_exactly_one_of_target_or_text() {
    let text = r#"[{
        "id": "x", "title": "t", "spec": "1", "sources": [], "tags": [],
        "steps": [{ "do": "wait-for", "text": "a" }]
    }]"#;
    let scenarios = parse_scenarios(text, "x.json").expect("valid");
    assert!(matches!(
        scenarios[0].steps[0],
        Step::WaitFor {
            wait: WaitSpec::Text(ref value)
        } if value == "a"
    ));
    let both = text.replace(
        "\"text\": \"a\"",
        "\"text\": \"a\", \"target\": { \"role\": \"button\", \"name\": \"b\" }",
    );
    let error = parse_scenarios(&both, "x.json").expect_err("invalid");
    assert!(error.contains("exactly one"));
}

#[test]
fn route_needs_body_unless_raw_and_valid_status() {
    let with_route = r#"[{
        "id": "x", "title": "t", "spec": "1", "sources": [], "tags": [],
        "fake_provider": { "routes": [{ "match": "GET /languages", "status": 200, "headers": {} }] },
        "steps": [{ "do": "launch", "fresh": false }]
    }]"#;
    let error = parse_scenarios(with_route, "x.json").expect_err("invalid");
    assert!(error.contains("body is required"));
    let bad_status = with_route.replace("200", "99");
    let error = parse_scenarios(&bad_status, "x.json").expect_err("invalid");
    assert!(error.contains(">= 100"));
}

#[test]
fn expect_enabled_reason_defaults_to_empty() {
    let text = r#"[{
        "id": "x", "title": "t", "spec": "1", "sources": [], "tags": [],
        "steps": [{ "do": "expect-enabled", "target": { "role": "button", "name": "b" }, "enabled": false }]
    }]"#;
    let scenarios = parse_scenarios(text, "x.json").expect("valid");
    match &scenarios[0].steps[0] {
        Step::ExpectEnabled {
            reason, enabled, ..
        } => {
            assert_eq!(reason, "");
            assert!(!enabled);
        }
        other => panic!("unexpected step: {other:?}"),
    }
}

#[test]
fn parses_the_repository_main_group() {
    let repository = crate::data::repository_root();
    let path = crate::data::scenarios_dir(&repository).join("main.json");
    let text = std::fs::read_to_string(path).expect("main.json readable");
    let scenarios = parse_scenarios(&text, "main.json").expect("main.json valid");
    assert_eq!(scenarios.len(), 30);
}
