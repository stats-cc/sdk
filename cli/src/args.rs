use std::fmt;
use std::net::IpAddr;

use clap::{Args, Parser, Subcommand};
use statscc::types::{PlatformFamilySlug, PlatformSlug, PlaylistSlug, SeasonSlug, WebhookId};

/// The stats.cc command line: look up Rainbow Six Siege profiles, matches and leaderboards, manage webhook
/// subscriptions, and receive webhooks locally while you build a handler
#[derive(Debug, Parser)]
#[command(
    name = "stats",
    bin_name = "stats",
    version,
    propagate_version = true,
    max_term_width = 100
)]
pub struct Cli {
    #[command(flatten)]
    pub global: Global,

    #[command(subcommand)]
    pub command: Command,
}

/// Options every command takes
#[derive(Args)]
pub struct Global {
    /// API key to use. Defaults to STATSCC_API_KEY, then to the key `stats login` stored
    #[arg(long, global = true)]
    pub api_key: Option<String>,

    /// API base URL
    #[arg(long, global = true, env = "STATSCC_BASE_URL", hide = true)]
    pub base_url: Option<String>,

    /// Print the API's JSON instead of a summary
    #[arg(long, global = true)]
    pub json: bool,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Store an API key in the operating system's keychain
    Login(Login),
    /// Remove the stored API key
    Logout,
    /// Profiles: look one up, search, list its matches, request an update
    #[command(subcommand)]
    Profiles(Profiles),
    /// Matches: look one up, list the most recent
    #[command(subcommand)]
    Matches(Matches),
    /// Leaderboards
    #[command(subcommand)]
    Leaderboards(Leaderboards),
    /// Marketplace items
    #[command(subcommand)]
    Items(Items),
    /// Webhook endpoints, profile subscriptions, and a local receiver
    #[command(subcommand)]
    Webhooks(Webhooks),
}

#[derive(Debug, Args)]
pub struct Login {
    /// Read the key from standard input instead of prompting, as in `stats login --with-key < key.txt`
    #[arg(long)]
    pub with_key: bool,
}

#[derive(Debug, Subcommand)]
pub enum Profiles {
    /// Show a profile by id, by username with --platform, or by vanity name with --vanity
    Get(ProfileGet),
    /// Search profiles by username or past alias
    Search(ProfileSearch),
    /// List a profile's matches, most recent first
    Matches(ProfileMatches),
    /// Queue a fresh fetch of a profile from Ubisoft
    Update {
        /// Profile id
        profile_id: String,
    },
}

#[derive(Debug, Args)]
pub struct ProfileGet {
    /// Profile id, or a username with --platform, or a vanity name with --vanity
    pub profile: String,

    /// Look the profile up by username on this platform, `pc`, `xbox` or `playstation`
    #[arg(long, conflicts_with = "vanity")]
    pub platform: Option<PlatformSlug>,

    /// Look the profile up by the vanity name its owner set
    #[arg(long)]
    pub vanity: bool,
}

#[derive(Debug, Args)]
pub struct ProfileSearch {
    /// Username or past alias
    pub username: String,

    /// Platform to search, `pc`, `xbox` or `playstation`
    #[arg(long, default_value = "pc")]
    pub platform: PlatformSlug,

    /// Results to return
    #[arg(long, value_parser = clap::value_parser!(i32).range(1..=100))]
    pub limit: Option<i32>,
}

#[derive(Debug, Args)]
pub struct ProfileMatches {
    /// Profile id
    pub profile_id: String,

    /// Playlist slug, such as `ranked`
    #[arg(long)]
    pub playlist: Option<PlaylistSlug>,

    /// Season slug
    #[arg(long)]
    pub season: Option<SeasonSlug>,

    /// Matches to list, paging back through history as needed
    #[arg(long, default_value_t = 20, value_parser = clap::value_parser!(i32).range(1..=1000))]
    pub limit: i32,
}

