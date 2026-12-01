use std::fmt;
use std::future::IntoFuture;
use std::pin::Pin;
use std::time::Duration;

use futures_core::Stream;
use futures_util::{StreamExt, TryStreamExt, stream};
use serde::de::DeserializeOwned;

use crate::client::StatsCC;
use crate::error::Result;
use crate::request::{BoxFuture, Params, Request, RequestOptions, Spec, send};
use crate::response::ApiResponse;
use crate::types::{
    ItemEntity, ItemsEntity, LeaderboardEntity, LeaderboardEntryEntity, ProfileMatchEntity,
    WebhookProfileEntity, WebhookProfilesPageEntity,
};

/// Matches the API returns per page when `limit` is not set
const DEFAULT_MATCHES_LIMIT: u64 = 20;

/// A boxed, `Send` stream of results, as [`PageRequest::pages`] and [`PageRequest::items`] return
pub type BoxStream<T> = Pin<Box<dyn Stream<Item = Result<T>> + Send + 'static>>;

/// A page of a list operation: the items it holds, and how to ask for the page after it
pub trait Paginated: sealed::NextPage + DeserializeOwned + Send + 'static {
    /// What the page lists
    type Item: Send + 'static;

    /// The items on this page
    fn into_items(self) -> Vec<Self::Item>;
}

pub(crate) mod sealed {
    use crate::request::Spec;

    pub trait NextPage {
        /// The request for the page after this one, or `None` on the last page
        fn next_page(&self, spec: &Spec) -> Option<Spec>;
    }
}

/// Page-numbered lists advance `page` until `pagination.total_pages`
fn next_page_number(page: i64, total_pages: i64, spec: &Spec) -> Option<Spec> {
    (page < total_pages).then(|| {
        let mut next = spec.clone();
        next.set_query("page", (page + 1).to_string());
        next
    })
}

impl sealed::NextPage for LeaderboardEntity {
    fn next_page(&self, spec: &Spec) -> Option<Spec> {
        next_page_number(
            self.pagination.page.into(),
            self.pagination.total_pages,
            spec,
        )
    }
}

impl Paginated for LeaderboardEntity {
    type Item = LeaderboardEntryEntity;

    fn into_items(self) -> Vec<Self::Item> {
        self.entries
    }
}

impl sealed::NextPage for ItemsEntity {
    fn next_page(&self, spec: &Spec) -> Option<Spec> {
        next_page_number(
            self.pagination.page.into(),
            self.pagination.total_pages,
            spec,
        )
    }
}

impl Paginated for ItemsEntity {
    type Item = ItemEntity;

    fn into_items(self) -> Vec<Self::Item> {
        self.items
    }
}

/// Match history passes the last match's id as `before`, and stops at a page shorter than `limit`
impl sealed::NextPage for Vec<ProfileMatchEntity> {
    fn next_page(&self, spec: &Spec) -> Option<Spec> {
        let limit = spec
            .query_value("limit")
            .and_then(|limit| limit.parse().ok())
            .unwrap_or(DEFAULT_MATCHES_LIMIT);

        let last = self.last()?;
        if (self.len() as u64) < limit {
            return None;
        }

        let mut next = spec.clone();
        next.set_query("before", last.id.clone());
        Some(next)
    }
}

impl Paginated for Vec<ProfileMatchEntity> {
    type Item = ProfileMatchEntity;

    fn into_items(self) -> Vec<Self::Item> {
        self
    }
}

/// Webhook subscriptions follow `next_cursor` until it is null
impl sealed::NextPage for WebhookProfilesPageEntity {
    fn next_page(&self, spec: &Spec) -> Option<Spec> {
        let cursor = self.next_cursor.as_ref()?;
        let mut next = spec.clone();
        next.set_query("cursor", cursor.clone());
        Some(next)
    }
}

impl Paginated for WebhookProfilesPageEntity {
    type Item = WebhookProfileEntity;

    fn into_items(self) -> Vec<Self::Item> {
        self.profiles
    }
}

/// A list call. `.await` it for the first page, or walk every item with [`items`](Self::items):
///
/// ```no_run
/// use futures::TryStreamExt;
/// use statscc::types::GetRankedLeaderboardQuery;
///
/// # async fn run(statscc: statscc::StatsCC) -> statscc::Result<()> {
/// let query = GetRankedLeaderboardQuery {
///     stat: "rp".into(),
///     platform: "pc".into(),
///     page: None,
///     per_page: None,
///     season: None,
/// };
///
/// // One page
/// let page = statscc.leaderboards().get_ranked(query.clone()).await?;
///
/// // Every entry, fetching each page as the previous one runs out
/// let mut entries = statscc.leaderboards().get_ranked(query.clone()).items();
/// while let Some(entry) = entries.try_next().await? {
///     println!("{} {}", entry.position, entry.profile.username);
/// }
///
/// // At most 250 entries
/// let top = statscc.leaderboards().get_ranked(query).to_vec(250).await?;
/// # Ok(())
/// # }
/// ```
///
/// Each page is a request, and outside the webhook routes counts against the quota, so cap long walks
#[must_use = "a request does nothing until it is awaited or streamed"]
pub struct PageRequest<T, P = ()> {
    request: Request<T, P>,
}

