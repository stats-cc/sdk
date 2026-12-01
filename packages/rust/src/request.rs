use std::fmt;
use std::future::{Future, IntoFuture};
use std::marker::PhantomData;
use std::pin::Pin;
use std::time::Duration;

use http::{HeaderMap, HeaderName, HeaderValue, Method};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::client::StatsCC;
use crate::error::{ApiError, Error, Result};
use crate::response::{ApiResponse, ResponseMeta};
use crate::retry::{is_retryable_status, retry_delay};

/// A boxed, `Send` future, as [`Request`] and [`PageRequest`](crate::PageRequest) resolve to
pub type BoxFuture<T> = Pin<Box<dyn Future<Output = T> + Send + 'static>>;

/// One API call: method, path segments, query, headers and body
#[derive(Clone, Debug)]
#[doc(hidden)]
pub struct Spec {
    pub(crate) method: Method,
    pub(crate) path: Vec<String>,
    pub(crate) query: Vec<(String, String)>,
    pub(crate) headers: Vec<(HeaderName, HeaderValue)>,
    pub(crate) body: Option<Vec<u8>>,
}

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
        self.body = Some(
            serde_json::to_vec(body)
                .map_err(|error| Error::Config(format!("could not encode the body: {error}")))?,
        );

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
pub(crate) fn encode_query(params: &impl Serialize) -> Result<Vec<(String, String)>> {
    let value = serde_json::to_value(params)
        .map_err(|error| Error::Config(format!("could not encode the query: {error}")))?;
    let Value::Object(fields) = value else {
        return Ok(Vec::new());
    };

    Ok(fields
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
        .collect())
}

fn scalar(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// Optional parameters a [`Request`] takes through [`Request::params`]: an operation's generated `<Operation>Query`,
/// or [`ConfigParams`]
pub trait Params: sealed::ApplyParams + Send + 'static {}

pub(crate) mod sealed {
    use super::{Result, Spec};

    pub trait ApplyParams {
        fn apply(&self, spec: &mut Spec) -> Result<()>;
    }
}

impl<T: sealed::ApplyParams + Send + 'static> Params for T {}

/// Options of the config routes
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct ConfigParams {
    /// Language for the `display` strings, as a Ubisoft locale code such as `fr`. Falls back to English
    pub locale: Option<String>,
}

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
        spec.headers.retain(|(name, _)| name != "x-locale");
        if let Some(locale) = &self.locale {
            let value = HeaderValue::from_str(locale)
                .map_err(|_| Error::Config(format!("invalid locale {locale:?}")))?;
            spec.headers
                .push((HeaderName::from_static("x-locale"), value));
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
    crate::types::GetRankDistributionQuery,
    crate::types::SearchItemsQuery,
    crate::types::ListWebhookProfilesQuery,
);

/// Per-request overrides of the client's options
#[derive(Clone, Debug, Default)]
pub(crate) struct RequestOptions {
    pub(crate) timeout: Option<Duration>,
    pub(crate) max_retries: Option<u32>,
    pub(crate) headers: Vec<(String, String)>,
}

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

impl<T, P> fmt::Debug for Request<T, P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Request")
            .field("spec", &self.spec)
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

/// Sends a request with retries and decodes its body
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
    let headers = build_headers(client, spec, options)?;
    let max_retries = options.max_retries.unwrap_or(inner.max_retries);
    let timeout = options.timeout.unwrap_or(inner.timeout);

    let mut attempt: u32 = 0;

    loop {
        let mut builder = inner
            .http
            .request(spec.method.clone(), url.clone())
            .headers(headers.clone())
            .timeout(timeout);

        if let Some(body) = &spec.body {
            builder = builder.body(body.clone());
        }

        let delay = match read(builder).await {
            Ok((status, response_headers, body)) => {
                let meta = ResponseMeta::from_headers(status, response_headers);
                client.record_response(&meta);
                if (200..300).contains(&status) {
                    return Ok((body, meta));
                }

                let error = ApiError::new(
                    status,
                    meta.headers.clone(),
                    &body,
                    meta.rate_limit,
                    meta.quota,
                );

                let retryable = is_retryable_status(status, &error.kind);
                let delay = retry_delay(attempt + 1, Some(&error.headers), fastrand::f64());
                let error = Error::from_response(error);
                if attempt >= max_retries || !retryable || delay > inner.max_retry_delay {
                    return Err(error);
                }

                delay
            }
            Err(error) => {
                let error = if error.is_timeout() {
                    Error::Timeout(timeout)
                } else {
                    Error::Connection(error.into())
                };

                if attempt >= max_retries {
                    return Err(error);
                }

                retry_delay(attempt + 1, None, fastrand::f64())
            }
        };

        tokio::time::sleep(delay).await;
        attempt += 1;
    }
}

