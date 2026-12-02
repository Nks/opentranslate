use std::future::Future;
use std::path::{Path, PathBuf};
use std::time::Duration;

use atspi::proxy::accessible::AccessibleProxy;

use crate::appctl::App;
use crate::binding::{Binding, with_fake_origin};
use crate::coreconfig;
use crate::difference::RecordedDifference;
use crate::scenario::{Scenario, Step, StepTarget};
use crate::timeouts;
use crate::tree::Tree;

pub const MAIN_WINDOW_TITLE: &str = "OpenTranslate Desktop";
pub const HISTORY_WINDOW_TITLE: &str = "History";
pub const HISTORY_ROWS_NAME: &str = "Reopen in editor";
pub const HISTORY_OPEN_BUTTON: &str = "History";

const ROLE_ALIASES: &[(&str, &[&str])] = &[
    ("button", &["button", "push button"]),
    ("textbox", &["text", "entry"]),
    ("combobox", &["combo box"]),
    ("option", &["list item", "label", "cell", "menu item"]),
    ("heading", &["heading"]),
    ("text", &["label", "static"]),
    ("link", &["link"]),
    ("spinbutton", &["spin button"]),
];

#[must_use]
pub fn alias_roles(scenario_role: &str) -> Vec<String> {
    ROLE_ALIASES
        .iter()
        .find(|(role, _)| *role == scenario_role)
        .map_or_else(
            || vec![scenario_role.to_owned()],
            |(_, aliases)| aliases.iter().map(|role| (*role).to_owned()).collect(),
        )
}

pub struct Session {
    pub tree: Tree,
    pub binding: Binding,
    pub fake_origin: String,
    pub scenario: Scenario,
    pub app_bin: PathBuf,
    pub xdg_dir: PathBuf,
    pub display: String,
    pub app: Option<App>,
}

impl Session {
    pub fn new(
        tree: Tree,
        binding: Binding,
        fake_origin: String,
        scenario: Scenario,
        app_bin: PathBuf,
        xdg_dir: PathBuf,
        display: String,
    ) -> Self {
        Self {
            tree,
            binding,
            fake_origin,
            scenario,
            app_bin,
            xdg_dir,
            display,
            app: None,
        }
    }

    pub async fn teardown(&mut self) {
        if let Some(mut app) = self.app.take() {
            app.close().await;
        }
    }

    pub fn resolved(&self, text: &str) -> String {
        with_fake_origin(&self.binding.resolve_text(text), &self.fake_origin)
    }

    #[must_use]
    pub fn recorded_difference(&self, step: u64) -> Option<RecordedDifference> {
        self.binding
            .difference_for(&self.scenario.id, step)
            .cloned()
    }

    pub fn target_roles(&self, target: &StepTarget) -> Vec<String> {
        let mapped = self.binding.resolve_target(target);
        if mapped.role != target.role || mapped.name != target.name {
            return vec![mapped.role];
        }
        alias_roles(&target.role)
    }

    pub fn target_name(&self, target: &StepTarget) -> String {
        let mapped = self.binding.resolve_target(target);
        self.resolved(&mapped.name)
    }

    pub async fn window(&self) -> Option<AccessibleProxy<'static>> {
        self.tree.find_window(MAIN_WINDOW_TITLE).await
    }

    pub async fn app_root(&self) -> Option<AccessibleProxy<'static>> {
        self.tree.app_proxies().await.first().cloned()
    }

    pub async fn locate(
        &self,
        root: &AccessibleProxy<'static>,
        roles: &[String],
        name: &str,
    ) -> Option<AccessibleProxy<'static>> {
        for role in roles {
            if let Some(node) = self
                .tree
                .find_named(root, role, name)
                .await
                .first()
                .cloned()
            {
                return Some(node);
            }
        }
        None
    }

    pub async fn locate_target(&self, target: &StepTarget) -> Option<AccessibleProxy<'static>> {
        let root = self.window().await?;
        let roles = self.target_roles(target);
        let name = self.target_name(target);
        self.locate(&root, &roles, &name).await
    }

    pub async fn locate_target_visible(
        &self,
        target: &StepTarget,
    ) -> Option<AccessibleProxy<'static>> {
        let root = self.window().await?;
        let roles = self.target_roles(target);
        let name = self.target_name(target);
        for role in &roles {
            if let Some(node) = self
                .tree
                .find_named_visible(&root, role, &name)
                .await
                .first()
                .cloned()
            {
                return Some(node);
            }
        }
        None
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
            Step::SwitchProvider { id } => Err(format!(
                "runner gap: switch-provider({id}) has no live channel on Linux in the first slice"
            )),
            Step::PressKey { key, .. } => Err(format!(
                "runner gap: press-key({key}) is not implemented in the Linux first slice"
            )),
            Step::ClipboardSet { .. } => Err(
                "runner gap: clipboard-set is not implemented in the Linux first slice".to_owned(),
            ),
            Step::PickFile { .. } => {
                Err("runner gap: pick-file is not implemented in the Linux first slice".to_owned())
            }
            Step::ExpectFileExists { .. } => Err(
                "runner gap: expect-file-exists is not implemented in the Linux first slice"
                    .to_owned(),
            ),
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
        let app = App::spawn(&self.app_bin, &self.xdg_dir, &self.display)?;
        self.app = Some(app);
        self.tree.poll_window(MAIN_WINDOW_TITLE).await?;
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
        let patched = crate::binding::rewrite_provider_payload(payload, &self.fake_origin);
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
