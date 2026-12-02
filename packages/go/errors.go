package statscc

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"strconv"
	"strings"
	"time"

	"github.com/stats-cc/sdk/packages/go/internal/retry"
)

// The classes of [*APIError], one per status the API answers, matched with [errors.Is]:
//
//	if errors.Is(err, statscc.ErrNotFound) { ... }
//
// ErrValidation also matches ErrBadRequest, and ErrMissingScope also matches ErrPermissionDenied.
var (
	// ErrBadRequest matches a 400: the request was malformed.
	ErrBadRequest = errors.New("statscc: bad request")
	// ErrValidation matches a 400 validation_failure: parameters were rejected, each listed in APIError.Issues.
	ErrValidation = errors.New("statscc: validation failure")
	// ErrAuthentication matches a 401: no key, or a key that is unknown, deleted, expired or suspended.
	ErrAuthentication = errors.New("statscc: authentication failed")
	// ErrPermissionDenied matches a 403, such as application_revoked, ip_not_allowed or profile_not_allowed.
	ErrPermissionDenied = errors.New("statscc: permission denied")
	// ErrMissingScope matches a 403 missing_scope: the application lacks a scope the route needs.
	ErrMissingScope = errors.New("statscc: missing scope")
	// ErrNotFound matches a 404, such as unknown_profile or unknown_webhook.
	ErrNotFound = errors.New("statscc: not found")
	// ErrConflict matches a 409, such as profile_update_too_soon or subscription_limit_reached.
	ErrConflict = errors.New("statscc: conflict")
	// ErrRateLimit matches a 429 rate_limited, returned once retries run out.
	ErrRateLimit = errors.New("statscc: rate limited")
	// ErrQuotaExceeded matches a 429 quota_exceeded, which is never retried.
	ErrQuotaExceeded = errors.New("statscc: quota exceeded")
	// ErrInternalServer matches a 5xx, returned once retries run out.
	ErrInternalServer = errors.New("statscc: internal server error")
	// ErrConnection matches a [*ConnectionError] and a [*TimeoutError]: the request got no response.
	ErrConnection = errors.New("statscc: connection failed")
	// ErrTimeout matches a [*TimeoutError]: an attempt ran past its timeout, and retries ran out.
	ErrTimeout = errors.New("statscc: request timed out")
)

// ErrorKind is the API's stable, machine-readable error code, such as unknown_profile. It is also an error, so
// [errors.Is] matches an [*APIError] by its kind:
//
//	if errors.Is(err, statscc.KindProfileNotAllowed) { ... }
//
// The API may add kinds, so handle an unknown one by its status.
type ErrorKind string

// The kinds the API answers, by status.
const (
	KindValidationFailure ErrorKind = "validation_failure"
	KindMalformedBody     ErrorKind = "malformed_body"
	KindInvalidDateRange  ErrorKind = "invalid_date_range"

	KindUnauthorized ErrorKind = "unauthorized"

	KindApplicationRevoked ErrorKind = "application_revoked"
	KindIPNotAllowed       ErrorKind = "ip_not_allowed"
	KindOriginNotAllowed   ErrorKind = "origin_not_allowed"
	KindMissingScope       ErrorKind = "missing_scope"
	KindProfileNotAllowed  ErrorKind = "profile_not_allowed"

	KindUnknownRoute       ErrorKind = "unknown_route"
	KindUnknownProfile     ErrorKind = "unknown_profile"
	KindHiddenProfile      ErrorKind = "hidden_profile"
	KindUnknownMatch       ErrorKind = "unknown_match"
	KindUnknownSeason      ErrorKind = "unknown_season"
	KindUnknownPlaylist    ErrorKind = "unknown_playlist"
	KindUnknownMode        ErrorKind = "unknown_mode"
	KindUnknownMap         ErrorKind = "unknown_map"
	KindUnknownPlatform    ErrorKind = "unknown_platform"
	KindUnknownRegion      ErrorKind = "unknown_region"
	KindUnknownDatacenter  ErrorKind = "unknown_datacenter"
	KindUnknownLeaderboard ErrorKind = "unknown_leaderboard"
	KindUnknownItem        ErrorKind = "unknown_item"
	KindUnknownWebhook     ErrorKind = "unknown_webhook"

	KindProfileUpdateTooSoon     ErrorKind = "profile_update_too_soon"
	KindSubscriptionLimitReached ErrorKind = "subscription_limit_reached"

	KindPayloadTooLarge ErrorKind = "payload_too_large"

	KindRateLimited   ErrorKind = "rate_limited"
	KindQuotaExceeded ErrorKind = "quota_exceeded"

	KindInternal   ErrorKind = "internal"
	KindTimeout    ErrorKind = "timeout"
	KindOverloaded ErrorKind = "overloaded"
)

