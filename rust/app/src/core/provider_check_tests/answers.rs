use crate::http::server_script::ScriptedResponse;

use super::{GOOGLE_LANGUAGES, TwoProviders};

#[tokio::test]
async fn an_unknown_provider_id_is_the_same_typed_error_as_provider_switch() {
    let harness = TwoProviders::new().await;
    let check_error = harness
        .check("deepl")
        .await
        .expect_err("unknown provider ids throw");
    assert_eq!(check_error.category_id(), "internal_app_error");
    assert_eq!(check_error.error_name(), "AppError");
    assert_eq!(check_error.parts().message, "unknown provider \"deepl\"");
    let switch_error = harness.switch_error("deepl").await;
    assert_eq!(switch_error.parts().message, check_error.parts().message);
    assert_eq!(harness.google.request_count(), 0);
    assert_eq!(harness.libre.request_count(), 0);
}

#[tokio::test]
async fn a_check_reads_the_vault_for_its_own_provider_only() {
    let harness = TwoProviders::new().await;
    harness.switch_to_libre().await;
    assert_eq!(harness.vault_reads(), Vec::<String>::new());

    harness.set_google_secret();
    harness
        .google
        .push_response(ScriptedResponse::status(200).json(GOOGLE_LANGUAGES));
    let checked = harness.check("google").await.expect("check answers");
    assert_eq!(checked.error, None);
    assert_eq!(checked.language_count, 2);

    assert_eq!(harness.vault_reads(), ["google".to_owned()]);
    assert_eq!(
        harness.google_paths(),
        ["/languages?target=en&key=google-vault-key"]
    );
}
