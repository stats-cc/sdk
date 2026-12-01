//! The API key `stats login` stores in the operating system's keychain: Keychain on macOS, Credential Manager on
//! Windows, and the Secret Service on Linux

use anyhow::{Context, Result};
use keyring::{Entry, Error};

const SERVICE: &str = "stats.cc";
const ACCOUNT: &str = "api-key";

fn entry() -> Result<Entry> {
    Entry::new(SERVICE, ACCOUNT).context("the system keychain is not available")
}

/// Stores `key`, replacing any key stored before
pub fn store(key: &str) -> Result<()> {
    entry()?
        .set_password(key)
        .context("could not store the API key in the system keychain")
}

/// The stored key, or `None` when there is none or the keychain is unavailable
pub fn load() -> Option<String> {
    entry()
        .ok()?
        .get_password()
        .ok()
        .filter(|key| !key.is_empty())
}

/// Removes the stored key. Returns whether there was one
pub fn remove() -> Result<bool> {
    match entry()?.delete_credential() {
        Ok(()) => Ok(true),
        Err(Error::NoEntry) => Ok(false),
        Err(error) => Err(error).context("could not remove the API key from the system keychain"),
    }
}
