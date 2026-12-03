use crate::types::quick_translate::ParsedShortcut;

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

const CANONICAL_ORDER: [&str; 4] = ["meta", "ctrl", "alt", "shift"];

pub fn parse_quick_translate_shortcut(
    accelerator: &str,
    platform: &str,
) -> Result<ParsedShortcut, String> {
    if accelerator.trim().is_empty() {
        return Err("Shortcut accelerator must be a non-empty string".to_owned());
    }
    let tokens: Vec<&str> = accelerator
        .split('+')
        .map(str::trim)
        .filter(|token| !token.is_empty())
        .collect();
    if tokens.len() < 2 {
        return Err("Shortcut must include at least one modifier and one key".to_owned());
    }
    let command_or_control = command_or_control_modifier(platform);
    let mut modifiers: Vec<&'static str> = Vec::new();
    let mut keys: Vec<&str> = Vec::new();
    for token in tokens {
        let normalized = token.to_lowercase();
        if COMMAND_OR_CONTROL.contains(&normalized.as_str()) {
            push_unique_modifier(&mut modifiers, command_or_control);
        } else if let Some((_, modifier)) = MODIFIER_ALIASES
            .iter()
            .find(|(alias, _)| *alias == normalized.as_str())
        {
            push_unique_modifier(&mut modifiers, modifier);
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
    let key_names: Vec<String> = keys
        .iter()
        .map(|token| normalize_key_name(token))
        .collect::<Result<Vec<String>, String>>()?;
    if key_names.len() == 2 && key_names[0] != key_names[1] {
        return Err("Chord shortcut must repeat the same key twice (e.g. C+C)".to_owned());
    }
    let canonical_modifiers: Vec<String> = CANONICAL_ORDER
        .into_iter()
        .filter(|candidate| modifiers.contains(candidate))
        .map(str::to_owned)
        .collect();
    Ok(ParsedShortcut {
        modifier: canonical_modifiers.first().cloned().unwrap_or_default(),
        modifiers: canonical_modifiers,
        key: key_names.first().cloned().unwrap_or_default(),
        chord: if key_names.len() == 2 {
            "double"
        } else {
            "single"
        }
        .to_owned(),
    })
}

#[must_use]
pub fn validate_quick_translate_shortcut(accelerator: &str, platform: &str) -> Vec<String> {
    match parse_quick_translate_shortcut(accelerator, platform) {
        Ok(_) => Vec::new(),
        Err(message) => vec![message],
    }
}

fn command_or_control_modifier(platform: &str) -> &'static str {
    if platform == "darwin" { "meta" } else { "ctrl" }
}

fn push_unique_modifier(modifiers: &mut Vec<&'static str>, modifier: &'static str) {
    if !modifiers.contains(&modifier) {
        modifiers.push(modifier);
    }
}

fn normalize_key_name(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    let Some(first) = trimmed.chars().next() else {
        return Err("Shortcut key segment is empty".to_owned());
    };
    if let Some(digits) = f_key_digits(trimmed) {
        return Ok(format!("F{digits}"));
    }
    let head: String = first.to_uppercase().collect();
    let tail: String = trimmed
        .chars()
        .skip(1)
        .flat_map(char::to_lowercase)
        .collect();
    Ok(format!("{head}{tail}"))
}

fn f_key_digits(name: &str) -> Option<&str> {
    let digits = name.strip_prefix(['F', 'f'])?;
    let bytes = digits.as_bytes();
    if bytes.is_empty() || bytes.len() > 2 || !bytes.iter().all(u8::is_ascii_digit) {
        return None;
    }
    Some(digits)
}

#[cfg(test)]
mod tests {
    use super::normalize_key_name;

    #[test]
    fn uppercases_the_first_character_and_lowercases_the_rest() {
        assert_eq!(normalize_key_name("c").ok(), Some("C".to_owned()));
        assert_eq!(normalize_key_name("space").ok(), Some("Space".to_owned()));
        assert_eq!(normalize_key_name(" ΑΒΣ ").ok(), Some("Αβσ".to_owned()));
        assert_eq!(normalize_key_name("ß").ok(), Some("SS".to_owned()));
    }

    #[test]
    fn keeps_function_key_names() {
        assert_eq!(normalize_key_name("f5").ok(), Some("F5".to_owned()));
        assert_eq!(normalize_key_name("F12").ok(), Some("F12".to_owned()));
        assert_eq!(normalize_key_name("F123").ok(), Some("F123".to_owned()));
        assert_eq!(normalize_key_name("f").ok(), Some("F".to_owned()));
    }

    #[test]
    fn uppercases_astral_first_characters() {
        assert_eq!(normalize_key_name("𐐨").ok(), Some("𐐀".to_owned()));
    }

    #[test]
    fn rejects_empty_key_segments() {
        assert_eq!(
            normalize_key_name("   "),
            Err("Shortcut key segment is empty".to_owned())
        );
    }
}
