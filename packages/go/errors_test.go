package statscc_test

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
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
		answer response
		want   []error
	}{
		{captured(t, "invalid-path-parameter"), []error{statscc.ErrBadRequest, statscc.ErrValidation}},
		{apiError(400, "malformed_body", nil), []error{statscc.ErrBadRequest}},
		{captured(t, "unauthorized"), []error{statscc.ErrAuthentication}},
		{captured(t, "missing-scope"), []error{statscc.ErrPermissionDenied, statscc.ErrMissingScope}},
		{apiError(403, "profile_not_allowed", nil), []error{statscc.ErrPermissionDenied}},
		{captured(t, "unknown-profile"), []error{statscc.ErrNotFound}},
		{apiError(404, "unknown_webhook", nil), []error{statscc.ErrNotFound}},
		{apiError(409, "profile_update_too_soon", nil), []error{statscc.ErrConflict}},
		{captured(t, "quota-exceeded"), []error{statscc.ErrQuotaExceeded}},
		{captured(t, "rate-limited"), []error{statscc.ErrRateLimit}},
		{apiError(503, "overloaded", nil), []error{statscc.ErrInternalServer}},
		{apiError(413, "payload_too_large", nil), nil},
	}

	for _, c := range cases {
		var sent struct {
			Kind      string `json:"kind"`
			Message   string `json:"message"`
			RequestID string `json:"request_id"`
		}

		if err := json.Unmarshal([]byte(c.answer.body), &sent); err != nil {
			t.Fatal(err)
		}

		err := callError(t, c.answer)

		for _, class := range classes {
			want := false

			for _, w := range c.want {
				want = want || errors.Is(w, class)
			}

			if errors.Is(err, class) != want {
				t.Errorf("%d %s: errors.Is(%v) = %v", c.answer.status, sent.Kind, class, !want)
			}
		}

		if !errors.Is(err, statscc.ErrorKind(sent.Kind)) {
			t.Errorf("%d %s does not match its kind", c.answer.status, sent.Kind)
		}

		if errors.Is(err, statscc.KindUnknownWrapped) {
			t.Errorf("%d %s matches another kind", c.answer.status, sent.Kind)
		}

		var apiErr *statscc.APIError
		if !errors.As(err, &apiErr) || apiErr.Status != c.answer.status || string(apiErr.Kind) != sent.Kind {
			t.Fatalf("%d %s: %+v", c.answer.status, sent.Kind, apiErr)
		}

		if apiErr.Message != sent.Message || string(apiErr.RequestID) != sent.RequestID || len(apiErr.Body) == 0 {
			t.Errorf("%d %s: %+v", c.answer.status, sent.Kind, apiErr)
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
	wantMessage := "Request failed with status 429"
	if !errors.As(err, &apiErr) || apiErr.Kind != statscc.KindRateLimited || apiErr.Message != wantMessage {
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
	var apiErr *statscc.APIError
	err := callError(t, captured(t, "invalid-path-parameter"))
	if !errors.As(err, &apiErr) || !errors.Is(err, statscc.ErrValidation) || len(apiErr.Issues) != 1 {
		t.Fatalf("got %v", err)
	}

	issue := apiErr.Issues[0]
	if issue.Kind != statscc.ValidationKindInvalidUUID || issue.Message != "Value must be a valid UUID" {
		t.Errorf("issue %+v", issue)
	}

	if key, ok := issue.Path[1].Key(); !ok || key != "profile_id" || issue.Path[0].String() != "path" {
		t.Errorf("path %v", issue.Path)
	}

	err = callError(t, captured(t, "invalid-body-item"))
	if !errors.As(err, &apiErr) || len(apiErr.Issues) != 1 {
		t.Fatalf("got %v", err)
	}

	path := apiErr.Issues[0].Path
	if index, ok := path[2].Index(); !ok || index != 1 || path[1].String() != "profile_ids" {
		t.Errorf("path %v", path)
	}

	if _, ok := path[0].Index(); ok {
		t.Errorf("path %v: a key read as an index", path)
	}
}

func TestFormatsAnAPIError(t *testing.T) {
	err := callError(t, captured(t, "unknown-profile"))
	want := "statscc: 404 unknown_profile: Profile not found (request id req_01m8str603298xp41e15vb6esd)"
	if err.Error() != want {
		t.Errorf("got %q", err.Error())
	}
}

func TestPrintsAKindAsTheAPISentIt(t *testing.T) {
	var apiErr *statscc.APIError
	errors.As(callError(t, captured(t, "unknown-profile")), &apiErr)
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
