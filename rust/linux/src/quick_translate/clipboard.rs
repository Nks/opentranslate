use std::sync::mpsc;
use std::time::Duration;

use glib::MainContext;
use gtk::prelude::*;
use opentranslate_core::Clipboard;
use tokio::sync::mpsc::UnboundedSender;

const READ_TIMEOUT: Duration = Duration::from_secs(2);

pub struct ClipboardRead {
    reply: mpsc::Sender<String>,
}

pub struct GtkChordClipboard {
    requests: UnboundedSender<ClipboardRead>,
    timeout: Duration,
}

impl GtkChordClipboard {
    #[must_use]
    pub fn new(timeout: Duration) -> (Self, tokio::sync::mpsc::UnboundedReceiver<ClipboardRead>) {
        let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
        (
            Self {
                requests: sender,
                timeout,
            },
            receiver,
        )
    }

    fn request_text(&self) -> String {
        let (reply_sender, reply_receiver) = mpsc::channel();
        if self
            .requests
            .send(ClipboardRead {
                reply: reply_sender,
            })
            .is_err()
        {
            return String::new();
        }
        reply_receiver
            .recv_timeout(self.timeout)
            .unwrap_or_default()
    }
}

impl Clipboard for GtkChordClipboard {
    fn read_text(&self) -> String {
        self.request_text()
    }
}

pub fn attach_clipboard_reader(
    context: &MainContext,
    mut receiver: tokio::sync::mpsc::UnboundedReceiver<ClipboardRead>,
) {
    context.spawn_local(async move {
        while let Some(request) = receiver.recv().await {
            read_clipboard_on_main_thread(request.reply);
        }
    });
}

fn read_clipboard_on_main_thread(reply: mpsc::Sender<String>) {
    let Some(display) = gtk::gdk::Display::default() else {
        let _ignored = reply.send(String::new());
        return;
    };
    display
        .clipboard()
        .read_text_async(None::<&gtk::gio::Cancellable>, move |outcome| {
            let text = outcome
                .ok()
                .flatten()
                .map_or_default(|value| value.to_string());
            let _ignored = reply.send(text);
        });
}

pub fn default_clipboard() -> (
    GtkChordClipboard,
    tokio::sync::mpsc::UnboundedReceiver<ClipboardRead>,
) {
    GtkChordClipboard::new(READ_TIMEOUT)
}

#[cfg(test)]
#[path = "clipboard_tests.rs"]
mod tests;
