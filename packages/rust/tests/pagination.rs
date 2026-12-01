//! Pagination of each list shape against a mock server

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test may panic"
)]

mod common;

use futures::TryStreamExt;
use serde_json::{Value, json};
use statscc::types::{GetProfileMatchesQuery, GetRankedLeaderboardQuery, SearchItemsQuery};
use wiremock::matchers::{any, path, query_param, query_param_is_missing};
use wiremock::{Mock, MockServer};

const PROFILE: &str = "f67508fb-fd32-414e-8c8c-e1dff7b2eb92";
const WEBHOOK: &str = "wh_01jcq7w8zk5m3n4p6r8t0v2x4z";

fn ranked() -> GetRankedLeaderboardQuery {
    GetRankedLeaderboardQuery {
        stat: "rp".into(),
        platform: "pc".into(),
        page: None,
        per_page: None,
        season: None,
    }
}

/// A leaderboard page holding entries at `positions`, page `page` of `total`
fn leaderboard_page(page: i64, total: i64, positions: &[i64]) -> Value {
    let mut body = common::example_response("get_ranked_leaderboard").unwrap();
    let entry = body["entries"][0].clone();
    body["entries"] = positions
        .iter()
        .map(|position| {
            let mut entry = entry.clone();
            entry["position"] = json!(position);
            entry
        })
        .collect();

    body["pagination"] =
        json!({ "page": page, "per_page": 2, "total_items": 5, "total_pages": total });
    body
}

async fn mount_leaderboard(server: &MockServer) {
    for (page, positions) in [(1, vec![1, 2]), (2, vec![3, 4]), (3, vec![5])] {
        let matcher = query_param("page", page.to_string());
        let response = common::json_response(200, leaderboard_page(page, 3, &positions));
        if page == 1 {
            Mock::given(query_param_is_missing("page"))
                .respond_with(response)
                .mount(server)
                .await;
        } else {
            Mock::given(matcher)
                .respond_with(response)
                .mount(server)
                .await;
        }
    }
}

#[tokio::test]
async fn awaiting_a_list_gives_one_page() {
    let (server, client) = common::server().await;
    mount_leaderboard(&server).await;
    let page = client.leaderboards().get_ranked(ranked()).await.unwrap();
    assert_eq!(page.entries.len(), 2);
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
}

#[tokio::test]
async fn walks_page_numbers_until_the_last_page() {
    let (server, client) = common::server().await;
    mount_leaderboard(&server).await;

    let positions: Vec<i32> = client
        .leaderboards()
        .get_ranked(ranked())
        .items()
        .map_ok(|entry| entry.position)
        .try_collect()
        .await
        .unwrap();

    assert_eq!(positions, [1, 2, 3, 4, 5]);

    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 3);

    for request in &requests {
        let query: Vec<_> = request.url.query_pairs().collect();
        assert!(
            query.iter().any(|(k, v)| k == "stat" && v == "rp"),
            "{query:?}"
        );
    }
}

#[tokio::test]
async fn walks_whole_pages() {
    let (server, client) = common::server().await;
    mount_leaderboard(&server).await;
    let pages: Vec<_> = client
        .leaderboards()
        .get_ranked(ranked())
        .pages()
        .try_collect()
        .await
        .unwrap();

    assert_eq!(
        pages
            .iter()
            .map(|page| page.pagination.page)
            .collect::<Vec<_>>(),
        [1, 2, 3]
    );
}

#[tokio::test]
async fn stops_fetching_once_it_has_enough_items() {
    let (server, client) = common::server().await;
    mount_leaderboard(&server).await;
    let entries = client
        .leaderboards()
        .get_ranked(ranked())
        .to_vec(3)
        .await
        .unwrap();

    assert_eq!(entries.len(), 3);
    assert_eq!(server.received_requests().await.unwrap().len(), 2);
    assert!(
        client
            .leaderboards()
            .get_ranked(ranked())
            .to_vec(0)
            .await
            .unwrap()
            .is_empty()
    );

    assert_eq!(server.received_requests().await.unwrap().len(), 2);
}

#[tokio::test]
async fn stops_at_the_first_error() {
    let (server, client) = common::server().await;
    Mock::given(query_param_is_missing("page"))
        .respond_with(common::json_response(200, leaderboard_page(1, 3, &[1, 2])))
        .mount(&server)
        .await;

    Mock::given(query_param("page", "2"))
        .respond_with(common::example_error("get_ranked_leaderboard", 404))
        .mount(&server)
        .await;

    let mut items = client.leaderboards().get_ranked(ranked()).items();
    assert_eq!(items.try_next().await.unwrap().unwrap().position, 1);
    assert_eq!(items.try_next().await.unwrap().unwrap().position, 2);
    let error = items.try_next().await.unwrap_err();
    assert!(matches!(error, statscc::Error::NotFound(_)), "{error:?}");
    assert!(futures::StreamExt::next(&mut items).await.is_none());
}

