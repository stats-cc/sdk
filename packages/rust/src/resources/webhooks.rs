use http::Method;

use crate::StatsCC;
use crate::error::Result;
use crate::pagination::PageRequest;
use crate::request::{Request, Spec};
use crate::types::{
    ListWebhookProfilesQuery, WebhookEntity, WebhookId, WebhookProfilesAddedEntity,
    WebhookProfilesBody, WebhookProfilesPageEntity, WebhookProfilesRemovedEntity,
};
use crate::webhooks::{Webhook, WebhookEvent, WebhookHeaders};

/// Webhooks: the application's endpoints and their profile subscriptions, which need a secret key with the `webhooks`
/// scope, and signature verification of the requests they receive, which needs no key
#[derive(Clone, Copy, Debug)]
pub struct Webhooks<'a> {
    client: &'a StatsCC,
}

/// Profile subscriptions of a webhook endpoint, named by the [`WebhookId`] that [`Webhooks::list`] gives it. No call
/// counts against the quota. An id of another form returns [`Error::Validation`](crate::Error::Validation) with
/// an `invalid_id` issue
#[derive(Clone, Copy, Debug)]
pub struct WebhookProfiles<'a> {
    client: &'a StatsCC,
}

impl<'a> Webhooks<'a> {
    pub(crate) fn new(client: &'a StatsCC) -> Self {
        Self { client }
    }

    /// `GET /v2/webhooks`: the application's endpoints
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC) -> statscc::Result<()> {
    /// for endpoint in statscc.webhooks().list().await? {
    ///     println!("{} {} {}", endpoint.id, endpoint.url, endpoint.subscriptions);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn list(&self) -> Request<Vec<WebhookEntity>> {
        Request::new(self.client, Ok(Spec::get(["v2", "webhooks"])))
    }

    /// Profile subscriptions of an endpoint
    #[must_use]
    pub fn profiles(&self) -> WebhookProfiles<'a> {
        WebhookProfiles {
            client: self.client,
        }
    }

    /// Verifies a webhook request by its Standard Webhooks signature against one or more secrets, with the default
    /// 5 minute tolerance, and returns the typed event. Pass the raw body, before any JSON parsing, and every secret
    /// valid while rolling one. For another tolerance, use [`Webhook`] directly
    ///
    /// ```no_run
    /// # fn run(statscc: statscc::StatsCC, body: &[u8], headers: &http::HeaderMap) -> statscc::Result<()> {
    /// let event = statscc.webhooks().verify(body, headers, ["whsec_MfKQ9r8GKYqrTwjUPD8ILPZIo2LaLaSw"])?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// [`Error::WebhookVerification`](crate::Error::WebhookVerification) when the request does not verify, and
    /// [`Error::Config`](crate::Error::Config) when no secret is given or one is not `whsec_` followed by base64
    pub fn verify<I, S>(
        &self,
        payload: &[u8],
        headers: &(impl WebhookHeaders + ?Sized),
        secrets: I,
    ) -> Result<WebhookEvent>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        Webhook::with_secrets(secrets)?.verify(payload, headers)
    }
}

impl WebhookProfiles<'_> {
    /// `GET /v2/webhooks/{webhook_id}/profiles`: a page of subscribed profiles, ordered by profile id. Stream
    /// [`items`](PageRequest::items) to follow `next_cursor` through every page
    ///
    /// ```no_run
    /// use futures::TryStreamExt;
    ///
    /// # async fn run(statscc: statscc::StatsCC, webhook_id: &statscc::types::WebhookId) -> statscc::Result<()> {
    /// let subscriptions: Vec<_> = statscc.webhooks().profiles().list(webhook_id).items().try_collect().await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn list(
        &self,
        webhook_id: &WebhookId,
    ) -> PageRequest<WebhookProfilesPageEntity, ListWebhookProfilesQuery> {
        PageRequest::new(Request::new(
            self.client,
            Ok(Spec::get(profiles_path(webhook_id))),
        ))
    }

    /// `PUT /v2/webhooks/{webhook_id}/profiles`: subscribes 1 to 100 profiles. Returns
    /// [`Error::Conflict`](crate::Error::Conflict) with kind `subscription_limit_reached`, adding none, when the
    /// application's cap would be passed, and [`Error::NotFound`](crate::Error::NotFound) with kind `unknown_webhook`
    /// for an endpoint the application does not own
    ///
    /// ```no_run
    /// use statscc::types::{WebhookId, WebhookProfilesBody};
    ///
    /// # async fn run(statscc: statscc::StatsCC, profile_id: &str) -> statscc::Result<()> {
    /// let webhook_id = WebhookId::from("wh_01jcq7w8zk5m3n4p6r8t0v2x4z");
    /// let body = WebhookProfilesBody { profile_ids: vec![profile_id.to_owned()] };
    /// let added = statscc.webhooks().profiles().add(&webhook_id, body).await?;
    /// println!("{} added, {} already subscribed", added.added, added.already_subscribed);
    /// # Ok(())
    /// # }
    /// ```
    pub fn add(
        &self,
        webhook_id: &WebhookId,
        body: WebhookProfilesBody,
    ) -> Request<WebhookProfilesAddedEntity> {
        Request::new(
            self.client,
            Spec::new(Method::PUT, profiles_path(webhook_id)).json(&body),
        )
    }

    /// `DELETE /v2/webhooks/{webhook_id}/profiles`: unsubscribes 1 to 100 profiles
    ///
    /// ```no_run
    /// use statscc::types::{WebhookId, WebhookProfilesBody};
    ///
    /// # async fn run(statscc: statscc::StatsCC, webhook_id: &WebhookId, profile_id: &str) -> statscc::Result<()> {
    /// let body = WebhookProfilesBody { profile_ids: vec![profile_id.to_owned()] };
    /// let removed = statscc.webhooks().profiles().remove(webhook_id, body).await?;
    /// println!("{} removed", removed.removed);
    /// # Ok(())
    /// # }
    /// ```
    pub fn remove(
        &self,
        webhook_id: &WebhookId,
        body: WebhookProfilesBody,
    ) -> Request<WebhookProfilesRemovedEntity> {
        Request::new(
            self.client,
            Spec::new(Method::DELETE, profiles_path(webhook_id)).json(&body),
        )
    }
}

fn profiles_path(webhook_id: &WebhookId) -> [&str; 4] {
    ["v2", "webhooks", webhook_id.as_str(), "profiles"]
}
