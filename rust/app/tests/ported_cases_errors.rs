use opentranslate_core::ported::errors;
use serde_json::Value;

mod ported_cases;

use ported_cases::{option_value, replay, string_arg};

fn dispatch(name: &str, args: &[Value], number: usize) -> Result<Value, String> {
    match name {
        "stripIpcWrapper" => {
            let message = string_arg(args, 0, number);
            Ok(Value::String(errors::strip_ipc_wrapper(&message)?))
        }
        "extractProviderHint" => {
            let message = string_arg(args, 0, number);
            Ok(option_value(
                errors::extract_provider_hint(&message)?,
                Value::String,
            ))
        }
        "truncateProviderDetail" => {
            let detail = string_arg(args, 0, number);
            Ok(Value::String(errors::truncate_provider_detail(&detail)?))
        }
        other => panic!("case {number}: unknown function {other}"),
    }
}

#[test]
fn errors_cases_replay() {
    replay("errors", include_str!("cases/errors.jsonl"), 790, dispatch);
}
