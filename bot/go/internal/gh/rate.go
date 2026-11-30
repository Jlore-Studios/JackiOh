package gh

import (
	"net/http"
	"regexp"
	"sort"
	"strconv"
	"strings"
	"sync"
	"time"
)

// Rate is what GitHub last said of each token's hourly limits (its `X-RateLimit-*` headers), by
// token and by limit (`X-RateLimit-Resource`), kept for the process: the status loop says how much
// of the bot's token is left at each rewrite, and rewrites less often while it runs low (#3675).
// REST's limit (`core`) and GraphQL's (`graphql`) are 5,000 an hour each, counted apart and reset
// at different times: kept as one, the loop read GraphQL's for REST's and never saw REST's run out
// (#3760). It also counts the calls each REST path cost. Only what an answer already carried is
// kept; nothing here costs a call.
var Rate = &RateBook{left: map[rateKey]RateLeft{}, spent: map[rateKey]map[string]int{}, free: map[rateKey]int{}}

// REST is the `X-RateLimit-Resource` of REST's limit, which every call but GraphQL and search
// counts against; an answer that names none is counted there.
const REST = "core"

const GraphQL = "graphql"

// RateLeft is one token's hourly limit as its last answer gave it.
type RateLeft struct {
	Remaining int
	Limit     int
	Reset     time.Time
}

type rateKey struct{ token, resource string }

// RateBook is each token's last RateLeft for each resource, the calls each path cost and the
// conditional reads answered 304 Not Modified, free (#4059), behind a lock (the loop's goroutines
// share it).
type RateBook struct {
	mu    sync.Mutex
	left  map[rateKey]RateLeft
	spent map[rateKey]map[string]int
	free  map[rateKey]int
}

// resource is the limit `header` says an answer counted against, REST's when it names none.
func resource(header http.Header) string {
	if r := header.Get("X-RateLimit-Resource"); r != "" {
		return r
	}
	return REST
}

// note keeps what `header` says of `token`'s limit, when it says it.
func (b *RateBook) note(token string, header http.Header) {
	if header == nil {
		return
	}
	remaining, err := strconv.Atoi(header.Get("X-RateLimit-Remaining"))
	if err != nil {
		return
	}
	limit, _ := strconv.Atoi(header.Get("X-RateLimit-Limit"))
	var reset time.Time
	if at, err := strconv.ParseInt(header.Get("X-RateLimit-Reset"), 10, 64); err == nil {
		reset = time.Unix(at, 0).UTC()
	}
	b.mu.Lock()
	defer b.mu.Unlock()
	b.left[rateKey{token, resource(header)}] = RateLeft{Remaining: remaining, Limit: limit, Reset: reset}
}

// spend counts an answer to `method` `url` against the limit its header names, as one call of its
// path (`SpendPath`). A 304 costs nothing: counted apart, as free. Nor does the limit's own
// refusal once spent, and an answer without the headers was not counted by GitHub either.
func (b *RateBook) spend(token string, header http.Header, code int, method string, url string) {
	if code == 304 {
		b.mu.Lock()
		defer b.mu.Unlock()
		b.free[rateKey{token, resource(header)}]++
		return
	}
	if header == nil || header.Get("X-RateLimit-Remaining") == "" {
		return
	}
	if (code == 403 || code == 429) && header.Get("X-RateLimit-Remaining") == "0" {
		return
	}
	key := rateKey{token, resource(header)}
	b.mu.Lock()
	defer b.mu.Unlock()
	if b.spent[key] == nil {
		b.spent[key] = map[string]int{}
	}
	b.spent[key][SpendPath(method, url)]++
}

// Left is `token`'s REST limit as its last answer gave it, and whether any did: the one GitHub
// refuses the bot's reads and writes on when it runs out.
func (b *RateBook) Left(token string) (RateLeft, bool) {
	return b.LeftOf(token, REST)
}

func (b *RateBook) LeftOf(token string, resource string) (RateLeft, bool) {
	b.mu.Lock()
	defer b.mu.Unlock()
	left, ok := b.left[rateKey{token, resource}]
	return left, ok
}

// Take is the calls `token` spent on `resource`'s limit by path since the last Take; it forgets them.
func (b *RateBook) Take(token string, resource string) map[string]int {
	b.mu.Lock()
	defer b.mu.Unlock()
	key := rateKey{token, resource}
	spent := b.spent[key]
	delete(b.spent, key)
	if spent == nil {
		spent = map[string]int{}
	}
	return spent
}

// TakeFree is how many of `token`'s reads on `resource`'s limit GitHub answered 304 since the last
// TakeFree, which cost nothing; it forgets them.
func (b *RateBook) TakeFree(token string, resource string) int {
	b.mu.Lock()
	defer b.mu.Unlock()
	key := rateKey{token, resource}
	free := b.free[key]
	delete(b.free, key)
	return free
}

func (b *RateBook) Clear() {
	b.mu.Lock()
	defer b.mu.Unlock()
	b.left = map[rateKey]RateLeft{}
	b.spent = map[rateKey]map[string]int{}
	b.free = map[rateKey]int{}
}

var numberOrSHA = regexp.MustCompile(`^([0-9]+|[0-9a-f]{40})$`)

// SpendPath is how a call is counted: its method and path under the API, without its query, the
// repository's `/repos/<owner>/<name>` and with each number or SHA as `{n}`, so the calls of one
// kind count together (`GET /actions/runs/{n}/jobs`).
func SpendPath(method string, url string) string {
	path := strings.TrimPrefix(url, API)
	if i := strings.IndexByte(path, '?'); i >= 0 {
		path = path[:i]
	}
	parts := strings.Split(path, "/")
	if len(parts) >= 4 && parts[0] == "" && parts[1] == "repos" {
		parts = append([]string{""}, parts[4:]...)
	}
	for i, part := range parts {
		if numberOrSHA.MatchString(part) {
			parts[i] = "{n}"
		}
	}
	path = strings.Join(parts, "/")
	if path == "" {
		path = "/"
	}
	return method + " " + path
}

type PathCount struct {
	Path  string
	Calls int
}

// TopSpent is `spent`'s total and its `n` costliest paths, costliest first, ties by path.
func TopSpent(spent map[string]int, n int) (int, []PathCount) {
	total := 0
	var paths []PathCount
	for path, calls := range spent {
		total += calls
		paths = append(paths, PathCount{path, calls})
	}
	sort.Slice(paths, func(i, j int) bool {
		if paths[i].Calls != paths[j].Calls {
			return paths[i].Calls > paths[j].Calls
		}
		return paths[i].Path < paths[j].Path
	})
	if len(paths) > n {
		paths = paths[:n]
	}
	return total, paths
}
