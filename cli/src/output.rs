//! Human output for each command. Every function returns plain text, so tests compare it exactly

use std::fmt::Write as _;
use std::time::{Duration, SystemTime};

use itertools::Itertools;
use statscc::types::{
    FullProfileEntity, ItemEntity, LeaderboardEntryEntity, LeaderboardValueEntity,
    MatchDetailsEntity, ProfileMatchEntity, RankSlug, SearchProfileEntity, SeasonSlug,
    WebhookEntity, WebhookProfileEntity, WebhookProfilesAddedEntity, WebhookProfilesRemovedEntity,
};
use statscc::webhooks::{WebhookEvent, WebhookEventData};
use statscc::{Quota, ResponseMeta, SiegeConfig};

/// A profile: identity, level, ban state, and its rank in the season in progress when it has played ranked in it, with
/// seasons and ranks by the names `config` gives them
pub fn profile(profile: &FullProfileEntity, config: &SiegeConfig) -> String {
    let mut out = format!("{} ({})\n", profile.username, profile.platform);
    let mut pairs = vec![
        ("id", profile.id.clone()),
        ("level", profile.level.to_string()),
    ];

    if let Some(vanity) = &profile.vanity {
        pairs.push(("vanity", vanity.clone()));
    }

    pairs.push(("headshots", format!("{:.1}%", profile.hs)));

    if let Some(position) = profile.leaderboard_position {
        pairs.push(("leaderboard", format!("#{position}")));
    }

    if let Some(max_rank_season) = &profile.max_rank_season {
        pairs.push(("peak season", season_name(config, max_rank_season)));
    }

    if profile.is_cheating_banned == Some(true) {
        pairs.push(("banned", "yes, by Ubisoft for cheating".to_owned()));
    } else if profile.is_cheating_flagged == Some(true) {
        pairs.push(("flagged", "yes, by a third-party provider".to_owned()));
    }

    if let Some(last_played_at) = &profile.last_played_at {
        pairs.push(("last played", last_played_at.clone()));
    }

    out.push_str(&fields(&pairs));

    let current_season = &config.data().constants.slugs.current_season;

    if let Some(record) = profile.ranked_season_records.get(current_season) {
        let rank = rank_name(config, &record.rank);
        let peak = rank_name(config, &record.max_rank);

        let _ = writeln!(out, "\nRanked, {}", season_name(config, &record.season));
        out.push_str(&fields(&[
            ("rank", format!("{rank} ({} RP)", record.rank_points)),
            ("peak", format!("{peak} ({} RP)", record.max_rank_points)),
        ]));
    }

    out
}

/// Search results, one row each
pub fn search_results(results: &[SearchProfileEntity]) -> String {
    if results.is_empty() {
        return "No profiles found.\n".to_owned();
    }

    let rows: Vec<Vec<String>> = results
        .iter()
        .map(|result| {
            let rank = result
                .profile
                .ranked_season_record
                .as_ref()
                .map(|record| format!("{} ({} RP)", record.rank, record.rank_points))
                .unwrap_or_default();

            vec![
                result.profile.username.clone(),
                result.profile.platform.to_string(),
                result.profile.level.to_string(),
                rank,
                result.profile.id.clone(),
            ]
        })
        .collect();

    table(&["USERNAME", "PLATFORM", "LEVEL", "RANK", "ID"], &rows)
}

/// A profile's matches, one row each
pub fn profile_matches(matches: &[ProfileMatchEntity]) -> String {
    if matches.is_empty() {
        return "No matches found.\n".to_owned();
    }

    let rows: Vec<Vec<String>> = matches
        .iter()
        .map(|found| {
            let summary = &found.player_summary;
            vec![
                found.ended_at.clone(),
                found.playlist.to_string(),
                found.map.to_string(),
                summary.outcome.to_string(),
                score(&found.scores, summary.team),
                format!("{}/{}/{}", summary.kills, summary.deaths, summary.assists),
                found.id.clone(),
            ]
        })
        .collect();

    table(
        &["ENDED", "PLAYLIST", "MAP", "RESULT", "SCORE", "K/D/A", "ID"],
        &rows,
    )
}

