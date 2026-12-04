use atspi::proxy::device_event_controller::{DeviceEventControllerProxy, KeySynthType};
use atspi::zbus::Connection;

pub(crate) const KEY_TAB: i32 = 0xFF09;
pub const KEY_ENTER: i32 = 0xFF0D;
pub(crate) const KEY_UP: i32 = 0xFF52;
pub(crate) const KEY_DOWN: i32 = 0xFF54;

pub const MODIFIER_SHIFT: i32 = 0x1;
pub const MODIFIER_CONTROL: i32 = 0x4;
pub const MODIFIER_ALT: i32 = 0x8;
pub const MODIFIER_SUPER: i32 = 0x40;

#[must_use]
pub fn keysym_of(key: &str) -> Option<i32> {
    let lowered = key.to_lowercase();
    let mut chars = lowered.chars();
    if let (Some(character), None) = (chars.next(), chars.next()) {
        return char_keysym(character);
    }
    match lowered.as_str() {
        "escape" | "esc" => Some(0xFF1B),
        "backspace" => Some(0xFF08),
        "tab" => Some(KEY_TAB),
        "return" | "enter" => Some(KEY_ENTER),
        "space" => Some(0x20),
        "slash" => Some(0x2F),
        "up" => Some(KEY_UP),
        "down" => Some(KEY_DOWN),
        "left" => Some(0xFF51),
        "right" => Some(0xFF53),
        "shift" => Some(0xFFE1),
        "alt" => Some(0xFFE9),
        "control" | "ctrl" => Some(0xFFE3),
        "meta" | "super" => Some(0xFFEB),
        _ => function_keysym(&lowered),
    }
}

fn char_keysym(character: char) -> Option<i32> {
    if character.is_ascii_alphanumeric() || matches!(character, ' ' | '/' | '.' | '-' | ',') {
        return i32::try_from(u32::from(character)).ok();
    }
    None
}

fn function_keysym(lowered: &str) -> Option<i32> {
    let digits = lowered.strip_prefix('f')?;
    if digits.is_empty() || digits.len() > 2 || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let number = digits.parse::<i32>().ok()?;
    if !(1..=12).contains(&number) {
        return None;
    }
    Some(0xFFBE + number - 1)
}

#[must_use]
pub fn modifier_mask(modifier: &str) -> Option<i32> {
    match modifier.to_lowercase().as_str() {
        "shift" => Some(MODIFIER_SHIFT),
        "control" | "ctrl" => Some(MODIFIER_CONTROL),
        "alt" => Some(MODIFIER_ALT),
        "meta" | "super" => Some(MODIFIER_SUPER),
        _ => None,
    }
}

