package statscc

import (
	"crypto/hmac"
	"crypto/sha256"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"strconv"
	"strings"
	"time"
)

// DefaultWebhookTolerance is how far a webhook-timestamp may be from now, in either direction, unless set otherwise.
const DefaultWebhookTolerance = 5 * time.Minute

const webhookSecretPrefix = "whsec_"

// The reasons a webhook request fails verification, matched with [errors.Is] on a [*WebhookVerificationError].
var (
	// ErrWebhookMissingHeader means the request lacks webhook-id, webhook-timestamp or webhook-signature.
	ErrWebhookMissingHeader = errors.New("statscc: missing a webhook header")
	// ErrWebhookInvalidTimestamp means webhook-timestamp is not a Unix timestamp in seconds.
	ErrWebhookInvalidTimestamp = errors.New("statscc: the webhook-timestamp header is not a Unix timestamp")
	// ErrWebhookTimestampTooOld means the timestamp is older than the tolerance allows.
	ErrWebhookTimestampTooOld = errors.New("statscc: the webhook timestamp is too old")
	// ErrWebhookTimestampTooNew means the timestamp is further in the future than the tolerance allows.
	ErrWebhookTimestampTooNew = errors.New("statscc: the webhook timestamp is in the future")
	// ErrWebhookNoMatchingSignature means no v1 signature matches any secret.
	ErrWebhookNoMatchingSignature = errors.New("statscc: no webhook signature matches the secret")
	// ErrWebhookInvalidPayload means the signature verified but the body is not a webhook event.
	ErrWebhookInvalidPayload = errors.New("statscc: the webhook body is not an event")
)

// WebhookVerificationError is a webhook request that failed verification. Answer it with a 400. Reason is one of the
// ErrWebhook sentinels, which [errors.Is] matches.
type WebhookVerificationError struct {
	// Reason says why, such as [ErrWebhookNoMatchingSignature].
	Reason error
	// Header names the missing header, for [ErrWebhookMissingHeader].
	Header string
	// Err is the decoding error, for [ErrWebhookInvalidPayload].
	Err error
}

// Error returns the reason, with the missing header or the decoding error when there is one.
func (e *WebhookVerificationError) Error() string {
	switch {
	case e.Header != "":
		return fmt.Sprintf("%v: %s", e.Reason, e.Header)
	case e.Err != nil:
		return fmt.Sprintf("%v: %v", e.Reason, e.Err)
	default:
		return e.Reason.Error()
	}
}

// Unwrap returns the reason and, when decoding failed, the decoding error.
func (e *WebhookVerificationError) Unwrap() []error {
	if e.Err != nil {
		return []error{e.Reason, e.Err}
	}
	return []error{e.Reason}
}

// Webhook verifies webhook requests against one or more endpoint secrets, by the Standard Webhooks scheme. It is safe
// for concurrent use.
type Webhook struct {
	keys      [][]byte
	tolerance time.Duration
}

// NewWebhook returns a verifier for an endpoint's secrets, each whsec_ followed by base64 as the developer dashboard
// shows it. Pass the new and the old secret while rolling one: a request verifies when any signature matches any
// secret. It returns a [*ConfigError] when no secret is given or one is not base64 after the prefix.
func NewWebhook(secrets ...string) (*Webhook, error) {
	if len(secrets) == 0 {
		return nil, &ConfigError{Message: "a webhook needs at least one secret"}
	}
	keys := make([][]byte, 0, len(secrets))
	for _, secret := range secrets {
		key, err := base64.StdEncoding.DecodeString(strings.TrimPrefix(strings.TrimSpace(secret), webhookSecretPrefix))
		if err != nil || len(key) == 0 {
			return nil, &ConfigError{Message: "a webhook secret is not whsec_ followed by base64"}
		}
		keys = append(keys, key)
	}
	return &Webhook{keys: keys, tolerance: DefaultWebhookTolerance}, nil
}

// WithTolerance returns a copy that accepts a webhook-timestamp up to tolerance from now in either direction.
func (w *Webhook) WithTolerance(tolerance time.Duration) *Webhook {
	copied := *w
	copied.tolerance = tolerance
	return &copied
}

