use crate::settings::accelerator::{SettingsPlatform, validate_quick_translate_shortcut};
use crate::settings::fields::{FieldError, set_clearable};
use crate::types::settings::{
    ActiveProviderPatch, ActiveProviderSelection, AdvancedPatch, AdvancedSettings, ShortcutsPatch,
    ShortcutsSettings,
};
use crate::types::translation::SourceLanguageSelection;

const QUICK_TRANSLATE_MESSAGE: &str = "Invalid quick-translate shortcut accelerator";
const OPEN_MAIN_TAIL: &str = "must be a non-empty string";
const TIMEOUT_TAIL: &str = "must be a whole number of milliseconds greater than 0";
const SOURCE_CODE_TAIL: &str = "explicit mode needs a non-empty code";

pub(crate) fn merge_shortcuts(
    patch: &ShortcutsPatch,
    shortcuts: &mut ShortcutsSettings,
    platform: SettingsPlatform,
) -> Result<(), FieldError> {
    if let Some(accelerator) = &patch.quick_translate {
        if accelerator.is_empty()
            || !validate_quick_translate_shortcut(accelerator, platform).is_empty()
        {
            return Err(FieldError::new(
                "shortcuts.quickTranslate".to_owned(),
                QUICK_TRANSLATE_MESSAGE,
            ));
        }
        shortcuts.quick_translate.clone_from(accelerator);
    }
    if let Some(open_main) = &patch.open_main {
        if open_main.is_empty() {
            return Err(FieldError::new(
                "shortcuts.openMain".to_owned(),
                OPEN_MAIN_TAIL,
            ));
        }
        shortcuts.open_main.clone_from(open_main);
    }
    if let Some(enabled) = patch.quick_translate_enabled {
        shortcuts.quick_translate_enabled = enabled;
    }
    Ok(())
}

pub(crate) fn merge_advanced(
    patch: &AdvancedPatch,
    advanced: &mut AdvancedSettings,
) -> Result<(), FieldError> {
    if let Some(timeout) = patch.request_timeout_ms {
        if timeout == 0 {
            return Err(FieldError::new(
                "advanced.requestTimeoutMs".to_owned(),
                TIMEOUT_TAIL,
            ));
        }
        advanced.request_timeout_ms = timeout;
    }
    Ok(())
}

pub(crate) fn merge_active_provider(
    patch: &ActiveProviderPatch,
    active: &mut ActiveProviderSelection,
) -> Result<(), FieldError> {
    set_clearable(
        &mut active.provider_id,
        &patch.provider_id,
        "activeProvider.providerId".to_owned(),
    )?;
    if let Some(selection) = &patch.source_selection {
        if let SourceLanguageSelection::Explicit { code } = selection
            && code.is_empty()
        {
            return Err(FieldError::new(
                "activeProvider.sourceSelection".to_owned(),
                SOURCE_CODE_TAIL,
            ));
        }
        active.source_selection = selection.clone();
    }
    set_clearable(
        &mut active.target_language,
        &patch.target_language,
        "activeProvider.targetLanguage".to_owned(),
    )
}
