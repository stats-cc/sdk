//! The commands that call the API: each builds its request from the arguments and prints the result

use anyhow::Result;
use serde::Serialize;
use statscc::types::{
    GetProfileMatchesQuery, GetRankedLeaderboardQuery, GetStandardLeaderboardQuery,
    SearchItemsQuery, SearchProfilesQuery, WebhookProfilesBody,
};
use statscc::{ConfigCacheOptions, StatsCC};

use crate::args::{Global, Items, Leaderboards, Matches, Profiles, WebhookProfiles};
use crate::{auth, output};

/// Matches the API returns per page at most
const MATCHES_PAGE: i32 = 20;
/// Leaderboard entries and items the API returns per page at most
const LIST_PAGE: i32 = 100;

/// A client with the key [`auth::api_key`] resolves, the base URL from `--base-url` or STATSCC_BASE_URL, and the config
/// cache on, so a run fetches the config at most once
pub fn client(global: &Global) -> Result<StatsCC> {
    let builder = StatsCC::builder().config_cache(ConfigCacheOptions::default());

    let builder = match auth::api_key(global.api_key.as_deref()) {
        Some(key) => builder.api_key(key),
        None => builder.no_api_key(),
    };

    let builder = match &global.base_url {
        Some(base_url) => builder.base_url(base_url),
        None => builder,
    };

    Ok(builder.build()?)
}

pub async fn profiles(client: StatsCC, command: Profiles, json: bool) -> Result<()> {
    match command {
        Profiles::Get(args) => {
            // The config names the season in progress and the ranks. It is read first, so the profile's response is
            // the latest one and its quota state the one printed. Config never counts against the quota
            let config = if json {
                None
            } else {
                Some(client.config().cached().await?)
            };

            let profile = if args.vanity {
                client.profiles().get_by_vanity(&args.profile).await?
            } else if let Some(platform) = args.platform {
                client
                    .profiles()
                    .get_by_username(platform, &args.profile)
                    .await?
            } else {
                client.profiles().get(&args.profile).await?
            };

            match config {
                Some(config) => print!("{}", output::profile(&profile, &config)),
                None => print_json(&profile)?,
            }

            Ok(())
        }
        Profiles::Search(args) => {
            let query = SearchProfilesQuery {
                username: args.username,
                platform: args.platform,
                include_aliases: None,
                force: None,
                limit: args.limit,
            };

            let results = client.profiles().search(query).await?;
            print(json, &results, |results| output::search_results(results))
        }
        Profiles::Matches(args) => {
            let query = GetProfileMatchesQuery {
                playlist: args.playlist,
                season: args.season,
                limit: Some(args.limit.min(MATCHES_PAGE)),
                ..Default::default()
            };

            let matches = client
                .profiles()
                .list_matches(&args.profile_id)
                .params(query)
                .to_vec(usize::try_from(args.limit)?)
                .await?;

            print(json, &matches, |matches| output::profile_matches(matches))
        }
        Profiles::Update { profile_id } => {
            client.profiles().request_update(&profile_id).await?;

            if json {
                println!(
                    "{}",
                    serde_json::json!({ "queued": true, "profile_id": profile_id })
                );
            } else {
                println!("Queued an update of {profile_id}. It runs in the background.");
            }

            Ok(())
        }
    }
}

pub async fn matches(client: StatsCC, command: Matches, json: bool) -> Result<()> {
    match command {
        Matches::Get { match_id } => {
            let found = client.matches().get(&match_id).await?;
            print(json, &found, output::match_details)
        }
        Matches::Recent => {
            let matches = client.matches().list_recent().await?;
            print(json, &matches, |matches| output::recent_matches(matches))
        }
    }
}

pub async fn leaderboards(client: StatsCC, command: Leaderboards, json: bool) -> Result<()> {
    let (args, ranked) = match command {
        Leaderboards::Ranked(args) => (args, true),
        Leaderboards::Standard(args) => (args, false),
    };

    let stat = args
        .stat
        .unwrap_or_else(|| if ranked { "rp" } else { "wins" }.to_owned());

    let limit = usize::try_from(args.limit)?;
    let per_page = Some(args.limit.min(LIST_PAGE));

    let request = if ranked {
        client.leaderboards().get_ranked(GetRankedLeaderboardQuery {
            stat: stat.clone(),
            platform: args.platform,
            season: args.season,
            page: None,
            per_page,
        })
    } else {
        client
            .leaderboards()
            .get_standard(GetStandardLeaderboardQuery {
                stat: stat.clone(),
                platform: args.platform,
                season: args.season,
                page: None,
                per_page,
            })
    };

    let entries = request.to_vec(limit).await?;
    print(json, &entries, |entries| {
        output::leaderboard(entries, &stat)
    })
}

pub async fn items(client: StatsCC, command: Items, json: bool) -> Result<()> {
    match command {
        Items::Search(args) => {
            let query = SearchItemsQuery {
                name: args.name,
                tags: args.tags,
                per_page: Some(args.limit.min(LIST_PAGE)),
                ..Default::default()
            };

            let items = client
                .items()
                .search()
                .params(query)
                .to_vec(usize::try_from(args.limit)?)
                .await?;

            print(json, &items, |items| output::items(items))
        }
        Items::Get { item_id } => {
            let item = client.items().get(&item_id).await?;
            print(json, &item, output::item)
        }
    }
}

pub async fn list_webhooks(client: StatsCC, json: bool) -> Result<()> {
    let endpoints = client.webhooks().list().await?;
    print(json, &endpoints, |endpoints| {
        output::webhook_endpoints(endpoints)
    })
}

pub async fn webhook_profiles(client: StatsCC, command: WebhookProfiles, json: bool) -> Result<()> {
    let profiles = client.webhooks().profiles();

    match command {
        WebhookProfiles::List { webhook_id } => {
            let subscriptions = profiles.list(&webhook_id).to_vec(usize::MAX).await?;
            print(json, &subscriptions, |subscriptions| {
                output::webhook_subscriptions(subscriptions)
            })
        }
        WebhookProfiles::Add(args) => {
            let body = WebhookProfilesBody {
                profile_ids: args.profile_ids,
            };

            let added = profiles.add(&args.webhook_id, body).await?;
            print(json, &added, output::subscribed)
        }
        WebhookProfiles::Remove(args) => {
            let body = WebhookProfilesBody {
                profile_ids: args.profile_ids,
            };

            let removed = profiles.remove(&args.webhook_id, body).await?;
            print(json, &removed, output::unsubscribed)
        }
    }
}

/// Prints `value` as pretty JSON, or as the text `human` makes of it
fn print<T: Serialize>(json: bool, value: &T, human: impl FnOnce(&T) -> String) -> Result<()> {
    if json {
        print_json(value)
    } else {
        print!("{}", human(value));
        Ok(())
    }
}

fn print_json<T: Serialize>(value: &T) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(value)?);
    Ok(())
}
