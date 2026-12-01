use super::accelerator::parse_quick_translate_shortcut;
use crate::types::quick_translate::ParsedShortcut;

/// Checks an accelerator against the registration constraints of
/// `createQuickTranslateRegistrar`'s `apply`
/// (`quick-translate-registrar.ts:70-141`) that the core can apply: parse it,
/// then require a `meta` or `ctrl` primary modifier, in the TypeScript order.
/// The `Err` value carries the `reason` of the failed `RegistrarApplyResult`
/// verbatim. The constraint the core cannot apply is the key-name lookup in
/// `uiohook-napi`'s `UiohookKey` map (`registrar:71-78`): that map belongs to
/// the OS key hook the apps own, and an accelerator whose key the hook cannot
/// observe fails at the app's registration, not here (`CONTRACT.md` section 7:
/// "The OS key hook ... stay in the apps"). A `Core::set_shortcut` therefore
/// accepts accelerators the registrar would reject on that one check.
pub(crate) fn check_accelerator(
    accelerator: &str,
    platform: &str,
) -> Result<ParsedShortcut, String> {
    let shortcut = parse_quick_translate_shortcut(accelerator, platform)?;
    check_primary_modifier(&shortcut)?;
    Ok(shortcut)
}

fn check_primary_modifier(shortcut: &ParsedShortcut) -> Result<(), String> {
    if shortcut.modifier == "meta" || shortcut.modifier == "ctrl" {
        return Ok(());
    }
    let modifier = shortcut.modifier.as_str();
    Err(format!(
        "Primary modifier \"{modifier}\" is not supported for the global quick-translate shortcut"
    ))
}

#[cfg(test)]
mod tests {
    use super::check_accelerator;

    fn reason(accelerator: &str, platform: &str) -> String {
        check_accelerator(accelerator, platform)
            .err()
            .unwrap_or_default()
    }

    #[test]
    fn accepts_a_valid_accelerator_with_the_parsed_shortcut() {
        let shortcut = check_accelerator("Ctrl+C+C", "linux")
            .unwrap_or_else(|reason| panic!("expected ok, got {reason}"));
        assert_eq!(shortcut.key, "C");
        assert_eq!(shortcut.modifier, "ctrl");
        assert_eq!(shortcut.chord, "double");
    }

    #[test]
    fn accepts_single_press_accelerators() {
        let shortcut = check_accelerator("Ctrl+T", "linux")
            .unwrap_or_else(|reason| panic!("expected ok, got {reason}"));
        assert_eq!(shortcut.chord, "single");
    }

    #[test]
    fn rejects_malformed_accelerator_strings_with_the_parse_message() {
        assert_eq!(
            reason("definitely-not-a-shortcut", "linux"),
            "Shortcut must include at least one modifier and one key"
        );
    }

    #[test]
    fn rejects_alt_primary_modifiers() {
        assert_eq!(
            reason("Alt+Shift+T", "linux"),
            "Primary modifier \"alt\" is not supported for the global quick-translate shortcut"
        );
    }

    #[test]
    fn rejects_shift_primary_modifiers() {
        assert_eq!(
            reason("Shift+F5", "linux"),
            "Primary modifier \"shift\" is not supported for the global quick-translate shortcut"
        );
    }

    #[test]
    fn accepts_darwin_meta_chords_and_the_default_accelerator_on_every_platform() {
        let darwin = check_accelerator("CommandOrControl+C+C", "darwin")
            .unwrap_or_else(|reason| panic!("expected ok, got {reason}"));
        assert_eq!(darwin.modifier, "meta");
        let linux = check_accelerator("CommandOrControl+C+C", "linux")
            .unwrap_or_else(|reason| panic!("expected ok, got {reason}"));
        assert_eq!(linux.modifier, "ctrl");
        let super_alias = check_accelerator("Super+C+C", "linux")
            .unwrap_or_else(|reason| panic!("expected ok, got {reason}"));
        assert_eq!(super_alias.modifier, "meta");
    }
}
