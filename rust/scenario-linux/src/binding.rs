use std::collections::HashMap;

use serde_json::{Map, Value};

use crate::difference::{RecordedDifference, parse_differences, validate_differences};
use crate::scenario::{Scenario, StepTarget};

pub const FAKE_ORIGIN_TOKEN: &str = "<fake>";

#[derive(Clone, Default)]
pub struct Binding {
    pub targets: HashMap<String, StepTarget>,
    pub texts: HashMap<String, String>,
    pub differences: Vec<RecordedDifference>,
}

impl Binding {
    pub fn parse(text: &str) -> Result<Self, String> {
        let parsed: Value = serde_json::from_str(text)
            .map_err(|error| format!("binding: invalid JSON: {error}"))?;
        let record = parsed
            .as_object()
            .ok_or_else(|| "binding: root must be an object".to_owned())?;
        for key in record.keys() {
            if key != "targets" && key != "texts" && key != "differences" {
                return Err(format!("binding: unknown section \"{key}\""));
            }
        }
        Ok(Self {
            targets: parse_targets(record.get("targets"))?,
            texts: parse_texts(record.get("texts"))?,
            differences: parse_differences(record.get("differences"))?,
        })
    }

    #[must_use]
    pub fn difference_for(&self, scenario: &str, step: u64) -> Option<&RecordedDifference> {
        self.differences
            .iter()
            .find(|entry| entry.scenario == scenario && entry.step == step)
    }

    pub fn validate_against(&self, scenarios: &[Scenario]) -> Result<(), String> {
        validate_differences(&self.differences, scenarios)
    }

    pub fn resolve_target(&self, target: &StepTarget) -> StepTarget {
        let key = format!("{}|{}", target.role, target.name);
        self.targets
            .get(&key)
            .cloned()
            .unwrap_or_else(|| target.clone())
    }

    pub fn resolve_text(&self, text: &str) -> String {
        self.texts
            .get(text)
            .map_or_else(|| text.to_owned(), String::clone)
    }
}

fn parse_targets(value: Option<&Value>) -> Result<HashMap<String, StepTarget>, String> {
    let mut map = HashMap::new();
    let Some(Value::Object(record)) = value else {
        return Ok(map);
    };
    for (key, entry) in record {
        let Some(pair) = entry.as_object() else {
            return Err(format!("binding: targets.{key} must be an object"));
        };
        let role = pair
            .get("role")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("binding: targets.{key} needs string role and name"))?;
        let name = pair
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("binding: targets.{key} needs string role and name"))?;
        map.insert(
            key.clone(),
            StepTarget {
                role: role.to_owned(),
                name: name.to_owned(),
            },
        );
    }
    Ok(map)
}

fn parse_texts(value: Option<&Value>) -> Result<HashMap<String, String>, String> {
    let mut map = HashMap::new();
    let Some(Value::Object(record)) = value else {
        return Ok(map);
    };
    for (key, entry) in record {
        let text = entry
            .as_str()
            .ok_or_else(|| format!("binding: texts.{key} must be a string"))?;
        map.insert(key.clone(), text.to_owned());
    }
    Ok(map)
}

#[must_use]
pub fn with_fake_origin(text: &str, fake_origin: &str) -> String {
    text.replace(FAKE_ORIGIN_TOKEN, fake_origin)
}

#[must_use]
pub fn rewrite_provider_payload(
    payload: &Map<String, Value>,
    fake_origin: &str,
) -> Map<String, Value> {
    let serialized = Value::Object(payload.clone()).to_string();
    let patched_text = with_fake_origin(&serialized, fake_origin);
    let Ok(Value::Object(mut patched)) = serde_json::from_str::<Value>(&patched_text) else {
        return payload.clone();
    };
    if let Some(Value::Object(providers_map)) = patched.get_mut("providers")
        && let Some(Value::Object(libre_map)) = providers_map.get_mut("libretranslate")
    {
        libre_map.insert("endpoint".to_owned(), Value::String(fake_origin.to_owned()));
    }
    patched
}

#[cfg(test)]
mod tests {
    use super::{Binding, rewrite_provider_payload, with_fake_origin};
    use serde_json::{Map, json};