#[derive(Debug, Subcommand)]
pub enum Matches {
    /// Show a match with every player's totals
    Get {
        /// Match id
        match_id: String,
    },
    /// List the most recent ranked and quick match games
    Recent,
}

#[derive(Debug, Subcommand)]
pub enum Leaderboards {
    /// The ranked leaderboard for a stat
    Ranked(LeaderboardArgs),
    /// The standard leaderboard for a stat
    Standard(LeaderboardArgs),
}

#[derive(Debug, Args)]
pub struct LeaderboardArgs {
    /// Stat to rank by: `rp` (rank points, ranked only), `wins`, `losses`, `abandons`, `kills` or `deaths`, the
    /// stats the API documents for both boards. Defaults to `rp` on the ranked board and `wins` on the standard one
    #[arg(long)]
    pub stat: Option<String>,

    /// Platform family: `pc`, `console` or `all`
    #[arg(long, default_value = "pc")]
    pub platform: PlatformFamilySlug,

    /// Season slug. Defaults to the current season
    #[arg(long)]
    pub season: Option<SeasonSlug>,

    /// Entries to list, from the top
    #[arg(long, default_value_t = 25, value_parser = clap::value_parser!(i32).range(1..=1000))]
    pub limit: i32,
}

#[derive(Debug, Subcommand)]
pub enum Items {
    /// Search items by name and tag
    Search(ItemSearch),
    /// Show one item
    Get {
        /// Item id, a UUID such as c733b8f9-d464-1b93-ba92-765ed981ae5c
        item_id: String,
    },
}

#[derive(Debug, Args)]
pub struct ItemSearch {
    /// Text the name contains
    pub name: Option<String>,

    /// Items with any tag of this comma-separated list, such as `Y8S3,Y8S4`. Repeat to narrow: an item must match
    /// every list
    #[arg(long = "tag")]
    pub tags: Vec<String>,

    /// Items to list
    #[arg(long, default_value_t = 25, value_parser = clap::value_parser!(i32).range(1..=1000))]
    pub limit: i32,
}

#[derive(Debug, Subcommand)]
pub enum Webhooks {
    /// List the application's webhook endpoints
    List,
    /// Manage the profiles subscribed to an endpoint
    #[command(subcommand)]
    Profiles(WebhookProfiles),
    /// Receive webhooks on a local port, verify their signatures and print the events
    Listen(Listen),
}

#[derive(Debug, Subcommand)]
pub enum WebhookProfiles {
    /// List the profiles subscribed to an endpoint
    List {
        /// Webhook endpoint id, `wh_...`, as `stats webhooks list` prints it
        webhook_id: WebhookId,
    },
    /// Subscribe profiles to an endpoint, at most 100 at a time
    Add(WebhookProfileIds),
    /// Unsubscribe profiles from an endpoint, at most 100 at a time
    Remove(WebhookProfileIds),
}

#[derive(Debug, Args)]
pub struct WebhookProfileIds {
    /// Webhook endpoint id, `wh_...`, as `stats webhooks list` prints it
    pub webhook_id: WebhookId,

    /// Profile ids
    #[arg(required = true, num_args = 1..=100)]
    pub profile_ids: Vec<String>,
}

#[derive(Args)]
pub struct Listen {
    /// The endpoint's signing secret, `whsec_...`. While rolling secrets, repeat it or separate the secrets with commas,
    /// as STATSCC_WEBHOOK_SECRET takes them
    #[arg(
        long = "secret",
        value_name = "WHSEC",
        env = "STATSCC_WEBHOOK_SECRET",
        hide_env_values = true,
        required = true,
        value_delimiter = ','
    )]
    pub secrets: Vec<String>,

    /// Port to listen on
    #[arg(long, default_value_t = 4242)]
    pub port: u16,

    /// Address to bind. The default takes connections from this machine only, which is all a tunnel needs
    #[arg(long, default_value = "127.0.0.1")]
    pub host: IpAddr,

    /// Seconds a webhook-timestamp may be from now
    #[arg(long, default_value_t = 300)]
    pub tolerance: u64,
}

