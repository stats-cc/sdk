package statscc

// Ptr returns a pointer to v, for the optional fields of params structs:
//
//	params := &statscc.GetProfileMatchesParams{Limit: statscc.Ptr[int32](5), Before: statscc.Ptr(matchID)}
func Ptr[T any](v T) *T {
	return &v
}
