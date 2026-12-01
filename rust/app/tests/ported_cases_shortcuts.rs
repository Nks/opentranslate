use opentranslate_core::ported::js;
use opentranslate_core::ported::shortcuts;
use serde_json::Value;

mod ported_cases;

use ported_cases::{arg_value, option_value, replay, string_arg};

fn dispatch(name: &str, args: &[Value], number: usize) -> Result<Value, String> {
    match name {
        "formatQuickTranslateShortcut" => {
            let shortcut = arg_value(args, 0);
            Ok(Value::String(shortcuts::format_quick_translate_shortcut(
                &shortcut,
            )?))
        }
        "resolveUiohookKeycode" => {
            let key = string_arg(args, 0, number);
            let key_map = arg_value(args, 1);
            let resolved = shortcuts::resolve_uiohook_keycode(&key, &key_map)?;
            Ok(option_value(resolved, js::number))
        }
        other => panic!("case {number}: unknown function {other}"),
    }
}

#[test]
fn shortcuts_cases_replay() {
    replay(
        "shortcuts",
        include_str!("cases/shortcuts.jsonl"),
        501,
        dispatch,
    );
}
