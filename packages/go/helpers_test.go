package statscc_test

import (
	"encoding/json"
	"io"
	"maps"
	"net/http"
	"net/http/httptest"
	"net/url"
	"os"
	"strconv"
	"strings"
	"sync"
	"testing"
	"time"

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

// documented answers 200 with the document's example response for the operation.
func documented(t *testing.T, operationID string) response {
	t.Helper()
	return jsonResponse(http.StatusOK, exampleResponse(t, operationID))
}

// captured is a real API response, recorded in testdata/responses/<name>.json.
func captured(t *testing.T, name string) response {
	t.Helper()
	text, err := os.ReadFile("testdata/responses/" + name + ".json")
	if err != nil {
		t.Fatal(err)
	}

	var recording struct {
		Status  int               `json:"status"`
		Headers map[string]string `json:"headers"`
		Body    json.RawMessage   `json:"body"`
	}

	if err := json.Unmarshal(text, &recording); err != nil {
		t.Fatal(err)
	}

	return response{status: recording.Status, header: recording.Headers, body: string(recording.Body)}
}

// webhookBody is a body the stats.cc webhooks service's own tests pin, from testdata/webhooks/<name>.json.
func webhookBody(t *testing.T, name string) []byte {
	t.Helper()
	body, err := os.ReadFile("testdata/webhooks/" + name + ".json")
	if err != nil {
		t.Fatal(err)
	}

	return body
}

// capturedDelivery is a request the webhooks service delivered, with the signing secret of the endpoint it went to.
type capturedDelivery struct {
	Secret   string
	Header   http.Header
	Body     string
	SignedAt time.Time
}

// delivery is a delivery captured from the webhooks service, from testdata/webhooks/delivery-<event>.json.
func delivery(t *testing.T, event string) capturedDelivery {
	t.Helper()
	text, err := os.ReadFile("testdata/webhooks/delivery-" + event + ".json")
	if err != nil {
		t.Fatal(err)
	}

	var recording struct {
		Secret  string            `json:"secret"`
		Headers map[string]string `json:"headers"`
		Body    string            `json:"body"`
	}

	if err := json.Unmarshal(text, &recording); err != nil {
		t.Fatal(err)
	}

	header := http.Header{}

	for name, value := range recording.Headers {
		header.Set(name, value)
	}

	signed, err := strconv.ParseInt(header.Get("webhook-timestamp"), 10, 64)
	if err != nil {
		t.Fatal(err)
	}

	return capturedDelivery{
		Secret:   recording.Secret,
		Header:   header,
		Body:     recording.Body,
		SignedAt: time.Unix(signed, 0),
	}
}

// apiError is an error in the API's shape, for a status the test API cannot be made to answer, such as a 5xx. Every
// status it can answer has a captured response.
func apiError(status int, kind string, header map[string]string) response {
	body := map[string]any{"kind": kind, "message": "Something happened", "request_id": testRequestID}
	r := jsonResponse(status, body)
	r.header = header
	return r
}

// readDocument reads the pinned OpenAPI document once for every test.
var readDocument = sync.OnceValues(func() (map[string]any, error) {
	text, err := os.ReadFile("../../openapi/siege.json")
	if err != nil {
		return nil, err
	}

	var document map[string]any
	return document, json.Unmarshal(text, &document)
})

// openAPI returns the pinned OpenAPI document.
func openAPI(t *testing.T) map[string]any {
	t.Helper()
	document, err := readDocument()
	if err != nil {
		t.Fatal(err)
	}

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
				maps.Copy(merged, fields)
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
