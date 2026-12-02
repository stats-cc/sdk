package statscc

import (
	"math"
	"net/http"
	"strconv"
	"strings"
	"time"
)

const (
	initialRetryDelay = 500 * time.Millisecond
	maxBackoff        = 8 * time.Second
)

// isRetryableStatus reports whether a failed response is worth retrying: a 429 other than quota_exceeded, which lasts
// until the quota resets, or any 5xx.
func isRetryableStatus(status int, kind ErrorKind) bool {
	switch {
	case status == http.StatusTooManyRequests:
		return kind != KindQuotaExceeded
	case status >= 500:
		return true
	default:
		return false
	}
}

// retryDelay is the wait before retry number attempt (from 1): Retry-After when the response sent one, otherwise
// exponential backoff from 0.5 s to 8 s, jittered down by up to a quarter. random is in [0, 1). asked reports that the
// server set the wait, the only kind held to the maximum retry delay.
func retryDelay(attempt int, header http.Header, random float64, now time.Time) (delay time.Duration, asked bool) {
	if retryAfter, ok := parseRetryAfter(header, now); ok {
		return retryAfter, true
	}
	backoff := maxBackoff
	if attempt < 6 {
		backoff = min(initialRetryDelay<<max(attempt-1, 0), maxBackoff)
	}
	random = math.Min(math.Max(random, 0), 1)
	return time.Duration(float64(backoff) * (1 - random*0.25)), false
}

// parseRetryAfter reads Retry-After as a number of seconds or an HTTP date, never negative.
func parseRetryAfter(header http.Header, now time.Time) (time.Duration, bool) {
	value := strings.TrimSpace(header.Get("Retry-After"))
	if value == "" {
		return 0, false
	}
	if seconds, err := strconv.ParseFloat(value, 64); err == nil {
		if math.IsNaN(seconds) || math.IsInf(seconds, 0) {
			return 0, false
		}
		if seconds >= float64(math.MaxInt64)/float64(time.Second) {
			return time.Duration(math.MaxInt64), true
		}
		return time.Duration(math.Max(seconds, 0) * float64(time.Second)), true
	}
	date, err := http.ParseTime(value)
	if err != nil {
		return 0, false
	}
	return max(date.Sub(now), 0), true
}
