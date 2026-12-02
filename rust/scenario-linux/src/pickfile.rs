use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use atspi::State;
use atspi::proxy::accessible::AccessibleProxy;

use crate::exec::{HISTORY_WINDOW_TITLE, MAIN_WINDOW_TITLE, Session};
use crate::node;
use crate::scenario::StepTarget;
use crate::timeouts;
use crate::tree;

pub const BROWSE_BUTTON_NAME: &str = "Browse…";

#[must_use]
pub fn fixture_is_safe(fixture: &str) -> bool {
    !fixture.is_empty()
        && !fixture.contains('/')
        && !fixture.contains('\\')
        && fixture != "."
        && fixture != ".."
        && !fixture.starts_with('.')
}

fn create_stage_dir(stage_dir: &Path) -> std::io::Result<()> {
    match crate::rundir::create_private_dir(stage_dir) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => Ok(()),
        Err(error) => Err(error),
    }
}

pub fn stage_fixture(source_dir: &Path, stage_dir: &Path, fixture: &str) -> Result<String, String> {
    if !fixture_is_safe(fixture) {
        return Err(format!("pick-file: unsafe fixture name {fixture:?}"));
    }
    create_stage_dir(stage_dir).map_err(|error| format!("pick-file: stage dir: {error}"))?;
    let staged = stage_dir.join(fixture);
    if !staged.exists() {
        let source = source_dir.join(fixture);
        std::fs::copy(&source, &staged)
            .map_err(|error| format!("pick-file: cannot stage {}: {error}", source.display()))?;
    }
    std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o600))
        .map_err(|error| format!("pick-file: tighten staged file: {error}"))?;
    Ok(staged.to_string_lossy().into_owned())
}

async fn focused_editable_in(
    root: &AccessibleProxy<'static>,
    bus: &'static atspi::zbus::Connection,
) -> Option<AccessibleProxy<'static>> {
    let mut stack = vec![root.clone()];
    let mut visited = 0_usize;
    while let Some(node_proxy) = stack.pop() {
        visited += 1;
        if visited > timeouts::TREE_NODE_LIMIT {
            return None;
        }
        if let Ok(inspected) = tree::inspect(&node_proxy).await
            && inspected
                .interfaces
                .iter()
                .any(|iface| iface == "EditableText")
            && inspected.states.contains(State::Focused)
        {
            return Some(node_proxy);
        }
        stack.extend(node::walk_children(&node_proxy, bus).await);
    }
    None
}

async fn chooser_frame(tree: &tree::Tree) -> Option<AccessibleProxy<'static>> {
    for window in tree.app_windows().await {
        let Ok(inspected) = tree::inspect(&window).await else {
            continue;
        };
        if inspected.role != "dialog" {
            continue;
        }
        if inspected.name == MAIN_WINDOW_TITLE || inspected.name == HISTORY_WINDOW_TITLE {
            continue;
        }
        if inspected.states.contains(State::Showing) {
            return Some(window);
        }
    }
    None
}

impl Session {
    pub async fn pick_file(&self, fixture: &str) -> Result<(), String> {
        let source_dir = self.fixture_source_dir.clone().ok_or_else(|| {
            "runner gap: pick-file has no fixtures directory in the spec".to_owned()
        })?;
        let stage_dir = self
            .xdg_dir
            .parent()
            .map(|lane| lane.join("pick-fixtures"))
            .ok_or_else(|| "pick-file: lane directory unavailable".to_owned())?;
        let staged = stage_fixture(&source_dir, &stage_dir, fixture)?;
        let browse = StepTarget {
            role: "button".to_owned(),
            name: BROWSE_BUTTON_NAME.to_owned(),
        };
        self.press_target(&browse).await?;
        self.retry(timeouts::STEP_TIMEOUT, || async {
            Ok(chooser_frame(&self.tree).await)
        })
        .await?;
        tree::press_key_combo(self.tree.bus(), "/", &[]).await?;
        let entry = self
            .retry(timeouts::STEP_TIMEOUT, || async {
                let Some(frame) = chooser_frame(&self.tree).await else {
                    return Ok(None);
                };
                Ok(focused_editable_in(&frame, self.tree.bus()).await)
            })
            .await?;
        tree::set_editable_text(&entry, &staged).await?;
        tokio::time::sleep(timeouts::PRESS_SETTLE).await;
        tree::press_key(self.tree.bus(), tree::KEY_ENTER).await
    }
}

#[cfg(test)]
mod tests {
    use super::{fixture_is_safe, stage_fixture};
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn fixture_names_reject_paths_and_hidden_names() {
        assert!(fixture_is_safe("not-json.json"));
        assert!(!fixture_is_safe(""));
        assert!(!fixture_is_safe("../secret"));
        assert!(!fixture_is_safe("a/b.json"));
        assert!(!fixture_is_safe(".hidden"));
    }

    #[test]
    fn stage_fixture_copies_the_source_and_is_idempotent() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let base = std::env::temp_dir().join(format!(
            "translator-rn-scenlinux6-pickfile-{}-{nanos}",
            std::process::id()
        ));
        let source = base.join("src");
        let stage = base.join("stage");
        crate::rundir::create_private_dir(&base).expect("base dir");
        crate::rundir::create_private_dir(&source).expect("source dir");
        std::fs::write(source.join("probe.json"), b"{ not json").expect("source file");
        let first = stage_fixture(&source, &stage, "probe.json").expect("staged");
        assert!(std::path::Path::new(&first).exists());
        let second = stage_fixture(&source, &stage, "probe.json").expect("staged again");
        assert_eq!(first, second);
        let mode = std::fs::metadata(&first)
            .expect("metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
        let stage_mode = std::fs::metadata(&stage)
            .expect("stage metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(stage_mode, 0o700);
        std::fs::remove_dir_all(&base).expect("cleanup");
    }
}
