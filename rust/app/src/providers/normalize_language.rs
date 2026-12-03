use crate::error::{CoreError, ErrorCategory};
use crate::http::app_message_error;
use crate::types::languages::Language;

pub(crate) struct NormalizeLanguageInput {
    pub(crate) provider: &'static str,
    pub(crate) provider_code: String,
    pub(crate) name: String,
    pub(crate) code: Option<String>,
    pub(crate) supports_source: bool,
    pub(crate) supports_target: bool,
}

pub(crate) fn normalize_language(input: NormalizeLanguageInput) -> Result<Language, CoreError> {
    let name = input.name;
    let code = input.code;
    let provider = input.provider;
    let trimmed_provider_code = require_non_empty_provider_code(provider, &input.provider_code)?;
    let trimmed_name = name.trim().to_owned();
    if trimmed_name.is_empty() {
        return Err(language_without_a_name(provider));
    }
    let resolved_code = code
        .as_deref()
        .unwrap_or(&trimmed_provider_code)
        .trim()
        .to_owned();
    Ok(Language {
        code: resolved_code,
        name: trimmed_name,
        provider_code: trimmed_provider_code,
        supports_source: input.supports_source,
        supports_target: input.supports_target,
    })
}

pub(crate) fn require_non_empty_provider_code(
    provider: &str,
    provider_code: &str,
) -> Result<String, CoreError> {
    let trimmed = provider_code.trim().to_owned();
    if trimmed.is_empty() {
        return Err(language_without_a_code(provider));
    }
    Ok(trimmed)
}

fn language_without_a_code(provider: &str) -> CoreError {
    app_message_error(
        ErrorCategory::InvalidProviderResponse,
        &format!("{provider}: language without a code"),
    )
}

fn language_without_a_name(provider: &str) -> CoreError {
    app_message_error(
        ErrorCategory::InvalidProviderResponse,
        &format!("{provider}: language without a name"),
    )
}

#[cfg(test)]
mod tests {
    use super::{NormalizeLanguageInput, normalize_language};
    use crate::error::ErrorCategory;

    fn input(provider_code: &str, name: &str) -> NormalizeLanguageInput {
        NormalizeLanguageInput {
            provider: "testprovider",
            provider_code: provider_code.to_owned(),
            name: name.to_owned(),
            code: None,
            supports_source: true,
            supports_target: true,
        }
    }

    #[test]
    fn code_defaults_to_the_trimmed_provider_code() {
        let language = normalize_language(input("  zh-TW  ", "  Chinese  ")).unwrap();
        assert_eq!(language.code, "zh-TW");
        assert_eq!(language.provider_code, "zh-TW");
        assert_eq!(language.name, "Chinese");
        assert!(language.supports_source);
        assert!(language.supports_target);
    }

    #[test]
    fn explicit_code_is_trimmed_separately() {
        let mut base = input("es", "Spanish");
        base.code = Some("  spa  ".to_owned());
        let language = normalize_language(base).unwrap();
        assert_eq!(language.code, "spa");
        assert_eq!(language.provider_code, "es");
    }

    #[test]
    fn unicode_spaces_are_trimmed_and_the_byte_order_mark_is_content() {
        let nbsp = char::from_u32(0x00A0).unwrap_or_default();
        let line_separator = char::from_u32(0x2028).unwrap_or_default();
        let paragraph_separator = char::from_u32(0x2029).unwrap_or_default();
        let byte_order_mark = char::from_u32(0xFEFF).unwrap_or_default();
        let provider_code = format!("{nbsp}de{nbsp}");
        let name = format!("{line_separator}German{paragraph_separator}");
        let language = normalize_language(input(&provider_code, &name)).unwrap();
        assert_eq!(language.code, "de");
        assert_eq!(language.name, "German");
        let kept = normalize_language(input("en", &format!("{byte_order_mark}German"))).unwrap();
        assert_eq!(kept.name, format!("{byte_order_mark}German"));
    }

    #[test]
    fn empty_provider_code_is_an_invalid_provider_response() {
        let error = normalize_language(input("   ", "English")).unwrap_err();
        assert_eq!(error.category_id(), "invalid_provider_response");
        assert_eq!(error.category(), ErrorCategory::InvalidProviderResponse);
        assert_eq!(error.error_name(), "AppError");
        assert_eq!(
            error.parts().message,
            "testprovider: language without a code"
        );
        assert_eq!(error.parts().app_text, error.parts().message);
        assert_eq!(error.parts().detail, None);
    }

    #[test]
    fn empty_name_is_an_invalid_provider_response() {
        let error = normalize_language(input("en", "  \t")).unwrap_err();
        assert_eq!(error.error_name(), "AppError");
        assert_eq!(
            error.parts().message,
            "testprovider: language without a name"
        );
        assert_eq!(error.category(), ErrorCategory::InvalidProviderResponse);
    }

    #[test]
    fn newline_and_carriage_return_are_trimmed() {
        let language = normalize_language(input("\n zh \r", "\r Chinese \n")).unwrap();
        assert_eq!(language.code, "zh");
        assert_eq!(language.provider_code, "zh");
        assert_eq!(language.name, "Chinese");
        let mut blank_code = input("en", "English");
        blank_code.code = Some("\n\r".to_owned());
        assert_eq!(normalize_language(blank_code).unwrap().code, "");
    }

    #[test]
    fn newline_only_fields_are_invalid_provider_responses() {
        let provider_code = normalize_language(input("\r\n", "English")).unwrap_err();
        assert_eq!(provider_code.error_name(), "AppError");
        assert_eq!(
            provider_code.parts().message,
            "testprovider: language without a code"
        );
        let name = normalize_language(input("en", "\n")).unwrap_err();
        assert_eq!(name.error_name(), "AppError");
        assert_eq!(
            name.parts().message,
            "testprovider: language without a name"
        );
    }
}
