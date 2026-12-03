use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

use tokio::sync::Mutex;
use tokio::task::JoinHandle;

use super::SiegeConfig;
use crate::client::StatsCC;
use crate::error::{Error, Result};
use crate::request::ConfigParams;

const DEFAULT_REFRESH_INTERVAL: Duration = Duration::from_secs(3600);

/// How long [`Config::cached`](crate::resources::Config::cached) keeps serving a stale copy after a failed fetch before
/// it tries again
const RETRY_AFTER_FAILURE: Duration = Duration::from_secs(60);

/// The clock the cache reads staleness from
type Clock = Arc<dyn Fn() -> SystemTime + Send + Sync>;

/// What the cache calls with each failed background or stale-copy refresh
type ErrorHandler = Arc<dyn Fn(&Error) + Send + Sync>;

/// How the client caches `GET /v2/config`, passed to
/// [`ClientBuilder::config_cache`](crate::ClientBuilder::config_cache) to turn the cache on
///
/// ```no_run
/// use std::time::Duration;
/// use statscc::ConfigCacheOptions;
///
/// # fn run() -> statscc::Result<()> {
/// let options = ConfigCacheOptions::default()
///     .refresh_interval(Duration::from_secs(15 * 60))
///     .locale("fr")
///     .on_refresh_error(|error| eprintln!("config refresh failed: {error}"));
///
/// let statscc = statscc::StatsCC::builder().config_cache(options).build()?;
/// # Ok(())
/// # }
/// ```
#[derive(Clone)]
pub struct ConfigCacheOptions {
    refresh_interval: Duration,
    locale: Option<String>,
    now: Option<Clock>,
    on_refresh_error: Option<ErrorHandler>,
}

/// Handle of the task [`Config::start_background_refresh`](crate::resources::Config::start_background_refresh)
/// started. The task stops when [`stop`](Self::stop) is called or the handle is dropped
#[derive(Debug)]
#[must_use = "background refresh stops when its handle is dropped"]
pub struct BackgroundRefresh {
    task: JoinHandle<()>,
}

/// The cached config of one client and the lock that lets one fetch run at a time
pub(crate) struct ConfigCache {
    options: ConfigCacheOptions,
    state: Mutex<State>,
    /// Fetches finished, read before waiting on `state` to tell whether one finished meanwhile
    attempts: AtomicU64,
}

#[derive(Default)]
struct State {
    config: Option<SiegeConfig>,
    /// When the latest fetch failed, `None` once one succeeds
    failed_at: Option<SystemTime>,
}

impl ConfigCacheOptions {
    /// How old the cached copy may grow before the next call refetches it, and how often background refresh fetches.
    /// Defaults to one hour. [`ClientBuilder::build`](crate::ClientBuilder::build) refuses zero
    pub fn refresh_interval(mut self, refresh_interval: Duration) -> Self {
        self.refresh_interval = refresh_interval;
        self
    }

    /// The locale the cache fetches in, such as `fr`, for the config's display strings. Defaults to English
    pub fn locale(mut self, locale: impl Into<String>) -> Self {
        self.locale = Some(locale.into());
        self
    }

    /// The clock staleness is read from. Defaults to the system clock
    pub fn now(mut self, now: impl Fn() -> SystemTime + Send + Sync + 'static) -> Self {
        self.now = Some(Arc::new(now));
        self
    }

    /// Called with the error of each failed refresh that does not reach a caller: a background refresh, and a refetch
    /// of a stale copy that [`Config::cached`](crate::resources::Config::cached) answered with the old copy instead.
    /// After a failure, `cached` serves the old copy for a minute before it fetches again
    pub fn on_refresh_error(
        mut self,
        on_refresh_error: impl Fn(&Error) + Send + Sync + 'static,
    ) -> Self {
        self.on_refresh_error = Some(Arc::new(on_refresh_error));
        self
    }
}

impl ConfigCacheOptions {
    /// Refuses a zero refresh interval, which would refetch on every call and refresh in the background without pause
    pub(crate) fn validate(&self) -> Result<()> {
        if self.refresh_interval.is_zero() {
            return Err(Error::Config(
                "the config cache's refresh interval must be longer than zero".into(),
            ));
        }

        Ok(())
    }
}

impl Default for ConfigCacheOptions {
    fn default() -> Self {
        Self {
            refresh_interval: DEFAULT_REFRESH_INTERVAL,
            locale: None,
            now: None,
            on_refresh_error: None,
        }
    }
}

