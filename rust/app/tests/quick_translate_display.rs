use opentranslate_core::format_shortcut_for_display;
use opentranslate_core::parse_quick_translate_shortcut;
use opentranslate_core::ported::shortcuts::{
    format_quick_translate_shortcut, resolve_uiohook_keycode,
};
use serde_json::{Value, json};

const DEFAULT_ACCELERATOR: &str = "CommandOrControl+C+C";

fn parse(accelerator: &str, platform: &str) -> Value {
    let parsed = parse_quick_translate_shortcut(accelerator, platform)
        .unwrap_or_else(|reason| panic!("expected ok, got {reason}"));
    serde_json::to_value(&parsed).unwrap_or(Value::Null)
}

fn key_map() -> Value {
    json!({"C": 46, "T": 20, "F5": 63})
}

#[test]
fn formats_a_parsed_shortcut_back_to_a_canonical_accelerator() {
    let formatted = format_quick_translate_shortcut(&parse("Ctrl+C+C", "linux"))
        .unwrap_or_else(|reason| panic!("expected ok, got {reason}"));
    assert_eq!(formatted, "Ctrl+C+C");
}

#[test]
fn formats_canonical_modifier_order_regardless_of_input_order() {
    let formatted = format_quick_translate_shortcut(&parse("Shift+Alt+Ctrl+K", "linux"))
        .unwrap_or_else(|reason| panic!("expected ok, got {reason}"));
    assert_eq!(formatted, "Ctrl+Alt+Shift+K");
}

#[test]
fn renders_the_command_glyph_on_darwin_for_the_meta_modifier() {
    assert_eq!(
        format_shortcut_for_display(DEFAULT_ACCELERATOR, "darwin"),
        "⌘+C+C"
    );
}

#[test]
fn spells_out_ctrl_on_win32() {
    assert_eq!(
        format_shortcut_for_display(DEFAULT_ACCELERATOR, "win32"),
        "Ctrl+C+C"
    );
}

#[test]
fn spells_out_ctrl_on_linux() {
    assert_eq!(
        format_shortcut_for_display(DEFAULT_ACCELERATOR, "linux"),
        "Ctrl+C+C"
    );
}

#[test]
fn renders_every_display_label_per_platform() {
    assert_eq!(
        format_shortcut_for_display("Shift+Alt+Ctrl+Meta+K", "darwin"),
        "⌘+⌃+⌥+⇧+K"
    );
    assert_eq!(
        format_shortcut_for_display("Shift+Alt+Ctrl+Meta+K", "linux"),
        "Win+Ctrl+Alt+Shift+K"
    );
    assert_eq!(
        format_shortcut_for_display("Shift+Alt+Ctrl+Meta+K", "win32"),
        "Win+Ctrl+Alt+Shift+K"
    );
}

#[test]
fn renders_a_single_chord_without_the_repeated_key() {
    assert_eq!(
        format_shortcut_for_display("Ctrl+Shift+T", "linux"),
        "Ctrl+Shift+T"
    );
}

#[test]
fn an_accelerator_that_fails_to_parse_renders_raw() {
    assert_eq!(
        format_shortcut_for_display("justletters", "linux"),
        "justletters"
    );
    assert_eq!(
        format_shortcut_for_display("Ctrl+Shift", "linux"),
        "Ctrl+Shift"
    );
}

#[test]
fn resolves_the_numeric_keycode_when_the_key_exists_in_the_map() {
    let c = resolve_uiohook_keycode("C", &key_map()).ok().flatten();
    let f5 = resolve_uiohook_keycode("F5", &key_map()).ok().flatten();
    assert_eq!(c, Some(46.0));
    assert_eq!(f5, Some(63.0));
}

#[test]
fn resolves_null_for_unknown_key_names() {
    let resolved = resolve_uiohook_keycode("Zzz", &json!({"C": 46}))
        .ok()
        .flatten();
    assert_eq!(resolved, None);
}
