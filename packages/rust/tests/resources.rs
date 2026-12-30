//! Every resource method against a mock server: the request it sends and the documented response it decodes

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test may panic"
)]

mod common;

use std::collections::BTreeSet;
use std::future::Future;
use std::pin::Pin;

use serde_json::{Value, json};
use statscc::types::*;
use statscc::{ConfigParams, StatsCC};
use wiremock::ResponseTemplate;

const PROFILE: &str = "f67508fb-fd32-414e-8c8c-e1dff7b2eb92";
const MATCH: &str = "7d1faf77-1b21-4ad3-b6df-3368e087a9f4";
const WEBHOOK: &str = "wh_01jcq7w8zk5m3n4p6r8t0v2x4z";

type Call = fn(StatsCC) -> Pin<Box<dyn Future<Output = statscc::Result<()>> + Send>>;

/// One operation: how the SDK calls it, and the request it must send
struct Case {
    operation: &'static str,
    call: Call,
    method: &'static str,
    path: String,
    query: &'static [(&'static str, &'static str)],
    headers: &'static [(&'static str, &'static str)],
    body: Option<Value>,
}

macro_rules! call {
    (|$client:ident| $body:expr) => {
        |$client: StatsCC| Box::pin(async move { $body.await.map(|_| ()) })
    };
}

fn case(
    operation: &'static str,
    method: &'static str,
    path: impl Into<String>,
    call: Call,
) -> Case {
    Case {
        operation,
        call,
        method,
        path: path.into(),
        query: &[],
        headers: &[],
        body: None,
    }
}

impl Case {
    fn query(mut self, query: &'static [(&'static str, &'static str)]) -> Self {
        self.query = query;
        self
    }

    fn headers(mut self, headers: &'static [(&'static str, &'static str)]) -> Self {
        self.headers = headers;
        self
    }

    fn body(mut self, body: Value) -> Self {
        self.body = Some(body);
        self
    }
}