/// A match and every player's totals, grouped by team
pub fn match_details(found: &MatchDetailsEntity) -> String {
    let mut out = format!("{} on {}, {}\n", found.mode, found.map, found.playlist);
    out.push_str(&fields(&[
        ("id", found.id.clone()),
        ("score", score(&found.scores, 0)),
        ("started", found.started_at.clone()),
        ("ended", found.ended_at.clone()),
        ("datacenter", found.datacenter.to_string()),
        ("rounds", found.rounds.len().to_string()),
    ]));

    let mut players: Vec<_> = found.player_summaries.iter().collect();
    players.sort_by(|a, b| a.team.cmp(&b.team).then(b.kills.cmp(&a.kills)));
    let rows: Vec<Vec<String>> = players
        .iter()
        .map(|player| {
            vec![
                player.team.to_string(),
                player
                    .privacy_username
                    .clone()
                    .unwrap_or_else(|| player.username.clone()),
                player.outcome.to_string(),
                player.kills.to_string(),
                player.deaths.to_string(),
                player.assists.to_string(),
                ratio(player.kills, player.deaths),
            ]
        })
        .collect();

    out.push('\n');
    out.push_str(&table(
        &["TEAM", "PLAYER", "RESULT", "K", "D", "A", "K/D"],
        &rows,
    ));

    out
}

/// Recent matches, one row each
pub fn recent_matches(matches: &[MatchDetailsEntity]) -> String {
    if matches.is_empty() {
        return "No recent matches.\n".to_owned();
    }

    let rows: Vec<Vec<String>> = matches
        .iter()
        .map(|found| {
            vec![
                found.ended_at.clone(),
                found.playlist.to_string(),
                found.map.to_string(),
                score(&found.scores, 0),
                found.id.clone(),
            ]
        })
        .collect();

    table(&["ENDED", "PLAYLIST", "MAP", "SCORE", "ID"], &rows)
}

/// Leaderboard entries, one row each
pub fn leaderboard(entries: &[LeaderboardEntryEntity], stat: &str) -> String {
    if entries.is_empty() {
        return "No entries.\n".to_owned();
    }

    let rows: Vec<Vec<String>> = entries
        .iter()
        .map(|entry| {
            let value = match &entry.value {
                LeaderboardValueEntity::Int32(value) => value.to_string(),
                LeaderboardValueEntity::Double(value) => format!("{value:.2}"),
            };

            vec![
                format!("#{}", entry.position),
                entry.profile.username.clone(),
                entry.profile.platform.to_string(),
                value,
                entry.profile.id.clone(),
            ]
        })
        .collect();

    table(
        &[
            "POSITION",
            "USERNAME",
            "PLATFORM",
            &stat.to_uppercase(),
            "ID",
        ],
        &rows,
    )
}

/// Items, one row each
pub fn items(items: &[ItemEntity]) -> String {
    if items.is_empty() {
        return "No items found.\n".to_owned();
    }

    let rows: Vec<Vec<String>> = items
        .iter()
        .map(|item| {
            vec![
                item.name.clone(),
                item.type_.clone(),
                item.tags.join(", "),
                item.id.clone(),
            ]
        })
        .collect();

    table(&["NAME", "TYPE", "TAGS", "ID"], &rows)
}

/// One item
pub fn item(item: &ItemEntity) -> String {
    let mut out = format!("{}\n", item.name);
    out.push_str(&fields(&[
        ("id", item.id.clone()),
        ("type", item.type_.clone()),
        ("tags", item.tags.join(", ")),
        ("listed", item.first_listed_at.clone()),
        ("image", item.image_url.clone()),
    ]));

    out
}

/// Webhook endpoints, one row each
pub fn webhook_endpoints(endpoints: &[WebhookEntity]) -> String {
    if endpoints.is_empty() {
        return "No webhook endpoints. Add one in the developer dashboard.\n".to_owned();
    }

    let rows: Vec<Vec<String>> = endpoints
        .iter()
        .map(|endpoint| {
            vec![
                endpoint.id.to_string(),
                endpoint.url.clone(),
                endpoint.events.join(", "),
                endpoint.status.clone(),
                endpoint.subscriptions.to_string(),
            ]
        })
        .collect();

    table(&["ID", "URL", "EVENTS", "STATUS", "PROFILES"], &rows)
}

