mod documents;
mod history;

use opentranslate_core::error::{CoreError, ErrorParts};
use opentranslate_core::settings::{SettingsWriteBlock, SettingsWriteReason, block_texts};
use opentranslate_core::types::providers::{
    LanguageListRequest, ProviderDescriptorDto, ProviderSettingsField, ProviderSwitchRequest,
};
use opentranslate_core::types::secrets::{SecretsSetRequest, SecretsTestRequest};
use opentranslate_core::types::settings::{AppSettings, SettingsPatch, SettingsSnapshot};
use opentranslate_core::types::translation::{
    LanguageDetectionResult, SourceLanguageSelection, TranslationInput, TranslationOutput,
};
use serde_json::{Map, Value};

use crate::records::{
    FfiActiveProviderSelection, FfiAdvancedSettings, FfiAppSettings, FfiLanguageDetectionResult,
    FfiLanguageListRequest, FfiProviderDescriptorDto, FfiProviderFieldDependency,
    FfiProviderSettingsField, FfiProviderSwitchRequest, FfiSecretsSetRequest,
    FfiSecretsTestRequest, FfiSettingsPatch, FfiSettingsSnapshot, FfiSettingsWriteBlock,
    FfiSettingsWriteReason, FfiShortcutsSettings, FfiTranslationInput, FfiTranslationOutput,
};

fn map_json(map: &Map<String, Value>) -> String {
    Value::Object(map.clone()).to_string()
}

fn value_json(value: &Value) -> String {
    value.to_string()
}

impl From<SettingsSnapshot> for FfiSettingsSnapshot {
    fn from(snapshot: SettingsSnapshot) -> Self {
        Self {
            app: snapshot.app.into(),
            providers: map_json(&snapshot.providers),
        }
    }
}

impl From<AppSettings> for FfiAppSettings {
    fn from(app: AppSettings) -> Self {
        Self {
            launch_at_startup: app.launch_at_startup,
            theme: app.theme,
            default_target_language: app.default_target_language,
            debounce_ms: f64::from(app.debounce_ms),
            history_enabled: app.history_enabled,
            history_retention_mode: app.history_retention_mode,
            show_tray: app.show_tray,
            close_behavior: app.close_behavior,
            shortcuts: FfiShortcutsSettings {
                quick_translate: app.shortcuts.quick_translate,
                open_main: app.shortcuts.open_main,
                quick_translate_enabled: app.shortcuts.quick_translate_enabled,
                unknown: map_json(&app.shortcuts.unknown),
            },
            advanced: FfiAdvancedSettings {
                request_timeout_ms: f64::from(app.advanced.request_timeout_ms),
                unknown: map_json(&app.advanced.unknown),
            },
            active_provider: FfiActiveProviderSelection {
                provider_id: app.active_provider.provider_id,
                source_selection: app.active_provider.source_selection,
                target_language: app.active_provider.target_language,
                unknown: map_json(&app.active_provider.unknown),
            },
            target_history: app.target_history,
            unknown: map_json(&app.unknown),
        }
    }
}

impl FfiSettingsPatch {
    pub(crate) fn into_core_patch(self) -> Result<SettingsPatch, CoreError> {
        Ok(SettingsPatch {
            app: parse_json_field("app", self.app)?,
            providers: parse_json_field("providers", self.providers)?,
        })
    }
}

fn parse_json_field(label: &str, text: Option<String>) -> Result<Option<Value>, CoreError> {
    let Some(text) = text else {
        return Ok(None);
    };
    match serde_json::from_str::<Value>(&text) {
        Ok(value) => Ok(Some(value)),
        Err(error) => {
            let app_text = format!("Invalid settings patch JSON at {label}: ");
            let detail = error.to_string();
            let message = format!("{app_text}{detail}");
            Err(CoreError::Unknown(ErrorParts::with_detail(
                "Error", &message, &app_text, &detail,
            )))
        }
    }
}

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
                    equals: value_json(&dependency.equals),
                }),
            validate: field.validate,
        }
    }
}

impl From<FfiProviderSwitchRequest> for ProviderSwitchRequest {
    fn from(request: FfiProviderSwitchRequest) -> Self {
        Self {
            provider_id: Some(Value::String(request.provider_id)),
        }
    }
}

impl From<FfiLanguageListRequest> for LanguageListRequest {
    fn from(request: FfiLanguageListRequest) -> Self {
        Self {
            provider_id: Some(Value::String(request.provider_id)),
        }
    }
}

impl From<TranslationOutput> for FfiTranslationOutput {
    fn from(output: TranslationOutput) -> Self {
        Self {
            translated_text: output.translated_text,
            detected_source_language: output.detected_source_language,
            provider: output.provider,
            raw_metadata: output.raw_metadata.as_ref().map(value_json),
        }
    }
}

impl From<FfiTranslationInput> for TranslationInput {
    fn from(input: FfiTranslationInput) -> Self {
        Self {
            text: Some(Value::String(input.text)),
            source: Some(source_selection_value(&input.source)),
            target_language: Some(Value::String(input.target_language)),
            format: input.format.map(Value::String),
            timeout_ms: input.timeout_ms.map(Value::from),
        }
    }
}

fn source_selection_value(source: &SourceLanguageSelection) -> Value {
    match source {
        SourceLanguageSelection::Auto => serde_json::json!({ "mode": "auto" }),
        SourceLanguageSelection::Explicit { code } => {
            serde_json::json!({ "mode": "explicit", "code": code })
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
