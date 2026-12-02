//! How a failed command reports: the error and its causes, then what the API disclosed and a hint a user can act on

use itertools::Itertools;
use owo_colors::{OwoColorize, Stream};
use statscc::Error;
use statscc::types::ValidationKind;

/// Prints `error` to standard error
pub fn print(error: &anyhow::Error) {
    let label = "error:".if_supports_color(Stream::Stderr, |label| label.red().bold().to_string());
    eprintln!("{label} {error}");

    for cause in error.chain().skip(1) {
        eprintln!("  caused by: {cause}");
    }

    let Some(error) = error.downcast_ref::<Error>() else {
        return;
    };

    if let Error::Validation(details) = error {
        for issue in &details.issues {
            let path = issue
                .path
                .iter()
                .map(|segment| serde_json::to_string(segment).unwrap_or_default())
                .join(".");

            eprintln!("  {path}: {}", issue.message);
        }
    }

    if let Some(quota) = error.api_error().and_then(|details| details.quota) {
        let reset = httpdate::fmt_http_date(quota.reset_at);
        eprintln!(
            "  quota: {} of {} left, resets {reset}",
            quota.remaining, quota.limit
        );
    }

    if let Some(hint) = hint(error) {
        eprintln!("  hint: {hint}");
    }
}

/// What a user can do about an error, where there is something
fn hint(error: &Error) -> Option<&'static str> {
    const WEBHOOK_IDS: &str = "run `stats webhooks list` for your application's endpoint ids";

    match error {
        Error::Authentication(_) => Some("run `stats login`, or set STATSCC_API_KEY"),
        Error::MissingScope(_) => {
            Some("add the scope to your application in the developer dashboard")
        }
        Error::QuotaExceeded(_) => {
            Some("the quota resets at the time above, and a paid plan raises it")
        }
        Error::NotFound(details) if details.kind == "unknown_webhook" => Some(WEBHOOK_IDS),
        Error::Validation(details)
            if details
                .issues
                .iter()
                .any(|issue| issue.kind == ValidationKind::InvalidId) =>
        {
            Some(WEBHOOK_IDS)
        }
        Error::InternalServer(details) if details.kind == "timeout" => {
            Some("the API gave up after 10 s and did not charge the request, so try again")
        }
        Error::Connection(_) | Error::Timeout(_) => Some("check your connection, or try again"),
        _ => None,
    }
}