/// Subscribed profiles, one row each
pub fn webhook_subscriptions(subscriptions: &[WebhookProfileEntity]) -> String {
    if subscriptions.is_empty() {
        return "No profiles subscribed.\n".to_owned();
    }

    let rows: Vec<Vec<String>> = subscriptions
        .iter()
        .map(|subscription| {
            vec![
                subscription.profile_id.clone(),
                subscription.created_at.clone(),
            ]
        })
        .collect();

    table(&["PROFILE", "SUBSCRIBED"], &rows)
}

/// What `stats webhooks profiles add` did
pub fn subscribed(added: &WebhookProfilesAddedEntity) -> String {
    format!(
        "Subscribed {}, {} already subscribed.\n",
        profiles(added.added),
        added.already_subscribed
    )
}

/// What `stats webhooks profiles remove` did
pub fn unsubscribed(removed: &WebhookProfilesRemovedEntity) -> String {
    format!("Unsubscribed {}.\n", profiles(removed.removed))
}

/// A verified webhook event: its type and id, then a summary of its body
pub fn webhook_event(event: &WebhookEvent) -> String {
    let mut out = format!(
        "{}  {}  {}\n",
        event.created_at,
        event.event_type(),
        event.id
    );

    match &event.data {
        WebhookEventData::MatchEnded(data) => {
            out.push_str(&fields(&[
                ("match", data.match_id.clone()),
                (
                    "mode",
                    format!("{} on {}, {}", data.mode, data.map, data.season),
                ),
                ("score", data.scores.iter().join("-")),
            ]));

            for player in &data.profiles {
                let rank = player
                    .rank_points_change
                    .map(|change| format!(", {change:+} RP"))
                    .unwrap_or_default();

                let _ = writeln!(
                    out,
                    "  profile {} team {}: {} {}/{}{rank}",
                    player.profile_id, player.team, player.result, player.kills, player.deaths
                );
            }
        }
        WebhookEventData::ProfileUpdated(data) => {
            out.push_str(&fields(&[
                (
                    "profile",
                    format!("{} ({}, {})", data.username, data.platform, data.profile_id),
                ),
                (
                    "level",
                    data.level
                        .map(|level| level.to_string())
                        .unwrap_or_else(|| "unknown".to_owned()),
                ),
                ("updated", data.updated_at.clone()),
            ]));

            for rank in &data.ranks {
                let _ = writeln!(
                    out,
                    "  {}: {} ({} RP)",
                    rank.playlist, rank.rank, rank.rank_points
                );
            }
        }
        WebhookEventData::Unknown { data, .. } => {
            let _ = writeln!(out, "  {data}");
        }
    }

    out
}

/// The quota line printed under a result when the response carried quota state
pub fn quota_footer(meta: Option<&ResponseMeta>, now: SystemTime) -> Option<String> {
    let Quota {
        limit,
        remaining,
        reset_at,
        ..
    } = meta?.quota?;

    let resets = reset_at
        .duration_since(now)
        .map(humanize)
        .unwrap_or_else(|_| "now".to_owned());

    Some(format!(
        "{remaining} of {limit} requests left in the quota, resets in {resets}"
    ))
}

/// A key shown without its secret part, such as `scc_live...7f3a`
pub fn mask_key(key: &str) -> String {
    let chars: Vec<char> = key.chars().collect();
    if chars.len() <= 12 {
        return "*".repeat(chars.len());
    }

    let head: String = chars[..8].iter().collect();
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{head}...{tail}")
}

/// A season's display name, or its slug when the config has no such season
fn season_name(config: &SiegeConfig, season: &SeasonSlug) -> String {
    config
        .season(season)
        .map(|entry| entry.display.to_string())
        .unwrap_or_else(|| season.to_string())
}

/// A rank's display name, or its slug when the config has no such rank
fn rank_name(config: &SiegeConfig, rank: &RankSlug) -> String {
    config
        .rank(rank)
        .map(|entry| entry.display.to_string())
        .unwrap_or_else(|| rank.to_string())
}

