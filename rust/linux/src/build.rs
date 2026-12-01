use gtk::prelude::*;
use gtk::{
    Align, Box, Image, Label, Overlay, PolicyType, ScrolledWindow, Separator, Spinner, TextView,
    WrapMode,
};
use libadwaita::prelude::*;

use crate::a11y::{named_button, named_icon_button, named_text_view};
use crate::copy;
use crate::picker::Picker;
use crate::status_bar::build_status_bar;
use crate::widgets::{
    BannerWidgets, EmptyProviderWidgets, HeaderWidgets, InputWidgets, OutputWidgets,
    TranslatorWidgets,
};

const ICON_SWAP: &str = "object-flip-horizontal-symbolic";
const ICON_EMPTY: &str = "network-offline-symbolic";
const ICON_WARNING: &str = "dialog-warning-symbolic";

pub fn build_window(application: &libadwaita::Application) -> TranslatorWidgets {
    let window = libadwaita::ApplicationWindow::new(application);
    window.set_title(Some(copy::WINDOW_TITLE));
    window.set_default_size(1100, 720);
    window.set_size_request(800, 560);
    let (header, bar) = build_header();
    window.set_titlebar(Some(&bar));
    let input = build_input();
    let output = build_output();
    let panes = Box::new(gtk::Orientation::Horizontal, 0);
    panes.set_vexpand(true);
    panes.append(&input.container);
    panes.append(&Separator::new(gtk::Orientation::Vertical));
    panes.append(&output.container);
    let empty = build_empty_provider();
    let banner = build_banner();
    let status = build_status_bar();
    let content = Box::new(gtk::Orientation::Vertical, 0);
    content.append(&panes);
    content.append(&empty.container);
    content.append(&banner.container);
    content.append(&status.container);
    let toasts = libadwaita::ToastOverlay::new();
    toasts.set_child(Some(&content));
    window.set_content(Some(&toasts));
    TranslatorWidgets {
        window,
        toasts,
        header,
        panes,
        input: input.widgets,
        output: output.widgets,
        empty,
        banner,
        status,
    }
}

fn build_header() -> (HeaderWidgets, libadwaita::HeaderBar) {
    let bar = libadwaita::HeaderBar::new();
    let provider = Picker::plain(copy::PROVIDER_LABEL);
    let source = Picker::searchable(copy::SOURCE_LABEL, copy::SEARCH_PLACEHOLDER);
    let swap = named_icon_button(ICON_SWAP, copy::SWAP_LABEL);
    let target = Picker::searchable(copy::TARGET_LABEL, copy::SEARCH_PLACEHOLDER);
    let history = named_button(copy::NAV_HISTORY_LABEL, copy::NAV_HISTORY_ACCESSIBLE);
    let documents = named_button(copy::NAV_DOCUMENTS_LABEL, copy::NAV_DOCUMENTS_ACCESSIBLE);
    let settings = named_button(copy::NAV_SETTINGS_LABEL, copy::NAV_SETTINGS_ACCESSIBLE);
    for button in [&history, &documents, &settings] {
        button.add_css_class("flat");
    }
    bar.pack_start(&provider.button);
    bar.pack_start(&source.button);
    bar.pack_start(&swap);
    bar.pack_start(&target.button);
    bar.pack_end(&settings);
    bar.pack_end(&documents);
    bar.pack_end(&history);
    (
        HeaderWidgets {
            provider,
            source,
            swap,
            target,
            history,
            documents,
            settings,
        },
        bar,
    )
}

struct BuiltPane<W> {
    widgets: W,
    container: Box,
}

fn pane_overlay(view: &TextView, placeholder: &Label, extra: Option<&Spinner>) -> Box {
    view.set_wrap_mode(WrapMode::WordChar);
    view.set_top_margin(4);
    let scrolled = ScrolledWindow::new();
    scrolled.set_policy(PolicyType::Never, PolicyType::Automatic);
    scrolled.set_child(Some(view));
    let overlay = Overlay::new();
    overlay.set_child(Some(&scrolled));
    overlay.set_vexpand(true);
    overlay.set_hexpand(true);
    placeholder.set_halign(Align::Start);
    placeholder.set_valign(Align::Start);
    placeholder.set_margin_start(4);
    placeholder.set_margin_top(4);
    placeholder.set_can_target(false);
    placeholder.add_css_class("dim-label");
    overlay.add_overlay(placeholder);
    if let Some(spinner) = extra {
        spinner.set_halign(Align::Center);
        spinner.set_valign(Align::Center);
        spinner.set_can_target(false);
        overlay.add_overlay(spinner);
    }
    let container = Box::new(gtk::Orientation::Vertical, 0);
    container.set_vexpand(true);
    container.set_hexpand(true);
    container.set_margin_start(16);
    container.set_margin_end(16);
    container.set_margin_top(16);
    container.append(&overlay);
    container
}

