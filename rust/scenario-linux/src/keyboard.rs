use atspi::proxy::device_event_controller::{DeviceEventControllerProxy, KeySynthType};
use atspi::zbus::Connection;

pub(crate) const KEY_TAB: i32 = 23;
pub const KEY_ENTER: i32 = 36;
const KEY_LEFT: i32 = 113;
const KEY_RIGHT: i32 = 114;
pub(crate) const KEY_UP: i32 = 111;
pub(crate) const KEY_DOWN: i32 = 116;

const LETTER_CODES: [(&str, i32); 26] = [
    ("q", 24),
    ("w", 25),
    ("e", 26),
    ("r", 27),
    ("t", 28),
    ("y", 29),
    ("u", 30),
    ("i", 31),
    ("o", 32),
    ("p", 33),
    ("a", 38),
    ("s", 39),
    ("d", 40),
    ("f", 41),
    ("g", 42),
    ("h", 43),
    ("j", 44),
    ("k", 45),
    ("l", 46),
    ("z", 52),
    ("x", 53),
    ("c", 54),
    ("v", 55),
    ("b", 56),
    ("n", 57),
    ("m", 58),
];

#[must_use]
pub fn x11_keycode(key: &str) -> Option<i32> {
    let lowered = key.to_lowercase();
    if lowered.chars().count() == 1 && lowered.chars().any(|ch| ch.is_ascii_digit()) {
        let digit = lowered.chars().next().unwrap_or('0');
        return Some(if digit == '0' {
            19
        } else {
            9 + digit as i32 - 48
        });
    }
    if lowered.chars().count() == 1
        && let Some((_, code)) = LETTER_CODES.iter().find(|(name, _)| *name == lowered)
    {
        return Some(*code);
    }
    match lowered.as_str() {
        "escape" | "esc" => Some(9),
        "backspace" => Some(22),
        "tab" => Some(KEY_TAB),
        "return" | "enter" => Some(KEY_ENTER),
        "space" | " " => Some(65),
        "/" | "slash" => Some(61),
        "up" => Some(KEY_UP),
        "down" => Some(KEY_DOWN),
        "left" => Some(KEY_LEFT),
        "right" => Some(KEY_RIGHT),
        _ => function_keycode(&lowered).or_else(|| letter_alias(&lowered)),
    }
}

fn function_keycode(lowered: &str) -> Option<i32> {
    let digits = lowered.strip_prefix('f')?;
    if digits.is_empty() || digits.len() > 2 || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let number = digits.parse::<i32>().ok()?;
    if !(1..=12).contains(&number) {
        return None;
    }
    Some(66 + number)
}

fn letter_alias(lowered: &str) -> Option<i32> {
    match lowered {
        "commandorcontrol" | "control" | "ctrl" => Some(37),
        "shift" => Some(50),
        "alt" => Some(64),
        "meta" | "super" | "win" => Some(133),
        _ => None,
    }
}

#[must_use]
pub fn modifier_keycode(modifier: &str) -> Option<i32> {
    letter_alias(&modifier.to_lowercase())
}

async fn controller(
    bus: &'static Connection,
) -> Result<DeviceEventControllerProxy<'static>, String> {
    DeviceEventControllerProxy::new(bus)
        .await
        .map_err(|error| error.to_string())
}

