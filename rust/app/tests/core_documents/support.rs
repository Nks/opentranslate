#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};

use opentranslate_core::error::CoreError;
use opentranslate_core::types::documents::{
    DocumentPickResponse, DocumentTranslateRequest, DocumentTranslateResponse,
};
use serde_json::{Value, json};

use crate::core_support::fake_provider::Reply;
use crate::core_support::{
    ProviderHarness, both_providers, provider_harness, request, switch_libre_ok,
};

pub const SETTINGS_TXT: &str = r#"{"filesTranslation":true,"supportedFilesFormat":[".txt"]}"#;
pub const SETTINGS_MIXED: &str =
    r#"{"filesTranslation":true,"supportedFilesFormat":[".TXT","pdf"]}"#;
pub const SETTINGS_DISABLED: &str = r#"{"filesTranslation":false,"supportedFilesFormat":[".txt"]}"#;
pub const TRANSLATED_BYTES: &[u8] = b"translated bytes unmodified";
pub const DOWNLOAD_PATH: &str = "/download_file/notes.txt";
pub const UPLOAD_MAX_BYTES: u64 = 50 * 1024 * 1024;

pub async fn libre_documents_harness() -> ProviderHarness {
    let harness = provider_harness(vec![], both_providers).await;
    switch_libre_ok(&harness).await;
    harness
}

pub fn real_data_dir(harness: &ProviderHarness) -> PathBuf {
    fs::canonicalize(harness.dir.path()).expect("canonical data dir")
}

pub fn docs_dir(harness: &ProviderHarness) -> PathBuf {
    let docs = real_data_dir(harness).join("docs");
    fs::create_dir_all(&docs).expect("docs dir");
    docs
}

pub fn write_source(harness: &ProviderHarness, name: &str, content: &[u8]) -> String {
    let path = docs_dir(harness).join(name);
    fs::write(&path, content).expect("write source file");
    path.to_str().expect("utf-8 source path").to_owned()
}

pub fn make_sparse(harness: &ProviderHarness, name: &str, bytes: u64) -> String {
    let path = docs_dir(harness).join(name);
    fs::write(&path, "").expect("create sparse file");
    let file = fs::OpenOptions::new()
        .write(true)
        .open(&path)
        .expect("open for set_len");
    file.set_len(bytes).expect("set_len");
    path.to_str().expect("utf-8 source path").to_owned()
}

pub fn queue_settings(harness: &ProviderHarness, body: &str) {
    harness.provider.push(Reply::json(200, body));
}

pub fn queue_settings_txt(harness: &ProviderHarness) {
    queue_settings(harness, SETTINGS_TXT);
}

pub fn queue_upload_ok(harness: &ProviderHarness) {
    let url = format!("{}{}", harness.provider.origin, DOWNLOAD_PATH);
    harness.provider.push(Reply::json(
        200,
        &json!({ "translatedFileUrl": url }).to_string(),
    ));
}

pub fn queue_download(harness: &ProviderHarness) {
    harness.provider.push(Reply::raw(
        200,
        "application/octet-stream",
        TRANSLATED_BYTES.to_vec(),
    ));
}

pub fn translate_request(
    file_path: &str,
    source_language: &Value,
    target: &str,
) -> DocumentTranslateRequest {
    request(json!({
        "filePath": file_path,
        "sourceLanguage": source_language,
        "targetLanguage": target,
    }))
}

pub fn auto_request(file_path: &str, target: &str) -> DocumentTranslateRequest {
    let source = json!({ "mode": "auto" });
    translate_request(file_path, &source, target)
}

pub fn explicit_request(file_path: &str, code: &str, target: &str) -> DocumentTranslateRequest {
    let source = json!({ "mode": "explicit", "code": code });
    translate_request(file_path, &source, target)
}

pub async fn select_file(
    harness: &ProviderHarness,
    file_path: &str,
) -> Result<DocumentPickResponse, CoreError> {
    select_with_settings(harness, file_path, SETTINGS_TXT).await
}

pub async fn select_with_settings(
    harness: &ProviderHarness,
    file_path: &str,
    settings_body: &str,
) -> Result<DocumentPickResponse, CoreError> {
    queue_settings(harness, settings_body);
    harness.core.document_select(file_path.to_owned()).await
}

pub async fn drop_file(
    harness: &ProviderHarness,
    file_path: &str,
) -> Result<DocumentPickResponse, CoreError> {
    queue_settings_txt(harness);
    harness.core.document_drop(file_path.to_owned()).await
}

pub async fn select_ok(harness: &ProviderHarness, file_path: &str) -> DocumentPickResponse {
    select_file(harness, file_path).await.expect("select")
}

pub async fn drop_ok(harness: &ProviderHarness, file_path: &str) -> DocumentPickResponse {
    drop_file(harness, file_path).await.expect("drop")
}

pub async fn translate_full(
    harness: &ProviderHarness,
    request: &DocumentTranslateRequest,
) -> Result<DocumentTranslateResponse, CoreError> {
    queue_settings_txt(harness);
    queue_upload_ok(harness);
    queue_download(harness);
    harness.core.document_translate(request).await
}

pub fn message(error: &CoreError) -> String {
    error.parts().message.clone()
}

pub fn rendered(error: &CoreError) -> String {
    error.rendered()
}

pub fn entry_names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .expect("read dir")
        .map(|entry| {
            entry
                .expect("dir entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    names
}
