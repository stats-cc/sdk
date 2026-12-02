use crate::StatsCC;
use crate::config::{BackgroundRefresh, ConfigCache, SiegeConfig};
use crate::error::{Error, Result};
use crate::request::{ConfigParams, Request, Spec};
use crate::types::{ConfigEntity, ConfigObjectsEntity};

/// Game concepts every other response refers to by slug: seasons, ranks, operators, maps, modes, platforms. Takes a
/// key with any scopes and never counts against the quota
///
/// [`get`](Self::get) always fetches. With the cache turned on by
/// [`ClientBuilder::config_cache`](crate::ClientBuilder::config_cache), [`cached`](Self::cached) keeps one copy current
/// and answers from it
#[derive(Clone, Copy, Debug)]
pub struct Config<'a> {
    client: &'a StatsCC,
}

impl<'a> Config<'a> {
    pub(crate) fn new(client: &'a StatsCC) -> Self {
        Self { client }
    }

    /// `GET /v2/config`: every slug other responses use, with display strings. Never rate limited or counted, and
    /// never reads or fills the cache
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC) -> statscc::Result<()> {
    /// use statscc::ConfigParams;
    ///
    /// let config = statscc.config().get().params(ConfigParams::locale("fr")).await?;
    /// println!("the current season is {}", config.constants.slugs.current_season);
    /// # Ok(())
    /// # }
    /// ```
    pub fn get(&self) -> Request<ConfigEntity, ConfigParams> {
        Request::new(self.client, Ok(Spec::get(["v2", "config"])))
    }

    /// `GET /v2/config/objects`: every weapon and gadget, keyed by game id. Rate limited, and a key it may not take,
    /// such as a revoked application's, returns [`Error::PermissionDenied`]
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC) -> statscc::Result<()> {
    /// let objects = statscc.config().objects().await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn objects(&self) -> Request<ConfigObjectsEntity, ConfigParams> {
        Request::new(self.client, Ok(Spec::get(["v2", "config", "objects"])))
    }

    /// The cached `GET /v2/config`. The first call fetches, later calls answer from the copy without a request, and a
    /// call that finds the copy older than the refresh interval fetches it again first. While a fetch runs, every
    /// other caller waits for it
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC) -> statscc::Result<()> {
    /// use statscc::types::RankSlug;
    ///
    /// let config = statscc.config().cached().await?;
    /// let rank = config.rank(&RankSlug::from("v7-gold-ii"));
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// [`Error::Config`] when the cache is off. With no copy yet, the error of the fetch. When the refetch of a stale
    /// copy fails, the old copy is returned and the error goes to
    /// [`ConfigCacheOptions::on_refresh_error`](crate::ConfigCacheOptions::on_refresh_error)
    pub async fn cached(&self) -> Result<SiegeConfig> {
        self.cache()?.cached(self.client).await
    }

    /// Fetches `GET /v2/config` into the cache now, whatever the copy's age, and returns it. Joins a fetch already
    /// running
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC) -> statscc::Result<()> {
    /// let config = statscc.config().refresh().await?;
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// [`Error::Config`] when the cache is off, and the fetch's error when it fails
    pub async fn refresh(&self) -> Result<SiegeConfig> {
        self.cache()?.refresh(self.client).await
    }

    /// Keeps the cache current in a task on the current Tokio runtime: it fetches at once when there is no copy yet,
    /// then every refresh interval, and sends each failure to
    /// [`ConfigCacheOptions::on_refresh_error`](crate::ConfigCacheOptions::on_refresh_error). It runs until the
    /// returned handle is stopped or dropped
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC) -> statscc::Result<()> {
    /// let refresh = statscc.config().start_background_refresh()?;
    /// // every cached() call now answers from a copy the task keeps current
    /// refresh.stop();
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// # Errors
    ///
    /// [`Error::Config`] when the cache is off or no Tokio runtime is running
    pub fn start_background_refresh(&self) -> Result<BackgroundRefresh> {
        self.cache()?;
        ConfigCache::start_background_refresh(self.client)
    }

    fn cache(&self) -> Result<&'a ConfigCache> {
        self.client.inner.config_cache.as_ref().ok_or_else(|| {
            Error::Config(
                "the config cache is off, turn it on with ClientBuilder::config_cache".into(),
            )
        })
    }
}
