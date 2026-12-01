//! Retries, errors and response state against a local server

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test may panic"
)]

mod common;

use std::time::{Duration, Instant, UNIX_EPOCH};

use statscc::types::ValidationKind;
use statscc::{Error, StatsCC};
use wiremock::matchers::any;
use wiremock::{Mock, MockServer, ResponseTemplate};

const MATCH: &str = "7d1faf77-1b21-4ad3-b6df-3368e087a9f4";

/// Answers the next request with `response`, once
async fn then(server: &MockServer, response: ResponseTemplate) {
    Mock::given(any())
        .respond_with(response)
        .up_to_n_times(1)
        .mount(server)
        .await;
}

fn match_found() -> ResponseTemplate {
    common::json_response(200, common::example_response("get_match").unwrap())
}

async fn request_count(server: &MockServer) -> usize {
    server.received_requests().await.unwrap().len()
}

#[tokio::test]
async fn retries_a_server_error_after_backing_off() {
    let (server, client) = common::server().await;
    then(&server, common::example_error("get_match", 503)).await;
    then(&server, match_found()).await;

    let started = Instant::now();
    let found = client.matches().get(MATCH).await.unwrap();
    let waited = started.elapsed();

    assert_eq!(found.id, MATCH);
    assert!(waited >= Duration::from_millis(375), "waited {waited:?}");
    assert_eq!(request_count(&server).await, 2);
}

#[tokio::test]
async fn waits_out_retry_after_then_gives_up_on_a_rate_limit() {
    let (server, client) = common::server().await;
    common::respond_with(&server, common::fixture("rate-limited")).await;

    let started = Instant::now();
    let error = client
        .matches()
        .get(MATCH)
        .max_retries(1)
        .await
        .unwrap_err();

    let waited = started.elapsed();

    let Error::RateLimit(api) = &error else {
        panic!("{error:?}")
    };

    assert_eq!(api.retry_after, Some(Duration::from_secs(1)));
    assert_eq!(api.rate_limit.map(|rate| rate.remaining), Some(0));
    assert!(waited >= Duration::from_secs(1), "waited {waited:?}");
    assert_eq!(request_count(&server).await, 2);
}

#[tokio::test]
async fn never_retries_quota_exceeded() {
    let (server, client) = common::server().await;
    common::respond_with(&server, common::fixture("quota-exceeded")).await;

    let error = client.matches().get(MATCH).await.unwrap_err();
    let Error::QuotaExceeded(api) = &error else {
        panic!("{error:?}")
    };

    let quota = api.quota.unwrap();
    assert_eq!((quota.limit, quota.remaining), (250, 0));
    assert_eq!(
        quota.reset_at,
        UNIX_EPOCH + Duration::from_secs(1_796_169_600)
    );

    assert_eq!(api.retry_after, Some(Duration::from_secs(5_908)));
    assert_eq!(
        error.request_id().map(|id| id.as_str()),
        Some("req_01m8sv5sxqjjfk0ps2rp0x27f4")
    );

    assert_eq!(request_count(&server).await, 1);
}

#[tokio::test]
async fn returns_at_once_when_retry_after_is_past_the_max_retry_delay() {
    let (server, client) = common::server().await;
    common::respond_with(
        &server,
        common::example_error("get_match", 503).insert_header("retry-after", "120"),
    )
    .await;

    let started = Instant::now();
    let error = client.matches().get(MATCH).await.unwrap_err();
    assert!(matches!(error, Error::InternalServer(_)), "{error:?}");
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(request_count(&server).await, 1);
}

#[tokio::test]
async fn does_not_retry_a_client_error() {
    let (server, client) = common::server().await;
    common::respond_with(&server, common::example_error("get_match", 404)).await;

    let error = client.matches().get(MATCH).await.unwrap_err();
    assert!(matches!(&error, Error::NotFound(_)), "{error:?}");
    assert_eq!(request_count(&server).await, 1);
}

#[tokio::test]
async fn takes_max_retries_per_request_and_per_client() {
    let (server, client) = common::server().await;
    common::respond_with(
        &server,
        common::example_error("get_match", 503).insert_header("retry-after", "0"),
    )
    .await;

    client
        .matches()
        .get(MATCH)
        .max_retries(0)
        .await
        .unwrap_err();

    assert_eq!(request_count(&server).await, 1);

    let client = StatsCC::builder()
        .base_url(server.uri())
        .max_retries(4)
        .build()
        .unwrap();

    client.matches().get(MATCH).await.unwrap_err();
    assert_eq!(request_count(&server).await, 1 + 5);
}

