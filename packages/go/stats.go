package statscc

import "context"

// StatsService reads site-wide stats. It needs a key with the matches scope.
type StatsService struct {
	client *Client
}

// Get calls GET /v2/stats: how many players stats.cc tracks and how many are playing now, refreshed about every
// minute.
func (s *StatsService) Get(ctx context.Context, opts ...Option) (*StatsEntity, error) {
	return call[*StatsEntity](ctx, s.client, get("v2", "stats"), opts)
}
