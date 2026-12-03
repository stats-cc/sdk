//! The config cache and the typed lookups: the cache against a local server answering with the document's config
//! example, and the lookups against a config captured from the API

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test may panic"
)]

mod common;

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;
use statscc::types::{
    ConfigEntity, MapSlug, PlatformFamilySlug, PlatformSlug, RankSlug, SeasonSlug,
};
use statscc::{BackgroundRefresh, ConfigCacheOptions, Error, SiegeConfig, StatsCC};
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

/// A clock a test moves by hand, in seconds since the Unix epoch
#[derive(Clone, Default)]
struct Clock(Arc<AtomicU64>);

impl Clock {
    fn now(&self) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(self.0.load(Ordering::SeqCst))
    }

    fn advance(&self, seconds: u64) {
        self.0.fetch_add(seconds, Ordering::SeqCst);
    }
}

fn config_example() -> ResponseTemplate {
    common::json_response(200, common::example_response("get_config").unwrap())
}

async fn mount_config(server: &MockServer, response: ResponseTemplate, times: u64) {
    Mock::given(method("GET"))
        .and(path("/v2/config"))
        .respond_with(response)
        .up_to_n_times(times)
        .mount(server)
        .await;
}

async fn client(server: &MockServer, options: ConfigCacheOptions) -> StatsCC {
    StatsCC::builder()
        .api_key("scc_test")
        .base_url(server.uri())
        .max_retries(0)
        .config_cache(options)
        .build()
        .unwrap()
}

async fn config_requests(server: &MockServer) -> usize {
    server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|request| request.url.path() == "/v2/config")
        .count()
}

fn captured_config() -> SiegeConfig {
    let text = include_str!("fixtures/responses/config.json");
    let captured: Value = serde_json::from_str(text).unwrap();
    let entity: ConfigEntity = serde_json::from_value(captured["body"].clone()).unwrap();
    SiegeConfig::from(entity)
}

#[tokio::test]
async fn answers_many_calls_from_one_request() {
    let server = MockServer::start().await;
    mount_config(&server, config_example(), u64::MAX).await;
    let statscc = client(&server, ConfigCacheOptions::default()).await;

    for _ in 0..5 {
        statscc.config().cached().await.unwrap();
    }

    assert_eq!(config_requests(&server).await, 1);
}

#[tokio::test]
async fn concurrent_callers_share_one_fetch() {
    let server = MockServer::start().await;
    let slow = config_example().set_delay(Duration::from_millis(100));
    mount_config(&server, slow, u64::MAX).await;
    let statscc = client(&server, ConfigCacheOptions::default()).await;

    let calls = (0..10).map(|_| {
        let statscc = statscc.clone();
        tokio::spawn(async move { statscc.config().cached().await })
    });

    for call in futures::future::join_all(calls).await {
        call.unwrap().unwrap();
    }

    assert_eq!(config_requests(&server).await, 1);
}

#[tokio::test]
async fn refetches_a_copy_older_than_the_refresh_interval() {
    let server = MockServer::start().await;
    mount_config(&server, config_example(), u64::MAX).await;
    let clock = Clock::default();
    let now = clock.clone();
    let options = ConfigCacheOptions::default()
        .refresh_interval(Duration::from_secs(60))
        .now(move || now.now());

    let statscc = client(&server, options).await;
    let first = statscc.config().cached().await.unwrap();

    clock.advance(60);
    statscc.config().cached().await.unwrap();
    assert_eq!(config_requests(&server).await, 1);

    clock.advance(1);
    let second = statscc.config().cached().await.unwrap();
    assert_eq!(config_requests(&server).await, 2);
    assert_eq!(
        second
            .fetched_at()
            .duration_since(first.fetched_at())
            .unwrap(),
        Duration::from_secs(61)
    );
}

