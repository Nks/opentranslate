mod documents;
mod history;

use opentranslate_core::settings::{SettingsWriteBlock, SettingsWriteReason, block_texts};
use opentranslate_core::types::providers::{ProviderDescriptorDto, ProviderSettingsField};
use opentranslate_core::types::secrets::{SecretsSetRequest, SecretsTestRequest};
use opentranslate_core::types::translation::{
    LanguageDetectionResult, TranslationInput, TranslationOutput,
};

use crate::records::{
    FfiLanguageDetectionResult, FfiProviderDescriptorDto, FfiProviderFieldDependency,
    FfiProviderSettingsField, FfiSecretsSetRequest, FfiSecretsTestRequest, FfiSettingsWriteBlock,
    FfiSettingsWriteReason, FfiTranslationInput, FfiTranslationOutput,
};

impl From<ProviderDescriptorDto> for FfiProviderDescriptorDto {
    fn from(dto: ProviderDescriptorDto) -> Self {
        Self {
            id: dto.id,
            display_name: dto.display_name,
            description: dto.description,
            settings_fields: dto.settings_fields.into_iter().map(Into::into).collect(),
            secret_fields: dto.secret_fields,
        }
    }
}

impl From<ProviderSettingsField> for FfiProviderSettingsField {
    fn from(field: ProviderSettingsField) -> Self {
        Self {
            key: field.key,
            label: field.label,
            description: field.description,
            placeholder: field.placeholder,
            r#type: field.r#type,
            enum_options: field.enum_options,
            required: field.required,
            group: field.group,
            depends_on: field
                .depends_on
                .map(|dependency| FfiProviderFieldDependency {
                    key: dependency.key,
                    equals: dependency.equals,
                }),
            validate: field.validate,
        }
    }
}

impl From<TranslationOutput> for FfiTranslationOutput {
    fn from(output: TranslationOutput) -> Self {
        Self {
            translated_text: output.translated_text,
            detected_source_language: output.detected_source_language,
            provider: output.provider,
        }
    }
}

impl From<FfiTranslationInput> for TranslationInput {
    fn from(input: FfiTranslationInput) -> Self {
        Self {
            text: input.text,
            source: input.source,
            target_language: input.target_language,
            format: input.format,
        }
    }
}

impl From<LanguageDetectionResult> for FfiLanguageDetectionResult {
    fn from(result: LanguageDetectionResult) -> Self {
        Self {
            detected_language: result.detected_language,
            confidence: result.confidence,
        }
    }
}

impl From<FfiSecretsSetRequest> for SecretsSetRequest {
    fn from(request: FfiSecretsSetRequest) -> Self {
        Self {
            provider_id: request.provider_id,
            secret: request.secret,
        }
    }
}

impl From<FfiSecretsTestRequest> for SecretsTestRequest {
    fn from(request: FfiSecretsTestRequest) -> Self {
        Self {
            provider_id: request.provider_id,
        }
    }
}

impl From<SettingsWriteBlock> for FfiSettingsWriteBlock {
    fn from(block: SettingsWriteBlock) -> Self {
        let (app_text, message) = block_texts(&block);
        Self {
            reason: match block.reason {
                SettingsWriteReason::Unreadable => FfiSettingsWriteReason::Unreadable,
                SettingsWriteReason::NewerVersion => FfiSettingsWriteReason::NewerVersion,
            },
            path: block.path,
            detail: block.detail,
            app_text: app_text.to_owned(),
            message,
        }
    }
}
