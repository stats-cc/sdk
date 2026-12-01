use crate::StatsCC;
use crate::request::{Request, Spec};
use crate::types::{BanTimelineEntity, GetBanTimelineQuery};

/// Bans. Needs a key with the `bans` scope
#[derive(Clone, Copy, Debug)]
pub struct Bans<'a> {
    client: &'a StatsCC,
}

impl<'a> Bans<'a> {
    pub(crate) fn new(client: &'a StatsCC) -> Self {
        Self { client }
    }

    /// `GET /v2/bans/timeline`: ban counts per reason per UTC bucket
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC) -> statscc::Result<()> {
    /// use statscc::types::{BanTimelineInterval, GetBanTimelineQuery};
    ///
    /// let query = GetBanTimelineQuery { interval: BanTimelineInterval::Day };
    /// let timeline = statscc.bans().get_timeline(query).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn get_timeline(&self, params: GetBanTimelineQuery) -> Request<BanTimelineEntity> {
        Request::new(
            self.client,
            Spec::get(["v2", "bans", "timeline"]).query(&params),
        )
    }
}
