//! The webhook subscription routes are not in `openapi/siege.json` yet. These types follow
//! `docs/planning/developer-platform/SPEC.md` §8.7 in stats-cc-backend, and give way to generated ones once the
//! document carries the routes.

use http::Method;
use serde::{Deserialize, Serialize};

use crate::StatsCC;
use crate::error::Result;
use crate::pagination::PageRequest;
use crate::request::{Request, Spec};
use crate::webhooks::{Webhook, WebhookEvent, WebhookHeaders};

/// A webhook endpoint of the application.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct WebhookEndpoint {
	/// Endpoint id.
	pub id: String,
	/// Where events are posted.
	pub url: String,
	/// The event types the endpoint listens for, such as `match.completed`.
	pub events: Vec<String>,
	/// Whether the endpoint receives events.
	pub status: WebhookEndpointStatus,
	/// Profiles subscribed to the endpoint.
	pub subscriptions: u64,
}

/// Whether an endpoint receives events.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum WebhookEndpointStatus {
	/// Receives events.
	Enabled,
	/// Receives none, disabled by its owner or after failing for 5 days.
	Disabled,
	/// A status this version of the SDK does not know.
	#[serde(other)]
	Unknown,
}

/// A profile subscribed to an endpoint.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct WebhookSubscription {
	/// The subscribed profile.
	pub profile_id: String,
	/// When it was subscribed, RFC 3339.
	pub created_at: String,
}

/// A page of an endpoint's subscribed profiles.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct WebhookSubscriptionPage {
	/// The subscriptions on this page.
	pub profiles: Vec<WebhookSubscription>,
	/// Pass as `cursor` for the next page, `None` on the last one.
	pub next_cursor: Option<String>,
}

/// Query of [`WebhookProfiles::list`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct WebhookSubscriptionListParams {
	/// Where to start, from a previous page's `next_cursor`.
	#[serde(skip_serializing_if = "Option::is_none")]
	pub cursor: Option<String>,
}

impl WebhookSubscriptionListParams {
	/// Starts at `cursor`, a previous page's `next_cursor`.
	pub fn cursor(cursor: impl Into<String>) -> Self {
		Self { cursor: Some(cursor.into()) }
	}
}

/// Body of [`WebhookProfiles::add`] and [`WebhookProfiles::remove`].
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct WebhookProfilesBody {
	/// At most 100 profile ids.
	pub profile_ids: Vec<String>,
}

impl WebhookProfilesBody {
	/// A body naming `profile_ids`.
	pub fn new<I, S>(profile_ids: I) -> Self
	where
		I: IntoIterator<Item = S>,
		S: Into<String>,
	{
		Self { profile_ids: profile_ids.into_iter().map(Into::into).collect() }
	}
}

/// Result of [`WebhookProfiles::add`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct WebhookProfilesAdded {
	/// Profiles newly subscribed.
	pub added: u64,
	/// Profiles that were subscribed already.
	pub already_subscribed: u64,
}

/// Result of [`WebhookProfiles::remove`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct WebhookProfilesRemoved {
	/// Profiles unsubscribed.
	pub removed: u64,
}

/// Webhooks: the application's endpoints and their profile subscriptions, which need a secret key with the `webhooks`
/// scope, and signature verification of the requests they receive, which needs no key.
#[derive(Clone, Copy, Debug)]
pub struct Webhooks<'a> {
	client: &'a StatsCC,
}

impl<'a> Webhooks<'a> {
	pub(crate) fn new(client: &'a StatsCC) -> Self {
		Self { client }
	}

	/// Profile subscriptions of an endpoint.
	pub fn profiles(&self) -> WebhookProfiles<'a> {
		WebhookProfiles { client: self.client }
	}

	/// `GET /v2/webhooks`: the application's endpoints.
	pub fn list(&self) -> Request<Vec<WebhookEndpoint>> {
		Request::new(self.client, Ok(Spec::get(["v2", "webhooks"])))
	}

	/// Verifies a webhook request by its Standard Webhooks signature against `secret`, with the default 5 minute
	/// tolerance, and returns the typed event. Pass the raw body, before any JSON parsing. For several secrets or
	/// another tolerance, use [`Webhook`] directly.
	///
	/// # Errors
	///
	/// [`Error::WebhookVerification`](crate::Error::WebhookVerification) when the request does not verify, and
	/// [`Error::Config`](crate::Error::Config) when the secret is not `whsec_` followed by base64.
	pub fn verify(&self, payload: &[u8], headers: &impl WebhookHeaders, secret: &str) -> Result<WebhookEvent> {
		Webhook::new(secret)?.verify(payload, headers)
	}
}

/// Profile subscriptions of a webhook endpoint. Each call counts once against the quota.
#[derive(Clone, Copy, Debug)]
pub struct WebhookProfiles<'a> {
	client: &'a StatsCC,
}

impl WebhookProfiles<'_> {
	/// `GET /v2/webhooks/{webhook_id}/profiles`: a page of subscribed profiles. Stream
	/// [`items`](PageRequest::items) for every one.
	///
	/// ```no_run
	/// use futures::TryStreamExt;
	///
	/// # async fn run(statscc: statscc::StatsCC, webhook_id: &str) -> statscc::Result<()> {
	/// let subscriptions = statscc.webhooks().profiles().list(webhook_id).items().try_collect::<Vec<_>>().await?;
	/// # Ok(())
	/// # }
	/// ```
	pub fn list(&self, webhook_id: &str) -> PageRequest<WebhookSubscriptionPage, WebhookSubscriptionListParams> {
		PageRequest::new(Request::new(self.client, Ok(Spec::get(["v2", "webhooks", webhook_id, "profiles"]))))
	}

	/// `PUT /v2/webhooks/{webhook_id}/profiles`: subscribes up to 100 profiles. Returns
	/// [`Error::Conflict`](crate::Error::Conflict) with kind `subscription_limit_reached`, adding none, when the plan's
	/// cap would be passed.
	///
	/// ```no_run
	/// use statscc::resources::WebhookProfilesBody;
	///
	/// # async fn run(statscc: statscc::StatsCC, webhook_id: &str, profile_id: &str) -> statscc::Result<()> {
	/// let added = statscc.webhooks().profiles().add(webhook_id, WebhookProfilesBody::new([profile_id])).await?;
	/// println!("{} added, {} already subscribed", added.added, added.already_subscribed);
	/// # Ok(())
	/// # }
	/// ```
	pub fn add(&self, webhook_id: &str, body: WebhookProfilesBody) -> Request<WebhookProfilesAdded> {
		Request::new(self.client, Spec::new(Method::PUT, ["v2", "webhooks", webhook_id, "profiles"]).json(&body))
	}

	/// `DELETE /v2/webhooks/{webhook_id}/profiles`: unsubscribes up to 100 profiles.
	pub fn remove(&self, webhook_id: &str, body: WebhookProfilesBody) -> Request<WebhookProfilesRemoved> {
		Request::new(self.client, Spec::new(Method::DELETE, ["v2", "webhooks", webhook_id, "profiles"]).json(&body))
	}
}
