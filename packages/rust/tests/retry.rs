//! Retries, errors and response state against a mock server

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod common;

use std::time::{Duration, Instant, UNIX_EPOCH};

use serde_json::json;
use statscc::types::RequestId;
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

fn match_body() -> serde_json::Value {
    common::example_response("get_match").unwrap()
}

async fn request_count(server: &MockServer) -> usize {
    server.received_requests().await.unwrap().len()
}

#[tokio::test]
async fn retries_a_server_error_then_succeeds() {
    let (server, client) = common::server().await;
    then(
        &server,
        common::api_error(503, "overloaded").insert_header("retry-after", "0"),
    )
    .await;

    then(&server, common::json_response(200, match_body())).await;

    let found = client.matches().get(MATCH).await.unwrap();
    assert_eq!(found.id, MATCH);
    assert_eq!(request_count(&server).await, 2);
}

#[tokio::test]
async fn backs_off_without_retry_after() {
    let (server, client) = common::server().await;
    then(&server, ResponseTemplate::new(500)).await;
    then(&server, common::json_response(200, match_body())).await;

    let started = Instant::now();
    client.matches().get(MATCH).await.unwrap();
    let waited = started.elapsed();
    assert!(waited >= Duration::from_millis(375), "waited {waited:?}");
    assert_eq!(request_count(&server).await, 2);
}

#[tokio::test]
async fn gives_up_on_rate_limits_once_retries_run_out() {
    let (server, client) = common::server().await;
    common::respond_with(
        &server,
        common::api_error(429, "rate_limited").insert_header("retry-after", "0"),
    )
    .await;

    let error = client.matches().get(MATCH).await.unwrap_err();
    let Error::RateLimit(api) = &error else {
        panic!("{error:?}")
    };

    assert_eq!(api.retry_after, Some(Duration::ZERO));
    assert_eq!(api.request_id, Some(common::request_id()));
    assert_eq!(request_count(&server).await, 3);
}

#[tokio::test]
async fn never_retries_quota_exceeded() {
    let (server, client) = common::server().await;
    common::respond_with(
        &server,
        common::api_error(429, "quota_exceeded")
            .insert_header("retry-after", "0")
            .insert_header("x-quota-limit", "10000")
            .insert_header("x-quota-remaining", "0")
            .insert_header("x-quota-reset", "1800000000"),
    )
    .await;

    let error = client.matches().get(MATCH).await.unwrap_err();
    let Error::QuotaExceeded(api) = &error else {
        panic!("{error:?}")
    };

    let quota = api.quota.unwrap();
    assert_eq!((quota.limit, quota.remaining), (10_000, 0));
    assert_eq!(
        quota.reset_at,
        UNIX_EPOCH + Duration::from_secs(1_800_000_000)
    );

    assert_eq!(error.kind(), Some("quota_exceeded"));
    assert_eq!(error.status(), Some(429));
    assert_eq!(request_count(&server).await, 1);
}

#[tokio::test]
async fn returns_at_once_when_retry_after_is_past_the_max_retry_delay() {
    let (server, client) = common::server().await;
    common::respond_with(
        &server,
        common::api_error(503, "overloaded").insert_header("retry-after", "120"),
    )
    .await;

    let started = Instant::now();
    let error = client.matches().get(MATCH).await.unwrap_err();
    assert!(matches!(error, Error::InternalServer(_)), "{error:?}");
    assert!(started.elapsed() < Duration::from_secs(5));
    assert_eq!(request_count(&server).await, 1);
}

#[tokio::test]
async fn does_not_retry_client_errors() {
    let (server, client) = common::server().await;
    common::respond_with(&server, common::api_error(404, "unknown_match")).await;

    let error = client.matches().get(MATCH).await.unwrap_err();
    assert!(
        matches!(&error, Error::NotFound(api) if api.kind == "unknown_match"),
        "{error:?}"
    );

    assert_eq!(error.request_id(), Some(&common::request_id()));
    assert_eq!(
        error.to_string(),
        "404 unknown_match: unknown_match message (request id req_01jcq7w8zk5m3n4p6r8t0v2x4z)"
    );

    assert_eq!(request_count(&server).await, 1);
}

