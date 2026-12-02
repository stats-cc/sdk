package statscc

// Ptr returns a pointer to v, for the optional fields of params structs:
//
//	params := &statscc.GetProfileMatchesParams{Playlist: statscc.Ptr("ranked"), Limit: statscc.Ptr[int32](5)}
func Ptr[T any](v T) *T {
	return &v
}