fn pane_footer() -> Box {
    let footer = Box::new(gtk::Orientation::Horizontal, 0);
    footer.set_margin_top(8);
    footer.set_margin_bottom(12);
    footer.set_margin_start(4);
    footer
}

fn build_input() -> BuiltPane<InputWidgets> {
    let view = named_text_view(copy::SOURCE_TEXT_LABEL);
    view.set_editable(true);
    let placeholder = Label::new(None);
    let container = pane_overlay(&view, &placeholder, None);
    let footer_row = pane_footer();
    let char_count = Label::new(Some(&copy::characters_label(0)));
    char_count.set_hexpand(true);
    char_count.set_halign(Align::Start);
    char_count.add_css_class("dim-label");
    char_count.add_css_class("caption");
    let clear = named_button(copy::CLEAR_LABEL, copy::CLEAR_ACCESSIBLE);
    clear.add_css_class("flat");
    footer_row.append(&char_count);
    footer_row.append(&clear);
    container.append(&footer_row);
    BuiltPane {
        widgets: InputWidgets {
            view,
            placeholder,
            char_count,
            clear,
        },
        container,
    }
}

fn build_output() -> BuiltPane<OutputWidgets> {
    let view = named_text_view(copy::OUTPUT_TEXT_LABEL);
    view.set_editable(false);
    view.set_cursor_visible(false);
    let placeholder = Label::new(None);
    let spinner = Spinner::new();
    let container = pane_overlay(&view, &placeholder, Some(&spinner));
    let footer_row = pane_footer();
    let provider_badge = Label::new(None);
    provider_badge.set_hexpand(true);
    provider_badge.set_halign(Align::Start);
    provider_badge.add_css_class("dim-label");
    provider_badge.add_css_class("caption");
    let copy_button = named_button(copy::COPY_LABEL, copy::COPY_TRANSLATION_LABEL);
    copy_button.add_css_class("flat");
    let copied_button = named_button(copy::COPIED_LABEL, copy::COPIED_TRANSLATION_ACCESSIBLE);
    copied_button.add_css_class("flat");
    copied_button.set_visible(false);
    footer_row.append(&provider_badge);
    footer_row.append(&copy_button);
    footer_row.append(&copied_button);
    container.append(&footer_row);
    BuiltPane {
        widgets: OutputWidgets {
            view,
            placeholder,
            spinner,
            provider_badge,
            copy: copy_button,
            copied: copied_button,
        },
        container,
    }
}

fn build_empty_provider() -> EmptyProviderWidgets {
    let container = Box::new(gtk::Orientation::Vertical, 16);
    container.set_vexpand(true);
    container.set_halign(Align::Center);
    container.set_valign(Align::Center);
    container.set_margin_top(32);
    container.set_margin_bottom(32);
    let icon = Image::from_icon_name(ICON_EMPTY);
    icon.add_css_class("dim-label");
    let heading = Label::new(Some(copy::EMPTY_HEADING));
    heading.add_css_class("title-4");
    let body = Label::new(Some(copy::EMPTY_BODY));
    body.set_wrap(true);
    body.set_justify(gtk::Justification::Center);
    body.set_max_width_chars(48);
    body.add_css_class("dim-label");
    let open_settings = named_button(copy::OPEN_SETTINGS_LABEL, copy::OPEN_SETTINGS_ACCESSIBLE);
    open_settings.set_halign(Align::Center);
    container.append(&icon);
    container.append(&heading);
    container.append(&body);
    container.append(&open_settings);
    EmptyProviderWidgets {
        container,
        open_settings,
    }
}

pub(crate) fn build_banner() -> BannerWidgets {
    let container = Box::new(gtk::Orientation::Horizontal, 8);
    container.set_margin_start(16);
    container.set_margin_end(16);
    container.set_margin_top(8);
    container.set_margin_bottom(8);
    let warning = Image::from_icon_name(ICON_WARNING);
    warning.set_valign(Align::Start);
    warning.add_css_class("error");
    let text = Label::new(None);
    text.set_wrap(true);
    text.set_selectable(true);
    text.set_hexpand(true);
    text.set_halign(Align::Start);
    text.set_xalign(0.0);
    text.add_css_class("error");
    text.add_css_class("monospace");
    let dismiss = named_button(copy::DISMISS_LABEL, copy::DISMISS_ACCESSIBLE);
    dismiss.add_css_class("flat");
    container.append(&warning);
    container.append(&text);
    container.append(&dismiss);
    BannerWidgets {
        container,
        text,
        dismiss,
    }
}
