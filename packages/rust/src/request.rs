use std::fmt;
use std::future::{Future, IntoFuture};
use std::marker::PhantomData;
use std::pin::Pin;
use std::time::Duration;

use http::header::CONTENT_TYPE;
use http::{HeaderMap, HeaderName, HeaderValue, Method};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use url::Url;

use crate::client::{Inner, StatsCC, parse_header};
use crate::error::{ApiError, Error, Result};
use crate::response::{ApiResponse, ResponseMeta};
use crate::retry;

/// A boxed, `Send` future, as awaiting a [`Request`] or a [`PageRequest`](crate::PageRequest) gives
pub type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send + 'static>>;

/// A call that has not been sent yet. `.await` it for the body, or set per-request options first:
///
/// ```no_run
/// use std::time::Duration;
/// use statscc::types::GetProfileQuery;
///
/// # async fn run(statscc: statscc::StatsCC, id: &str) -> statscc::Result<()> {
/// let profile = statscc
///     .profiles()
///     .get(id)
///     .params(GetProfileQuery { increment_views: Some(false) })
///     .timeout(Duration::from_secs(5))
///     .max_retries(0)
///     .header("x-app-version", "1.4.0")
///     .await?;
///
/// let response = statscc.profiles().get(id).with_response().await?;
/// println!("{:?} requests left", response.response.quota.map(|q| q.remaining));
/// # Ok(())
/// # }
/// ```
///
/// Dropping the future cancels the request and any retry still to come
#[must_use = "a request does nothing until it is awaited"]
pub struct Request<T, P = ()> {
    client: StatsCC,
    spec: Result<Spec>,
    options: RequestOptions,
    _marker: PhantomData<fn() -> (T, P)>,
}

/// Optional parameters a [`Request`] takes through [`Request::params`]: an operation's generated `<Operation>Query`,
/// or [`ConfigParams`]
pub trait Params: sealed::ApplyParams + Send + 'static {}

/// Options of the config routes
///
/// ```no_run
/// # async fn run(statscc: statscc::StatsCC) -> statscc::Result<()> {
/// use statscc::ConfigParams;
///
/// let config = statscc.config().get().params(ConfigParams::locale("fr")).await?;
/// # Ok(())
/// # }
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct ConfigParams {
    /// Language for the `display` strings, as a Ubisoft locale code such as `fr`. Falls back to English
    pub locale: Option<String>,
}

/// One API call as the resources describe it: method, path segments, query, headers and body
#[derive(Clone, Debug)]
#[expect(unnameable_types, reason = "only the crate's sealed traits take it")]
pub struct Spec {
    method: Method,
    path: Vec<String>,
    query: Vec<(String, String)>,
    headers: Vec<(HeaderName, HeaderValue)>,
    body: Option<Vec<u8>>,
}

/// Per-request overrides of the client's options
#[derive(Clone, Default)]
pub(crate) struct RequestOptions {
    timeout: Option<Duration>,
    max_retries: Option<u32>,
    headers: Vec<(String, String)>,
}

pub(crate) mod sealed {
    use super::{Result, Spec};

    #[expect(
        unnameable_types,
        reason = "sealed, so only the crate applies parameters"
    )]
    pub trait ApplyParams {
        fn apply(&self, spec: &mut Spec) -> Result<()>;
    }
}

impl<T, P> Request<T, P> {
    pub(crate) fn new(client: &StatsCC, spec: Result<Spec>) -> Self {
        Self {
            client: client.clone(),
            spec,
            options: RequestOptions::default(),
            _marker: PhantomData,
        }
    }

    /// How long each attempt may take, its body included, before it is abandoned and retried
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.options.timeout = Some(timeout);
        self
    }

    /// Retries of a 429 or 5xx response, a timeout or a connection failure
    pub fn max_retries(mut self, max_retries: u32) -> Self {
        self.options.max_retries = Some(max_retries);
        self
    }

    /// An extra header for this request
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.options.headers.push((name.into(), value.into()));
        self
    }

    pub(crate) fn into_parts(self) -> (StatsCC, Result<Spec>, RequestOptions) {
        (self.client, self.spec, self.options)
    }
}

impl<T, P: Params> Request<T, P> {
    /// The operation's optional parameters
    pub fn params(mut self, params: P) -> Self {
        if let Ok(spec) = &mut self.spec
            && let Err(error) = params.apply(spec)
        {
            self.spec = Err(error);
        }

        self
    }
}

