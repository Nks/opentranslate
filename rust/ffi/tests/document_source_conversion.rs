use opentranslate_core::types::documents::DocumentAutoLanguage;
use opentranslate_core::types::documents::DocumentExplicitLanguage;
use opentranslate_core::types::documents::DocumentSourceLanguage;
use opentranslate_core::types::documents::DocumentTranslateRequest;
use opentranslate_ffi::records::FfiDocumentSourceLanguage;
use opentranslate_ffi::records::FfiDocumentTranslateRequest;

#[test]
fn auto_round_trips_to_the_payloadless_variant() {
    let core = DocumentSourceLanguage::Auto(DocumentAutoLanguage {});
    let ffi = FfiDocumentSourceLanguage::from(core.clone());
    assert!(matches!(ffi, FfiDocumentSourceLanguage::Auto));
    assert_eq!(DocumentSourceLanguage::from(ffi), core);
}

#[test]
fn explicit_round_trips_with_the_code() {
    let core = DocumentSourceLanguage::Explicit(DocumentExplicitLanguage {
        code: "en".to_owned(),
    });
    let ffi = FfiDocumentSourceLanguage::from(core.clone());
    let FfiDocumentSourceLanguage::Explicit { code } = ffi.clone() else {
        panic!("explicit variant expected");
    };
    assert_eq!(code, "en");
    assert_eq!(DocumentSourceLanguage::from(ffi), core);
}

#[test]
fn the_translate_request_round_trips_both_ways() {
    let core = DocumentTranslateRequest {
        file_path: "/docs/notes.txt".to_owned(),
        source_language: DocumentSourceLanguage::Explicit(DocumentExplicitLanguage {
            code: "de".to_owned(),
        }),
        target_language: "ru".to_owned(),
    };
    let ffi = FfiDocumentTranslateRequest::from(core.clone());
    assert_eq!(ffi.file_path, "/docs/notes.txt");
    assert_eq!(ffi.target_language, "ru");
    let FfiDocumentSourceLanguage::Explicit { code } = ffi.source_language.clone() else {
        panic!("explicit variant expected");
    };
    assert_eq!(code, "de");
    let back = DocumentTranslateRequest::from(ffi);
    assert_eq!(back.file_path, core.file_path);
    assert_eq!(back.target_language, core.target_language);
    assert_eq!(back.source_language, core.source_language);
}
