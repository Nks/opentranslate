pub(crate) mod output_name;
pub(crate) mod output_write;
pub(crate) mod screening;

const MAX_DOCUMENT_FORMATS: usize = 64;

#[must_use]
pub(crate) fn normalize_document_extension(value: &str) -> Option<String> {
    let lowered = value.to_lowercase();
    let body = lowered.strip_prefix('.').unwrap_or(&lowered);
    is_document_extension(body).then(|| format!(".{body}"))
}

#[must_use]
pub(crate) fn normalize_document_formats<'a>(
    candidates: impl Iterator<Item = &'a str>,
) -> Vec<String> {
    let mut formats: Vec<String> = Vec::new();
    for candidate in candidates {
        if formats.len() == MAX_DOCUMENT_FORMATS {
            break;
        }
        if let Some(extension) = normalize_document_extension(candidate)
            && !formats.contains(&extension)
        {
            formats.push(extension);
        }
    }
    formats
}

fn is_document_extension(body: &str) -> bool {
    (1..=16).contains(&body.len())
        && body
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
}

#[cfg(test)]
mod formats_tests {
    use super::{MAX_DOCUMENT_FORMATS, normalize_document_extension, normalize_document_formats};

    fn collect(candidates: &[&str]) -> Vec<String> {
        normalize_document_formats(candidates.iter().copied())
    }

    fn character(code_point: u32) -> String {
        char::from_u32(code_point).unwrap_or_default().to_string()
    }

    #[test]
    fn extension_lowercases_and_adds_the_leading_dot() {
        for (value, expected) in [
            (".PDF", ".pdf"),
            ("docx", ".docx"),
            ("K", ".k"),
            (".abcdefghijklmnop", ".abcdefghijklmnop"),
            (".123", ".123"),
            ("123", ".123"),
        ] {
            assert_eq!(
                normalize_document_extension(value).as_deref(),
                Some(expected),
                "{value:?}"
            );
        }
        assert_eq!(
            normalize_document_extension(&character(0x212A)).as_deref(),
            Some(".k")
        );
    }

    #[test]
    fn extension_is_checked_as_it_stands_without_trimming() {
        for value in ["  .txt ", "\t\r\n.pdf\n", " pdf", ". txt", "pdf "] {
            assert_eq!(normalize_document_extension(value), None, "{value:?}");
        }
        assert_eq!(
            normalize_document_extension(&format!("{}{}", character(0x00A0), ".pdf")),
            None
        );
    }

    #[test]
    fn extension_refuses_bodies_that_are_not_ascii_letters_or_digits() {
        for value in [
            "",
            ".",
            "..",
            ".tar.gz",
            "a/b",
            ".p d f",
            "file.",
            "report.pdf",
            ".abcdefghijklmnopq",
            ".\0",
        ] {
            assert_eq!(normalize_document_extension(value), None, "{value:?}");
        }
        for value in [
            format!("{}{}", character(0xFEFF), ".pdf"),
            format!("{}{}", character(0x200B), ".pdf"),
            character(0x0130),
            character(0xFB01),
            format!("{}{}", character(0x6587), character(0x6863)),
            format!(".{}", character(0x1F600)),
        ] {
            assert_eq!(normalize_document_extension(&value), None, "{value:?}");
        }
    }

    #[test]
    fn formats_dedupe_after_normalization() {
        assert_eq!(collect(&[".txt", "TXT", ".docx"]), [".txt", ".docx"]);
        assert_eq!(collect(&["K", "k"]), [".k"]);
        assert_eq!(
            collect(
                [format!("{}a", character(0x1F600)), "a".to_owned()]
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<&str>>()
                    .as_slice()
            ),
            [".a"]
        );
        assert_eq!(collect(&[" .txt ", ".TXT "]), Vec::<String>::new());
        assert_eq!(collect(&[]), Vec::<String>::new());
    }

    #[test]
    fn formats_stop_at_the_cap_with_the_first_entries_kept() {
        let many: Vec<String> = (0..=MAX_DOCUMENT_FORMATS)
            .map(|index| format!(".f{index}"))
            .collect();
        let references: Vec<&str> = many.iter().map(String::as_str).collect();
        let capped = collect(&references);
        assert_eq!(capped.len(), MAX_DOCUMENT_FORMATS);
        assert_eq!(capped.first().map(String::as_str), Some(".f0"));
    }
}