#[must_use]
pub fn combine_modifier_masks(modifiers: &[String]) -> Option<i32> {
    let mut mask = 0;
    for modifier in modifiers {
        mask |= modifier_mask(modifier)?;
    }
    Some(mask)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ComboEventKind {
    LockModifiers,
    Trigger,
    UnlockModifiers,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ComboEvent {
    pub code: i32,
    pub kind: ComboEventKind,
}

#[must_use]
pub fn combo_events(mask: i32, keysym: i32) -> Vec<ComboEvent> {
    let mut events = Vec::new();
    if mask != 0 {
        events.push(ComboEvent {
            code: mask,
            kind: ComboEventKind::LockModifiers,
        });
    }
    events.push(ComboEvent {
        code: keysym,
        kind: ComboEventKind::Trigger,
    });
    if mask != 0 {
        events.push(ComboEvent {
            code: mask,
            kind: ComboEventKind::UnlockModifiers,
        });
    }
    events
}

async fn controller(
    bus: &'static Connection,
) -> Result<DeviceEventControllerProxy<'static>, String> {
    DeviceEventControllerProxy::new(bus)
        .await
        .map_err(|error| error.to_string())
}

pub async fn press_key(bus: &'static Connection, keysym: i32) -> Result<(), String> {
    controller(bus)
        .await?
        .generate_keyboard_event(keysym, "", KeySynthType::Sym)
        .await
        .map_err(|error| error.to_string())
}

pub async fn press_key_combo(
    bus: &'static Connection,
    key: &str,
    modifiers: &[String],
) -> Result<(), String> {
    let keysym = keysym_of(key).ok_or_else(|| format!("press-key: no keysym for {key:?}"))?;
    let mask = combine_modifier_masks(modifiers)
        .ok_or_else(|| format!("press-key: no modifier mask in {modifiers:?}"))?;
    let controller = controller(bus).await?;
    let mut failure: Option<String> = None;
    for event in combo_events(mask, keysym) {
        let synth = match event.kind {
            ComboEventKind::LockModifiers => KeySynthType::Lockmodifiers,
            ComboEventKind::Trigger => KeySynthType::Sym,
            ComboEventKind::UnlockModifiers => KeySynthType::Unlockmodifiers,
        };
        if let Err(error) = controller
            .generate_keyboard_event(event.code, "", synth)
            .await
            && failure.is_none()
        {
            failure = Some(error.to_string());
        }
    }
    match failure {
        Some(error) => Err(format!(
            "press-key: key delivery failed, plan fully sent: {error}"
        )),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ComboEvent, ComboEventKind, combine_modifier_masks, combo_events, function_keysym,
        keysym_of, modifier_mask,
    };

    #[test]
    fn combo_plan_without_modifiers_is_a_single_trigger() {
        assert_eq!(
            combo_events(0, 0x2F),
            vec![ComboEvent {
                code: 0x2F,
                kind: ComboEventKind::Trigger
            }]
        );
    }

    #[test]
    fn combo_plan_locks_modifiers_triggers_then_unlocks() {
        assert_eq!(
            combo_events(0x5, 0x6B),
            vec![
                ComboEvent {
                    code: 0x5,
                    kind: ComboEventKind::LockModifiers
                },
                ComboEvent {
                    code: 0x6B,
                    kind: ComboEventKind::Trigger
                },
                ComboEvent {
                    code: 0x5,
                    kind: ComboEventKind::UnlockModifiers
                },
            ]
        );
    }

    #[test]
    fn keysyms_are_layout_free_values() {
        assert_eq!(keysym_of("Escape"), Some(0xFF1B));
        assert_eq!(keysym_of("esc"), Some(0xFF1B));
        assert_eq!(keysym_of("Return"), Some(0xFF0D));
        assert_eq!(keysym_of("enter"), Some(0xFF0D));
        assert_eq!(keysym_of("Tab"), Some(0xFF09));
        assert_eq!(keysym_of("BackSpace"), Some(0xFF08));
        assert_eq!(keysym_of("k"), Some(0x6B));
        assert_eq!(keysym_of("W"), Some(0x77));
        assert_eq!(keysym_of("1"), Some(0x31));
        assert_eq!(keysym_of("0"), Some(0x30));
        assert_eq!(keysym_of("space"), Some(0x20));
        assert_eq!(keysym_of(" "), Some(0x20));
        assert_eq!(keysym_of("/"), Some(0x2F));
        assert_eq!(keysym_of("up"), Some(0xFF52));
        assert_eq!(keysym_of("down"), Some(0xFF54));
        assert_eq!(keysym_of("left"), Some(0xFF51));
        assert_eq!(keysym_of("right"), Some(0xFF53));
    }

    #[test]
    fn function_keysyms_follow_the_x11_range() {
        assert_eq!(function_keysym("f1"), Some(0xFFBE));
        assert_eq!(function_keysym("f4"), Some(0xFFC1));
        assert_eq!(function_keysym("f12"), Some(0xFFC9));
        assert_eq!(function_keysym("f13"), None);
        assert_eq!(keysym_of("f1"), Some(0xFFBE));
    }

    #[test]
    fn unknown_and_empty_key_names_have_no_keysym() {
        assert_eq!(keysym_of("help"), None);
        assert_eq!(keysym_of(""), None);
        assert_eq!(keysym_of("\\"), None);
    }

    #[test]
    fn modifier_names_map_to_x11_masks_without_electron_aliases() {
        assert_eq!(modifier_mask("Ctrl"), Some(0x4));
        assert_eq!(modifier_mask("control"), Some(0x4));
        assert_eq!(modifier_mask("Shift"), Some(0x1));
        assert_eq!(modifier_mask("Alt"), Some(0x8));
        assert_eq!(modifier_mask("Meta"), Some(0x40));
        assert_eq!(modifier_mask("Super"), Some(0x40));
        assert_eq!(modifier_mask("CommandOrControl"), None);
        assert_eq!(modifier_mask("Hyper"), None);
    }

    #[test]
    fn modifier_masks_combine_by_or() {
        assert_eq!(
            combine_modifier_masks(&["Ctrl".to_owned(), "Shift".to_owned()]),
            Some(0x5)
        );
        assert_eq!(combine_modifier_masks(&[]), Some(0));
        assert_eq!(
            combine_modifier_masks(&["Hyper".to_owned()]),
            None,
            "an unknown modifier must fail the step"
        );
    }
}
