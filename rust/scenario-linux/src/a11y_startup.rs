use std::time::Duration;

use atspi::proxy::bus::BusProxy;
use atspi::proxy::registry::RegistryProxy;
use atspi::zbus::Address;
use atspi::zbus::Connection;
use atspi::zbus::connection::Builder;
use atspi::zbus::proxy::CacheProperties;

use crate::timeouts;

#[must_use]
pub fn startup_timeout_message(budget: Duration, last_error: &str) -> String {
    format!(
        "a11y bus not ready within {}ms: {last_error}",
        budget.as_millis()
    )
}

enum Probe {
    Ready,
    NotReady(String),
}

pub async fn wait_for_registry() -> Result<(), String> {
    let session = Connection::session()
        .await
        .map_err(|error| format!("a11y startup: no session bus: {error}"))?;
    let deadline = tokio::time::Instant::now() + timeouts::A11Y_READY_TIMEOUT;
    loop {
        let reason = match probe_round(&session).await {
            Probe::Ready => return Ok(()),
            Probe::NotReady(reason) => reason,
        };
        if tokio::time::Instant::now() > deadline {
            return Err(startup_timeout_message(
                timeouts::A11Y_READY_TIMEOUT,
                &reason,
            ));
        }
        tokio::time::sleep(timeouts::POLL_INTERVAL).await;
    }
}

async fn probe_round(session: &Connection) -> Probe {
    let address = match tokio::time::timeout(
        timeouts::A11Y_PROBE_TIMEOUT,
        published_a11y_address(session),
    )
    .await
    {
        Ok(Ok(address)) => address,
        Ok(Err(reason)) => return Probe::NotReady(reason),
        Err(_) => {
            return Probe::NotReady(format!(
                "GetAddress on org.a11y.Bus exceeded {}ms",
                timeouts::A11Y_PROBE_TIMEOUT.as_millis()
            ));
        }
    };
    match tokio::time::timeout(timeouts::A11Y_PROBE_TIMEOUT, registry_answers(&address)).await {
        Ok(Ok(())) => Probe::Ready,
        Ok(Err(reason)) => Probe::NotReady(reason),
        Err(_) => Probe::NotReady(format!(
            "the atspi registry did not answer within {}ms",
            timeouts::A11Y_PROBE_TIMEOUT.as_millis()
        )),
    }
}

async fn published_a11y_address(session: &Connection) -> Result<Address, String> {
    let proxy = BusProxy::builder(session)
        .cache_properties(CacheProperties::No)
        .build()
        .await
        .map_err(|error| format!("org.a11y.Bus proxy: {error}"))?;
    let address = proxy
        .get_address()
        .await
        .map_err(|error| format!("org.a11y.Bus GetAddress: {error}"))?;
    if address.is_empty() {
        return Err("org.a11y.Bus published an empty a11y bus address".to_owned());
    }
    address
        .parse::<Address>()
        .map_err(|error| format!("a11y bus address unparsable: {error}"))
}

async fn registry_answers(address: &Address) -> Result<(), String> {
    let bus = Builder::address(address.clone())
        .map_err(|error| format!("a11y bus connect: {error}"))?
        .build()
        .await
        .map_err(|error| format!("a11y bus connect: {error}"))?;
    let registry = RegistryProxy::builder(&bus)
        .cache_properties(CacheProperties::No)
        .build()
        .await
        .map_err(|error| format!("registry proxy: {error}"))?;
    registry
        .registered_events()
        .await
        .map(|_| ())
        .map_err(|error| format!("registry GetRegisteredEvents: {error}"))
}

#[cfg(test)]
mod tests {
    use super::startup_timeout_message;
    use std::time::Duration;

    #[test]
    fn timeout_message_names_budget_and_last_cause() {
        let message = startup_timeout_message(Duration::from_secs(30), "NoReply");
        assert!(message.contains("30000ms"), "{message}");
        assert!(message.contains("NoReply"), "{message}");
    }
}
