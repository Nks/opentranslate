use opentranslate_core::format_shortcut_for_display;

const DEFAULT_ACCELERATOR: &str = "CommandOrControl+C+C";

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
fn formats_canonical_modifier_order_regardless_of_input_order() {
    assert_eq!(
        format_shortcut_for_display("Shift+Alt+Ctrl+K", "linux"),
        "Ctrl+Alt+Shift+K"
    );
}

#[test]
fn repeats_the_key_for_a_double_chord_canonical_order_and_glyphs() {
    assert_eq!(
        format_shortcut_for_display("Shift+Ctrl+K+K", "linux"),
        "Ctrl+Shift+K+K"
    );
}
