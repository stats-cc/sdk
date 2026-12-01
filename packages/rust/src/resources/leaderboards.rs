use crate::StatsCC;
use crate::pagination::PageRequest;
use crate::request::{Request, Spec};
use crate::types::{
    GetLevelLeaderboardQuery, GetModeLeaderboardQuery, GetPlaylistLeaderboardQuery,
    GetRankedLeaderboardQuery, GetStandardLeaderboardQuery, LeaderboardEntity,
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
    pub fn get_ranked(&self, params: GetRankedLeaderboardQuery) -> PageRequest<LeaderboardEntity> {
        self.page(
            ["v2", "leaderboards", "ranked"].map(String::from).to_vec(),
            &params,
        )
    }

    /// `GET /v2/leaderboards/standard`: the standard board for a stat, platform and season
    pub fn get_standard(
        &self,
        params: GetStandardLeaderboardQuery,
    ) -> PageRequest<LeaderboardEntity> {
        self.page(
            ["v2", "leaderboards", "standard"]
                .map(String::from)
                .to_vec(),
            &params,
        )
    }

    /// `GET /v2/leaderboards/level`: profiles by level on a platform, across every season
    pub fn get_level(&self, params: GetLevelLeaderboardQuery) -> PageRequest<LeaderboardEntity> {
        self.page(
            ["v2", "leaderboards", "level"].map(String::from).to_vec(),
            &params,
        )
    }

    /// `GET /v2/leaderboards/modes/{mode}`: a mode's board for a stat, platform and season
    pub fn get_mode(
        &self,
        mode: &str,
        params: GetModeLeaderboardQuery,
    ) -> PageRequest<LeaderboardEntity> {
        self.page(
            vec![
                "v2".into(),
                "leaderboards".into(),
                "modes".into(),
                mode.into(),
            ],
            &params,
        )
    }

    /// `GET /v2/leaderboards/playlists/{playlist}`: a playlist's board for a stat, platform, region and season
    pub fn get_playlist(
        &self,
        playlist: &str,
        params: GetPlaylistLeaderboardQuery,
    ) -> PageRequest<LeaderboardEntity> {
        self.page(
            vec![
                "v2".into(),
                "leaderboards".into(),
                "playlists".into(),
                playlist.into(),
            ],
            &params,
        )
    }

    fn page(
        &self,
        path: Vec<String>,
        params: &impl serde::Serialize,
    ) -> PageRequest<LeaderboardEntity> {
        PageRequest::new(Request::new(self.client, Spec::get(path).query(params)))
    }
}
