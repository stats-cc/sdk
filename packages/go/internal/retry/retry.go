// Package retry decides whether a failed request is retried and how long to wait first.
package retry

import (
	"context"
	"math"
	"net/http"
	"strconv"
	"strings"
	"time"
)

const (
	initialDelay = 500 * time.Millisecond
	maxBackoff   = 8 * time.Second
)

// Retryable reports whether a response that failed with status is worth retrying: a 429 other than
// quota_exceeded, which lasts until the quota resets, or any 5xx.
func Retryable(status int, quotaExceeded bool) bool {
	switch {
	case status == http.StatusTooManyRequests:
		return !quotaExceeded
	case status >= 500:
		return true
	default:
		return false
	}
}

// Delay is the wait before retry number attempt, counted from 1: Retry-After when the response sent one, otherwise
// exponential backoff from 0.5 s to 8 s, jittered down by up to a quarter. random is in [0, 1). asked reports that the
// server set the wait, the only kind held to the client's maximum retry delay.
func Delay(attempt int, header http.Header, random float64, now time.Time) (delay time.Duration, asked bool) {
	if retryAfter, ok := ParseRetryAfter(header, now); ok {
		return retryAfter, true
	}

	backoff := maxBackoff
	if attempt < 6 {
		backoff = min(initialDelay<<max(attempt-1, 0), maxBackoff)
	}

	random = math.Min(math.Max(random, 0), 1)

	return time.Duration(float64(backoff) * (1 - random*0.25)), false
}

// ParseRetryAfter reads Retry-After as a number of seconds or an HTTP date, never negative.
func ParseRetryAfter(header http.Header, now time.Time) (time.Duration, bool) {
	value := strings.TrimSpace(header.Get("Retry-After"))
	if value == "" {
		return 0, false
	}

	if seconds, err := strconv.ParseFloat(value, 64); err == nil {
		return fromSeconds(seconds)
	}

	date, err := http.ParseTime(value)
	if err != nil {
		return 0, false
	}

	return max(date.Sub(now), 0), true
}

// fromSeconds converts a Retry-After in seconds, refusing NaN and infinity and saturating a value past the largest
// duration.
func fromSeconds(seconds float64) (time.Duration, bool) {
	switch {
	case math.IsNaN(seconds) || math.IsInf(seconds, 0):
		return 0, false
	case seconds >= float64(math.MaxInt64)/float64(time.Second):
		return time.Duration(math.MaxInt64), true
	default:
		return time.Duration(math.Max(seconds, 0) * float64(time.Second)), true
	}
}

// Wait waits for delay, or returns the context's error as soon as it ends.
func Wait(ctx context.Context, delay time.Duration) error {
	timer := time.NewTimer(delay)
	defer timer.Stop()

	select {
	case <-ctx.Done():
		return ctx.Err()
	case <-timer.C:
		return nil
	}
}
