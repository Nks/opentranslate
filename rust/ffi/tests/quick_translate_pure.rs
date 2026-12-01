use opentranslate_ffi::format_shortcut_for_display;
use opentranslate_ffi::parse_quick_translate_shortcut;
use opentranslate_ffi::validate_quick_translate_shortcut;

#[test]
fn parse_splits_a_double_chord_on_darwin_into_its_parts() {
    let parsed =
        parse_quick_translate_shortcut("CommandOrControl+C+C".to_owned(), "darwin".to_owned())
            .expect("grammatical accelerator");
    assert_eq!(parsed.modifier, "meta");
    assert_eq!(parsed.modifiers, ["meta"]);
    assert_eq!(parsed.key, "C");
    assert_eq!(parsed.chord, "double");
}

#[test]
fn parse_resolves_command_or_control_to_ctrl_and_orders_modifiers() {
    let parsed = parse_quick_translate_shortcut("CmdOrCtrl+Shift+K".to_owned(), "linux".to_owned())
        .expect("grammatical accelerator");
    assert_eq!(parsed.modifier, "ctrl");
    assert_eq!(parsed.modifiers, ["ctrl", "shift"]);
    assert_eq!(parsed.key, "K");
    assert_eq!(parsed.chord, "single");
}

fn rejection(accelerator: &str, platform: &str) -> String {
    parse_quick_translate_shortcut(accelerator.to_owned(), platform.to_owned())
        .expect_err("rejection expected")
        .parts()
        .message
        .clone()
}

#[test]
fn parse_answers_the_shipped_rejection_texts_as_unknown_errors() {
    assert_eq!(
        rejection("", "darwin"),
        "Shortcut accelerator must be a non-empty string"
    );
    assert_eq!(
        rejection("Ctrl", "darwin"),
        "Shortcut must include at least one modifier and one key"
    );
    assert_eq!(
        rejection("Ctrl+Shift", "darwin"),
        "Shortcut must include a non-modifier key"
    );
    assert_eq!(
        rejection("C+C", "darwin"),
        "Shortcut must include at least one modifier"
    );
    assert_eq!(
        rejection("Cmd+C+D", "darwin"),
        "Chord shortcut must repeat the same key twice (e.g. C+C)"
    );
    let error = parse_quick_translate_shortcut("Ctrl".to_owned(), "darwin".to_owned())
        .expect_err("single token rejected");
    assert_eq!(error.category_id(), "unknown");
    assert_eq!(error.error_name(), "Error");
}

#[test]
fn validate_answers_empty_or_the_single_rejection() {
    assert_eq!(
        validate_quick_translate_shortcut("CommandOrControl+C+C".to_owned(), "linux".to_owned()),
        Vec::<String>::new()
    );
    let rejected = validate_quick_translate_shortcut(String::new(), "linux".to_owned());
    assert_eq!(
        rejected,
        ["Shortcut accelerator must be a non-empty string"]
    );
}

#[test]
fn format_renders_platform_glyphs_and_falls_back_to_the_raw_text() {
    assert_eq!(
        format_shortcut_for_display("CommandOrControl+C+C".to_owned(), "darwin".to_owned()),
        "⌘+C+C"
    );
    assert_eq!(
        format_shortcut_for_display("CommandOrControl+C+C".to_owned(), "linux".to_owned()),
        "Ctrl+C+C"
    );
    assert_eq!(
        format_shortcut_for_display("Ctrl+Shift+T".to_owned(), "darwin".to_owned()),
        "⌃+⇧+T"
    );
    assert_eq!(
        format_shortcut_for_display("banana".to_owned(), "darwin".to_owned()),
        "banana"
    );
}
