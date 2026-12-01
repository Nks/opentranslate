mod ffi_support;

use std::future::Future;
use std::sync::Arc;
use std::task::Context;
use std::task::Poll;
use std::task::Waker;
use std::time::Duration;

use ffi_support::{EventRecorder, open_core};

fn drive_to_completion<T>(future: impl Future<Output = T>) -> T {
    let mut future = std::pin::pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(value) => return value,
            Poll::Pending => std::thread::sleep(Duration::from_millis(1)),
        }
    }
}

#[test]
fn exported_async_calls_work_on_a_thread_without_a_tokio_runtime() {
    let recorder = Arc::new(EventRecorder::default());
    let (temp, core) = open_core("no-caller-runtime", recorder);
    let outcome = std::thread::spawn(move || {
        let snapshot = drive_to_completion(core.settings_get());
        let status = drive_to_completion(core.document_status());
        drop(temp);
        (
            snapshot.map(|value| value.app.debounce_ms),
            status.map(|value| value.supported),
        )
    })
    .join()
    .expect("a plain thread completed both exported calls");
    assert_eq!(
        outcome.0.expect("defaults read on the crate runtime"),
        350.0
    );
    assert!(!outcome.1.expect("status answers without an adapter"));
}
