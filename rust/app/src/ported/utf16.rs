//! JS string indexing in Rust.
//!
//! JS strings are indexed in UTF-16 code units; Rust `str` in UTF-8 bytes. A port that returns
//! or consumes offsets must use these helpers, or non-ASCII text gets wrong results silently.

#![forbid(unsafe_code)]

/// The UTF-16 code units of `text`, as JS sees the string.
#[must_use]
pub fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

/// The string `units[start..end]` decodes to. Unlike JS `slice`, a cut surrogate pair becomes
/// U+FFFD: to hand a substring back to JS exactly, keep `slice_units` and return it through
/// `js::utf16_string` (a `serde_json::Value`), which carries a lone surrogate as JS has it.
#[must_use]
pub fn slice(units: &[u16], start: usize, end: usize) -> String {
    String::from_utf16_lossy(slice_units(units, start, end))
}

/// JS `slice` on code units, exactly: `units[start..end]`, clamped to the string, a lone
/// surrogate kept.
#[must_use]
pub fn slice_units(units: &[u16], start: usize, end: usize) -> &[u16] {
    let end = end.min(units.len());
    let start = start.min(end);
    &units[start..end]
}

/// JS `haystack.indexOf(needle, from)`, in UTF-16 code units.
#[must_use]
pub fn index_of(haystack: &[u16], needle: &[u16], from: usize) -> Option<usize> {
    let from = from.min(haystack.len());
    if needle.is_empty() {
        return Some(from);
    }
    haystack[from..]
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|found| found + from)
}

/// JS `haystack.lastIndexOf(needle)`, in UTF-16 code units.
#[must_use]
pub fn last_index_of(haystack: &[u16], needle: &[u16]) -> Option<usize> {
    if needle.is_empty() {
        return Some(haystack.len());
    }
    haystack
        .windows(needle.len())
        .rposition(|window| window == needle)
}

/// UTF-8 byte offset of a UTF-16 offset in `text`, for slicing a Rust `str`.
#[must_use]
pub fn byte_offset(text: &str, utf16_offset: usize) -> usize {
    let mut seen = 0;
    for (byte_position, character) in text.char_indices() {
        if seen >= utf16_offset {
            return byte_position;
        }
        seen += character.len_utf16();
    }
    text.len()
}

/// UTF-16 offset of a UTF-8 byte offset in `text`, for returning ranges to JS.
#[must_use]
pub fn utf16_offset(text: &str, byte_offset: usize) -> usize {
    text[..byte_offset.min(text.len())].encode_utf16().count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_js_indexing() {
        let code_units = units("a👍b");
        assert_eq!(code_units.len(), 4);
        assert_eq!(index_of(&code_units, &units("b"), 0), Some(3));
        assert_eq!(last_index_of(&code_units, &units("a")), Some(0));
        assert_eq!(slice(&code_units, 3, 4), "b");
        assert_eq!(slice_units(&units("😀"), 0, 1), &[0xD83D]);
        assert_eq!(slice(&units("😀"), 0, 1), "\u{FFFD}");
        assert_eq!(byte_offset("a👍b", 3), 5);
        assert_eq!(utf16_offset("a👍b", 5), 3);
    }
}
