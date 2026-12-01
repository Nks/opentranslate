//! The Rust port of `shared/errors/`.

#![forbid(unsafe_code)]

use super::utf16;

const IPC_WRAPPER_HEAD: &str = "Error invoking remote method ";
const ERROR_LABEL: &str = "Error:";
const MAX_PROVIDER_DETAIL_UNITS: usize = 200;
/// Port of `stripIpcWrapper` (`shared/errors/format.ts:57`).
/// # Errors
/// Never returns `Err`; the `Result` mirrors the JS binding's outcome channel.
pub fn strip_ipc_wrapper(message: &str) -> Result<String, String> {
    Ok(strip_wrapper(message))
}
/// Port of `extractProviderHint` (`shared/errors/format.ts:65`).
/// # Errors
/// Never returns `Err`; the `Result` mirrors the JS binding's outcome channel.
pub fn extract_provider_hint(message: &str) -> Result<Option<String>, String> {
    Ok(find_hint(message))
}
/// Port of `truncateProviderDetail` (`shared/errors/http-mapper.ts:11`).
/// # Errors
/// Never returns `Err`; the `Result` mirrors the JS binding's outcome channel.
pub fn truncate_provider_detail(detail: &str) -> Result<String, String> {
    Ok(truncate_units(detail))
}

fn strip_wrapper(message: &str) -> String {
    let chars: Vec<char> = message.chars().collect();
    let start = channel_prefix_end(&chars).unwrap_or(0);
    match wrapper_end(&chars, start) {
        Some(end) => chars[end..].iter().collect(),
        None => message.to_string(),
    }
}

fn channel_prefix_end(chars: &[char]) -> Option<usize> {
    if chars.first() != Some(&'[') {
        return None;
    }
    let mut pos = 1;
    if channel_run(chars, &mut pos) == 0 {
        return None;
    }
    if chars.get(pos) != Some(&':') {
        return None;
    }
    pos += 1;
    if channel_run(chars, &mut pos) == 0 {
        return None;
    }
    if chars.get(pos) != Some(&']') {
        return None;
    }
    pos += 1;
    let spaces = space_run(chars, pos);
    if spaces == 0 {
        return None;
    }
    Some(pos + spaces)
}

fn channel_run(chars: &[char], pos: &mut usize) -> usize {
    let start = *pos;
    while matches!(chars.get(*pos), Some(letter) if *letter == '-' || letter.is_ascii_lowercase()) {
        *pos += 1;
    }
    *pos - start
}

fn wrapper_end(chars: &[char], at: usize) -> Option<usize> {
    if !literal_at(chars, at, IPC_WRAPPER_HEAD) {
        return None;
    }
    let mut pos = at + IPC_WRAPPER_HEAD.chars().count();
    if chars.get(pos) != Some(&'"') && chars.get(pos) != Some(&'\'') {
        return None;
    }
    pos += 1;
    let run_start = pos;
    while matches!(chars.get(pos), Some(quote) if *quote != '"' && *quote != '\'') {
        pos += 1;
    }
    if pos == run_start {
        return None;
    }
    if chars.get(pos) != Some(&'"') && chars.get(pos) != Some(&'\'') {
        return None;
    }
    pos += 1;
    if chars.get(pos) != Some(&':') {
        return None;
    }
    pos += 1;
    pos += space_run(chars, pos);
    if literal_at(chars, pos, ERROR_LABEL) {
        pos += ERROR_LABEL.chars().count();
        pos += space_run(chars, pos);
    }
    Some(pos)
}

fn literal_at(chars: &[char], at: usize, literal: &str) -> bool {
    let taken = literal.chars().count();
    chars
        .get(at..)
        .is_some_and(|rest| rest.iter().copied().take(taken).eq(literal.chars()))
}

fn find_hint(message: &str) -> Option<String> {
    let chars: Vec<char> = message.chars().collect();
    (1..chars.len()).find_map(|dash| hint_after_dash(&chars, dash))
}

fn hint_after_dash(chars: &[char], dash: usize) -> Option<String> {
    if !is_js_space(chars[dash - 1]) || chars[dash] != '\u{2014}' {
        return None;
    }
    let end = chars.len();
    let run_end = dash + 1 + space_run(chars, dash + 1);
    let blocked = (dash + 1..end)
        .rev()
        .find(|index| is_line_terminator(chars[*index]));
    let lower = blocked.map_or(dash + 2, |index| index + 1).max(dash + 2);
    let upper = run_end.min(end - 1);
    let cut = (upper >= lower).then_some(upper)?;
    let captured: String = chars[cut..].iter().collect();
    Some(js_trim(&captured).to_string())
}

pub(crate) fn space_run(chars: &[char], at: usize) -> usize {
    let mut pos = at;
    while matches!(chars.get(pos), Some(space) if is_js_space(*space)) {
        pos += 1;
    }
    pos - at
}

