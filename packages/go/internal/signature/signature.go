// Package signature checks a webhook request by the Standard Webhooks scheme: an HMAC-SHA256 over the request's id,
// timestamp and raw body, under one or more base64 secrets.
package signature

import (
	"crypto/hmac"
	"crypto/sha256"
	"encoding/base64"
	"errors"
	"net/http"
	"strconv"
	"strings"
	"time"
)

const secretPrefix = "whsec_"

// The reasons a request fails verification. A missing header is a [*MissingHeaderError] instead.
var (
	ErrInvalidTimestamp    = errors.New("statscc: the webhook-timestamp header is not a Unix timestamp")
	ErrTimestampTooOld     = errors.New("statscc: the webhook timestamp is too old")
	ErrTimestampTooNew     = errors.New("statscc: the webhook timestamp is in the future")
	ErrNoMatchingSignature = errors.New("statscc: no webhook signature matches the secret")
	ErrMissingHeader       = errors.New("statscc: missing a webhook header")
)

// MissingHeaderError is a request without one of the three webhook headers.
type MissingHeaderError struct {
	// Name is the missing header, such as webhook-id.
	Name string
}

// Error names the missing header.
func (e *MissingHeaderError) Error() string {
	return ErrMissingHeader.Error() + ": " + e.Name
}

// Unwrap returns [ErrMissingHeader].
func (e *MissingHeaderError) Unwrap() error {
	return ErrMissingHeader
}

// ParseSecret decodes a secret, whsec_ followed by base64, the prefix being optional.
func ParseSecret(secret string) ([]byte, error) {
	key, err := base64.StdEncoding.DecodeString(strings.TrimPrefix(strings.TrimSpace(secret), secretPrefix))
	if err != nil || len(key) == 0 {
		return nil, errors.New("a webhook secret is not base64, after an optional whsec_ prefix")
	}

	return key, nil
}

// Verify checks a request's headers, its timestamp against now give or take tolerance, and its signatures against
// every key. It accepts the request when any v1 signature matches any key, compared in constant time, and ignores
// signatures of other versions.
func Verify(keys [][]byte, payload []byte, header http.Header, tolerance time.Duration, now time.Time) error {
	var values [3]string

	for i, name := range []string{"webhook-id", "webhook-timestamp", "webhook-signature"} {
		value, ok := lookupHeader(header, name)
		if !ok {
			return &MissingHeaderError{Name: name}
		}

		values[i] = value
	}

	id, timestamp, signatures := values[0], values[1], values[2]
	if err := checkTimestamp(timestamp, tolerance, now); err != nil {
		return err
	}

	signed := signedContent(id, timestamp, payload)
	received := decodeSignatures(signatures)

	for _, key := range keys {
		mac := hmac.New(sha256.New, key)
		mac.Write(signed)
		expected := mac.Sum(nil)

		for _, signature := range received {
			if hmac.Equal(signature, expected) {
				return nil
			}
		}
	}

	return ErrNoMatchingSignature
}

// lookupHeader reads a header case-insensitively, also from a map built by hand with lowercase names, joining several
// values with spaces as a signature header split across lines would be.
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

// checkTimestamp refuses a webhook-timestamp that is not Unix seconds or lies outside tolerance of now.
func checkTimestamp(value string, tolerance time.Duration, now time.Time) error {
	seconds, err := strconv.ParseInt(value, 10, 64)
	if err != nil || seconds < 0 || strings.HasPrefix(value, "+") {
		return ErrInvalidTimestamp
	}

	drift := seconds - now.Unix()
	limit := int64(tolerance / time.Second)

	switch {
	case drift < -limit:
		return ErrTimestampTooOld
	case drift > limit:
		return ErrTimestampTooNew
	default:
		return nil
	}
}

// signedContent is what a signature covers: the id, the timestamp and the raw body, joined by dots.
func signedContent(id, timestamp string, payload []byte) []byte {
	signed := make([]byte, 0, len(id)+len(timestamp)+len(payload)+2)
	signed = append(signed, id...)
	signed = append(signed, '.')
	signed = append(signed, timestamp...)
	signed = append(signed, '.')

	return append(signed, payload...)
}

// decodeSignatures returns the v1 signatures of a webhook-signature header, a space-separated list of
// <version>,<base64>, skipping any other version and any value that is not base64.
func decodeSignatures(header string) [][]byte {
	var signatures [][]byte

	for _, entry := range strings.Fields(header) {
		version, value, found := strings.Cut(entry, ",")
		if !found || version != "v1" {
			continue
		}

		if signature, err := base64.StdEncoding.DecodeString(value); err == nil {
			signatures = append(signatures, signature)
		}
	}

	return signatures
}
