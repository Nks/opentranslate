use opentranslate_core::types::quick_translate::ParsedShortcut;
use opentranslate_core::{parse_quick_translate_shortcut, validate_quick_translate_shortcut};

const DEFAULT_ACCELERATOR: &str = "CommandOrControl+C+C";

fn parse(accelerator: &str, platform: &str) -> ParsedShortcut {
    parse_quick_translate_shortcut(accelerator, platform)
        .unwrap_or_else(|reason| panic!("expected ok, got {reason}"))
}

fn rejection(accelerator: &str, platform: &str) -> String {
    validate_quick_translate_shortcut(accelerator, platform)
        .first()
        .cloned()
        .unwrap_or_default()
}

#[test]
fn parses_the_default_accelerator_on_darwin_as_a_meta_chord() {
    let parsed = parse(DEFAULT_ACCELERATOR, "darwin");
    assert_eq!(parsed.modifier, "meta");
    assert_eq!(parsed.modifiers, vec!["meta".to_owned()]);
    assert_eq!(parsed.key, "C");
    assert_eq!(parsed.chord, "double");
}

#[test]
fn parses_the_default_accelerator_on_win32_as_a_ctrl_chord() {
    let parsed = parse(DEFAULT_ACCELERATOR, "win32");
    assert_eq!(parsed.modifier, "ctrl");
    assert_eq!(parsed.modifiers, vec!["ctrl".to_owned()]);
    assert_eq!(parsed.key, "C");
    assert_eq!(parsed.chord, "double");
}

#[test]
fn parses_the_default_accelerator_on_linux_as_a_ctrl_chord() {
    let parsed = parse(DEFAULT_ACCELERATOR, "linux");
    assert_eq!(parsed.modifier, "ctrl");
    assert_eq!(parsed.chord, "double");
}

#[test]
fn parses_single_press_shortcuts_with_multiple_modifiers() {
    let parsed = parse("Ctrl+Shift+T", "linux");
    assert_eq!(parsed.modifier, "ctrl");
    assert_eq!(
        parsed.modifiers,
        vec!["ctrl".to_owned(), "shift".to_owned()]
    );
    assert_eq!(parsed.key, "T");
    assert_eq!(parsed.chord, "single");
}

#[test]
fn normalizes_cmd_and_command_aliases_to_meta() {
    let parsed = parse("Cmd+K", "darwin");
    assert_eq!(parsed.modifier, "meta");
    assert_eq!(parsed.key, "K");
    let parsed_two = parse("Command+K", "darwin");
    assert_eq!(parsed_two.modifier, "meta");
}

#[test]
fn uppercases_single_letter_keys() {
    let parsed = parse("Ctrl+q", "linux");
    assert_eq!(parsed.key, "Q");
}

#[test]
fn preserves_function_keys_like_f5() {
    let parsed = parse("Ctrl+F5", "linux");
    assert_eq!(parsed.key, "F5");
}

#[test]
fn orders_modifiers_canonically() {
    let parsed = parse("Shift+Alt+Ctrl+Meta+K", "darwin");
    assert_eq!(
        parsed.modifiers,
        vec![
            "meta".to_owned(),
            "ctrl".to_owned(),
            "alt".to_owned(),
            "shift".to_owned()
        ]
    );
    assert_eq!(parsed.modifier, "meta");
}

#[test]
fn rejects_empty_strings() {
    assert_eq!(
        rejection("", "darwin"),
        "Shortcut accelerator must be a non-empty string"
    );
}

#[test]
fn rejects_shortcuts_with_no_modifier() {
    assert_eq!(
        rejection("C", "darwin"),
        "Shortcut must include at least one modifier and one key"
    );
}

#[test]
fn rejects_shortcuts_with_only_modifiers() {
    assert_eq!(
        rejection("Ctrl+Shift", "linux"),
        "Shortcut must include a non-modifier key"
    );
}

#[test]
fn rejects_plain_alpha_keys_without_a_modifier() {
    assert_eq!(
        rejection("A+A", "linux"),
        "Shortcut must include at least one modifier"
    );
}

#[test]
fn rejects_chord_shortcuts_where_the_two_keys_differ() {
    assert_eq!(
        rejection("Ctrl+C+V", "linux"),
        "Chord shortcut must repeat the same key twice (e.g. C+C)"
    );
}

#[test]
fn rejects_accelerators_with_more_than_two_trailing_keys() {
    assert_eq!(
        rejection("Ctrl+C+C+C", "linux"),
        "Shortcut supports at most two trailing key presses"
    );
}

#[test]
fn valid_accelerators_validate_to_no_issues() {
    assert_eq!(
        validate_quick_translate_shortcut("Ctrl+Shift+T", "linux"),
        Vec::<String>::new()
    );
}

#[test]
fn invalid_accelerators_validate_to_one_issue() {
    let issues = validate_quick_translate_shortcut("justletters", "linux");
    assert_eq!(issues.len(), 1);
    assert_eq!(
        issues.first().cloned().unwrap_or_default(),
        "Shortcut must include at least one modifier and one key"
    );
}

#[test]
fn empty_accelerators_validate_to_the_type_message() {
    assert_eq!(
        validate_quick_translate_shortcut("   ", "linux"),
        vec!["Shortcut accelerator must be a non-empty string".to_owned()]
    );
}

#[test]
fn key_normalization_follows_js_utf16_indexing() {
    assert_eq!(parse("Ctrl+😀", "linux").key, "😀");
    assert_eq!(parse("Ctrl+😀+😀", "linux").chord, "double");
    assert_eq!(parse("Ctrl+ß", "linux").key, "SS");
    assert_eq!(parse("ctrl+space", "linux").key, "Space");
    assert_eq!(parse("ctrl+f12+f12", "linux").key, "F12");
    assert_eq!(parse("Ctrl+F123", "linux").key, "F123");
}

#[test]
fn final_sigma_keys_match_the_typescript_normalization() {
    assert_eq!(parse("Ctrl+ΑΒΣ", "linux").key, "Αβς");
    assert_eq!(
        validate_quick_translate_shortcut("Ctrl+ΑΒΣ+Αβς", "linux"),
        Vec::<String>::new()
    );
    assert_eq!(
        validate_quick_translate_shortcut("Ctrl+ΑβΣ+ΑΒΣ", "linux"),
        Vec::<String>::new()
    );
    assert_eq!(parse("Ctrl+ΑΣΒ", "linux").key, "Ασβ");
}

#[test]
fn astral_case_mapped_keys_stay_as_the_typescript_leaves_them() {
    assert_eq!(parse("Ctrl+𐐨", "linux").key, "𐐨");
    assert_eq!(
        validate_quick_translate_shortcut("Ctrl+𐐨+𐐀", "linux"),
        vec!["Chord shortcut must repeat the same key twice (e.g. C+C)".to_owned()]
    );
}

#[test]
fn whitespace_in_and_between_tokens_is_dropped() {
    let parsed = parse(" ctrl + c + c ", "linux");
    assert_eq!(parsed.key, "C");
    assert_eq!(parsed.chord, "double");
    assert_eq!(parse("Ctrl++C", "linux").key, "C");
}
