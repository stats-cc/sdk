package statscc

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"maps"
	"math/rand/v2"
	"net/http"
	"net/url"
	"strings"
	"time"
)

// request is one API call before it is sent.
type request struct {
	method string
	path   []string
	query  url.Values
	header http.Header
	body   any
}

// queryParams is a generated <Operation>Params struct, which encodes itself. A nil pointer to one encodes nothing.
type queryParams interface {
	query() url.Values
}

// reply is a response read in full.
type reply struct {
	status int
	header http.Header
	body   []byte
}

func newRequest(method string, path ...string) request {
	return request{method: method, path: path}
}

func get(path ...string) request {
	return newRequest(http.MethodGet, path...)
}

func (r request) withParams(params queryParams) request {
	r.query = params.query()
	return r
}

// withQueryValue returns a copy of the request with one query parameter set, leaving the original's query untouched.
func (r request) withQueryValue(name, value string) request {
	query := maps.Clone(r.query)
	if query == nil {
		query = url.Values{}
	}
	query.Set(name, value)
	r.query = query
	return r
}

func (r request) withBody(body any) request {
	r.body = body
	return r
}

// call sends a request and decodes its body into a new T, returning T's zero value with the error.
func call[T any](ctx context.Context, c *Client, req request, opts []Option) (T, error) {
	var out T
	if err := c.do(ctx, req, &out, opts); err != nil {
		var zero T
		return zero, err
	}
	return out, nil
}

// do sends a request with retries and decodes a 2xx body into out, which may be nil to discard it.
func (c *Client) do(ctx context.Context, req request, out any, opts []Option) error {
	s := c.settings.with(opts)
	endpoint, err := buildURL(s.baseURL, req)
	if err != nil {
		return err
	}
	header, err := buildHeader(s, req)
	if err != nil {
		return err
	}
	var payload []byte
	if req.body != nil {
		if payload, err = json.Marshal(req.body); err != nil {
			return &ConfigError{Message: fmt.Sprintf("could not encode the body: %v", err)}
		}
	}

	for attempt := 1; ; attempt++ {
		r, err := c.attempt(ctx, s, req.method, endpoint, header, payload)
		var delay time.Duration
		if err != nil {
			if ctx.Err() != nil {
				return ctx.Err()
			}
			if attempt > s.maxRetries {
				return err
			}
			delay, _ = retryDelay(attempt, nil, rand.Float64(), time.Now())
		} else {
			meta := newResponseMeta(r.status, r.header)
			c.recordResponse(meta)
			if s.responseInto != nil {
				*s.responseInto = *meta
			}
			if r.status >= 200 && r.status < 300 {
				return decode(meta, r.body, out)
			}
			apiErr := newAPIError(meta, r.body)
			var asked bool
			delay, asked = retryDelay(attempt, r.header, rand.Float64(), time.Now())
			tooLong := asked && delay > s.maxRetryDelay
			if attempt > s.maxRetries || !isRetryableStatus(r.status, apiErr.Kind) || tooLong {
				return apiErr
			}
		}
		if err := sleep(ctx, delay); err != nil {
			return err
		}
	}
}

// buildURL joins the base URL and the escaped path segments, then adds the query.
func buildURL(baseURL string, req request) (string, error) {
	base, err := url.Parse(strings.TrimRight(baseURL, "/"))
	if err != nil {
		return "", &ConfigError{Message: "the base URL does not parse as a URL"}
	}
	if (base.Scheme != "http" && base.Scheme != "https") || base.Host == "" {
		message := fmt.Sprintf("the base URL %q is not an absolute http or https URL", base.Redacted())
		return "", &ConfigError{Message: message}
	}
	var path strings.Builder
	path.WriteString(base.EscapedPath())
	for _, segment := range req.path {
		path.WriteByte('/')
		path.WriteString(url.PathEscape(segment))
	}
	endpoint := base.Scheme + "://" + base.Host + path.String()
	if len(req.query) > 0 {
		endpoint += "?" + req.query.Encode()
	}
	return endpoint, nil
}

