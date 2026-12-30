use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use http::header::{ACCEPT, USER_AGENT};
use http::{HeaderMap, HeaderName, HeaderValue};
use url::Url;

use crate::config::{ConfigCache, ConfigCacheOptions};
use crate::error::{Error, Result};
use crate::resources::{
    Bans, Config, Distributions, Items, Leaderboards, Matches, Profiles, Stats, Webhooks,
};
use crate::response::ResponseMeta;

/// The production Siege API
pub const DEFAULT_BASE_URL: &str = "https://api.stats.cc/siege";

const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);
const DEFAULT_MAX_RETRIES: u32 = 2;
const DEFAULT_MAX_RETRY_DELAY: Duration = Duration::from_secs(60);
const API_KEY_ENV: &str = "STATSCC_API_KEY";
const BASE_URL_ENV: &str = "STATSCC_BASE_URL";
const API_KEY_HEADER: HeaderName = HeaderName::from_static("x-api-key");
const SDK_USER_AGENT: HeaderValue =
    HeaderValue::from_static(concat!("stats-cc-sdk-rust/", env!("CARGO_PKG_VERSION")));

/// The stats.cc Siege API client
///
/// Cheap to clone: clones share one connection pool and one [`last_response`](Self::last_response).
/// `Send` and `Sync`, so one client serves every task
///
/// ```no_run
/// # async fn run() -> statscc::Result<()> {
/// let statscc = statscc::StatsCC::new("scc_...")?;
/// let profile = statscc.profiles().get("f67508fb-fd32-414e-8c8c-e1dff7b2eb92").await?;
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct StatsCC {
    pub(crate) inner: Arc<Inner>,
}

/// The settings every clone of a client shares
pub(crate) struct Inner {
    pub(crate) http: reqwest::Client,
    pub(crate) base_url: Url,
    /// Sent with every request: `accept`, `user-agent`, the API key and the builder's headers
    pub(crate) headers: HeaderMap,
    pub(crate) timeout: Duration,
    pub(crate) max_retries: u32,
    pub(crate) max_retry_delay: Duration,
    pub(crate) config_cache: Option<ConfigCache>,
    last_response: Mutex<Option<ResponseMeta>>,
}

/// Configures a [`StatsCC`]. Every option has a default, so `StatsCC::builder().build()` is a working client
///
/// ```no_run
/// use std::time::Duration;
///
/// # fn run() -> statscc::Result<()> {
/// let statscc = statscc::StatsCC::builder()
///     .api_key("scc_...")
///     .timeout(Duration::from_secs(10))
///     .max_retries(5)
///     .header("x-app-version", "1.4.0")
///     .build()?;
/// # Ok(())
/// # }
/// ```
#[derive(Default)]
#[must_use = "a builder does nothing until `build` is called"]
pub struct ClientBuilder {
    api_key: ApiKey,
    base_url: Option<String>,
    timeout: Option<Duration>,
    max_retries: Option<u32>,
    max_retry_delay: Option<Duration>,
    headers: Vec<(String, String)>,
    http: Option<reqwest::Client>,
    config_cache: Option<ConfigCacheOptions>,
}

/// Where the builder takes the API key from
#[derive(Default)]
enum ApiKey {
    #[default]
    FromEnv,
    None,
    Key(String),
}

impl StatsCC {
    /// A client sending `api_key`, secret or publishable, with every other option at its default. The base URL comes
    /// from `STATSCC_BASE_URL`, else production. [`builder`](Self::builder) sets the other options
    ///
    /// ```no_run
    /// # fn run() -> statscc::Result<()> {
    /// let statscc = statscc::StatsCC::new("scc_pub_...")?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// [`Error::Config`] when the key is not a valid header value or `STATSCC_BASE_URL` is not usable
    pub fn new(api_key: impl Into<String>) -> Result<Self> {
        Self::builder().api_key(api_key).build()
    }

    /// A client with every default: the key from `STATSCC_API_KEY`, or none when it is unset, and the base URL from
    /// `STATSCC_BASE_URL`, else production
    ///
    /// ```no_run
    /// # fn run() -> statscc::Result<()> {
    /// let statscc = statscc::StatsCC::from_env()?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// [`Error::Config`] when `STATSCC_BASE_URL` or `STATSCC_API_KEY` is not usable
    pub fn from_env() -> Result<Self> {
        Self::builder().build()
    }

    /// Starts configuring a client, the key included. Left unset, the key is read from `STATSCC_API_KEY`
    pub fn builder() -> ClientBuilder {
        ClientBuilder::default()
    }