#[tokio::test]
async fn walks_item_search_pages_keeping_the_query() {
    let (server, client) = common::server().await;
    let mut first = common::example_response("search_items").unwrap();
    first["pagination"] = json!({ "page": 1, "per_page": 1, "total_items": 2, "total_pages": 2 });
    let mut second = first.clone();
    second["pagination"]["page"] = json!(2);
    Mock::given(query_param_is_missing("page"))
        .respond_with(common::json_response(200, first))
        .mount(&server)
        .await;

    Mock::given(query_param("page", "2"))
        .and(query_param("tags", "Y8S3,Y8S4"))
        .and(query_param("tags", "rarity_legendary"))
        .respond_with(common::json_response(200, second))
        .mount(&server)
        .await;

    let query = SearchItemsQuery {
        tags: vec!["Y8S3,Y8S4".into(), "rarity_legendary".into()],
        ..Default::default()
    };

    let items = client
        .items()
        .search()
        .params(query)
        .to_vec(10)
        .await
        .unwrap();

    assert_eq!(items.len(), 2);
}

/// A match history page of `count` matches whose ids end in `first..first + count`
fn matches_page(first: usize, count: usize) -> Value {
    let example = common::example_response("get_profile_matches").unwrap()[0].clone();
    (first..first + count)
        .map(|n| {
            let mut found = example.clone();
            found["id"] = json!(format!("match-{n}"));
            found
        })
        .collect()
}

#[tokio::test]
async fn walks_match_history_back_through_before_until_a_short_page() {
    let (server, client) = common::server().await;
    let history = format!("/v2/profiles/{PROFILE}/matches");
    Mock::given(path(history.clone()))
        .and(query_param_is_missing("before"))
        .respond_with(common::json_response(200, matches_page(0, 2)))
        .mount(&server)
        .await;

    Mock::given(path(history.clone()))
        .and(query_param("before", "match-1"))
        .respond_with(common::json_response(200, matches_page(2, 2)))
        .mount(&server)
        .await;

    Mock::given(path(history))
        .and(query_param("before", "match-3"))
        .respond_with(common::json_response(200, matches_page(4, 1)))
        .mount(&server)
        .await;

    let query = GetProfileMatchesQuery {
        limit: Some(2),
        playlist: Some("ranked".into()),
        ..Default::default()
    };

    let ids: Vec<String> = client
        .profiles()
        .list_matches(PROFILE)
        .params(query)
        .items()
        .map_ok(|found| found.id)
        .try_collect()
        .await
        .unwrap();

    assert_eq!(ids, ["match-0", "match-1", "match-2", "match-3", "match-4"]);
    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 3);
    assert!(requests.iter().all(|r| {
        r.url
            .query_pairs()
            .any(|(k, v)| k == "playlist" && v == "ranked")
    }));
}

#[tokio::test]
async fn match_history_pages_by_the_default_limit_of_twenty() {
    let (server, client) = common::server().await;
    Mock::given(query_param_is_missing("before"))
        .respond_with(common::json_response(200, matches_page(0, 20)))
        .mount(&server)
        .await;

    Mock::given(query_param("before", "match-19"))
        .respond_with(common::json_response(200, json!([])))
        .mount(&server)
        .await;

    let all = client
        .profiles()
        .list_matches(PROFILE)
        .to_vec(100)
        .await
        .unwrap();

    assert_eq!(all.len(), 20);
    assert_eq!(server.received_requests().await.unwrap().len(), 2);
}

#[tokio::test]
async fn follows_the_webhook_subscription_cursor() {
    let (server, client) = common::server().await;
    let example = common::example_response("list_webhook_profiles").unwrap();
    let page = |ids: &[&str], next: Option<&str>| {
        let mut page = example.clone();
        let subscription = page["profiles"][0].clone();

        page["profiles"] = ids
            .iter()
            .map(|id| {
                let mut subscription = subscription.clone();
                subscription["profile_id"] = json!(id);
                subscription
            })
            .collect();

        page["next_cursor"] = json!(next);
        page
    };

    Mock::given(query_param_is_missing("cursor"))
        .respond_with(common::json_response(200, page(&["a", "b"], Some("c1"))))
        .mount(&server)
        .await;

    Mock::given(query_param("cursor", "c1"))
        .respond_with(common::json_response(200, page(&["c"], None)))
        .mount(&server)
        .await;

    Mock::given(any())
        .respond_with(common::example_error("list_webhook_profiles", 400))
        .mount(&server)
        .await;

    let ids: Vec<String> = client
        .webhooks()
        .profiles()
        .list(&WEBHOOK.into())
        .items()
        .map_ok(|subscription| subscription.profile_id)
        .try_collect()
        .await
        .unwrap();

    assert_eq!(ids, ["a", "b", "c"]);
}
