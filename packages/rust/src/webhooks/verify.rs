use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::hash::BuildHasher;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use hmac::{Hmac, Mac};
use sha2::Sha256;

use super::WebhookEvent;
use crate::error::{Error, Result};

/// How far a `webhook-timestamp` may be from now, in either direction, unless set otherwise
pub const DEFAULT_TOLERANCE: Duration = Duration::from_secs(300);

const SECRET_PREFIX: &str = "whsec_";

/// Why a webhook request failed verification
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum WebhookVerificationError {
    /// The request lacks `webhook-id`, `webhook-timestamp` or `webhook-signature`
    #[error("missing the {0} header")]
    MissingHeader(&'static str),
    /// `webhook-timestamp` is not a Unix timestamp in seconds
    #[error("the webhook-timestamp header is not a Unix timestamp")]
    InvalidTimestamp,
    /// The timestamp is older than the tolerance allows
    #[error("the webhook timestamp is too old")]
    TimestampTooOld,
    /// The timestamp is further in the future than the tolerance allows
    #[error("the webhook timestamp is in the future")]
    TimestampTooNew,
    /// No `v1` signature matches any secret
    #[error("no webhook signature matches the secret")]
    NoMatchingSignature,
    /// The signature verified but the body is not a webhook event
    #[error("the webhook body is not an event: {0}")]
    InvalidPayload(String),
}

/// Verifies webhook requests against one or more endpoint secrets
///
/// ```
/// use std::time::{Duration, UNIX_EPOCH};
/// use statscc::webhooks::Webhook;
///
/// # fn main() -> statscc::Result<()> {
/// let webhook = Webhook::new("whsec_MfKQ9r8GKYqrTwjUPD8ILPZIo2LaLaSw")?;
/// let headers = [
///     ("webhook-id", "msg_p5jXN8AQM9LWM0D4loKWxJek"),
///     ("webhook-timestamp", "1614265330"),
///     ("webhook-signature", "v1,g0hM9SsE+OTPJTGt/tmIKtSyZlE3uFJELVlNIOLJ1OE="),
/// ];
/// let now = UNIX_EPOCH + Duration::from_secs(1614265330);
/// webhook.verify_signature_at(br#"{"test": 2432232314}"#, &headers, now)?;
/// # Ok(())
/// # }
/// ```
///
/// **Rolling a secret.** A roll keeps the old secret signing for the grace you choose, none, 1 hour or 24 hours, and
/// until then each request carries one signature per valid secret, so a receiver holding either secret keeps verifying. To switch over without a gap, pass both to [`Webhook::with_secrets`]
#[derive(Clone)]
pub struct Webhook {
    keys: Vec<Vec<u8>>,
    tolerance: Duration,
}

impl Webhook {
    /// Verifies against one secret, `whsec_` followed by base64, as the developer dashboard shows it
    ///
    /// # Errors
    ///
    /// [`Error::Config`] when the secret is not base64 after the `whsec_` prefix
    pub fn new(secret: &str) -> Result<Self> {
        Self::with_secrets([secret])
    }

    /// Verifies against several secrets, as while rolling one: a request verifies when any signature matches any
    /// secret
    ///
    /// # Errors
    ///
    /// [`Error::Config`] when no secret is given or one is not base64 after the `whsec_` prefix
    pub fn with_secrets<I, S>(secrets: I) -> Result<Self>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let keys = secrets
            .into_iter()
            .map(|secret| decode_secret(secret.as_ref()))
            .collect::<Result<Vec<_>>>()?;

        if keys.is_empty() {
            return Err(Error::Config("a webhook needs at least one secret".into()));
        }

        Ok(Self {
            keys,
            tolerance: DEFAULT_TOLERANCE,
        })
    }

    /// How far `webhook-timestamp` may be from now in either direction. Defaults to 5 minutes
    #[must_use]
    pub fn tolerance(mut self, tolerance: Duration) -> Self {
        self.tolerance = tolerance;
        self
    }

    /// Verifies a request and returns its event
    ///
    /// # Errors
    ///
    /// [`Error::WebhookVerification`] when a header is missing, the timestamp is outside the tolerance, no signature
    /// matches, or the body is not an event
    pub fn verify(
        &self,
        payload: &[u8],
        headers: &(impl WebhookHeaders + ?Sized),
    ) -> Result<WebhookEvent> {
        self.verify_at(payload, headers, SystemTime::now())
    }

    /// [`verify`](Self::verify) as of `now`, for tests and replays
    ///
    /// # Errors
    ///
    /// As [`verify`](Self::verify)
    pub fn verify_at(
        &self,
        payload: &[u8],
        headers: &(impl WebhookHeaders + ?Sized),
        now: SystemTime,
    ) -> Result<WebhookEvent> {
        self.verify_signature_at(payload, headers, now)?;
        serde_json::from_slice(payload)
            .map_err(|error| WebhookVerificationError::InvalidPayload(error.to_string()).into())
    }

    /// Checks the signature and timestamp only, leaving the body unparsed
    ///
    /// # Errors
    ///
    /// [`Error::WebhookVerification`] when a header is missing, the timestamp is outside the tolerance, or no
    /// signature matches
    pub fn verify_signature(
        &self,
        payload: &[u8],
        headers: &(impl WebhookHeaders + ?Sized),
    ) -> Result<()> {
        self.verify_signature_at(payload, headers, SystemTime::now())
    }

    /// [`verify_signature`](Self::verify_signature) as of `now`
    ///
    /// # Errors
    ///
    /// As [`verify_signature`](Self::verify_signature)
    pub fn verify_signature_at(
        &self,
        payload: &[u8],
        headers: &(impl WebhookHeaders + ?Sized),
        now: SystemTime,
    ) -> Result<()> {
        let read = |name: &'static str| {
            headers
                .header(name)
                .ok_or(WebhookVerificationError::MissingHeader(name))
        };

        let id = read("webhook-id")?;
        let timestamp = read("webhook-timestamp")?;
        let signatures = read("webhook-signature")?;

        check_timestamp(&timestamp, self.tolerance, now)?;

        let signatures: Vec<Vec<u8>> = signatures
            .split(' ')
            .filter_map(|entry| entry.split_once(','))
            .filter(|(version, _)| *version == "v1")
            .filter_map(|(_, signature)| STANDARD.decode(signature).ok())
            .collect();

        for key in &self.keys {
            let Ok(mut mac) = Hmac::<Sha256>::new_from_slice(key) else {
                continue;
            };

            mac.update(id.as_bytes());
            mac.update(b".");
            mac.update(timestamp.as_bytes());
            mac.update(b".");
            mac.update(payload);
            if signatures
                .iter()
                .any(|signature| mac.clone().verify_slice(signature).is_ok())
            {
                return Ok(());
            }
        }

        Err(WebhookVerificationError::NoMatchingSignature.into())
    }
}

