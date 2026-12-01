use serde::{Deserialize, Serialize};

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DocumentStatus {
    pub supported: bool,
    pub formats: Vec<String>,
    pub message: String,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DocumentPickResponse {
    pub file_path: String,
    pub file_name: String,
    pub extension: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "mode", rename_all = "lowercase")]
pub enum DocumentSourceLanguage {
    #[serde(rename = "auto")]
    Auto(DocumentAutoLanguage),
    #[serde(rename = "explicit")]
    Explicit(DocumentExplicitLanguage),
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct DocumentAutoLanguage {}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct DocumentExplicitLanguage {
    pub code: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocumentTranslateRequest {
    pub file_path: String,
    pub source_language: DocumentSourceLanguage,
    pub target_language: String,
}

#[cfg_attr(feature = "ffi", derive(uniffi::Record))]
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DocumentTranslateResponse {
    pub output_path: String,
    pub provider: String,
}

#[cfg(test)]
mod tests {
    use super::{
        DocumentExplicitLanguage, DocumentPickResponse, DocumentSourceLanguage, DocumentStatus,
        DocumentTranslateRequest, DocumentTranslateResponse,
    };
    use crate::types::test_support::assert_round_trips;

    #[test]
    fn document_status_no_adapter_ipc_documents_50() {
        assert_round_trips::<DocumentStatus>(
            r#"{"supported":false,"formats":[],"message":"No provider selected"}"#,
        );
    }

    #[test]
    fn document_status_unsupported_ipc_documents_53() {
        assert_round_trips::<DocumentStatus>(
            r#"{
          "supported": false,
          "formats": [],
          "message": "Document translation not supported by this provider"
        }"#,
        );
    }

    #[test]
    fn document_status_supported_ipc_documents_62() {
        assert_round_trips::<DocumentStatus>(
            r#"{
          "supported": true,
          "formats": [".txt", ".odt"],
          "message": "Document translation available"
        }"#,
        );
    }

    #[test]
    fn document_pick_response_ipc_documents_119() {
        assert_round_trips::<DocumentPickResponse>(
            r#"{"filePath":"/tmp/report.pdf","fileName":"report.pdf","extension":".pdf"}"#,
        );
    }

    #[test]
    fn document_translate_request_auto_contract_513() {
        assert_round_trips::<DocumentTranslateRequest>(
            r#"{
          "filePath": "/abs/inbox/notes.txt",
          "sourceLanguage": { "mode": "auto" },
          "targetLanguage": "ru"
        }"#,
        );
    }

    #[test]
    fn document_translate_request_explicit_ipc_documents_174() {
        let request: DocumentTranslateRequest = serde_json::from_str(
            r#"{"filePath":"/abs/inbox/notes.txt","sourceLanguage":{"mode":"explicit","code":"en"},"targetLanguage":"ru"}"#,
        )
        .unwrap();
        assert_eq!(
            request.source_language,
            DocumentSourceLanguage::Explicit(DocumentExplicitLanguage { code: "en".into() })
        );
    }

    #[test]
    fn document_translate_request_rejects_unknown_fields_ipc_documents_161() {
        let payloads: [&str; 3] = [
            r#"{"filePath":"/a.txt","sourceLanguage":{"mode":"auto","code":"en"},"targetLanguage":"ru"}"#,
            r#"{"filePath":"/a.txt","sourceLanguage":{"mode":"explicit","code":"en","junk":1},"targetLanguage":"ru"}"#,
            r#"{"filePath":"/a.txt","sourceLanguage":{"mode":"auto"},"targetLanguage":"ru","junk":1}"#,
        ];
        for payload in payloads {
            let result: Result<DocumentTranslateRequest, serde_json::Error> =
                serde_json::from_str(payload);
            assert!(result.is_err(), "must reject: {payload}");
        }
    }

    #[test]
    fn document_translate_request_explicit_strict_round_trip_ipc_documents_157() {
        assert_round_trips::<DocumentTranslateRequest>(
            r#"{"filePath":"/a.txt","sourceLanguage":{"mode":"explicit","code":"en"},"targetLanguage":"ru"}"#,
        );
    }

    #[test]
    fn document_translate_response_ipc_documents_219() {
        assert_round_trips::<DocumentTranslateResponse>(
            r#"{"outputPath":"/docs/report.es.translated.pdf","provider":"libretranslate"}"#,
        );
    }
}
