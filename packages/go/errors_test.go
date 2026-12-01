package statscc_test

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"testing"

	statscc "github.com/stats-cc/sdk/packages/go"
)

func callError(t *testing.T, r response) error {
	t.Helper()
	s := newServer(t, r)
	_, err := s.client(statscc.WithMaxRetries(0)).Profiles.Get(context.Background(), testProfile, nil)
	if err == nil {
		t.Fatal("no error")
	}
	return err
}

func TestMatchesEachStatusToItsClass(t *testing.T) {
	classes := []error{
		statscc.ErrBadRequest, statscc.ErrValidation, statscc.ErrAuthentication, statscc.ErrPermissionDenied,
		statscc.ErrMissingScope, statscc.ErrNotFound, statscc.ErrConflict, statscc.ErrRateLimit,
		statscc.ErrQuotaExceeded, statscc.ErrInternalServer,
	}
	cases := []struct {
		status int
		kind   string
		want   []error
	}{
		{400, "validation_failure", []error{statscc.ErrBadRequest, statscc.ErrValidation}},
		{400, "malformed_body", []error{statscc.ErrBadRequest}},
		{401, "unauthorized", []error{statscc.ErrAuthentication}},
		{403, "missing_scope", []error{statscc.ErrPermissionDenied, statscc.ErrMissingScope}},
		{403, "ip_not_allowed", []error{statscc.ErrPermissionDenied}},
		{403, "profile_not_allowed", []error{statscc.ErrPermissionDenied}},
		{404, "unknown_profile", []error{statscc.ErrNotFound}},
		{404, "unknown_webhook", []error{statscc.ErrNotFound}},
		{409, "profile_update_too_soon", []error{statscc.ErrConflict}},
		{429, "quota_exceeded", []error{statscc.ErrQuotaExceeded}},
		{429, "rate_limited", []error{statscc.ErrRateLimit}},
		{503, "overloaded", []error{statscc.ErrInternalServer}},
		{413, "payload_too_large", nil},
	}
	for _, c := range cases {
		err := callError(t, apiError(c.status, c.kind, nil))
		for _, class := range classes {
			want := false
			for _, w := range c.want {
				want = want || errors.Is(w, class)
			}
			if errors.Is(err, class) != want {
				t.Errorf("%d %s: errors.Is(%v) = %v", c.status, c.kind, class, !want)
			}
		}
		if !errors.Is(err, statscc.ErrorKind(c.kind)) {
			t.Errorf("%d %s does not match its kind", c.status, c.kind)
		}
		if errors.Is(err, statscc.KindHiddenProfile) {
			t.Errorf("%d %s matches another kind", c.status, c.kind)
		}
		var apiErr *statscc.APIError
		if !errors.As(err, &apiErr) || apiErr.Status != c.status || string(apiErr.Kind) != c.kind {
			t.Errorf("%d %s: %+v", c.status, c.kind, apiErr)
		}
		if apiErr.Message != "Something happened" || apiErr.RequestID != testRequestID || len(apiErr.Body) == 0 {
			t.Errorf("%d %s: %+v", c.status, c.kind, apiErr)
		}
	}
}

func TestFallsBackWhenTheBodyIsNotTheAPIShape(t *testing.T) {
	err := callError(t, response{status: 502, body: "Bad Gateway"})
	var apiErr *statscc.APIError
	if !errors.As(err, &apiErr) || apiErr.Kind != statscc.KindInternal || apiErr.Message != "Bad Gateway" {
		t.Errorf("got %+v", apiErr)
	}
	err = callError(t, response{status: 429, header: map[string]string{"Retry-After": "120"}})
	if !errors.As(err, &apiErr) || apiErr.Kind != statscc.KindRateLimited || apiErr.Message != "Request failed with status 429" {
		t.Errorf("got %+v", apiErr)
	}
}

func TestPrefersTheBodyRequestIDOverTheHeader(t *testing.T) {
	header := map[string]string{"X-Request-Id": "req_01jcq7w8zk5m3n4p6r8t0v2x4y"}
	var apiErr *statscc.APIError
	errors.As(callError(t, apiError(404, "unknown_profile", header)), &apiErr)
	if apiErr.RequestID != testRequestID {
		t.Errorf("request id %q", apiErr.RequestID)
	}
	r := jsonResponse(404, map[string]any{"kind": "unknown_profile", "message": "Profile not found"})
	r.header = header
	errors.As(callError(t, r), &apiErr)
	if apiErr.RequestID != "req_01jcq7w8zk5m3n4p6r8t0v2x4y" {
		t.Errorf("request id %q", apiErr.RequestID)
	}
}

func TestReadsValidationIssues(t *testing.T) {
	err := callError(t, jsonResponse(http.StatusBadRequest, map[string]any{
		"kind":    "validation_failure",
		"message": "Validation failure",
		"issues": []any{
			map[string]any{"path": []any{"path", "webhook_id"}, "kind": "invalid_id", "message": "Value must be wh_ followed by a 26-character ULID"},
			map[string]any{"path": []any{"body", "profile_ids", 3}, "kind": "too_large", "message": "too big"},
		},
	}))
	var apiErr *statscc.APIError
	if !errors.As(err, &apiErr) || !errors.Is(err, statscc.ErrValidation) || len(apiErr.Issues) != 2 {
		t.Fatalf("got %v", err)
	}
	if apiErr.Issues[0].Kind != statscc.ValidationKindInvalidID {
		t.Errorf("kind %q", apiErr.Issues[0].Kind)
	}
	path := apiErr.Issues[1].Path
	if index, ok := path[2].Index(); !ok || index != 3 || path[1].String() != "profile_ids" {
		t.Errorf("path %v", path)
	}
	if key, ok := path[0].Key(); !ok || key != "body" {
		t.Errorf("path %v", path)
	}
}

func TestFormatsAnAPIError(t *testing.T) {
	err := callError(t, apiError(404, "unknown_profile", nil))
	want := "statscc: 404 unknown_profile: Something happened (request id " + testRequestID + ")"
	if err.Error() != want {
		t.Errorf("got %q", err.Error())
	}
}

func TestPrintsAKindAsTheAPISentIt(t *testing.T) {
	var apiErr *statscc.APIError
	errors.As(callError(t, apiError(404, "unknown_profile", nil)), &apiErr)
	if got := fmt.Sprint(apiErr.Kind); got != "unknown_profile" {
		t.Errorf("got %q", got)
	}
}

func TestAValidationPathKeepsKeysAndIndexesApart(t *testing.T) {
	var path []statscc.PathSegment
	if err := json.Unmarshal([]byte(`["body", "handles", 0, "ctHandle"]`), &path); err != nil {
		t.Fatal(err)
	}
	encoded, err := json.Marshal(path)
	if err != nil || string(encoded) != `["body","handles",0,"ctHandle"]` {
		t.Errorf("round trip %s, %v", encoded, err)
	}
	if err := json.Unmarshal([]byte(`[true]`), &path); err == nil {
		t.Error("a path segment that is neither a key nor an index decoded")
	}
}
