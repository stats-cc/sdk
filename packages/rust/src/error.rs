use std::fmt;
use std::time::Duration;

use http::HeaderMap;
use serde_json::Value;

use crate::response::{Quota, RateLimit, ResponseMeta};
use crate::retry::parse_retry_after;
use crate::types::{RequestId, ValidationIssue};
use crate::webhooks::WebhookVerificationError;

/// `Result` with the SDK's [`Error`]
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// A boxed error from the HTTP stack, kept opaque so the SDK's public API does not depend on its version
pub type BoxError = Box<dyn std::error::Error + Send + Sync + 'static>;

/// Everything a call can fail with
///
/// A response outside 2xx is one of the variants holding an [`ApiError`], picked by status and `kind` so the cases
/// worth handling differently are one `match` arm each:
///
/// ```no_run
/// # async fn run(statscc: statscc::StatsCC, id: &str) -> statscc::Result<()> {
/// use statscc::Error;
///
/// match statscc.profiles().get(id).await {
///     Ok(profile) => println!("{}", profile.username),
///     Err(Error::NotFound(error)) => println!("no such profile: {}", error.kind),
///     Err(Error::QuotaExceeded(error)) => println!("quota resets at {:?}", error.quota.map(|q| q.reset_at)),
///     Err(Error::RateLimit(error)) => println!("retry in {:?}", error.retry_after),
///     Err(Error::MissingScope(error)) => println!("ask for the scope: {}", error.message),
///     Err(error) => return Err(error),
/// }
/// # Ok(())
/// # }
/// ```
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// 400: the request was malformed
    #[error("{0}")]
    BadRequest(Box<ApiError>),
    /// 400 `validation_failure`: one or more parameters were rejected, each listed in [`ApiError::issues`]
    #[error("{0}")]
    Validation(Box<ApiError>),
    /// 401: no credential the API accepts, such as a missing or unknown API key
    #[error("{0}")]
    Authentication(Box<ApiError>),
    /// 403: the key may not make this request, such as `application_revoked`, `ip_not_allowed` or
    /// `profile_not_allowed`. The last is an application restricted to certain profiles reaching another, as a
    /// sandbox application always is to its test profiles
    #[error("{0}")]
    PermissionDenied(Box<ApiError>),
    /// 403 `missing_scope`: the application lacks a scope the route needs
    #[error("{0}")]
    MissingScope(Box<ApiError>),
    /// 404: the profile, match, item, slug or webhook endpoint does not exist, such as `unknown_webhook`. `kind` says
    /// which
    #[error("{0}")]
    NotFound(Box<ApiError>),
    /// 409: the request conflicts with current state, such as `profile_update_too_soon` or
    /// `subscription_limit_reached`
    #[error("{0}")]
    Conflict(Box<ApiError>),
    /// 429 `rate_limited`: requests came faster than the application's rate. Returned once retries run out
    #[error("{0}")]
    RateLimit(Box<ApiError>),
    /// 429 `quota_exceeded`: the daily or monthly quota is spent. Never retried, since it lasts until the window
    /// resets, [`ApiError::retry_after`] from now
    #[error("{0}")]
    QuotaExceeded(Box<ApiError>),
    /// 5xx: the API failed or shed the request. Returned once retries run out
    #[error("{0}")]
    InternalServer(Box<ApiError>),
    /// Any other status outside 2xx
    #[error("{0}")]
    Api(Box<ApiError>),
    /// The request never got a response, such as a DNS failure or a dropped connection
    #[error("connection to the API failed")]
    Connection(#[source] BoxError),
    /// An attempt ran past its timeout, and retries ran out
    #[error("request timed out after {0:?}")]
    Timeout(Duration),
    /// A 2xx response whose body is not the JSON the operation documents
    #[error("could not decode the {status} response (request id {:?})", .request_id.as_deref())]
    Decode {
        /// HTTP status
        status: u16,
        /// The `x-request-id` the API assigned
        request_id: Option<RequestId>,
        /// Why decoding failed
        #[source]
        source: serde_json::Error,
    },
    /// The client or a request was misconfigured, such as an invalid base URL, header or webhook secret
    #[error("invalid configuration: {0}")]
    Config(String),
    /// A webhook request failed verification
    #[error(transparent)]
    WebhookVerification(#[from] WebhookVerificationError),
}

impl Error {
    /// The failed response, for every variant that has one
    #[must_use]
    pub fn api_error(&self) -> Option<&ApiError> {
        match self {
            Self::BadRequest(error)
            | Self::Validation(error)
            | Self::Authentication(error)
            | Self::PermissionDenied(error)
            | Self::MissingScope(error)
            | Self::NotFound(error)
            | Self::Conflict(error)
            | Self::RateLimit(error)
            | Self::QuotaExceeded(error)
            | Self::InternalServer(error)
            | Self::Api(error) => Some(error),
            Self::Connection(_)
            | Self::Timeout(_)
            | Self::Decode { .. }
            | Self::Config(_)
            | Self::WebhookVerification(_) => None,
        }
    }

    /// HTTP status of the failed response
    #[must_use]
    pub fn status(&self) -> Option<u16> {
        match self {
            Self::Decode { status, .. } => Some(*status),
            _ => self.api_error().map(|error| error.status),
        }
    }

    /// The API's machine-readable `kind`, such as `unknown_profile`
    #[must_use]
    pub fn kind(&self) -> Option<&str> {
        self.api_error().map(|error| error.kind.as_str())
    }

    /// The request id the API assigned, for support requests
    #[must_use]
    pub fn request_id(&self) -> Option<&RequestId> {
        match self {
            Self::Decode { request_id, .. } => request_id.as_ref(),
            _ => self.api_error().and_then(|error| error.request_id.as_ref()),
        }
    }

    /// Builds the variant that fits a failed response
    pub(crate) fn from_response(error: ApiError) -> Self {
        let error = Box::new(error);
        match (error.status, error.kind.as_str()) {
            (400, "validation_failure") => Self::Validation(error),
            (400, _) => Self::BadRequest(error),
            (401, _) => Self::Authentication(error),
            (403, "missing_scope") => Self::MissingScope(error),
            (403, _) => Self::PermissionDenied(error),
            (404, _) => Self::NotFound(error),
            (409, _) => Self::Conflict(error),
            (429, "quota_exceeded") => Self::QuotaExceeded(error),
            (429, _) => Self::RateLimit(error),
            (500.., _) => Self::InternalServer(error),
            _ => Self::Api(error),
        }
    }
}

/// A response outside 2xx: what the API said and what the response disclosed
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct ApiError {
    /// HTTP status
    pub status: u16,
    /// Stable machine-readable code to branch on, such as `unknown_profile`. The API may add more
    pub kind: String,
    /// Human-readable explanation, for developers rather than end users
    pub message: String,
    /// The request id the API assigned: the body's `request_id`, else the `x-request-id` header
    pub request_id: Option<RequestId>,
    /// Response headers
    pub headers: HeaderMap,
    /// Parsed response body, or the raw text as a JSON string when it was not JSON
    pub body: Value,
    /// Rate-limit state the response disclosed
    pub rate_limit: Option<RateLimit>,
    /// Quota state the response disclosed
    pub quota: Option<Quota>,
    /// How long the API asked to wait, from `Retry-After`: until the bucket refills for `rate_limited`, and until the
    /// quota window resets for `quota_exceeded`
    pub retry_after: Option<Duration>,
    /// Every rejected parameter of a `validation_failure`, with the path that names it and why, such as
    /// [`ValidationKind::InvalidId`](crate::types::ValidationKind::InvalidId) for a webhook id that is not `wh_` and
    /// a ULID
    pub issues: Vec<ValidationIssue>,
}

impl ApiError {
    /// Reads a failed response. A body that is not the API's error shape still gives a `kind` and a `message`, so
    /// a proxy's HTML error page reports as well as the API's own
    pub(crate) fn new(meta: ResponseMeta, body: &[u8]) -> Self {
        let ResponseMeta {
            status,
            headers,
            request_id,
            rate_limit,
            quota,
        } = meta;

        let body = serde_json::from_slice::<Value>(body).unwrap_or_else(|_| {
            let text = String::from_utf8_lossy(body);

            if text.is_empty() {
                Value::Null
            } else {
                Value::String(text.into_owned())
            }
        });

        let read = |key: &str| body.get(key).and_then(Value::as_str).map(str::to_owned);
        let kind = read("kind").unwrap_or_else(|| fallback_kind(status).to_owned());

        let message = read("message").unwrap_or_else(|| match &body {
            Value::String(text) => text.clone(),
            _ => format!("request failed with status {status}"),
        });

        let issues = body
            .get("issues")
            .and_then(|issues| serde_json::from_value(issues.clone()).ok())
            .unwrap_or_default();

        Self {
            status,
            kind,
            message,
            request_id: read("request_id").map(RequestId).or(request_id),
            retry_after: parse_retry_after(&headers),
            headers,
            body,
            rate_limit,
            quota,
            issues,
        }
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}: {}", self.status, self.kind, self.message)?;
        if let Some(request_id) = &self.request_id {
            write!(f, " (request id {request_id})")?;
        }

        Ok(())
    }
}

