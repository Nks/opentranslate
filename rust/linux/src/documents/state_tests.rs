use super::{
    DocumentsState, category_label, document_source_language, file_patterns, pick_filters,
    selection_error, target_label, translate_button_label, translate_request,
};
use crate::documents::copy::status_line;
use crate::documents::test_support::{pick, status};
use opentranslate_core::types::languages::Language;
use opentranslate_core::types::translation::SourceLanguageSelection;
use serde_json::json;

fn language(code: &str, name: &str) -> Language {
    Language {
        code: code.to_owned(),
        name: name.to_owned(),
        provider_code: code.to_owned(),
        supports_source: true,
        supports_target: true,
    }
}

#[test]
fn checking_message_wins_while_a_status_call_is_in_flight_use_document_translation_43_46() {
    let mut state = DocumentsState::initial();
    state.checking = true;
    assert_eq!(state.status_message(), "Checking provider capability...");
}

#[test]
fn known_status_errors_show_their_friendly_short_use_document_translation_48_52() {
    let mut state = DocumentsState::initial();
    state.status_error = Some(crate::documents::test_support::formatted(
        "Could not reach the translation provider. Check the endpoint URL in Settings.",
        "endpoint_unreachable",
    ));
    assert!(
        state
            .status_message()
            .starts_with("Could not reach the translation provider.")
    );
}

#[test]
fn unknown_status_errors_fall_back_to_the_check_failure_line_use_document_translation_55_57() {
    let mut state = DocumentsState::initial();
    state.status_error = Some(crate::documents::test_support::formatted("boom", "unknown"));
    assert_eq!(state.status_message(), "Unable to check document support");
}

#[test]
fn provider_message_is_shown_when_status_lands_use_document_translation_59_62() {
    let mut state = DocumentsState::initial();
    state.status = Some(status(true, &[".txt"], "Document translation available"));
    assert_eq!(state.status_message(), "Document translation available");
    state.status = Some(status(
        false,
        &[],
        "Document translation not supported by this provider",
    ));
    assert_eq!(
        state.status_message(),
        "Document translation not supported by this provider"
    );
}

#[test]
fn blocked_reason_follows_the_renderer_order_use_document_translation_68_88() {
    let mut state = DocumentsState::initial();
    assert_eq!(
        state.blocked_reason(Some("de")).as_deref(),
        Some("Unable to check document support")
    );
    state.status = Some(status(true, &[".txt"], "Document translation available"));
    assert_eq!(
        state.blocked_reason(Some("de")).as_deref(),
        Some("Choose or drop a document first.")
    );
    state.selection = Some(pick("/tmp/photo.png", "photo.png", ".png"));
    assert_eq!(
        state.blocked_reason(Some("de")).as_deref(),
        Some("This provider does not accept .png files. Supported formats: .txt")
    );
    state.selection = Some(pick("/tmp/notes", "notes", ""));
    assert_eq!(
        state.blocked_reason(Some("de")).as_deref(),
        Some("This provider does not accept files without an extension. Supported formats: .txt")
    );
    state.selection = Some(pick("/tmp/notes.txt", "notes.txt", ".txt"));
    assert_eq!(
        state.blocked_reason(None).as_deref(),
        Some("Select a target language.")
    );
    assert_eq!(state.blocked_reason(Some("de")), None);
    assert!(state.can_translate(Some("de")));
    state.translating = true;
    assert!(!state.can_translate(Some("de")));
}

#[test]
fn drop_zone_is_disabled_while_unsupported_or_translating_documents_vue_122_127() {
    let mut state = DocumentsState::initial();
    assert!(!state.supported());
    state.status = Some(status(true, &[".txt"], ""));
    assert_eq!(state.status_message(), "Document translation available");
    state.translating = true;
    assert!(state.supported());
}

#[test]
fn translate_label_names_the_target_language_documents_vue_53_65() {
    let languages = vec![language("de", "German")];
    assert_eq!(
        target_label(&languages, Some("de")).as_deref(),
        Some("German")
    );
    assert_eq!(target_label(&languages, Some("fr")).as_deref(), Some("fr"));
    assert_eq!(target_label(&languages, None), None);
    assert_eq!(
        translate_button_label(Some("German")),
        "Translate to German"
    );
    assert_eq!(translate_button_label(None), "Translate");
}

#[test]
fn status_line_keeps_the_today_fallback_documents_vue_23_25() {
    assert_eq!(
        status_line("notes.txt", Some("German")),
        "Translating notes.txt to German\u{2026}"
    );
    assert_eq!(
        status_line("notes.txt", None),
        "Translating notes.txt to the target language\u{2026}"
    );
}

#[test]
fn selection_errors_carry_the_document_type_category_use_document_translation_20_26() {
    let error = selection_error("Drop exactly one file.");
    assert_eq!(error.category, "unsupported_document_type");
    assert_eq!(error.short, "Drop exactly one file.");
}

#[test]
fn picker_offers_supported_formats_then_all_files_handlers_ts_64_81() {
    let filters = pick_filters(&[".txt".to_owned(), ".docx".to_owned()]);
    assert_eq!(filters.len(), 2);
    assert_eq!(filters[0].name, "Supported documents");
    assert_eq!(filters[0].suffixes, vec!["txt", "docx"]);
    assert_eq!(filters[1].name, "All Files");
    assert!(
        filters[1].suffixes.is_empty(),
        "all files carries no suffix"
    );
    let single = pick_filters(&[]);
    assert_eq!(single.len(), 1);
    assert_eq!(single[0].name, "All Files");
}

#[test]
fn filter_patterns_pair_lower_and_upper_case_like_the_today_dialog_handlers_ts_77() {
    let patterns = file_patterns(&["txt".to_owned(), "docx".to_owned()]);
    assert_eq!(patterns, vec!["*.txt", "*.TXT", "*.docx", "*.DOCX"]);
    assert_eq!(file_patterns(&[]), Vec::<String>::new());
}

#[test]
fn source_selection_maps_to_the_document_language_union() {
    assert_eq!(
        serde_json::to_value(document_source_language(&SourceLanguageSelection::Auto))
            .unwrap_or(json!(null)),
        json!({ "mode": "auto" })
    );
    let explicit = document_source_language(&SourceLanguageSelection::Explicit {
        code: "en".to_owned(),
    });
    assert_eq!(
        serde_json::to_value(explicit).unwrap_or(json!(null)),
        json!({ "mode": "explicit", "code": "en" })
    );
}

#[test]
fn translate_request_shape_matches_the_wire_contract() {
    let request = translate_request(
        "/tmp/notes.txt",
        &SourceLanguageSelection::Explicit {
            code: "en".to_owned(),
        },
        "de",
    );
    assert_eq!(
        serde_json::to_value(request).unwrap_or(json!(null)),
        json!({
            "filePath": "/tmp/notes.txt",
            "sourceLanguage": { "mode": "explicit", "code": "en" },
            "targetLanguage": "de"
        })
    );
}

#[test]
fn category_labels_use_the_core_formatter() {
    assert_eq!(category_label("rate_limited"), "Rate limited");
    assert_eq!(category_label("nope"), "Unknown error");
}
