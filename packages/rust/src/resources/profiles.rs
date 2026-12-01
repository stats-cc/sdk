use http::Method;

use crate::StatsCC;
use crate::pagination::PageRequest;
use crate::request::{Request, Spec};
use crate::types::{
    BatchProfilesBody, DatacenterRecordEntity, EncounteredProfileEntity, FullProfileEntity,
    GetProfileByUsernameQuery, GetProfileByVanityQuery, GetProfileDatacentersQuery,
    GetProfileEncountersQuery, GetProfileMapsQuery, GetProfileMatchesQuery,
    GetProfileOperatorsQuery, GetProfileQuery, GetProfileSummaryQuery, ProfileMapStatsEntity,
    ProfileMatchEntity, ProfileOperatorStatsEntity, ProfileSummaryEntity,
    RankedSeasonSessionEntity, SearchProfileEntity, SearchProfilesQuery,
};

/// Profiles: lookups, search, and each profile's stats and history. Needs the `profiles` scope
#[derive(Clone, Copy, Debug)]
pub struct Profiles<'a> {
    client: &'a StatsCC,
}

impl<'a> Profiles<'a> {
    pub(crate) fn new(client: &'a StatsCC) -> Self {
        Self { client }
    }

    fn get_path<T, P>(&self, profile_id: &str, rest: &[&str]) -> Request<T, P> {
        let mut path = vec!["v2", "profiles", profile_id];
        path.extend_from_slice(rest);
        Request::new(self.client, Ok(Spec::get(path)))
    }

    /// `GET /v2/profiles/{profile_id}`: the full profile
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC) -> statscc::Result<()> {
    /// let profile = statscc.profiles().get("f67508fb-fd32-414e-8c8c-e1dff7b2eb92").await?;
    /// println!("{} is level {}", profile.username, profile.level);
    /// # Ok(())
    /// # }
    /// ```
    pub fn get(&self, profile_id: &str) -> Request<FullProfileEntity, GetProfileQuery> {
        self.get_path(profile_id, &[])
    }

    /// `GET /v2/profiles/{platform_slug}/{username}`: the full profile by its current username on a platform, a slug
    /// from `platforms` in `GET /v2/config`: `pc`, `xbox` or `playstation`
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC) -> statscc::Result<()> {
    /// let profile = statscc.profiles().get_by_username("pc", "Nordwind").await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn get_by_username(
        &self,
        platform: &str,
        username: &str,
    ) -> Request<FullProfileEntity, GetProfileByUsernameQuery> {
        Request::new(
            self.client,
            Ok(Spec::get(["v2", "profiles", platform, username])),
        )
    }

    /// `GET /v2/profiles/vanity/{name}`: the full profile by the vanity name its owner set
    pub fn get_by_vanity(&self, name: &str) -> Request<FullProfileEntity, GetProfileByVanityQuery> {
        Request::new(
            self.client,
            Ok(Spec::get(["v2", "profiles", "vanity", name])),
        )
    }

    /// `GET /v2/profiles/search`: profiles whose username or a past alias matches
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC) -> statscc::Result<()> {
    /// use statscc::types::SearchProfilesQuery;
    ///
    /// let query = SearchProfilesQuery {
    ///     username: "nordwind".into(),
    ///     platform: "pc".into(),
    ///     include_aliases: None,
    ///     force: None,
    ///     limit: Some(5),
    /// };
    /// let results = statscc.profiles().search(query).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn search(&self, params: SearchProfilesQuery) -> Request<Vec<SearchProfileEntity>> {
        Request::new(
            self.client,
            Spec::get(["v2", "profiles", "search"]).query(&params),
        )
    }

    /// `POST /v2/profiles/batch`: full profiles for up to 10 ids. Counts once against the quota, whatever the number of ids
    pub fn batch(&self, body: BatchProfilesBody) -> Request<Vec<FullProfileEntity>> {
        Request::new(
            self.client,
            Spec::new(Method::POST, ["v2", "profiles", "batch"]).json(&body),
        )
    }

    /// `GET /v2/profiles/{profile_id}/summary`: totals over a time window
    pub fn get_summary(
        &self,
        profile_id: &str,
    ) -> Request<ProfileSummaryEntity, GetProfileSummaryQuery> {
        self.get_path(profile_id, &["summary"])
    }

    /// `GET /v2/profiles/{profile_id}/matches`: match history, most recent first. Needs the `matches` scope too
    ///
    /// Awaiting gives one page. [`items`](PageRequest::items) walks back through history, passing the last match's
    /// id as `before`, until a page comes back short
    ///
    /// ```no_run
    /// use futures::TryStreamExt;
    /// use statscc::types::GetProfileMatchesQuery;
    ///
    /// # async fn run(statscc: statscc::StatsCC, id: &str) -> statscc::Result<()> {
    /// let query = GetProfileMatchesQuery { playlist: Some("ranked".into()), ..Default::default() };
    /// let mut matches = statscc.profiles().list_matches(id).params(query).items();
    /// while let Some(found) = matches.try_next().await? {
    ///     println!("{} {}", found.map, found.player_summary.kills);
    /// }
    /// # Ok(())
    /// # }
    /// ```
    pub fn list_matches(
        &self,
        profile_id: &str,
    ) -> PageRequest<Vec<ProfileMatchEntity>, GetProfileMatchesQuery> {
        PageRequest::new(self.get_path(profile_id, &["matches"]))
    }

    /// `GET /v2/profiles/{profile_id}/encounters`: profiles seen as teammates or opponents. Needs `matches` too
    pub fn list_encounters(
        &self,
        profile_id: &str,
    ) -> Request<Vec<EncounteredProfileEntity>, GetProfileEncountersQuery> {
        self.get_path(profile_id, &["encounters"])
    }

    /// `GET /v2/profiles/{profile_id}/maps`: the record on each map
    pub fn list_maps(
        &self,
        profile_id: &str,
    ) -> Request<Vec<ProfileMapStatsEntity>, GetProfileMapsQuery> {
        self.get_path(profile_id, &["maps"])
    }

    /// `GET /v2/profiles/{profile_id}/operators`: the record on each operator
    pub fn list_operators(
        &self,
        profile_id: &str,
    ) -> Request<Vec<ProfileOperatorStatsEntity>, GetProfileOperatorsQuery> {
        self.get_path(profile_id, &["operators"])
    }

    /// `GET /v2/profiles/{profile_id}/datacenters`: matches played per datacenter in a season
    pub fn list_datacenters(
        &self,
        profile_id: &str,
    ) -> Request<Vec<DatacenterRecordEntity>, GetProfileDatacentersQuery> {
        self.get_path(profile_id, &["datacenters"])
    }

    /// `GET /v2/profiles/{profile_id}/sessions`: this season's ranked play grouped into sessions
    pub fn list_sessions(&self, profile_id: &str) -> Request<Vec<RankedSeasonSessionEntity>> {
        self.get_path(profile_id, &["sessions"])
    }

    /// `POST /v2/profiles/{profile_id}/update`: queues a fresh fetch from Ubisoft and a recompute. Resolves once
    /// queued, not once done. Needs the `profiles:update` scope, and returns [`Error::Conflict`](crate::Error::Conflict)
    /// inside the profile's cooldown
    pub fn request_update(&self, profile_id: &str) -> Request<()> {
        Request::new(
            self.client,
            Ok(Spec::new(
                Method::POST,
                ["v2", "profiles", profile_id, "update"],
            )),
        )
    }
}
