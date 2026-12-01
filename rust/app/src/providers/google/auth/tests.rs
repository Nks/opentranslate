use std::time::Duration;

use jsonwebtoken::{Algorithm, DecodingKey, Validation};

use super::assertion::AssertionClaims;
use super::test_support::{
    CLIENT_EMAIL, IAT_SECONDS, assertion_from_request, body_json, fixture, split_assertion,
    status_json, token_json,
};
use super::{CLOUD_TRANSLATION_SCOPE, PRODUCTION_TOKEN_URL, token_failure};

const ACCESS_TOKEN: &str = "ya29.parity-access-token";

#[tokio::test]
async fn token_post_wire_shape_matches_the_library_bytes() {
    let case = fixture(vec![token_json(ACCESS_TOKEN)]).await;
    let token = case.client.token().await.expect("access token");
    assert_eq!(token, ACCESS_TOKEN);

    let requests = case.server.requests();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request.method, "POST");
    assert_eq!(request.path, "/token");
    assert_eq!(
        request.header("content-type"),
        Some("application/x-www-form-urlencoded;charset=UTF-8")
    );
    assert_eq!(request.header("accept"), Some("application/json"));

    let assertion = assertion_from_request(request);
    let (header, payload, signature) = split_assertion(&assertion);
    assert_eq!(header, r#"{"alg":"RS256"}"#);
    assert_ne!(signature, "");
    assert_eq!(
        payload,
        format!(
            "{{\"iss\":\"{CLIENT_EMAIL}\",\"scope\":\"{CLOUD_TRANSLATION_SCOPE}\",\
             \"aud\":\"{PRODUCTION_TOKEN_URL}\",\"exp\":{},\"iat\":{}}}",
            IAT_SECONDS + 3600,
            IAT_SECONDS
        )
    );
}

#[tokio::test]
async fn signed_assertion_verifies_against_the_generated_public_key() {
    let case = fixture(vec![token_json(ACCESS_TOKEN)]).await;
    case.client.token().await.expect("access token");
    let assertion = assertion_from_request(&case.server.requests()[0]);

    let mut validation = Validation::new(Algorithm::RS256);
    validation.validate_exp = false;
    validation.set_audience(&[PRODUCTION_TOKEN_URL]);
    let decoded = jsonwebtoken::decode::<AssertionClaims>(
        &assertion,
        &DecodingKey::from_rsa_der(&case.key.public_der),
        &validation,
    )
    .expect("signature verifies with the public key");
    assert_eq!(decoded.header.alg, Algorithm::RS256);
    assert_eq!(decoded.header.typ, None);
    assert_eq!(decoded.header.kid, None);
    assert_eq!(decoded.claims.iss, CLIENT_EMAIL);
    assert_eq!(decoded.claims.scope, CLOUD_TRANSLATION_SCOPE);
    assert_eq!(decoded.claims.aud, PRODUCTION_TOKEN_URL);
    assert_eq!(decoded.claims.iat, IAT_SECONDS);
    assert_eq!(decoded.claims.exp, IAT_SECONDS + 3600);
}

#[tokio::test]
async fn aud_stays_the_production_constant_under_the_injected_token_url() {
    let case = fixture(vec![token_json(ACCESS_TOKEN)]).await;
    case.client.token().await.expect("access token");
    let assertion = assertion_from_request(&case.server.requests()[0]);
    let (_, payload, _) = split_assertion(&assertion);
    assert!(payload.contains(PRODUCTION_TOKEN_URL));
    assert!(!payload.contains(&case.server.base_url));
}

#[tokio::test]
async fn cached_token_serves_until_the_300000_ms_margin_and_then_refreshes() {
    let case = fixture(vec![token_json("first-token"), token_json("second-token")]).await;
    assert_eq!(case.client.token().await.expect("first"), "first-token");
    assert_eq!(case.server.request_count(), 1);

    case.client.clock.advance(3_299_999);
    assert_eq!(case.client.token().await.expect("cached"), "first-token");
    assert_eq!(case.server.request_count(), 1);

    case.client.clock.advance(1);
    assert_eq!(
        case.client.token().await.expect("refreshed"),
        "second-token"
    );
    assert_eq!(case.server.request_count(), 2);
}

