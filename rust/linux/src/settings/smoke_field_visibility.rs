#[cfg(test)]
mod field_visibility_smoke {
    use std::path::Path;
    use std::rc::Rc;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use glib::timeout_add_local_once;
    use gtk::prelude::*;
    use libadwaita::prelude::*;

    use crate::atspi_visible::{
        VisibleNode, check_absent, check_present, dump_named, first_visible, walk_visible_nodes,
    };
    use crate::bridge::AsyncBridge;
    use crate::controller::TranslatorApp;
    use crate::settings::SettingsWindow;
    use crate::settings::copy;
    use crate::settings::widgets::FieldControls;
    use crate::smoke_bus;
    use crate::smoke_support::{
        SmokeLog, build_core, pump_for, settle, smoke_data_dir, toast_present,
    };

    const SMOKE_ENV: &str = "OPENTRANSLATE_SMOKE_DISPLAY";
    const SMOKE_APP_NAME: &str = "opentranslate-linux-smoke-field-vis";
    const EDITION_LABEL: &str = "API edition";
    const CREDENTIALS_LABEL: &str = "Service account credentials (JSON file)";
    const TEST_BUTTON_LABEL: &str = "Test Google Cloud Translation connection";
    const AUTH_MODE_KEY: &str = "authMode";
    const EDITION_KEY: &str = "edition";
    const CREDENTIALS_KEY: &str = "credentialsJsonPath";
    const SERVICE_ACCOUNT_INDEX: u32 = 0;
    const API_KEY_INDEX: u32 = 1;
    const ROUNDS: u32 = 3;
    const WALK_TIMEOUT: Duration = Duration::from_secs(20);
    const WALK_BOUND: Duration = Duration::from_secs(30);
    const STEP_BOUND: Duration = Duration::from_secs(25);
    const MAPPER_SETTLE: Duration = Duration::from_millis(400);
    const TOAST_APPEAR_BOUND: Duration = Duration::from_millis(2_200);
    const TOAST_GONE_BOUND: Duration = Duration::from_secs(4);
    const MIN_TOAST_LIFETIME: Duration = Duration::from_millis(1_500);
    const GIVE_UP_BOUND: Duration = Duration::from_secs(240);

    #[test]
    fn dependent_google_rows_hide_and_show_again_over_atspi() {
        if std::env::var(SMOKE_ENV).is_err() {
            return;
        }
        match smoke_bus::private_session_bus() {
            Ok(bus) => {
                eprintln!("field-visibility smoke runs on the private session bus {bus}");
            }
            Err(reason) => {
                eprintln!("field-visibility smoke refuses to run: {reason}");
                return;
            }
        }
        let data_dir = smoke_data_dir("field-vis");
        let log = Rc::new(SmokeLog::default());
        let application = libadwaita::Application::new(
            Some("com.opentranslate.desktop.smoke.field-vis"),
            gtk::gio::ApplicationFlags::NON_UNIQUE,
        );
        {
            let log = Rc::clone(&log);
            let data_dir = data_dir.clone();
            application.connect_activate(move |app| {
                run_steps(app, &log, &data_dir);
            });
        }
        let _ignored = application.run_with_args(&[SMOKE_APP_NAME]);
        let problems = log.problems();
        let _ignored = std::fs::remove_dir_all(&data_dir);
        assert!(
            problems.is_empty(),
            "field-visibility smoke problems: {problems:?}"
        );
    }