fn fallback_kind(status: u16) -> &'static str {
    match status {
        401 => "unauthorized",
        429 => "rate_limited",
        500.. => "internal",
        _ => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn api_error(status: u16, headers: &[(&'static str, &'static str)], body: &str) -> ApiError {
        let headers = headers
            .iter()
            .map(|(name, value)| (http::HeaderName::from_static(name), value.parse().unwrap()))
            .collect();

        ApiError::new(ResponseMeta::from_headers(status, headers), body.as_bytes())
    }

    fn error(status: u16, kind: &str) -> Error {
        Error::from_response(api_error(status, &[], &format!(r#"{{"kind":"{kind}"}}"#)))
    }

    #[test]
    fn picks_the_variant_by_status_and_kind() {
        type Check = fn(&Error) -> bool;

        let cases: [(u16, &str, Check); 12] = [
            (400, "validation_failure", |e| {
                matches!(e, Error::Validation(_))
            }),
            (400, "malformed_body", |e| matches!(e, Error::BadRequest(_))),
            (401, "unauthorized", |e| {
                matches!(e, Error::Authentication(_))
            }),
            (403, "missing_scope", |e| {
                matches!(e, Error::MissingScope(_))
            }),
            (403, "ip_not_allowed", |e| {
                matches!(e, Error::PermissionDenied(_))
            }),
            (404, "unknown_webhook", |e| matches!(e, Error::NotFound(_))),
            (409, "profile_update_too_soon", |e| {
                matches!(e, Error::Conflict(_))
            }),
            (413, "payload_too_large", |e| matches!(e, Error::Api(_))),
            (429, "quota_exceeded", |e| {
                matches!(e, Error::QuotaExceeded(_))
            }),
            (429, "rate_limited", |e| matches!(e, Error::RateLimit(_))),
            (503, "overloaded", |e| matches!(e, Error::InternalServer(_))),
            (418, "teapot", |e| matches!(e, Error::Api(_))),
        ];

        for (status, kind, check) in cases {
            let error = error(status, kind);
            assert!(check(&error), "{status} {kind}: {error:?}");
            assert_eq!((error.status(), error.kind()), (Some(status), Some(kind)));
        }
    }

    #[test]
    fn falls_back_when_the_body_is_not_the_api_shape() {
        let proxy_page = api_error(502, &[], "Bad Gateway");
        assert_eq!(proxy_page.kind, "internal");
        assert_eq!(proxy_page.message, "Bad Gateway");

        let empty = api_error(429, &[], "");
        assert_eq!(empty.kind, "rate_limited");
        assert_eq!(empty.message, "request failed with status 429");
        assert_eq!(empty.body, Value::Null);
    }

    #[test]
    fn prefers_the_body_request_id_over_the_header() {
        let header = [("x-request-id", "req_01jcq7w8zk5m3n4p6r8t0v2x4y")];
        let from_body = api_error(
            404,
            &header,
            r#"{"request_id":"req_01jcq7w8zk5m3n4p6r8t0v2x4z"}"#,
        );

        let from_header = api_error(404, &header, "{}");
        assert_eq!(
            from_body.request_id.unwrap().as_str(),
            "req_01jcq7w8zk5m3n4p6r8t0v2x4z"
        );

        assert_eq!(
            from_header.request_id.unwrap().as_str(),
            "req_01jcq7w8zk5m3n4p6r8t0v2x4y"
        );
    }

    #[test]
    fn names_the_status_kind_message_and_request_id() {
        let error = api_error(
            404,
            &[],
            r#"{"kind":"unknown_match","message":"Match not found","request_id":"req_01jcq7w8zk5m3n4p6r8t0v2x4z"}"#,
        );

        assert_eq!(
            error.to_string(),
            "404 unknown_match: Match not found (request id req_01jcq7w8zk5m3n4p6r8t0v2x4z)"
        );
    }
}