impl fmt::Debug for ConfigCacheOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ConfigCacheOptions")
            .field("refresh_interval", &self.refresh_interval)
            .field("locale", &self.locale)
            .field("now", &self.now.as_ref().map(|_| "custom"))
            .field("on_refresh_error", &self.on_refresh_error.is_some())
            .finish()
    }
}

impl BackgroundRefresh {
    /// Stops refreshing. A fetch in progress is abandoned
    pub fn stop(self) {
        self.task.abort();
    }
}

impl Drop for BackgroundRefresh {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl ConfigCache {
    pub(crate) fn new(options: ConfigCacheOptions) -> Self {
        Self {
            options,
            state: Mutex::new(State::default()),
            attempts: AtomicU64::new(0),
        }
    }

    /// The cached copy, fetched first when there is none or it is older than the refresh interval. A caller that
    /// waited on another's fetch takes its result rather than fetching again. A failed refetch of a stale copy goes to
    /// `on_refresh_error` and the stale copy is returned, without another fetch until [`RETRY_AFTER_FAILURE`] passes
    pub(crate) async fn cached(&self, client: &StatsCC) -> Result<SiegeConfig> {
        let seen = self.attempts.load(Ordering::Acquire);
        let mut state = self.state.lock().await;

        if let Some(config) = &state.config {
            let joined = self.attempts.load(Ordering::Acquire) != seen;

            if joined || !self.is_stale(config) || self.failed_recently(&state) {
                return Ok(config.clone());
            }
        }

        match self.fetch(client, &mut state).await {
            Ok(config) => Ok(config),
            Err(error) => match &state.config {
                Some(stale) => {
                    self.report(&error);
                    Ok(stale.clone())
                }
                None => Err(error),
            },
        }
    }

    /// A fresh copy. A caller that waited on another's successful fetch takes its result. An error is never shared,
    /// so a caller that waited on a failed fetch fetches again and fails with its own error
    pub(crate) async fn refresh(&self, client: &StatsCC) -> Result<SiegeConfig> {
        let seen = self.attempts.load(Ordering::Acquire);
        let mut state = self.state.lock().await;

        if self.attempts.load(Ordering::Acquire) != seen
            && state.failed_at.is_none()
            && let Some(config) = &state.config
        {
            return Ok(config.clone());
        }

        self.fetch(client, &mut state).await
    }

    pub(crate) fn start_background_refresh(client: &StatsCC) -> Result<BackgroundRefresh> {
        let runtime = tokio::runtime::Handle::try_current()
            .map_err(|_| Error::Config("background refresh needs a Tokio runtime".into()))?;

        let task = runtime.spawn(refresh_in_background(client.clone()));
        Ok(BackgroundRefresh { task })
    }

    async fn fetch(&self, client: &StatsCC, state: &mut State) -> Result<SiegeConfig> {
        let params = ConfigParams {
            locale: self.options.locale.clone(),
        };

        let result = client.config().get().params(params).await;
        self.attempts.fetch_add(1, Ordering::Release);
        state.failed_at = result.is_err().then(|| self.now());

        let config = SiegeConfig::new(result?, self.now());
        state.config = Some(config.clone());
        Ok(config)
    }

    /// Whether the copy is older than the refresh interval. A clock that moved back leaves it fresh
    fn is_stale(&self, config: &SiegeConfig) -> bool {
        self.now()
            .duration_since(config.fetched_at())
            .is_ok_and(|age| age > self.options.refresh_interval)
    }

    /// Whether the latest fetch failed less than [`RETRY_AFTER_FAILURE`] ago. A clock that moved back counts as recent
    fn failed_recently(&self, state: &State) -> bool {
        state.failed_at.is_some_and(|failed_at| {
            !self
                .now()
                .duration_since(failed_at)
                .is_ok_and(|since| since >= RETRY_AFTER_FAILURE)
        })
    }

    fn now(&self) -> SystemTime {
        self.options
            .now
            .as_ref()
            .map(|now| now())
            .unwrap_or_else(SystemTime::now)
    }

    fn report(&self, error: &Error) {
        if let Some(on_refresh_error) = &self.options.on_refresh_error {
            on_refresh_error(error);
        }
    }
}

/// Fetches at once when there is no copy yet, then every refresh interval, sending each failure to `on_refresh_error`
async fn refresh_in_background(client: StatsCC) {
    let Some(cache) = client.inner.config_cache.as_ref() else {
        return;
    };

    if cache.state.lock().await.config.is_none()
        && let Err(error) = cache.refresh(&client).await
    {
        cache.report(&error);
    }

    loop {
        tokio::time::sleep(cache.options.refresh_interval).await;

        if let Err(error) = cache.refresh(&client).await {
            cache.report(&error);
        }
    }
}
