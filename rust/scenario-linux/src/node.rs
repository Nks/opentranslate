use atspi::proxy::accessible::AccessibleProxy;
use atspi::proxy::proxy_ext::ProxyExt;
use atspi::zbus::Connection;
use atspi::zbus::proxy::CacheProperties;
use atspi::{Interface, ObjectRefOwned, State, StateSet};

pub struct Node {
    pub role: String,
    pub name: String,
    pub states: StateSet,
    pub interfaces: Vec<String>,
}

#[must_use]
pub fn path_of(node: &AccessibleProxy<'_>) -> String {
    node.inner().path().to_string()
}

pub async fn proxy_from_ref(
    object_ref: &ObjectRefOwned,
    bus: &'static Connection,
) -> Result<AccessibleProxy<'static>, String> {
    if object_ref.is_null() {
        return Err("null accessibility object reference".to_owned());
    }
    let name = object_ref
        .name()
        .cloned()
        .ok_or_else(|| "accessibility object without bus name".to_owned())?;
    let path = object_ref.path().clone();
    AccessibleProxy::builder(bus)
        .destination(name)
        .map_err(|error| error.to_string())?
        .path(path)
        .map_err(|error| error.to_string())?
        .cache_properties(CacheProperties::No)
        .build()
        .await
        .map_err(|error| error.to_string())
}

pub(crate) async fn walk_children(
    node: &AccessibleProxy<'_>,
    bus: &'static Connection,
) -> Vec<AccessibleProxy<'static>> {
    let Ok(refs) = node.get_children().await else {
        return Vec::new();
    };
    let mut kids = Vec::new();
    for object_ref in refs {
        if let Ok(proxy) = proxy_from_ref(&object_ref, bus).await {
            kids.push(proxy);
        }
    }
    kids
}

pub async fn inspect(node: &AccessibleProxy<'_>) -> Result<Node, String> {
    let (role, name, states, interfaces) = tokio::join!(
        node.get_role(),
        node.name(),
        node.get_state(),
        node.get_interfaces()
    );
    let role = role.map_err(|error| error.to_string())?;
    Ok(Node {
        role: role.name().to_owned(),
        name: name.unwrap_or_default(),
        states: states.unwrap_or_default(),
        interfaces: interfaces.map_or_else(
            |_| Vec::new(),
            |set| set.iter().map(|iface| format!("{iface:?}")).collect(),
        ),
    })
}

#[must_use]
pub fn placeholder_attribute<'a>(
    mut attributes: impl Iterator<Item = (&'a str, &'a str)>,
) -> Option<String> {
    attributes
        .find(|(key, _)| key.to_lowercase().contains("placeholder"))
        .map(|(key, value)| format!("{key}={value}"))
}

pub async fn matchable_text(node: &AccessibleProxy<'_>) -> Result<String, String> {
    let (name, interfaces, attributes) =
        tokio::join!(node.name(), node.get_interfaces(), node.get_attributes());
    let name = name.unwrap_or_default();
    let contents = if interfaces.unwrap_or_default().contains(Interface::Text) {
        let proxies = node.proxies().await.map_err(|error| error.to_string())?;
        let text = proxies.text().await.map_err(|error| error.to_string())?;
        Some(
            text.get_text(0, -1)
                .await
                .map_err(|error| error.to_string())?,
        )
    } else {
        None
    };
    let placeholder = attributes.ok().and_then(|values| {
        placeholder_attribute(
            values
                .iter()
                .map(|(key, value)| (key.as_str(), value.as_str())),
        )
    });
    Ok(crate::tree_walk::accessible_match_text(
        &name,
        contents.as_deref(),
        placeholder.as_deref(),
    ))
}

pub fn is_interactive_enabled(states: StateSet) -> bool {
    states.contains(State::Sensitive)
}

pub async fn action_names(node: &AccessibleProxy<'_>) -> String {
    let Ok(proxies) = node.proxies().await else {
        return String::new();
    };
    let Ok(action) = proxies.action().await else {
        return String::new();
    };
    match action.get_actions().await {
        Ok(actions) => actions
            .iter()
            .map(|entry| entry.name.clone())
            .collect::<Vec<String>>()
            .join("+"),
        Err(_) => String::new(),
    }
}