impl fmt::Debug for Webhook {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Webhook")
            .field("secrets", &self.keys.len())
            .field("tolerance", &self.tolerance)
            .finish()
    }
}

fn decode_secret(secret: &str) -> Result<Vec<u8>> {
    let encoded = secret.trim();
    let encoded = encoded.strip_prefix(SECRET_PREFIX).unwrap_or(encoded);
    STANDARD
        .decode(encoded)
        .ok()
        .filter(|key| !key.is_empty())
        .ok_or_else(|| {
            Error::Config("the webhook secret is not `whsec_` followed by base64".into())
        })
}

fn check_timestamp(
    value: &str,
    tolerance: Duration,
    now: SystemTime,
) -> Result<(), WebhookVerificationError> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(WebhookVerificationError::InvalidTimestamp);
    }

    let timestamp: i128 = value
        .parse::<u64>()
        .map_err(|_| WebhookVerificationError::InvalidTimestamp)?
        .into();

    let now: i128 = match now.duration_since(UNIX_EPOCH) {
        Ok(elapsed) => elapsed.as_secs().into(),
        Err(before) => -i128::from(before.duration().as_secs()),
    };

    let tolerance = i128::from(tolerance.as_secs());
    let drift = timestamp - now;
    if drift < -tolerance {
        return Err(WebhookVerificationError::TimestampTooOld);
    }

    if drift > tolerance {
        return Err(WebhookVerificationError::TimestampTooNew);
    }

    Ok(())
}

