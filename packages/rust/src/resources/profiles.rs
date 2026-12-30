use http::Method;

use crate::StatsCC;
use crate::pagination::PageRequest;
use crate::request::{Request, Spec};
use crate::types::{
    BatchProfilesBody, DatacenterRecordEntity, EncounteredProfileEntity, FullProfileEntity,
    GetProfileByUsernameQuery, GetProfileByVanityQuery, GetProfileDatacentersQuery,
    GetProfileEncountersQuery, GetProfileMapsQuery, GetProfileMatchesQuery,
    GetProfileOperatorsQuery, GetProfileQuery, GetProfileSessionsQuery, GetProfileSummaryQuery,
    PlatformSlug, ProfileMapStatsEntity, ProfileMatchEntity, ProfileOperatorStatsEntity,
    ProfileSessionEntity, ProfileSummaryEntity, SearchProfileEntity, SearchProfilesQuery, Wrapped,
    WrappedPlatformsEntity,
};

/// Profiles: lookups, search, and each profile's stats and history. Needs a key with the `profiles` scope
#[derive(Clone, Copy, Debug)]
pub struct Profiles<'a> {
    client: &'a StatsCC,
}

impl<'a> Profiles<'a> {
    pub(crate) fn new(client: &'a StatsCC) -> Self {
        Self { client }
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
        self.profile_route(profile_id, &[])
    }