#[tokio::test]
async fn response_without_expires_in_expires_immediately() {
    let case = fixture(vec![
        status_json(200, r#"{"access_token":"zero-life"}"#),
        status_json(200, r#"{"access_token":"zero-life-again"}"#),
    ])
    .await;
    assert_eq!(case.client.token().await.expect("first"), "zero-life");
    assert_eq!(
        case.client.token().await.expect("second"),
        "zero-life-again"
    );
    assert_eq!(case.server.request_count(), 2);
    assert_eq!(case.client.sleeper.delays_taken(), [] as [Duration; 0]);
}

#[tokio::test]
async fn concurrent_callers_join_one_refresh() {
    let case = fixture(vec![
        token_json("shared-token").delay(Duration::from_millis(40)),
    ])
    .await;
    let client = &case.client.token_client;
    let (first, second, third) = tokio::join!(
        client.get_access_token(),
        client.get_access_token(),
        client.get_access_token(),
    );
    assert_eq!(first.expect("first"), "shared-token");
    assert_eq!(second.expect("second"), "shared-token");
    assert_eq!(third.expect("third"), "shared-token");
    assert_eq!(case.server.request_count(), 1);
}

#[tokio::test]
async fn integer_expires_in_multiplies_to_milliseconds() {
    let case = fixture(vec![
        body_json(r#"{"access_token":"int-life","expires_in":900}"#),
        body_json(r#"{"access_token":"int-life-again","expires_in":900}"#),
    ])
    .await;
    assert_eq!(case.client.token().await.expect("first"), "int-life");
    case.client.clock.advance(599_999);
    assert_eq!(case.client.token().await.expect("cached"), "int-life");
    case.client.clock.advance(1);
    assert_eq!(
        case.client.token().await.expect("refreshed"),
        "int-life-again"
    );
    assert_eq!(case.server.request_count(), 2);
}

#[tokio::test]
async fn float_expires_in_multiplies_like_javascript() {
    let case = fixture(vec![
        body_json(r#"{"access_token":"float-life","expires_in":1800.5}"#),
        body_json(r#"{"access_token":"float-life-again","expires_in":1800.5}"#),
    ])
    .await;
    assert_eq!(case.client.token().await.expect("first"), "float-life");
    case.client.clock.advance(1_500_499);
    assert_eq!(case.client.token().await.expect("cached"), "float-life");
    case.client.clock.advance(1);
    assert_eq!(
        case.client.token().await.expect("refreshed"),
        "float-life-again"
    );
    assert_eq!(case.server.request_count(), 2);
}

#[tokio::test]
async fn numeric_string_expires_in_is_coerced_before_the_millisecond_scale() {
    let case = fixture(vec![
        body_json(r#"{"access_token":"string-life","expires_in":"3600"}"#),
        body_json(r#"{"access_token":"string-life-again","expires_in":"3600"}"#),
    ])
    .await;
    assert_eq!(case.client.token().await.expect("first"), "string-life");
    case.client.clock.advance(3_299_999);
    assert_eq!(case.client.token().await.expect("cached"), "string-life");
    case.client.clock.advance(1);
    assert_eq!(
        case.client.token().await.expect("refreshed"),
        "string-life-again"
    );
    assert_eq!(case.server.request_count(), 2);
}

#[tokio::test]
async fn non_numeric_expires_in_never_refreshes_the_cached_token() {
    let case = fixture(vec![body_json(
        r#"{"access_token":"nan-life","expires_in":"soon"}"#,
    )])
    .await;
    assert_eq!(case.client.token().await.expect("first"), "nan-life");
    case.client.clock.advance(3_300_000);
    assert_eq!(case.client.token().await.expect("still cached"), "nan-life");
    assert_eq!(case.server.request_count(), 1);
    assert_eq!(case.client.sleeper.delays_taken(), [] as [Duration; 0]);
}

#[tokio::test]
async fn concurrent_callers_share_one_failed_refresh_and_the_next_call_starts_fresh() {
    let case = fixture(vec![
        status_json(
            400,
            r#"{"error":"invalid_grant","error_description":"shared failure"}"#,
        )
        .delay(Duration::from_millis(40)),
        status_json(
            400,
            r#"{"error":"invalid_grant","error_description":"later failure"}"#,
        ),
    ])
    .await;
    let client = &case.client.token_client;
    let (one, two, three, four) = tokio::join!(
        client.get_access_token(),
        client.get_access_token(),
        client.get_access_token(),
        client.get_access_token(),
    );
    let shared = token_failure("invalid_grant: shared failure");
    assert_eq!(one.expect_err("shared error"), shared);
    assert_eq!(two.expect_err("shared error"), shared);
    assert_eq!(three.expect_err("shared error"), shared);
    assert_eq!(four.expect_err("shared error"), shared);
    assert_eq!(case.server.request_count(), 1);

    let later = client
        .get_access_token()
        .await
        .expect_err("new refresh after the shared failure");
    assert_eq!(later, token_failure("invalid_grant: later failure"));
    assert_eq!(case.server.request_count(), 2);
    assert_eq!(case.client.sleeper.delays_taken(), [] as [Duration; 0]);
}

#[tokio::test]
async fn each_refresh_signs_a_fresh_assertion() {
    let case = fixture(vec![token_json("first"), token_json("second")]).await;
    case.client.token().await.expect("first token");
    case.client.clock.advance(3_300_000);
    case.client.token().await.expect("second token");

    let requests = case.server.requests();
    assert_eq!(requests.len(), 2);
    let (header_one, payload_one, _) = split_assertion(&assertion_from_request(&requests[0]));
    let (header_two, payload_two, _) = split_assertion(&assertion_from_request(&requests[1]));
    assert_eq!(header_one, header_two);
    assert_ne!(payload_one, payload_two);
    assert!(payload_one.contains(&format!("\"iat\":{IAT_SECONDS}")));
    assert!(payload_two.contains(&format!("\"iat\":{}", IAT_SECONDS + 3300)));
}

#[tokio::test]
async fn token_request_carries_no_library_identity_headers() {
    let case = fixture(vec![token_json(ACCESS_TOKEN)]).await;
    case.client.token().await.expect("access token");
    let request = &case.server.requests()[0];
    assert!(request.header("x-goog-api-client").is_none());
    assert!(request.header("user-agent").is_none());
    assert!(request.header("authorization").is_none());
}