/// Every operation in `openapi/siege.json`
fn document_cases() -> Vec<Case> {
    vec![
        case(
            "get_config",
            "GET",
            "/v2/config",
            call!(|c| c.config().get().params(ConfigParams::locale("fr"))),
        )
        .headers(&[("x-locale", "fr")]),
        case(
            "get_config_objects",
            "GET",
            "/v2/config/objects",
            call!(|c| c.config().objects()),
        ),
        case(
            "get_profile",
            "GET",
            format!("/v2/profiles/{PROFILE}"),
            call!(|c| c.profiles().get(PROFILE).params(GetProfileQuery {
                increment_views: Some(false)
            })),
        )
        .query(&[("increment_views", "false")]),
        case(
            "get_profile_by_username",
            "GET",
            "/v2/profiles/pc/Some%20Name%2F1",
            call!(|c| c.profiles().get_by_username("pc", "Some Name/1")),
        ),
        case(
            "get_profile_by_vanity",
            "GET",
            "/v2/profiles/vanity/nordwind",
            call!(|c| c.profiles().get_by_vanity("nordwind")),
        ),
        case(
            "search_profiles",
            "GET",
            "/v2/profiles/search",
            call!(|c| c.profiles().search(SearchProfilesQuery {
                username: "nordwind".into(),
                platform: "pc".into(),
                include_aliases: None,
                force: None,
                limit: Some(5),
            })),
        )
        .query(&[("username", "nordwind"), ("platform", "pc"), ("limit", "5")]),
        case(
            "batch_profiles",
            "POST",
            "/v2/profiles/batch",
            call!(|c| c.profiles().batch(BatchProfilesBody {
                profile_ids: vec![PROFILE.into()]
            })),
        )
        .body(json!({ "profile_ids": [PROFILE] })),
        case(
            "get_profile_summary",
            "GET",
            format!("/v2/profiles/{PROFILE}/summary"),
            call!(|c| c
                .profiles()
                .get_summary(PROFILE)
                .params(GetProfileSummaryQuery {
                    playlist: Some("ranked".into()),
                    ..Default::default()
                })),
        )
        .query(&[("playlist", "ranked")]),
        case(
            "get_profile_matches",
            "GET",
            format!("/v2/profiles/{PROFILE}/matches"),
            call!(|c| c
                .profiles()
                .list_matches(PROFILE)
                .params(GetProfileMatchesQuery {
                    season: Some("system-override".into()),
                    limit: Some(5),
                    ..Default::default()
                })),
        )
        .query(&[("season", "system-override"), ("limit", "5")]),
        case(
            "get_profile_encounters",
            "GET",
            format!("/v2/profiles/{PROFILE}/encounters"),
            call!(|c| c
                .profiles()
                .list_encounters(PROFILE)
                .params(GetProfileEncountersQuery {
                    limit: Some(3),
                    ..Default::default()
                })),
        )
        .query(&[("limit", "3")]),
        case(
            "get_profile_maps",
            "GET",
            format!("/v2/profiles/{PROFILE}/maps"),
            call!(|c| c.profiles().list_maps(PROFILE)),
        ),
        case(
            "get_profile_operators",
            "GET",
            format!("/v2/profiles/{PROFILE}/operators"),
            call!(|c| c
                .profiles()
                .list_operators(PROFILE)
                .params(GetProfileOperatorsQuery {
                    map: Some("club-house".into()),
                    ..Default::default()
                })),
        )
        .query(&[("map", "club-house")]),
        case(
            "get_profile_datacenters",
            "GET",
            format!("/v2/profiles/{PROFILE}/datacenters"),
            call!(|c| c.profiles().list_datacenters(PROFILE)),
        ),
        case(
            "get_profile_sessions",
            "GET",
            format!("/v2/profiles/{PROFILE}/sessions"),
            call!(|c| c
                .profiles()
                .list_sessions(PROFILE)
                .params(GetProfileSessionsQuery {
                    playlist: Some("ranked-solo".into()),
                    ..Default::default()
                })),
        )
        .query(&[("playlist", "ranked-solo")]),
        case(
            "get_profile_wrapped",
            "GET",
            format!("/v2/profiles/{PROFILE}/wrapped"),
            call!(|c| c.profiles().get_wrapped(PROFILE)),
        ),
        case(
            "get_profile_wrapped_platforms",
            "GET",
            format!("/v2/profiles/{PROFILE}/wrapped/platforms"),
            call!(|c| c.profiles().list_wrapped_platforms(PROFILE)),
        ),
        case(
            "update_profile",
            "POST",
            format!("/v2/profiles/{PROFILE}/update"),
            call!(|c| c.profiles().request_update(PROFILE)),
        ),
        case(
            "get_match",
            "GET",
            format!("/v2/matches/{MATCH}"),
            call!(|c| c.matches().get(MATCH)),
        ),
        case(
            "batch_matches",
            "POST",
            "/v2/matches/batch",
            call!(|c| c.matches().batch(BatchMatchesBody {
                match_ids: vec![MATCH.into()]
            })),
        )
        .body(json!({ "match_ids": [MATCH] })),
        case(
            "get_recent_matches",
            "GET",
            "/v2/matches/recent",
            call!(|c| c.matches().list_recent()),
        ),
        case(
            "get_ranked_leaderboard",
            "GET",
            "/v2/leaderboards/ranked",
            call!(|c| c.leaderboards().get_ranked(GetRankedLeaderboardQuery {
                stat: "rp".into(),
                platform: "pc".into(),
                page: Some(2),
                per_page: None,
                season: None,
            })),
        )
        .query(&[("stat", "rp"), ("platform", "pc"), ("page", "2")]),
        case(
            "get_level_leaderboard",
            "GET",
            "/v2/leaderboards/level",
            call!(|c| c.leaderboards().get_level(GetLevelLeaderboardQuery {
                platform: "console".into(),
                page: None,
                per_page: None,
            })),
        )
        .query(&[("platform", "console")]),
        case(
            "get_mode_leaderboard",
            "GET",
            "/v2/leaderboards/modes/ranked-bomb",
            // a slug read from the config is a reference, which the parameter takes as it is
            call!(|c| {
                let mode = ModeSlug::from("ranked-bomb");

                c.leaderboards().get_mode(
                    &mode,
                    GetModeLeaderboardQuery {
                        stat: "kills".into(),
                        platform: "pc".into(),
                        page: None,
                        per_page: None,
                        season: None,
                    },
                )
            }),
        )
        .query(&[("stat", "kills"), ("platform", "pc")]),
        case(
            "get_playlist_leaderboard",
            "GET",
            "/v2/leaderboards/playlists/ranked",
            call!(|c| c.leaderboards().get_playlist(
                "ranked",
                GetPlaylistLeaderboardQuery {
                    stat: "rp".into(),
                    platform: "pc".into(),
                    region: Some("emea".into()),
                    page: None,
                    per_page: None,
                    season: None,
                }
            )),
        )
        .query(&[("stat", "rp"), ("platform", "pc"), ("region", "emea")]),
        case(
            "get_rank_distribution",
            "GET",
            "/v2/distributions/ranks",
            call!(|c| c
                .distributions()
                .get_ranks()
                .params(GetRankDistributionQuery {
                    platform: Some("pc".into()),
                    playlist: Some("ranked-solo".into()),
                    ..Default::default()
                })),
        )
        .query(&[("platform", "pc"), ("playlist", "ranked-solo")]),
        case(
            "get_community_wrapped",
            "GET",
            "/v2/distributions/wrapped",
            call!(|c| c.distributions().get_wrapped()),
        ),
        case("get_stats", "GET", "/v2/stats", call!(|c| c.stats().get())),
        case(
            "get_ban_timeline",
            "GET",
            "/v2/bans/timeline",
            call!(|c| c.bans().get_timeline(GetBanTimelineQuery {
                interval: BanTimelineInterval::Day
            })),
        )
        .query(&[("interval", "day")]),
        case(
            "search_items",
            "GET",
            "/v2/items",
            call!(|c| c.items().search().params(SearchItemsQuery {
                tags: vec!["Y8S3,Y8S4".into(), "rarity_legendary".into()],
                sort: Some(SearchItemsQuerySort::Name),
                per_page: Some(10),
                ..Default::default()
            })),
        )
        .query(&[
            ("tags", "Y8S3,Y8S4"),
            ("tags", "rarity_legendary"),
            ("sort", "name"),
            ("per_page", "10"),
        ]),
        case(
            "get_item",
            "GET",
            "/v2/items/12345",
            call!(|c| c.items().get("12345")),
        ),
        case(
            "list_webhooks",
            "GET",
            "/v2/webhooks",
            call!(|c| c.webhooks().list()),
        ),
        case(
            "list_webhook_profiles",
            "GET",
            format!("/v2/webhooks/{WEBHOOK}/profiles"),
            call!(|c| c.webhooks().profiles().list(&WEBHOOK.into()).params(
                ListWebhookProfilesQuery {
                    cursor: Some("abc".into())
                }
            )),
        )
        .query(&[("cursor", "abc")]),
        case(
            "add_webhook_profiles",
            "PUT",
            format!("/v2/webhooks/{WEBHOOK}/profiles"),
            call!(|c| c.webhooks().profiles().add(
                &WEBHOOK.into(),
                WebhookProfilesBody {
                    profile_ids: vec![PROFILE.into()]
                }
            )),
        )
        .body(json!({ "profile_ids": [PROFILE] })),
        case(
            "remove_webhook_profiles",
            "DELETE",
            format!("/v2/webhooks/{WEBHOOK}/profiles"),
            call!(|c| c.webhooks().profiles().remove(
                &WEBHOOK.into(),
                WebhookProfilesBody {
                    profile_ids: vec![PROFILE.into()]
                }
            )),
        )
        .body(json!({ "profile_ids": [PROFILE] })),
    ]
}