/// Request headers in any common shape, read case-insensitively: an [`http::HeaderMap`] as axum, actix-web, hyper
/// and reqwest use, a map, or a slice of pairs
pub trait WebhookHeaders {
    /// The header's value, several values joined by a space
    fn header(&self, name: &str) -> Option<String>;
}

impl WebhookHeaders for http::HeaderMap {
    fn header(&self, name: &str) -> Option<String> {
        let values: Vec<&str> = self
            .get_all(name)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .collect();

        (!values.is_empty()).then(|| values.join(" "))
    }
}

fn find<'a, K, V>(pairs: impl Iterator<Item = (&'a K, &'a V)>, name: &str) -> Option<String>
where
    K: AsRef<str> + 'a,
    V: AsRef<str> + 'a,
{
    let values: Vec<&str> = pairs
        .filter(|(key, _)| key.as_ref().eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_ref())
        .collect();

    (!values.is_empty()).then(|| values.join(" "))
}

impl<K: AsRef<str>, V: AsRef<str>> WebhookHeaders for [(K, V)] {
    fn header(&self, name: &str) -> Option<String> {
        find(self.iter().map(|(key, value)| (key, value)), name)
    }
}

impl<K: AsRef<str>, V: AsRef<str>, const N: usize> WebhookHeaders for [(K, V); N] {
    fn header(&self, name: &str) -> Option<String> {
        self.as_slice().header(name)
    }
}

impl<K: AsRef<str>, V: AsRef<str>> WebhookHeaders for Vec<(K, V)> {
    fn header(&self, name: &str) -> Option<String> {
        self.as_slice().header(name)
    }
}

impl<K: AsRef<str>, V: AsRef<str>, S: BuildHasher> WebhookHeaders for HashMap<K, V, S> {
    fn header(&self, name: &str) -> Option<String> {
        find(self.iter(), name)
    }
}

impl<K: AsRef<str>, V: AsRef<str>> WebhookHeaders for BTreeMap<K, V> {
    fn header(&self, name: &str) -> Option<String> {
        find(self.iter(), name)
    }
}

impl<T: WebhookHeaders + ?Sized> WebhookHeaders for &T {
    fn header(&self, name: &str) -> Option<String> {
        (**self).header(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_the_timestamp_both_ways() {
        let now = UNIX_EPOCH + Duration::from_secs(1_000_000);
        let tolerance = Duration::from_secs(300);
        assert_eq!(check_timestamp("1000000", tolerance, now), Ok(()));
        assert_eq!(check_timestamp("999700", tolerance, now), Ok(()));
        assert_eq!(check_timestamp("1000300", tolerance, now), Ok(()));
        assert_eq!(
            check_timestamp("999699", tolerance, now),
            Err(WebhookVerificationError::TimestampTooOld)
        );

        assert_eq!(
            check_timestamp("1000301", tolerance, now),
            Err(WebhookVerificationError::TimestampTooNew)
        );

        for invalid in [
            "",
            "abc",
            "-5",
            "1e6",
            " 1000000",
            "99999999999999999999999",
        ] {
            assert_eq!(
                check_timestamp(invalid, tolerance, now),
                Err(WebhookVerificationError::InvalidTimestamp)
            );
        }
    }

    #[test]
    fn decodes_secrets_with_or_without_the_prefix() {
        assert_eq!(decode_secret("whsec_aGVsbG8=").unwrap(), b"hello");
        assert_eq!(decode_secret("aGVsbG8=").unwrap(), b"hello");
        assert!(decode_secret("whsec_!!!").is_err());
        assert!(decode_secret("whsec_").is_err());
    }
}
