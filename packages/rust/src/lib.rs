//! The Rust SDK for the [stats.cc](https://stats.cc) Rainbow Six Siege API.
//!
//! One async client, [`StatsCC`], with a method per API operation grouped by resource, typed responses generated from
//! the API's OpenAPI document, automatic retries, pagination as streams, and webhook signature verification.
//!
//! ```no_run
//! # async fn run() -> statscc::Result<()> {
//! use statscc::StatsCC;
//!
//! // Reads STATSCC_API_KEY and STATSCC_BASE_URL from the environment.
//! let statscc = StatsCC::new()?;
//!
//! let profile = statscc.profiles().get_by_username("ubi", "Beaulo").await?;
//! println!("{} is level {}", profile.username, profile.level);
//! # Ok(())
//! # }
//! ```
//!
//! # Errors
//!
//! Every call returns [`Result`], whose [`Error`] has a variant for each case worth branching on, such as
//! [`Error::NotFound`], [`Error::RateLimited`], [`Error::QuotaExceeded`] and [`Error::MissingScope`]. A response outside
//! 2xx carries an [`ApiError`] with the API's `kind`, `message`, `request_id` and status.
//!
//! # Retries
//!
//! A `429 rate_limited`, a 5xx, a timeout or a connection failure is retried up to twice, waiting as long as
//! `Retry-After` asks. `429 quota_exceeded` is never retried. See [`ClientBuilder`] to change this.
//!
//! # Webhooks
//!
//! [`webhooks::Webhook`] verifies the Standard Webhooks signature of a request stats.cc sent and returns the typed
//! [`webhooks::WebhookEvent`].

#![cfg_attr(docsrs, feature(doc_cfg))]

mod client;
mod error;
mod pagination;
mod request;
mod response;
mod retry;

pub mod resources;
pub mod webhooks;

/// Every schema of the API, generated from `openapi/siege.json`, plus one `<Operation>Query` struct per operation
/// that takes query parameters.
#[rustfmt::skip]
#[allow(missing_docs, rustdoc::broken_intra_doc_links, rustdoc::invalid_html_tags, rustdoc::bare_urls, clippy::all, clippy::pedantic, clippy::unwrap_used, clippy::expect_used, clippy::panic)]
pub mod types {
	include!("generated.rs");
}

pub use client::{ClientBuilder, DEFAULT_BASE_URL, StatsCC};
pub use error::{ApiError, Error, Result};
pub use pagination::{PageRequest, Paginated};
pub use request::{ConfigParams, Params, Request};
pub use response::{ApiResponse, Quota, RateLimit, ResponseMeta};

/// The crate version, sent in the `user-agent` header.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
