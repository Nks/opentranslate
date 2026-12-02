use std::time::Duration;

use zbus::Connection;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

use crate::atspi_visible::{VisibleNodesProbe, WalkOutcome};

const ROOT_PATH: &str = "/org/a11y/atspi/accessible/root";

pub(crate) enum NamesOutcome {
    Nodes(Vec<(String, String, String)>),
    Failed(String),
}

pub(crate) struct NamesProbe {
    inner: VisibleNodesProbe,
}

impl NamesProbe {
    pub(crate) fn start(app_name: String, window_title: String, timeout: Duration) -> Self {
        Self {
            inner: VisibleNodesProbe::start(app_name, window_title, timeout),
        }
    }

    pub(crate) fn poll(&self) -> Option<NamesOutcome> {
        self.inner.poll().map(|outcome| match outcome {
            WalkOutcome::Nodes(nodes) => NamesOutcome::Nodes(
                nodes
                    .into_iter()
                    .map(|node| (node.role, node.name, node.text))
                    .collect(),
            ),
            WalkOutcome::Failed(reason) => NamesOutcome::Failed(reason),
        })
    }

    pub(crate) fn stop(&mut self) {
        self.inner.stop();
    }
}

pub(crate) async fn connect_a11y_bus() -> Result<Connection, String> {
    let session = zbus::connection::Builder::session()
        .map_err(|error| format!("session bus: {error}"))?
        .build()
        .await
        .map_err(|error| format!("session connect: {error}"))?;
    let response = session
        .call_method(
            Some("org.a11y.Bus"),
            "/org/a11y/bus",
            Some("org.a11y.Bus"),
            "GetAddress",
            &(),
        )
        .await
        .map_err(|error| format!("a11y address: {error}"))?;
    let (address,): (String,) = response
        .body()
        .deserialize()
        .map_err(|error| format!("a11y address body: {error}"))?;
    zbus::connection::Builder::address(address.as_str())
        .map_err(|error| format!("a11y address parse: {error}"))?
        .build()
        .await
        .map_err(|error| format!("a11y connect: {error}"))
}

pub(crate) fn root_path() -> Result<OwnedObjectPath, String> {
    OwnedObjectPath::try_from(ROOT_PATH).map_err(|error| format!("root path: {error}"))
}

pub(crate) async fn children(
    a11y: &Connection,
    dest: &str,
    path: &OwnedObjectPath,
) -> Result<Vec<(String, OwnedObjectPath)>, String> {
    let response = a11y
        .call_method(
            Some(dest),
            path.as_ref(),
            Some("org.a11y.atspi.Accessible"),
            "GetChildren",
            &(),
        )
        .await
        .map_err(|error| format!("children: {error}"))?;
    let (entries,): (Vec<(String, OwnedObjectPath)>,) = response
        .body()
        .deserialize()
        .map_err(|error| format!("children body: {error}"))?;
    Ok(entries)
}

pub(crate) async fn role_name(
    a11y: &Connection,
    dest: &str,
    path: &OwnedObjectPath,
) -> Result<String, String> {
    let response = a11y
        .call_method(
            Some(dest),
            path.as_ref(),
            Some("org.a11y.atspi.Accessible"),
            "GetRole",
            &(),
        )
        .await
        .map_err(|error| format!("role: {error}"))?;
    let (role,): (u32,) = response
        .body()
        .deserialize()
        .map_err(|error| format!("role body: {error}"))?;
    Ok(role_label(role))
}

pub(crate) fn role_label(role: u32) -> String {
    match role {
        11 => "combo box".to_owned(),
        16 => "dialog".to_owned(),
        20 => "filler".to_owned(),
        23 => "frame".to_owned(),
        29 => "label".to_owned(),
        39 => "panel".to_owned(),
        43 => "push button".to_owned(),
        54 => "status bar".to_owned(),
        61 => "text".to_owned(),
        other => format!("role-{other}"),
    }
}

pub(crate) async fn text_content(a11y: &Connection, dest: &str, path: &OwnedObjectPath) -> String {
    let response = a11y
        .call_method(
            Some(dest),
            path.as_ref(),
            Some("org.a11y.atspi.Text"),
            "GetText",
            &(0_i32, -1_i32),
        )
        .await;
    let Ok(message) = response else {
        return String::new();
    };
    message
        .body()
        .deserialize::<(String,)>()
        .map_or_default(|(content,)| content)
}

pub(crate) async fn string_property(
    a11y: &Connection,
    dest: &str,
    path: &OwnedObjectPath,
    property: &str,
) -> Result<String, String> {
    let response = a11y
        .call_method(
            Some(dest),
            path.as_ref(),
            Some("org.freedesktop.DBus.Properties"),
            "Get",
            &("org.a11y.atspi.Accessible", property),
        )
        .await
        .map_err(|error| format!("property {property}: {error}"))?;
    let (value,): (OwnedValue,) = response
        .body()
        .deserialize()
        .map_err(|error| format!("property body {property}: {error}"))?;
    Ok(value_to_string(value))
}

pub(crate) async fn states_of(
    a11y: &Connection,
    dest: &str,
    path: &OwnedObjectPath,
) -> Result<Vec<u32>, String> {
    let response = a11y
        .call_method(
            Some(dest),
            path.as_ref(),
            Some("org.a11y.atspi.Accessible"),
            "GetState",
            &(),
        )
        .await
        .map_err(|error| format!("state: {error}"))?;
    let (states,): (Vec<u32>,) = response
        .body()
        .deserialize()
        .map_err(|error| format!("state body: {error}"))?;
    Ok(states)
}

fn value_to_string(value: OwnedValue) -> String {
    match Value::from(value) {
        Value::Str(text) => text.into(),
        _ => String::new(),
    }
}
