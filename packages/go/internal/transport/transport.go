// Package transport builds a request's URL and headers and sends one attempt over net/http.
package transport

import (
	"bytes"
	"context"
	"errors"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"strings"
	"time"
)

// Request is one attempt, ready to send.
type Request struct {
	Method string
	URL    string
	Header http.Header
	// Body is the encoded JSON body, or nil for none.
	Body []byte
}

// Reply is a response read in full.
type Reply struct {
	Status int
	Header http.Header
	Body   []byte
}

// Failure is an attempt that got no response, such as a refused connection or one that ran out of time.
type Failure struct {
	// TimedOut reports that the attempt ran past its timeout.
	TimedOut bool
	// Err is the transport's error.
	Err error
}

// Error returns the transport's error.
func (f *Failure) Error() string {
	return f.Err.Error()
}

// Unwrap returns the transport's error.
func (f *Failure) Unwrap() error {
	return f.Err
}

// BuildURL joins baseURL, which must be an absolute http or https URL, and the path segments, each escaped, then adds
// the query. The error never repeats the base URL's userinfo.
func BuildURL(baseURL string, path []string, query url.Values) (string, error) {
	base, err := url.Parse(strings.TrimRight(baseURL, "/"))
	if err != nil {
		return "", errors.New("the base URL does not parse as a URL")
	}

	if (base.Scheme != "http" && base.Scheme != "https") || base.Host == "" {
		return "", fmt.Errorf("the base URL %q is not an absolute http or https URL", base.Redacted())
	}

	var escaped strings.Builder

	escaped.WriteString(base.EscapedPath())

	for _, segment := range path {
		escaped.WriteByte('/')
		escaped.WriteString(url.PathEscape(segment))
	}

	endpoint := base.Scheme + "://" + base.Host + escaped.String()
	if len(query) > 0 {
		endpoint += "?" + query.Encode()
	}

	return endpoint, nil
}

// CheckHeader refuses a header name that is not an HTTP token or a value holding a control character other than tab.
// net/http would refuse one only once sent, as a transport error that the client would retry.
func CheckHeader(header http.Header) error {
	for name, values := range header {
		if !validName(name) {
			return fmt.Errorf("invalid header name %q", name)
		}

		for _, value := range values {
			if !validValue(value) {
				return fmt.Errorf("invalid value for header %q", name)
			}
		}
	}

	return nil
}

// Send sends one attempt under its own timeout, zero or less meaning none, and reads the whole body, which also lets
// the connection be reused. A request that got no response fails with a [*Failure].
func Send(ctx context.Context, client *http.Client, req Request, timeout time.Duration) (*Reply, error) {
	if timeout > 0 {
		var cancel context.CancelFunc

		ctx, cancel = context.WithTimeout(ctx, timeout)
		defer cancel()
	}

	var body io.Reader
	if req.Body != nil {
		body = bytes.NewReader(req.Body)
	}

	httpReq, err := http.NewRequestWithContext(ctx, req.Method, req.URL, body)
	if err != nil {
		return nil, err
	}

	httpReq.Header = req.Header.Clone()

	response, err := client.Do(httpReq)
	if err != nil {
		return nil, failure(ctx, err)
	}

	defer func() { _ = response.Body.Close() }()

	data, err := io.ReadAll(response.Body)
	if err != nil {
		return nil, failure(ctx, err)
	}

	return &Reply{Status: response.StatusCode, Header: response.Header, Body: data}, nil
}

// failure tells an attempt that ran out of time from one that failed to connect.
func failure(attemptCtx context.Context, err error) *Failure {
	var netErr interface{ Timeout() bool }

	timedOut := errors.Is(attemptCtx.Err(), context.DeadlineExceeded) || (errors.As(err, &netErr) && netErr.Timeout())

	return &Failure{TimedOut: timedOut, Err: err}
}

func validName(name string) bool {
	if name == "" {
		return false
	}

	for _, r := range name {
		if r <= ' ' || r >= 0x7f || strings.ContainsRune(`"(),/:;<=>?@[\]{}`, r) {
			return false
		}
	}

	return true
}

func validValue(value string) bool {
	for _, r := range value {
		if (r < ' ' && r != '\t') || r == 0x7f {
			return false
		}
	}

	return true
}
