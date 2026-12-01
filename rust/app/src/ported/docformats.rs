//! The Rust port of `shared/documents/`.

#![forbid(unsafe_code)]

use serde_json::Value;

const MAX_DOCUMENT_FORMATS: usize = 64;

/// Port of `normalizeDocumentExtension` (`shared/documents/formats.ts:13`).
/// # Errors
/// Never returns `Err`; the `Result` mirrors the JS binding's outcome channel.
pub fn normalize_document_extension(value: &str) -> Result<Option<String>, String> {
    Ok(normalized_document_extension(value))
}

/// Port of `normalizeDocumentFormats` (`shared/documents/formats.ts:25`).
/// # Errors
/// Returns a `TypeError` message when `values` is neither an array nor a string.
pub fn normalize_document_formats(values: &Value) -> Result<Vec<String>, String> {
    let Some(candidates) = iterable_values(values) else {
        return Err("TypeError: values is not iterable".to_owned());
    };
    let mut formats: Vec<String> = Vec::new();
    for candidate in candidates {
        if formats.len() >= MAX_DOCUMENT_FORMATS {
            break;
        }
        add_document_extension(&candidate, &mut formats);
    }
    Ok(formats)
}

fn iterable_values(values: &Value) -> Option<Vec<Value>> {
    match values {
        Value::Array(items) => Some(items.clone()),
        Value::String(text) => Some(text.chars().map(String::from).map(Value::String).collect()),
        _ => None,
    }
}

fn add_document_extension(candidate: &Value, formats: &mut Vec<String>) {
    if let Value::String(text) = candidate
        && let Some(extension) = normalized_document_extension(text)
        && !formats.contains(&extension)
    {
        formats.push(extension);
    }
}

fn normalized_document_extension(value: &str) -> Option<String> {
    let lowered = js_trim(value).to_lowercase();
    let dotted = format!(".{}", lowered.strip_prefix('.').unwrap_or(&lowered));
    is_document_extension(&dotted).then_some(dotted)
}

fn is_document_extension(dotted: &str) -> bool {
    let Some(body) = dotted.strip_prefix('.') else {
        return false;
    };
    (1..=16).contains(&body.len())
        && body
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
}

fn js_trim(value: &str) -> &str {
    value.trim_matches(is_js_whitespace)
}

fn is_js_whitespace(character: char) -> bool {
    matches!(
        u32::from(character),
        0x9..=0xD | 0x20 | 0xA0 | 0x1680 | 0x2000..=0x200A | 0x2028..=0x2029 | 0x202F | 0x205F | 0x3000
            | 0xFEFF
    )
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{normalize_document_extension as ext, normalize_document_formats as formats};

    fn want(value: &str) -> Option<String> {
        ext(value).ok().flatten()
    }

    fn collect(values: &Value) -> Vec<String> {
        formats(values).unwrap_or_default()
    }

    #[test]
    fn extension_matches_the_original_forms() {
        for (value, expected) in [
            (".PDF", Some(".pdf")),
            ("docx", Some(".docx")),
            ("  .txt ", Some(".txt")),
            ("\t\r\n.pdf\n", Some(".pdf")),
            ("\u{a0}.pdf", Some(".pdf")),
            ("\u{feff}.pdf", Some(".pdf")),
            ("\u{3000}.PDF ", Some(".pdf")),
            ("\u{2028}.TXT\u{2029}", Some(".txt")),
            ("\u{212a}", Some(".k")),
            (".abcdefghijklmnop", Some(".abcdefghijklmnop")),
            (".123", Some(".123")),
            ("", None),
            (".", None),
            ("..", None),
            (".tar.gz", None),
            ("a/b", None),
            (".p d f", None),
            ("file.", None),
            ("report.pdf", None),
            (".abcdefghijklmnopq", None),
            ("\u{85}.pdf", None),
            ("\u{200b}.pdf", None),
            ("\u{130}", None),
            ("\u{1e9e}", None),
            ("\u{fb00}", None),
            ("文档", None),
            (".😀", None),
            (".\u{0}", None),
        ] {
            assert_eq!(want(value).as_deref(), expected, "handles {value:?}");
        }
    }

    #[test]
    fn formats_normalizes_dedupes_and_caps() {
        assert_eq!(
            collect(&json!([".txt", "TXT", 42, null, ".docx"])),
            [".txt", ".docx"]
        );
        assert_eq!(collect(&json!(["\u{212a}", "K", ".😀"])), [".k"]);
        assert_eq!(collect(&json!(".ab")), [".a", ".b"]);
        assert_eq!(collect(&json!("😀a")), [".a"]);
        let many: Vec<Value> = (0..65).map(|index| json!(format!(".f{index}"))).collect();
        let capped = collect(&Value::Array(many));
        assert_eq!(capped.len(), 64);
        assert_eq!(capped.first().map(String::as_str), Some(".f0"));
    }

    #[test]
    fn formats_refuses_non_iterables() {
        for value in [json!({}), json!(true), json!(0), json!(null)] {
            assert_eq!(
                formats(&value),
                Err("TypeError: values is not iterable".to_owned())
            );
        }
    }
}
