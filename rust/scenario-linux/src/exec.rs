use std::future::Future;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{Map, Value};

use crate::appctl::App;
use crate::coreconfig;
use crate::scenario::{Scenario, Step};
use crate::timeouts;
use crate::tree::Tree;

pub const MAIN_WINDOW_TITLE: &str = "OpenTranslate Desktop";
pub const HISTORY_WINDOW_TITLE: &str = "History";
pub const HISTORY_OPEN_BUTTON: &str = "History";
pub const FAKE_ORIGIN_TOKEN: &str = "<fake>";

#[must_use]
pub fn with_fake_origin(text: &str, fake_origin: &str) -> String {
    text.replace(FAKE_ORIGIN_TOKEN, fake_origin)
}

pub fn rewrite_provider_payload(
    payload: &Map<String, Value>,
    fake_origin: &str,
) -> Result<Map<String, Value>, String> {
    let serialized = Value::Object(payload.clone()).to_string();
    let patched_text = with_fake_origin(&serialized, fake_origin);
    let Ok(Value::Object(mut patched)) = serde_json::from_str::<Value>(&patched_text) else {
        return Err(
            "configure-provider: substituting the fake origin left a payload that is not a JSON object"
                .to_owned(),
        );
    };
    if let Some(Value::Object(providers_map)) = patched.get_mut("providers")
        && let Some(Value::Object(libre_map)) = providers_map.get_mut("libretranslate")
    {
        libre_map.insert("endpoint".to_owned(), Value::String(fake_origin.to_owned()));
    }
    Ok(patched)
}

pub struct Session {
    pub tree: Tree,
    pub fake_origin: String,
    pub scenario: Scenario,
    pub app_bin: PathBuf,
    pub xdg_dir: PathBuf,
    pub display: String,
    pub fixture_source_dir: Option<PathBuf>,
    pub app: Option<App>,
}

impl Session {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        tree: Tree,
        fake_origin: String,
        scenario: Scenario,
        app_bin: PathBuf,
        xdg_dir: PathBuf,
        display: String,
        fixture_source_dir: Option<PathBuf>,
    ) -> Self {
        Self {
            tree,
            fake_origin,
            scenario,
            app_bin,
            xdg_dir,
            display,
            fixture_source_dir,
            app: None,
        }
    }

    pub async fn teardown(&mut self) {
        if let Some(mut app) = self.app.take() {
            app.close().await;
        }
    }

    pub fn resolved(&self, text: &str) -> String {
        with_fake_origin(text, &self.fake_origin)
    }

    pub async fn retry<T, F, Fut>(&self, budget: Duration, attempt: F) -> Result<T, String>
    where
        F: Fn() -> Fut,
        Fut: Future<Output = Result<Option<T>, String>>,
    {
        let deadline = tokio::time::Instant::now() + budget;
        let mut last_error = String::new();
        loop {
            match attempt().await {
                Ok(Some(value)) => return Ok(value),
                Ok(None) => {}
                Err(error) => last_error = error,
            }
            if tokio::time::Instant::now() > deadline {
                if last_error.is_empty() {
                    return Err("timed out".to_owned());
                }
                return Err(last_error);
            }
            tokio::time::sleep(timeouts::POLL_INTERVAL).await;
        }
    }

    pub async fn run_step(&mut self, step: Step) -> Result<(), String> {
        match step {
            Step::Launch { fresh } => self.launch(fresh).await,
            Step::Restart => self.restart().await,
            Step::ConfigureProvider { payload } => self.configure_provider(&payload).await,
            Step::Type { into, text } => self.type_text(&into, &text).await,
            Step::Press { target } => self.press_target(&target).await,
            Step::Select { target, option } => self.select_option(&target, &option).await,
            Step::WaitFor { wait } => self.wait_for(&wait).await,
            Step::ExpectText { target, text } => self.expect_text(target.as_ref(), &text).await,
            Step::ExpectValue { target, value } => self.expect_value(&target, &value).await,
            Step::ExpectEnabled {
                target,
                enabled,
                reason,
            } => self.expect_enabled(&target, enabled, &reason).await,
            Step::ExpectAbsent { target } => self.expect_absent(&target).await,
            Step::ExpectHistoryRows { count } => self.expect_history_rows(count).await,
            Step::SwitchProvider { id } => self.switch_provider(&id).await,
            Step::PressKey { key, modifiers } => self.press_key_step(&key, &modifiers).await,
            Step::ClipboardSet { .. } => Err(
                "runner gap: clipboard-set is not implemented in the Linux first slice".to_owned(),
            ),
            Step::PickFile { fixture } => self.pick_file(&fixture).await,
            Step::ExpectFileExists { name } => self.expect_file_exists(&name).await,
        }
    }

    async fn launch(&mut self, fresh: bool) -> Result<(), String> {
        if !fresh && self.app.is_some() {
            return Ok(());
        }
        self.close_app().await;
        if fresh {
            fresh_dir(&self.xdg_dir)?;
        }
        if !self.scenario.routes.is_empty() {
            coreconfig::apply_settings_patch(
                &self.xdg_dir,
                &coreconfig::endpoint_patch(&self.fake_origin),
            )?;
        }
        self.start_app().await
    }

    async fn restart(&mut self) -> Result<(), String> {
        self.close_app().await;
        self.start_app().await
    }

    async fn start_app(&mut self) -> Result<(), String> {
        coreconfig::ensure_app_dir(&self.xdg_dir)?;
        let app = App::spawn(&self.app_bin, &self.xdg_dir, &self.display)?;
        self.app = Some(app);
        self.tree.poll_window(MAIN_WINDOW_TITLE).await?;
        self.tree.ensure_visibility_rule().await;
        Ok(())
    }

    async fn press_key_step(&self, key: &str, modifiers: &[String]) -> Result<(), String> {
        crate::keyboard::press_key_combo(self.tree.bus(), key, modifiers).await?;
        tokio::time::sleep(timeouts::PRESS_SETTLE).await;
        Ok(())
    }

    pub async fn close_app(&mut self) {
        if let Some(mut app) = self.app.take() {
            app.close().await;
        }
    }

    pub fn app_death_note(&mut self) -> String {
        let Some(app) = self.app.as_mut() else {
            return String::new();
        };
        match app.poll_exit() {
            Some(Ok(status)) => format!("; app process exited with {status}"),
            Some(Err(error)) => format!("; app process wait failed: {error}"),
            None => String::new(),
        }
    }

    async fn configure_provider(
        &mut self,
        payload: &serde_json::Map<String, serde_json::Value>,
    ) -> Result<(), String> {
        let patched = rewrite_provider_payload(payload, &self.fake_origin)?;
        coreconfig::apply_settings_patch(&self.xdg_dir, &patched)?;
        if self.app.is_some() {
            self.restart().await?;
        }
        Ok(())
    }

    pub async fn debug_dump(&self) -> String {
        let mut parts = Vec::new();
        match self.app_root().await {
            Some(root) => parts.push(format!("tree:\n{}", self.tree.dump(&root).await.join("\n"))),
            None => parts.push("tree: no application node".to_owned()),
        }
        if let Some(app) = &self.app {
            parts.push(format!("app stderr:\n{}", app.stderr_tail()));
        }
        parts.join("\n")
    }
}

