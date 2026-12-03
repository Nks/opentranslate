use zbus::Connection;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

use crate::atspi_visible::{
    VisibilityRule, VisibilitySample, VisibleNode, node_passes_extents, states_contain_visible,
    states_showing,
};

const ROOT_PATH: &str = "/org/a11y/atspi/accessible/root";
const WINDOW_COORD_TYPE: u32 = 1;
const MAX_VISITED: usize = 6000;
const WALK_BATCH: usize = 32;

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
pub(crate) async fn extents_of(
    a11y: &Connection,
    dest: &str,
    path: &OwnedObjectPath,
) -> Result<(i32, i32, i32, i32), String> {
    let response = a11y
        .call_method(
            Some(dest),
            path.as_ref(),
            Some("org.a11y.atspi.Component"),
            "GetExtents",
            &(WINDOW_COORD_TYPE,),
        )
        .await
        .map_err(|error| format!("extents: {error}"))?;
    response
        .body()
        .deserialize::<(i32, i32, i32, i32)>()
        .map_err(|error| format!("extents body: {error}"))
}

type Walked = (
    Option<VisibleNode>,
    Vec<VisibilitySample>,
    Vec<(String, OwnedObjectPath)>,
);
async fn walk_node(
    a11y: Connection,
    dest: String,
    path: OwnedObjectPath,
    rule: VisibilityRule,
) -> Result<Walked, String> {
    let node_states = states_of(&a11y, &dest, &path).await?;
    if rule == VisibilityRule::StateBelowFrame
        && !(states_showing(&node_states) && states_contain_visible(&node_states))
    {
        return Ok((None, Vec::new(), Vec::new()));
    }
    let node_role = role_name(&a11y, &dest, &path).await?;
    let is_frame = node_role == "frame";
    let collect = match rule {
        VisibilityRule::StateBelowFrame => true,
        VisibilityRule::ExtentsBelowFrame => {
            let (width, height) = match (is_frame, states_contain_visible(&node_states)) {
                (true, _) => (1, 1),
                (false, true) => extents_of(&a11y, &dest, &path)
                    .await
                    .map_or((0, 0), |(_, _, width, height)| (width, height)),
                (false, false) => (0, 0),
            };
            node_passes_extents(&node_role, &node_states, width, height)
        }
    };
    let kids = children(&a11y, &dest, &path).await?;
    let samples = match rule {
        VisibilityRule::StateBelowFrame => Vec::new(),
        VisibilityRule::ExtentsBelowFrame => vec![VisibilitySample {
            is_frame,
            showing: states_showing(&node_states),
        }],
    };
    if !collect {
        return Ok((None, samples, kids));
    }
    let label = string_property(&a11y, &dest, &path, "Name").await?;
    let text = text_content(&a11y, &dest, &path).await;
    Ok((
        Some(VisibleNode {
            role: node_role,
            name: label,
            text,
            states: node_states,
        }),
        samples,
        kids,
    ))
}

pub(crate) async fn walk_app_nodes(
    a11y: &Connection,
    app_name: &str,
    rule: VisibilityRule,
) -> Result<(Vec<VisibleNode>, Vec<VisibilitySample>), String> {
    let root =
        OwnedObjectPath::try_from(ROOT_PATH).map_err(|error| format!("root path: {error}"))?;
    let apps = children(a11y, "org.a11y.atspi.Registry", &root).await?;
    for (dest, path) in apps {
        let name = string_property(a11y, &dest, &path, "Name").await?;
        if name != app_name {
            continue;
        }
        let mut collected = Vec::new();
        let mut samples = Vec::new();
        let mut visited = 0_usize;
        let mut frontier = children(a11y, &dest, &path).await?;
        while !frontier.is_empty() && visited < MAX_VISITED {
            visited += frontier.len();
            let mut settled = Vec::with_capacity(frontier.len());
            for chunk in frontier.chunks(WALK_BATCH) {
                let mut tasks = Vec::with_capacity(chunk.len());
                for (node_dest, node_path) in chunk {
                    tasks.push(tokio::spawn(walk_node(
                        a11y.clone(),
                        node_dest.clone(),
                        node_path.clone(),
                        rule,
                    )));
                }
                for task in tasks {
                    let outcome = task
                        .await
                        .map_err(|_| format!("walk task ended for app {app_name}"))?;
                    settled.push(outcome);
                }
            }
            let mut next = Vec::new();
            for outcome in settled {
                let (node, node_samples, kids) = outcome?;
                if let Some(visible) = node {
                    collected.push(visible);
                }
                samples.extend(node_samples);
                next.extend(kids);
            }
            frontier = next;
        }
        return Ok((collected, samples));
    }
    Err(format!("app {app_name} not on the a11y bus"))
}

fn value_to_string(value: OwnedValue) -> String {
    match Value::from(value) {
        Value::Str(text) => text.into(),
        _ => String::new(),
    }
}
