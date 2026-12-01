mod ffi_support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;
use std::thread::sleep;
use std::time::Duration;
use std::time::Instant;

use ffi_support::{EventRecorder, ScriptedClipboard, TranslateTextSink, open_core};
use opentranslate_core::Clipboard;
use opentranslate_core::CloseDecision;
use opentranslate_core::KeyEvent;
use opentranslate_core::QuickTranslateEvents;
use opentranslate_core::error::CoreError;
use opentranslate_ffi::CoreObject;
use opentranslate_ffi::records::{FfiSettingsPatch, FfiSettingsWriteReason};

fn ctrl_tap(key: &str) -> KeyEvent {
    KeyEvent {
        key: key.to_owned(),
        meta: false,
        ctrl: true,
        alt: false,
        shift: false,
    }
}

#[test]
fn set_shortcut_accepts_the_shape_and_throws_the_registrar_reason() {
    let recorder = Arc::new(EventRecorder::default());
    let (_temp, core) = open_core("qt-shortcut", recorder);
    core.set_shortcut("Ctrl+C+C".to_owned(), true)
        .expect("grammar and primary modifier pass");
    assert!(
        core.set_shortcut("Ctrl+C+C".to_owned(), false).is_ok(),
        "disabling never checks the accelerator"
    );
    let error = core
        .set_shortcut("Shift+F5".to_owned(), true)
        .expect_err("shift primary is rejected");
    let CoreError::Unknown(parts) = &error else {
        panic!("unknown expected, got {error:?}");
    };
    assert_eq!(error.category_id(), "unknown");
    assert_eq!(parts.name, "Error");
    assert_eq!(
        parts.message,
        "Primary modifier \"shift\" is not supported for the global quick-translate shortcut"
    );
    assert!(parts.detail.is_none());
}

#[test]
fn chord_key_down_answers_at_once_and_delivers_on_the_bridge_runtime() {
    let recorder = Arc::new(EventRecorder::default());
    let (_temp, core) = open_core("qt-chord", recorder);
    let clipboard = Arc::new(ScriptedClipboard::new(&["Hola"]));
    let (receiver, sink) = TranslateTextSink::pair();
    core.set_clipboard(Arc::clone(&clipboard) as Arc<dyn Clipboard>);
    core.set_quick_translate_events(sink as Arc<dyn QuickTranslateEvents>);
    core.set_shortcut("Ctrl+C+C".to_owned(), true)
        .expect("accepted");
    core.chord_key_down(ctrl_tap("C"))
        .expect("the first tap is scheduled");
    sleep(Duration::from_millis(100));
    let started = Instant::now();
    core.chord_key_down(ctrl_tap("C"))
        .expect("the chord is scheduled");
    assert!(
        started.elapsed() < Duration::from_millis(50),
        "the key tap must not wait on the 100 ms read"
    );
    let text = receiver
        .recv_timeout(Duration::from_secs(5))
        .expect("the delayed read delivers its text on the bridge runtime");
    assert_eq!(text, "Hola");
    assert_eq!(clipboard.reads(), 1);
}

#[test]
fn quick_translate_now_reads_and_trims_through_the_registered_fakes() {
    let recorder = Arc::new(EventRecorder::default());
    let (_temp, core) = open_core("qt-now", recorder);
    let clipboard = Arc::new(ScriptedClipboard::new(&["  Trimmed  "]));
    let (receiver, sink) = TranslateTextSink::pair();
    core.set_clipboard(Arc::clone(&clipboard) as Arc<dyn Clipboard>);
    core.set_quick_translate_events(sink as Arc<dyn QuickTranslateEvents>);
    core.quick_translate_now();
    let text = receiver
        .recv_timeout(Duration::from_secs(1))
        .expect("the tray read is immediate");
    assert_eq!(text, "Trimmed");
    assert_eq!(clipboard.reads(), 1);
}