    #[test]
    fn resolves_targets_and_texts() {
        let binding = Binding::parse(
            r#"{"targets": {"combobox|X": {"role": "toggle button", "name": "X"}}, "texts": {"Old": "New"}}"#,
        )
        .expect("valid");
        let target = crate::scenario::StepTarget {
            role: "combobox".to_owned(),
            name: "X".to_owned(),
        };
        let resolved = binding.resolve_target(&target);
        assert_eq!(resolved.role, "toggle button");
        assert_eq!(binding.resolve_text("Old"), "New");
        assert_eq!(binding.resolve_text("Keep"), "Keep");
    }

    #[test]
    fn rejects_unknown_section_and_bad_role() {
        assert!(Binding::parse(r#"{"nope": {}}"#).is_err());
        assert!(Binding::parse(r#"{"targets": {"a|b": {"role": "r"}}}"#).is_err());
    }

    #[test]
    fn rewrites_payload_endpoint_and_fake_token() {
        let payload: Map<String, serde_json::Value> = serde_json::from_value(json!({
            "providers": { "libretranslate": { "enabled": true, "endpoint": "http://<fake>" } }
        }))
        .expect("object");
        let rewritten = rewrite_provider_payload(&payload, "http://127.0.0.1:9999");
        assert_eq!(
            rewritten["providers"]["libretranslate"]["endpoint"],
            json!("http://127.0.0.1:9999")
        );
        assert_eq!(
            rewritten["providers"]["libretranslate"]["enabled"],
            json!(true)
        );
    }

    #[test]
    fn leaves_payload_without_providers_untouched() {
        let payload: Map<String, serde_json::Value> =
            serde_json::from_value(json!({ "app": { "debounceMs": 400 } })).expect("object");
        let rewritten = rewrite_provider_payload(&payload, "http://127.0.0.1:1");
        assert_eq!(rewritten["app"]["debounceMs"], json!(400));
        assert!(!rewritten.contains_key("providers"));
    }

    #[test]
    fn replaces_fake_token_in_text() {
        assert_eq!(
            with_fake_origin("at <fake> now", "http://x:1"),
            "at http://x:1 now"
        );
    }
}

#[cfg(test)]
mod real_binding_tests {
    use super::Binding;

    fn linux_binding_path() -> &'static str {
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/parity/scenario-runner/bindings/linux.json"
        )
    }

    #[test]
    fn parses_the_repository_linux_binding() {
        let text = std::fs::read_to_string(linux_binding_path()).expect("linux.json readable");
        Binding::parse(&text).expect("binding valid");
    }

    #[test]
    fn records_the_main_08_copy_difference_against_a_real_step() {
        let text = std::fs::read_to_string(linux_binding_path()).expect("linux.json readable");
        let binding = Binding::parse(&text).expect("binding valid");
        let difference = binding
            .difference_for("main-08", 8)
            .expect("main-08 step 8 has a recorded difference");
        assert!(
            difference.map.contains("Main output footer"),
            "{}",
            difference.map
        );
        assert_eq!(
            difference.check,
            crate::difference::DifferenceCheck::Description {
                target: crate::scenario::StepTarget {
                    role: "button".to_owned(),
                    name: "Translation copied".to_owned(),
                },
                description: "Copied".to_owned(),
            }
        );
        assert!(binding.difference_for("main-08", 7).is_none());
        let group_path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/parity/scenarios/main.json"
        );
        let raw = std::fs::read_to_string(group_path).expect("main.json readable");
        let scenarios =
            crate::scenario::parse_scenarios(&raw, "main.json").expect("main group valid");
        binding
            .validate_against(&scenarios)
            .expect("recorded differences point at real steps");
    }

    #[test]
    fn recorded_difference_scenario_ids_exist_across_all_scenario_files() {
        let text = std::fs::read_to_string(linux_binding_path()).expect("linux.json readable");
        let binding = Binding::parse(&text).expect("binding valid");
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tests/parity/scenarios");
        let mut ids: Vec<String> = Vec::new();
        for entry in std::fs::read_dir(dir).expect("scenarios dir") {
            let path = entry.expect("scenario entry").path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("json") {
                continue;
            }
            let raw = std::fs::read_to_string(&path).expect("scenario file readable");
            let name = path
                .file_name()
                .expect("file name")
                .to_string_lossy()
                .into_owned();
            ids.extend(
                crate::scenario::parse_scenarios(&raw, &name)
                    .expect("scenario file valid")
                    .iter()
                    .map(|entry| entry.id.clone()),
            );
        }
        crate::difference::validate_difference_scenarios(&binding.differences, &ids)
            .expect("every recorded difference names a real scenario id");
    }
}

#[cfg(test)]
#[path = "binding_names_tests.rs"]
mod binding_names_tests;