    /// Game concepts every other response refers to by slug
    #[must_use]
    pub fn config(&self) -> Config<'_> {
        Config::new(self)
    }

    /// Profiles: lookups, search, and each profile's stats and history
    #[must_use]
    pub fn profiles(&self) -> Profiles<'_> {
        Profiles::new(self)
    }

    /// Matches
    #[must_use]
    pub fn matches(&self) -> Matches<'_> {
        Matches::new(self)
    }

    /// Leaderboards
    #[must_use]
    pub fn leaderboards(&self) -> Leaderboards<'_> {
        Leaderboards::new(self)
    }

    /// Rank distributions and the Community Wrapped
    #[must_use]
    pub fn distributions(&self) -> Distributions<'_> {
        Distributions::new(self)
    }

    /// The bans timeline
    #[must_use]
    pub fn bans(&self) -> Bans<'_> {
        Bans::new(self)
    }

    /// Marketplace items
    #[must_use]
    pub fn items(&self) -> Items<'_> {
        Items::new(self)
    }

    /// Site-wide stats
    #[must_use]
    pub fn stats(&self) -> Stats<'_> {
        Stats::new(self)
    }

    /// Webhook endpoints, their profile subscriptions, and signature verification
    #[must_use]
    pub fn webhooks(&self) -> Webhooks<'_> {
        Webhooks::new(self)
    }

    /// The status, request id, rate-limit and quota state of the latest response this client or a clone of it
    /// received, retries included. With requests in flight at once, prefer
    /// [`Request::with_response`](crate::Request::with_response) on the call itself
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC, id: &str) -> statscc::Result<()> {
    /// statscc.profiles().get(id).await?;
    /// if let Some(quota) = statscc.last_response().and_then(|response| response.quota) {
    ///     println!("{} of {} requests left", quota.remaining, quota.limit);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    #[must_use]
    pub fn last_response(&self) -> Option<ResponseMeta> {
        self.inner
            .last_response
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The base URL requests go to
    #[must_use]
    pub fn base_url(&self) -> &str {
        self.inner.base_url.as_str()
    }

    pub(crate) fn record_response(&self, meta: &ResponseMeta) {
        *self
            .inner
            .last_response
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(meta.clone());
    }
}

impl fmt::Debug for StatsCC {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let inner = &self.inner;
        let api_key = inner.headers.get(API_KEY_HEADER).map(|_| "<redacted>");

        f.debug_struct("StatsCC")
            .field("base_url", &inner.base_url.as_str())
            .field("api_key", &api_key)
            .field("timeout", &inner.timeout)
            .field("max_retries", &inner.max_retries)
            .field("max_retry_delay", &inner.max_retry_delay)
            .field("config_cache", &inner.config_cache.is_some())
            .finish_non_exhaustive()
    }
}

impl ClientBuilder {
    /// The application's API key, secret or publishable. Defaults to `STATSCC_API_KEY`. Every route needs one, and
    /// only webhook verification works without it
    pub fn api_key(mut self, api_key: impl Into<String>) -> Self {
        self.api_key = ApiKey::Key(api_key.into());
        self
    }

    /// Sends no API key, even when `STATSCC_API_KEY` is set
    pub fn no_api_key(mut self) -> Self {
        self.api_key = ApiKey::None;
        self
    }

    /// Defaults to `STATSCC_BASE_URL`, then [`DEFAULT_BASE_URL`]
    pub fn base_url(mut self, base_url: impl Into<String>) -> Self {
        self.base_url = Some(base_url.into());
        self
    }

    /// How long each attempt may take, its body included, before it is abandoned and retried. Defaults to 30 s
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// Retries of a 429 or 5xx response, a timeout or a connection failure. Defaults to 2
    pub fn max_retries(mut self, max_retries: u32) -> Self {
        self.max_retries = Some(max_retries);
        self
    }

    /// The longest `Retry-After` the client waits out before retrying. A longer one returns the error at once.
    /// Defaults to 60 s
    pub fn max_retry_delay(mut self, max_retry_delay: Duration) -> Self {
        self.max_retry_delay = Some(max_retry_delay);
        self
    }

    /// A header sent with every request
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    /// The `reqwest` client to send requests with, to share a connection pool or set a proxy. Its own timeout, if
    /// any, applies on top of [`timeout`](Self::timeout)
    pub fn http_client(mut self, client: reqwest::Client) -> Self {
        self.http = Some(client);
        self
    }