/// A plain text table: a header row, then one row per item, columns padded to their widest cell
fn table(header: &[&str], rows: &[Vec<String>]) -> String {
    let mut widths: Vec<usize> = header.iter().map(|cell| cell.chars().count()).collect();

    for row in rows {
        for (index, cell) in row.iter().enumerate() {
            if let Some(width) = widths.get_mut(index) {
                *width = (*width).max(cell.chars().count());
            }
        }
    }

    let line = |cells: Vec<&str>| {
        let padded: Vec<String> = cells
            .iter()
            .zip(&widths)
            .map(|(cell, width)| format!("{cell:<width$}", width = width))
            .collect();

        padded.join("  ").trim_end().to_owned()
    };

    let mut out = line(header.to_vec());
    out.push('\n');

    for row in rows {
        out.push_str(&line(row.iter().map(String::as_str).collect()));
        out.push('\n');
    }

    out
}

/// `label  value` lines with the labels padded to one width
fn fields(pairs: &[(&str, String)]) -> String {
    let width = pairs
        .iter()
        .map(|(label, _)| label.len())
        .max()
        .unwrap_or(0);

    pairs
        .iter()
        .map(|(label, value)| format!("  {label:<width$}  {value}\n"))
        .collect()
}

fn ratio(numerator: i32, denominator: i32) -> String {
    if denominator == 0 {
        format!("{numerator}.00")
    } else {
        format!("{:.2}", f64::from(numerator) / f64::from(denominator))
    }
}

/// The score from one team's side, its own rounds first
fn score(scores: &[i32], team: i32) -> String {
    match (scores, usize::try_from(team)) {
        ([a, b], Ok(1)) => format!("{b}-{a}"),
        ([a, b], _) => format!("{a}-{b}"),
        _ => scores.iter().join("-"),
    }
}

fn profiles(count: impl Into<i64>) -> String {
    let count = count.into();
    if count == 1 {
        "1 profile".to_owned()
    } else {
        format!("{count} profiles")
    }
}

