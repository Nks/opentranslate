use std::path::PathBuf;

use serde_json::Value;

use crate::binding::Binding;
use crate::scenario::parse_scenarios;

pub(crate) struct Spec {
    pub scenario: crate::scenario::Scenario,
    pub scenario_raw: Value,
    pub binding: Binding,
    pub app_bin: PathBuf,
    pub node_binary: String,
    pub server_file: String,
    pub xdg_dir: PathBuf,
    pub fixture_source_dir: Option<PathBuf>,
    pub dump_steps: bool,
}

pub(crate) fn parse_spec(text: &str) -> Result<Spec, String> {
    let parsed: Value =
        serde_json::from_str(text).map_err(|error| format!("spec json: {error}"))?;
    let scenario_value = parsed
        .get("scenario")
        .cloned()
        .ok_or_else(|| "spec: missing scenario".to_owned())?;
    let mut scenarios = parse_scenarios(&format!("[{scenario_value}]"), "spec.scenario")?;
    let scenario = scenarios
        .pop()
        .ok_or_else(|| "spec: scenario array is empty".to_owned())?;
    let binding_value = parsed
        .get("binding")
        .cloned()
        .unwrap_or_else(|| Value::Object(serde_json::Map::new()));
    let binding = Binding::parse(&binding_value.to_string())?;
    let paths = parsed
        .get("paths")
        .and_then(Value::as_object)
        .ok_or_else(|| "spec: missing paths".to_owned())?;
    let path_of = |key: &str| -> Result<PathBuf, String> {
        paths
            .get(key)
            .and_then(Value::as_str)
            .map(PathBuf::from)
            .ok_or_else(|| format!("spec: paths.{key} missing"))
    };
    Ok(Spec {
        scenario_raw: scenario_value,
        scenario,
        binding,
        app_bin: path_of("app")?,
        node_binary: paths
            .get("node")
            .and_then(Value::as_str)
            .unwrap_or("node")
            .to_owned(),
        server_file: path_of("server")?.to_string_lossy().into_owned(),
        xdg_dir: path_of("xdg")?,
        fixture_source_dir: paths
            .get("fixtures")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from),
        dump_steps: parsed
            .get("dumpSteps")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    })
}

#[cfg(test)]
mod tests {
    use super::parse_spec;
    use serde_json::json;

    #[test]
    fn parses_a_minimal_spec() {
        let spec = json!({
            "scenario": {
                "id": "x", "title": "t", "spec": "1", "sources": [], "tags": [],
                "steps": [{ "do": "launch", "fresh": true }]
            },
            "paths": { "app": "/bin/app", "server": "/srv.ts", "xdg": "/tmp/xdg" },
        });
        let parsed = parse_spec(&spec.to_string()).expect("valid spec");
        assert_eq!(parsed.scenario.id, "x");
        assert_eq!(parsed.app_bin.as_path().to_str(), Some("/bin/app"));
        assert_eq!(parsed.node_binary, "node");
        assert!(!parsed.dump_steps);
    }

    #[test]
    fn rejects_spec_without_scenario_or_paths() {
        assert!(parse_spec(&json!({ "paths": {} }).to_string()).is_err());
        assert!(
            parse_spec(
                &json!({
                    "scenario": {
                        "id": "x", "title": "t", "spec": "1", "sources": [], "tags": [],
                        "steps": []
                    }
                })
                .to_string()
            )
            .is_err()
        );
    }
}
