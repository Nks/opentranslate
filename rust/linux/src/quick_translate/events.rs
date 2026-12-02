use glib::MainContext;
use opentranslate_core::QuickTranslateEvents;

pub struct ChordTextEvents {
    texts: tokio::sync::mpsc::UnboundedSender<String>,
}

impl QuickTranslateEvents for ChordTextEvents {
    fn on_quick_translate_text(&self, text: String) {
        let _ignored = self.texts.send(text);
    }
}

#[must_use]
pub fn delivery_channel() -> (
    ChordTextEvents,
    tokio::sync::mpsc::UnboundedReceiver<String>,
) {
    let (texts, receiver) = tokio::sync::mpsc::unbounded_channel();
    (ChordTextEvents { texts }, receiver)
}

pub fn attach_text_delivery<F>(
    context: &MainContext,
    mut receiver: tokio::sync::mpsc::UnboundedReceiver<String>,
    on_text: F,
) where
    F: Fn(String) + 'static,
{
    context.spawn_local(async move {
        while let Some(text) = receiver.recv().await {
            on_text(text);
        }
    });
}

#[cfg(test)]
#[path = "events_tests.rs"]
mod tests;
