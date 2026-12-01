//! The `stats` binary end to end, against a mock API

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::{Value, json};
use wiremock::matchers::{body_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const PROFILE: &str = "f67508fb-fd32-414e-8c8c-e1dff7b2eb92";
const WEBHOOK: &str = "wh_01jcq7w8zk5m3n4p6r8t0v2x4z";

fn profile() -> Value {
    json!({
        "id": PROFILE, "user_id": PROFILE, "username": "Nordwind", "platform": "pc", "level": 312, "hs": 61.5,
        "bans": [], "external_bans": [], "entitlements": [], "fetched_at": "2026-11-12T20:00:00Z",
        "legend_season_records": {}, "platform_profiles": [], "season_datacenter_records": {}, "season_mode_records": {},
        "ranked_season_records": {
            "y10s4": { "season": "y10s4", "rank": "champion", "rank_points": 5120, "max_rank": "champion", "max_rank_points": 5300 },
        },
        "settings": { "all_aliases_hidden": false, "username_aliases": { "all_hidden": false, "some_hidden": false } },
        "top_operators": {}, "username_history": [], "views": 10,
    })
}

/// The binary with its key and base URL from the environment, as CI would run it
fn stats(server: &MockServer) -> Command {
    let mut command = Command::cargo_bin("stats").unwrap();
    command
        .env("STATSCC_API_KEY", "scc_test")
        .env("STATSCC_BASE_URL", server.uri())
        .env("NO_COLOR", "1")
        .env_remove("STATSCC_WEBHOOK_SECRET");

    command
}

/// Runs the binary off the async runtime, so the mock server keeps answering
async fn run(mut command: Command) -> assert_cmd::assert::Assert {
    tokio::task::spawn_blocking(move || command.assert())
        .await
        .unwrap()
}

#[tokio::test]
async fn gets_a_profile_by_username_with_the_key_from_the_environment() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v2/profiles/pc/Nordwind"))
        .and(header("x-api-key", "scc_test"))
        .respond_with(ResponseTemplate::new(200).set_body_json(profile()))
        .mount(&server)
        .await;

    let mut command = stats(&server);
    command.args(["profiles", "get", "Nordwind", "--platform", "pc"]);
    run(command).await.success().stdout(format!(
        "Nordwind (pc)\n  id         {PROFILE}\n  level      312\n  headshots  61.5%\n\n\
			 Ranked, y10s4\n  rank  champion (5120 RP)\n  peak  champion (5300 RP)\n"
    ));
}

#[tokio::test]
async fn prints_the_api_json_with_json() {
    let server = MockServer::start().await;
    Mock::given(path(format!("/v2/profiles/{PROFILE}")))
        .respond_with(ResponseTemplate::new(200).set_body_json(profile()))
        .mount(&server)
        .await;

    let mut command = stats(&server);
    command.args(["profiles", "get", PROFILE, "--json"]);
    let output = run(command).await.success().get_output().stdout.clone();
    let printed: Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(printed["username"], "Nordwind");
    assert_eq!(
        printed["ranked_season_records"]["y10s4"]["rank_points"],
        5120
    );
}

#[tokio::test]
async fn reports_an_api_error_with_its_request_id() {
    let server = MockServer::start().await;
    Mock::given(path(format!("/v2/profiles/{PROFILE}")))
		.respond_with(ResponseTemplate::new(404).set_body_json(json!({
			"kind": "unknown_profile", "message": "No profile has this id", "request_id": "req_01jcq7w8zk5m3n4p6r8t0v2x4z",
		})))
		.mount(&server)
		.await;

    let mut command = stats(&server);
    command.args(["profiles", "get", PROFILE]);
    run(command)
		.await
		.failure()
		.code(1)
		.stdout("")
		.stderr("error: 404 unknown_profile: No profile has this id (request id req_01jcq7w8zk5m3n4p6r8t0v2x4z)\n");
}

#[tokio::test]
async fn hints_at_login_on_an_authentication_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(
            ResponseTemplate::new(401)
                .set_body_json(json!({ "kind": "unauthorized", "message": "Unknown API key" })),
        )
        .mount(&server)
        .await;

    let mut command = stats(&server);
    command.args(["webhooks", "list"]);
    run(command)
        .await
        .failure()
        .stderr(predicate::str::contains("hint: run `stats login`"));
}

