package statscc

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"math/rand/v2"
	"net/http"
	"net/url"
	"strings"
	"time"
)

// request is one API call: method, path segments, query, extra headers and a JSON body.
type request struct {
	method string
	path   []string
	query  url.Values
	header http.Header
	body   any
}

func get(path ...string) request {
	return request{method: http.MethodGet, path: path}
}

// withParams sets the query from a generated params struct.
func (r request) withParams(params any) (request, error) {
	query, err := encodeQuery(params)
	if err != nil {
		return r, err
	}
	r.query = query
	return r, nil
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

	for attempt := 0; ; attempt++ {
		status, responseHeader, body, err := c.attempt(ctx, s, req.method, endpoint, header, payload)
		var delay time.Duration
		switch {
		case err != nil:
			if ctx.Err() != nil {
				return ctx.Err()
			}
			if attempt >= s.maxRetries {
				return err
			}
			delay = retryDelay(attempt+1, nil, rand.Float64(), time.Now())
		default:
			meta := newResponseMeta(status, responseHeader)
			c.recordResponse(meta)
			if s.responseInto != nil {
				*s.responseInto = *meta
			}
			if status >= 200 && status < 300 {
				return decode(meta, body, out)
			}
			apiErr := newAPIError(meta, body)
			delay = retryDelay(attempt+1, responseHeader, rand.Float64(), time.Now())
			if attempt >= s.maxRetries || !isRetryableStatus(status, apiErr.Kind) || delay > s.maxRetryDelay {
				return apiErr
			}
		}
		if err := sleep(ctx, delay); err != nil {
			return err
		}
	}
}

// attempt sends one try under its own timeout and reads the whole body.
func (c *Client) attempt(
	ctx context.Context,
	s settings,
	method, endpoint string,
	header http.Header,
	payload []byte,
) (int, http.Header, []byte, error) {
	attemptCtx, cancel := context.WithTimeout(ctx, s.timeout)
	defer cancel()
	var body io.Reader
	if payload != nil {
		body = bytes.NewReader(payload)
	}
	httpReq, err := http.NewRequestWithContext(attemptCtx, method, endpoint, body)
	if err != nil {
		return 0, nil, nil, &ConfigError{Message: err.Error()}
	}
	httpReq.Header = header.Clone()
	response, err := s.httpClient.Do(httpReq)
	if err != nil {
		return 0, nil, nil, transportError(attemptCtx, s.timeout, err)
	}
	defer func() { _ = response.Body.Close() }()
	data, err := io.ReadAll(response.Body)
	if err != nil {
		return 0, nil, nil, transportError(attemptCtx, s.timeout, err)
	}
	return response.StatusCode, response.Header, data, nil
}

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

func decode(meta *ResponseMeta, body []byte, out any) error {
	if out == nil || len(bytes.TrimSpace(body)) == 0 {
		return nil
	}
	if err := json.Unmarshal(body, out); err != nil {
		return &DecodeError{Status: meta.Status, RequestID: meta.RequestID, Err: err}
	}
	return nil
}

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

// buildURL joins the base URL and the escaped path segments, then adds the query.
func buildURL(baseURL string, req request) (string, error) {
	base, err := url.Parse(strings.TrimRight(baseURL, "/"))
	if err != nil || (base.Scheme != "http" && base.Scheme != "https") || base.Host == "" {
		return "", &ConfigError{Message: fmt.Sprintf("invalid base URL %q: not an absolute http(s) URL", baseURL)}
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
