//! The `stats` binary end to end, against a local server answering with the document's examples and responses
//! captured from the API

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test may panic"
)]

mod common;

use assert_cmd::Command;
use predicates::prelude::*;
use serde_json::{Value, json};
use wiremock::matchers::{body_json, header, method, path, query_param, query_param_is_missing};
use wiremock::{Mock, MockServer, ResponseTemplate};

const PROFILE: &str = "f67508fb-fd32-414e-8c8c-e1dff7b2eb92";
const WEBHOOK: &str = "wh_01jcq7w8zk5m3n4p6r8t0v2x4z";
const SEASON_NAME: &str = "Vital Signal";
const RANK_NAME: &str = "Champion I";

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

/// Runs the binary off the async runtime, so the local server keeps answering
async fn run(mut command: Command) -> assert_cmd::assert::Assert {
    tokio::task::spawn_blocking(move || command.assert())
        .await
        .unwrap()
}

fn ok(body: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

/// The documented profile, with a ranked record in the season the documented config says is in progress, and that
/// season and its rank in the config under the names [`SEASON_NAME`] and [`RANK_NAME`]. The config answers once
async fn mount_profile_and_config(server: &MockServer) {
    let mut config = common::example_response("get_config");
    let mut profile = common::example_response("get_profile_by_username");
    let record = profile["ranked_season_records"]
        .as_object()
        .unwrap()
        .values()
        .next()
        .unwrap()
        .clone();

    let season = record["season"].as_str().unwrap();
    let rank = record["rank"].as_str().unwrap();
    config["constants"]["slugs"]["current_season"] = json!(season);
    config["seasons"] = json!({ season: renamed(&config["seasons"], SEASON_NAME) });
    config["ranks"] = json!({ rank: renamed(&config["ranks"], RANK_NAME) });
    profile["ranked_season_records"] = json!({ season: record });

    Mock::given(path("/v2/config"))
        .respond_with(ok(config))
        .expect(1)
        .mount(server)
        .await;

    Mock::given(method("GET"))
        .and(path(format!(
            "/v2/profiles/pc/{}",
            profile["username"].as_str().unwrap()
        )))
        .and(header("x-api-key", "scc_test"))
        .respond_with(ok(profile))
        .mount(server)
        .await;
}

/// The first entry of a config collection, with its display name set to `display`
fn renamed(collection: &Value, display: &str) -> Value {
    let mut entry = collection
        .as_object()
        .unwrap()
        .values()
        .next()
        .unwrap()
        .clone();

    entry["display"] = json!(display);
    entry
}

#[tokio::test]
async fn gets_a_profile_by_username_with_its_current_season_rank() {
    let server = MockServer::start().await;
    mount_profile_and_config(&server).await;

    let profile = common::example_response("get_profile_by_username");
    let username = profile["username"].as_str().unwrap();
    let mut command = stats(&server);
    command.args(["profiles", "get", username, "--platform", "pc"]);

    let output = run(command).await.success().get_output().stdout.clone();
    let printed = String::from_utf8(output).unwrap();
    let record = profile["ranked_season_records"]
        .as_object()
        .unwrap()
        .values()
        .next()
        .unwrap();

    assert!(
        printed.starts_with(&format!("{username} (pc)\n")),
        "{printed}"
    );

    assert!(
        printed.contains(&format!("\nRanked, {SEASON_NAME}\n")),
        "{printed}"
    );

    assert!(
        printed.contains(&format!(
            "  rank  {RANK_NAME} ({} RP)\n",
            record["rank_points"]
        )),
        "{printed}"
    );
}

#[tokio::test]
async fn prints_the_api_json_with_json_and_skips_the_config() {
    let server = MockServer::start().await;
    let profile = common::example_response("get_profile");

    Mock::given(path(format!("/v2/profiles/{PROFILE}")))
        .respond_with(ok(profile.clone()))
        .mount(&server)
        .await;

    let mut command = stats(&server);
    command.args(["profiles", "get", PROFILE, "--json"]);

    let output = run(command).await.success().get_output().stdout.clone();
    let printed: Value = serde_json::from_slice(&output).unwrap();
    assert_eq!(printed["username"], profile["username"]);

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1);
}

#[tokio::test]
async fn reports_an_api_error_and_exits_1() {
    let server = MockServer::start().await;

    Mock::given(path("/v2/config"))
        .respond_with(ok(common::example_response("get_config")))
        .mount(&server)
        .await;

    Mock::given(path(format!("/v2/profiles/{PROFILE}")))
        .respond_with(common::example_error("get_profile", 404))
        .mount(&server)
        .await;

    let mut command = stats(&server);
    command.args(["profiles", "get", PROFILE]);

    run(command)
        .await
        .failure()
        .code(1)
        .stdout("")
        .stderr("error: 404 unknown_profile: Profile not found\n");
}

#[tokio::test]
async fn hints_at_login_on_an_authentication_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(common::fixture("unauthorized"))
        .mount(&server)
        .await;

    let mut command = stats(&server);
    command.args(["webhooks", "list"]);

    run(command).await.failure().stderr(
        "error: 401 unauthorized: Unauthorized (request id req_01m8sv3c09fwm8zhxqt9507g4h)\n\
         \x20 hint: run `stats login`, or set STATSCC_API_KEY\n",
    );
}

