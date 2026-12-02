package statscc

import (
	"context"
	"iter"
)

// LeaderboardsService reads leaderboards. It needs a key with the leaderboards scope.
//
// Each Get method answers one page. Its All form iterates every entry across pages, and its Pager form walks them a
// page at a time.
type LeaderboardsService struct {
	client *Client
}

// LeaderboardPager walks a leaderboard a page at a time.
type LeaderboardPager = Pager[*LeaderboardEntity, LeaderboardEntryEntity]

// GetRanked calls GET /v2/leaderboards/ranked: the ranked board for a stat, platform and season.
func (s *LeaderboardsService) GetRanked(
	ctx context.Context,
	params GetRankedLeaderboardParams,
	opts ...Option,
) (*LeaderboardEntity, error) {
	return s.GetRankedPager(params, opts...).NextPage(ctx)
}

// GetRankedAll iterates every entry of the ranked board, page by page.
func (s *LeaderboardsService) GetRankedAll(
	ctx context.Context,
	params GetRankedLeaderboardParams,
	opts ...Option,
) iter.Seq2[LeaderboardEntryEntity, error] {
	return iterate(ctx, s.GetRankedPager(params, opts...))
}

// GetRankedPager walks the ranked board a page at a time.
func (s *LeaderboardsService) GetRankedPager(params GetRankedLeaderboardParams, opts ...Option) *LeaderboardPager {
	return s.pager(get("v2", "leaderboards", "ranked").withParams(&params), opts)
}

// GetStandard calls GET /v2/leaderboards/standard: the standard board for a stat, platform and season.
func (s *LeaderboardsService) GetStandard(
	ctx context.Context,
	params GetStandardLeaderboardParams,
	opts ...Option,
) (*LeaderboardEntity, error) {
	return s.GetStandardPager(params, opts...).NextPage(ctx)
}

// GetStandardAll iterates every entry of the standard board, page by page.
func (s *LeaderboardsService) GetStandardAll(
	ctx context.Context,
	params GetStandardLeaderboardParams,
	opts ...Option,
) iter.Seq2[LeaderboardEntryEntity, error] {
	return iterate(ctx, s.GetStandardPager(params, opts...))
}

// GetStandardPager walks the standard board a page at a time.
func (s *LeaderboardsService) GetStandardPager(
	params GetStandardLeaderboardParams,
	opts ...Option,
) *LeaderboardPager {
	return s.pager(get("v2", "leaderboards", "standard").withParams(&params), opts)
}

// GetLevel calls GET /v2/leaderboards/level: profiles by level on a platform, across every season.
func (s *LeaderboardsService) GetLevel(
	ctx context.Context,
	params GetLevelLeaderboardParams,
	opts ...Option,
) (*LeaderboardEntity, error) {
	return s.GetLevelPager(params, opts...).NextPage(ctx)
}

// GetLevelAll iterates every entry of the level board, page by page.
func (s *LeaderboardsService) GetLevelAll(
	ctx context.Context,
	params GetLevelLeaderboardParams,
	opts ...Option,
) iter.Seq2[LeaderboardEntryEntity, error] {
	return iterate(ctx, s.GetLevelPager(params, opts...))
}

// GetLevelPager walks the level board a page at a time.
func (s *LeaderboardsService) GetLevelPager(params GetLevelLeaderboardParams, opts ...Option) *LeaderboardPager {
	return s.pager(get("v2", "leaderboards", "level").withParams(&params), opts)
}

// GetMode calls GET /v2/leaderboards/modes/{mode}: a mode's board for a stat, platform and season.
func (s *LeaderboardsService) GetMode(
	ctx context.Context,
	mode ModeSlug,
	params GetModeLeaderboardParams,
	opts ...Option,
) (*LeaderboardEntity, error) {
	return s.GetModePager(mode, params, opts...).NextPage(ctx)
}

// GetModeAll iterates every entry of a mode's board, page by page.
func (s *LeaderboardsService) GetModeAll(
	ctx context.Context,
	mode ModeSlug,
	params GetModeLeaderboardParams,
	opts ...Option,
) iter.Seq2[LeaderboardEntryEntity, error] {
	return iterate(ctx, s.GetModePager(mode, params, opts...))
}

// GetModePager walks a mode's board a page at a time.
func (s *LeaderboardsService) GetModePager(
	mode ModeSlug,
	params GetModeLeaderboardParams,
	opts ...Option,
) *LeaderboardPager {
	return s.pager(get("v2", "leaderboards", "modes", string(mode)).withParams(&params), opts)
}

// GetPlaylist calls GET /v2/leaderboards/playlists/{playlist}: a playlist's board for a stat, platform, region and
// season.
func (s *LeaderboardsService) GetPlaylist(
	ctx context.Context,
	playlist PlaylistSlug,
	params GetPlaylistLeaderboardParams,
	opts ...Option,
) (*LeaderboardEntity, error) {
	return s.GetPlaylistPager(playlist, params, opts...).NextPage(ctx)
}

// GetPlaylistAll iterates every entry of a playlist's board, page by page.
func (s *LeaderboardsService) GetPlaylistAll(
	ctx context.Context,
	playlist PlaylistSlug,
	params GetPlaylistLeaderboardParams,
	opts ...Option,
) iter.Seq2[LeaderboardEntryEntity, error] {
	return iterate(ctx, s.GetPlaylistPager(playlist, params, opts...))
}

// GetPlaylistPager walks a playlist's board a page at a time.
func (s *LeaderboardsService) GetPlaylistPager(
	playlist PlaylistSlug,
	params GetPlaylistLeaderboardParams,
	opts ...Option,
) *LeaderboardPager {
	return s.pager(get("v2", "leaderboards", "playlists", string(playlist)).withParams(&params), opts)
}

func (s *LeaderboardsService) pager(req request, opts []Option) *LeaderboardPager {
	return newPager(s.client, req, opts, nextLeaderboardPage, leaderboardEntries)
}

func nextLeaderboardPage(page *LeaderboardEntity, req request) (request, bool) {
	if page == nil {
		return req, false
	}

	return nextPageNumber(page.Pagination, req)
}

func leaderboardEntries(page *LeaderboardEntity) []LeaderboardEntryEntity {
	if page == nil {
		return nil
	}

	return page.Entries
}
