use std::fmt;
use std::sync::Arc;
use std::time::SystemTime;

use crate::types::ConfigEntity;

/// One `GET /v2/config` response with a lookup per collection, each taking that collection's slug type, such as
/// [`rank`](Self::rank) taking a [`RankSlug`](crate::types::RankSlug). Cheap to clone
///
/// [`Config::cached`](crate::resources::Config::cached) gives one from the client's cache, and `SiegeConfig::from`
/// wraps a [`ConfigEntity`] fetched any other way
///
/// ```no_run
/// # async fn run(statscc: statscc::StatsCC, id: &str) -> statscc::Result<()> {
/// let config = statscc.config().cached().await?;
/// let profile = statscc.profiles().get(id).await?;
/// let season = &config.data().constants.slugs.current_season;
///
/// if let Some(record) = profile.ranked_season_records.get(season)
///     && let Some(rank) = config.rank(&record.rank)
/// {
///     println!("{} is {}", profile.username, rank.display);
/// }
/// # Ok(())
/// # }
/// ```
///
/// A slug of another collection does not compile, so a platform cannot be looked up as a map:
///
/// ```compile_fail
/// # fn run(config: statscc::SiegeConfig, profile: statscc::types::FullProfileEntity) {
/// config.map(&profile.platform);
/// # }
/// ```
///
/// Nor does a bare string. Wrap it in the slug type, as in `config.rank(&RankSlug::from("v7-gold-ii"))`:
///
/// ```compile_fail
/// # fn run(config: statscc::SiegeConfig) {
/// config.rank("v7-gold-ii");
/// # }
/// ```
#[derive(Clone)]
pub struct SiegeConfig {
    inner: Arc<Fetched>,
}

struct Fetched {
    data: ConfigEntity,
    fetched_at: SystemTime,
}

impl SiegeConfig {
    pub(crate) fn new(data: ConfigEntity, fetched_at: SystemTime) -> Self {
        Self {
            inner: Arc::new(Fetched { data, fetched_at }),
        }
    }

    /// The config as the API sent it
    #[must_use]
    pub fn data(&self) -> &ConfigEntity {
        &self.inner.data
    }

    /// When it was fetched, by the cache's clock, or when it was wrapped for one made with `SiegeConfig::from`
    #[must_use]
    pub fn fetched_at(&self) -> SystemTime {
        self.inner.fetched_at
    }
}

impl From<ConfigEntity> for SiegeConfig {
    fn from(data: ConfigEntity) -> Self {
        Self::new(data, SystemTime::now())
    }
}

/// Leaves out the collections, which run to thousands of lines
impl fmt::Debug for SiegeConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SiegeConfig")
            .field(
                "current_season",
                &self.data().constants.slugs.current_season,
            )
            .field("fetched_at", &self.fetched_at())
            .finish_non_exhaustive()
    }
}
