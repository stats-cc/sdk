//! `stats`, the stats.cc command line

mod args;
mod keychain;
mod listen;
mod output;

use std::io::{IsTerminal, Read};
use std::net::SocketAddr;
use std::process::ExitCode;
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result, bail};
use clap::Parser;
use owo_colors::{OwoColorize, Stream};
use serde::Serialize;
use statscc::types::{
    GetProfileMatchesQuery, GetRankedLeaderboardQuery, GetStandardLeaderboardQuery,
    SearchItemsQuery, SearchProfilesQuery, ValidationKind, WebhookProfilesBody,
};
use statscc::webhooks::Webhook;
use statscc::{Error, StatsCC};

use crate::args::{
    Cli, Command, Global, Items, Leaderboards, Matches, Profiles, WebhookProfiles, Webhooks,
};

/// Matches the API returns per page at most
const MATCHES_PAGE: i32 = 20;
/// Leaderboard entries and items the API returns per page at most
const LIST_PAGE: i32 = 100;

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            report(&error);
            ExitCode::FAILURE
        }
    }
}

/// Prints an error, with a hint for the API errors a user can act on
fn report(error: &anyhow::Error) {
    let label = "error:"
        .if_supports_color(Stream::Stderr, |label| label.red().bold().to_string())
        .to_string();

    eprintln!("{label} {error}");
    let mut cause = std::error::Error::source(error.as_ref() as &dyn std::error::Error);

    while let Some(error) = cause {
        eprintln!("  caused by: {error}");
        cause = error.source();
    }

    let Some(api) = error.downcast_ref::<Error>() else {
        return;
    };

    let hint = match api {
        Error::Authentication(_) => Some("run `stats login`, or set STATSCC_API_KEY"),
        Error::MissingScope(_) => {
            Some("add the scope to your application in the developer dashboard")
        }
        Error::QuotaExceeded(_) => {
            Some("the quota resets at the time above; upgrade your plan for more")
        }
        Error::NotFound(details) if details.kind == "unknown_webhook" => {
            Some("run `stats webhooks list` for your application's endpoint ids")
        }
        Error::Validation(details)
            if details
                .issues
                .iter()
                .any(|issue| issue.kind == ValidationKind::InvalidId) =>
        {
            Some("run `stats webhooks list` for your application's endpoint ids")
        }
        Error::InternalServer(details) if details.kind == "timeout" => {
            Some("the API gave up after 10 s and did not charge the request; try again")
        }
        Error::Connection(_) | Error::Timeout(_) => Some("check your connection, or try again"),
        _ => None,
    };

    if let Error::Validation(details) = api {
        for issue in &details.issues {
            let path: Vec<String> = issue
                .path
                .iter()
                .map(|segment| serde_json::to_string(segment).unwrap_or_default())
                .collect();

            eprintln!("  {}: {}", path.join("."), issue.message);
        }
    }

    if let Some(quota) = api.api_error().and_then(|details| details.quota) {
        let reset = httpdate::fmt_http_date(quota.reset_at);
        eprintln!(
            "  quota: {} of {} left, resets {reset}",
            quota.remaining, quota.limit
        );
    }

    if let Some(hint) = hint {
        eprintln!("  hint: {hint}");
    }
}

async fn run(cli: Cli) -> Result<()> {
    let Cli { global, command } = cli;
    match command {
        Command::Login(login) => self::login(login.with_key),
        Command::Logout => logout(),
        Command::Webhooks(Webhooks::Listen(args)) => {
            let webhook = Webhook::with_secrets(&args.secrets)?
                .tolerance(Duration::from_secs(args.tolerance));
            listen::serve(SocketAddr::new(args.host, args.port), webhook, global.json).await
        }
        command => {
            let client = client(&global)?;
            api(&client, command, global.json).await?;
            if !global.json
                && std::io::stderr().is_terminal()
                && let Some(footer) =
                    output::quota_footer(client.last_response().as_ref(), SystemTime::now())
            {
                eprintln!(
                    "{}",
                    footer.if_supports_color(Stream::Stderr, |footer| footer.dimmed())
                );
            }
            Ok(())
        }
    }
}

/// A client with the key from `--api-key` or STATSCC_API_KEY, else the stored one, else none
fn client(global: &Global) -> Result<StatsCC> {
    let mut builder = StatsCC::builder();
    match global
        .api_key
        .clone()
        .filter(|key| !key.trim().is_empty())
        .or_else(keychain::load)
    {
        Some(key) => builder = builder.api_key(key.trim()),
        None => builder = builder.no_api_key(),
    }
    if let Some(base_url) = &global.base_url {
        builder = builder.base_url(base_url);
    }

    Ok(builder.build()?)
}

/// Prints `value` as pretty JSON, or as the text `human` makes of it
fn print<T: Serialize>(json: bool, value: &T, human: impl FnOnce(&T) -> String) -> Result<()> {
    if json {
        println!("{}", serde_json::to_string_pretty(value)?);
    } else {
        print!("{}", human(value));
    }

    Ok(())
}

