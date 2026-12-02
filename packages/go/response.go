package statscc

import (
	"net/http"
	"strconv"
	"strings"
	"time"
)

// RateLimit is the application's rate bucket, from the RateLimit-* headers.
type RateLimit struct {
	// Limit is how many requests a full bucket holds.
	Limit int64
	// Remaining is how many requests are left in the bucket.
	Remaining int64
	// Reset is how long until the bucket is full again.
	Reset time.Duration
}

// Quota is the quota window closest to running out, from the x-quota-* headers.
type Quota struct {
	// Limit is how many requests the window allows.
	Limit int64
	// Remaining is how many requests are left in the window.
	Remaining int64
	// ResetAt is when the window resets.
	ResetAt time.Time
}

// ResponseMeta is what a response said beyond its body.
type ResponseMeta struct {
	// Status is the HTTP status.
	Status int
	// Header holds the response headers.
	Header http.Header
	// RequestID is the x-request-id the API assigned, for support requests. Empty when the response carried none.
	RequestID RequestID
	// RateLimit is the rate-limit state, sent to requests made with an API key, or nil.
	RateLimit *RateLimit
	// Quota is the quota state, sent to requests made with an API key, or nil.
	Quota *Quota
}

func newResponseMeta(status int, header http.Header) *ResponseMeta {
	return &ResponseMeta{
		Status:    status,
		Header:    header,
		RequestID: RequestID(headerValue(header, "x-request-id")),
		RateLimit: readRateLimit(header),
		Quota:     readQuota(header),
	}
}

func readRateLimit(header http.Header) *RateLimit {
	limit, ok1 := headerInt(header, "ratelimit-limit")
	remaining, ok2 := headerInt(header, "ratelimit-remaining")
	reset, ok3 := headerInt(header, "ratelimit-reset")
	if !ok1 || !ok2 || !ok3 {
		return nil
	}

	return &RateLimit{Limit: limit, Remaining: remaining, Reset: time.Duration(reset) * time.Second}
}

func readQuota(header http.Header) *Quota {
	limit, ok1 := headerInt(header, "x-quota-limit")
	remaining, ok2 := headerInt(header, "x-quota-remaining")
	reset, ok3 := headerInt(header, "x-quota-reset")
	if !ok1 || !ok2 || !ok3 {
		return nil
	}

	return &Quota{Limit: limit, Remaining: remaining, ResetAt: time.Unix(reset, 0).UTC()}
}

func headerValue(header http.Header, name string) string {
	return strings.TrimSpace(header.Get(name))
}

func headerInt(header http.Header, name string) (int64, bool) {
	value, err := strconv.ParseInt(headerValue(header, name), 10, 64)
	return value, err == nil && value >= 0
}
