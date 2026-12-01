//! `stats`, the stats.cc command line

#![expect(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "a command line tool prints its results and errors"
)]

use std::future::Future;
use std::io::IsTerminal;
use std::net::SocketAddr;
use std::process::ExitCode;
use std::time::{Duration, SystemTime};

use anyhow::Result;
use clap::Parser;
use owo_colors::{OwoColorize, Stream};
use statscc::StatsCC;
use statscc::webhooks::Webhook;

use crate::args::{Cli, Command, Global, Webhooks};

mod api;
mod args;
mod auth;
mod keychain;
mod listen;
mod output;
mod report;

#[tokio::main]
async fn main() -> ExitCode {
    match run(Cli::parse()).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            report::print(&error);
            ExitCode::FAILURE
        }
    }
}

async fn run(cli: Cli) -> Result<()> {
    let Cli { global, command } = cli;
    let json = global.json;

    match command {
        Command::Login(login) => auth::login(login.with_key),
        Command::Logout => auth::logout(),
        Command::Webhooks(Webhooks::Listen(args)) => {
            let webhook = Webhook::with_secrets(&args.secrets)?
                .tolerance(Duration::from_secs(args.tolerance));

            listen::serve(SocketAddr::new(args.host, args.port), webhook, json).await
        }
        Command::Profiles(command) => {
            call(&global, |client| api::profiles(client, command, json)).await
        }
        Command::Matches(command) => {
            call(&global, |client| api::matches(client, command, json)).await
        }
        Command::Leaderboards(command) => {
            call(&global, |client| api::leaderboards(client, command, json)).await
        }
        Command::Items(command) => call(&global, |client| api::items(client, command, json)).await,
        Command::Webhooks(Webhooks::List) => {
            call(&global, |client| api::list_webhooks(client, json)).await
        }
        Command::Webhooks(Webhooks::Profiles(command)) => {
            call(&global, |client| {
                api::webhook_profiles(client, command, json)
            })
            .await
        }
    }
}

/// Runs a command that calls the API, then prints the quota left under its result when a person is reading
async fn call<F, Fut>(global: &Global, command: F) -> Result<()>
where
    F: FnOnce(StatsCC) -> Fut,
    Fut: Future<Output = Result<()>>,
{
    let client = api::client(global)?;
    command(client.clone()).await?;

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
