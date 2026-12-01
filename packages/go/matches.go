package statscc

import (
	"context"
	"net/http"
)

// MatchesService reads matches. It needs a key with the matches scope.
type MatchesService struct {
	client *Client
}

// Get calls GET /v2/matches/{match_id}: one match with its rounds and every participating profile.
func (s *MatchesService) Get(ctx context.Context, matchID string, opts ...Option) (*MatchDetailsEntity, error) {
	return call[*MatchDetailsEntity](ctx, s.client, get("v2", "matches", matchID), opts)
}

// Batch calls POST /v2/matches/batch: a minimal view of up to 10 matches. It counts once against the quota, whatever
// the number of ids. An application restricted to certain profiles is refused the whole batch when any match has
// none of them.
func (s *MatchesService) Batch(
	ctx context.Context,
	body BatchMatchesBody,
	opts ...Option,
) ([]MinimalMatchEntity, error) {
	req := newRequest(http.MethodPost, "v2", "matches", "batch").withBody(body)
	return call[[]MinimalMatchEntity](ctx, s.client, req, opts)
}

// ListRecent calls GET /v2/matches/recent: the most recent ranked and quick match games. An application restricted
// to certain profiles is refused.
func (s *MatchesService) ListRecent(ctx context.Context, opts ...Option) ([]MatchDetailsEntity, error) {
	return call[[]MatchDetailsEntity](ctx, s.client, get("v2", "matches", "recent"), opts)
}
