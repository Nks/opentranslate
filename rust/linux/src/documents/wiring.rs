use std::rc::Rc;

use gtk::prelude::*;

use crate::documents::controller::DocumentsWindow;
use crate::documents::state::DroppedItem;
use crate::model::language_rows::AUTO_PAYLOAD;

pub(super) fn wire_documents(window: &Rc<DocumentsWindow>) {
    let this = Rc::clone(window);
    window.widgets.window.connect_close_request(move |_| {
        this.hide_window();
        glib::Propagation::Stop
    });

    let session_for_banner = Rc::clone(&window.main);
    window
        .widgets
        .banner
        .dismiss
        .connect_clicked(move |_| session_for_banner.dismiss_banner());

    let main = Rc::clone(&window.main);
    let session = Rc::clone(&window.session);
    window.widgets.header.provider.on_pick(move |id| {
        let session_for_switch = Rc::clone(&session);
        main.switch_provider_then(
            id,
            Some(Rc::new(move || session_for_switch.provider_changed())),
        );
    });
    let main = Rc::clone(&window.main);
    window.widgets.header.source.on_pick(move |payload| {
        let picked = (payload != AUTO_PAYLOAD).then_some(payload.as_str());
        main.change_source_persist_only(picked);
    });
    let main = Rc::clone(&window.main);
    window
        .widgets
        .header
        .target
        .on_pick(move |payload| main.change_target_persist_only(Some(payload.as_str())));

    let this = Rc::clone(window);
    window
        .widgets
        .drop_zone
        .choose
        .connect_clicked(move |_| this.open_file_picker());
    let this = Rc::clone(window);
    window
        .widgets
        .action
        .button
        .connect_clicked(move |_| this.start_translate());

    let session = Rc::clone(&window.session);
    window
        .widgets
        .result
        .reveal
        .connect_clicked(move |_| session.reveal());
    let this = Rc::clone(window);
    window
        .widgets
        .result
        .copy
        .connect_clicked(move |_| this.copy_path());
    let this = Rc::clone(window);
    window
        .widgets
        .result
        .copied
        .connect_clicked(move |_| this.copy_path());

    let this = Rc::clone(window);
    window
        .widgets
        .error
        .dismiss
        .connect_clicked(move |_| this.dismiss_error());
    let this = Rc::clone(window);
    window
        .widgets
        .error
        .toggle_show
        .connect_clicked(move |_| this.toggle_details());
    let this = Rc::clone(window);
    window
        .widgets
        .error
        .toggle_hide
        .connect_clicked(move |_| this.toggle_details());
    let this = Rc::clone(window);
    window
        .widgets
        .error
        .copy_detail
        .connect_clicked(move |_| this.copy_detail());

    let this = Rc::clone(window);
    window
        .widgets
        .open_settings
        .connect_clicked(move |_| this.open_settings());

    wire_drop_target(window);
    wire_escape(window);
    wire_shortcuts(window);
}

fn wire_shortcuts(window: &Rc<DocumentsWindow>) {
    let close_window = Rc::clone(window);
    crate::shortcuts::Shortcuts::default()
        .with_quit(crate::shortcuts::quit_handler(&window.widgets.window))
        .with_close(Rc::new(move || close_window.hide_window()))
        .install(&window.widgets.window);
}

fn wire_drop_target(window: &Rc<DocumentsWindow>) {
    let target = gtk::DropTarget::new(
        gtk::gdk::FileList::static_type(),
        gtk::gdk::DragAction::COPY | gtk::gdk::DragAction::LINK,
    );
    let session = Rc::clone(&window.session);
    target.connect_drop(move |_target, value, _x, _y| {
        session.drop(dropped_items(value));
        true
    });
    window.widgets.window.add_controller(target);
}

fn dropped_items(value: &glib::Value) -> Vec<DroppedItem> {
    let Ok(files) = value.get::<gtk::gdk::FileList>() else {
        return vec![DroppedItem::NotAFile];
    };
    files
        .files()
        .iter()
        .map(|file| {
            file.path().map_or(DroppedItem::NotAFile, |path| {
                DroppedItem::File(path.to_string_lossy().into_owned())
            })
        })
        .collect()
}

fn wire_escape(window: &Rc<DocumentsWindow>) {
    let controller = gtk::EventControllerKey::new();
    let this = Rc::clone(window);
    controller.connect_key_pressed(move |_controller, key, _code, _modifier| {
        if key == gtk::gdk::Key::Escape && this.session.state.borrow().error.is_some() {
            this.dismiss_error();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    window.widgets.window.add_controller(controller);
}
