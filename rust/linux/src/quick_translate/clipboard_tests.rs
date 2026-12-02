use std::time::Duration;

use opentranslate_core::Clipboard;

use super::GtkChordClipboard;

const TEST_TIMEOUT: Duration = Duration::from_millis(300);

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .worker_threads(1)
        .build()
        .unwrap_or_else(|error| panic!("test runtime: {error}"))
}

#[test]
fn a_answered_read_returns_the_main_thread_text() {
    let runtime = runtime();
    let (clipboard, mut receiver) = GtkChordClipboard::new(TEST_TIMEOUT);
    runtime.spawn(async move {
        while let Some(request) = receiver.recv().await {
            let _ignored = request.reply.send("clipboard text".to_owned());
        }
    });
    assert_eq!(clipboard.read_text(), "clipboard text");
}

#[test]
fn a_busy_main_thread_times_the_read_out_to_empty() {
    let (clipboard, _unread_receiver) = GtkChordClipboard::new(TEST_TIMEOUT);
    let started = std::time::Instant::now();
    assert_eq!(clipboard.read_text(), "");
    assert!(
        started.elapsed() >= TEST_TIMEOUT,
        "the wait is bounded by the timeout"
    );
}

#[test]
fn a_read_after_the_receiver_is_gone_is_empty() {
    let (clipboard, receiver) = GtkChordClipboard::new(TEST_TIMEOUT);
    drop(receiver);
    assert_eq!(clipboard.read_text(), "");
}

#[test]
fn a_main_thread_that_drops_the_request_without_answering_reads_empty() {
    let runtime = runtime();
    let (clipboard, mut receiver) = GtkChordClipboard::new(TEST_TIMEOUT);
    runtime.spawn(async move {
        while let Some(request) = receiver.recv().await {
            drop(request.reply);
        }
    });
    assert_eq!(clipboard.read_text(), "");
}
