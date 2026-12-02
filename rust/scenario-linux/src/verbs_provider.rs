use crate::exec::Session;
use crate::gating::{GOOGLE_DISPLAY_NAME, PROVIDER_COMBO_NAME};
use crate::scenario::StepTarget;

pub const LIBRETRANSLATE_DISPLAY_NAME: &str = "LibreTranslate";
pub const DISMISS_ERROR_BUTTON: &str = "Dismiss error";

#[must_use]
pub fn provider_display_name(id: &str) -> Option<&'static str> {
    match id {
        "libretranslate" => Some(LIBRETRANSLATE_DISPLAY_NAME),
        "google" => Some(GOOGLE_DISPLAY_NAME),
        _ => None,
    }
}

impl Session {
    pub async fn switch_provider(&self, id: &str) -> Result<(), String> {
        let display = provider_display_name(id)
            .ok_or_else(|| format!("switch-provider: unknown provider id {id:?}"))?;
        let target = StepTarget {
            role: "combobox".to_owned(),
            name: PROVIDER_COMBO_NAME.to_owned(),
        };
        match self.select_option(&target, display).await {
            Ok(()) => match self.error_banner_note().await {
                Some(note) => Err(format!("switch-provider {id} failed: {note}")),
                None => Ok(()),
            },
            Err(error) => Err(match self.error_banner_note().await {
                Some(note) => format!("switch-provider {id} failed: {note} ({error})"),
                None => format!("switch-provider {id} failed: {error}"),
            }),
        }
    }

    async fn error_banner_note(&self) -> Option<String> {
        let dismiss = StepTarget {
            role: "button".to_owned(),
            name: DISMISS_ERROR_BUTTON.to_owned(),
        };
        let node = self.locate_target_visible(&dismiss).await?;
        let name = node.name().await.unwrap_or_default();
        let window_text_length = match self.window().await {
            Some(window) => self.tree.displayed_text(&window).await.chars().count(),
            None => 0_usize,
        };
        Some(format!(
            "the app shows a dismissable error banner (named {name:?}); main window visible text length {window_text_length}"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::{GOOGLE_DISPLAY_NAME, LIBRETRANSLATE_DISPLAY_NAME, provider_display_name};

    #[test]
    fn known_ids_map_to_the_descriptors_display_names() {
        assert_eq!(
            provider_display_name("libretranslate"),
            Some(LIBRETRANSLATE_DISPLAY_NAME)
        );
        assert_eq!(provider_display_name("google"), Some(GOOGLE_DISPLAY_NAME));
    }

    #[test]
    fn unknown_ids_are_rejected_before_any_ui_action() {
        assert_eq!(provider_display_name("deepl"), None);
        assert_eq!(provider_display_name(""), None);
        assert_eq!(provider_display_name("LibreTranslate"), None);
    }
}
