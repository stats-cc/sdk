//! Verifying the webhook requests stats.cc sends, and the events they carry.
//!
//! stats.cc signs each request by the [Standard Webhooks](https://www.standardwebhooks.com) specification.
//! [`Webhook`] checks the signature against your endpoint's secret and the timestamp against a tolerance, then returns
//! the typed [`WebhookEvent`]. Pass the raw body: a parsed and re-serialized one will not verify.
//!
//! ```no_run
//! use statscc::webhooks::{Webhook, WebhookEventData};
//!
//! # fn handle(body: &[u8], headers: &http::HeaderMap) -> statscc::Result<()> {
//! let webhook = Webhook::new("whsec_MfKQ9r8GKYqrTwjUPD8ILPZIo2LaLaSw")?;
//! let event = webhook.verify(body, headers)?;
//! match &event.data {
//!     WebhookEventData::MatchCompleted(data) => println!("{} finished", data.match_id),
//!     WebhookEventData::ProfileUpdated(data) => println!("{} updated", data.username),
//!     WebhookEventData::Unknown { event_type, .. } => println!("{event_type} is new to this version"),
//! }
//! # Ok(())
//! # }
//! ```
//!
//! Answer with a 2xx quickly and do slow work afterwards: a request that fails or takes longer than 10 s is retried
//! with the same [`WebhookEvent::id`], so use it to skip duplicates.

mod events;
mod verify;

pub use events::{
	MatchCompletedData, MatchCompletedProfile, ProfileUpdatedData, ProfileUpdatedRank, WebhookEvent, WebhookEventData,
	WebhookEventId,
};
pub use verify::{DEFAULT_TOLERANCE, Webhook, WebhookHeaders, WebhookVerificationError};
