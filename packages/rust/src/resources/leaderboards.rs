use serde::Serialize;

use crate::StatsCC;
use crate::pagination::PageRequest;
use crate::request::{Request, Spec};
use crate::types::{
    GetLevelLeaderboardQuery, GetModeLeaderboardQuery, GetPlaylistLeaderboardQuery,
    GetRankedLeaderboardQuery, GetStandardLeaderboardQuery, LeaderboardEntity, ModeSlug,
    PlaylistSlug,
};

/// Leaderboards. Need a key with the `leaderboards` scope
///
/// Each method answers one page. Stream [`items`](PageRequest::items) to walk every entry across pages
#[derive(Clone, Copy, Debug)]
pub struct Leaderboards<'a> {
    client: &'a StatsCC,
}

impl<'a> Leaderboards<'a> {
    pub(crate) fn new(client: &'a StatsCC) -> Self {
        Self { client }
    }

    /// `GET /v2/leaderboards/ranked`: the ranked board for a stat, platform and season
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC) -> statscc::Result<()> {
    /// use statscc::types::GetRankedLeaderboardQuery;
    ///
    /// let query = GetRankedLeaderboardQuery {
    ///     stat: "rp".into(),
    ///     platform: "pc".into(),
    ///     season: None,
    ///     page: None,
    ///     per_page: None,
    /// };
    /// let top = statscc.leaderboards().get_ranked(query).to_vec(100).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn get_ranked(&self, params: GetRankedLeaderboardQuery) -> PageRequest<LeaderboardEntity> {
        self.page(["v2", "leaderboards", "ranked"], &params)
    }

    /// `GET /v2/leaderboards/standard`: the standard board for a stat, platform and season
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC) -> statscc::Result<()> {
    /// use statscc::types::GetStandardLeaderboardQuery;
    ///
    /// let query = GetStandardLeaderboardQuery {
    ///     stat: "kd".into(),
    ///     platform: "console".into(),
    ///     season: None,
    ///     page: None,
    ///     per_page: None,
    /// };
    /// let page = statscc.leaderboards().get_standard(query).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn get_standard(
        &self,
        params: GetStandardLeaderboardQuery,
    ) -> PageRequest<LeaderboardEntity> {
        self.page(["v2", "leaderboards", "standard"], &params)
    }

    /// `GET /v2/leaderboards/level`: profiles by level on a platform, across every season
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC) -> statscc::Result<()> {
    /// use statscc::types::GetLevelLeaderboardQuery;
    ///
    /// let query = GetLevelLeaderboardQuery { platform: "pc".into(), page: None, per_page: None };
    /// let page = statscc.leaderboards().get_level(query).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn get_level(&self, params: GetLevelLeaderboardQuery) -> PageRequest<LeaderboardEntity> {
        self.page(["v2", "leaderboards", "level"], &params)
    }

    /// `GET /v2/leaderboards/modes/{mode}`: a mode's board for a stat, platform and season
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC) -> statscc::Result<()> {
    /// use statscc::types::GetModeLeaderboardQuery;
    ///
    /// let query = GetModeLeaderboardQuery {
    ///     stat: "kills".into(),
    ///     platform: "pc".into(),
    ///     season: None,
    ///     page: None,
    ///     per_page: None,
    /// };
    /// let page = statscc.leaderboards().get_mode("ranked-bomb", query).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn get_mode(
        &self,
        mode: impl Into<ModeSlug>,
        params: GetModeLeaderboardQuery,
    ) -> PageRequest<LeaderboardEntity> {
        self.page(
            ["v2", "leaderboards", "modes", mode.into().as_ref()],
            &params,
        )
    }

    /// `GET /v2/leaderboards/playlists/{playlist}`: a playlist's board for a stat, platform, region and season
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC) -> statscc::Result<()> {
    /// use statscc::types::GetPlaylistLeaderboardQuery;
    ///
    /// let query = GetPlaylistLeaderboardQuery {
    ///     stat: "rp".into(),
    ///     platform: "pc".into(),
    ///     region: Some("emea".into()),
    ///     season: None,
    ///     page: None,
    ///     per_page: None,
    /// };
    /// let page = statscc.leaderboards().get_playlist("ranked", query).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn get_playlist(
        &self,
        playlist: impl Into<PlaylistSlug>,
        params: GetPlaylistLeaderboardQuery,
    ) -> PageRequest<LeaderboardEntity> {
        self.page(
            ["v2", "leaderboards", "playlists", playlist.into().as_ref()],
            &params,
        )
    }

    fn page<'p>(
        &self,
        path: impl IntoIterator<Item = &'p str>,
        params: &impl Serialize,
    ) -> PageRequest<LeaderboardEntity> {
        PageRequest::new(Request::new(self.client, Spec::get(path).query(params)))
    }
}