pub async fn press_key(bus: &'static Connection, keycode: i32) -> Result<(), String> {
    controller(bus)
        .await?
        .generate_keyboard_event(keycode, "", KeySynthType::Pressrelease)
        .await
        .map_err(|error| error.to_string())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ComboEventKind {
    Press,
    Trigger,
    Release,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ComboEvent {
    pub code: i32,
    pub kind: ComboEventKind,
}

#[must_use]
pub fn combo_events(modifiers: &[i32], keycode: i32) -> Vec<ComboEvent> {
    let mut events = Vec::with_capacity(modifiers.len() * 2 + 1);
    for code in modifiers {
        events.push(ComboEvent {
            code: *code,
            kind: ComboEventKind::Press,
        });
    }
    events.push(ComboEvent {
        code: keycode,
        kind: ComboEventKind::Trigger,
    });
    for code in modifiers.iter().rev() {
        events.push(ComboEvent {
            code: *code,
            kind: ComboEventKind::Release,
        });
    }
    events
}

pub async fn press_key_combo(
    bus: &'static Connection,
    key: &str,
    modifiers: &[String],
) -> Result<(), String> {
    let keycode = x11_keycode(key).ok_or_else(|| format!("press-key: no key code for {key:?}"))?;
    let mut codes = Vec::new();
    for modifier in modifiers {
        let code = modifier_keycode(modifier)
            .ok_or_else(|| format!("press-key: no key code for modifier {modifier:?}"))?;
        codes.push(code);
    }
    let controller = controller(bus).await?;
    let mut failure: Option<String> = None;
    for event in combo_events(&codes, keycode) {
        let synth = match event.kind {
            ComboEventKind::Press => KeySynthType::Press,
            ComboEventKind::Trigger => KeySynthType::Pressrelease,
            ComboEventKind::Release => KeySynthType::Release,
        };
        if let Err(error) = controller
            .generate_keyboard_event(event.code, "", synth)
            .await
        {
            // The plan always ends in releases, so a mid-plan failure never strands a held modifier.
            if failure.is_none() {
                failure = Some(error.to_string());
            }
        }
    }
    match failure {
        Some(error) => Err(format!(
            "press-key: key delivery failed, plan fully sent: {error}"
        )),
        None => Ok(()),
    }
}

pub async fn mouse_click(bus: &'static Connection, x: i32, y: i32) -> Result<(), String> {
    controller(bus)
        .await?
        .generate_mouse_event(x, y, "b1c")
        .await
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::{
        ComboEvent, ComboEventKind, combo_events, function_keycode, modifier_keycode, x11_keycode,
    };

    #[test]
    fn combo_plan_presses_modifiers_triggers_then_releases_in_reverse() {
        let plan = combo_events(&[37, 50], 46);
        assert_eq!(
            plan,
            vec![
                ComboEvent {
                    code: 37,
                    kind: ComboEventKind::Press
                },
                ComboEvent {
                    code: 50,
                    kind: ComboEventKind::Press
                },
                ComboEvent {
                    code: 46,
                    kind: ComboEventKind::Trigger
                },
                ComboEvent {
                    code: 50,
                    kind: ComboEventKind::Release
                },
                ComboEvent {
                    code: 37,
                    kind: ComboEventKind::Release
                },
            ]
        );
    }

    #[test]
    fn combo_plan_always_ends_with_every_modifier_released() {
        let plan = combo_events(&[37], 9);
        assert_eq!(
            plan.iter()
                .filter(|event| event.kind == ComboEventKind::Release)
                .count(),
            1
        );
        let empty = combo_events(&[], 9);
        assert_eq!(
            empty,
            vec![ComboEvent {
                code: 9,
                kind: ComboEventKind::Trigger
            }]
        );
    }

    #[test]
    fn escape_enter_tab_and_letters_use_x11_keycodes() {
        assert_eq!(x11_keycode("Escape"), Some(9));
        assert_eq!(x11_keycode("Return"), Some(36));
        assert_eq!(x11_keycode("Tab"), Some(23));
        assert_eq!(x11_keycode("k"), Some(45));
        assert_eq!(x11_keycode("K"), Some(45));
        assert_eq!(x11_keycode("q"), Some(24));
        assert_eq!(x11_keycode("m"), Some(58));
        assert_eq!(x11_keycode("1"), Some(10));
        assert_eq!(x11_keycode("0"), Some(19));
        assert_eq!(x11_keycode("/"), Some(61));
        assert_eq!(x11_keycode("space"), Some(65));
    }

    #[test]
    fn function_keys_and_unknown_keys_are_handled() {
        assert_eq!(function_keycode("f4"), Some(70));
        assert_eq!(function_keycode("f12"), Some(78));
        assert_eq!(function_keycode("f13"), None);
        assert_eq!(x11_keycode("f1"), Some(67));
        assert_eq!(x11_keycode("help"), None);
        assert_eq!(x11_keycode(""), None);
    }

    #[test]
    fn modifier_names_map_to_x11_modifiers() {
        assert_eq!(modifier_keycode("Ctrl"), Some(37));
        assert_eq!(modifier_keycode("CommandOrControl"), Some(37));
        assert_eq!(modifier_keycode("Shift"), Some(50));
        assert_eq!(modifier_keycode("Alt"), Some(64));
        assert_eq!(modifier_keycode("Meta"), Some(133));
        assert_eq!(modifier_keycode("Hyper"), None);
    }
}