pub(crate) fn is_js_space(character: char) -> bool {
    matches!(
        character,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

fn is_line_terminator(character: char) -> bool {
    matches!(character, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

fn js_trim(text: &str) -> &str {
    text.trim_matches(is_js_space)
}

fn truncate_units(detail: &str) -> String {
    let units = utf16::units(detail);
    if units.len() <= MAX_PROVIDER_DETAIL_UNITS {
        return detail.to_string();
    }
    let head = utf16::slice(&units, 0, MAX_PROVIDER_DETAIL_UNITS);
    format!("{head}\u{2026}")
}

#[cfg(test)]
mod tests {
    use super::{extract_provider_hint, strip_ipc_wrapper, truncate_provider_detail};

    fn strip(message: &str) -> String {
        strip_ipc_wrapper(message).unwrap_or_default()
    }

    fn hint(message: &str) -> Option<String> {
        extract_provider_hint(message).unwrap_or_default()
    }

    fn truncate(detail: &str) -> String {
        truncate_provider_detail(detail).unwrap_or_default()
    }

    #[test]
    fn strips_wrapper_with_single_quote_and_error_label() {
        assert_eq!(
            strip("Error invoking remote method 'translation:translate': Error: payload"),
            "payload"
        );
    }

    #[test]
    fn strips_wrapper_with_double_quote_and_no_error_label() {
        assert_eq!(
            strip("Error invoking remote method \"foo:bar\": payload"),
            "payload"
        );
    }

    #[test]
    fn strips_channel_prefix_before_wrapper() {
        assert_eq!(
            strip(
                "[document:translate] Error invoking remote method 'document:translate': Error: [unsupported_document_type] AppError: x \u{2014} y"
            ),
            "[unsupported_document_type] AppError: x \u{2014} y"
        );
    }

    #[test]
    fn leaves_unwrapped_message_untouched() {
        assert_eq!(strip("plain message"), "plain message");
        assert_eq!(strip("\u{feff}bom"), "\u{feff}bom");
        assert_eq!(strip(""), "");
    }

    #[test]
    fn leaves_partial_channel_prefix_untouched() {
        assert_eq!(strip("[a:b]"), "[a:b]");
        assert_eq!(
            strip("[A:B] Error invoking remote method 'x:y': e"),
            "[A:B] Error invoking remote method 'x:y': e"
        );
        assert_eq!(
            strip("Error invoking remote method ': x"),
            "Error invoking remote method ': x"
        );
    }

    #[test]
    fn hint_after_em_dash() {
        assert_eq!(
            hint("http 400 \u{2014} Visit example.com"),
            Some("Visit example.com".to_string())
        );
    }

    #[test]
    fn hint_requires_spaced_em_dash_and_rejects_other_dashes() {
        assert_eq!(hint("a\u{2014} b"), None);
        assert_eq!(hint("a \u{2014}b"), None);
        assert_eq!(hint("a \u{2014}"), None);
        assert_eq!(hint("a\u{2014}b"), None);
        assert_eq!(hint("a \u{2013} b"), None);
        assert_eq!(hint("a \u{2015} b"), None);
        assert_eq!(hint("a - b"), None);
    }

    #[test]
    fn hint_uses_js_space_and_line_terminator_rules() {
        assert_eq!(hint("a\u{a0}\u{2014}\u{a0}b"), Some("b".to_string()));
        assert_eq!(hint("a\u{feff}\u{2014} b"), Some("b".to_string()));
        assert_eq!(hint("a\u{85}\u{2014} b"), None);
        assert_eq!(hint("a\n\u{2014} x"), Some("x".to_string()));
        assert_eq!(hint("a \u{2014}\nx"), Some("x".to_string()));
        assert_eq!(hint("a \u{2014} b\nc"), None);
        assert_eq!(hint("a \u{2014} b\u{2029}c"), None);
    }

    #[test]
    fn hint_can_be_empty_after_trim() {
        assert_eq!(hint("a \u{2014}  "), Some(String::new()));
        assert_eq!(hint("a \u{2014}  b  "), Some("b".to_string()));
    }

    #[test]
    fn hint_takes_leftmost_dash_and_first_capture_survives() {
        assert_eq!(
            hint("a \u{2014} b \u{2014} c"),
            Some("b \u{2014} c".to_string())
        );
        assert_eq!(hint("a \u{2014} b\nc \u{2014} d"), Some("d".to_string()));
    }

    #[test]
    fn truncate_bounds_at_200_units_and_appends_ellipsis() {
        assert_eq!(truncate(""), "");
        assert_eq!(truncate("short detail"), "short detail");
        let exact = "a".repeat(200);
        assert_eq!(truncate(&exact), exact);
        let long = "a".repeat(201);
        assert_eq!(truncate(&long), format!("{}\u{2026}", "a".repeat(200)));
    }

    #[test]
    fn truncate_counts_utf16_units_not_chars_or_bytes() {
        let exact_units = format!("{}\u{1F600}", "a".repeat(198));
        assert_eq!(truncate(&exact_units), exact_units);
        let cut_pair = format!("{}\u{1F600}", "a".repeat(199));
        assert_eq!(
            truncate(&cut_pair),
            format!("{}\u{FFFD}\u{2026}", "a".repeat(199))
        );
    }
}
