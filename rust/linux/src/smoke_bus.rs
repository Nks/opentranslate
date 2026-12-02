const GIVEN_BUS_ENV: &str = "OPENTRANSLATE_SMOKE_BUS_ADDRESS";
const SESSION_BUS_ENV: &str = "DBUS_SESSION_BUS_ADDRESS";
const USER_BUS_PATH: &str = "/run/user/";

pub(crate) fn private_session_bus() -> Result<String, String> {
    let given = std::env::var(GIVEN_BUS_ENV).map_err(|_| {
        format!("{GIVEN_BUS_ENV} is not set, the bus was not created by the harness")
    })?;
    let session = std::env::var(SESSION_BUS_ENV)
        .map_err(|_| format!("{SESSION_BUS_ENV} is not set, there is no session bus"))?;
    if session.is_empty() {
        return Err(format!("{SESSION_BUS_ENV} is empty"));
    }
    if session != given {
        return Err(format!(
            "{SESSION_BUS_ENV} does not match the private bus {given} created by the harness"
        ));
    }
    if session.contains(USER_BUS_PATH) {
        return Err(format!(
            "the given bus is a per-user persistent bus: {session}"
        ));
    }
    Ok(session)
}

#[cfg(test)]
mod tests {
    use super::private_session_bus;

    #[test]
    fn no_bus_is_accepted_without_the_harness_marker() {
        let outcome = private_session_bus();
        assert!(outcome.is_err(), "no harness bus was created in this test");
    }
}
