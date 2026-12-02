use atspi::State;
use atspi::proxy::accessible::AccessibleProxy;
use atspi::proxy::device_event_controller::{DeviceEventControllerProxy, KeySynthType};
use atspi::zbus::Connection;

use crate::node;

pub const KEY_TAB: i32 = 23;
pub const KEY_ENTER: i32 = 36;
pub const KEY_UP: i32 = 111;
pub const KEY_DOWN: i32 = 116;

pub async fn press_key(bus: &'static Connection, keycode: i32) -> Result<(), String> {
    let controller = DeviceEventControllerProxy::new(bus)
        .await
        .map_err(|error| error.to_string())?;
    controller
        .generate_keyboard_event(keycode, "", KeySynthType::Pressrelease)
        .await
        .map_err(|error| error.to_string())
}

pub async fn focused_child_index(
    list: &AccessibleProxy<'_>,
    bus: &'static Connection,
) -> Option<usize> {
    let refs = list.get_children().await.ok()?;
    for (index, object_ref) in refs.iter().enumerate() {
        let Ok(child) = node::proxy_from_ref(object_ref, bus).await else {
            continue;
        };
        let Ok(inspected) = node::inspect(&child).await else {
            continue;
        };
        if inspected.states.contains(State::Focused) {
            return Some(index);
        }
    }
    None
}
