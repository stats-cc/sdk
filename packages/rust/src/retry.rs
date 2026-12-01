use std::time::{Duration, SystemTime};

use http::HeaderMap;

const INITIAL_DELAY: Duration = Duration::from_millis(500);
const MAX_BACKOFF: Duration = Duration::from_secs(8);

/// Whether a failed response is worth retrying: a 429 other than `quota_exceeded`, which lasts until the quota resets,
/// or any 5xx
pub(crate) fn is_retryable_status(status: u16, kind: &str) -> bool {
    match status {
        429 => kind != "quota_exceeded",
        500.. => true,
        _ => false,
    }
}

/// The wait before retry number `attempt` (from 1): `Retry-After` when the response sent one, otherwise exponential
/// backoff from 0.5 s to 8 s, jittered down by up to a quarter. `random` is in `[0, 1)`
pub(crate) fn retry_delay(attempt: u32, headers: Option<&HeaderMap>, random: f64) -> Duration {
    if let Some(retry_after) = headers.and_then(parse_retry_after) {
        return retry_after;
    }

    let backoff = INITIAL_DELAY
        .saturating_mul(2u32.saturating_pow(attempt.saturating_sub(1)))
        .min(MAX_BACKOFF);

    backoff.mul_f64(1.0 - random.clamp(0.0, 1.0) * 0.25)
}

/// `Retry-After` as a number of seconds or an HTTP date
pub(crate) fn parse_retry_after(headers: &HeaderMap) -> Option<Duration> {
    parse_retry_after_at(headers, SystemTime::now())
}

fn parse_retry_after_at(headers: &HeaderMap, now: SystemTime) -> Option<Duration> {
    let value = headers
        .get(http::header::RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim();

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

    fn retry_after(value: &str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(http::header::RETRY_AFTER, value.parse().unwrap());
        headers
    }

    #[test]
    fn retries_rate_limits_and_server_errors_but_not_quota() {
        assert!(is_retryable_status(429, "rate_limited"));
        assert!(!is_retryable_status(429, "quota_exceeded"));
        assert!(is_retryable_status(500, "internal"));
        assert!(is_retryable_status(503, "overloaded"));
        assert!(is_retryable_status(503, "timeout"));
        assert!(!is_retryable_status(404, "unknown_profile"));
        assert!(!is_retryable_status(409, "profile_update_too_soon"));
    }

    #[test]
    fn backs_off_exponentially_up_to_eight_seconds() {
        let delays: Vec<_> = (1..=6)
            .map(|attempt| retry_delay(attempt, None, 0.0))
            .collect();

        assert_eq!(
            delays,
            [500, 1_000, 2_000, 4_000, 8_000, 8_000]
                .map(Duration::from_millis)
                .to_vec()
        );

        assert_eq!(retry_delay(40, None, 0.0), MAX_BACKOFF);
    }

    #[test]
    fn jitters_down_by_at_most_a_quarter() {
        assert_eq!(retry_delay(1, None, 0.999_999).as_millis(), 375);
        assert_eq!(retry_delay(3, None, 0.5), Duration::from_millis(1_750));
    }

    #[test]
    fn honors_retry_after_seconds() {
        assert_eq!(
            retry_delay(1, Some(&retry_after("3")), 0.5),
            Duration::from_secs(3)
        );

        assert_eq!(
            retry_delay(1, Some(&retry_after("0.25")), 0.5),
            Duration::from_millis(250)
        );

        assert_eq!(
            retry_delay(1, Some(&retry_after("-4")), 0.5),
            Duration::ZERO
        );
    }

    #[test]
    fn honors_retry_after_dates() {
        let now = httpdate::parse_http_date("Wed, 21 Oct 2026 07:28:00 GMT").unwrap();
        let headers = retry_after("Wed, 21 Oct 2026 07:28:30 GMT");
        assert_eq!(
            parse_retry_after_at(&headers, now),
            Some(Duration::from_secs(30))
        );

        let past = retry_after("Wed, 21 Oct 2026 07:27:00 GMT");
        assert_eq!(parse_retry_after_at(&past, now), Some(Duration::ZERO));
    }

    #[test]
    fn falls_back_to_backoff_on_an_unreadable_retry_after() {
        assert_eq!(
            retry_delay(2, Some(&retry_after("soon")), 0.0),
            Duration::from_secs(1)
        );

        assert_eq!(
            retry_delay(2, Some(&HeaderMap::new()), 0.0),
            Duration::from_secs(1)
        );
    }
}
