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
pub const DOCUMENTS_CHOOSE_BUTTON_NAME: &str = "Choose file";

const STAGE_TREE_DEPTH_LIMIT: usize = 8;
const STAGE_DIR_MODE: u32 = 0o700;

#[must_use]
pub fn fixture_is_safe(fixture: &str) -> bool {
    !fixture.is_empty()
        && !fixture.contains('/')
        && !fixture.contains('\\')
        && fixture != "."
        && fixture != ".."
        && !fixture.starts_with('.')
}

#[must_use]
fn path_is_symlink(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|meta| meta.file_type().is_symlink())
}

fn create_stage_dir(stage_dir: &Path) -> std::io::Result<()> {
    if path_is_symlink(stage_dir) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "stage dir is a symlink",
        ));
    }
    if let Err(error) = crate::rundir::create_private_dir(stage_dir)
        && error.kind() != std::io::ErrorKind::AlreadyExists
    {
        return Err(error);
    }
    let mode = std::fs::metadata(stage_dir)?.permissions().mode() & 0o777;
    if mode != STAGE_DIR_MODE {
        return Err(std::io::Error::new(
            std::io::ErrorKind::PermissionDenied,
            "stage dir is not private",
        ));
    }
    Ok(())
}

fn copy_tree(source: &Path, staged: &Path, depth: usize) -> std::io::Result<()> {
    if depth > STAGE_TREE_DEPTH_LIMIT {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "fixture tree too deep",
        ));
    }
    crate::rundir::create_private_dir(staged)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let target = staged.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "fixture tree contains a symlink",
            ));
        }
        if kind.is_dir() {
            copy_tree(&entry.path(), &target, depth + 1)?;
            continue;
        }
        std::fs::copy(entry.path(), &target)?;
        std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

pub fn stage_fixture(source_dir: &Path, stage_dir: &Path, fixture: &str) -> Result<String, String> {
    if !fixture_is_safe(fixture) {
        return Err(format!("pick-file: unsafe fixture name {fixture:?}"));
    }
    create_stage_dir(stage_dir).map_err(|error| format!("pick-file: stage dir: {error}"))?;
    let staged = stage_dir.join(fixture);
    if path_is_symlink(&staged) {
        return Err(format!("pick-file: staged {fixture:?} is a symlink"));
    }
    if staged.exists() {
        return Ok(staged.to_string_lossy().into_owned());
    }
    let source = source_dir.join(fixture);
    if path_is_symlink(&source) {
        return Err(format!("pick-file: fixture {fixture:?} is a symlink"));
    }
    if source.is_dir() {
        copy_tree(&source, &staged, 1)
            .map_err(|error| format!("pick-file: cannot stage fixture {fixture:?}: {error}"))?;
        return Ok(staged.to_string_lossy().into_owned());
    }
    if source.is_file() {
        std::fs::copy(&source, &staged)
            .map_err(|error| format!("pick-file: cannot stage fixture {fixture:?}: {error}"))?;
        std::fs::set_permissions(&staged, std::fs::Permissions::from_mode(0o600))
            .map_err(|error| format!("pick-file: tighten staged file: {error}"))?;
        return Ok(staged.to_string_lossy().into_owned());
    }
    Ok(staged.to_string_lossy().into_owned())
}

fn staged_file_present(stage_dir: &Path, name: &str) -> bool {
    fixture_is_safe(name) && stage_dir.join(name).exists()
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
        if tree
            .node_is_visible(&inspected, &window)
            .await
            .unwrap_or(false)
        {
            return Some(window);
        }
    }
    None
}

impl Session {
    fn pick_stage_dir(&self) -> Result<std::path::PathBuf, String> {
        self.xdg_dir
            .parent()
            .map(|lane| lane.join("pick-fixtures"))
            .ok_or_else(|| "pick-file: lane directory unavailable".to_owned())
    }

    async fn press_file_button(&self) -> Result<(), String> {
        self.retry(timeouts::STEP_TIMEOUT, || async {
            for name in [DOCUMENTS_CHOOSE_BUTTON_NAME, BROWSE_BUTTON_NAME] {
                let button = StepTarget {
                    role: "button".to_owned(),
                    name: name.to_owned(),
                };
                if let Some(node) = self.locate_target_actionable(&button).await? {
                    tree::press(&node).await?;
                    tokio::time::sleep(timeouts::PRESS_SETTLE).await;
                    return Ok(Some(()));
                }
            }
            Err("pick-file: no visible Choose file or Browse button found".to_owned())
        })
        .await
    }

    pub async fn pick_file(&self, fixture: &str) -> Result<(), String> {
        let source_dir = self.fixture_source_dir.clone().ok_or_else(|| {
            "runner gap: pick-file has no fixtures directory in the spec".to_owned()
        })?;
        let stage_dir = self.pick_stage_dir()?;
        let staged = stage_fixture(&source_dir, &stage_dir, fixture)?;
        self.press_file_button().await?;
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

    pub async fn expect_file_exists(&self, name: &str) -> Result<(), String> {
        let stage_dir = self.pick_stage_dir()?;
        if !fixture_is_safe(name) {
            return Err(format!("expect-file-exists: unsafe file name {name:?}"));
        }
        let outcome = self
            .retry(timeouts::STEP_TIMEOUT, || async {
                Ok(staged_file_present(&stage_dir, name).then_some(()))
            })
            .await;
        match outcome {
            Ok(()) => Ok(()),
            Err(reason) => {
                let present = std::fs::read_dir(&stage_dir).map_or_else(
                    |error| format!("stage dir unreadable: {error}"),
                    |entries| {
                        format!(
                            "stage dir holds {} entries",
                            entries.filter_map(Result::ok).count()
                        )
                    },
                );
                Err(format!(
                    "expect-file-exists {name:?} failed: {reason}; {present}"
                ))
            }
        }
    }
}

#[cfg(test)]
#[path = "pickfile_tests.rs"]
mod tests;