pub async fn press(node: &AccessibleProxy<'_>) -> Result<(), String> {
    let proxies = node.proxies().await.map_err(|error| error.to_string())?;
    let action = proxies.action().await.map_err(|error| error.to_string())?;
    let count = action
        .n_actions()
        .await
        .map_err(|error| error.to_string())?;
    if count == 0 {
        return Err("node exposes no accessibility action".to_owned());
    }
    let mut fallback: i32 = -1;
    for index in 0..count {
        let name = action
            .get_name(index)
            .await
            .map_err(|error| error.to_string())?;
        if name == "click" {
            return invoke_action(&action, index).await;
        }
        if fallback < 0 && (name == "press" || name == "activate") {
            fallback = index;
        }
    }
    invoke_action(&action, if fallback >= 0 { fallback } else { 0 }).await
}

async fn invoke_action(
    action: &atspi::proxy::action::ActionProxy<'_>,
    index: i32,
) -> Result<(), String> {
    let performed = action
        .do_action(index)
        .await
        .map_err(|error| error.to_string())?;
    if performed {
        return Ok(());
    }
    Err("accessibility action refused by the application".to_owned())
}

pub async fn text_content(node: &AccessibleProxy<'_>) -> Result<String, String> {
    let proxies = node.proxies().await.map_err(|error| error.to_string())?;
    let text = proxies.text().await.map_err(|error| error.to_string())?;
    text.get_text(0, -1)
        .await
        .map_err(|error| error.to_string())
}

pub async fn numeric_value(node: &AccessibleProxy<'_>) -> Result<f64, String> {
    let proxies = node.proxies().await.map_err(|error| error.to_string())?;
    let value = proxies.value().await.map_err(|error| error.to_string())?;
    value
        .current_value()
        .await
        .map_err(|error| error.to_string())
}

pub async fn set_numeric_value(node: &AccessibleProxy<'_>, value: f64) -> Result<(), String> {
    let proxies = node.proxies().await.map_err(|error| error.to_string())?;
    let numeric = proxies.value().await.map_err(|error| error.to_string())?;
    numeric
        .set_current_value(value)
        .await
        .map_err(|error| error.to_string())?;
    Ok(())
}

pub async fn component_extents(
    node: &AccessibleProxy<'_>,
    coord: atspi::CoordType,
) -> Result<(i32, i32, i32, i32), String> {
    let proxies = node.proxies().await.map_err(|error| error.to_string())?;
    let component = proxies
        .component()
        .await
        .map_err(|error| error.to_string())?;
    component
        .get_extents(coord)
        .await
        .map_err(|error| error.to_string())
}

pub async fn center_on_screen(node: &AccessibleProxy<'_>) -> Result<Option<(i32, i32)>, String> {
    let screen = component_extents(node, atspi::CoordType::Screen).await?;
    let window = component_extents(node, atspi::CoordType::Window).await?;
    // GTK 4.14 reports the screen anchor without the widget offset, so combine screen origin with window-relative placement.
    Ok(crate::pointer::center_of_extents(screen, window))
}

pub async fn set_editable_text(node: &AccessibleProxy<'_>, contents: &str) -> Result<(), String> {
    let proxies = node.proxies().await.map_err(|error| error.to_string())?;
    let editable = proxies
        .editable_text()
        .await
        .map_err(|error| error.to_string())?;
    editable
        .set_text_contents(contents)
        .await
        .map_err(|error| error.to_string())
        .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::placeholder_attribute;

    #[test]
    fn placeholder_attribute_only_selects_placeholder_keys() {
        let attrs = [
            ("text-direction".to_owned(), "ltr".to_owned()),
            (
                "placeholder-text".to_owned(),
                "Type or paste text here...".to_owned(),
            ),
        ];
        assert_eq!(
            placeholder_attribute(
                attrs
                    .iter()
                    .map(|(key, value)| (key.as_str(), value.as_str()))
            )
            .as_deref(),
            Some("placeholder-text=Type or paste text here...")
        );
        let other = [("text-direction".to_owned(), "ltr".to_owned())];
        assert_eq!(
            placeholder_attribute(
                other
                    .iter()
                    .map(|(key, value)| (key.as_str(), value.as_str()))
            ),
            None
        );
    }
}
