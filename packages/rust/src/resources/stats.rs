use crate::StatsCC;
use crate::request::{Request, Spec};
use crate::types::StatsEntity;

/// Site-wide stats. Need a key with the `matches` scope
#[derive(Clone, Copy, Debug)]
pub struct Stats<'a> {
    client: &'a StatsCC,
}

impl<'a> Stats<'a> {
    pub(crate) fn new(client: &'a StatsCC) -> Self {
        Self { client }
    }

    /// `GET /v2/stats`: how many players stats.cc tracks and how many are playing now, refreshed about every minute
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC) -> statscc::Result<()> {
    /// let stats = statscc.stats().get().await?;
    /// println!("{} playing now", stats.players_online);
    /// # Ok(())
    /// # }
    /// ```
    pub fn get(&self) -> Request<StatsEntity> {
        Request::new(self.client, Ok(Spec::get(["v2", "stats"])))
    }
}