// Error returns the kind as the API sent it, so printing an APIError's Kind shows the bare code.
func (k ErrorKind) Error() string {
	return string(k)
}

// APIError is a response outside 2xx: what the API said, and what the response disclosed. Match its class with
// [errors.Is] and a sentinel such as [ErrNotFound], or its kind with an [ErrorKind] such as [KindUnknownProfile], and
// read its fields with [errors.As]:
//
//	var apiErr *statscc.APIError
//	if errors.As(err, &apiErr) {
//		log.Println(apiErr.Status, apiErr.Kind, apiErr.Message, apiErr.RequestID)
//	}
type APIError struct {
	// Status is the HTTP status.
	Status int
	// Kind is the stable machine-readable code to branch on, such as unknown_profile. A body without one gets
	// unauthorized for a 401, rate_limited for a 429, internal for a 5xx and unknown otherwise.
	Kind ErrorKind
	// Message explains the error to a developer. It may change, and is not meant for end users.
	Message string
	// RequestID is the request's id, from the body's request_id, else the x-request-id header. Quote it to support.
	RequestID RequestID
	// Header holds the response headers.
	Header http.Header
	// Body is the raw response body.
	Body []byte
	// RateLimit is the rate-limit state the response disclosed, or nil.
	RateLimit *RateLimit
	// Quota is the quota state the response disclosed, or nil.
	Quota *Quota
	// RetryAfter is how long the API asked to wait, from Retry-After: until the bucket refills for rate_limited, and
	// until the quota window resets for quota_exceeded. Zero when the response sent none.
	RetryAfter time.Duration
	// Issues lists every rejected parameter of a validation_failure, with the path that names it and why.
	Issues []ValidationIssue
}

// newAPIError reads the API's error body, falling back to the status for whatever it leaves out.
func newAPIError(meta *ResponseMeta, body []byte) *APIError {
	var parsed struct {
		Kind      string            `json:"kind"`
		Message   string            `json:"message"`
		RequestID string            `json:"request_id"`
		Issues    []ValidationIssue `json:"issues"`
	}

	isJSON := json.Unmarshal(body, &parsed) == nil
	e := &APIError{
		Status:    meta.Status,
		Kind:      ErrorKind(parsed.Kind),
		Message:   parsed.Message,
		RequestID: RequestID(parsed.RequestID),
		Header:    meta.Header,
		Body:      body,
		RateLimit: meta.RateLimit,
		Quota:     meta.Quota,
		Issues:    parsed.Issues,
	}

	if retryAfter, ok := retry.ParseRetryAfter(meta.Header, time.Now()); ok {
		e.RetryAfter = retryAfter
	}

	if e.Kind == "" {
		e.Kind = fallbackKind(meta.Status)
	}

	if e.Message == "" {
		if text := strings.TrimSpace(string(body)); text != "" && !isJSON {
			e.Message = text
		} else {
			e.Message = fmt.Sprintf("Request failed with status %d", meta.Status)
		}
	}

	if e.RequestID == "" {
		e.RequestID = meta.RequestID
	}

	return e
}

// fallbackKind is the kind of a response whose body names none, such as a proxy's 502 page.
func fallbackKind(status int) ErrorKind {
	switch {
	case status == http.StatusUnauthorized:
		return KindUnauthorized
	case status == http.StatusTooManyRequests:
		return KindRateLimited
	case status >= 500:
		return KindInternal
	default:
		return "unknown"
	}
}

// Error returns the status, kind, message and request id.
func (e *APIError) Error() string {
	text := fmt.Sprintf("statscc: %d %s: %s", e.Status, e.Kind, e.Message)
	if e.RequestID != "" {
		text += " (request id " + string(e.RequestID) + ")"
	}

	return text
}