    /// Turns on the cache behind [`Config::cached`](crate::resources::Config::cached). Off by default
    ///
    /// ```no_run
    /// use statscc::ConfigCacheOptions;
    ///
    /// # fn run() -> statscc::Result<()> {
    /// let statscc = statscc::StatsCC::builder().config_cache(ConfigCacheOptions::default()).build()?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn config_cache(mut self, options: ConfigCacheOptions) -> Self {
        self.config_cache = Some(options);
        self
    }

    /// Builds the client
    ///
    /// # Errors
    ///
    /// [`Error::Config`] when the base URL is not an absolute `http` or `https` URL, a header or the API key is not a
    /// valid header value, the config cache's refresh interval is zero, or the HTTP client cannot start
    pub fn build(self) -> Result<StatsCC> {
        if let Some(options) = &self.config_cache {
            options.validate()?;
        }

        let api_key = match self.api_key {
            ApiKey::FromEnv => read_env(API_KEY_ENV),
            ApiKey::None => None,
            ApiKey::Key(key) => Some(key),
        };

        let base_url = self.base_url.or_else(|| read_env(BASE_URL_ENV));
        let base_url = parse_base_url(base_url.as_deref().unwrap_or(DEFAULT_BASE_URL))?;
        let headers = default_headers(api_key, self.headers)?;

        let http = match self.http {
            Some(http) => http,
            None => reqwest::Client::builder().build().map_err(|error| {
                Error::Config(format!("could not start the HTTP client: {error}"))
            })?,
        };

        Ok(StatsCC {
            inner: Arc::new(Inner {
                http,
                base_url,
                headers,
                timeout: self.timeout.unwrap_or(DEFAULT_TIMEOUT),
                max_retries: self.max_retries.unwrap_or(DEFAULT_MAX_RETRIES),
                max_retry_delay: self.max_retry_delay.unwrap_or(DEFAULT_MAX_RETRY_DELAY),
                config_cache: self.config_cache.map(ConfigCache::new),
                last_response: Mutex::new(None),
            }),
        })
    }
}

impl fmt::Debug for ClientBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let api_key = match self.api_key {
            ApiKey::FromEnv => "from STATSCC_API_KEY",
            ApiKey::None => "none",
            ApiKey::Key(_) => "<redacted>",
        };

        f.debug_struct("ClientBuilder")
            .field("api_key", &api_key)
            .field("base_url", &self.base_url)
            .field("timeout", &self.timeout)
            .field("max_retries", &self.max_retries)
            .field("max_retry_delay", &self.max_retry_delay)
            .field("config_cache", &self.config_cache)
            .finish_non_exhaustive()
    }
}

/// A variable of the environment, trimmed, or `None` when it is unset, empty or not Unicode
#[expect(
    clippy::disallowed_methods,
    reason = "the builder's defaults are the SDK's only configuration from the environment"
)]
fn read_env(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

/// Parses an absolute `http` or `https` URL. A trailing slash is dropped so every path joins it the same way
fn parse_base_url(base_url: &str) -> Result<Url> {
    let url = Url::parse(base_url.trim_end_matches('/'))
        .map_err(|error| Error::Config(format!("invalid base URL {base_url:?}: {error}")))?;

    if !matches!(url.scheme(), "http" | "https") || url.cannot_be_a_base() {
        return Err(Error::Config(format!(
            "invalid base URL {base_url:?}: not an http or https URL"
        )));
    }

    Ok(url)
}

/// The headers every request sends. The builder's headers come last, so one may replace a default
fn default_headers(api_key: Option<String>, extra: Vec<(String, String)>) -> Result<HeaderMap> {
    let mut headers = HeaderMap::new();
    headers.insert(ACCEPT, HeaderValue::from_static("application/json"));
    headers.insert(USER_AGENT, SDK_USER_AGENT);

    if let Some(api_key) = api_key {
        let mut value = HeaderValue::try_from(api_key)
            .map_err(|_| Error::Config("the API key is not a valid header value".into()))?;

        value.set_sensitive(true);
        headers.insert(API_KEY_HEADER, value);
    }

    for (name, value) in extra {
        let (name, value) = parse_header(&name, value)?;
        headers.insert(name, value);
    }

    Ok(headers)
}

/// A header from the name and value a caller gave
pub(crate) fn parse_header(name: &str, value: String) -> Result<(HeaderName, HeaderValue)> {
    let name = HeaderName::try_from(name)
        .map_err(|_| Error::Config(format!("invalid header name {name:?}")))?;

    let value = HeaderValue::try_from(value)
        .map_err(|_| Error::Config(format!("invalid value for header {name}")))?;

    Ok((name, value))
}
