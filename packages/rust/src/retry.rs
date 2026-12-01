use std::time::{Duration, SystemTime};

use http::HeaderMap;
use http::header::RETRY_AFTER;

use crate::error::Error;

const INITIAL_BACKOFF: Duration = Duration::from_millis(500);
const MAX_BACKOFF: Duration = Duration::from_secs(8);

/// The wait before retry number `retry`, counted from 1, or `None` when the error is not worth retrying
///
/// A `429 rate_limited`, a 5xx, a timeout and a connection failure are retried. `429 quota_exceeded` is not, since it
/// lasts until the quota window resets. The wait is the response's `Retry-After`, or `None` when that is past
/// `max_retry_delay`, and otherwise [`backoff`]. `random` is in `[0, 1)`
pub(crate) fn delay(
    error: &Error,
    retry: u32,
    max_retry_delay: Duration,
    random: f64,
) -> Option<Duration> {
    let retryable = matches!(
        error,
        Error::RateLimit(_) | Error::InternalServer(_) | Error::Timeout(_) | Error::Connection(_)
    );

    if !retryable {
        return None;
    }

    match error.api_error().and_then(|error| error.retry_after) {
        Some(retry_after) => (retry_after <= max_retry_delay).then_some(retry_after),
        None => Some(backoff(retry, random)),
    }
}

/// Doubles from 0.5 s up to 8 s, jittered down by up to a quarter so clients that failed together retry apart
fn backoff(retry: u32, random: f64) -> Duration {
    let doubled = INITIAL_BACKOFF
        .saturating_mul(2u32.saturating_pow(retry.saturating_sub(1)))
        .min(MAX_BACKOFF);

    doubled.mul_f64(1.0 - random.clamp(0.0, 1.0) * 0.25)
}

/// `Retry-After` as a number of seconds or an HTTP date, a date in the past being no wait
pub(crate) fn parse_retry_after(headers: &HeaderMap) -> Option<Duration> {
    parse_retry_after_at(headers, SystemTime::now())
}

fn parse_retry_after_at(headers: &HeaderMap, now: SystemTime) -> Option<Duration> {
    let value = headers.get(RETRY_AFTER)?.to_str().ok()?.trim();

    if value.is_empty() {
        return None;
    }

    if let Ok(seconds) = value.parse::<f64>() {
        return Duration::try_from_secs_f64(seconds.max(0.0)).ok();
    }

    let date = httpdate::parse_http_date(value).ok()?;
    Some(date.duration_since(now).unwrap_or(Duration::ZERO))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ApiError;
    use crate::response::ResponseMeta;

    const MAX_DELAY: Duration = Duration::from_secs(60);

    fn headers(retry_after: Option<&str>) -> HeaderMap {
        let mut headers = HeaderMap::new();

        if let Some(value) = retry_after {
            headers.insert(RETRY_AFTER, value.parse().unwrap());
        }

        headers
    }

    fn api_error(status: u16, kind: &str, retry_after: Option<&str>) -> Error {
        let body = format!(r#"{{"kind":"{kind}","message":"m"}}"#);
        let meta = ResponseMeta::from_headers(status, headers(retry_after));
        Error::from_response(ApiError::new(meta, body.as_bytes()))
    }

    #[test]
    fn retries_rate_limits_server_errors_timeouts_and_connection_failures() {
        for error in [
            api_error(429, "rate_limited", None),
            api_error(500, "internal", None),
            api_error(503, "timeout", None),
            Error::Timeout(Duration::from_secs(1)),
            Error::Connection("refused".into()),
        ] {
            assert!(delay(&error, 1, MAX_DELAY, 0.0).is_some(), "{error:?}");
        }
    }

    #[test]
    fn never_retries_quota_exceeded_or_a_client_error() {
        for error in [
            api_error(429, "quota_exceeded", Some("0")),
            api_error(404, "unknown_profile", None),
            api_error(409, "profile_update_too_soon", None),
            Error::Config("bad".into()),
        ] {
            assert_eq!(delay(&error, 1, MAX_DELAY, 0.0), None, "{error:?}");
        }
    }

    #[test]
    fn waits_as_long_as_retry_after_asks_up_to_the_max_retry_delay() {
        let error = api_error(429, "rate_limited", Some("3"));
        assert_eq!(
            delay(&error, 1, MAX_DELAY, 0.5),
            Some(Duration::from_secs(3))
        );

        let error = api_error(503, "overloaded", Some("120"));
        assert_eq!(delay(&error, 1, MAX_DELAY, 0.5), None);
    }

    #[test]
    fn backs_off_past_the_max_retry_delay_when_no_retry_after_was_sent() {
        let error = api_error(500, "internal", None);
        assert_eq!(
            delay(&error, 4, Duration::from_secs(1), 0.0),
            Some(Duration::from_secs(4))
        );
    }

    #[test]
    fn backs_off_exponentially_up_to_eight_seconds() {
        let delays: Vec<_> = (1..=6).map(|retry| backoff(retry, 0.0)).collect();
        let expected = [500, 1_000, 2_000, 4_000, 8_000, 8_000].map(Duration::from_millis);
        assert_eq!(delays, expected);
        assert_eq!(backoff(40, 0.0), MAX_BACKOFF);
    }

    #[test]
    fn jitters_down_by_at_most_a_quarter() {
        assert_eq!(backoff(1, 0.999_999).as_millis(), 375);
        assert_eq!(backoff(3, 0.5), Duration::from_millis(1_750));
    }

    #[test]
    fn reads_retry_after_seconds() {
        let read = |value| parse_retry_after(&headers(Some(value)));
        assert_eq!(read("3"), Some(Duration::from_secs(3)));
        assert_eq!(read("0.25"), Some(Duration::from_millis(250)));
        assert_eq!(read("-4"), Some(Duration::ZERO));
        assert_eq!(read("soon"), None);
        assert_eq!(parse_retry_after(&headers(None)), None);
    }

    #[test]
    fn reads_retry_after_dates() {
        let now = httpdate::parse_http_date("Wed, 21 Oct 2026 07:28:00 GMT").unwrap();
        let future = headers(Some("Wed, 21 Oct 2026 07:28:30 GMT"));
        assert_eq!(
            parse_retry_after_at(&future, now),
            Some(Duration::from_secs(30))
        );

        let past = headers(Some("Wed, 21 Oct 2026 07:27:00 GMT"));
        assert_eq!(parse_retry_after_at(&past, now), Some(Duration::ZERO));
    }
}