#[test]
fn every_operation_in_the_document_has_a_method() {
    let documented: BTreeSet<String> = common::operations()
        .into_iter()
        .map(|(_, _, id)| id)
        .collect();

    let covered: BTreeSet<String> = document_cases()
        .iter()
        .map(|case| case.operation.to_owned())
        .collect();

    let missing: Vec<_> = documented.difference(&covered).collect();
    let unknown: Vec<_> = covered.difference(&documented).collect();
    assert!(
        missing.is_empty(),
        "operations in openapi/siege.json with no method: {missing:?}"
    );

    assert!(
        unknown.is_empty(),
        "cases for operations the document does not have: {unknown:?}"
    );
}

#[test]
fn each_case_matches_its_documented_route() {
    for case in document_cases() {
        let (method, path, _) = common::operations()
            .into_iter()
            .find(|(_, _, id)| id == case.operation)
            .expect("documented operation");

        assert_eq!(case.method, method, "{}", case.operation);
        let pattern = path.split('/').map(|segment| {
            if segment.starts_with('{') {
                "*"
            } else {
                segment
            }
        });

        let actual = case.path.split('/');
        assert!(
            pattern.clone().count() == actual.clone().count()
                && pattern
                    .zip(actual)
                    .all(|(expected, actual)| expected == "*" || expected == actual),
            "{} sends {} for {}",
            case.operation,
            case.path,
            path
        );
    }
}

