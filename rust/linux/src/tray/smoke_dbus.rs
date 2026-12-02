#![allow(clippy::unused_async, clippy::unused_async_trait_impl)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use zbus::zvariant::{OwnedValue, Value};

const DEADLINE: Duration = Duration::from_secs(20);
const POLL: Duration = Duration::from_millis(25);

#[derive(Default)]
pub struct SmokeLog {
    problems: Mutex<Vec<String>>,
}

impl SmokeLog {
    pub fn check(&self, condition: bool, what: &str) {
        if !condition {
            let mut problems = self.problems.lock().unwrap_or_else(PoisonError::into_inner);
            problems.push(what.to_owned());
        }
    }

    pub fn problems(&self) -> Vec<String> {
        self.problems
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

struct WatcherStandIn {
    items: Arc<Mutex<Vec<String>>>,
    register_delay: Duration,
}

impl WatcherStandIn {
    fn snapshot(&self) -> Vec<String> {
        self.items
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl WatcherStandIn {
    async fn register_status_notifier_item(&self, service: String) {
        tokio::time::sleep(self.register_delay).await;
        let mut items = self.items.lock().unwrap_or_else(PoisonError::into_inner);
        if !items.contains(&service) {
            items.push(service);
        }
    }

    async fn unregister_status_notifier_item(&self, service: String) {
        let mut items = self.items.lock().unwrap_or_else(PoisonError::into_inner);
        items.retain(|item| *item != service);
    }

    #[zbus(property)]
    async fn registered_status_notifier_items(&self) -> Vec<String> {
        self.snapshot()
    }

    #[zbus(property)]
    async fn is_status_notifier_host_registered(&self) -> bool {
        true
    }
}

pub async fn start_watcher(
    items: &Arc<Mutex<Vec<String>>>,
    register_delay: Duration,
) -> Result<zbus::Connection, String> {
    let stand_in = WatcherStandIn {
        items: Arc::clone(items),
        register_delay,
    };
    let connection = zbus::connection::Builder::session()
        .map_err(|error| error.to_string())?
        .serve_at("/StatusNotifierWatcher", stand_in)
        .map_err(|error| error.to_string())?
        .build()
        .await
        .map_err(|error| error.to_string())?;
    connection
        .request_name("org.kde.StatusNotifierWatcher")
        .await
        .map_err(|error| error.to_string())?;
    Ok(connection)
}

pub fn first_item_name(items: &Arc<Mutex<Vec<String>>>) -> Option<String> {
    let names = items.lock().unwrap_or_else(PoisonError::into_inner).clone();
    names
        .into_iter()
        .find(|item| item.starts_with("org.kde.StatusNotifierItem-"))
}

pub async fn wait_for<T, F: Fn() -> Option<T>>(probe: F) -> Option<T> {
    let until = Instant::now() + DEADLINE;
    while Instant::now() < until {
        if let Some(value) = probe() {
            return Some(value);
        }
        tokio::time::sleep(POLL).await;
    }
    None
}

pub async fn wait_for_true<F: Fn() -> bool>(probe: F) -> bool {
    let until = Instant::now() + DEADLINE;
    while Instant::now() < until {
        if probe() {
            return true;
        }
        tokio::time::sleep(POLL).await;
    }
    false
}

pub async fn wait_names_gone(conn: &zbus::Connection, name: &str) -> bool {
    let until = Instant::now() + DEADLINE;
    while Instant::now() < until {
        if names_gone(conn, name).await {
            return true;
        }
        tokio::time::sleep(POLL).await;
    }
    false
}

async fn names_gone(conn: &zbus::Connection, name: &str) -> bool {
    match zbus::fdo::DBusProxy::new(conn).await {
        Ok(proxy) => match proxy.list_names().await {
            Ok(names) => !names.iter().any(|listed| listed.as_str() == name),
            Err(_) => false,
        },
        Err(_) => false,
    }
}

pub async fn menu_entries(
    conn: &zbus::Connection,
    name: &str,
) -> Result<Vec<(i32, String, String)>, String> {
    let proxy = zbus::Proxy::new(conn, name, "/MenuBar", "com.canonical.dbusmenu")
        .await
        .map_err(|error| error.to_string())?;
    let reply = proxy
        .call_method(
            "GetGroupProperties",
            &(
                Vec::<i32>::new(),
                vec!["label".to_owned(), "type".to_owned()],
            ),
        )
        .await
        .map_err(|error| error.to_string())?;
    let items: Vec<(i32, HashMap<String, OwnedValue>)> = reply
        .body()
        .deserialize()
        .map_err(|error| error.to_string())?;
    Ok(items
        .into_iter()
        .filter(|(id, _props)| *id != 0)
        .map(|(id, props)| {
            let label = props.get("label").map_or_else(String::new, owned_text);
            let item_type = props.get("type").map_or_else(String::new, owned_text);
            (id, label, item_type)
        })
        .collect())
}

fn owned_text(value: &OwnedValue) -> String {
    match Value::from(value.clone()) {
        Value::Str(text) => text.to_string(),
        _ => String::new(),
    }
}