// Is reports whether target is the error's class, such as [ErrNotFound], or its [ErrorKind].
func (e *APIError) Is(target error) bool {
	if kind, ok := target.(ErrorKind); ok {
		return kind == e.Kind
	}

	switch target {
	case ErrBadRequest:
		return e.Status == http.StatusBadRequest
	case ErrValidation:
		return e.Status == http.StatusBadRequest && e.Kind == KindValidationFailure
	case ErrAuthentication:
		return e.Status == http.StatusUnauthorized
	case ErrPermissionDenied:
		return e.Status == http.StatusForbidden
	case ErrMissingScope:
		return e.Status == http.StatusForbidden && e.Kind == KindMissingScope
	case ErrNotFound:
		return e.Status == http.StatusNotFound
	case ErrConflict:
		return e.Status == http.StatusConflict
	case ErrRateLimit:
		return e.Status == http.StatusTooManyRequests && e.Kind != KindQuotaExceeded
	case ErrQuotaExceeded:
		return e.Status == http.StatusTooManyRequests && e.Kind == KindQuotaExceeded
	case ErrInternalServer:
		return e.Status >= 500
	}

	return false
}

// PathSegment is one segment of a validation issue's path: a key, or an index into a list, as in
// ["body", "handles", 0, "ctHandle"].
type PathSegment struct {
	key     string
	index   int
	isIndex bool
}

// Key returns the segment as a key, and whether it is one.
func (s PathSegment) Key() (string, bool) {
	return s.key, !s.isIndex
}

// Index returns the segment as a list index, and whether it is one.
func (s PathSegment) Index() (int, bool) {
	return s.index, s.isIndex
}

// String returns the key, or the index in decimal.
func (s PathSegment) String() string {
	if s.isIndex {
		return strconv.Itoa(s.index)
	}

	return s.key
}

// MarshalJSON writes a key as a JSON string and an index as a JSON number.
func (s PathSegment) MarshalJSON() ([]byte, error) {
	if s.isIndex {
		return json.Marshal(s.index)
	}

	return json.Marshal(s.key)
}

// UnmarshalJSON reads a JSON string as a key and a JSON number as an index.
func (s *PathSegment) UnmarshalJSON(data []byte) error {
	data = bytes.TrimSpace(data)
	if len(data) > 0 && data[0] == '"' {
		*s = PathSegment{}
		return json.Unmarshal(data, &s.key)
	}

	var index int
	if err := json.Unmarshal(data, &index); err != nil {
		return fmt.Errorf("statscc: a path segment is neither a string nor an integer: %s", data)
	}

	*s = PathSegment{index: index, isIndex: true}
	return nil
}

// ConnectionError is a request that got no response, such as a DNS failure or a dropped connection, once retries
// ran out. It matches [ErrConnection].
type ConnectionError struct {
	// Err is the transport's error.
	Err error
}

// Error returns the transport's error, prefixed.
func (e *ConnectionError) Error() string {
	return "statscc: connection to the API failed: " + e.Err.Error()
}

// Unwrap returns the transport's error.
func (e *ConnectionError) Unwrap() error { return e.Err }

// Is reports whether target is [ErrConnection].
func (e *ConnectionError) Is(target error) bool { return target == ErrConnection }

// TimeoutError is an attempt that ran past its timeout, once retries ran out. It matches [ErrTimeout] and
// [ErrConnection]. A deadline on the call's own context returns that context's error instead.
type TimeoutError struct {
	// Duration is how long the attempt was allowed.
	Duration time.Duration
}

// Error says how long the attempt was allowed.
func (e *TimeoutError) Error() string {
	return fmt.Sprintf("statscc: request timed out after %s", e.Duration)
}

// Is reports whether target is [ErrTimeout] or [ErrConnection].
func (e *TimeoutError) Is(target error) bool { return target == ErrTimeout || target == ErrConnection }

// Timeout reports true, as a [net.Error] does.
func (e *TimeoutError) Timeout() bool { return true }

// DecodeError is a 2xx response whose body is not the JSON the operation documents.
type DecodeError struct {
	// Status is the HTTP status.
	Status int
	// RequestID is the x-request-id the API assigned.
	RequestID RequestID
	// Err is why decoding failed.
	Err error
}

// Error returns the status, request id and why decoding failed.
func (e *DecodeError) Error() string {
	return fmt.Sprintf("statscc: could not decode the %d response (request id %s): %v", e.Status, e.RequestID, e.Err)
}

// Unwrap returns why decoding failed.
func (e *DecodeError) Unwrap() error { return e.Err }

// ConfigError is a misconfigured client or call, such as an invalid base URL, header or webhook secret.
type ConfigError struct {
	// Message says what is wrong.
	Message string
}

// Error says what is wrong.
func (e *ConfigError) Error() string { return "statscc: invalid configuration: " + e.Message }