    fn run_steps(app: &libadwaita::Application, log: &Rc<SmokeLog>, data_dir: &Path) {
        let Some(core) = build_core(log, data_dir) else {
            app.quit();
            return;
        };
        let bridge = match AsyncBridge::new(&glib::MainContext::default()) {
            Ok(bridge) => Rc::new(bridge),
            Err(message) => {
                log.check(false, &format!("smoke async bridge failed: {message}"));
                app.quit();
                return;
            }
        };
        let translator = TranslatorApp::new(Arc::clone(&core), Rc::clone(&bridge), app);
        translator.boot();
        let tray = Arc::new(crate::tray::TrayState::new());
        let settings = SettingsWindow::new(
            Arc::clone(&core),
            Rc::clone(&bridge),
            translator,
            None,
            tray,
            Arc::new(std::sync::atomic::AtomicBool::new(false)),
        );
        settings.wire_signals();
        settings.show();
        settings
            .widgets
            .window
            .set_visible_page(&settings.widgets.providers_page);
        let app_deadline = app.clone();
        timeout_add_local_once(GIVE_UP_BOUND, move || {
            app_deadline.quit();
        });
        let Some((auth, edition_row, credentials_row)) = field_rows(&settings) else {
            log.check(
                false,
                "the google auth, edition or credentials row is missing",
            );
            app.quit();
            return;
        };
        let context = glib::MainContext::default();
        pump_for(&context, MAPPER_SETTLE);
        let Some(nodes) = walk(log, &context) else {
            app.quit();
            return;
        };
        log.check(
            first_visible(&nodes, TEST_BUTTON_LABEL).is_some(),
            "the visibility filter reports no shown Test button",
        );
        dump_named(&nodes, EDITION_LABEL, "before the first switch");
        dump_named(&nodes, CREDENTIALS_LABEL, "before the first switch");
        if first_visible(&nodes, EDITION_LABEL).is_none()
            || first_visible(&nodes, CREDENTIALS_LABEL).is_none()
        {
            log.check(
                false,
                "a dependent row was not shown before the first switch",
            );
            app.quit();
            return;
        }
        for round in 1..=ROUNDS {
            let switched = switch_to_api_key(
                log,
                &context,
                &settings,
                &auth,
                &edition_row,
                &credentials_row,
                round,
            );
            if !switched {
                app.quit();
                return;
            }
            auth.set_selected(SERVICE_ACCOUNT_INDEX);
            let shown = settle(&context, STEP_BOUND, || edition_row.is_visible());
            if !shown {
                log.check(
                    false,
                    &format!("round {round}: the edition row never came back"),
                );
            }
            pump_for(&context, MAPPER_SETTLE);
            if let Some(nodes) = walk(log, &context) {
                let when = format!("round {round} after the switch back");
                check_present(log, &nodes, EDITION_LABEL, &when);
                check_present(log, &nodes, CREDENTIALS_LABEL, &when);
            }
        }
        app.quit();
    }

    fn switch_to_api_key(
        log: &Rc<SmokeLog>,
        context: &glib::MainContext,
        settings: &SettingsWindow,
        auth: &libadwaita::ComboRow,
        edition_row: &libadwaita::ComboRow,
        credentials_row: &libadwaita::ActionRow,
        round: u32,
    ) -> bool {
        auth.set_selected(API_KEY_INDEX);
        let hidden = settle(context, STEP_BOUND, || {
            !edition_row.is_visible() && !credentials_row.is_visible()
        });
        if !hidden {
            log.check(
                false,
                &format!(
                    "round {round}: edition visible {} credentials visible {} after the api-key switch",
                    edition_row.is_visible(),
                    credentials_row.is_visible()
                ),
            );
            return false;
        }
        if round == 1 {
            check_saved_toast_lifecycle(log, settings, context);
        }
        pump_for(context, MAPPER_SETTLE);
        if let Some(nodes) = walk(log, context) {
            let when = format!("round {round} after the api-key switch");
            check_absent(log, &nodes, EDITION_LABEL, &when);
            check_absent(log, &nodes, CREDENTIALS_LABEL, &when);
        }
        true
    }

    fn field_rows(
        settings: &SettingsWindow,
    ) -> Option<(
        libadwaita::ComboRow,
        libadwaita::ComboRow,
        libadwaita::ActionRow,
    )> {
        let controls = settings
            .widgets
            .providers
            .iter()
            .find(|controls| controls.id == "google")?;
        let combo_for = |key: &str| {
            controls
                .fields
                .iter()
                .find(|field| field.field_key == key)
                .and_then(|field| match &field.controls {
                    FieldControls::Combo { combo, .. } => Some(combo.clone()),
                    _ => None,
                })
        };
        let auth = combo_for(AUTH_MODE_KEY)?;
        let edition = combo_for(EDITION_KEY)?;
        let credentials = controls
            .fields
            .iter()
            .find(|field| field.field_key == CREDENTIALS_KEY)
            .and_then(|field| match &field.controls {
                FieldControls::FilePath { row, .. } => Some(row.clone()),
                _ => None,
            })?;
        Some((auth, edition, credentials))
    }

    fn walk(log: &Rc<SmokeLog>, context: &glib::MainContext) -> Option<Vec<VisibleNode>> {
        walk_visible_nodes(
            context,
            log,
            SMOKE_APP_NAME,
            copy::SETTINGS_TITLE,
            WALK_TIMEOUT,
            WALK_BOUND,
        )
    }

    fn check_saved_toast_lifecycle(
        log: &Rc<SmokeLog>,
        settings: &SettingsWindow,
        context: &glib::MainContext,
    ) {
        let saved_shown = || toast_present(&settings.widgets.window, copy::SAVED);
        let shown = settle(context, TOAST_APPEAR_BOUND, saved_shown);
        log.check(
            shown,
            "the save shows the Saved message that settings-08 ends with",
        );
        if !shown {
            return;
        }
        let appeared_at = Instant::now();
        let gone = settle(context, TOAST_GONE_BOUND, || !saved_shown());
        let lifetime = appeared_at.elapsed();
        log.check(
            gone,
            "the Saved message leaves the toast stack within its bound",
        );
        log.check(
            lifetime >= MIN_TOAST_LIFETIME,
            "the Saved message keeps Electron's 2000 ms save-message ttl",
        );
    }
}
