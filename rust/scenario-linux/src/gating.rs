use std::path::Path;

use serde_json::{Map, Value};

use crate::scenario::{Scenario, Step};

pub const GOOGLE_SKIP_REASON: &str = "runner gap: the release Linux binary has no hermetic fake endpoint for Google (core endpoint override lives behind the parity-harness feature, the http client is built with no_proxy, and unprivileged network namespaces are unavailable in the container); see rust/research/parity-harness.md open question 3";

pub const DIRECTORY_PICK_SKIP_REASON: &str = "runner gap: the native GTK file chooser cannot return a folder path as a file selection and the runner cannot synthesize a drop, so the folder rejection is not covered by this runner";

pub const PROVIDER_COMBO_NAME: &str = "Translation provider";
pub const GOOGLE_DISPLAY_NAME: &str = "Google Cloud Translation";
pub const GOOGLE_ROUTE_PREFIX: &str = "/language/translate/v2";

pub fn skip_reason(scenario: &Scenario, fixtures_dir: &Path) -> Option<String> {
    if scenario.tags.iter().any(|tag| tag == "env-dependent") {
        let tag = scenario
            .tags
            .iter()
            .find(|tag| tag.starts_with("env-reason:"));
        return Some(tag.map_or_else(
            || "env-dependent".to_owned(),
            |tag| tag["env-reason:".len()..].to_owned(),
        ));
    }
    if uses_google_provider(scenario) {
        return Some(GOOGLE_SKIP_REASON.to_owned());
    }
    if uses_directory_pick(scenario, fixtures_dir) {
        return Some(DIRECTORY_PICK_SKIP_REASON.to_owned());
    }
    None
}

fn uses_directory_pick(scenario: &Scenario, fixtures_dir: &Path) -> bool {
    scenario.steps.iter().any(|step| match step {
        Step::PickFile { fixture } => {
            crate::pickfile::fixture_is_safe(fixture) && fixtures_dir.join(fixture).is_dir()
        }
        _ => false,
    })
}

fn uses_google_provider(scenario: &Scenario) -> bool {
    scenario
        .routes
        .iter()
        .any(|route| route.pattern.contains(GOOGLE_ROUTE_PREFIX))
        || scenario.steps.iter().any(step_touches_google)
}

fn step_touches_google(step: &Step) -> bool {
    match step {
        Step::ConfigureProvider { payload } => provider_enabled(payload, "google"),
        Step::SwitchProvider { id } => id == "google",
        Step::Select { target, option } => {
            target.name == PROVIDER_COMBO_NAME && option == GOOGLE_DISPLAY_NAME
        }
        _ => false,
    }
}

fn provider_enabled(payload: &Map<String, Value>, provider_id: &str) -> bool {
    payload
        .get("providers")
        .and_then(Value::as_object)
        .and_then(|providers| providers.get(provider_id))
        .and_then(Value::as_object)
        .and_then(|entry| entry.get("enabled"))
        .and_then(Value::as_bool)
        == Some(true)
}

#[cfg(test)]
mod tests {
    use super::{DIRECTORY_PICK_SKIP_REASON, GOOGLE_SKIP_REASON, skip_reason};
    use crate::scenario::{Scenario, parse_scenarios};
    use std::path::Path;

    fn absent_fixtures() -> std::path::PathBuf {
        std::env::temp_dir().join("translator-rn-scenlinux11-gating-absent")
    }

    fn scenario(body: &str, tags: &str) -> Scenario {
        let text = format!(
            r#"[{{ "id": "x", "title": "t", "spec": "1", "sources": [], "tags": {tags}, "steps": [{body}] }}]"#
        );
        let mut scenarios = parse_scenarios(&text, "test.json").expect("valid");
        assert_eq!(scenarios.len(), 1);
        scenarios.remove(0)
    }

    const CONFIGURE_BOTH: &str = r#"{ "do": "configure-provider", "payload": { "providers": { "google": { "enabled": true, "authMode": "api-key" }, "libretranslate": { "enabled": true } } } }"#;
    const CONFIGURE_GOOGLE: &str = r#"{ "do": "configure-provider", "payload": { "providers": { "google": { "enabled": true } } } }"#;
    const CONFIGURE_LIBRE: &str = r#"{ "do": "configure-provider", "payload": { "providers": { "libretranslate": { "enabled": true } } } }"#;
    const COMBO: &str = r#"{ "role": "combobox", "name": "Translation provider" }"#;

    #[test]
    fn enabling_google_skips_even_when_no_step_consumes_endpoint_data() {
        let listing = scenario(
            &format!(
                r#"{{ "do": "launch", "fresh": true }}, {CONFIGURE_BOTH}, {{ "do": "restart" }},
                   {{ "do": "wait-for", "target": {COMBO} }},
                   {{ "do": "press", "target": {COMBO} }},
                   {{ "do": "wait-for", "target": {{ "role": "option", "name": "Google Cloud Translation" }} }}"#
            ),
            r#"["google", "libretranslate"]"#,
        );
        assert_eq!(
            skip_reason(&listing, &absent_fixtures()).as_deref(),
            Some(GOOGLE_SKIP_REASON)
        );
    }

    #[test]
    fn language_select_under_google_skips_with_google_reason() {
        let select_language = scenario(
            &format!(
                r#"{{ "do": "launch", "fresh": true }}, {CONFIGURE_BOTH}, {{ "do": "restart" }},
                   {{ "do": "select", "target": {{ "role": "combobox", "name": "Source language" }}, "option": "German" }}"#
            ),
            r#"["google", "libretranslate"]"#,
        );
        assert_eq!(
            skip_reason(&select_language, &absent_fixtures()).as_deref(),
            Some(GOOGLE_SKIP_REASON)
        );
    }

