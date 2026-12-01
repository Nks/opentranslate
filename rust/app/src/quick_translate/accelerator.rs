use crate::ported::js::js_trim;
use crate::ported::utf16;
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

/// Port of `parseQuickTranslateShortcut` (`shared/shortcuts/quick-translate.ts:109`).
///
/// # Errors
///
/// Returns the verbatim TypeScript rejection message when `accelerator` is not
/// a grammatical quick-translate accelerator on `platform`.
pub fn parse_quick_translate_shortcut(
    accelerator: &str,
    platform: &str,
) -> Result<ParsedShortcut, String> {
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

/// Port of `validateQuickTranslateShortcut` (`shared/shortcuts/quick-translate.ts:176`).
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
    let trimmed = js_trim(raw);
    let units = utf16::units(trimmed);
    if units.is_empty() {
        return Err("Shortcut key segment is empty".to_owned());
    }
    if units.len() == 1 {
        return Ok(upper_single_unit(units[0]));
    }
    if let Some(digits) = f_key_digits(trimmed) {
        return Ok(format!("F{digits}"));
    }
    Ok(title_case_units(&units))
}

fn f_key_digits(name: &str) -> Option<&str> {
    let digits = name.strip_prefix(['F', 'f'])?;
    let bytes = digits.as_bytes();
    if bytes.is_empty() || bytes.len() > 2 || !bytes.iter().all(u8::is_ascii_digit) {
        return None;
    }
    Some(digits)
}

fn upper_single_unit(unit: u16) -> String {
    char::from_u32(u32::from(unit)).map_or_else(
        || String::from_utf16_lossy(&[unit]),
        |character| character.to_uppercase().collect(),
    )
}

fn title_case_units(units: &[u16]) -> String {
    let head_len = paired_head_len(units);
    let (head, rest) = units.split_at(head_len);
    let mut titled: Vec<u16> = Vec::new();
    if head_len == 1 {
        match char::from_u32(u32::from(units[0])) {
            Some(character) => titled.extend(character.to_uppercase().flat_map(encode_uppercase)),
            None => titled.push(units[0]),
        }
    } else {
        titled.extend_from_slice(head);
    }
    titled.extend(lower_code_units(rest));
    String::from_utf16_lossy(&titled)
}

fn paired_head_len(units: &[u16]) -> usize {
    if units.len() > 1 && is_high_surrogate(units[0]) && is_low_surrogate(units[1]) {
        2
    } else {
        1
    }
}

fn is_high_surrogate(unit: u16) -> bool {
    matches!(unit, 0xD800..=0xDBFF)
}

fn is_low_surrogate(unit: u16) -> bool {
    matches!(unit, 0xDC00..=0xDFFF)
}

fn encode_uppercase(character: char) -> Vec<u16> {
    utf16::units(&character.to_uppercase().collect::<String>())
}

fn lower_code_units(units: &[u16]) -> Vec<u16> {
    let mut lowered: Vec<u16> = Vec::new();
    let mut index: usize = 0;
    while index < units.len() {
        let end = well_formed_run_end(units, index);
        if end == index {
            lowered.push(units[index]);
            index += 1;
            continue;
        }
        let text = String::from_utf16_lossy(&units[index..end]);
        lowered.extend(utf16::units(&text.to_lowercase()));
        index = end;
    }
    lowered
}

fn well_formed_run_end(units: &[u16], start: usize) -> usize {
    let mut cursor = start;
    while cursor < units.len() {
        let unit = units[cursor];
        if is_low_surrogate(unit) {
            return cursor;
        }
        if is_high_surrogate(unit) {
            if cursor + 1 < units.len() && is_low_surrogate(units[cursor + 1]) {
                cursor += 2;
            } else {
                return cursor;
            }
        } else {
            cursor += 1;
        }
    }
    cursor
}

#[cfg(test)]
mod tests {
    use super::{lower_code_units, normalize_key_name};
    use crate::ported::utf16;

    #[test]
    fn title_path_applies_final_sigma_like_typescript() {
        assert_eq!(normalize_key_name("ΑΒΣ").ok(), Some("Αβς".to_owned()));
        assert_eq!(normalize_key_name("ΣΣ").ok(), Some("Σσ".to_owned()));
        assert_eq!(normalize_key_name("ΑΣΒ").ok(), Some("Ασβ".to_owned()));
        assert_eq!(normalize_key_name("ß").ok(), Some("SS".to_owned()));
    }

    #[test]
    fn keeps_lone_surrogates_between_lowercase_runs() {
        let mut units = utf16::units("ΒΣ");
        units.push(0xD800);
        units.extend(utf16::units("ΔΣ"));
        let mut expected = utf16::units("βς");
        expected.push(0xD800);
        expected.extend(utf16::units("δς"));
        assert_eq!(lower_code_units(&units), expected);
    }
}