impl<T: DeserializeOwned + Send + 'static, P: 'static> Request<T, P> {
    /// Sends the request and returns the body together with the status, request id, rate-limit and quota state
    ///
    /// # Errors
    ///
    /// See [`Error`]
    pub async fn with_response(self) -> Result<ApiResponse<T>> {
        let (client, spec, options) = self.into_parts();
        send(&client, &spec?, &options).await
    }
}

impl<T: DeserializeOwned + Send + 'static, P: 'static> IntoFuture for Request<T, P> {
    type Output = Result<T>;
    type IntoFuture = BoxFuture<Result<T>>;

    fn into_future(self) -> Self::IntoFuture {
        Box::pin(async move { self.with_response().await.map(|response| response.data) })
    }
}

/// Leaves out header values, which may hold a credential
impl<T, P> fmt::Debug for Request<T, P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut debug = f.debug_struct("Request");

        if let Ok(spec) = &self.spec {
            debug
                .field("method", &spec.method)
                .field("path", &spec.path)
                .field("query", &spec.query);
        }

        let header_names: Vec<&str> = self
            .options
            .headers
            .iter()
            .map(|(name, _)| name.as_str())
            .collect();

        debug
            .field("timeout", &self.options.timeout)
            .field("max_retries", &self.options.max_retries)
            .field("headers", &header_names)
            .finish_non_exhaustive()
    }
}

impl<T: sealed::ApplyParams + Send + 'static> Params for T {}

impl ConfigParams {
    /// Display strings in `locale`, such as `fr`
    pub fn locale(locale: impl Into<String>) -> Self {
        Self {
            locale: Some(locale.into()),
        }
    }
}

impl sealed::ApplyParams for ConfigParams {
    fn apply(&self, spec: &mut Spec) -> Result<()> {
        let name = HeaderName::from_static("x-locale");
        spec.headers.retain(|(header, _)| *header != name);

        if let Some(locale) = &self.locale {
            let value = HeaderValue::from_str(locale)
                .map_err(|_| Error::Config(format!("invalid locale {locale:?}")))?;

            spec.headers.push((name, value));
        }

        Ok(())
    }
}

macro_rules! query_params {
    ($($name:path),* $(,)?) => {$(
        impl sealed::ApplyParams for $name {
            fn apply(&self, spec: &mut Spec) -> Result<()> {
                spec.query = encode_query(self)?;
                Ok(())
            }
        }
    )*};
}

query_params!(
    crate::types::GetProfileQuery,
    crate::types::GetProfileByUsernameQuery,
    crate::types::GetProfileByVanityQuery,
    crate::types::GetProfileSummaryQuery,
    crate::types::GetProfileMatchesQuery,
    crate::types::GetProfileEncountersQuery,
    crate::types::GetProfileMapsQuery,
    crate::types::GetProfileOperatorsQuery,
    crate::types::GetProfileDatacentersQuery,
    crate::types::GetProfileSessionsQuery,
    crate::types::GetRankDistributionQuery,
    crate::types::SearchItemsQuery,
    crate::types::ListWebhookProfilesQuery,
);

impl Spec {
    pub(crate) fn new<S: Into<String>>(method: Method, path: impl IntoIterator<Item = S>) -> Self {
        Self {
            method,
            path: path.into_iter().map(Into::into).collect(),
            query: Vec::new(),
            headers: Vec::new(),
            body: None,
        }
    }

    pub(crate) fn get<S: Into<String>>(path: impl IntoIterator<Item = S>) -> Self {
        Self::new(Method::GET, path)
    }

    /// Replaces the query with `params`, serialized by [`encode_query`]
    pub(crate) fn query(mut self, params: &impl Serialize) -> Result<Self> {
        self.query = encode_query(params)?;
        Ok(self)
    }

    pub(crate) fn json(mut self, body: &impl Serialize) -> Result<Self> {
        let body = serde_json::to_vec(body)
            .map_err(|error| Error::Config(format!("could not encode the body: {error}")))?;

        self.body = Some(body);
        Ok(self)
    }

    /// Sets one query parameter, replacing any value it had
    pub(crate) fn set_query(&mut self, name: &str, value: impl Into<String>) {
        self.query.retain(|(key, _)| key != name);
        self.query.push((name.to_owned(), value.into()));
    }

