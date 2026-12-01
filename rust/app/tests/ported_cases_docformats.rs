use opentranslate_core::ported::docformats;
use serde_json::Value;

mod ported_cases;

use ported_cases::{arg_value, option_value, replay, string_arg};

fn dispatch(name: &str, args: &[Value], number: usize) -> Result<Value, String> {
    match name {
        "normalizeDocumentExtension" => {
            let value = string_arg(args, 0, number);
            Ok(option_value(
                docformats::normalize_document_extension(&value)?,
                Value::String,
            ))
        }
        "normalizeDocumentFormats" => {
            let values = arg_value(args, 0);
            let formats = docformats::normalize_document_formats(&values)?;
            Ok(Value::Array(
                formats.into_iter().map(Value::String).collect(),
            ))
        }
        other => panic!("case {number}: unknown function {other}"),
    }
}

#[test]
fn docformats_cases_replay() {
    replay(
        "docformats",
        include_str!("cases/docformats.jsonl"),
        587,
        dispatch,
    );
}