    #[test]
    fn switching_to_libretranslate_after_enabling_google_still_skips() {
        let switched_first = scenario(
            &format!(
                r#"{{ "do": "launch", "fresh": true }}, {CONFIGURE_BOTH},
                   {{ "do": "select", "target": {COMBO}, "option": "LibreTranslate" }},
                   {{ "do": "type", "into": {{ "role": "textbox", "name": "Source text" }}, "text": "Hello" }}"#
            ),
            r#"["google", "libretranslate"]"#,
        );
        assert_eq!(
            skip_reason(&switched_first, &absent_fixtures()).as_deref(),
            Some(GOOGLE_SKIP_REASON)
        );
    }

    #[test]
    fn libretranslate_only_scenarios_run() {
        let libre_flow = scenario(
            &format!(
                r#"{{ "do": "launch", "fresh": true }}, {CONFIGURE_LIBRE},
                   {{ "do": "select", "target": {COMBO}, "option": "LibreTranslate" }},
                   {{ "do": "type", "into": {{ "role": "textbox", "name": "Source text" }}, "text": "Hello" }}"#
            ),
            r#"["libretranslate"]"#,
        );
        assert!(skip_reason(&libre_flow, &absent_fixtures()).is_none());
    }

    #[test]
    fn google_behavior_without_google_tag_still_skips() {
        let untagged_google = scenario(
            &format!(
                r#"{{ "do": "launch", "fresh": true }}, {CONFIGURE_GOOGLE}, {{ "do": "restart" }},
                   {{ "do": "wait-for", "target": {{ "role": "button", "name": "Dismiss error" }} }}"#
            ),
            "[]",
        );
        assert_eq!(
            skip_reason(&untagged_google, &absent_fixtures()).as_deref(),
            Some(GOOGLE_SKIP_REASON)
        );
    }

    #[test]
    fn selecting_google_option_skips_without_enabling_it() {
        let switched_to_google = scenario(
            &format!(
                r#"{{ "do": "launch", "fresh": true }}, {CONFIGURE_LIBRE},
                   {{ "do": "select", "target": {COMBO}, "option": "Google Cloud Translation" }}"#
            ),
            r#"["libretranslate"]"#,
        );
        assert_eq!(
            skip_reason(&switched_to_google, &absent_fixtures()).as_deref(),
            Some(GOOGLE_SKIP_REASON)
        );
    }

    #[test]
    fn env_dependent_tag_keeps_its_reason() {
        let text = scenario(
            r#"{ "do": "launch", "fresh": true }"#,
            r#"["env-dependent", "env-reason:needs keyring"]"#,
        );
        assert_eq!(
            skip_reason(&text, &absent_fixtures()).as_deref(),
            Some("needs keyring".to_owned().as_str())
        );
    }

    #[test]
    fn repository_main_group_google_skips_match_google_involvement() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/parity/scenarios/main.json"
        );
        let raw = std::fs::read_to_string(path).expect("main.json readable");
        let scenarios = parse_scenarios(&raw, "main.json").expect("valid");
        let fixtures = Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/parity/scenario-runner/fixtures"
        ));
        let google_skipped: Vec<String> = scenarios
            .iter()
            .filter(|entry| skip_reason(entry, fixtures).as_deref() == Some(GOOGLE_SKIP_REASON))
            .map(|entry| entry.id.clone())
            .collect();
        let google_tagged: Vec<String> = scenarios
            .iter()
            .filter(|entry| entry.tags.iter().any(|tag| tag == "google"))
            .map(|entry| entry.id.clone())
            .collect();
        assert_eq!(google_skipped, google_tagged);
        let involved_ids: [&str; 4] = ["main-04", "main-15", "main-16", "main-26"];
        for id in involved_ids {
            assert!(google_skipped.iter().any(|entry| entry == id), "{id}");
        }
    }

    fn scratch_fixtures(label: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let base = std::env::temp_dir().join(format!(
            "translator-rn-scenlinux11-gating-{label}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(base.join("a-directory")).expect("dir fixture");
        std::fs::write(base.join("notes.txt"), b"note").expect("file fixture");
        base
    }

    #[test]
    fn a_directory_fixture_pick_skips_with_the_chooser_gap_reason() {
        let fixtures = scratch_fixtures("dir");
        let pick_dir = scenario(
            r#"{ "do": "launch", "fresh": true }, { "do": "pick-file", "fixture": "a-directory" }"#,
            "[]",
        );
        assert_eq!(
            skip_reason(&pick_dir, &fixtures).as_deref(),
            Some(DIRECTORY_PICK_SKIP_REASON)
        );
        let pick_file = scenario(
            r#"{ "do": "launch", "fresh": true }, { "do": "pick-file", "fixture": "notes.txt" }"#,
            "[]",
        );
        assert!(skip_reason(&pick_file, &fixtures).is_none());
        std::fs::remove_dir_all(&fixtures).expect("cleanup");
    }

    #[test]
    fn only_documents_13_skips_on_the_chooser_gap_in_the_repository() {
        let fixtures = Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/parity/scenario-runner/fixtures"
        ));
        let raw = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/parity/scenarios/documents.json"
        ))
        .expect("documents.json readable");
        let scenarios = parse_scenarios(&raw, "documents.json").expect("valid");
        let directory_picks: Vec<String> = scenarios
            .iter()
            .filter(|entry| {
                skip_reason(entry, fixtures).as_deref() == Some(DIRECTORY_PICK_SKIP_REASON)
            })
            .map(|entry| entry.id.clone())
            .collect();
        assert_eq!(directory_picks, vec!["documents-13".to_owned()]);
    }
}
