package statscc

import (
	"bytes"
	"encoding/json"
	"fmt"
	"strconv"
)

// PathSegment is one segment of a validation issue's path: a key, or an index into a list, as in
// ["body", "handles", 0, "ctHandle"].
type PathSegment struct {
	key     string
	index   int
	isIndex bool
}

// Key returns the segment as a key, and whether it is one.
func (s PathSegment) Key() (string, bool) {
	return s.key, !s.isIndex
}

// Index returns the segment as a list index, and whether it is one.
func (s PathSegment) Index() (int, bool) {
	return s.index, s.isIndex
}

// String returns the key, or the index in decimal.
func (s PathSegment) String() string {
	if s.isIndex {
		return strconv.Itoa(s.index)
	}

	return s.key
}

// MarshalJSON writes a key as a JSON string and an index as a JSON number.
func (s PathSegment) MarshalJSON() ([]byte, error) {
	if s.isIndex {
		return json.Marshal(s.index)
	}

	return json.Marshal(s.key)
}

// UnmarshalJSON reads a JSON string as a key and a JSON number as an index.
func (s *PathSegment) UnmarshalJSON(data []byte) error {
	data = bytes.TrimSpace(data)
	if len(data) > 0 && data[0] == '"' {
		*s = PathSegment{}
		return json.Unmarshal(data, &s.key)
	}

	var index int
	if err := json.Unmarshal(data, &index); err != nil {
		return fmt.Errorf("statscc: a path segment is neither a string nor an integer: %s", data)
	}

	*s = PathSegment{index: index, isIndex: true}
	return nil
}
