use crate::settings::zod::js_trim;

const MODIFIER_ALIASES: [(&str, &str); 11] = [
    ("cmd", "meta"),
    ("command", "meta"),
    ("meta", "meta"),
    ("super", "meta"),
    ("win", "meta"),
    ("ctrl", "ctrl"),
    ("control", "ctrl"),
    ("alt", "alt"),
    ("option", "alt"),
    ("opt", "alt"),
    ("shift", "shift"),
];

const COMMAND_OR_CONTROL: [&str; 2] = ["commandorcontrol", "cmdorctrl"];

/// Platform whose modifier rules the accelerator parser resolves against,
/// carrying the `shared/shortcuts/` platform strings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsPlatform {
    Linux,
    Darwin,
}

impl SettingsPlatform {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Linux => "linux",
            Self::Darwin => "darwin",
        }
    }

    fn command_or_control(self) -> &'static str {
        match self {
            Self::Linux => "ctrl",
            Self::Darwin => "meta",
        }
    }
}

pub(crate) fn validate_quick_translate_shortcut(
    accelerator: &str,
    platform: SettingsPlatform,
) -> Vec<String> {
    parse_shortcut(accelerator, platform)
        .err()
        .into_iter()
        .collect()
}

fn parse_shortcut(accelerator: &str, platform: SettingsPlatform) -> Result<(), String> {
    if js_trim(accelerator).is_empty() {
        return Err("Shortcut accelerator must be a non-empty string".to_owned());
    }
    let tokens: Vec<&str> = accelerator
        .split('+')
        .map(js_trim)
        .filter(|token| !token.is_empty())
        .collect();
    if tokens.len() < 2 {
        return Err("Shortcut must include at least one modifier and one key".to_owned());
    }
    let mut modifiers: Vec<&str> = Vec::new();
    let mut keys: Vec<&str> = Vec::new();
    for token in tokens {
        let normalized = token.to_lowercase();
        if COMMAND_OR_CONTROL.contains(&normalized.as_str()) {
            let mapped = platform.command_or_control();
            if !modifiers.contains(&mapped) {
                modifiers.push(mapped);
            }
        } else if let Some((_, modifier)) = MODIFIER_ALIASES
            .iter()
            .find(|(alias, _)| *alias == normalized.as_str())
        {
            if !modifiers.contains(modifier) {
                modifiers.push(modifier);
            }
        } else {
            keys.push(token);
        }
    }
    if modifiers.is_empty() {
        return Err("Shortcut must include at least one modifier".to_owned());
    }
    if keys.is_empty() {
        return Err("Shortcut must include a non-modifier key".to_owned());
    }
    if keys.len() > 2 {
        return Err("Shortcut supports at most two trailing key presses".to_owned());
    }
    let key_names: Vec<String> = keys.iter().map(|key| normalize_key_name(key)).collect();
    if key_names.len() == 2 && key_names[0] != key_names[1] {
        return Err("Chord shortcut must repeat the same key twice (e.g. C+C)".to_owned());
    }
    Ok(())
}

fn normalize_key_name(token: &str) -> String {
    let trimmed = js_trim(token);
    let mut characters = trimmed.chars();
    let first = characters.next().unwrap_or(' ');
    let rest: String = characters.collect();
    if rest.is_empty() {
        return first.to_uppercase().collect();
    }
    if let Some(digits) = f_key_digits(first, &rest) {
        return format!("F{digits}");
    }
    let mut name: String = first.to_uppercase().collect();
    name.push_str(&rest.to_lowercase());
    name
}

fn f_key_digits(first: char, rest: &str) -> Option<&str> {
    if !matches!(first, 'F' | 'f') || rest.is_empty() || rest.len() > 2 {
        return None;
    }
    if rest.bytes().all(|byte| byte.is_ascii_digit()) {
        Some(rest)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{SettingsPlatform, validate_quick_translate_shortcut};

    const PLATFORMS: [SettingsPlatform; 2] = [SettingsPlatform::Linux, SettingsPlatform::Darwin];

    #[test]
    fn platform_values_are_the_ported_shortcut_strings() {
        assert_eq!(SettingsPlatform::Linux.as_str(), "linux");
        assert_eq!(SettingsPlatform::Darwin.as_str(), "darwin");
    }

    #[test]
    fn valid_accelerators_have_no_issues() {
        for platform in PLATFORMS {
            for accelerator in [
                "CommandOrControl+C+C",
                "Ctrl+Shift+X",
                "CmdOrCtrl+F12+F12",
                "ctrl+c+ c",
                "CommandOrControl+Shift+T",
            ] {
                assert!(
                    validate_quick_translate_shortcut(accelerator, platform).is_empty(),
                    "expected valid on {}: {accelerator}",
                    platform.as_str()
                );
            }
        }
    }

    #[test]
    fn invalid_accelerators_report_verbatim_messages() {
        let cases = [
            ("", "Shortcut accelerator must be a non-empty string"),
            ("  ", "Shortcut accelerator must be a non-empty string"),
            ("C+C", "Shortcut must include at least one modifier"),
            (
                "Ctrl",
                "Shortcut must include at least one modifier and one key",
            ),
            (
                "Ctrl+C+X",
                "Chord shortcut must repeat the same key twice (e.g. C+C)",
            ),
            (
                "Shift",
                "Shortcut must include at least one modifier and one key",
            ),
            (
                "Ctrl+C+C+C",
                "Shortcut supports at most two trailing key presses",
            ),
        ];
        for platform in PLATFORMS {
            for (accelerator, expected) in cases {
                let issues = validate_quick_translate_shortcut(accelerator, platform);
                assert_eq!(issues, vec![expected.to_owned()], "case: {accelerator}");
            }
        }
    }

    #[test]
    fn modifier_only_is_not_a_key() {
        for platform in PLATFORMS {
            assert_eq!(
                validate_quick_translate_shortcut("Ctrl+Shift", platform),
                vec!["Shortcut must include a non-modifier key".to_owned()]
            );
        }
    }

    #[test]
    fn key_names_are_normalized_before_the_repeat_check() {
        for platform in PLATFORMS {
            assert_eq!(
                validate_quick_translate_shortcut("Ctrl+c+C", platform),
                Vec::<String>::new()
            );
            assert_eq!(
                validate_quick_translate_shortcut("Ctrl+f12+F12", platform),
                Vec::<String>::new()
            );
            assert_ne!(
                validate_quick_translate_shortcut("Ctrl+f1+F2", platform),
                Vec::<String>::new()
            );
        }
    }
}