#[tokio::test]
async fn names_the_issue_and_hints_at_the_id_form_on_an_invalid_webhook_id() {
    let server = MockServer::start().await;
    Mock::given(path(
        "/v2/webhooks/0193a1f2-0000-7000-8000-000000000001/profiles",
    ))
    .respond_with(ResponseTemplate::new(400).set_body_json(json!({
        "kind": "validation_failure",
        "message": "Validation failure",
        "issues": [{
            "path": ["path", "webhook_id"],
            "kind": "invalid_id",
            "message": "Value must be wh_ followed by a 26-character ULID",
        }],
        "request_id": "req_01jcq7w8zk5m3n4p6r8t0v2x4z",
    })))
    .mount(&server)
    .await;

    let mut command = stats(&server);
    command.args([
        "webhooks",
        "profiles",
        "list",
        "0193a1f2-0000-7000-8000-000000000001",
    ]);

    run(command).await.failure().code(1).stdout("").stderr(
		"error: 400 validation_failure: Validation failure (request id req_01jcq7w8zk5m3n4p6r8t0v2x4z)\n\
		 \x20 \"path\".\"webhook_id\": Value must be wh_ followed by a 26-character ULID\n\
		 \x20 hint: run `stats webhooks list` for your application's endpoint ids\n",
	);
}

#[tokio::test]
async fn subscribes_profiles_to_a_webhook() {
    let server = MockServer::start().await;
    Mock::given(method("PUT"))
        .and(path(format!("/v2/webhooks/{WEBHOOK}/profiles")))
        .and(body_json(json!({ "profile_ids": ["p1", "p2"] })))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "added": 1, "already_subscribed": 1 })),
        )
        .mount(&server)
        .await;

    let mut command = stats(&server);
    command.args(["webhooks", "profiles", "add", WEBHOOK, "p1", "p2"]);
    run(command)
        .await
        .success()
        .stdout("Subscribed 1 profile, 1 already subscribed.\n");
}

#[tokio::test]
async fn lists_every_subscribed_profile_across_pages() {
    let server = MockServer::start().await;
    let route = format!("/v2/webhooks/{WEBHOOK}/profiles");
    Mock::given(path(route.clone()))
		.and(query_param("cursor", "c1"))
		.respond_with(ResponseTemplate::new(200).set_body_json(json!({
			"profiles": [{ "profile_id": "p2", "created_at": "2026-11-12T00:00:00Z" }], "next_cursor": null,
		})))
		.mount(&server)
		.await;
    Mock::given(path(route))
		.respond_with(ResponseTemplate::new(200).set_body_json(json!({
			"profiles": [{ "profile_id": "p1", "created_at": "2026-11-11T00:00:00Z" }], "next_cursor": "c1",
		})))
		.mount(&server)
		.await;

    let mut command = stats(&server);
    command.args(["webhooks", "profiles", "list", WEBHOOK]);
    run(command).await.success().stdout(
        "PROFILE  SUBSCRIBED\np1       2026-11-11T00:00:00Z\np2       2026-11-12T00:00:00Z\n",
    );
}

#[tokio::test]
async fn unsubscribes_profiles_as_json() {
    let server = MockServer::start().await;
    Mock::given(method("DELETE"))
        .and(path(format!("/v2/webhooks/{WEBHOOK}/profiles")))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "removed": 2 })))
        .mount(&server)
        .await;

    let mut command = stats(&server);
    command.args([
        "webhooks", "profiles", "remove", WEBHOOK, "p1", "p2", "--json",
    ]);

    let output = run(command).await.success().get_output().stdout.clone();
    assert_eq!(
        serde_json::from_slice::<Value>(&output).unwrap(),
        json!({ "removed": 2 })
    );
}

#[test]
fn listen_needs_a_secret() {
    Command::cargo_bin("stats")
        .unwrap()
        .env_remove("STATSCC_WEBHOOK_SECRET")
        .args(["webhooks", "listen"])
        .assert()
        .failure()
        .code(2)
        .stderr(predicate::str::contains("--secret <WHSEC>"));
}

#[test]
fn listen_refuses_a_malformed_secret() {
    Command::cargo_bin("stats")
        .unwrap()
        .args(["webhooks", "listen", "--secret", "whsec_!!!", "--port", "0"])
        .assert()
        .failure()
        .stderr(predicate::str::contains(
            "the webhook secret is not `whsec_` followed by base64",
        ));
}
