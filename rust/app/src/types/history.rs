use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: String,
    pub source_text: Value,
    pub translated_text: Value,
    pub source_language_code: Value,
    pub target_language_code: Value,
    pub provider: Value,
    pub created_at: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct HistoryAddRequest {
    #[serde(
        default,
        deserialize_with = "crate::types::deserialize_present_value",
        skip_serializing_if = "Option::is_none"
    )]
    pub source_text: Option<Value>,
    #[serde(
        default,
        deserialize_with = "crate::types::deserialize_present_value",
        skip_serializing_if = "Option::is_none"
    )]
    pub translated_text: Option<Value>,
    #[serde(
        default,
        deserialize_with = "crate::types::deserialize_present_value",
        skip_serializing_if = "Option::is_none"
    )]
    pub source_language_code: Option<Value>,
    #[serde(
        default,
        deserialize_with = "crate::types::deserialize_present_value",
        skip_serializing_if = "Option::is_none"
    )]
    pub target_language_code: Option<Value>,
    #[serde(
        default,
        deserialize_with = "crate::types::deserialize_present_value",
        skip_serializing_if = "Option::is_none"
    )]
    pub provider: Option<Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct HistoryListRequest {
    #[serde(
        default,
        deserialize_with = "crate::types::deserialize_present_value",
        skip_serializing_if = "Option::is_none"
    )]
    pub limit: Option<Value>,
    #[serde(
        default,
        deserialize_with = "crate::types::deserialize_present_value",
        skip_serializing_if = "Option::is_none"
    )]
    pub offset: Option<Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct HistoryToggleRequest {
    #[serde(
        default,
        deserialize_with = "crate::types::deserialize_present_value",
        skip_serializing_if = "Option::is_none"
    )]
    pub enabled: Option<Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct HistoryDeleteRequest {
    #[serde(
        default,
        deserialize_with = "crate::types::deserialize_present_value",
        skip_serializing_if = "Option::is_none"
    )]
    pub id: Option<Value>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct HistorySearchRequest {
    #[serde(
        default,
        deserialize_with = "crate::types::deserialize_present_value",
        skip_serializing_if = "Option::is_none"
    )]
    pub query: Option<Value>,
    #[serde(
        default,
        deserialize_with = "crate::types::deserialize_present_value",
        skip_serializing_if = "Option::is_none"
    )]
    pub limit: Option<Value>,
}

#[cfg(test)]
mod tests {
    use super::{
        HistoryAddRequest, HistoryDeleteRequest, HistoryEntry, HistoryListRequest,
        HistorySearchRequest, HistoryToggleRequest,
    };
    use crate::types::js_template_string;
    use crate::types::test_support::assert_round_trips;
    use serde_json::{Value, json};

