package statscc_test

import (
	"encoding/json"
	"io"
	"net/http"
	"net/http/httptest"
	"net/url"
	"os"
	"strings"
	"sync"
	"testing"

	statscc "github.com/stats-cc/sdk/packages/go"
)

// testRequestID is the request_id every apiError body carries.
const testRequestID = "req_01jcq7w8zk5m3n4p6r8t0v2x4z"

// recorded is one request the test server received.
type recorded struct {
	Method string
	Path   string
	Query  url.Values
	Header http.Header
	Body   []byte
}

// server is a test API answering each request with the next response, repeating the last.
type server struct {
	*httptest.Server
	mu        sync.Mutex
	responses []response
	requests  []recorded
}

type response struct {
	status int
	header map[string]string
	body   string
}

func newServer(t *testing.T, responses ...response) *server {
	t.Helper()
	s := &server{responses: responses}
	s.Server = httptest.NewServer(http.HandlerFunc(s.serve))
	t.Cleanup(s.Close)
	return s
}

func (s *server) serve(w http.ResponseWriter, r *http.Request) {
	body, _ := io.ReadAll(r.Body)
	s.mu.Lock()
	s.requests = append(s.requests, recorded{
		Method: r.Method,
		Path:   r.URL.EscapedPath(),
		Query:  r.URL.Query(),
		Header: r.Header.Clone(),
		Body:   body,
	})
	index := min(len(s.requests)-1, len(s.responses)-1)
	answer := response{status: http.StatusNoContent}
	if index >= 0 {
		answer = s.responses[index]
	}
	s.mu.Unlock()
	for name, value := range answer.header {
		w.Header().Set(name, value)
	}
	if answer.body != "" {
		w.Header().Set("Content-Type", "application/json")
	}
	w.WriteHeader(answer.status)
	_, _ = io.WriteString(w, answer.body)
}

func (s *server) received() []recorded {
	s.mu.Lock()
	defer s.mu.Unlock()
	return append([]recorded(nil), s.requests...)
}

// client is a client of the test server, with the test key.
func (s *server) client(opts ...statscc.Option) *statscc.Client {
	return statscc.NewClient("scc_test", append([]statscc.Option{statscc.WithBaseURL(s.URL)}, opts...)...)
}

func jsonResponse(status int, body any) response {
	data, err := json.Marshal(body)
	if err != nil {
		panic(err)
	}
	return response{status: status, body: string(data)}
}

func apiError(status int, kind string, header map[string]string) response {
	r := jsonResponse(status, map[string]any{"kind": kind, "message": "Something happened", "request_id": testRequestID})
	r.header = header
	return r
}

var (
	documentOnce sync.Once
	document     map[string]any
)

// openAPI returns the pinned OpenAPI document.
func openAPI(t *testing.T) map[string]any {
	t.Helper()
	documentOnce.Do(func() {
		text, err := os.ReadFile("../../openapi/siege.json")
		if err != nil {
			panic(err)
		}
		if err := json.Unmarshal(text, &document); err != nil {
			panic(err)
		}
	})
	return document
}

// operation is one route of the document.
type operation struct {
	Method, Path, ID string
	Spec             map[string]any
}

func operations(t *testing.T) []operation {
	t.Helper()
	var out []operation
	for path, item := range openAPI(t)["paths"].(map[string]any) {
		for method, spec := range item.(map[string]any) {
			op := spec.(map[string]any)
			if id, ok := op["operationId"].(string); ok {
				out = append(out, operation{Method: strings.ToUpper(method), Path: path, ID: id, Spec: op})
			}
		}
	}
	return out
}

// exampleResponse is a JSON value shaped like the operation's 200 response, built from the document's examples, or
// nil when the operation answers no body.
func exampleResponse(t *testing.T, operationID string) any {
	t.Helper()
	for _, op := range operations(t) {
		if op.ID != operationID {
			continue
		}
		responses, _ := op.Spec["responses"].(map[string]any)
		ok, _ := responses["200"].(map[string]any)
		content, _ := ok["content"].(map[string]any)
		media, _ := content["application/json"].(map[string]any)
		schema, found := media["schema"].(map[string]any)
		if !found {
			return nil
		}
		return example(t, schema, 0)
	}
	t.Fatalf("no operation %s", operationID)
	return nil
}

// example is an instance of schema, from its example where it has one and synthesized otherwise.
func example(t *testing.T, schema map[string]any, depth int) any {
	t.Helper()
	if depth > 40 {
		t.Fatal("schema recursion too deep")
	}
	if ref, ok := schema["$ref"].(string); ok {
		schemas := openAPI(t)["components"].(map[string]any)["schemas"].(map[string]any)
		target, _ := schemas[strings.TrimPrefix(ref, "#/components/schemas/")].(map[string]any)
		if target == nil {
			return nil
		}
		return example(t, target, depth+1)
	}
	if value, ok := schema["example"]; ok {
		return value
	}
	if parts, ok := schema["allOf"].([]any); ok {
		merged := map[string]any{}
		for _, part := range parts {
			if fields, ok := example(t, part.(map[string]any), depth+1).(map[string]any); ok {
				for key, value := range fields {
					merged[key] = value
				}
			}
		}
		return merged
	}
	for _, key := range []string{"oneOf", "anyOf"} {
		if variants, ok := schema[key].([]any); ok {
			for _, variant := range variants {
				if v := variant.(map[string]any); v["type"] != "null" {
					return example(t, v, depth+1)
				}
			}
			return nil
		}
	}
	if enum, ok := schema["enum"].([]any); ok && len(enum) > 0 {
		return enum[0]
	}
	kind := schema["type"]
	if kinds, ok := kind.([]any); ok {
		for _, k := range kinds {
			if k != "null" {
				kind = k
				break
			}
		}
	}
	switch kind {
	case "object":
		out := map[string]any{}
		if properties, ok := schema["properties"].(map[string]any); ok {
			for name, property := range properties {
				out[name] = example(t, property.(map[string]any), depth+1)
			}
		}
		if additional, ok := schema["additionalProperties"].(map[string]any); ok {
			out["key"] = example(t, additional, depth+1)
		}
		return out
	case "array":
		items, _ := schema["items"].(map[string]any)
		if items == nil {
			return []any{}
		}
		return []any{example(t, items, depth+1)}
	case "string":
		if schema["format"] == "date-time" {
			return "2026-11-12T18:02:44Z"
		}
		return "text"
	case "integer", "number":
		return 1
	case "boolean":
		return true
	}
	return nil
}

func httptestServer(handler http.Handler) *httptest.Server {
	return httptest.NewServer(handler)
}

func jsonEncode(w io.Writer, body any) error {
	return json.NewEncoder(w).Encode(body)
}