async fn api(client: &StatsCC, command: Command, json: bool) -> Result<()> {
    match command {
        Command::Profiles(Profiles::Get(args)) => {
            let profile = if args.vanity {
                client.profiles().get_by_vanity(&args.profile).await?
            } else if let Some(platform) = &args.platform {
                client
                    .profiles()
                    .get_by_username(platform, &args.profile)
                    .await?
            } else {
                client.profiles().get(&args.profile).await?
            };

            print(json, &profile, output::profile)
        }
        Command::Profiles(Profiles::Search(args)) => {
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
        Command::Profiles(Profiles::Matches(args)) => {
            let query = GetProfileMatchesQuery {
                playlist: args.playlist,
                season: args.season,
                limit: Some(args.limit.min(MATCHES_PAGE)),
                ..Default::default()
            };

            let limit = usize::try_from(args.limit)?;
            let matches = client
                .profiles()
                .list_matches(&args.profile_id)
                .params(query)
                .to_vec(limit)
                .await?;

            print(json, &matches, |matches| output::profile_matches(matches))
        }
        Command::Profiles(Profiles::Update { profile_id }) => {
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
        Command::Matches(Matches::Get { match_id }) => {
            let found = client.matches().get(&match_id).await?;
            print(json, &found, output::match_details)
        }
        Command::Matches(Matches::Recent) => {
            let matches = client.matches().list_recent().await?;
            print(json, &matches, |matches| output::recent_matches(matches))
        }
        Command::Leaderboards(board) => {
            let (args, ranked) = match board {
                Leaderboards::Ranked(args) => (args, true),
                Leaderboards::Standard(args) => (args, false),
            };

            let limit = usize::try_from(args.limit)?;
            let per_page = Some(args.limit.min(LIST_PAGE));
            let request = if ranked {
                client.leaderboards().get_ranked(GetRankedLeaderboardQuery {
                    stat: args.stat.clone(),
                    platform: args.platform,
                    season: args.season,
                    page: None,
                    per_page,
                })
            } else {
                client
                    .leaderboards()
                    .get_standard(GetStandardLeaderboardQuery {
                        stat: args.stat.clone(),
                        platform: args.platform,
                        season: args.season,
                        page: None,
                        per_page,
                    })
            };

            let entries = request.to_vec(limit).await?;
            print(json, &entries, |entries| {
                output::leaderboard(entries, &args.stat)
            })
        }
        Command::Items(Items::Search(args)) => {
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
        Command::Items(Items::Get { item_id }) => {
            let item = client.items().get(&item_id).await?;
            print(json, &item, output::item)
        }
        Command::Webhooks(Webhooks::List) => {
            let endpoints = client.webhooks().list().await?;
            print(json, &endpoints, |endpoints| {
                output::webhook_endpoints(endpoints)
            })
        }
        Command::Webhooks(Webhooks::Profiles(WebhookProfiles::List { webhook_id })) => {
            let subscriptions = client
                .webhooks()
                .profiles()
                .list(&webhook_id)
                .to_vec(usize::MAX)
                .await?;

            print(json, &subscriptions, |subscriptions| {
                output::webhook_subscriptions(subscriptions)
            })
        }
        Command::Webhooks(Webhooks::Profiles(WebhookProfiles::Add(args))) => {
            let added = client
                .webhooks()
                .profiles()
                .add(
                    &args.webhook_id,
                    WebhookProfilesBody {
                        profile_ids: args.profile_ids,
                    },
                )
                .await?;

            print(json, &added, output::subscribed)
        }
        Command::Webhooks(Webhooks::Profiles(WebhookProfiles::Remove(args))) => {
            let removed = client
                .webhooks()
                .profiles()
                .remove(
                    &args.webhook_id,
                    WebhookProfilesBody {
                        profile_ids: args.profile_ids,
                    },
                )
                .await?;

            print(json, &removed, output::unsubscribed)
        }
        Command::Login(_) | Command::Logout | Command::Webhooks(Webhooks::Listen(_)) => Ok(()),
    }
}

fn login(from_stdin: bool) -> Result<()> {
    let key = if from_stdin || !std::io::stdin().is_terminal() {
        let mut key = String::new();
        std::io::stdin()
            .read_to_string(&mut key)
            .context("could not read the API key from standard input")?;

        key
    } else {
        eprintln!(
            "Create a key in the developer dashboard, https://developers.stats.cc, then paste it here."
        );

        rpassword::prompt_password("API key: ").context("could not read the API key")?
    };

    let key = key.trim();
    if key.is_empty() {
        bail!("no API key given");
    }

    if !key.starts_with("scc_") {
        eprintln!("warning: stats.cc API keys start with `scc_`; storing it anyway");
    }

    keychain::store(key)?;
    println!(
        "Stored the API key {} in the system keychain.",
        output::mask_key(key)
    );

    if std::env::var_os("STATSCC_API_KEY").is_some() {
        eprintln!("note: STATSCC_API_KEY is set, and takes precedence over the stored key");
    }

    Ok(())
}

fn logout() -> Result<()> {
    if keychain::remove()? {
        println!("Removed the stored API key.");
    } else {
        println!("No API key was stored.");
    }

    if std::env::var_os("STATSCC_API_KEY").is_some() {
        eprintln!("note: STATSCC_API_KEY is still set, and commands keep using it");
    }

    Ok(())
}