    /// `GET /v2/profiles/{platform_slug}/{username}`: the full profile by its current username on a platform, a key of
    /// `platforms` in `GET /v2/config` such as `pc`, `xbox` or `playstation`
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC) -> statscc::Result<()> {
    /// let profile = statscc.profiles().get_by_username("pc", "Nordwind").await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn get_by_username(
        &self,
        platform: impl Into<PlatformSlug>,
        username: &str,
    ) -> Request<FullProfileEntity, GetProfileByUsernameQuery> {
        let platform = platform.into();

        Request::new(
            self.client,
            Ok(Spec::get(["v2", "profiles", platform.as_ref(), username])),
        )
    }

    /// `GET /v2/profiles/vanity/{name}`: the full profile by the vanity name its owner set
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC) -> statscc::Result<()> {
    /// let profile = statscc.profiles().get_by_vanity("nordwind").await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn get_by_vanity(&self, name: &str) -> Request<FullProfileEntity, GetProfileByVanityQuery> {
        Request::new(
            self.client,
            Ok(Spec::get(["v2", "profiles", "vanity", name])),
        )
    }

    /// `GET /v2/profiles/search`: profiles whose username or a past alias matches. An application restricted to
    /// certain profiles finds only those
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

    /// `POST /v2/profiles/batch`: full profiles for up to 10 ids. Counts once against the quota, whatever the number
    /// of ids
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC) -> statscc::Result<()> {
    /// use statscc::types::BatchProfilesBody;
    ///
    /// let body = BatchProfilesBody { profile_ids: vec!["f67508fb-fd32-414e-8c8c-e1dff7b2eb92".into()] };
    /// let profiles = statscc.profiles().batch(body).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn batch(&self, body: BatchProfilesBody) -> Request<Vec<FullProfileEntity>> {
        Request::new(
            self.client,
            Spec::new(Method::POST, ["v2", "profiles", "batch"]).json(&body),
        )
    }

    /// `GET /v2/profiles/{profile_id}/summary`: totals over a time window
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC, id: &str) -> statscc::Result<()> {
    /// use statscc::types::GetProfileSummaryQuery;
    ///
    /// let query = GetProfileSummaryQuery { playlist: Some("ranked".into()), ..Default::default() };
    /// let summary = statscc.profiles().get_summary(id).params(query).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn get_summary(
        &self,
        profile_id: &str,
    ) -> Request<ProfileSummaryEntity, GetProfileSummaryQuery> {
        self.profile_route(profile_id, &["summary"])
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
        PageRequest::new(self.profile_route(profile_id, &["matches"]))
    }

    /// `GET /v2/profiles/{profile_id}/encounters`: profiles seen as teammates or opponents. Needs the `matches` scope
    /// too
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC, id: &str) -> statscc::Result<()> {
    /// use statscc::types::GetProfileEncountersQuery;
    ///
    /// let query = GetProfileEncountersQuery { limit: Some(10), ..Default::default() };
    /// let encounters = statscc.profiles().list_encounters(id).params(query).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn list_encounters(
        &self,
        profile_id: &str,
    ) -> Request<Vec<EncounteredProfileEntity>, GetProfileEncountersQuery> {
        self.profile_route(profile_id, &["encounters"])
    }

    /// `GET /v2/profiles/{profile_id}/maps`: the record on each map
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC, id: &str) -> statscc::Result<()> {
    /// let maps = statscc.profiles().list_maps(id).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn list_maps(
        &self,
        profile_id: &str,
    ) -> Request<Vec<ProfileMapStatsEntity>, GetProfileMapsQuery> {
        self.profile_route(profile_id, &["maps"])
    }

    /// `GET /v2/profiles/{profile_id}/operators`: the record on each operator
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC, id: &str) -> statscc::Result<()> {
    /// use statscc::types::GetProfileOperatorsQuery;
    ///
    /// let query = GetProfileOperatorsQuery { map: Some("club-house".into()), ..Default::default() };
    /// let operators = statscc.profiles().list_operators(id).params(query).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn list_operators(
        &self,
        profile_id: &str,
    ) -> Request<Vec<ProfileOperatorStatsEntity>, GetProfileOperatorsQuery> {
        self.profile_route(profile_id, &["operators"])
    }

    /// `GET /v2/profiles/{profile_id}/datacenters`: matches played per datacenter in a season
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC, id: &str) -> statscc::Result<()> {
    /// let datacenters = statscc.profiles().list_datacenters(id).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn list_datacenters(
        &self,
        profile_id: &str,
    ) -> Request<Vec<DatacenterRecordEntity>, GetProfileDatacentersQuery> {
        self.profile_route(profile_id, &["datacenters"])
    }

    /// `GET /v2/profiles/{profile_id}/sessions`: a season's ranked play grouped into sessions, Ranked Flex unless
    /// `playlist` is `ranked-solo`
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC, id: &str) -> statscc::Result<()> {
    /// use statscc::types::GetProfileSessionsQuery;
    ///
    /// let flex = statscc.profiles().list_sessions(id).await?;
    /// let query = GetProfileSessionsQuery { playlist: Some("ranked-solo".into()), ..Default::default() };
    /// let solo = statscc.profiles().list_sessions(id).params(query).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn list_sessions(
        &self,
        profile_id: &str,
    ) -> Request<Vec<ProfileSessionEntity>, GetProfileSessionsQuery> {
        self.profile_route(profile_id, &["sessions"])
    }

    /// `GET /v2/profiles/{profile_id}/wrapped`: the profile's stats.cc Wrapped, its Siege year in review. An unlisted,
    /// private or removed profile's returns [`Error::NotFound`](crate::Error::NotFound)
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC, id: &str) -> statscc::Result<()> {
    /// let wrapped = statscc.profiles().get_wrapped(id).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn get_wrapped(&self, profile_id: &str) -> Request<Wrapped> {
        self.profile_route(profile_id, &["wrapped"])
    }

    /// `GET /v2/profiles/{profile_id}/wrapped/platforms`: the Wrapped of each platform played under the profile's
    /// Ubisoft account, most matches first. An unlisted, private or removed profile's returns
    /// [`Error::NotFound`](crate::Error::NotFound)
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC, id: &str) -> statscc::Result<()> {
    /// let platforms = statscc.profiles().list_wrapped_platforms(id).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn list_wrapped_platforms(&self, profile_id: &str) -> Request<WrappedPlatformsEntity> {
        self.profile_route(profile_id, &["wrapped", "platforms"])
    }

    /// `POST /v2/profiles/{profile_id}/update`: queues a fresh fetch from Ubisoft and a recompute. Resolves once
    /// queued, not once done. Needs the `profiles:update` scope, and returns
    /// [`Error::Conflict`](crate::Error::Conflict) inside the profile's cooldown
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC, id: &str) -> statscc::Result<()> {
    /// statscc.profiles().request_update(id).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn request_update(&self, profile_id: &str) -> Request<()> {
        Request::new(
            self.client,
            Ok(Spec::new(
                Method::POST,
                ["v2", "profiles", profile_id, "update"],
            )),
        )
    }

    /// A `GET` of `/v2/profiles/{profile_id}` followed by `rest`
    fn profile_route<T, P>(&self, profile_id: &str, rest: &[&str]) -> Request<T, P> {
        let path = ["v2", "profiles", profile_id]
            .into_iter()
            .chain(rest.iter().copied());

        Request::new(self.client, Ok(Spec::get(path)))
    }
}
