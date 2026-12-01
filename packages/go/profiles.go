package statscc

import (
	"context"
	"iter"
	"net/http"
)

// ProfilesService looks profiles up and reads each profile's stats and history. It needs a key with the profiles
// scope.
type ProfilesService struct {
	client *Client
}

// Get calls GET /v2/profiles/{profile_id}: the full profile. params may be nil.
func (s *ProfilesService) Get(
	ctx context.Context,
	profileID string,
	params *GetProfileParams,
	opts ...Option,
) (*FullProfileEntity, error) {
	return getJSON[FullProfileEntity](ctx, s.client, get("v2", "profiles", profileID), params, opts)
}

// GetByUsername calls GET /v2/profiles/{platform_slug}/{username}: the full profile by its current username on a
// platform, a slug from platforms in GET /v2/config: pc, xbox or playstation. params may be nil.
func (s *ProfilesService) GetByUsername(
	ctx context.Context,
	platform, username string,
	params *GetProfileByUsernameParams,
	opts ...Option,
) (*FullProfileEntity, error) {
	return getJSON[FullProfileEntity](ctx, s.client, get("v2", "profiles", platform, username), params, opts)
}

// GetByVanity calls GET /v2/profiles/vanity/{name}: the full profile by the vanity name its owner set. params may be
// nil.
func (s *ProfilesService) GetByVanity(
	ctx context.Context,
	name string,
	params *GetProfileByVanityParams,
	opts ...Option,
) (*FullProfileEntity, error) {
	return getJSON[FullProfileEntity](ctx, s.client, get("v2", "profiles", "vanity", name), params, opts)
}

// Search calls GET /v2/profiles/search: profiles whose username or a past alias matches. An application restricted
// to certain profiles finds only those.
func (s *ProfilesService) Search(
	ctx context.Context,
	params SearchProfilesParams,
	opts ...Option,
) ([]SearchProfileEntity, error) {
	return getList[SearchProfileEntity](ctx, s.client, get("v2", "profiles", "search"), params, opts)
}

// Batch calls POST /v2/profiles/batch: full profiles for up to 10 ids. It counts once against the quota, whatever
// the number of ids.
func (s *ProfilesService) Batch(
	ctx context.Context,
	body BatchProfilesBody,
	opts ...Option,
) ([]FullProfileEntity, error) {
	var out []FullProfileEntity
	req := request{method: http.MethodPost, path: []string{"v2", "profiles", "batch"}, body: body}
	if err := s.client.do(ctx, req, &out, opts); err != nil {
		return nil, err
	}
	return out, nil
}

// GetSummary calls GET /v2/profiles/{profile_id}/summary: totals over a time window. params may be nil.
func (s *ProfilesService) GetSummary(
	ctx context.Context,
	profileID string,
	params *GetProfileSummaryParams,
	opts ...Option,
) (*ProfileSummaryEntity, error) {
	return getJSON[ProfileSummaryEntity](ctx, s.client, get("v2", "profiles", profileID, "summary"), params, opts)
}

// ListMatches calls GET /v2/profiles/{profile_id}/matches: one page of match history, most recent first. It needs the
// matches scope too. [ProfilesService.ListMatchesAll] walks back through every page. params may be nil.
func (s *ProfilesService) ListMatches(
	ctx context.Context,
	profileID string,
	params *GetProfileMatchesParams,
	opts ...Option,
) ([]ProfileMatchEntity, error) {
	return getList[ProfileMatchEntity](ctx, s.client, matchesPath(profileID), params, opts)
}

// ListMatchesAll iterates a profile's whole match history, most recent first, passing the last match's id as before
// until a page comes back shorter than limit, 20 by default. It stops at the first error, which it yields.
func (s *ProfilesService) ListMatchesAll(
	ctx context.Context,
	profileID string,
	params *GetProfileMatchesParams,
	opts ...Option,
) iter.Seq2[ProfileMatchEntity, error] {
	return iterate(ctx, s.ListMatchesPager(profileID, params, opts...))
}

// ListMatchesPager walks a profile's match history a page at a time.
func (s *ProfilesService) ListMatchesPager(
	profileID string,
	params *GetProfileMatchesParams,
	opts ...Option,
) *Pager[[]ProfileMatchEntity, ProfileMatchEntity] {
	req, err := matchesPath(profileID).withParams(params)
	return newPager(s.client, req, err, opts, nextMatchesPage, identity[[]ProfileMatchEntity])
}

// ListEncounters calls GET /v2/profiles/{profile_id}/encounters: profiles seen as teammates or opponents. It needs
// the matches scope too. params may be nil.
func (s *ProfilesService) ListEncounters(
	ctx context.Context,
	profileID string,
	params *GetProfileEncountersParams,
	opts ...Option,
) ([]EncounteredProfileEntity, error) {
	req := get("v2", "profiles", profileID, "encounters")
	return getList[EncounteredProfileEntity](ctx, s.client, req, params, opts)
}

// ListMaps calls GET /v2/profiles/{profile_id}/maps: the record on each map. params may be nil.
func (s *ProfilesService) ListMaps(
	ctx context.Context,
	profileID string,
	params *GetProfileMapsParams,
	opts ...Option,
) ([]ProfileMapStatsEntity, error) {
	return getList[ProfileMapStatsEntity](ctx, s.client, get("v2", "profiles", profileID, "maps"), params, opts)
}

// ListOperators calls GET /v2/profiles/{profile_id}/operators: the record on each operator. params may be nil.
func (s *ProfilesService) ListOperators(
	ctx context.Context,
	profileID string,
	params *GetProfileOperatorsParams,
	opts ...Option,
) ([]ProfileOperatorStatsEntity, error) {
	req := get("v2", "profiles", profileID, "operators")
	return getList[ProfileOperatorStatsEntity](ctx, s.client, req, params, opts)
}

// ListDatacenters calls GET /v2/profiles/{profile_id}/datacenters: matches played per datacenter in a season. params
// may be nil.
func (s *ProfilesService) ListDatacenters(
	ctx context.Context,
	profileID string,
	params *GetProfileDatacentersParams,
	opts ...Option,
) ([]DatacenterRecordEntity, error) {
	req := get("v2", "profiles", profileID, "datacenters")
	return getList[DatacenterRecordEntity](ctx, s.client, req, params, opts)
}

// ListSessions calls GET /v2/profiles/{profile_id}/sessions: this season's ranked play grouped into sessions.
func (s *ProfilesService) ListSessions(
	ctx context.Context,
	profileID string,
	opts ...Option,
) ([]RankedSeasonSessionEntity, error) {
	return getList[RankedSeasonSessionEntity](ctx, s.client, get("v2", "profiles", profileID, "sessions"), nil, opts)
}

// RequestUpdate calls POST /v2/profiles/{profile_id}/update: it queues a fresh fetch from Ubisoft and a recompute,
// and returns once queued, not once done. It needs the profiles:update scope, and returns an error matching
// [ErrConflict] inside the profile's cooldown.
func (s *ProfilesService) RequestUpdate(ctx context.Context, profileID string, opts ...Option) error {
	req := request{method: http.MethodPost, path: []string{"v2", "profiles", profileID, "update"}}
	return s.client.do(ctx, req, nil, opts)
}

func matchesPath(profileID string) request {
	return get("v2", "profiles", profileID, "matches")
}

func identity[T any](v T) T {
	return v
}
