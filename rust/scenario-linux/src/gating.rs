use serde_json::{Map, Value};

use crate::scenario::{Scenario, Step};

pub const GOOGLE_SKIP_REASON: &str = "runner gap: the release Linux binary has no hermetic fake endpoint for Google (core endpoint override lives behind the parity-harness feature, the http client is built with no_proxy, and unprivileged network namespaces are unavailable in the container); see rust/research/parity-harness.md open question 3";

pub const PROVIDER_COMBO_NAME: &str = "Translation provider";
pub const GOOGLE_DISPLAY_NAME: &str = "Google Cloud Translation";
pub const GOOGLE_ROUTE_PREFIX: &str = "/language/translate/v2";

pub fn skip_reason(scenario: &Scenario) -> Option<String> {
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
    None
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
    use super::{GOOGLE_SKIP_REASON, skip_reason};
    use crate::scenario::{Scenario, parse_scenarios};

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
        assert_eq!(skip_reason(&listing).as_deref(), Some(GOOGLE_SKIP_REASON));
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
            skip_reason(&select_language).as_deref(),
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
            skip_reason(&switched_first).as_deref(),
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
        assert!(skip_reason(&libre_flow).is_none());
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
            skip_reason(&untagged_google).as_deref(),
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
            skip_reason(&switched_to_google).as_deref(),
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
            skip_reason(&text).as_deref(),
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
        let google_skipped: Vec<String> = scenarios
            .iter()
            .filter(|entry| skip_reason(entry).as_deref() == Some(GOOGLE_SKIP_REASON))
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
}