// Verify checks a request's signature and timestamp and returns its event. Pass the raw body, exactly as it arrived:
// a body parsed and encoded again will not verify. Header names are read case-insensitively. Every failure is a
// [*WebhookVerificationError].
func (w *Webhook) Verify(payload []byte, header http.Header) (*WebhookEvent, error) {
	return w.VerifyAt(payload, header, time.Now())
}

// VerifyAt is [Webhook.Verify] as of now, for tests and replays.
func (w *Webhook) VerifyAt(payload []byte, header http.Header, now time.Time) (*WebhookEvent, error) {
	if err := w.VerifySignatureAt(payload, header, now); err != nil {
		return nil, err
	}
	var event WebhookEvent
	if err := json.Unmarshal(payload, &event); err != nil {
		return nil, &WebhookVerificationError{Reason: ErrWebhookInvalidPayload, Err: err}
	}
	return &event, nil
}

// VerifySignature checks the signature and timestamp only, leaving the body unparsed.
func (w *Webhook) VerifySignature(payload []byte, header http.Header) error {
	return w.VerifySignatureAt(payload, header, time.Now())
}

// VerifySignatureAt is [Webhook.VerifySignature] as of now.
func (w *Webhook) VerifySignatureAt(payload []byte, header http.Header, now time.Time) error {
	var values [3]string
	for i, name := range []string{"webhook-id", "webhook-timestamp", "webhook-signature"} {
		value, ok := lookupHeader(header, name)
		if !ok {
			return &WebhookVerificationError{Reason: ErrWebhookMissingHeader, Header: name}
		}
		values[i] = value
	}
	id, timestamp, signatures := values[0], values[1], values[2]
	if err := checkTimestamp(timestamp, w.tolerance, now); err != nil {
		return err
	}

	signed := make([]byte, 0, len(id)+len(timestamp)+len(payload)+2)
	signed = append(signed, id...)
	signed = append(signed, '.')
	signed = append(signed, timestamp...)
	signed = append(signed, '.')
	signed = append(signed, payload...)

	var received [][]byte
	for _, entry := range strings.Fields(signatures) {
		version, value, found := strings.Cut(entry, ",")
		if !found || version != "v1" {
			continue
		}
		if signature, err := base64.StdEncoding.DecodeString(value); err == nil {
			received = append(received, signature)
		}
	}
	for _, key := range w.keys {
		mac := hmac.New(sha256.New, key)
		mac.Write(signed)
		expected := mac.Sum(nil)
		for _, signature := range received {
			if hmac.Equal(signature, expected) {
				return nil
			}
		}
	}
	return &WebhookVerificationError{Reason: ErrWebhookNoMatchingSignature}
}

// VerifyWebhook verifies a request against one or more secrets with the default tolerance and returns its event, as
// [NewWebhook] and [Webhook.Verify] do together.
func VerifyWebhook(payload []byte, header http.Header, secrets ...string) (*WebhookEvent, error) {
	webhook, err := NewWebhook(secrets...)
	if err != nil {
		return nil, err
	}
	return webhook.Verify(payload, header)
}

// checkTimestamp refuses a webhook-timestamp that is not Unix seconds or lies outside tolerance of now.
func checkTimestamp(value string, tolerance time.Duration, now time.Time) error {
	seconds, err := strconv.ParseInt(value, 10, 64)
	if err != nil || seconds < 0 || strings.HasPrefix(value, "+") {
		return &WebhookVerificationError{Reason: ErrWebhookInvalidTimestamp}
	}
	drift := seconds - now.Unix()
	limit := int64(tolerance / time.Second)
	switch {
	case drift < -limit:
		return &WebhookVerificationError{Reason: ErrWebhookTimestampTooOld}
	case drift > limit:
		return &WebhookVerificationError{Reason: ErrWebhookTimestampTooNew}
	}
	return nil
}

// lookupHeader reads a header case-insensitively, also from a map built by hand with lowercase names, joining
// several values with spaces as a signature header split across lines would be.
func lookupHeader(header http.Header, name string) (string, bool) {
	values := header.Values(name)
	if len(values) == 0 {
		for key, v := range header {
			if strings.EqualFold(key, name) {
				values = v
				break
			}
		}
	}
	value := strings.TrimSpace(strings.Join(values, " "))
	return value, value != ""
}