async fn read(builder: reqwest::RequestBuilder) -> reqwest::Result<(u16, HeaderMap, Vec<u8>)> {
    let response = builder.send().await?;
    let status = response.status().as_u16();
    let headers = response.headers().clone();
    let body = response.bytes().await?;
    Ok((status, headers, body.to_vec()))
}

fn build_url(base: &url::Url, spec: &Spec) -> url::Url {
    let mut url = base.clone();
    if let Ok(mut segments) = url.path_segments_mut() {
        segments.pop_if_empty().extend(&spec.path);
    }

    if !spec.query.is_empty() {
        url.query_pairs_mut().extend_pairs(&spec.query);
    }

    url
}

fn build_headers(client: &StatsCC, spec: &Spec, options: &RequestOptions) -> Result<HeaderMap> {
    let inner = &client.inner;
    let mut headers = HeaderMap::new();
    headers.insert(
        http::header::ACCEPT,
        HeaderValue::from_static("application/json"),
    );

    headers.insert(
        http::header::USER_AGENT,
        HeaderValue::from_str(&format!("stats-cc-sdk-rust/{}", crate::VERSION))
            .unwrap_or_else(|_| HeaderValue::from_static("stats-cc-sdk-rust")),
    );

    if let Some(api_key) = &inner.api_key {
        headers.insert("x-api-key", api_key.clone());
    }

    if spec.body.is_some() {
        headers.insert(
            http::header::CONTENT_TYPE,
            HeaderValue::from_static("application/json"),
        );
    }

    for (name, value) in &inner.headers {
        headers.insert(name.clone(), value.clone());
    }

    for (name, value) in &spec.headers {
        headers.insert(name.clone(), value.clone());
    }

    for (name, value) in &options.headers {
        let name = HeaderName::try_from(name.as_str())
            .map_err(|_| Error::Config(format!("invalid header name {name:?}")))?;
        let value = HeaderValue::try_from(value.as_str())
            .map_err(|_| Error::Config(format!("invalid value for header {name}")))?;
        headers.insert(name, value);
    }

    Ok(headers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Serialize)]
    struct Query {
        name: Option<&'static str>,
        tags: Vec<&'static str>,
        page: Option<u32>,
        flag: bool,
        missing: Option<u32>,
    }

    #[test]
    fn encodes_queries_like_the_other_sdks() {
        let query = Query {
            name: Some("black ice"),
            tags: vec!["Y8S3,Y8S4", "rarity_legendary"],
            page: Some(2),
            flag: false,
            missing: None,
        };

        assert_eq!(
            encode_query(&query).unwrap(),
            [
                ("flag", "false"),
                ("name", "black ice"),
                ("page", "2"),
                ("tags", "Y8S3,Y8S4"),
                ("tags", "rarity_legendary")
            ]
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .to_vec()
        );
    }

    #[test]
    fn encodes_path_segments() {
        let base = url::Url::parse("https://api.stats.cc/siege").unwrap();
        let spec = Spec::get(["v2", "profiles", "pc", "Some Name/1"]);
        assert_eq!(
            build_url(&base, &spec).as_str(),
            "https://api.stats.cc/siege/v2/profiles/pc/Some%20Name%2F1"
        );
    }
}