#[tokio::test]
async fn keeps_the_old_copy_when_a_refetch_fails_and_reports_the_error() {
    let server = MockServer::start().await;
    mount_config(&server, config_example(), 1).await;
    mount_config(&server, common::fixture("rate-limited"), u64::MAX).await;

    let clock = Clock::default();
    let now = clock.clone();
    let errors = Arc::new(Mutex::new(Vec::new()));
    let reported = errors.clone();
    let options = ConfigCacheOptions::default()
        .now(move || now.now())
        .on_refresh_error(move |error| reported.lock().unwrap().push(error.status()));

    let statscc = client(&server, options).await;
    let first = statscc.config().cached().await.unwrap();

    clock.advance(3_601);
    let stale = statscc.config().cached().await.unwrap();

    assert_eq!(stale.fetched_at(), first.fetched_at());
    assert_eq!(*errors.lock().unwrap(), [Some(429)]);
}

#[tokio::test]
async fn waits_a_minute_after_a_failed_refetch_before_trying_again() {
    let server = MockServer::start().await;
    mount_config(&server, config_example(), 1).await;
    mount_config(&server, common::fixture("rate-limited"), 2).await;
    mount_config(&server, config_example(), u64::MAX).await;

    let clock = Clock::default();
    let now = clock.clone();
    let errors = Arc::new(Mutex::new(Vec::new()));
    let reported = errors.clone();
    let options = ConfigCacheOptions::default()
        .now(move || now.now())
        .on_refresh_error(move |error| reported.lock().unwrap().push(error.status()));

    let statscc = client(&server, options).await;
    let first = statscc.config().cached().await.unwrap();

    clock.advance(3_601);
    statscc.config().cached().await.unwrap();
    clock.advance(59);
    let stale = statscc.config().cached().await.unwrap();

    assert_eq!(stale.fetched_at(), first.fetched_at());
    assert_eq!(config_requests(&server).await, 2);

    clock.advance(1);
    statscc.config().cached().await.unwrap();
    clock.advance(60);
    let next = statscc.config().cached().await.unwrap();

    assert_ne!(next.fetched_at(), first.fetched_at());
    assert_eq!(config_requests(&server).await, 4);
    assert_eq!(*errors.lock().unwrap(), [Some(429), Some(429)]);
}

#[test]
fn refuses_a_zero_refresh_interval() {
    let options = ConfigCacheOptions::default().refresh_interval(Duration::ZERO);
    let error = StatsCC::builder()
        .config_cache(options)
        .build()
        .unwrap_err();

    assert!(matches!(error, Error::Config(_)), "{error:?}");
}

#[tokio::test]
async fn fails_with_the_error_when_there_is_no_copy_yet() {
    let server = MockServer::start().await;
    mount_config(&server, common::fixture("rate-limited"), u64::MAX).await;
    let statscc = client(&server, ConfigCacheOptions::default()).await;

    let error = statscc.config().cached().await.unwrap_err();
    assert!(matches!(error, Error::RateLimit(_)), "{error:?}");
}

#[tokio::test]
async fn refresh_fetches_whatever_the_age_and_fails_with_the_error() {
    let server = MockServer::start().await;
    mount_config(&server, config_example(), 2).await;
    mount_config(&server, common::fixture("rate-limited"), u64::MAX).await;
    let statscc = client(&server, ConfigCacheOptions::default()).await;

    statscc.config().cached().await.unwrap();
    statscc.config().refresh().await.unwrap();
    assert_eq!(config_requests(&server).await, 2);

    let error = statscc.config().refresh().await.unwrap_err();
    assert!(matches!(error, Error::RateLimit(_)), "{error:?}");
}

#[tokio::test]
async fn fetches_in_the_configured_locale() {
    let server = MockServer::start().await;

    Mock::given(path("/v2/config"))
        .and(header("x-locale", "fr"))
        .respond_with(config_example())
        .expect(1)
        .mount(&server)
        .await;

    let statscc = client(&server, ConfigCacheOptions::default().locale("fr")).await;
    statscc.config().cached().await.unwrap();
}

#[tokio::test]
async fn refuses_every_cache_call_while_the_cache_is_off() {
    let statscc = StatsCC::builder().no_api_key().build().unwrap();

    assert!(matches!(
        statscc.config().cached().await,
        Err(Error::Config(_))
    ));

    assert!(matches!(
        statscc.config().refresh().await,
        Err(Error::Config(_))
    ));

    assert!(matches!(
        statscc.config().start_background_refresh(),
        Err(Error::Config(_))
    ));
}

