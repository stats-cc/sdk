package statscc

import (
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"time"

	"github.com/stats-cc/sdk/packages/go/internal/signature"
)

// DefaultWebhookTolerance is how far a webhook-timestamp may be from now, in either direction, unless set otherwise.
const DefaultWebhookTolerance = 5 * time.Minute

// The reasons a webhook request fails verification, matched with [errors.Is] on a [*WebhookVerificationError].
var (
	// ErrWebhookMissingHeader means the request lacks webhook-id, webhook-timestamp or webhook-signature.
	ErrWebhookMissingHeader = signature.ErrMissingHeader
	// ErrWebhookInvalidTimestamp means webhook-timestamp is not a Unix timestamp in seconds.
	ErrWebhookInvalidTimestamp = signature.ErrInvalidTimestamp
	// ErrWebhookTimestampTooOld means the timestamp is older than the tolerance allows.
	ErrWebhookTimestampTooOld = signature.ErrTimestampTooOld
	// ErrWebhookTimestampTooNew means the timestamp is further in the future than the tolerance allows.
	ErrWebhookTimestampTooNew = signature.ErrTimestampTooNew
	// ErrWebhookNoMatchingSignature means no v1 signature matches any secret.
	ErrWebhookNoMatchingSignature = signature.ErrNoMatchingSignature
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
		key, err := signature.ParseSecret(secret)
		if err != nil {
			return nil, &ConfigError{Message: err.Error()}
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
	err := signature.Verify(w.keys, payload, header, w.tolerance, now)
	if err == nil {
		return nil
	}

	var missing *signature.MissingHeaderError
	if errors.As(err, &missing) {
		return &WebhookVerificationError{Reason: ErrWebhookMissingHeader, Header: missing.Name}
	}

	return &WebhookVerificationError{Reason: err}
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
