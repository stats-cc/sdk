package statscc

import (
	"net/url"
	"reflect"
	"testing"
	"time"
)

func TestEncodesQueriesLikeTheOtherSDKs(t *testing.T) {
	items := &SearchItemsParams{
		Name:    Ptr("black ice"),
		Tags:    []string{"Y8S3,Y8S4", "rarity_legendary"},
		Sort:    Ptr(SearchItemsParamsSort("name")),
		PerPage: Ptr[int32](2),
	}
	start := time.Date(2026, 11, 1, 12, 0, 0, 0, time.FixedZone("CET", 3600))
	cases := []struct {
		name   string
		params queryParams
		want   url.Values
	}{
		{
			name:   "a slice repeats its parameter once per item, and an unset pointer is left out",
			params: items,
			want: url.Values{
				"name":     {"black ice"},
				"tags":     {"Y8S3,Y8S4", "rarity_legendary"},
				"sort":     {"name"},
				"per_page": {"2"},
			},
		},
		{
			name:   "a time is sent in RFC 3339 with its offset",
			params: &GetProfileSummaryParams{StartDate: &start},
			want:   url.Values{"start_date": {"2026-11-01T12:00:00+01:00"}},
		},
		{
			name:   "a bool is sent as true or false",
			params: &GetProfileParams{IncrementViews: Ptr(false)},
			want:   url.Values{"increment_views": {"false"}},
		},
		{
			name:   "a required parameter is sent even when empty",
			params: &GetBanTimelineParams{},
			want:   url.Values{"interval": {""}},
		},
		{
			name:   "nil params send no query",
			params: (*SearchItemsParams)(nil),
			want:   url.Values{},
		},
	}
	for _, c := range cases {
		if got := c.params.query(); !reflect.DeepEqual(got, c.want) {
			t.Errorf("%s: got %v, want %v", c.name, got, c.want)
		}
	}
}

func TestSettingAQueryValueLeavesTheOriginalRequestAlone(t *testing.T) {
	first := get("v2", "items").withParams(&SearchItemsParams{Name: Ptr("black ice")})
	second := first.withQueryValue("page", "2")
	if first.query.Has("page") || second.query.Get("page") != "2" || second.query.Get("name") != "black ice" {
		t.Errorf("first %v, second %v", first.query, second.query)
	}
}

func TestEncodesPathSegments(t *testing.T) {
	got, err := buildURL("https://api.stats.cc/siege/", get("v2", "profiles", "pc", "Some Name/1"))
	if err != nil {
		t.Fatal(err)
	}
	if got != "https://api.stats.cc/siege/v2/profiles/pc/Some%20Name%2F1" {
		t.Errorf("got %s", got)
	}
}