/// Leaves the API key out
impl fmt::Debug for Global {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Global")
            .field("api_key", &self.api_key.as_ref().map(|_| "<redacted>"))
            .field("base_url", &self.base_url)
            .field("json", &self.json)
            .finish()
    }
}

/// Leaves the signing secrets out
impl fmt::Debug for Listen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Listen")
            .field("secrets", &self.secrets.len())
            .field("port", &self.port)
            .field("host", &self.host)
            .field("tolerance", &self.tolerance)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    use super::*;

    fn parse(args: &[&str]) -> Result<Cli, clap::Error> {
        Cli::try_parse_from(std::iter::once("stats").chain(args.iter().copied()))
    }

    #[test]
    fn the_command_tree_is_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn parses_a_profile_lookup_by_username() {
        let cli = parse(&["profiles", "get", "Nordwind", "--platform", "pc", "--json"]).unwrap();
        assert!(cli.global.json);
        let Command::Profiles(Profiles::Get(get)) = cli.command else {
            panic!()
        };

        assert_eq!(
            (get.profile.as_str(), get.platform, get.vanity),
            ("Nordwind", Some(PlatformSlug::from("pc")), false)
        );
    }

    #[test]
    fn refuses_platform_and_vanity_together() {
        assert!(parse(&["profiles", "get", "x", "--platform", "pc", "--vanity"]).is_err());
    }

    #[test]
    fn takes_global_flags_after_the_command() {
        let cli = parse(&["matches", "get", "abc", "--api-key", "scc_x", "--json"]).unwrap();
        assert_eq!(cli.global.api_key.as_deref(), Some("scc_x"));
        assert!(cli.global.json);
    }

    #[test]
    fn parses_webhook_profile_changes() {
        let cli = parse(&[
            "webhooks",
            "profiles",
            "add",
            "wh_01jcq7w8zk5m3n4p6r8t0v2x4z",
            "p1",
            "p2",
        ])
        .unwrap();

        let Command::Webhooks(Webhooks::Profiles(WebhookProfiles::Add(ids))) = cli.command else {
            panic!()
        };

        assert_eq!(ids.webhook_id.as_str(), "wh_01jcq7w8zk5m3n4p6r8t0v2x4z");
        assert_eq!(ids.profile_ids, ["p1", "p2"]);
        assert!(
            parse(&[
                "webhooks",
                "profiles",
                "remove",
                "wh_01jcq7w8zk5m3n4p6r8t0v2x4z"
            ])
            .is_err()
        );
    }

    #[test]
    fn parses_listen_with_several_secrets() {
        let cli = parse(&[
            "webhooks", "listen", "--secret", "whsec_a", "--secret", "whsec_b", "--port", "9000",
        ])
        .unwrap();

        let Command::Webhooks(Webhooks::Listen(listen)) = cli.command else {
            panic!()
        };

        assert_eq!(listen.secrets, ["whsec_a", "whsec_b"]);
        assert_eq!(listen.port, 9000);
        assert_eq!(listen.host.to_string(), "127.0.0.1");
        assert_eq!(listen.tolerance, 300);
    }

    #[test]
    fn bounds_limits() {
        assert!(parse(&["profiles", "search", "x", "--limit", "0"]).is_err());
        assert!(parse(&["leaderboards", "ranked", "--limit", "5000"]).is_err());
        let cli = parse(&["leaderboards", "ranked"]).unwrap();
        let Command::Leaderboards(Leaderboards::Ranked(args)) = cli.command else {
            panic!()
        };

        assert_eq!(
            (args.stat.as_deref(), args.platform.as_ref(), args.limit),
            (None, "pc", 25)
        );
    }

    #[test]
    fn parses_item_search_tags() {
        let cli = parse(&["items", "search", "black ice", "--tag", "a", "--tag", "b"]).unwrap();
        let Command::Items(Items::Search(search)) = cli.command else {
            panic!()
        };

        assert_eq!(search.name.as_deref(), Some("black ice"));
        assert_eq!(search.tags, ["a", "b"]);
    }
}
