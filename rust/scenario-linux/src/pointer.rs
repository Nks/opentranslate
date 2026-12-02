use atspi::CoordType;
use atspi::ObjectRefOwned;
use atspi::proxy::accessible::AccessibleProxy;
use atspi::proxy::proxy_ext::ProxyExt;
use atspi::zbus::Connection;
use atspi::zbus::zvariant::ObjectPath;

use crate::keyboard;
use crate::node;
use crate::tree;

const TOP_LEVEL_ROLES: [&str; 3] = ["frame", "dialog", "window"];
const PARENT_WALK_LIMIT: usize = 64;

#[must_use]
pub fn center_of_extents(
    screen: (i32, i32, i32, i32),
    window: (i32, i32, i32, i32),
) -> Option<(i32, i32)> {
    let (x, y, width, height) = window;
    if width <= 0 || height <= 0 {
        return None;
    }
    Some((screen.0 + x + width / 2, screen.1 + y + height / 2))
}

#[must_use]
pub fn hit_ref_matches(
    hit: &ObjectRefOwned,
    target_name: &str,
    target_path: &ObjectPath<'_>,
) -> bool {
    hit.name_as_str() == Some(target_name) && hit.path() == target_path
}

pub async fn click_centered(
    bus: &'static Connection,
    target: &AccessibleProxy<'static>,
) -> Result<(), String> {
    let (x, y) = node::center_on_screen(target)
        .await?
        .ok_or_else(|| "pointer click target has no usable extents".to_owned())?;
    let window = top_level_of(target, bus)
        .await
        .ok_or_else(|| "pointer click target has no top-level window".to_owned())?;
    let (window_x, window_y, _, _) = node::component_extents(&window, CoordType::Screen).await?;
    let hit = hit_at_point(&window, x - window_x, y - window_y).await?;
    if !hit_covers_target(bus, target, &hit).await {
        return Err(format!(
            "pointer click refused: the point ({x}, {y}) does not land on the target"
        ));
    }
    keyboard::mouse_click(bus, x, y).await
}

async fn hit_at_point(
    window: &AccessibleProxy<'static>,
    x: i32,
    y: i32,
) -> Result<ObjectRefOwned, String> {
    let proxies = window.proxies().await.map_err(|error| error.to_string())?;
    let component = proxies
        .component()
        .await
        .map_err(|error| error.to_string())?;
    component
        .get_accessible_at_point(x, y, CoordType::Window)
        .await
        .map_err(|error| error.to_string())
}

async fn hit_covers_target(
    bus: &'static Connection,
    target: &AccessibleProxy<'static>,
    hit: &ObjectRefOwned,
) -> bool {
    if hit_ref_matches(
        hit,
        target.inner().destination().as_str(),
        target.inner().path(),
    ) {
        return true;
    }
    tree::subtree_contains_path(target, hit.path(), bus).await
}

pub(crate) async fn top_level_of(
    target: &AccessibleProxy<'static>,
    bus: &'static Connection,
) -> Option<AccessibleProxy<'static>> {
    let mut current = target.clone();
    for _ in 0..PARENT_WALK_LIMIT {
        let parent = tree::parent_of(&current, bus).await?;
        let role = node::inspect(&parent).await.ok()?.role;
        if TOP_LEVEL_ROLES.contains(&role.as_str()) {
            return Some(parent);
        }
        current = parent;
    }
    Some(current)
}

#[cfg(test)]
mod tests {
    use super::{center_of_extents, hit_ref_matches};
    use atspi::ObjectRef;
    use atspi::ObjectRefOwned;
    use atspi::zbus::names::UniqueName;
    use atspi::zbus::zvariant::ObjectPath;

    #[test]
    fn center_combines_screen_origin_and_window_relative_placement() {
        let screen = (100, 200, 800, 600);
        let window = (10, 20, 200, 40);
        assert_eq!(center_of_extents(screen, window), Some((210, 240)));
    }

    #[test]
    fn center_works_from_a_zero_screen_origin() {
        assert_eq!(
            center_of_extents((0, 0, 0, 0), (4, 6, 20, 30)),
            Some((14, 21))
        );
    }

    #[test]
    fn center_rejects_empty_extents() {
        assert_eq!(center_of_extents((0, 0, 0, 0), (1, 1, 0, 10)), None);
        assert_eq!(center_of_extents((0, 0, 0, 0), (1, 1, 10, 0)), None);
        assert_eq!(center_of_extents((0, 0, 0, 0), (1, 1, -5, 10)), None);
    }

    #[test]
    fn hit_matches_only_the_same_bus_name_and_path() {
        let path = ObjectPath::try_from("/org/gtk/libgtk/widget/42").expect("path");
        let other_path = ObjectPath::try_from("/org/gtk/libgtk/widget/43").expect("other path");
        let name = UniqueName::try_from(":1.7").expect("unique name");
        let hit = ObjectRef::new_owned(name, path.clone());
        assert!(hit_ref_matches(&hit, ":1.7", &path));
        assert!(!hit_ref_matches(&hit, ":1.7", &other_path));
        assert!(!hit_ref_matches(&hit, ":1.9", &path));
    }

    #[test]
    fn hit_ref_without_a_bus_name_never_matches() {
        let path = ObjectPath::try_from("/x").expect("path");
        let hit: ObjectRefOwned = ObjectRef::Null.into();
        assert!(!hit_ref_matches(&hit, ":1.7", &path));
    }
}
