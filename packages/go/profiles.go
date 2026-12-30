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
	return call[*FullProfileEntity](ctx, s.client, get("v2", "profiles", profileID).withParams(params), opts)
}

// GetByUsername calls GET /v2/profiles/{platform_slug}/{username}: the full profile by its current username on a
// platform: pc, xbox or playstation. params may be nil.
func (s *ProfilesService) GetByUsername(
	ctx context.Context,
	platform PlatformSlug,
	username string,
	params *GetProfileByUsernameParams,
	opts ...Option,
) (*FullProfileEntity, error) {
	req := get("v2", "profiles", string(platform), username).withParams(params)
	return call[*FullProfileEntity](ctx, s.client, req, opts)
}

// GetByVanity calls GET /v2/profiles/vanity/{name}: the full profile by the vanity name its owner set. params may be
// nil.
func (s *ProfilesService) GetByVanity(
	ctx context.Context,
	name string,
	params *GetProfileByVanityParams,
	opts ...Option,
) (*FullProfileEntity, error) {
	return call[*FullProfileEntity](ctx, s.client, get("v2", "profiles", "vanity", name).withParams(params), opts)
}

// Search calls GET /v2/profiles/search: profiles whose username or a past alias matches. An application restricted
// to certain profiles finds only those.
func (s *ProfilesService) Search(
	ctx context.Context,
	params SearchProfilesParams,
	opts ...Option,
) ([]SearchProfileEntity, error) {
	return call[[]SearchProfileEntity](ctx, s.client, get("v2", "profiles", "search").withParams(&params), opts)
}

// Batch calls POST /v2/profiles/batch: full profiles for up to 10 ids. It counts once against the quota, whatever
// the number of ids.
func (s *ProfilesService) Batch(
	ctx context.Context,
	body BatchProfilesBody,
	opts ...Option,
) ([]FullProfileEntity, error) {
	req := newRequest(http.MethodPost, "v2", "profiles", "batch").withBody(body)
	return call[[]FullProfileEntity](ctx, s.client, req, opts)
}

// GetSummary calls GET /v2/profiles/{profile_id}/summary: totals over a time window. params may be nil.
func (s *ProfilesService) GetSummary(
	ctx context.Context,
	profileID string,
	params *GetProfileSummaryParams,
	opts ...Option,
) (*ProfileSummaryEntity, error) {
	req := get("v2", "profiles", profileID, "summary").withParams(params)
	return call[*ProfileSummaryEntity](ctx, s.client, req, opts)
}

// ListMatches calls GET /v2/profiles/{profile_id}/matches: one page of match history, most recent first. It needs the
// matches scope too. [ProfilesService.ListMatchesAll] walks back through every page. params may be nil.
func (s *ProfilesService) ListMatches(
	ctx context.Context,
	profileID string,
	params *GetProfileMatchesParams,
	opts ...Option,
) ([]ProfileMatchEntity, error) {
	return call[[]ProfileMatchEntity](ctx, s.client, matchesRequest(profileID, params), opts)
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
	return newPager(s.client, matchesRequest(profileID, params), opts, nextMatchesPage, identity[[]ProfileMatchEntity])
}

// ListEncounters calls GET /v2/profiles/{profile_id}/encounters: profiles seen as teammates or opponents. It needs
// the matches scope too. params may be nil.
func (s *ProfilesService) ListEncounters(
	ctx context.Context,
	profileID string,
	params *GetProfileEncountersParams,
	opts ...Option,
) ([]EncounteredProfileEntity, error) {
	req := get("v2", "profiles", profileID, "encounters").withParams(params)
	return call[[]EncounteredProfileEntity](ctx, s.client, req, opts)
}

// ListMaps calls GET /v2/profiles/{profile_id}/maps: the record on each map. params may be nil.
func (s *ProfilesService) ListMaps(
	ctx context.Context,
	profileID string,
	params *GetProfileMapsParams,
	opts ...Option,
) ([]ProfileMapStatsEntity, error) {
	req := get("v2", "profiles", profileID, "maps").withParams(params)
	return call[[]ProfileMapStatsEntity](ctx, s.client, req, opts)
}

// ListOperators calls GET /v2/profiles/{profile_id}/operators: the record on each operator. params may be nil.
func (s *ProfilesService) ListOperators(
	ctx context.Context,
	profileID string,
	params *GetProfileOperatorsParams,
	opts ...Option,
) ([]ProfileOperatorStatsEntity, error) {
	req := get("v2", "profiles", profileID, "operators").withParams(params)
	return call[[]ProfileOperatorStatsEntity](ctx, s.client, req, opts)
}

// ListDatacenters calls GET /v2/profiles/{profile_id}/datacenters: matches played per datacenter in a season. params
// may be nil.
func (s *ProfilesService) ListDatacenters(
	ctx context.Context,
	profileID string,
	params *GetProfileDatacentersParams,
	opts ...Option,
) ([]DatacenterRecordEntity, error) {
	req := get("v2", "profiles", profileID, "datacenters").withParams(params)
	return call[[]DatacenterRecordEntity](ctx, s.client, req, opts)
}

// ListSessions calls GET /v2/profiles/{profile_id}/sessions: a season's ranked play grouped into sessions, Ranked
// Flex unless params.Playlist is ranked-solo. params may be nil.
func (s *ProfilesService) ListSessions(
	ctx context.Context,
	profileID string,
	params *GetProfileSessionsParams,
	opts ...Option,
) ([]ProfileSessionEntity, error) {
	req := get("v2", "profiles", profileID, "sessions").withParams(params)
	return call[[]ProfileSessionEntity](ctx, s.client, req, opts)
}

// GetWrapped calls GET /v2/profiles/{profile_id}/wrapped: the profile's stats.cc Wrapped, its Siege year in review.
// An unlisted, private or removed profile's returns an error matching [ErrNotFound].
func (s *ProfilesService) GetWrapped(ctx context.Context, profileID string, opts ...Option) (*Wrapped, error) {
	return call[*Wrapped](ctx, s.client, get("v2", "profiles", profileID, "wrapped"), opts)
}

// ListWrappedPlatforms calls GET /v2/profiles/{profile_id}/wrapped/platforms: the Wrapped of each platform played under
// the profile's Ubisoft account, most matches first. An unlisted, private or removed profile's returns an error
// matching [ErrNotFound].
func (s *ProfilesService) ListWrappedPlatforms(
	ctx context.Context,
	profileID string,
	opts ...Option,
) (*WrappedPlatformsEntity, error) {
	req := get("v2", "profiles", profileID, "wrapped", "platforms")
	return call[*WrappedPlatformsEntity](ctx, s.client, req, opts)
}

// RequestUpdate calls POST /v2/profiles/{profile_id}/update: it queues a fresh fetch from Ubisoft and a recompute,
// and returns once queued, not once done. It needs the profiles:update scope, and returns an error matching
// [ErrConflict] inside the profile's cooldown.
func (s *ProfilesService) RequestUpdate(ctx context.Context, profileID string, opts ...Option) error {
	return s.client.do(ctx, newRequest(http.MethodPost, "v2", "profiles", profileID, "update"), nil, opts)
}

func matchesRequest(profileID string, params *GetProfileMatchesParams) request {
	return get("v2", "profiles", profileID, "matches").withParams(params)
}

func identity[T any](v T) T {
	return v
}
