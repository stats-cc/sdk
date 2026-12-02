//! Where the API key comes from: `--api-key`, then STATSCC_API_KEY, then the key `stats login` stored

use std::io::{IsTerminal, Read};

use anyhow::{Context, Result, bail};

use crate::{keychain, output};

const API_KEY_ENV: &str = "STATSCC_API_KEY";

/// The key a command sends, or `None` to send none
///
/// STATSCC_API_KEY is read here rather than through clap, since clap prints an argument it filled from the
/// environment in a usage error as if it had been typed, and every usage line would read `--api-key <API_KEY>`
pub fn api_key(flag: Option<&str>) -> Option<String> {
    let flag = flag.map(str::trim).filter(|key| !key.is_empty());

    flag.map(str::to_owned)
        .or_else(env_api_key)
        .or_else(keychain::load)
}

/// Stores a key, read from standard input when it is not a terminal or `from_stdin` is set, and prompted for
/// without echo otherwise
pub fn login(from_stdin: bool) -> Result<()> {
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
        eprintln!("warning: stats.cc API keys start with `scc_`, storing it anyway");
    }

    keychain::store(key)?;
    println!(
        "Stored the API key {} in the system keychain.",
        output::mask_key(key)
    );

    if env_api_key().is_some() {
        eprintln!("note: STATSCC_API_KEY is set, and takes precedence over the stored key");
    }

    Ok(())
}

pub fn logout() -> Result<()> {
    if keychain::remove()? {
        println!("Removed the stored API key.");
    } else {
        println!("No API key was stored.");
    }

    if env_api_key().is_some() {
        eprintln!("note: STATSCC_API_KEY is still set, and commands keep using it");
    }

    Ok(())
}

fn env_api_key() -> Option<String> {
    std::env::var_os(API_KEY_ENV)
        .and_then(|value| value.into_string().ok())
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}