#[tokio::test]
async fn retries_a_timed_out_attempt() {
    let (server, client) = common::server().await;
    then(&server, match_found().set_delay(Duration::from_secs(2))).await;
    then(&server, match_found()).await;

    let found = client
        .matches()
        .get(MATCH)
        .timeout(Duration::from_millis(200))
        .await
        .unwrap();

    assert_eq!(found.id, MATCH);
    assert_eq!(request_count(&server).await, 2);
}

#[tokio::test]
async fn reports_a_timeout_once_retries_run_out() {
    let (server, client) = common::server().await;
    common::respond_with(&server, match_found().set_delay(Duration::from_secs(2))).await;

    let error = client
        .matches()
        .get(MATCH)
        .timeout(Duration::from_millis(100))
        .max_retries(0)
        .await
        .unwrap_err();

    assert!(
        matches!(error, Error::Timeout(timeout) if timeout == Duration::from_millis(100)),
        "{error:?}"
    );
}

#[tokio::test]
async fn reports_a_connection_failure() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);

    let client = StatsCC::builder()
        .base_url(format!("http://{address}"))
        .max_retries(0)
        .build()
        .unwrap();

    let error = client.matches().get(MATCH).await.unwrap_err();
    assert!(matches!(error, Error::Connection(_)), "{error:?}");
    assert_eq!(error.status(), None);
}

#[tokio::test]
async fn keeps_the_latest_response_state() {
    let (server, client) = common::server().await;
    common::respond_with(&server, common::fixture("quota-state")).await;

    assert!(client.last_response().is_none());
    let response = client
        .profiles()
        .list_sessions("f7620ddb-6683-46b2-9215-dc63039c9cc8")
        .with_response()
        .await
        .unwrap();

    assert!(response.data.is_empty());
    assert_eq!(response.response.status, 200);

    let last = client.clone().last_response().unwrap();
    assert_eq!(
        last.request_id.as_ref().map(|id| id.as_str()),
        Some("req_01m8sv3yjgzreyy0nbry6wzk2k")
    );

    let rate_limit = last.rate_limit.unwrap();
    assert_eq!(
        (rate_limit.limit, rate_limit.remaining, rate_limit.reset),
        (2, 1, 1)
    );

    assert_eq!(last.quota.unwrap().remaining, 133);
}

#[tokio::test]
async fn records_a_failed_response_as_the_latest_too() {
    let (server, client) = common::server().await;
    common::respond_with(&server, common::fixture("missing-scope")).await;

    client.matches().get(MATCH).await.unwrap_err();
    let last = client.last_response().unwrap();
    assert_eq!(last.status, 403);
    assert_eq!(
        last.request_id.as_ref().map(|id| id.as_str()),
        Some("req_01m8sv3bxa6hkw3asryc0fx4df")
    );
}

#[tokio::test]
async fn reads_validation_issues() {
    let (server, client) = common::server().await;
    common::respond_with(&server, common::fixture("limit-too-large")).await;

    let error = client.matches().get(MATCH).await.unwrap_err();
    let Error::Validation(api) = &error else {
        panic!("{error:?}")
    };

    assert_eq!(api.issues.len(), 1);
    assert_eq!(api.issues[0].kind, ValidationKind::TooLarge);
}

#[tokio::test]
async fn maps_each_documented_and_captured_error_to_its_variant() {
    type Check = fn(&Error) -> bool;

    let cases: [(ResponseTemplate, Check); 8] = [
        (common::example_error("get_profile", 400), |e| {
            matches!(e, Error::Validation(_))
        }),
        (common::example_error("get_profile", 401), |e| {
            matches!(e, Error::Authentication(_))
        }),
        (common::fixture("missing-scope"), |e| {
            matches!(e, Error::MissingScope(_))
        }),
        (common::example_error("get_profile", 403), |e| {
            matches!(e, Error::PermissionDenied(_))
        }),
        (common::example_error("get_profile", 404), |e| {
            matches!(e, Error::NotFound(_))
        }),
        (common::example_error("update_profile", 409), |e| {
            matches!(e, Error::Conflict(_))
        }),
        (
            common::fixture("unknown-webhook"),
            |e| matches!(e, Error::NotFound(api) if api.kind == "unknown_webhook"),
        ),
        (
            common::fixture("invalid-webhook-id"),
            |e| matches!(e, Error::Validation(api) if api.issues[0].kind == ValidationKind::InvalidId),
        ),
    ];

    for (response, check) in cases {
        let (server, client) = common::server().await;
        common::respond_with(&server, response).await;

        let error = client
            .matches()
            .get(MATCH)
            .max_retries(0)
            .await
            .unwrap_err();

        assert!(check(&error), "{error:?}");
    }
}
