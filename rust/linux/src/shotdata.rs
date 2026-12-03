use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use opentranslate_core::Core;
use opentranslate_core::types::documents::{DocumentPickResponse, DocumentStatus};
use opentranslate_core::types::history::HistoryAddRequest;
use opentranslate_core::types::languages::Language;
use opentranslate_core::types::providers::{
    ProviderCapabilities, ProviderDescriptorDto, ProviderValue,
};
use opentranslate_core::types::settings::{
    GoogleAuthMode, GoogleEdition, ProviderSettingsPatch, SettingsPatch,
};
use opentranslate_core::types::translation::SourceLanguageSelection;

use crate::controller::TranslatorApp;
use crate::documents::DocumentsWindow;

pub const ICON_PROBES: &[&str] = &[
    "document-open-recent-symbolic",
    "preferences-system-time-symbolic",
    "clock-symbolic",
    "text-x-generic-symbolic",
    "emblem-system-symbolic",
    "settings-app-symbolic",
    "user-trash-symbolic",
    "edit-find-symbolic",
    "open-menu-symbolic",
    "window-close-symbolic",
    "preferences-system-symbolic",
    "network-server-symbolic",
    "input-keyboard-symbolic",
    "applications-system-symbolic",
    "help-about-symbolic",
    "document-open-symbolic",
    "edit-clear-all-symbolic",
    "edit-clear-symbolic",
    "edit-copy-symbolic",
    "object-select-symbolic",
];

#[must_use]
pub fn temp_data_dir() -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    PathBuf::from(format!(
        "/tmp/translator-rn-gtkpolish-shots-data-{}-{nanos}",
        std::process::id()
    ))
}

fn sample_descriptor(id: &str, display_name: &str) -> ProviderDescriptorDto {
    ProviderDescriptorDto {
        id: id.to_owned(),
        display_name: display_name.to_owned(),
        description: String::new(),
        settings_fields: Vec::new(),
        secret_fields: Vec::new(),
    }
}

fn sample_language(code: &str, name: &str) -> Language {
    Language {
        code: code.to_owned(),
        name: name.to_owned(),
        provider_code: code.to_owned(),
        supports_source: true,
        supports_target: true,
    }
}

pub fn seed_main_state(translator: &TranslatorApp) {
    {
        let mut state = translator.state.borrow_mut();
        state.descriptors = vec![
            sample_descriptor("libretranslate", "LibreTranslate"),
            sample_descriptor("google", "Google Cloud Translation"),
        ];
        state.enabled_provider_ids = vec!["libretranslate".to_owned(), "google".to_owned()];
        state.active_provider_id = Some("libretranslate".to_owned());
        state.languages = vec![
            sample_language("en", "English"),
            sample_language("de", "German"),
            sample_language("fr", "French"),
            sample_language("es", "Spanish"),
        ];
        state.capabilities = Some(ProviderCapabilities {
            text_translation: true,
            language_detection: true,
            supported_languages_discovery: true,
            document_translation: true,
        });
        state.pair.source = SourceLanguageSelection::Explicit {
            code: "en".to_owned(),
        };
        state.pair.target = Some("de".to_owned());
        state.source_text = "Good morning, how are you?".to_owned();
        state.translated_text = "Guten Morgen, wie geht es Ihnen?".to_owned();
    }
    translator.render();
}

pub fn seed_history(core: &Core) -> bool {
    let rows = [
        ("Hello", "Hallo"),
        (
            "Good morning, how are you?",
            "Guten Morgen, wie geht es Ihnen?",
        ),
        ("Where is the train station?", "Wo ist der Bahnhof?"),
    ];
    rows.iter().all(|(source, translated)| {
        let request = HistoryAddRequest {
            source_text: (*source).to_owned(),
            translated_text: (*translated).to_owned(),
            source_language_code: "en".to_owned(),
            target_language_code: "de".to_owned(),
            provider: "libretranslate".to_owned(),
        };
        core.history_add(&request)
            .is_ok_and(|stored| stored.is_some())
    })
}

pub fn seed_settings(core: &Core) -> bool {
    let patch = SettingsPatch {
        providers: HashMap::from([
            (
                "libretranslate".to_owned(),
                ProviderSettingsPatch {
                    values: HashMap::from([
                        ("enabled".to_owned(), ProviderValue::from(true)),
                        (
                            "endpoint".to_owned(),
                            ProviderValue::text("https://translate.example.org"),
                        ),
                        (
                            "requestTimeoutMs".to_owned(),
                            ProviderValue::from(15_000_u32),
                        ),
                        ("allowSelfSignedTls".to_owned(), ProviderValue::from(false)),
                    ]),
                },
            ),
            (
                "google".to_owned(),
                ProviderSettingsPatch {
                    values: HashMap::from([
                        ("enabled".to_owned(), ProviderValue::from(true)),
                        (
                            "authMode".to_owned(),
                            ProviderValue::text(GoogleAuthMode::ServiceAccount.as_str()),
                        ),
                        ("projectId".to_owned(), ProviderValue::text("demo-project")),
                        (
                            "edition".to_owned(),
                            ProviderValue::text(GoogleEdition::Advanced.as_str()),
                        ),
                        ("location".to_owned(), ProviderValue::text("eu")),
                    ]),
                },
            ),
        ]),
        ..SettingsPatch::default()
    };
    core.settings_update(&patch).is_ok()
}

pub fn seed_documents(window: &DocumentsWindow) {
    {
        let mut state = window.session.state.borrow_mut();
        state.status = Some(DocumentStatus {
            supported: true,
            formats: vec![".txt".to_owned(), ".docx".to_owned(), ".pdf".to_owned()],
            message: String::new(),
        });
        state.selection = Some(DocumentPickResponse {
            file_path: "/tmp/translator-rn-gtkpolish-shots-data/report.docx".to_owned(),
            file_name: "report.docx".to_owned(),
            extension: ".docx".to_owned(),
        });
        state.output_path =
            Some("/tmp/translator-rn-gtkpolish-shots-data/report_de.docx".to_owned());
    }
    window.render();
}

pub fn probe_icons() {
    let Some(display) = gtk::gdk::Display::default() else {
        return;
    };
    let theme = gtk::IconTheme::for_display(&display);
    for name in ICON_PROBES {
        eprintln!("icon {name} present={}", theme.has_icon(name));
    }
}
