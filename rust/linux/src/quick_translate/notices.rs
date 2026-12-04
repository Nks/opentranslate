use std::rc::Rc;

use gtk::prelude::*;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use super::machine::ChordNotice;
use crate::controller::TranslatorApp;
use crate::copy;

pub(crate) type NoticeSender = UnboundedSender<ChordNotice>;
pub(crate) type NoticeReceiver = UnboundedReceiver<ChordNotice>;

pub(crate) fn notice_channel() -> (NoticeSender, NoticeReceiver) {
    unbounded_channel()
}

pub(crate) fn attach_chord_notice(
    context: &glib::MainContext,
    mut receiver: NoticeReceiver,
    translator: &Rc<TranslatorApp>,
) {
    let translator_weak = Rc::downgrade(translator);
    context.spawn_local(async move {
        while let Some(notice) = receiver.recv().await {
            if let Some(translator) = translator_weak.upgrade() {
                show_chord_notice(&translator.widgets.window, &notice);
            }
        }
    });
}

fn show_chord_notice(parent: &gtk::ApplicationWindow, notice: &ChordNotice) {
    let dialog = gtk::MessageDialog::builder().build();
    dialog.set_title(Some(notice.title));
    dialog.set_message_type(gtk::MessageType::Warning);
    dialog.set_transient_for(Some(parent));
    dialog.set_modal(true);
    dialog.set_text(Some(notice.title));
    dialog.set_secondary_text(Some(&format!("{}\n\n{}", notice.message, notice.detail)));
    let ok = gtk::Button::builder().label(copy::DIALOG_OK_LABEL).build();
    dialog.add_action_widget(&ok, gtk::ResponseType::Accept);
    dialog.connect_response(move |dialog, _response| {
        dialog.destroy();
    });
    dialog.show();
}

#[cfg(test)]
mod tests {
    use crate::copy;

    #[test]
    fn not_applied_notice_carries_the_title_and_message() {
        assert_eq!(
            copy::QT_NOT_APPLIED_TITLE,
            "Quick Translate shortcut not applied"
        );
        assert_eq!(
            copy::QT_NOT_APPLIED_MESSAGE,
            "The new quick-translate shortcut could not be registered"
        );
    }

    #[test]
    fn unavailable_notice_carries_the_title_message_and_detail() {
        assert_eq!(copy::QT_UNAVAILABLE_TITLE, "Quick Translate unavailable");
        assert_eq!(
            copy::QT_UNAVAILABLE_MESSAGE,
            "Quick translate shortcut could not be registered"
        );
        assert_eq!(
            copy::QT_UNAVAILABLE_DETAIL,
            "Could not start the global key observer. The quick-translate shortcut will be unavailable until the app is restarted."
        );
    }

    #[test]
    fn not_applied_detail_names_the_previous_shortcut_and_reason() {
        assert_eq!(
            copy::qt_not_applied_detail("Ctrl+C+C", "some reason"),
            "The previous shortcut \"Ctrl+C+C\" remains active.\n\nDetails: some reason"
        );
    }
}
