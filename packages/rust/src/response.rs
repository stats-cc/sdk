use std::time::{Duration, SystemTime, UNIX_EPOCH};

use http::HeaderMap;

use crate::types::RequestId;

/// The application's rate bucket, from the `RateLimit-*` headers
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct RateLimit {
    /// Requests a full bucket holds
    pub limit: u64,
    /// Requests left in the bucket
    pub remaining: u64,
    /// Seconds until the bucket is full again
    pub reset: u64,
}

/// The quota window closest to running out, from the `x-quota-*` headers
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Quota {
    /// Requests the window allows
    pub limit: u64,
    /// Requests left in the window
    pub remaining: u64,
    /// When the window resets
    pub reset_at: SystemTime,
}

/// What a response said beyond its body
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct ResponseMeta {
    /// HTTP status
    pub status: u16,
    /// Response headers
    pub headers: HeaderMap,
    /// The `x-request-id` the API assigned, for support requests
    pub request_id: Option<RequestId>,
    /// Rate-limit state, sent to requests made with an API key
    pub rate_limit: Option<RateLimit>,
    /// Quota state, sent to requests made with an API key
    pub quota: Option<Quota>,
}

/// A response body together with what the response said about it, from [`Request::with_response`]
///
/// [`Request::with_response`]: crate::Request::with_response
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct ApiResponse<T> {
    /// The decoded body
    pub data: T,
    /// Status, request id, rate-limit and quota state
    pub response: ResponseMeta,
}

impl ResponseMeta {
    /// Reads request id, rate-limit and quota state from response headers
    pub(crate) fn from_headers(status: u16, headers: HeaderMap) -> Self {
        let request_id = header_str(&headers, "x-request-id").map(|id| RequestId(id.to_owned()));
        let rate_limit = read_rate_limit(&headers);
        let quota = read_quota(&headers);

        Self {
            status,
            headers,
            request_id,
            rate_limit,
            quota,
        }
    }

    pub(crate) fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

fn read_rate_limit(headers: &HeaderMap) -> Option<RateLimit> {
    Some(RateLimit {
        limit: header_u64(headers, "ratelimit-limit")?,
        remaining: header_u64(headers, "ratelimit-remaining")?,
        reset: header_u64(headers, "ratelimit-reset")?,
    })
}

fn read_quota(headers: &HeaderMap) -> Option<Quota> {
    Some(Quota {
        limit: header_u64(headers, "x-quota-limit")?,
        remaining: header_u64(headers, "x-quota-remaining")?,
        reset_at: UNIX_EPOCH + Duration::from_secs(header_u64(headers, "x-quota-reset")?),
    })
}

fn header_str<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

fn header_u64(headers: &HeaderMap, name: &str) -> Option<u64> {
    header_str(headers, name)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers(pairs: &[(&'static str, &'static str)]) -> HeaderMap {
        pairs
            .iter()
            .map(|(name, value)| (http::HeaderName::from_static(name), value.parse().unwrap()))
            .collect()
    }

    #[test]
    fn reads_rate_limit_and_quota() {
        let meta = ResponseMeta::from_headers(
            200,
            headers(&[
                ("x-request-id", "req_01jcq7w8zk5m3n4p6r8t0v2x4z"),
                ("ratelimit-limit", "60"),
                ("ratelimit-remaining", "59"),
                ("ratelimit-reset", "1"),
                ("x-quota-limit", "10000"),
                ("x-quota-remaining", "9000"),
                ("x-quota-reset", "1800000000"),
            ]),
        );

        assert_eq!(
            meta.request_id,
            Some(RequestId("req_01jcq7w8zk5m3n4p6r8t0v2x4z".to_owned()))
        );

        assert_eq!(
            meta.rate_limit,
            Some(RateLimit {
                limit: 60,
                remaining: 59,
                reset: 1
            })
        );

        let quota = meta.quota.unwrap();
        assert_eq!((quota.limit, quota.remaining), (10_000, 9_000));
        assert_eq!(
            quota.reset_at,
            UNIX_EPOCH + Duration::from_secs(1_800_000_000)
        );
    }

    #[test]
    fn leaves_state_out_when_a_header_is_missing_or_invalid() {
        let meta = ResponseMeta::from_headers(
            200,
            headers(&[
                ("ratelimit-limit", "60"),
                ("ratelimit-remaining", "59"),
                ("x-quota-limit", "abc"),
            ]),
        );

        assert_eq!(meta.request_id, None);
        assert_eq!(meta.rate_limit, None);
        assert_eq!(meta.quota, None);
    }
}