#[test]
fn background_refresh_needs_a_tokio_runtime() {
    let statscc = StatsCC::builder()
        .no_api_key()
        .config_cache(ConfigCacheOptions::default())
        .build()
        .unwrap();

    let error = statscc.config().start_background_refresh().unwrap_err();
    assert!(error.to_string().contains("Tokio runtime"), "{error}");
}

#[tokio::test]
async fn background_refresh_fetches_at_once_then_every_interval_until_stopped() {
    let server = MockServer::start().await;
    mount_config(&server, config_example(), u64::MAX).await;
    let options = ConfigCacheOptions::default().refresh_interval(Duration::from_millis(50));
    let statscc = client(&server, options).await;

    let refresh = statscc.config().start_background_refresh().unwrap();
    wait_for_requests(&server, 3).await;
    refresh.stop();

    let stopped_at = config_requests(&server).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(config_requests(&server).await <= stopped_at + 1);

    statscc.config().cached().await.unwrap();
}

#[tokio::test]
async fn background_refresh_reports_each_failure() {
    let server = MockServer::start().await;
    mount_config(&server, common::fixture("rate-limited"), u64::MAX).await;

    let errors = Arc::new(AtomicU64::new(0));
    let reported = errors.clone();
    let options = ConfigCacheOptions::default()
        .refresh_interval(Duration::from_millis(50))
        .on_refresh_error(move |_| {
            reported.fetch_add(1, Ordering::SeqCst);
        });

    let statscc = client(&server, options).await;
    let _refresh: BackgroundRefresh = statscc.config().start_background_refresh().unwrap();
    wait_for_requests(&server, 2).await;

    assert!(errors.load(Ordering::SeqCst) >= 1);
}

/// Waits until the server saw `count` config requests, failing after five seconds
async fn wait_for_requests(server: &MockServer, count: usize) {
    tokio::time::timeout(Duration::from_secs(5), async {
        while config_requests(server).await < count {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("the background refresh did not fetch in time");
}

#[test]
fn looks_entries_up_by_their_slug_type() {
    let config = captured_config();
    let slugs = &config.data().constants.slugs;

    let season = config.season(&slugs.current_season).unwrap();
    assert_eq!(season.slug, slugs.current_season);

    let champion = config.rank(&slugs.champion_rank).unwrap();
    let tier = config.rank_tier(&champion.tier).unwrap();
    assert_eq!(tier.slug, champion.tier);

    for rank in &season.ranks {
        assert!(config.rank(rank).is_some(), "{rank}");
    }

    let pc = config.platform(&PlatformSlug::from("pc")).unwrap();
    assert!(config.platform_family(&pc.family).is_some());
}

#[test]
fn finds_nothing_for_an_unknown_slug() {
    let config = captured_config();

    assert!(config.rank(&RankSlug::from("v7-plastic-iv")).is_none());
    assert!(config.map(&MapSlug::from("")).is_none());
    assert!(config.season(&SeasonSlug::from("solar-raid")).is_some());
}

#[test]
fn names_the_values_a_slug_takes_besides_the_collection() {
    let all = PlatformFamilySlug::all();
    assert_eq!(all.as_ref(), "all");
    assert!(captured_config().platform_family(&all).is_none());
}

#[test]
fn a_slug_is_the_string_the_api_sent() {
    let slug: RankSlug = serde_json::from_value(serde_json::json!("v7-gold-ii")).unwrap();
    assert_eq!(slug, RankSlug::from("v7-gold-ii".to_owned()));
    assert_eq!(slug.to_string(), "v7-gold-ii");
    assert_eq!(serde_json::to_value(&slug).unwrap(), "v7-gold-ii");
}

#[test]
fn the_config_types_are_send_and_sync() {
    fn assert_send_sync<T: Send + Sync>() {}

    assert_send_sync::<SiegeConfig>();
    assert_send_sync::<ConfigCacheOptions>();
    assert_send_sync::<BackgroundRefresh>();
}

#[test]
fn the_cache_futures_are_send() {
    fn assert_send<T: Send>(_: &T) {}

    let statscc = StatsCC::builder().no_api_key().build().unwrap();
    assert_send(&statscc.config().cached());
    assert_send(&statscc.config().refresh());
}
