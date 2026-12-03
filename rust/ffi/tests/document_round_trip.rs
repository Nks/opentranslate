mod ffi_support;

use std::fs;
use std::io::BufRead;
use std::io::BufReader;
use std::io::Read;
use std::io::Write;
use std::net::TcpListener;
use std::net::TcpStream;
use std::sync::Arc;

use ffi_support::{EventRecorder, open_core};
use opentranslate_core::error::CoreError;
use opentranslate_core::types::providers::ProviderValue;
use opentranslate_core::types::settings::{ProviderSettingsPatch, SettingsPatch};
use opentranslate_ffi::records::FfiDocumentSourceLanguage;
use opentranslate_ffi::records::FfiDocumentTranslateRequest;
use opentranslate_ffi::records::FfiProviderSwitchRequest;

const FRONTEND_SETTINGS: &str = r#"{"filesTranslation":true,"supportedFilesFormat":[".txt"]}"#;
const LANGUAGES: &str = r#"[{"code":"en","name":"English","targets":["es"]},{"code":"es","name":"Spanish","targets":["en"]}]"#;
const TRANSLATED: &[u8] = b"translated document bytes";

#[test]
fn document_status_drop_translate_and_reveal_round_trip_over_the_exported_object() {
    let port = spawn_fake_libretranslate();
    let recorder = Arc::new(EventRecorder::default());
    let (temp, core) = open_core("documents", recorder);
    let runtime = tokio::runtime::Runtime::new().expect("runtime for the async surface");

    runtime
        .block_on(core.settings_update(SettingsPatch {
            providers: std::collections::HashMap::from([(
                "libretranslate".to_owned(),
                ProviderSettingsPatch {
                    values: std::collections::HashMap::from([(
                        "endpoint".to_owned(),
                        ProviderValue::text(&format!("http://127.0.0.1:{port}")),
                    )]),
                },
            )]),
            ..SettingsPatch::default()
        }))
        .expect("endpoint pointed at the fake provider");

    let switched = runtime
        .block_on(core.provider_switch(FfiProviderSwitchRequest {
            provider_id: "libretranslate".to_owned(),
        }))
        .expect("a reachable provider answers in-band");
    assert_eq!(switched.error, None, "got: {:?}", switched.error);
    assert!(switched.capabilities.document_translation);

    let status = runtime
        .block_on(core.document_status())
        .expect("formats probe answers");
    assert!(status.supported);
    assert_eq!(status.formats, [".txt"]);
    assert_eq!(status.message, "Document translation available");

    let early_reveal = core
        .document_reveal_target()
        .expect_err("no translate has succeeded yet");
    let CoreError::InternalAppError { message } = &early_reveal else {
        panic!("internal_app_error expected, got {early_reveal:?}");
    };
    assert_eq!(message, "document:reveal: no translated file to show yet");

    let docs = temp.path().join("docs");
    fs::create_dir_all(&docs).expect("docs dir");
    let source = docs.join("notes.txt");
    fs::write(&source, b"Hello source bytes").expect("source file written");
    let source_text = source.to_str().expect("utf-8 source path").to_owned();

    let picked = runtime
        .block_on(core.document_drop(source_text.clone()))
        .expect("drop accepts a screened .txt file");
    assert_eq!(picked.file_path, source_text);
    assert_eq!(picked.file_name, "notes.txt");
    assert_eq!(picked.extension, ".txt");

    let translated = runtime
        .block_on(core.document_translate(FfiDocumentTranslateRequest {
            file_path: source_text,
            source_language: FfiDocumentSourceLanguage::Explicit {
                code: "en".to_owned(),
            },
            target_language: "es".to_owned(),
        }))
        .expect("upload, download and atomic write complete");
    assert_eq!(translated.provider, "libretranslate");
    let output = docs.join("notes.es.translated.txt");
    assert_eq!(
        translated.output_path,
        output.to_str().expect("utf-8 output path")
    );
    assert_eq!(
        fs::read(&output).expect("output written next to the source"),
        TRANSLATED
    );

    let revealed = core
        .document_reveal_target()
        .expect("reveal answers after a success");
    assert_eq!(revealed, translated.output_path);
}

fn spawn_fake_libretranslate() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").expect("fake provider binds");
    let port = listener.local_addr().expect("fake address").port();
    std::thread::spawn(move || {
        for connection in listener.incoming() {
            let Ok(stream) = connection else { continue };
            serve_request(stream, port);
        }
    });
    port
}

fn serve_request(stream: TcpStream, port: u16) {
    let Ok(socket_for_reader) = stream.try_clone() else {
        return;
    };
    let mut writer = stream;
    let mut reader = BufReader::new(socket_for_reader);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).is_err() {
        return;
    }
    let mut content_length: usize = 0;
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header).is_err() || header == "\r\n" {
            break;
        }
        let Some((name, value)) = header.split_once(':') else {
            continue;
        };
        if name.trim().eq_ignore_ascii_case("content-length") {
            content_length = value.trim().parse().unwrap_or(0);
        }
    }
    let mut body = vec![0_u8; content_length];
    if reader.read_exact(&mut body).is_err() {
        return;
    }
    let path: String = request_line
        .split_whitespace()
        .nth(1)
        .unwrap_or_default()
        .to_owned();
    let (status, content_type, payload) = route(&path, port);
    let head = format!(
        "HTTP/1.1 {status} Result\r\ncontent-type: {content_type}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
        payload.len()
    );
    if writer.write_all(head.as_bytes()).is_err() {
        return;
    }
    let _ = writer.write_all(&payload);
    let _ = writer.flush();
}

fn route(path: &str, port: u16) -> (u16, &'static str, Vec<u8>) {
    match path {
        "/frontend/settings" => (
            200,
            "application/json",
            FRONTEND_SETTINGS.as_bytes().to_vec(),
        ),
        "/languages" => (200, "application/json", LANGUAGES.as_bytes().to_vec()),
        "/translate_file" => (
            200,
            "application/json",
            format!(r#"{{"translatedFileUrl":"http://127.0.0.1:{port}/download/translated"}}"#)
                .into_bytes(),
        ),
        "/download/translated" => (200, "application/octet-stream", TRANSLATED.to_vec()),
        _ => (404, "text/plain", Vec::new()),
    }
}