// buildHeader sets the SDK's headers, then the client's and the call's on top, and checks every value: net/http
// would refuse an invalid one only once sent, as a transport error that the client would retry.
func buildHeader(s settings, req request) (http.Header, error) {
	header := http.Header{}
	header.Set("Accept", "application/json")
	header.Set("User-Agent", s.userAgent)
	if s.apiKey != "" && !s.noAPIKey {
		header.Set("X-Api-Key", s.apiKey)
	}
	if req.body != nil {
		header.Set("Content-Type", "application/json")
	}
	for _, source := range []http.Header{s.header, req.header} {
		for name, values := range source {
			header[http.CanonicalHeaderKey(name)] = values
		}
	}
	for name, values := range header {
		for _, value := range values {
			if !validHeader(name, value) {
				return nil, &ConfigError{Message: fmt.Sprintf("invalid value for header %q", name)}
			}
		}
	}
	return header, nil
}

// validHeader reports whether name is an HTTP token and value holds no control characters but tab.
func validHeader(name, value string) bool {
	if name == "" {
		return false
	}
	for _, r := range name {
		if r <= ' ' || r >= 0x7f || strings.ContainsRune(`"(),/:;<=>?@[\]{}`, r) {
			return false
		}
	}
	for _, r := range value {
		if (r < ' ' && r != '\t') || r == 0x7f {
			return false
		}
	}
	return true
}

// attempt sends one try under its own timeout and reads the whole body, which also lets the connection be reused.
func (c *Client) attempt(
	ctx context.Context,
	s settings,
	method, endpoint string,
	header http.Header,
	payload []byte,
) (*reply, error) {
	attemptCtx, cancel := ctx, context.CancelFunc(func() {})
	if s.timeout > 0 {
		attemptCtx, cancel = context.WithTimeout(ctx, s.timeout)
	}
	defer cancel()
	var body io.Reader
	if payload != nil {
		body = bytes.NewReader(payload)
	}
	httpReq, err := http.NewRequestWithContext(attemptCtx, method, endpoint, body)
	if err != nil {
		return nil, &ConfigError{Message: err.Error()}
	}
	httpReq.Header = header.Clone()
	response, err := s.httpClient.Do(httpReq)
	if err != nil {
		return nil, transportError(attemptCtx, s.timeout, err)
	}
	defer func() { _ = response.Body.Close() }()
	data, err := io.ReadAll(response.Body)
	if err != nil {
		return nil, transportError(attemptCtx, s.timeout, err)
	}
	return &reply{status: response.StatusCode, header: response.Header, body: data}, nil
}

// transportError tells an attempt that ran out of time from one that failed to connect.
func transportError(attemptCtx context.Context, timeout time.Duration, err error) error {
	if errors.Is(attemptCtx.Err(), context.DeadlineExceeded) {
		return &TimeoutError{Duration: timeout}
	}
	var netErr interface{ Timeout() bool }
	if errors.As(err, &netErr) && netErr.Timeout() {
		return &TimeoutError{Duration: timeout}
	}
	return &ConnectionError{Err: err}
}

// decode reads a 2xx body into out. An empty body, as a 204 sends, leaves out as it was.
func decode(meta *ResponseMeta, body []byte, out any) error {
	if out == nil || len(bytes.TrimSpace(body)) == 0 {
		return nil
	}
	if err := json.Unmarshal(body, out); err != nil {
		return &DecodeError{Status: meta.Status, RequestID: meta.RequestID, Err: err}
	}
	return nil
}

// sleep waits for delay, or returns the context's error as soon as it ends.
func sleep(ctx context.Context, delay time.Duration) error {
	timer := time.NewTimer(delay)
	defer timer.Stop()
	select {
	case <-ctx.Done():
		return ctx.Err()
	case <-timer.C:
		return nil
	}
}
