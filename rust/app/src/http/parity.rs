use std::future::Future;
use std::sync::Arc;

use reqwest::Url;
use tokio::task_local;

const PARITY_CALL_HEADER: &str = "x-parity-call";
const PARITY_HOST_HEADER: &str = "x-parity-host";
const GOOGLE_API_HOST: &str = "translation.googleapis.com";
const GOOGLE_TOKEN_HOST: &str = "oauth2.googleapis.com";
const OUTBOUND_BLOCKED_MESSAGE_PREFIX: &str = "oracle: outbound request blocked";

/// The per-call parity context the harness scopes around each call it runs
/// (CONTRACT section 9): the call id whose requests the kernel should stamp,
/// and a reader of the fake provider's current origin, consulted at request
/// time the way the oracle's network rewrite consults it. Every outgoing
/// provider request inside the scope gets `x-parity-call` and `x-parity-host`
/// named for its original URL, a request aimed at a Google host is rewritten
/// to the fake while one runs and fails as blocked while none runs, and any
/// other request fails as blocked instead of leaving the process; outside any
/// scope the kernel behaves as it does without this feature.
#[derive(Clone)]
pub struct ParityContext {
    pub call_id: Option<String>,
    pub fake_origin: Arc<dyn Fn() -> Option<String> + Send + Sync>,
}

task_local! {
    static PARITY: Arc<ParityContext>;
}

/// Runs `future` as the parity harness's current call: every provider
/// request made inside it carries this context's `x-parity-call` /
/// `x-parity-host` headers and passes the fake-origin egress gate.
pub fn with_parity_call<F>(
    context: Arc<ParityContext>,
    future: F,
) -> impl Future<Output = F::Output>
where
    F: Future,
{
    PARITY.scope(context, future)
}

pub(crate) fn route_url(url: &str) -> Result<String, String> {
    let Some(parity) = current() else {
        return Ok(url.to_owned());
    };
    let Ok(parsed) = Url::parse(url) else {
        return Err(blocked_outbound_text(""));
    };
    route_with((parity.fake_origin)().as_deref(), &parsed, url)
}

fn route_with(fake_origin: Option<&str>, parsed: &Url, original: &str) -> Result<String, String> {
    if let Some(origin) = fake_origin.and_then(|text| Url::parse(text).ok()) {
        if same_authority(parsed, &origin) {
            return Ok(original.to_owned());
        }
        if parsed.host_str().is_some_and(is_google_host) {
            return Ok(rewritten_url(parsed, &origin));
        }
    }
    Err(blocked_outbound_text(parsed.host_str().unwrap_or_default()))
}

pub(crate) fn headers_for(url: &str) -> Vec<(String, String)> {
    let Some(parity) = current() else {
        return Vec::new();
    };
    let mut pairs = Vec::new();
    if let Some(call) = parity.call_id.clone() {
        pairs.push((PARITY_CALL_HEADER.to_owned(), call));
    }
    if let Some(host) = original_host(url) {
        pairs.push((PARITY_HOST_HEADER.to_owned(), host));
    }
    pairs
}

fn current() -> Option<Arc<ParityContext>> {
    PARITY.try_with(Arc::clone).ok()
}

fn original_host(url: &str) -> Option<String> {
    let parsed = Url::parse(url).ok()?;
    let host = parsed.host_str()?;
    Some(match parsed.port() {
        Some(port) => format!("{host}:{port}"),
        None => host.to_owned(),
    })
}

fn is_google_host(host: &str) -> bool {
    host == GOOGLE_API_HOST || host == GOOGLE_TOKEN_HOST
}

fn rewritten_url(parsed: &Url, origin: &Url) -> String {
    let query = parsed
        .query()
        .map_or(String::new(), |text| format!("?{text}"));
    format!(
        "{}{}{}",
        origin.as_str().trim_end_matches('/'),
        parsed.path(),
        query
    )
}

fn same_authority(parsed: &Url, origin: &Url) -> bool {
    parsed.host_str() == origin.host_str() && parsed.port() == origin.port()
}

fn blocked_outbound_text(host: &str) -> String {
    format!("{OUTBOUND_BLOCKED_MESSAGE_PREFIX}: {host}")
}

#[cfg(test)]
mod tests {
    use super::{blocked_outbound_text, route_with};
    use reqwest::Url;

    const FAKE: &str = "http://127.0.0.1:34567";
    const API: &str = "https://translation.googleapis.com/language/translate/v2";
    const TOKEN: &str = "https://oauth2.googleapis.com/token";

    fn parsed(url: &str) -> Url {
        Url::parse(url).expect("test url")
    }

    #[test]
    fn a_google_request_reaches_the_fake_on_the_new_origin_without_a_port_check() {
        let routed = route_with(
            Some(FAKE),
            &parsed(&format!("{API}/detect")),
            &format!("{API}/detect"),
        )
        .expect("fake running");
        assert_eq!(routed, format!("{FAKE}/language/translate/v2/detect"));
        let token = route_with(Some(FAKE), &parsed(TOKEN), TOKEN).expect("fake running");
        assert_eq!(token, format!("{FAKE}/token"));
    }

    #[test]
    fn a_query_survives_the_rewrite() {
        let url = format!("{API}/languages?key=k");
        let routed = route_with(Some(FAKE), &parsed(&url), &url).expect("fake running");
        assert_eq!(
            routed,
            format!("{FAKE}/language/translate/v2/languages?key=k")
        );
    }

    #[test]
    fn a_google_request_without_a_fake_fails_at_once_with_its_host() {
        let api = route_with(None, &parsed(API), API).expect_err("no fake means blocked");
        assert_eq!(api, blocked_outbound_text("translation.googleapis.com"));
        let token = route_with(None, &parsed(TOKEN), TOKEN).expect_err("no fake means blocked");
        assert_eq!(token, blocked_outbound_text("oauth2.googleapis.com"));
    }

    #[test]
    fn a_request_to_the_running_fake_passes_and_a_stale_origin_port_blocks() {
        let direct = format!("{FAKE}/v3/languages");
        let routed = route_with(Some(FAKE), &parsed(&direct), &direct).expect("same authority");
        assert_eq!(routed, direct);
        let stale = "http://127.0.0.1:34568/v3/languages".to_owned();
        let blocked = route_with(Some(FAKE), &parsed(&stale), &stale)
            .expect_err("a stopped fake's old port must block");
        assert_eq!(blocked, blocked_outbound_text("127.0.0.1"));
    }

    #[test]
    fn any_other_host_blocks_with_its_hostname_alone() {
        let url = "https://libretranslate.example:8443/v3/languages";
        let blocked = route_with(Some(FAKE), &parsed(url), url).expect_err("foreign host");
        assert_eq!(blocked, blocked_outbound_text("libretranslate.example"));
    }
}