#[tokio::test]
async fn takes_max_retries_per_request_and_per_client() {
    let (server, client) = common::server().await;
    common::respond_with(
        &server,
        common::api_error(503, "overloaded").insert_header("retry-after", "0"),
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
    then(
        &server,
        common::json_response(200, match_body()).set_delay(Duration::from_secs(2)),
    )
    .await;

    then(&server, common::json_response(200, match_body())).await;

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
    common::respond_with(
        &server,
        common::json_response(200, match_body()).set_delay(Duration::from_secs(2)),
    )
    .await;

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
    common::respond_with(
        &server,
        common::json_response(200, match_body())
            .insert_header("x-request-id", common::REQUEST_ID)
            .insert_header("ratelimit-limit", "60")
            .insert_header("ratelimit-remaining", "59")
            .insert_header("ratelimit-reset", "1")
            .insert_header("x-quota-limit", "10000")
            .insert_header("x-quota-remaining", "9999")
            .insert_header("x-quota-reset", "1800000000"),
    )
    .await;

    assert!(client.last_response().is_none());
    let response = client.matches().get(MATCH).with_response().await.unwrap();
    assert_eq!(response.data.id, MATCH);
    assert_eq!(response.response.status, 200);
    assert_eq!(response.response.request_id, Some(common::request_id()));

    let last = client.clone().last_response().unwrap();
    assert_eq!(last.request_id, Some(common::request_id()));
    let rate_limit = last.rate_limit.unwrap();
    assert_eq!(
        (rate_limit.limit, rate_limit.remaining, rate_limit.reset),
        (60, 59, 1)
    );

    assert_eq!(last.quota.unwrap().remaining, 9_999);
}

#[tokio::test]
async fn records_failed_responses_as_the_latest_too() {
    let (server, client) = common::server().await;
    common::respond_with(
        &server,
        common::api_error(404, "unknown_match")
            .insert_header("x-request-id", "req_01jcq7w8zk5m3n4p6r8t0v2x4y"),
    )
    .await;

    client.matches().get(MATCH).await.unwrap_err();
    let last = client.last_response().unwrap();
    assert_eq!(last.status, 404);
    assert_eq!(
        last.request_id,
        Some(RequestId("req_01jcq7w8zk5m3n4p6r8t0v2x4y".to_owned()))
    );
}

#[tokio::test]
async fn reads_validation_issues() {
    let (server, client) = common::server().await;
    common::respond_with(
		&server,
		common::json_response(
			400,
			json!({
				"kind": "validation_failure",
				"message": "Validation failure",
				"issues": [{ "kind": "too_large", "message": "Value must be less than or equal to 100", "path": ["query", "limit"] }],
			}),
		),
	)
	.await;

    let error = client.matches().get(MATCH).await.unwrap_err();
    let Error::Validation(api) = &error else {
        panic!("{error:?}")
    };

    assert_eq!(api.issues.len(), 1);
    assert_eq!(api.issues[0].kind, statscc::types::ValidationKind::TooLarge);
}

#[tokio::test]
async fn maps_each_status_to_its_variant() {
    type Check = fn(&Error) -> bool;
    let cases: [(u16, &str, Check); 6] = [
        (401, "unauthorized", |e| {
            matches!(e, Error::Authentication(_))
        }),
        (403, "missing_scope", |e| {
            matches!(e, Error::MissingScope(_))
        }),
        (403, "profile_not_allowed", |e| {
            matches!(e, Error::PermissionDenied(_))
        }),
        (409, "profile_update_too_soon", |e| {
            matches!(e, Error::Conflict(_))
        }),
        (400, "malformed_body", |e| matches!(e, Error::BadRequest(_))),
        (418, "teapot", |e| matches!(e, Error::Api(_))),
    ];

    for (status, kind, check) in cases {
        let (server, client) = common::server().await;
        common::respond_with(&server, common::api_error(status, kind)).await;
        let error = client.matches().get(MATCH).await.unwrap_err();
        assert!(check(&error), "{status} {kind}: {error:?}");
        assert_eq!(error.kind(), Some(kind));
    }
}