pub fn fresh_dir(path: &Path) -> Result<(), String> {
    if path.exists() {
        std::fs::remove_dir_all(path).map_err(|error| format!("fresh dir: {error}"))?;
    }
    std::fs::create_dir_all(path).map_err(|error| format!("fresh dir: {error}"))
}

#[cfg(test)]
mod tests {
    use super::{rewrite_provider_payload, with_fake_origin};
    use serde_json::{Map, json};

    fn object(text: &str) -> Map<String, serde_json::Value> {
        serde_json::from_str(text).expect("object")
    }

    #[test]
    fn rewrites_the_libretranslate_endpoint_and_the_fake_token() {
        let payload = object(
            r#"{ "providers": { "libretranslate": { "enabled": true, "endpoint": "http://<fake>" } } }"#,
        );
        let rewritten =
            rewrite_provider_payload(&payload, "http://127.0.0.1:9999").expect("object");
        assert_eq!(
            rewritten["providers"]["libretranslate"]["endpoint"],
            json!("http://127.0.0.1:9999")
        );
        assert_eq!(
            rewritten["providers"]["libretranslate"]["enabled"],
            json!(true)
        );
    }

    #[test]
    fn leaves_a_payload_without_providers_unchanged() {
        let payload = object(r#"{ "app": { "debounceMs": 400 } }"#);
        let rewritten = rewrite_provider_payload(&payload, "http://127.0.0.1:1").expect("object");
        assert_eq!(rewritten["app"]["debounceMs"], json!(400));
        assert!(!rewritten.contains_key("providers"));
    }

    #[test]
    fn reports_an_error_when_the_substitution_breaks_the_json_shape() {
        let payload = object(r#"{ "providers": { "libretranslate": { "endpoint": "<fake>" } } }"#);
        let broken = rewrite_provider_payload(&payload, "http://x:1\"}");
        assert!(
            broken.is_err(),
            "a broken substitution must surface, not be dropped"
        );
    }

    #[test]
    fn replaces_the_fake_token_in_scenario_text() {
        assert_eq!(
            with_fake_origin("at <fake> now", "http://x:1"),
            "at http://x:1 now"
        );
    }
}
