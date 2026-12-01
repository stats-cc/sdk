use http::Method;

use crate::StatsCC;
use crate::request::{Request, Spec};
use crate::types::{BatchMatchesBody, MatchDetailsEntity, MinimalMatchEntity};

/// Matches. Needs a key with the `matches` scope
#[derive(Clone, Copy, Debug)]
pub struct Matches<'a> {
    client: &'a StatsCC,
}

impl<'a> Matches<'a> {
    pub(crate) fn new(client: &'a StatsCC) -> Self {
        Self { client }
    }

    /// `GET /v2/matches/{match_id}`: one match with its rounds and every participating profile
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC) -> statscc::Result<()> {
    /// let found = statscc.matches().get("7d1faf77-1b21-4ad3-b6df-3368e087a9f4").await?;
    /// println!("{} on {}: {:?}", found.mode, found.map, found.scores);
    /// # Ok(())
    /// # }
    /// ```
    pub fn get(&self, match_id: &str) -> Request<MatchDetailsEntity> {
        Request::new(self.client, Ok(Spec::get(["v2", "matches", match_id])))
    }

    /// `POST /v2/matches/batch`: a minimal view of up to 10 matches. Counts once against the quota, whatever the
    /// number of ids
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC) -> statscc::Result<()> {
    /// use statscc::types::BatchMatchesBody;
    ///
    /// let body = BatchMatchesBody { match_ids: vec!["7d1faf77-1b21-4ad3-b6df-3368e087a9f4".into()] };
    /// let found = statscc.matches().batch(body).await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn batch(&self, body: BatchMatchesBody) -> Request<Vec<MinimalMatchEntity>> {
        Request::new(
            self.client,
            Spec::new(Method::POST, ["v2", "matches", "batch"]).json(&body),
        )
    }

    /// `GET /v2/matches/recent`: the most recent ranked and quick match games. Refused to an application restricted
    /// to certain profiles
    ///
    /// ```no_run
    /// # async fn run(statscc: statscc::StatsCC) -> statscc::Result<()> {
    /// let recent = statscc.matches().list_recent().await?;
    /// # Ok(())
    /// # }
    /// ```
    pub fn list_recent(&self) -> Request<Vec<MatchDetailsEntity>> {
        Request::new(self.client, Ok(Spec::get(["v2", "matches", "recent"])))
    }
}