#[tokio::test]
async fn prints_the_quota_and_when_it_resets_once_it_is_spent() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(common::fixture("quota-exceeded"))
        .mount(&server)
        .await;

    let mut command = stats(&server);
    command.args(["matches", "recent"]);

    run(command).await.failure().code(1).stderr(
        "error: 429 quota_exceeded: The application's quota is used up until the window resets \
         (request id req_01m8swgp01fxjh2dqfsk398p6r)\n\
         \x20 quota: 0 of 250 left, resets Wed, 02 Dec 2026 00:00:00 GMT\n\
         \x20 hint: the quota resets at the time above, and a paid plan raises it\n",
    );
}

#[tokio::test]
async fn names_the_issue_and_hints_at_the_id_form_on_an_invalid_webhook_id() {
    let server = MockServer::start().await;
    Mock::given(path(
        "/v2/webhooks/0193a1f2-0000-7000-8000-000000000001/profiles",
    ))
    .respond_with(common::fixture("invalid-webhook-id"))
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
        "error: 400 validation_failure: Validation failure (request id req_01m8sv5mcr8dx1wq7n4h8ykv62)\n\
         \x20 \"path\".\"webhook_id\": Value must be wh_ followed by a 26-character ULID\n\
         \x20 hint: run `stats webhooks list` for your application's endpoint ids\n",
    );
}

#[tokio::test]
async fn subscribes_profiles_to_a_webhook() {
    let server = MockServer::start().await;
    let added = common::example_response("add_webhook_profiles");

    Mock::given(method("PUT"))
        .and(path(format!("/v2/webhooks/{WEBHOOK}/profiles")))
        .and(body_json(json!({ "profile_ids": ["p1", "p2"] })))
        .respond_with(ok(added.clone()))
        .mount(&server)
        .await;

    let mut command = stats(&server);
    command.args(["webhooks", "profiles", "add", WEBHOOK, "p1", "p2"]);

    let output = run(command).await.success().get_output().stdout.clone();
    let printed = String::from_utf8(output).unwrap();
    assert!(printed.starts_with("Subscribed "), "{printed}");
    assert!(
        printed.ends_with(&format!(
            ", {} already subscribed.\n",
            added["already_subscribed"]
        )),
        "{printed}"
    );
}

#[tokio::test]
async fn lists_every_subscribed_profile_across_pages() {
    let server = MockServer::start().await;
    let route = format!("/v2/webhooks/{WEBHOOK}/profiles");
    let example = common::example_response("list_webhook_profiles");

    let page = |id: &str, created_at: &str, next: Option<&str>| {
        let mut page = example.clone();
        let mut subscription = page["profiles"][0].clone();
        subscription["profile_id"] = json!(id);
        subscription["created_at"] = json!(created_at);
        page["profiles"] = json!([subscription]);
        page["next_cursor"] = json!(next);
        page
    };

    Mock::given(path(route.clone()))
        .and(query_param_is_missing("cursor"))
        .respond_with(ok(page("p1", "2026-11-11T00:00:00Z", Some("c1"))))
        .mount(&server)
        .await;

    Mock::given(path(route))
        .and(query_param("cursor", "c1"))
        .respond_with(ok(page("p2", "2026-11-12T00:00:00Z", None)))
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
    let removed = common::example_response("remove_webhook_profiles");

    Mock::given(method("DELETE"))
        .and(path(format!("/v2/webhooks/{WEBHOOK}/profiles")))
        .respond_with(ok(removed.clone()))
        .mount(&server)
        .await;

    let mut command = stats(&server);
    command.args([
        "webhooks", "profiles", "remove", WEBHOOK, "p1", "p2", "--json",
    ]);

    let output = run(command).await.success().get_output().stdout.clone();
    assert_eq!(serde_json::from_slice::<Value>(&output).unwrap(), removed);
}

#[tokio::test]
async fn ranks_the_standard_board_by_wins_unless_told_otherwise() {
    let server = MockServer::start().await;
    let board = common::example_response("get_standard_leaderboard");

    Mock::given(method("GET"))
        .and(path("/v2/leaderboards/standard"))
        .and(query_param("stat", "wins"))
        .respond_with(ok(board.clone()))
        .mount(&server)
        .await;

    let mut command = stats(&server);
    command.args(["leaderboards", "standard", "--json"]);

    let output = run(command).await.success().get_output().stdout.clone();
    let entries = serde_json::from_slice::<Value>(&output).unwrap();
    assert_eq!(entries[0]["position"], board["entries"][0]["position"]);
}

#[test]
fn a_usage_error_exits_2_without_presenting_the_environment_key_as_a_flag() {
    Command::cargo_bin("stats")
        .unwrap()
        .env("STATSCC_API_KEY", "scc_test")
        .args(["profiles", "get"])
        .assert()
        .failure()
        .code(2)
        .stderr(predicate::str::contains(
            "Usage: stats profiles get <PROFILE>",
        ))
        .stderr(predicate::str::contains("scc_test").not());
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
            "the webhook secret is not base64, after an optional `whsec_` prefix",
        ));
}
