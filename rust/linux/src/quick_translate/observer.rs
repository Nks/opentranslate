use std::sync::Arc;
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::Duration;
use std::time::Instant;

use opentranslate_core::Core;
use x11rb::connection::Connection;
use x11rb::connection::RequestConnection;
use x11rb::protocol::record::{self, ConnectionExt as _};
use x11rb::protocol::xproto;
use x11rb::rust_connection::RustConnection;
use x11rb::x11_utils::TryParse;

use super::key_table::ChordKeymap;

const SETUP_TIMEOUT: Duration = Duration::from_secs(5);
const STOP_GRACE: Duration = Duration::from_secs(2);
const CATEGORY_START_OF_DATA: u8 = 4;
const ELEMENT_HEADER_SERVER_TIME: u8 = 1;
const SERVER_TIME_HEADER_BYTES: usize = 4;
const EVENT_BYTES: usize = 32;

#[must_use]
pub fn server_supports_record() -> bool {
    let Ok((conn, _screen)) = x11rb::connect(None) else {
        return false;
    };
    conn.extension_information(record::X11_EXTENSION_NAME)
        .is_ok_and(|info| info.is_some())
}

#[must_use]
pub fn key_presses(data: &[u8]) -> Vec<(u8, u16)> {
    let stride = SERVER_TIME_HEADER_BYTES + EVENT_BYTES;
    let mut presses = Vec::new();
    let mut cursor = data;
    while cursor.len() >= stride {
        if let Ok((event, _remaining)) =
            xproto::KeyPressEvent::try_parse(&cursor[SERVER_TIME_HEADER_BYTES..])
            && event.response_type == xproto::KEY_PRESS_EVENT
        {
            presses.push((event.detail, u16::from(event.state)));
        }
        cursor = &cursor[stride..];
    }
    presses
}

struct DoneGuard(mpsc::Sender<()>);

impl Drop for DoneGuard {
    fn drop(&mut self) {
        let _ignored = self.0.send(());
    }
}

pub struct ChordObserverHandle {
    control: Option<RustConnection>,
    context: record::Context,
    join: Option<JoinHandle<()>>,
    done: mpsc::Receiver<()>,
}

impl ChordObserverHandle {
    fn terminate(&mut self, disable_first: bool) {
        let taken = self.control.take();
        if let Some(control) = taken {
            if disable_first {
                let _ignored = control.record_disable_context(self.context);
                let _ignored = control.flush();
            }
            drop(control);
        }
        let stop_started = Instant::now();
        let _ignored = self.done.recv_timeout(STOP_GRACE);
        let taken_join = self.join.take();
        if let Some(join) = taken_join {
            if join.is_finished() {
                let _ignored = join.join();
            } else {
                std::thread::spawn(move || {
                    let _ignored = join.join();
                    if stop_started.elapsed() > STOP_GRACE {
                        eprintln!(
                            "quick translate key observer thread finished past the grace bound"
                        );
                    }
                });
            }
        }
    }
}

impl Drop for ChordObserverHandle {
    fn drop(&mut self) {
        self.terminate(true);
    }
}

pub fn start(
    core: Arc<Core>,
    runtime: tokio::runtime::Handle,
) -> Result<ChordObserverHandle, String> {
    let (control, _screen) = x11rb::connect(None).map_err(|error| error.to_string())?;
    if control
        .extension_information(record::X11_EXTENSION_NAME)
        .map_err(|error| error.to_string())?
        .is_none()
    {
        return Err("the X server does not support the RECORD extension".to_owned());
    }
    let context = control.generate_id().map_err(|error| error.to_string())?;
    let keymap = ChordKeymap::from_server(&control)?;
    control
        .record_create_context(
            context,
            ELEMENT_HEADER_SERVER_TIME,
            &[record::CS::ALL_CLIENTS.into()],
            &[key_press_range()],
        )
        .map_err(|error| error.to_string())?
        .check()
        .map_err(|error| error.to_string())?;
    let (data, _data_screen) = x11rb::connect(None).map_err(|error| error.to_string())?;
    let (ready_sender, ready_receiver) = mpsc::channel::<Result<(), String>>();
    let (done_sender, done_receiver) = mpsc::channel::<()>();
    let join = std::thread::spawn(move || {
        observe(
            &data,
            context,
            &keymap,
            &core,
            &runtime,
            &ready_sender,
            done_sender,
        );
    });
    let mut handle = ChordObserverHandle {
        control: Some(control),
        context,
        join: Some(join),
        done: done_receiver,
    };
    match ready_receiver.recv_timeout(SETUP_TIMEOUT) {
        Ok(Ok(())) => {}
        Ok(Err(reason)) => {
            handle.terminate(true);
            return Err(reason);
        }
        Err(_) => {
            handle.terminate(false);
            return Err("the key observer did not report readiness".to_owned());
        }
    }
    Ok(handle)
}

fn key_press_range() -> record::Range {
    let empty8 = record::Range8 { first: 0, last: 0 };
    let empty_ext = record::ExtRange {
        major: empty8,
        minor: record::Range16 { first: 0, last: 0 },
    };
    record::Range {
        core_requests: empty8,
        core_replies: empty8,
        ext_requests: empty_ext,
        ext_replies: empty_ext,
        delivered_events: empty8,
        device_events: record::Range8 {
            first: xproto::KEY_PRESS_EVENT,
            last: xproto::KEY_RELEASE_EVENT,
        },
        errors: empty8,
        client_started: false,
        client_died: false,
    }
}

fn observe(
    data: &RustConnection,
    context: record::Context,
    keymap: &ChordKeymap,
    core: &Arc<Core>,
    runtime: &tokio::runtime::Handle,
    ready: &mpsc::Sender<Result<(), String>>,
    done: mpsc::Sender<()>,
) {
    let _done_guard = DoneGuard(done);
    let Ok(cookie) = data.record_enable_context(context) else {
        let _ignored = ready.send(Err("the RECORD context could not be enabled".to_owned()));
        return;
    };
    let mut ready_sent = false;
    for reply in cookie {
        let Ok(reply) = reply else { break };
        if !ready_sent && reply.category == CATEGORY_START_OF_DATA {
            let _ignored = ready.send(Ok(()));
            ready_sent = true;
        }
        for (keycode, state_mask) in key_presses(&reply.data) {
            let Some(event) = keymap.key_event(keycode, state_mask) else {
                continue;
            };
            if core.chord_key_down(&event) {
                let core_for_read = Arc::clone(core);
                runtime.spawn(async move {
                    core_for_read.chord_clipboard_read().await;
                });
            }
        }
    }
    if !ready_sent {
        let _ignored = ready.send(Err(
            "the RECORD stream ended before the start marker".to_owned()
        ));
    }
}

#[cfg(test)]
#[path = "observer_tests.rs"]
mod tests;
