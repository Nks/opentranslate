use std::sync::Arc;
use std::time::Duration;

use crate::error::ErrorCategory;

use super::MESSAGE_SEPARATOR;
use super::server::fake_server;
use super::server_script::ScriptedResponse;
use super::tests::{assert_app_error, test_mapper};

fn google_download_kernel() -> super::provider::ProviderHttp {
    let mapper: Arc<dyn super::provider::ProviderErrorMapper> = test_mapper();
    super::provider::ProviderHttp::new(super::provider::ProviderHttpConfig {
        provider_id: "libretranslate".to_owned(),
        base_url: "https://translation.googleapis.com/language/translate/v2".to_owned(),
        timeout: Duration::from_secs(5),
        accept_invalid_certificates: false,
        auth: None,
        error_mapper: Arc::clone(&mapper),
    })
    .expect("test kernel")
}

#[tokio::test]
async fn download_rewrites_a_google_host_to_the_current_fake_and_stamps_parity() {
    use crate::http::parity::{ParityContext, with_parity_call};

    let server = fake_server(vec![ScriptedResponse::status(200).bytes_body(b"doc")]).await;
    let kernel = google_download_kernel();
    let origin = server.base_url.clone();
    let context = Arc::new(ParityContext {
        call_id: Some("9".to_owned()),
        fake_origin: Arc::new(move || Some(origin.clone())),
    });
    let bytes = with_parity_call(context, async {
        kernel
            .download(
                "https://translation.googleapis.com/language/translate/v2/translated/file.bin",
                1024,
                None,
            )
            .await
    })
    .await
    .expect("rewrite reaches the fake");
    assert_eq!(bytes, b"doc");
    let captured = &server.requests()[0];
    assert_eq!(captured.method, "GET");
    assert_eq!(captured.path, "/language/translate/v2/translated/file.bin");
    assert_eq!(captured.header("x-parity-call"), Some("9"));
    assert_eq!(
        captured.header("x-parity-host"),
        Some("translation.googleapis.com")
    );
}

#[tokio::test]
async fn download_is_blocked_before_send_while_no_fake_runs() {
    use crate::http::parity::{ParityContext, with_parity_call};

    let server = fake_server(vec![]).await;
    let kernel = google_download_kernel();
    let context = Arc::new(ParityContext {
        call_id: None,
        fake_origin: Arc::new(|| None),
    });
    let error = with_parity_call(context, async {
        kernel
            .download(
                "https://translation.googleapis.com/language/translate/v2/file.bin",
                1024,
                None,
            )
            .await
    })
    .await
    .expect_err("no fake means blocked");
    assert_eq!(error.category(), ErrorCategory::EndpointUnreachable);
    assert_app_error(
        &error,
        ErrorCategory::EndpointUnreachable,
        &format!("libretranslate: network error {MESSAGE_SEPARATOR} "),
    );
    assert_eq!(
        error.parts().detail.as_deref(),
        Some("oracle: outbound request blocked: translation.googleapis.com")
    );
    assert_eq!(server.request_count(), 0);
}
