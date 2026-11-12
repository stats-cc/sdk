//! The API's resources, one struct per tag of the OpenAPI document. Reach them from the client, such as
//! [`StatsCC::profiles`](crate::StatsCC::profiles).

mod bans;
mod config;
mod distributions;
mod items;
mod leaderboards;
mod matches;
mod profiles;
mod webhooks;

pub use bans::Bans;
pub use config::Config;
pub use distributions::Distributions;
pub use items::Items;
pub use leaderboards::Leaderboards;
pub use matches::Matches;
pub use profiles::Profiles;
pub use webhooks::{
	WebhookEndpoint, WebhookEndpointStatus, WebhookProfiles, WebhookProfilesAdded, WebhookProfilesBody,
	WebhookProfilesRemoved, WebhookSubscription, WebhookSubscriptionListParams, WebhookSubscriptionPage, Webhooks,
};