impl<T, P> PageRequest<T, P> {
    pub(crate) fn new(request: Request<T, P>) -> Self {
        Self { request }
    }

    /// How long each attempt may take, its body included, before it is abandoned and retried
    pub fn timeout(self, timeout: Duration) -> Self {
        Self::new(self.request.timeout(timeout))
    }

    /// Retries of a 429 or 5xx response, a timeout or a connection failure, for each page
    pub fn max_retries(self, max_retries: u32) -> Self {
        Self::new(self.request.max_retries(max_retries))
    }

    /// An extra header for each page's request
    pub fn header(self, name: impl Into<String>, value: impl Into<String>) -> Self {
        Self::new(self.request.header(name, value))
    }
}

impl<T, P: Params> PageRequest<T, P> {
    /// The operation's optional parameters
    pub fn params(self, params: P) -> Self {
        Self::new(self.request.params(params))
    }
}

impl<T: Paginated, P: 'static> PageRequest<T, P> {
    /// The first page together with the status, request id, rate-limit and quota state
    ///
    /// # Errors
    ///
    /// See [`Error`](crate::Error)
    pub async fn with_response(self) -> Result<ApiResponse<T>> {
        self.request.with_response().await
    }

    /// Every page, starting with this one
    pub fn pages(self) -> BoxStream<T> {
        let (client, spec, options) = self.request.into_parts();
        Box::pin(stream::try_unfold(Some(spec), move |next| {
            let (client, options) = (client.clone(), options.clone());
            async move {
                let Some(spec) = next else { return Ok(None) };
                let spec = spec?;
                let page = fetch::<T>(&client, &spec, &options).await?;
                let next = page.next_page(&spec).map(Ok);
                Ok(Some((page, next)))
            }
        }))
    }

    /// Every item across pages, fetching each page as the previous one runs out
    pub fn items(self) -> BoxStream<T::Item> {
        self.pages()
            .map_ok(|page| stream::iter(page.into_items().into_iter().map(Ok)))
            .try_flatten()
            .boxed()
    }

    /// Collects up to `max_items` items across pages, stopping as soon as it has them
    ///
    /// # Errors
    ///
    /// The first error any page returns
    pub async fn to_vec(self, max_items: usize) -> Result<Vec<T::Item>> {
        let mut out = Vec::new();
        if max_items == 0 {
            return Ok(out);
        }

        let mut items = self.items();

        while let Some(item) = items.try_next().await? {
            out.push(item);
            if out.len() >= max_items {
                break;
            }
        }

        Ok(out)
    }
}

async fn fetch<T: Paginated>(client: &StatsCC, spec: &Spec, options: &RequestOptions) -> Result<T> {
    send::<T>(client, spec, options)
        .await
        .map(|response| response.data)
}

impl<T: Paginated, P: 'static> IntoFuture for PageRequest<T, P> {
    type Output = Result<T>;
    type IntoFuture = BoxFuture<Result<T>>;

    fn into_future(self) -> Self::IntoFuture {
        self.request.into_future()
    }
}

impl<T, P> fmt::Debug for PageRequest<T, P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PageRequest")
            .field("request", &self.request)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::sealed::NextPage;
    use super::*;

    fn spec(query: &[(&str, &str)]) -> Spec {
        let mut spec = Spec::get(["v2", "items"]);

        for (key, value) in query {
            spec.set_query(key, *value);
        }

        spec
    }

    fn items_page(page: i32, total_pages: i64) -> ItemsEntity {
        serde_json::from_value(serde_json::json!({
			"items": [],
			"pagination": { "page": page, "per_page": 10, "total_items": 25, "total_pages": total_pages },
		}))
		.unwrap()
    }

    #[test]
    fn advances_page_numbers_until_the_last_page() {
        let next = items_page(1, 3)
            .next_page(&spec(&[("per_page", "10")]))
            .unwrap();

        assert_eq!(next.query_value("page"), Some("2"));
        assert_eq!(next.query_value("per_page"), Some("10"));
        assert!(items_page(3, 3).next_page(&spec(&[])).is_none());
        assert!(items_page(1, 0).next_page(&spec(&[])).is_none());
    }

    #[test]
    fn follows_the_webhook_cursor_until_null() {
        let page = WebhookProfilesPageEntity {
            profiles: Vec::new(),
            next_cursor: Some("abc".into()),
        };

        assert_eq!(
            page.next_page(&spec(&[("cursor", "old")]))
                .unwrap()
                .query_value("cursor"),
            Some("abc")
        );

        let last = WebhookProfilesPageEntity {
            profiles: Vec::new(),
            next_cursor: None,
        };

        assert!(last.next_page(&spec(&[])).is_none());
    }
}