    pub(crate) fn query_value(&self, name: &str) -> Option<&str> {
        self.query
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
}

/// Query pairs from a struct: `None` fields are left out, an array repeats its parameter once per item, as the
/// document's default form style has it, and everything else is sent as its JSON scalar
fn encode_query(params: &impl Serialize) -> Result<Vec<(String, String)>> {
    let value = serde_json::to_value(params)
        .map_err(|error| Error::Config(format!("could not encode the query: {error}")))?;

    let Value::Object(fields) = value else {
        return Ok(Vec::new());
    };

    let pairs = fields
        .into_iter()
        .flat_map(|(key, value)| {
            let values = match value {
                Value::Null => Vec::new(),
                Value::Array(items) => items
                    .iter()
                    .filter(|item| !item.is_null())
                    .map(scalar)
                    .collect(),
                other => vec![scalar(&other)],
            };

            values.into_iter().map(move |value| (key.clone(), value))
        })
        .collect();

    Ok(pairs)
}

fn scalar(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// Sends a request, retrying as [`retry::delay`] decides, and decodes its body. A body-less response, such as a
/// 204, decodes as JSON `null`, which is `()`
pub(crate) async fn send<T: DeserializeOwned>(
    client: &StatsCC,
    spec: &Spec,
    options: &RequestOptions,
) -> Result<ApiResponse<T>> {
    let (body, response) = execute(client, spec, options).await?;
    let bytes: &[u8] = if body.is_empty() { b"null" } else { &body };

    let data = serde_json::from_slice(bytes).map_err(|source| Error::Decode {
        status: response.status,
        request_id: response.request_id.clone(),
        source,
    })?;

    Ok(ApiResponse { data, response })
}

async fn execute(
    client: &StatsCC,
    spec: &Spec,
    options: &RequestOptions,
) -> Result<(Vec<u8>, ResponseMeta)> {
    let inner = &client.inner;
    let url = build_url(&inner.base_url, spec);
    let headers = build_headers(inner, spec, options)?;
    let timeout = options.timeout.unwrap_or(inner.timeout);
    let max_retries = options.max_retries.unwrap_or(inner.max_retries);
    let mut retries = 0;

    loop {
        let error = match attempt(inner, spec, url.clone(), headers.clone(), timeout).await {
            Ok((meta, body)) => {
                client.record_response(&meta);

                if meta.is_success() {
                    return Ok((body, meta));
                }

                Error::from_response(ApiError::new(meta, &body))
            }
            Err(error) if error.is_timeout() => Error::Timeout(timeout),
            Err(error) => Error::Connection(error.into()),
        };

        let delay = retry::delay(&error, retries + 1, inner.max_retry_delay, fastrand::f64());
        let Some(delay) = delay.filter(|_| retries < max_retries) else {
            return Err(error);
        };

        tokio::time::sleep(delay).await;
        retries += 1;
    }
}

/// One attempt, its body read within `timeout` too
async fn attempt(
    inner: &Inner,
    spec: &Spec,
    url: Url,
    headers: HeaderMap,
    timeout: Duration,
) -> reqwest::Result<(ResponseMeta, Vec<u8>)> {
    let mut request = inner
        .http
        .request(spec.method.clone(), url)
        .headers(headers)
        .timeout(timeout);

    if let Some(body) = &spec.body {
        request = request.body(body.clone());
    }

    let response = request.send().await?;
    let status = response.status().as_u16();
    let headers = response.headers().clone();
    let body = response.bytes().await?;

    Ok((ResponseMeta::from_headers(status, headers), body.to_vec()))
}

/// The base URL with each path segment percent-encoded onto it, then the query
fn build_url(base: &Url, spec: &Spec) -> Url {
    let mut url = base.clone();

    if let Ok(mut segments) = url.path_segments_mut() {
        segments.pop_if_empty().extend(&spec.path);
    }

    if !spec.query.is_empty() {
        url.query_pairs_mut().extend_pairs(&spec.query);
    }

    url
}

/// The client's headers, then the operation's, then the call's, each replacing a header of the same name
fn build_headers(inner: &Inner, spec: &Spec, options: &RequestOptions) -> Result<HeaderMap> {
    let mut headers = inner.headers.clone();

    if spec.body.is_some() {
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
    }

    for (name, value) in &spec.headers {
        headers.insert(name.clone(), value.clone());
    }

    for (name, value) in &options.headers {
        let (name, value) = parse_header(name, value.clone())?;
        headers.insert(name, value);
    }

    Ok(headers)
}