async fn check(case: Case, response: ResponseTemplate) {
    let (server, client) = common::server().await;
    common::respond_with(&server, response).await;

    let result = (case.call)(client).await;
    assert!(result.is_ok(), "{}: {:?}", case.operation, result.err());

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 1, "{}", case.operation);
    let request = &requests[0];
    assert_eq!(request.method.as_str(), case.method, "{}", case.operation);
    assert_eq!(request.url.path(), case.path, "{}", case.operation);
    let mut query: Vec<(String, String)> = request
        .url
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();

    query.sort();
    let mut expected: Vec<(String, String)> = case
        .query
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();

    expected.sort();
    assert_eq!(query, expected, "{}", case.operation);
    let header = |name: &str| {
        request
            .headers
            .get(name)
            .map(|value| value.to_str().unwrap().to_owned())
    };

    assert_eq!(
        header("x-api-key").as_deref(),
        Some("scc_test"),
        "{}",
        case.operation
    );

    assert_eq!(
        header("accept").as_deref(),
        Some("application/json"),
        "{}",
        case.operation
    );

    assert!(
        header("user-agent")
            .unwrap()
            .starts_with("stats-cc-sdk-rust/"),
        "{}",
        case.operation
    );

    for (name, value) in case.headers {
        assert_eq!(header(name).as_deref(), Some(*value), "{}", case.operation);
    }

    match &case.body {
        Some(body) => {
            assert_eq!(
                &serde_json::from_slice::<Value>(&request.body).unwrap(),
                body,
                "{}",
                case.operation
            );

            assert_eq!(
                header("content-type").as_deref(),
                Some("application/json"),
                "{}",
                case.operation
            );
        }
        None => {
            assert!(request.body.is_empty(), "{}", case.operation);
            assert_eq!(header("content-type"), None, "{}", case.operation);
        }
    }
}

#[tokio::test]
async fn each_operation_sends_its_request_and_decodes_the_documented_response() {
    for case in document_cases() {
        let response = match common::example_response(case.operation) {
            Some(body) => common::json_response(200, body),
            None => ResponseTemplate::new(204),
        };

        check(case, response).await;
    }
}

#[tokio::test]
async fn leaves_out_the_locale_header_when_none_is_given() {
    let (server, client) = common::server().await;
    common::respond_with(
        &server,
        common::json_response(200, common::example_response("get_config").unwrap()),
    )
    .await;

    client.config().get().await.unwrap();
    let requests = server.received_requests().await.unwrap();
    assert!(requests[0].headers.get("x-locale").is_none());
}

#[tokio::test]
async fn sends_no_key_when_told_not_to() {
    let server = wiremock::MockServer::start().await;
    common::respond_with(
        &server,
        common::json_response(200, common::example_response("get_config").unwrap()),
    )
    .await;

    let client = StatsCC::builder()
        .no_api_key()
        .base_url(server.uri())
        .header("x-extra", "1")
        .build()
        .unwrap();

    client.config().get().header("x-call", "2").await.unwrap();
    let request = &server.received_requests().await.unwrap()[0];
    assert!(request.headers.get("x-api-key").is_none());
    assert_eq!(request.headers.get("x-extra").unwrap(), "1");
    assert_eq!(request.headers.get("x-call").unwrap(), "2");
}

