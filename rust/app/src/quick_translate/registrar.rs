use serde_json::Value;

use super::accelerator::parse_quick_translate_shortcut;
use crate::ported::shortcuts::resolve_uiohook_keycode;
use crate::types::quick_translate::ParsedShortcut;

/// A shortcut that passed every constraint the registrar applies before an OS
/// registration.
pub(crate) struct Registration {
    pub(crate) shortcut: ParsedShortcut,
    pub(crate) keycode: f64,
}

/// Port of the constraint checks of `createQuickTranslateRegistrar`'s `apply`
/// (`quick-translate-registrar.ts:70-141`) without the uiohook observer or
/// detector wiring: parse the accelerator, resolve the key in `key_map`, and
/// require a `meta` or `ctrl` primary modifier, in the TypeScript order. The
/// `Err` value carries the `reason` of the failed `RegistrarApplyResult`,
/// except for a `key_map` that JavaScript cannot read (`null` or `undefined`):
/// there it returns the `TypeError` message instead, where today's app throws.
/// The TypeScript calls `resolveUiohookKeycode` outside the `try` that guards
/// `observer.start`, so its `TypeError` escapes `apply` entirely
/// (`quick-translate-registrar.ts:70-73,128-141`) and nothing upstream catches
/// it.
pub(crate) fn check_registration(
    accelerator: &str,
    platform: &str,
    key_map: &Value,
) -> Result<Registration, String> {
    let shortcut = parse_quick_translate_shortcut(accelerator, platform)?;
    let keycode = resolve_keycode(&shortcut, key_map)?;
    check_primary_modifier(&shortcut)?;
    Ok(Registration { shortcut, keycode })
}

fn resolve_keycode(shortcut: &ParsedShortcut, key_map: &Value) -> Result<f64, String> {
    let key = shortcut.key.as_str();
    resolve_uiohook_keycode(key, key_map)?
        .ok_or_else(|| format!("Unsupported key \"{key}\" for global shortcut"))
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
    use super::check_registration;
    use serde_json::{Value, json};

    fn key_map() -> Value {
        json!({"C": 46, "T": 20, "F5": 63})
    }

    fn reason(accelerator: &str, platform: &str) -> String {
        check_registration(accelerator, platform, &key_map())
            .err()
            .unwrap_or_default()
    }

    #[test]
    fn starts_a_fresh_registration_for_a_valid_accelerator() {
        let registration = check_registration("Ctrl+C+C", "linux", &key_map())
            .unwrap_or_else(|reason| panic!("expected ok, got {reason}"));
        assert_eq!(registration.keycode, 46.0);
        assert_eq!(registration.shortcut.key, "C");
        assert_eq!(registration.shortcut.modifier, "ctrl");
        assert_eq!(registration.shortcut.chord, "double");
    }

    #[test]
    fn passes_the_resolved_uiohook_keycode_for_a_single_press() {
        let registration = check_registration("Ctrl+T", "linux", &key_map())
            .unwrap_or_else(|reason| panic!("expected ok, got {reason}"));
        assert_eq!(registration.keycode, 20.0);
        assert_eq!(registration.shortcut.chord, "single");
    }

    #[test]
    fn rejects_unknown_key_names() {
        assert_eq!(
            reason("Ctrl+Q", "linux"),
            "Unsupported key \"Q\" for global shortcut"
        );
    }

    #[test]
    fn checks_the_key_before_the_primary_modifier() {
        assert_eq!(
            reason("Alt+Q", "linux"),
            "Unsupported key \"Q\" for global shortcut"
        );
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
        let darwin = check_registration("CommandOrControl+C+C", "darwin", &key_map())
            .unwrap_or_else(|reason| panic!("expected ok, got {reason}"));
        assert_eq!(darwin.shortcut.modifier, "meta");
        let win32 = check_registration("CommandOrControl+C+C", "win32", &key_map())
            .unwrap_or_else(|reason| panic!("expected ok, got {reason}"));
        assert_eq!(win32.shortcut.modifier, "ctrl");
        let super_alias = check_registration("Super+C+C", "linux", &key_map())
            .unwrap_or_else(|reason| panic!("expected ok, got {reason}"));
        assert_eq!(super_alias.shortcut.modifier, "meta");
    }

    #[test]
    fn propagates_a_broken_key_map_read_like_the_typescript_throws() {
        let broken_key_map = check_registration("Ctrl+C+C", "linux", &Value::Null)
            .err()
            .unwrap_or_default();
        assert_eq!(
            broken_key_map,
            "TypeError: Cannot read properties of null (reading 'C')"
        );
    }
}