    const IPC_STORAGE_592_ENTRY: &str = r#"{
      "id": "5f7f0d2a-0000-4000-8000-00000000000a",
      "sourceText": "Hello",
      "translatedText": "Hola",
      "sourceLanguageCode": "en",
      "targetLanguageCode": "es",
      "provider": "libretranslate",
      "createdAt": "2023-11-14T22:13:20.000Z"
    }"#;

    #[test]
    fn history_entry_round_trips_ipc_storage_592() {
        assert_round_trips::<HistoryEntry>(IPC_STORAGE_592_ENTRY);
    }

    #[test]
    fn history_entry_accepts_unvalidated_provider_ipc_storage_773() {
        assert_round_trips::<HistoryEntry>(
            r#"{
          "id": "5f7f0d2a-0000-4000-8000-00000000000a",
          "sourceText": "Hello",
          "translatedText": "Hola",
          "sourceLanguageCode": "auto",
          "targetLanguageCode": "en",
          "provider": "unknown",
          "createdAt": "2023-11-14T22:13:20.000Z"
        }"#,
        );
    }

    #[test]
    fn history_add_request_contract_496() {
        assert_round_trips::<HistoryAddRequest>(
            r#"{
          "sourceText": "Hello",
          "translatedText": "Hola",
          "sourceLanguageCode": "en",
          "targetLanguageCode": "es",
          "provider": "libretranslate"
        }"#,
        );
    }

    #[test]
    fn history_add_request_accepts_loose_unvalidated_fields_ipc_storage_579() {
        assert_round_trips::<HistoryAddRequest>("{}");
        let empty: HistoryAddRequest = serde_json::from_str("{}").unwrap();
        assert_eq!(serde_json::to_string(&empty).unwrap(), "{}");
        let loose_json = r#"{"sourceText":42,"translatedText":"Hola","sourceLanguageCode":null,"targetLanguageCode":true,"provider":"libretranslate"}"#;
        assert_round_trips::<HistoryAddRequest>(loose_json);
        let loose: HistoryAddRequest = serde_json::from_str(loose_json).unwrap();
        assert_eq!(loose.source_text, Some(json!(42)));
        assert_eq!(loose.translated_text, Some(json!("Hola")));
        assert_eq!(loose.source_language_code, Some(Value::Null));
        assert_eq!(loose.target_language_code, Some(json!(true)));
    }

    #[test]
    fn history_entry_keeps_values_read_back_from_sqlite_ipc_storage_579() {
        let loose_json = r#"{"id":"5f7f0d2a-0000-4000-8000-00000000000a","sourceText":42,"translatedText":"Hola","sourceLanguageCode":"en","targetLanguageCode":null,"provider":"libretranslate","createdAt":"2023-11-14T22:13:20.000Z"}"#;
        assert_round_trips::<HistoryEntry>(loose_json);
        let entry: HistoryEntry = serde_json::from_str(loose_json).unwrap();
        assert_eq!(entry.source_text, json!(42));
        assert_eq!(entry.target_language_code, Value::Null);
        assert_eq!(entry.provider, json!("libretranslate"));
    }

    #[test]
    fn history_list_request_accepts_loose_paging_ipc_storage_616() {
        assert_round_trips::<HistoryListRequest>(r#"{"limit":"10","offset":[1]}"#);
        assert_round_trips::<HistoryListRequest>(r#"{"limit":null}"#);
        assert_round_trips::<HistoryListRequest>(r#"{"offset":2.5,"limit":{}}"#);
        let nulled: HistoryListRequest = serde_json::from_str(r#"{"limit":null}"#).unwrap();
        assert_eq!(nulled.limit, Some(Value::Null));
        assert_eq!(nulled.offset, None);
    }

    #[test]
    fn history_list_request_empty_object_uses_defaults_ipc_storage_766() {
        assert_round_trips::<HistoryListRequest>("{}");
        let empty: HistoryListRequest = serde_json::from_str("{}").unwrap();
        assert_eq!(serde_json::to_string(&empty).unwrap(), "{}");
    }

    #[test]
    fn history_list_request_paging_ipc_storage_859() {
        assert_round_trips::<HistoryListRequest>(r#"{"limit":2,"offset":2}"#);
    }

    #[test]
    fn history_list_request_negative_limit_ipc_storage_766() {
        let request: HistoryListRequest = serde_json::from_str(r#"{"limit":-1}"#).unwrap();
        assert_eq!(request.limit, Some(json!(-1)));
        assert_eq!(request.offset, None);
    }

    #[test]
    fn history_search_request_wildcard_query_ipc_storage_762() {
        assert_round_trips::<HistorySearchRequest>(r#"{"query":"hello"}"#);
        assert_round_trips::<HistorySearchRequest>(r#"{"query":"%","limit":10}"#);
        let no_limit: HistorySearchRequest = serde_json::from_str(r#"{"query":"world"}"#).unwrap();
        assert_eq!(
            serde_json::to_string(&no_limit).unwrap(),
            r#"{"query":"world"}"#
        );
    }

    #[test]
    fn history_search_accepts_loose_query_types_ipc_storage_141() {
        for loose in [
            r#"{"query":42}"#,
            r#"{"query":null}"#,
            r#"{"query":true,"limit":3}"#,
            r#"{"query":{"a":1}}"#,
        ] {
            assert_round_trips::<HistorySearchRequest>(loose);
        }
    }

    #[test]
    fn history_search_request_accepts_loose_limit_ipc_storage_766() {
        assert_round_trips::<HistorySearchRequest>(r#"{"query":"a","limit":"5"}"#);
        assert_round_trips::<HistorySearchRequest>(r#"{"query":"a","limit":null}"#);
        assert_round_trips::<HistorySearchRequest>(r#"{"query":"a","limit":{}}"#);
    }

    #[test]
    fn history_search_query_becomes_wildcard_pattern_like_the_store_ipc_storage_141() {
        let pattern_of = |json: &str| {
            let request: HistorySearchRequest = serde_json::from_str(json).unwrap();
            format!("%{}%", js_template_string(request.query.as_ref()))
        };
        assert_eq!(pattern_of(r#"{"query":42}"#), "%42%");
        assert_eq!(pattern_of(r#"{"query":null}"#), "%null%");
        assert_eq!(pattern_of(r#"{"query":"world"}"#), "%world%");
        assert_eq!(pattern_of(r#"{"limit":2}"#), "%undefined%");
    }

    #[test]
    fn history_delete_request_id_is_loose_ipc_storage_644() {
        assert_round_trips::<HistoryDeleteRequest>(
            r#"{"id":"5f7f0d2a-0000-4000-8000-00000000000a"}"#,
        );
        for loose in [r#"{"id":42}"#, r#"{"id":null}"#, "{}", r#"{"id":{"a":1}}"#] {
            assert_round_trips::<HistoryDeleteRequest>(loose);
        }
        let absent: HistoryDeleteRequest = serde_json::from_str("{}").unwrap();
        assert_eq!(absent.id, None);
        let nulled: HistoryDeleteRequest = serde_json::from_str(r#"{"id":null}"#).unwrap();
        assert_eq!(nulled.id, Some(Value::Null));
    }

    #[test]
    fn history_toggle_request_enabled_is_loose_ipc_storage_662() {
        assert_round_trips::<HistoryToggleRequest>(r#"{"enabled":true}"#);
        for loose in [
            r#"{"enabled":"yes"}"#,
            r#"{"enabled":null}"#,
            r#"{"enabled":0}"#,
        ] {
            assert_round_trips::<HistoryToggleRequest>(loose);
        }
        let nulled: HistoryToggleRequest = serde_json::from_str(r#"{"enabled":null}"#).unwrap();
        assert_eq!(nulled.enabled, Some(Value::Null));
        let absent: HistoryToggleRequest = serde_json::from_str("{}").unwrap();
        assert_eq!(absent.enabled, None);
    }
}
