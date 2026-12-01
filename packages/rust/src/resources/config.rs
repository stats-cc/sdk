use crate::StatsCC;
use crate::request::{ConfigParams, Request, Spec};
use crate::types::{ConfigEntity, ConfigObjectsEntity};

/// Game concepts every other response refers to by slug: seasons, ranks, operators, maps, modes, platforms. Takes a
/// key with any scopes and never counts against the quota
#[derive(Clone, Copy, Debug)]
pub struct Config<'a> {
    client: &'a StatsCC,
}

impl<'a> Config<'a> {
    pub(crate) fn new(client: &'a StatsCC) -> Self {
        Self { client }
    }

    /// `GET /v2/config`: every slug other responses use, with display strings. Never rate limited or counted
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
    /// such as a revoked application's, returns [`Error::PermissionDenied`](crate::Error::PermissionDenied)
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
}
