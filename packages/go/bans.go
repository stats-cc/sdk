package statscc

import "context"

// BansService reads the bans timeline. It needs a key with the bans scope.
type BansService struct {
	client *Client
}

// GetTimeline calls GET /v2/bans/timeline: ban counts per reason per UTC bucket.
func (s *BansService) GetTimeline(
	ctx context.Context,
	params GetBanTimelineParams,
	opts ...Option,
) (*BanTimelineEntity, error) {
	return call[*BanTimelineEntity](ctx, s.client, get("v2", "bans", "timeline").withParams(&params), opts)
}
