use crate::StatsCC;
use crate::request::{Request, Spec};
use crate::types::{GetRankDistributionQuery, RankDistributionEntity, WrappedCommunity};

/// Rank distributions and the Community Wrapped. Need a key with the `leaderboards` scope
#[derive(Clone, Copy, Debug)]
pub struct Distributions<'a> {
    client: &'a StatsCC,
}

impl<'a> Distributions<'a> {
    pub(crate) fn new(client: &'a StatsCC) -> Self {
        Self { client }
    }

    /// `GET /v2/distributions/ranks`: how many ranked players hold each rank in a season
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC) -> statscc::Result<()> {
    /// use statscc::types::GetRankDistributionQuery;
    ///
    /// let query = GetRankDistributionQuery { platform: Some("pc".into()), ..Default::default() };
    /// let distribution = statscc.distributions().get_ranks().params(query).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn get_ranks(&self) -> Request<RankDistributionEntity, GetRankDistributionQuery> {
        Request::new(self.client, Ok(Spec::get(["v2", "distributions", "ranks"])))
    }

    /// `GET /v2/distributions/wrapped`: the whole Siege community's stats.cc Wrapped, its year in review
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC) -> statscc::Result<()> {
    /// let wrapped = statscc.distributions().get_wrapped().await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn get_wrapped(&self) -> Request<WrappedCommunity> {
        Request::new(
            self.client,
            Ok(Spec::get(["v2", "distributions", "wrapped"])),
        )
    }
}
