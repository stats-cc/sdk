//! The Rust SDK for the [stats.cc](https://stats.cc) Rainbow Six Siege API
//!
//! One async client, [`StatsCC`], with a method per API operation grouped by resource, typed responses generated from
//! the API's OpenAPI document, automatic retries, pagination as streams, and webhook signature verification
//!
//! ```no_run
//! # async fn run() -> statscc::Result<()> {
//! use statscc::StatsCC;
//!
//! let statscc = StatsCC::new("scc_...")?;
//!
//! let profile = statscc.profiles().get_by_username("pc", "Nordwind").await?;
//! println!("{} is level {}", profile.username, profile.level);
//! # Ok(())
//! # }
//! ```
//!
//! `Nordwind` is a placeholder for a real player's username: one that matches no profile returns [`Error::NotFound`]
//! with kind `unknown_profile`
//!
//! # Config and slugs
//!
//! Responses name game concepts by slug, and each kind of slug has its own type in [`types`], such as
//! [`types::RankSlug`] and [`types::MapSlug`]. [`SiegeConfig`] wraps `GET /v2/config` with one lookup per collection,
//! each taking its own slug type, so looking a platform up as a map does not compile. Turn the cache on with
//! [`ClientBuilder::config_cache`] and read it with [`resources::Config::cached`]
//!
//! # Errors
//!
//! Every call returns [`Result`], whose [`Error`] has a variant for each case worth branching on, such as
//! [`Error::NotFound`], [`Error::RateLimit`], [`Error::QuotaExceeded`] and [`Error::MissingScope`]. A response outside
//! 2xx carries an [`ApiError`] with the API's `kind`, `message`, `request_id` and status
//!
//! # Retries
//!
//! A `429 rate_limited`, a 5xx, a timeout or a connection failure is retried up to twice, waiting as long as
//! `Retry-After` asks. `429 quota_exceeded` is never retried. See [`ClientBuilder`] to change this
//!
//! # Webhooks
//!
//! [`webhooks::Webhook`] verifies the Standard Webhooks signature of a request stats.cc sent and returns the typed
//! [`webhooks::WebhookEvent`]
//!
//! # Features
//!
//! - `rustls-tls`, on by default: TLS through rustls with the Mozilla root certificates bundled in
//! - `native-tls`: TLS through the platform's own library, SChannel, Security.framework or OpenSSL
//!
//! With neither, the client reaches only `http` base URLs, unless [`ClientBuilder::http_client`] is given a `reqwest`
//! client that has TLS of its own

pub use client::{ClientBuilder, DEFAULT_BASE_URL, StatsCC};
pub use config::{BackgroundRefresh, ConfigCacheOptions, SiegeConfig};
pub use error::{ApiError, BoxError, Error, Result};
pub use pagination::{BoxStream, PageRequest, Paginated};
pub use request::{BoxFuture, ConfigParams, Params, Request};
pub use response::{ApiResponse, Quota, RateLimit, ResponseMeta};

mod client;
mod config;
mod error;
mod pagination;
mod request;
mod response;
mod retry;

pub mod resources;
pub mod webhooks;

/// Every schema of the API, generated from `openapi/siege.json`, plus one `<Operation>Query` struct per operation
/// that takes query parameters
#[allow(
    missing_docs,
    missing_debug_implementations,
    rustdoc::broken_intra_doc_links,
    rustdoc::invalid_html_tags,
    rustdoc::bare_urls,
    clippy::all,
    clippy::pedantic,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "generated from the OpenAPI document, whose descriptions are not written as rustdoc"
)]
pub mod types {
    include!("generated.rs");
}

/// The crate version, sent in the `user-agent` header
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Compiles every Rust sample in the README as a doc test, so a renamed method cannot leave one stale
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
