use std::fmt;
use std::time::Duration;

use http::HeaderMap;
use serde_json::Value;

use crate::response::{Quota, RateLimit};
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
            _ => None,
        }
    }

    /// HTTP status of the failed response
    pub fn status(&self) -> Option<u16> {
        match self {
            Self::Decode { status, .. } => Some(*status),
            _ => self.api_error().map(|error| error.status),
        }
    }

    /// The API's machine-readable `kind`, such as `unknown_profile`
    pub fn kind(&self) -> Option<&str> {
        self.api_error().map(|error| error.kind.as_str())
    }

    /// The request id the API assigned, for support requests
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
    pub(crate) fn new(
        status: u16,
        headers: HeaderMap,
        body: &[u8],
        rate_limit: Option<RateLimit>,
        quota: Option<Quota>,
    ) -> Self {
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
            _ => format!("Request failed with status {status}"),
        });

        let request_id = read("request_id")
            .or_else(|| {
                headers
                    .get("x-request-id")
                    .and_then(|value| value.to_str().ok())
                    .map(str::to_owned)
            })
            .map(RequestId);

        let issues = body
            .get("issues")
            .and_then(|issues| serde_json::from_value(issues.clone()).ok())
            .unwrap_or_default();

        let retry_after = parse_retry_after(&headers);
        Self {
            status,
            kind,
            message,
            request_id,
            headers,
            body,
            rate_limit,
            quota,
            retry_after,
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

    fn error(status: u16, body: &str) -> Error {
        Error::from_response(ApiError::new(
            status,
            HeaderMap::new(),
            body.as_bytes(),
            None,
            None,
        ))
    }

    #[test]
    fn picks_the_variant_by_status_and_kind() {
        assert!(matches!(
            error(400, r#"{"kind":"validation_failure"}"#),
            Error::Validation(_)
        ));

        assert!(matches!(
            error(400, r#"{"kind":"malformed_body"}"#),
            Error::BadRequest(_)
        ));

        assert!(matches!(error(401, ""), Error::Authentication(_)));
        assert!(matches!(
            error(403, r#"{"kind":"missing_scope"}"#),
            Error::MissingScope(_)
        ));

        assert!(matches!(
            error(403, r#"{"kind":"ip_not_allowed"}"#),
            Error::PermissionDenied(_)
        ));

        assert!(matches!(
            error(404, r#"{"kind":"unknown_profile"}"#),
            Error::NotFound(_)
        ));

        assert!(matches!(
            error(404, r#"{"kind":"unknown_webhook"}"#),
            Error::NotFound(_)
        ));

        assert!(matches!(
            error(409, r#"{"kind":"profile_update_too_soon"}"#),
            Error::Conflict(_)
        ));

        assert!(matches!(
            error(429, r#"{"kind":"quota_exceeded"}"#),
            Error::QuotaExceeded(_)
        ));

        assert!(matches!(
            error(429, r#"{"kind":"rate_limited"}"#),
            Error::RateLimit(_)
        ));

        assert!(matches!(
            error(503, r#"{"kind":"overloaded"}"#),
            Error::InternalServer(_)
        ));

        assert!(matches!(error(418, ""), Error::Api(_)));
    }

    #[test]
    fn falls_back_when_the_body_is_not_the_api_shape() {
        let error = error(502, "Bad Gateway");
        assert_eq!(error.kind(), Some("internal"));
        assert_eq!(
            error.api_error().map(|e| e.message.as_str()),
            Some("Bad Gateway")
        );

        let error = super::ApiError::new(429, HeaderMap::new(), b"", None, None);
        assert_eq!(error.kind, "rate_limited");
        assert_eq!(error.message, "Request failed with status 429");
    }

    #[test]
    fn prefers_the_body_request_id_over_the_header() {
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-request-id",
            http::HeaderValue::from_static("req_01jcq7w8zk5m3n4p6r8t0v2x4y"),
        );

        let from_body = ApiError::new(
            404,
            headers.clone(),
            br#"{"request_id":"req_01jcq7w8zk5m3n4p6r8t0v2x4z"}"#,
            None,
            None,
        );

        assert_eq!(
            from_body.request_id,
            Some(RequestId("req_01jcq7w8zk5m3n4p6r8t0v2x4z".to_owned()))
        );

        let from_header = ApiError::new(404, headers, b"{}", None, None);
        assert_eq!(
            from_header.request_id,
            Some(RequestId("req_01jcq7w8zk5m3n4p6r8t0v2x4y".to_owned()))
        );
    }

    #[test]
    fn reads_retry_after_on_quota_exceeded() {
        let mut headers = HeaderMap::new();
        headers.insert("retry-after", http::HeaderValue::from_static("3600"));
        let error = Error::from_response(ApiError::new(
            429,
            headers,
            br#"{"kind":"quota_exceeded"}"#,
            None,
            None,
        ));

        assert!(
            matches!(&error, Error::QuotaExceeded(error) if error.retry_after == Some(Duration::from_secs(3600)))
        );
    }

    #[test]
    fn reads_validation_issues() {
        let body = r#"{"kind":"validation_failure","message":"Validation failure","issues":[{"kind":"too_large","message":"too big","path":["query","limit"]}]}"#;
        let error = error(400, body);
        let issues = &error
            .api_error()
            .map(|e| e.issues.clone())
            .unwrap_or_default();

        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].message, "too big");
    }

    #[test]
    fn reads_the_invalid_id_issue_of_a_malformed_webhook_id() {
        let body = r#"{"kind":"validation_failure","message":"Validation failure","issues":[{"path":["path","webhook_id"],"kind":"invalid_id","message":"Value must be wh_ followed by a 26-character ULID"}]}"#;
        let error = error(400, body);
        assert!(matches!(error, Error::Validation(_)));
        let kinds: Vec<_> = error
            .api_error()
            .map(|e| e.issues.iter().map(|issue| issue.kind.clone()).collect())
            .unwrap_or_default();

        assert_eq!(kinds, [crate::types::ValidationKind::InvalidId]);
    }
}