fn humanize(duration: Duration) -> String {
    let seconds = duration.as_secs();
    match seconds {
        0..60 => format!("{seconds}s"),
        60..3_600 => format!("{}m", seconds / 60),
        3_600..86_400 => format!("{}h {}m", seconds / 3_600, seconds % 3_600 / 60),
        _ => format!("{}d {}h", seconds / 86_400, seconds % 86_400 / 3_600),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn event(value: serde_json::Value) -> WebhookEvent {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn pads_table_columns_to_the_widest_cell() {
        let rows = vec![
            vec!["a".to_owned(), "long value".to_owned()],
            vec!["bbb".to_owned(), "x".to_owned()],
        ];

        assert_eq!(
            table(&["K", "V"], &rows),
            "K    V\na    long value\nbbb  x\n"
        );
    }

    #[test]
    fn shows_scores_from_the_players_side() {
        assert_eq!(score(&[4, 2], 0), "4-2");
        assert_eq!(score(&[4, 2], 1), "2-4");
        assert_eq!(score(&[1, 2, 3], 0), "1-2-3");
        assert_eq!(score(&[], 0), "");
    }

    #[test]
    fn divides_kills_by_deaths_safely() {
        assert_eq!(ratio(10, 4), "2.50");
        assert_eq!(ratio(7, 0), "7.00");
    }

    #[test]
    fn formats_a_match_ended_event() {
        let event = event(json!({
            "id": "evt_01jcq7w8zk5m3n4p6r8t0v2x4z",
            "type": "match.ended",
            "created_at": "2026-11-12T20:14:03Z",
            "data": {
                "match_id": "m1", "season": "y10s4", "mode": "ranked-bomb", "map": "club-house",
                "started_at": "2026-11-12T19:40:00Z", "ended_at": "2026-11-12T20:13:41Z", "scores": [4, 2],
                "profiles": [
                    { "profile_id": "p1", "team": 0, "result": "win", "kills": 9, "deaths": 4, "rank_points_change": 24 },
                    { "profile_id": "p2", "team": 1, "result": "loss", "kills": 3, "deaths": 7 },
                ],
            },
        }));

        assert_eq!(
            webhook_event(&event),
            "2026-11-12T20:14:03Z  match.ended  evt_01jcq7w8zk5m3n4p6r8t0v2x4z\n\
			 \x20 match  m1\n\
			 \x20 mode   ranked-bomb on club-house, y10s4\n\
			 \x20 score  4-2\n\
			 \x20 profile p1 team 0: win 9/4, +24 RP\n\
			 \x20 profile p2 team 1: loss 3/7\n"
        );
    }

    #[test]
    fn formats_a_profile_updated_event() {
        let event = event(json!({
            "id": "evt_01jcq7w8zk5m3n4p6r8t0v2x4z",
            "type": "profile.updated",
            "created_at": "2026-11-12T20:14:03Z",
            "data": {
                "profile_id": "p1", "username": "Nordwind", "platform": "pc", "level": 312,
                "ranks": [{ "playlist": "ranked", "rank": "champion", "rank_points": 5120 }],
                "updated_at": "2026-11-12T20:14:00Z",
            },
        }));

        assert_eq!(
            webhook_event(&event),
            "2026-11-12T20:14:03Z  profile.updated  evt_01jcq7w8zk5m3n4p6r8t0v2x4z\n\
			 \x20 profile  Nordwind (pc, p1)\n\
			 \x20 level    312\n\
			 \x20 updated  2026-11-12T20:14:00Z\n\
			 \x20 ranked: champion (5120 RP)\n"
        );
    }

    #[test]
    fn formats_an_unknown_event_as_its_json() {
        let event = event(
            json!({ "id": "evt_01jcq7w8zk5m3n4p6r8t0v2x4z", "type": "x.y", "created_at": "t", "data": { "a": 1 } }),
        );

        assert_eq!(
            webhook_event(&event),
            "t  x.y  evt_01jcq7w8zk5m3n4p6r8t0v2x4z\n  {\"a\":1}\n"
        );
    }

    #[test]
    fn says_when_a_list_is_empty() {
        assert_eq!(search_results(&[]), "No profiles found.\n");
        assert_eq!(profile_matches(&[]), "No matches found.\n");
        assert_eq!(webhook_subscriptions(&[]), "No profiles subscribed.\n");
        assert_eq!(
            webhook_endpoints(&[]),
            "No webhook endpoints. Add one in the developer dashboard.\n"
        );
    }

    #[test]
    fn formats_webhook_endpoints() {
        let endpoints: Vec<WebhookEntity> = serde_json::from_value(json!([
			{ "id": "wh_01jcq7w8zk5m3n4p6r8t0v2x4z", "url": "https://example.com/hook", "events": ["match.ended", "profile.updated"], "status": "enabled", "subscriptions": 12 },
		]))
		.unwrap();

        assert_eq!(
            webhook_endpoints(&endpoints),
            "ID                             URL                       EVENTS                        STATUS   PROFILES\n\
			 wh_01jcq7w8zk5m3n4p6r8t0v2x4z  https://example.com/hook  match.ended, profile.updated  enabled  12\n"
        );
    }

    #[test]
    fn counts_subscribed_profiles_in_the_singular_and_plural() {
        let added = |added, already_subscribed| WebhookProfilesAddedEntity {
            added,
            already_subscribed,
        };

        assert_eq!(
            subscribed(&added(1, 0)),
            "Subscribed 1 profile, 0 already subscribed.\n"
        );

        assert_eq!(
            subscribed(&added(0, 2)),
            "Subscribed 0 profiles, 2 already subscribed.\n"
        );

        assert_eq!(
            unsubscribed(&WebhookProfilesRemovedEntity { removed: 1 }),
            "Unsubscribed 1 profile.\n"
        );

        assert_eq!(
            unsubscribed(&WebhookProfilesRemovedEntity { removed: 3 }),
            "Unsubscribed 3 profiles.\n"
        );
    }

    #[test]
    fn humanizes_the_quota_reset() {
        assert_eq!(humanize(Duration::from_secs(42)), "42s");
        assert_eq!(humanize(Duration::from_secs(600)), "10m");
        assert_eq!(humanize(Duration::from_secs(3_660)), "1h 1m");
        assert_eq!(humanize(Duration::from_secs(90_000)), "1d 1h");
    }

    #[test]
    fn masks_keys() {
        assert_eq!(mask_key("scc_live_0123456789abcdef"), "scc_live...cdef");
        assert_eq!(mask_key("short"), "*****");
    }
}