#[test]
fn window_close_decision_round_trips_the_current_close_behavior() {
    let recorder = Arc::new(EventRecorder::default());
    let (_temp, core) = open_core("close-decision", recorder);
    let runtime = tokio::runtime::Runtime::new().expect("runtime for the async surface");
    assert_eq!(
        core.window_close_decision(false, true),
        CloseDecision::Ask,
        "the default behavior asks"
    );
    assert_eq!(core.window_close_decision(true, true), CloseDecision::Allow);
    assert_eq!(
        core.window_close_decision(false, false),
        CloseDecision::Allow
    );
    runtime
        .block_on(core.settings_update(FfiSettingsPatch {
            app: Some(r#"{"closeBehavior":"hide"}"#.to_owned()),
            providers: None,
        }))
        .expect("hide saved");
    assert_eq!(core.window_close_decision(false, true), CloseDecision::Hide);
    runtime
        .block_on(core.settings_update(FfiSettingsPatch {
            app: Some(r#"{"closeBehavior":"quit"}"#.to_owned()),
            providers: None,
        }))
        .expect("quit saved");
    assert_eq!(
        core.window_close_decision(false, true),
        CloseDecision::Allow
    );
}

#[test]
fn settings_write_block_round_trips_the_read_only_state() {
    let recorder = Arc::new(EventRecorder::default());
    let (temp, core) = open_core("write-block", Arc::clone(&recorder));
    assert!(core.settings_write_block().is_none());
    let runtime = tokio::runtime::Runtime::new().expect("runtime for the async surface");
    runtime
        .block_on(core.settings_update(FfiSettingsPatch {
            app: Some(r#"{"debounceMs":600}"#.to_owned()),
            providers: None,
        }))
        .expect("written");
    assert!(core.settings_write_block().is_none());
    drop(core);

    let file = temp.path().join("settings.json");
    let written = fs::read_to_string(&file).expect("the update wrote the settings file");
    let newer = written.replace("\"schemaVersion\": 1", "\"schemaVersion\": 2");
    fs::write(&file, &newer).expect("a newer version is stamped");

    let reopened =
        CoreObject::new_with_test_vault(temp.path_text(), recorder).expect("core reopened");
    let snapshot = runtime
        .block_on(reopened.settings_get())
        .expect("a newer-version file still reads");
    assert_eq!(snapshot.app.debounce_ms, 600.0);
    let block = reopened
        .settings_write_block()
        .expect("the newer read puts the store read-only");
    assert_eq!(block.reason, FfiSettingsWriteReason::NewerVersion);
    assert!(block.path.ends_with("settings.json"));
    assert_eq!(block.detail, "schemaVersion 2");

    let error = runtime
        .block_on(reopened.settings_update(FfiSettingsPatch {
            app: Some(r#"{"debounceMs":700}"#.to_owned()),
            providers: None,
        }))
        .expect_err("writes stay refused");
    let CoreError::InternalAppError(parts) = &error else {
        panic!("internal app error expected, got {error:?}");
    };
    assert_eq!(
        parts.message,
        "Settings can't be saved: they were written by a newer version of OpenTranslate. schemaVersion 2"
    );
    assert_eq!(block.app_text, parts.app_text);
    assert_eq!(block.message, parts.message);
}

#[test]
fn unreadable_write_block_exports_the_refused_write_texts() {
    let recorder = Arc::new(EventRecorder::default());
    let (temp, core) = open_core("write-block-unreadable", Arc::clone(&recorder));
    let runtime = tokio::runtime::Runtime::new().expect("runtime for the async surface");
    runtime
        .block_on(core.settings_update(FfiSettingsPatch {
            app: Some(r#"{"debounceMs":600}"#.to_owned()),
            providers: None,
        }))
        .expect("written");
    drop(core);

    let file = temp.path().join("settings.json");
    fs::set_permissions(&file, fs::Permissions::from_mode(0o000))
        .expect("the settings file becomes unreadable");

    let reopened =
        CoreObject::new_with_test_vault(temp.path_text(), recorder).expect("core reopened");
    runtime
        .block_on(reopened.settings_get())
        .expect("an unreadable file still answers with defaults");
    let block = reopened
        .settings_write_block()
        .expect("the unreadable read puts the store read-only");
    assert_eq!(block.reason, FfiSettingsWriteReason::Unreadable);
    assert_eq!(block.path, file.to_string_lossy());

    let error = runtime
        .block_on(reopened.settings_update(FfiSettingsPatch {
            app: Some(r#"{"debounceMs":700}"#.to_owned()),
            providers: None,
        }))
        .expect_err("writes stay refused");
    let CoreError::InternalAppError(parts) = &error else {
        panic!("internal app error expected, got {error:?}");
    };
    assert_eq!(block.app_text, parts.app_text);
    assert_eq!(block.message, parts.message);
    assert_eq!(
        block.message,
        format!("{} {}", block.app_text, block.detail)
    );
}
