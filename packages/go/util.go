package statscc

import "context"

// Ptr returns a pointer to v, for the optional fields of params structs:
//
//	params := &statscc.GetProfileMatchesParams{Playlist: statscc.Ptr("ranked"), Limit: statscc.Ptr[int32](5)}
func Ptr[T any](v T) *T {
	return &v
}

// getJSON sends a GET with params as its query and decodes the body into a new T.
func getJSON[T any](ctx context.Context, c *Client, req request, params any, opts []Option) (*T, error) {
	req, err := req.withParams(params)
	if err != nil {
		return nil, err
	}
	var out T
	if err := c.do(ctx, req, &out, opts); err != nil {
		return nil, err
	}
	return &out, nil
}

// getList sends a GET with params as its query and decodes the body into a slice.
func getList[T any](ctx context.Context, c *Client, req request, params any, opts []Option) ([]T, error) {
	req, err := req.withParams(params)
	if err != nil {
		return nil, err
	}
	var out []T
	if err := c.do(ctx, req, &out, opts); err != nil {
		return nil, err
	}
	return out, nil
}
