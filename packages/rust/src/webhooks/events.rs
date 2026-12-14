//! The OpenAPI document describes the API's routes, not the requests stats.cc sends to a webhook endpoint, so these
//! bodies are written by hand to the shape the stats.cc webhooks service sends

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;

use crate::types::{
    DatacenterSlug, EndGameReasonSlug, MapSlug, ModeSlug, PlatformSlug, PlaylistSlug,
    ProfileMatchOutcomeSlug, RankSlug, SeasonSlug,
};

/// A webhook event's id: `evt_` and a 26-character ULID, such as `evt_01jcq7w8zk5m3n4p6r8t0v2x4z`. Every retry of an
/// event repeats it, in the body's `id` and the `webhook-id` header alike
pub type WebhookEventId = String;

/// A webhook event: `match.ended` or `profile.updated`, told apart by [`data`](Self::data)
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct WebhookEvent {
    /// The same value as the `webhook-id` header, so a retry repeats it
    pub id: WebhookEventId,
    /// When the event happened, RFC 3339
    pub created_at: String,
    /// The event's type and body
    pub data: WebhookEventData,
}

impl WebhookEvent {
    /// The event type, such as `match.ended`
    pub fn event_type(&self) -> &str {
        match &self.data {
            WebhookEventData::MatchEnded(_) => "match.ended",
            WebhookEventData::ProfileUpdated(_) => "profile.updated",
            WebhookEventData::Unknown { event_type, .. } => event_type,
        }
    }
}

/// The body of an event, by its type. A type this version does not know yet is [`Unknown`](Self::Unknown), so a `match`
/// on the known ones stays exhaustive
#[derive(Clone, Debug, PartialEq)]
pub enum WebhookEventData {
    /// `match.ended`: a match with at least one subscribed profile in it was processed
    MatchEnded(MatchEndedData),
    /// `profile.updated`: a subscribed profile's stats were updated
    ProfileUpdated(ProfileUpdatedData),
    /// An event type this version of the SDK does not know, kept as JSON
    Unknown {
        /// The event's `type`
        event_type: String,
        /// The event's `data`
        data: Value,
    },
}

/// A compact summary of the match. Fetch the rest with [`Matches::get`](crate::resources::Matches::get)
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct MatchEndedData {
    /// The match id
    pub match_id: String,
    /// The season the match was played in
    pub season: SeasonSlug,
    /// The lobby's mode. A ranked lobby mixes queues, so each profile's `mode` says which one its
    /// game counted toward
    pub mode: ModeSlug,
    /// The map played
    pub map: MapSlug,
    /// The datacenter the match was played on
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub datacenter: Option<DatacenterSlug>,
    /// How the match ended
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_reason: Option<EndGameReasonSlug>,
    /// RFC 3339
    pub started_at: String,
    /// RFC 3339
    pub ended_at: String,
    /// Each team's final score, indexed by a profile's `team`
    pub scores: Vec<u32>,
    /// The subscribed profiles that played
    pub profiles: Vec<MatchEndedProfile>,
}

/// A subscribed profile's part in an ended match
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct MatchEndedProfile {
    /// The profile id
    pub profile_id: String,
    /// An index into `scores`
    pub team: u32,
    /// How the match ended for the profile
    pub result: ProfileMatchOutcomeSlug,
    /// Kills in the match
    pub kills: u32,
    /// Deaths in the match
    pub deaths: u32,
    /// Rank points gained or lost, present when the mode is ranked
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rank_points_change: Option<i32>,
    /// The mode the profile's game counted toward: `ranked-solo-bomb` for a Ranked Solo/Duo game in
    /// a `ranked-bomb` lobby
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<ModeSlug>,
    /// The playlist of the profile's `mode`
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub playlist: Option<PlaylistSlug>,
    /// The profile's rank once the match counted, present when `rank_points_change` is
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rank: Option<RankSlug>,
    /// The profile's rank points once the match counted, present when `rank_points_change` is
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rank_points: Option<i32>,
}

/// A profile's identity and current ranks after an update
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ProfileUpdatedData {
    /// The profile id
    pub profile_id: String,
    /// Current username on the platform
    pub username: String,
    /// The platform the profile plays on
    pub platform: PlatformSlug,
    /// Clearance level, `None` while the game has reported none
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u32>,
    /// The current rank per ranked playlist
    pub ranks: Vec<ProfileUpdatedRank>,
    /// RFC 3339
    pub updated_at: String,
}

/// A profile's current rank in one ranked playlist
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ProfileUpdatedRank {
    /// The ranked playlist
    pub playlist: PlaylistSlug,
    /// The profile's rank in it
    pub rank: RankSlug,
    /// Rank points in the playlist
    pub rank_points: u32,
}

/// The envelope every event shares, with its body still JSON
#[derive(Serialize, Deserialize)]
struct RawEvent {
    id: String,
    #[serde(rename = "type")]
    event_type: String,
    created_at: String,
    data: Value,
}

impl<'de> Deserialize<'de> for WebhookEvent {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        use serde::de::Error;

        let raw = RawEvent::deserialize(deserializer)?;
        let data = match raw.event_type.as_str() {
            "match.ended" => WebhookEventData::MatchEnded(
                serde_json::from_value(raw.data).map_err(D::Error::custom)?,
            ),
            "profile.updated" => WebhookEventData::ProfileUpdated(
                serde_json::from_value(raw.data).map_err(D::Error::custom)?,
            ),
            _ => WebhookEventData::Unknown {
                event_type: raw.event_type,
                data: raw.data,
            },
        };

        Ok(Self {
            id: raw.id,
            created_at: raw.created_at,
            data,
        })
    }
}

impl Serialize for WebhookEvent {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::Error;

        let data = match &self.data {
            WebhookEventData::MatchEnded(data) => {
                serde_json::to_value(data).map_err(S::Error::custom)?
            }
            WebhookEventData::ProfileUpdated(data) => {
                serde_json::to_value(data).map_err(S::Error::custom)?
            }
            WebhookEventData::Unknown { data, .. } => data.clone(),
        };

        RawEvent {
            id: self.id.clone(),
            event_type: self.event_type().to_owned(),
            created_at: self.created_at.clone(),
            data,
        }
        .serialize(serializer)
    }
}
