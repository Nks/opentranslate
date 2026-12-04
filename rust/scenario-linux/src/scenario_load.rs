use serde_json::Value;

use crate::scenario::WaitSpec;
use crate::scenario::{FakeRoute, Scenario, Step};
use crate::step_load::{
    build_step, check_keys, integer_of, load_fail, object_of, parse_target, string_array_of,
    string_of,
};

const SCENARIO_FIELDS: &[&str] = &[
    "id",
    "title",
    "spec",
    "sources",
    "tags",
    "fake_provider",
    "steps",
];
const SCENARIO_REQUIRED: &[&str] = &["id", "title", "spec", "sources", "tags", "steps"];
const ROUTE_FIELDS: &[&str] = &[
    "match", "status", "headers", "body", "times", "delay_ms", "gzip", "raw",
];

pub(crate) fn parse_scenario(value: &Value, where_: &str) -> Result<Scenario, String> {
    let record = object_of(value, where_)?;
    check_keys(record, SCENARIO_FIELDS, where_)?;
    for key in SCENARIO_REQUIRED {
        if !record.contains_key(*key) {
            return Err(load_fail(&format!("{where_}: \"{key}\" is required")));
        }
    }
    let mut routes = Vec::new();
    if let Some(fake_provider) = record.get("fake_provider") {
        let fake_record = object_of(fake_provider, &format!("{where_}.fake_provider"))?;
        check_keys(
            fake_record,
            ["routes"].as_slice(),
            &format!("{where_}.fake_provider"),
        )?;
        let route_list = fake_record
            .get("routes")
            .and_then(Value::as_array)
            .ok_or_else(|| load_fail(&format!("{where_}.fake_provider.routes must be an array")))?;
        for (index, route) in route_list.iter().enumerate() {
            routes.push(parse_route(route, &format!("{where_}.route {index}"))?);
        }
    }
    let id = string_of(record.get("id"), &format!("{where_}.id"))?;
    let steps_value = record
        .get("steps")
        .and_then(Value::as_array)
        .filter(|steps| !steps.is_empty())
        .ok_or_else(|| load_fail(&format!("{where_}.steps must be a non-empty array")))?;
    let mut steps = Vec::new();
    for (index, step) in steps_value.iter().enumerate() {
        steps.push(parse_step(step, index, &id)?);
    }
    Ok(Scenario {
        id,
        title: string_of(record.get("title"), &format!("{where_}.title"))?,
        tags: string_array_of(record.get("tags"), &format!("{where_}.tags"))?,
        routes,
        steps,
    })
}

fn parse_headers(
    value: Option<&Value>,
    where_: &str,
) -> Result<serde_json::Map<String, Value>, String> {
    object_of(
        value.ok_or_else(|| load_fail(&format!("{where_} must be an object")))?,
        where_,
    )
    .cloned()
}

fn parse_route(value: &Value, where_: &str) -> Result<FakeRoute, String> {
    let record = object_of(value, where_)?;
    check_keys(record, ROUTE_FIELDS, where_)?;
    let pattern = string_of(record.get("match"), &format!("{where_}.match"))?;
    if !pattern.contains(' ') {
        return Err(load_fail(&format!(
            "{where_}.match must look like \"METHOD /path\""
        )));
    }
    let status = integer_of(record.get("status"), &format!("{where_}.status"), 100)?;
    if status > 599 {
        return Err(load_fail(&format!("{where_}.status must be <= 599")));
    }
    let raw = match record.get("raw") {
        None => false,
        Some(value) => crate::step_load::boolean_of(Some(value), &format!("{where_}.raw"))?,
    };
    let body = record.get("body").cloned();
    if !raw && body.is_none() {
        return Err(load_fail(&format!(
            "{where_}.body is required unless raw is true"
        )));
    }
    let times = record
        .get("times")
        .map(|value| integer_of(Some(value), &format!("{where_}.times"), 1))
        .transpose()?;
    let delay_ms = record
        .get("delay_ms")
        .map(|value| integer_of(Some(value), &format!("{where_}.delay_ms"), 0))
        .transpose()?;
    let gzip = record
        .get("gzip")
        .map(|value| crate::step_load::boolean_of(Some(value), &format!("{where_}.gzip")))
        .transpose()?
        .unwrap_or(false);
    Ok(FakeRoute {
        pattern,
        status: u16::try_from(status).unwrap_or(599),
        headers: parse_headers(record.get("headers"), &format!("{where_}.headers"))?,
        body,
        times,
        delay_ms,
        gzip,
        raw,
    })
}

pub(crate) fn parse_wait(
    record: &serde_json::Map<String, Value>,
    where_: &str,
) -> Result<WaitSpec, String> {
    let has_target = record.contains_key("target");
    let has_text = record.contains_key("text");
    if has_target == has_text {
        return Err(load_fail(&format!(
            "{where_}: exactly one of target or text is required"
        )));
    }
    if has_target {
        return Ok(WaitSpec::Target(parse_target(
            record.get("target").unwrap_or(&Value::Null),
            &format!("{where_}.target"),
        )?));
    }
    Ok(WaitSpec::Text(string_of(
        record.get("text"),
        &format!("{where_}.text"),
    )?))
}

fn step_fields(verb: &str) -> Option<&'static [&'static str]> {
    match verb {
        "launch" => Some(&["do", "fresh"]),
        "restart" => Some(&["do"]),
        "configure-provider" => Some(&["do", "payload"]),
        "switch-provider" => Some(&["do", "id"]),
        "type" => Some(&["do", "into", "text"]),
        "press" | "expect-absent" => Some(&["do", "target"]),
        "press-key" => Some(&["do", "key", "modifiers"]),
        "select" => Some(&["do", "target", "option"]),
        "clipboard-set" => Some(&["do", "text"]),
        "pick-file" => Some(&["do", "fixture"]),
        "wait-for" | "expect-text" => Some(&["do", "target", "text"]),
        "expect-value" => Some(&["do", "target", "value"]),
        "expect-enabled" => Some(&["do", "target", "enabled", "reason"]),
        "expect-history-rows" => Some(&["do", "count"]),
        "expect-file-exists" => Some(&["do", "name"]),
        _ => None,
    }
}

fn parse_step(value: &Value, index: usize, scenario_id: &str) -> Result<Step, String> {
    let where_ = format!("scenario {scenario_id} step {index}");
    let record = object_of(value, &where_)?;
    let verb = string_of(record.get("do"), &format!("{where_}.do"))?;
    let fields = step_fields(&verb)
        .ok_or_else(|| load_fail(&format!("{where_}: unknown verb \"{verb}\"")))?;
    check_keys(record, fields, &where_)?;
    build_step(&verb, record, &where_)
}