#[tokio::test]
async fn keeps_a_base_url_path_prefix() {
    let server = wiremock::MockServer::start().await;
    common::respond_with(&server, ResponseTemplate::new(204)).await;
    let client = StatsCC::builder()
        .base_url(format!("{}/siege/", server.uri()))
        .build()
        .unwrap();

    client.profiles().request_update(PROFILE).await.unwrap();
    let request = &server.received_requests().await.unwrap()[0];
    assert_eq!(
        request.url.path(),
        format!("/siege/v2/profiles/{PROFILE}/update")
    );
}

#[tokio::test]
async fn reports_an_undecodable_success_body() {
    let (server, client) = common::server().await;
    common::respond_with(
        &server,
        ResponseTemplate::new(200)
            .set_body_string("plain")
            .insert_header("x-request-id", "req_01jcq7w8zk5m3n4p6r8t0v2x4z"),
    )
    .await;

    let error = client.matches().get(MATCH).await.unwrap_err();
    assert!(
        matches!(error, statscc::Error::Decode { status: 200, .. }),
        "{error:?}"
    );

    assert_eq!(
        error.request_id().map(|id| id.as_str()),
        Some("req_01jcq7w8zk5m3n4p6r8t0v2x4z")
    );
}

#[test]
fn rejects_an_invalid_base_url() {
    for url in [
        "not a url",
        "ftp://example.com",
        "mailto:someone@example.com",
    ] {
        let error = StatsCC::builder().base_url(url).build().unwrap_err();
        assert!(
            matches!(error, statscc::Error::Config(_)),
            "{url}: {error:?}"
        );
    }
}

#[test]
fn redacts_the_api_key_from_debug_output() {
    let builder = StatsCC::builder().api_key("scc_secret_value");
    let builder_debug = format!("{builder:?}");
    assert!(
        !builder_debug.contains("scc_secret_value"),
        "{builder_debug}"
    );

    let client = builder.build().unwrap();
    let client_debug = format!("{client:?}");
    assert!(!client_debug.contains("scc_secret_value"), "{client_debug}");
    assert!(client_debug.contains("<redacted>"), "{client_debug}");

    let request = client
        .config()
        .get()
        .header("authorization", "Bearer secret");

    let request_debug = format!("{request:?}");
    assert!(request_debug.contains("authorization"), "{request_debug}");
    assert!(!request_debug.contains("secret"), "{request_debug}");
}

#[tokio::test]
async fn lets_a_header_replace_a_default_and_a_later_locale_replace_an_earlier_one() {
    let (server, _) = common::server().await;
    common::respond_with(
        &server,
        common::json_response(200, common::example_response("get_config").unwrap()),
    )
    .await;

    let client = StatsCC::builder()
        .api_key("scc_test")
        .base_url(server.uri())
        .header("user-agent", "my-bot/1.0")
        .build()
        .unwrap();

    client
        .config()
        .get()
        .params(ConfigParams::locale("fr"))
        .params(ConfigParams::locale("de"))
        .await
        .unwrap();

    let request = &server.received_requests().await.unwrap()[0];
    let locales: Vec<_> = request.headers.get_all("x-locale").iter().collect();
    assert_eq!(locales, ["de"]);
    assert_eq!(request.headers.get("user-agent").unwrap(), "my-bot/1.0");
}

#[test]
fn every_shared_type_is_send_and_sync() {
    fn send_sync<T: Send + Sync>() {}

    send_sync::<StatsCC>();
    send_sync::<statscc::Error>();
    send_sync::<statscc::Request<FullProfileEntity, GetProfileQuery>>();
    send_sync::<statscc::PageRequest<LeaderboardEntity>>();
    send_sync::<statscc::webhooks::Webhook>();
    send_sync::<statscc::webhooks::WebhookEvent>();
}

#[test]
fn rejects_a_key_that_is_not_a_header_value() {
    let error = StatsCC::new("scc_\nbroken").unwrap_err();
    assert!(matches!(error, statscc::Error::Config(_)), "{error:?}");
}
