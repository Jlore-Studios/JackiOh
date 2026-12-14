package gh

import (
	"encoding/base64"
	"errors"
	"net"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

// testdata/python.json holds the Python's answers for the same inputs (urllib.parse, Python
// 3.13).
func python(t *testing.T, key string) []any {
	t.Helper()
	data, err := os.ReadFile(filepath.Join("testdata", "python.json"))
	if err != nil {
		t.Fatal(err)
	}
	v, err := pyjson.Loads(data)
	if err != nil {
		t.Fatal(err)
	}
	cases := pyjson.Obj(v).List(key)
	if len(cases) == 0 {
		t.Fatalf("no %s cases", key)
	}
	return cases
}

func TestQuoteAsUrllib(t *testing.T) {
	for _, c := range python(t, "quote") {
		row := pyjson.List(c)
		if got := quote(row[0].(string), row[1].(string)); got != row[2] {
			t.Errorf("quote(%q, %q) = %q; Python %q", row[0], row[1], got, row[2])
		}
	}
	for _, c := range python(t, "quote_plus") {
		row := pyjson.List(c)
		if got := quotePlus(row[0].(string), ""); got != row[1] {
			t.Errorf("quotePlus(%q) = %q; Python %q", row[0], got, row[1])
		}
	}
	query := pyjson.New("state", "open", "labels", "bot:build,human", "since", "2026-10-30T01:02:03Z",
		"head", "o:bot/issue 5", "per_page", 100, "page", 2)
	if got, want := urlencode(query), python(t, "urlencode")[0]; got != want {
		t.Errorf("urlencode = %q; Python %q", got, want)
	}
}

type opener struct {
	asked  []*Request
	answer func(req *Request) (*Response, error)
}

func (o *opener) open(req *Request, timeout time.Duration) (*Response, error) {
	o.asked = append(o.asked, req)
	return o.answer(req)
}

func jsonAnswer(v any) *Response {
	return &Response{Header: http.Header{}, Body: []byte(pyjson.Dumps(v))}
}

func TestHeadersAndBody(t *testing.T) {
	o := &opener{answer: func(*Request) (*Response, error) { return jsonAnswer(pyjson.New("ok", true)), nil }}
	client := NewGitHub("o/r", "tok", false, o.open, nil, "")
	client.AddLabels(5, []string{"", "patch"})
	req := o.asked[0]
	if req.Method != "POST" || req.URL != "https://api.github.com/repos/o/r/issues/5/labels" ||
		string(req.Body) != `{"labels": ["patch"]}` {
		t.Fatalf("%s %s", req.Method, req.URL)
	}
	for k, v := range map[string]string{
		"User-Agent": "jackioh-night-bot/1.0.0", "Accept": "application/vnd.github+json",
		"X-Github-Api-Version": "2022-11-28", "Authorization": "Bearer tok", "Content-Type": "application/json",
	} {
		if got := req.Header.Get(k); got != v {
			t.Errorf("%s: %q; want %q", k, got, v)
		}
	}
	client.RepoInfo()
	if get := o.asked[1]; get.Body != nil || get.Header.Get("Content-Type") != "" {
		t.Errorf("a GET sends no body: %q", get.Body)
	}
	if NewGitHub("o/r", "", false, o.open, nil, "").headers("x").Get("Authorization") != "" {
		t.Error("no token, no Authorization")
	}
}

func TestDryRunRecordsWritesAndSendsNothing(t *testing.T) {
	o := &opener{answer: func(*Request) (*Response, error) { t.Fatal("sent"); return nil, nil }}
	client := NewGitHub("o/r", "tok", true, o.open, nil, "")
	client.Lock(5)
	if got := client.Graphql("query", pyjson.New("id", "x")); got.Len() != 0 {
		t.Fatal("a dry-run GraphQL answers {}")
	}
	if len(client.Writes) != 2 || client.Writes[0].Str("method") != "PUT" ||
		client.Writes[0].Str("path") != "/repos/o/r/issues/5/lock" || pyjson.Dumps(client.Writes[0].Get("body")) != "{}" {
		t.Fatalf("writes = %v", pyjson.Dumps(client.Writes))
	}
}

// test_hardening.py's test_a_refused_bot_token_falls_back_to_the_actions_token.
func TestARefusedBotTokenFallsBackToTheActionsToken(t *testing.T) {
	var seen []string
	o := &opener{answer: func(req *Request) (*Response, error) {
		token := req.Header.Get("Authorization")
		seen = append(seen, token)
		if token == "Bearer bot-token" {
			return nil, &HTTPError{URL: req.URL, Code: 401, Msg: "Bad credentials", Body: []byte("{}")}
		}
		return jsonAnswer(pyjson.New("ok", true)), nil
	}}
	client := NewGitHub("o/r", "bot-token", false, o.open, nil, "actions-token")
	if got := client.Request("GET", "/x", nil, "", false, false); pyjson.Dumps(got) != `{"ok": true}` {
		t.Fatalf("answer %v", got)
	}
	client.Request("GET", "/y", nil, "", false, false)
	if !reflect.DeepEqual(seen, []string{"Bearer bot-token", "Bearer actions-token", "Bearer actions-token"}) {
		t.Fatalf("tokens %q", seen)
	}
}

// test_hardening.py's test_a_cached_get_sends_its_etag_and_keeps_the_answer_github_says_is_unchanged.
func TestACachedGetSendsItsETag(t *testing.T) {
	Cached.Clear()
	t.Cleanup(Cached.Clear)
	var sent []string
	o := &opener{answer: func(req *Request) (*Response, error) {
		sent = append(sent, req.Header.Get("If-None-Match"))
		if sent[len(sent)-1] == `"v1"` {
			return nil, &HTTPError{URL: req.URL, Code: 304, Msg: "Not Modified"}
		}
		resp := jsonAnswer(pyjson.New("jobs", []any{pyjson.New("id", 1)}))
		resp.Header.Set("ETag", `"v1"`)
		return resp, nil
	}}
	client := NewGitHub("o/r", "token-for-etags", false, o.open, nil, "")
	for i := 0; i < 2; i++ {
		if got := client.ListJobs(5, true); len(got) != 1 || got[0].Int("id") != 1 {
			t.Fatalf("jobs %v", got)
		}
	}
	if got := client.ListJobs(5, false); len(got) != 1 {
		t.Fatalf("jobs %v", got)
	}
	if !reflect.DeepEqual(sent, []string{"", `"v1"`, `"v1"`}) {
		t.Fatalf("If-None-Match %q", sent)
	}
	if !strings.HasSuffix(o.asked[0].URL, "/repos/o/r/actions/runs/5/jobs?per_page=100&page=1") {
		t.Fatalf("url %s", o.asked[0].URL)
	}
}

func TestTheCacheKeepsTheNewest(t *testing.T) {
	Cached.Clear()
	t.Cleanup(Cached.Clear)
	keep := CachedKeep
	CachedKeep = 2
	t.Cleanup(func() { CachedKeep = keep })
	for _, k := range []string{"a", "b", "a", "c"} {
		Cached.put([2]string{"t", k}, [2]string{"e", k})
	}
	_, hasA := Cached.get([2]string{"t", "a"})
	_, hasB := Cached.get([2]string{"t", "b"})
	if Cached.Len() != 2 || !hasA || hasB {
		t.Fatalf("kept %v", Cached.keys)
	}
}

// #4059: a read the loop repeats costs a call only when what it reads changed: an issue read again
// unchanged is the kept answer (counted as free); a write is never conditional, nor kept.
func TestEveryGetIsConditionalAndNoWriteIs(t *testing.T) {
	Cached.Clear()
	Rate.Clear()
	t.Cleanup(Cached.Clear)
	t.Cleanup(Rate.Clear)
	o := &opener{answer: func(req *Request) (*Response, error) {
		h := http.Header{"X-Ratelimit-Remaining": {"4000"}, "X-Ratelimit-Limit": {"5000"}}
		if req.Header.Get("If-None-Match") == `W/"i1"` {
			return nil, &HTTPError{URL: req.URL, Code: 304, Msg: "Not Modified", Header: h}
		}
		resp := jsonAnswer(pyjson.New("number", 7, "title", "kept"))
		resp.Header = h
		resp.Header.Set("ETag", `W/"i1"`)
		return resp, nil
	}}
	client := NewGitHub("o/r", "token-for-reads", false, o.open, nil, "")
	for range 3 {
		if got := client.GetIssue(7); got.Str("title") != "kept" {
			t.Fatalf("issue %v", got)
		}
	}
	client.UpdateIssue(7, pyjson.New("title", "new"))
	client.UpdateIssue(7, pyjson.New("title", "new"))
	var conditional []string
	for _, req := range o.asked {
		conditional = append(conditional, req.Method+" "+req.Header.Get("If-None-Match"))
	}
	if !reflect.DeepEqual(conditional, []string{"GET ", `GET W/"i1"`, `GET W/"i1"`, "PATCH ", "PATCH "}) {
		t.Fatalf("sent %q", conditional)
	}
	if free, spent := Rate.TakeFree("token-for-reads", REST), Rate.Take("token-for-reads", REST); free != 2 ||
		!reflect.DeepEqual(spent, map[string]int{"GET /issues/{n}": 1, "PATCH /issues/{n}": 2}) {
		t.Fatalf("free %d, spent %v", free, spent)
	}
	if Rate.TakeFree("token-for-reads", REST) != 0 {
		t.Fatal("TakeFree forgets what it gave")
	}
}

// The cache holds no more than CachedBytes of text, the least recently used going first, and the
// newest stays whatever its size; an answer given again (a 304) is the most recent once more.
func TestTheCacheKeepsWhatItHoldsUnderItsBytes(t *testing.T) {
	Cached.Clear()
	t.Cleanup(Cached.Clear)
	limit := CachedBytes
	CachedBytes = 12
	t.Cleanup(func() { CachedBytes = limit })
	put := func(k, text string) { Cached.put([2]string{"t", k}, [2]string{"e", text}) }
	has := func(k string) bool { _, ok := Cached.get([2]string{"t", k}); return ok }
	put("a", "aaaa") // 5 bytes with its ETag
	put("b", "bbbb")
	if Cached.Bytes() != 10 || !has("a") || !has("b") {
		t.Fatalf("held %d", Cached.Bytes())
	}
	put("a", "aaaa") // used again: b is the oldest now
	put("c", "cc")
	if has("b") || !has("a") || !has("c") || Cached.Bytes() != 8 {
		t.Fatalf("kept %v, %d bytes", Cached.keys, Cached.Bytes())
	}
	put("d", strings.Repeat("d", 40))
	if Cached.Len() != 1 || !has("d") || Cached.Bytes() != 41 {
		t.Fatalf("kept %v, %d bytes", Cached.keys, Cached.Bytes())
	}
}

// A blob is named by its content: the state file's, read once, is not read again while its sha
// stands, and the one the loop writes is not read back (#4059). A small file, whose content the
// contents API gives itself, is not kept.
func TestABlobReadOrWrittenBeforeCostsNoCall(t *testing.T) {
	Blobs.Clear()
	t.Cleanup(Blobs.Clear)
	big := strings.Repeat("{}", 600_000)
	newer := strings.Repeat("[]", 600_000)
	current := "abc123"
	o := &opener{answer: func(req *Request) (*Response, error) {
		switch {
		case req.Method == "PUT":
			return jsonAnswer(pyjson.New("content", pyjson.New("sha", "def456"))), nil
		case strings.Contains(req.URL, "/contents/"):
			return jsonAnswer(pyjson.New("type", "file", "encoding", "none", "content", "", "size", len(big),
				"sha", current)), nil
		}
		return jsonAnswer(pyjson.New("sha", "abc123", "content", base64.StdEncoding.EncodeToString([]byte(big)))), nil
	}}
	client := NewGitHub("o/r", "token", false, o.open, nil, "")
	var paths []string
	read := func(want string) {
		t.Helper()
		before := len(o.asked)
		if text, _ := client.GetFile("state.json", "_bot-state"); text != want {
			t.Fatalf("read %d characters", len(text))
		}
		for _, req := range o.asked[before:] {
			paths = append(paths, SpendPath(req.Method, req.URL))
		}
		paths = append(paths, "|")
	}
	read(big)
	read(big)
	client.PutFile("state.json", newer, "_bot-state", "abc123", "state")
	current = "def456"
	read(newer)
	client.PutFile("small.json", "{}", "_bot-state", "", "state")
	if !reflect.DeepEqual(paths, []string{"GET /contents/state.json", "GET /git/blobs/abc123", "|",
		"GET /contents/state.json", "|", "GET /contents/state.json", "|"}) {
		t.Fatalf("read %q", paths)
	}
	if len(Blobs.order) != 2 {
		t.Fatalf("kept %v", Blobs.order)
	}
}

func TestRetriesAndRetryAfter(t *testing.T) {
	var slept []float64
	n := 0
	o := &opener{answer: func(req *Request) (*Response, error) {
		n++
		switch n {
		case 1:
			return nil, &HTTPError{Code: 502, Msg: "Bad Gateway"}
		case 2:
			h := http.Header{}
			h.Set("Retry-After", "7")
			return nil, &HTTPError{Code: 429, Msg: "Too Many Requests", Header: h}
		}
		return jsonAnswer([]any{}), nil
	}}
	client := NewGitHub("o/r", "t", false, o.open, func(s float64) { slept = append(slept, s) }, "")
	client.Request("GET", "/x", nil, "", false, false)
	if !reflect.DeepEqual(slept, []float64{2, 7}) {
		t.Fatalf("slept %v", slept)
	}
	slept, n = nil, 1
	o.answer = func(req *Request) (*Response, error) {
		n++
		if n < 4 {
			return nil, &URLError{Reason: "timed out"}
		}
		return jsonAnswer([]any{}), nil
	}
	client.Request("GET", "/x", nil, "", false, false)
	if !reflect.DeepEqual(slept, []float64{2, 4}) {
		t.Fatalf("slept %v", slept)
	}
}

func TestPaginate(t *testing.T) {
	o := &opener{answer: func(req *Request) (*Response, error) {
		if strings.Contains(req.URL, "page=1") {
			return jsonAnswer(pyjson.New("workflow_runs", []any{1, 2})), nil
		}
		return jsonAnswer(pyjson.New("workflow_runs", []any{3})), nil
	}}
	client := NewGitHub("o/r", "t", false, o.open, nil, "")
	got := client.Paginate("/repos/o/r/actions/runs", pyjson.New("status", "in progress", "per_page", 2), "workflow_runs", 10, false)
	if !reflect.DeepEqual(got, []any{1, 2, 3}) {
		t.Fatalf("items %v", got)
	}
	want := []string{
		"https://api.github.com/repos/o/r/actions/runs?status=in+progress&per_page=2&page=1",
		"https://api.github.com/repos/o/r/actions/runs?status=in+progress&per_page=2&page=2",
	}
	if len(o.asked) != 2 || o.asked[0].URL != want[0] || o.asked[1].URL != want[1] {
		t.Fatalf("asked %v %v", o.asked[0].URL, o.asked[len(o.asked)-1].URL)
	}
	if got := client.Paginate("/x", nil, "workflow_runs", 1, false); !reflect.DeepEqual(got, []any{1}) {
		t.Fatalf("limit: %v", got)
	}
}

// A workflow's runs of a status, read to the list's end, and whether that was reached (#6037): a
// page that is not full ends it, when GitHub's total names no more runs than were read; a list
// cut at the limit, or whose total names more, is not whole, and neither is an answer with no list.
func TestListRunsWholeSaysWhetherItReadTheListToItsEnd(t *testing.T) {
	page := func(n int) []any {
		runs := make([]any, n)
		for i := range runs {
			runs[i] = pyjson.New("id", i)
		}
		return runs
	}
	total := 130
	o := &opener{answer: func(req *Request) (*Response, error) {
		if strings.HasSuffix(req.URL, "&page=1") {
			return jsonAnswer(pyjson.New("total_count", total, "workflow_runs", page(100))), nil
		}
		return jsonAnswer(pyjson.New("total_count", total, "workflow_runs", page(30))), nil
	}}
	client := NewGitHub("o/r", "t", false, o.open, nil, "")
	runs, whole := client.ListRunsWhole("ci.yml", "queued", 1000)
	if len(runs) != 130 || !whole {
		t.Fatalf("read %d, whole %v", len(runs), whole)
	}
	want := "https://api.github.com/repos/o/r/actions/workflows/ci.yml/runs?status=queued&per_page=100&page="
	if len(o.asked) != 2 || o.asked[0].URL != want+"1" || o.asked[1].URL != want+"2" {
		t.Fatalf("asked %d, first %v", len(o.asked), o.asked[0].URL)
	}
	if runs, whole = client.ListRunsWhole("ci.yml", "queued", 100); len(runs) != 100 || whole {
		t.Fatalf("at the limit: read %d, whole %v", len(runs), whole)
	}
	// A short page is the list's end though GitHub's count names a run more (2026-12-14: CI's
	// `queued` counted two and listed one, page after page, and the gate that believed the count
	// was blind and started no pull request's CI, #6037).
	total = 131
	if runs, whole = client.ListRunsWhole("ci.yml", "queued", 1000); len(runs) != 130 || !whole {
		t.Fatalf("a ghost in the count: read %d, whole %v", len(runs), whole)
	}
	// GitHub lists 1,000 runs of a status at most: ten full pages and then none, whatever it holds,
	// is not the whole list.
	total = 1500
	o.answer = func(req *Request) (*Response, error) {
		if strings.HasSuffix(req.URL, "&page=11") {
			return jsonAnswer(pyjson.New("total_count", total, "workflow_runs", []any{})), nil
		}
		return jsonAnswer(pyjson.New("total_count", total, "workflow_runs", page(100))), nil
	}
	if runs, whole = client.ListRunsWhole("ci.yml", "queued", 2000); len(runs) != RunsListed || whole {
		t.Fatalf("at GitHub's ceiling: read %d, whole %v", len(runs), whole)
	}
	if runs, whole = client.ListRunsWhole("ci.yml", "queued", RunsListed); len(runs) != RunsListed || whole {
		t.Fatalf("at the limit and the ceiling: read %d, whole %v", len(runs), whole)
	}
	total = RunsListed // ten full pages, then none, and a count of no more: the whole list
	if runs, whole = client.ListRunsWhole("ci.yml", "queued", 2000); len(runs) != RunsListed || !whole {
		t.Fatalf("at the ceiling, all it holds: read %d, whole %v", len(runs), whole)
	}
	o.answer = func(*Request) (*Response, error) { return jsonAnswer([]any{}), nil }
	if runs, whole = client.ListRunsWhole("ci.yml", "queued", 1000); len(runs) != 0 || whole {
		t.Fatalf("no list: read %d, whole %v", len(runs), whole)
	}
	o.answer = func(*Request) (*Response, error) {
		return jsonAnswer(pyjson.New("total_count", 0, "workflow_runs", []any{})), nil
	}
	if runs, whole = client.ListRunsWhole("ci.yml", "queued", 1000); len(runs) != 0 || !whole {
		t.Fatalf("an empty list: read %d, whole %v", len(runs), whole)
	}
	// A workflow GitHub does not know has no runs: a gate that took its 404 for blindness would
	// start nothing for as long as one of its workflows' files was not on the default branch.
	o.answer = func(req *Request) (*Response, error) {
		return nil, &HTTPError{URL: req.URL, Code: 404, Msg: "Not Found", Body: []byte(`{"message": "Not Found"}`)}
	}
	if runs, whole = client.ListRunsWhole("comments.yml", "queued", 1000); len(runs) != 0 || !whole {
		t.Fatalf("an unknown workflow: read %d, whole %v", len(runs), whole)
	}
	o.answer = func(req *Request) (*Response, error) {
		return nil, &HTTPError{URL: req.URL, Code: 403, Msg: "Forbidden", Body: []byte(`{"message": "rate limited"}`)}
	}
	if exc, failed := herr.Catch[*herr.GitHubError](func() { client.ListRunsWhole("ci.yml", "queued", 1000) }); !failed || exc.Status != 403 {
		t.Fatalf("a refused list raises: %v %v", failed, exc)
	}
}

// test_basics.py's test_a_file_over_1_mb_is_read_from_its_blob.
func TestAFileOver1MBIsReadFromItsBlob(t *testing.T) {
	big := strings.Repeat("é", 600_000)
	o := &opener{answer: func(req *Request) (*Response, error) {
		if strings.Contains(req.URL, "/contents/") {
			return jsonAnswer(pyjson.New("type", "file", "encoding", "none", "content", "", "size", len(big), "sha", "abc123")), nil
		}
		return jsonAnswer(pyjson.New("sha", "abc123", "content", base64.StdEncoding.EncodeToString([]byte(big)))), nil
	}}
	text, sha := NewGitHub("o/r", "token", false, o.open, nil, "").GetFile("state.json", "_bot-state")
	if text != big || sha != "abc123" {
		t.Fatalf("got %d chars, sha %q", len(text), sha)
	}
	if !strings.HasSuffix(o.asked[len(o.asked)-1].URL, "/repos/o/r/git/blobs/abc123") {
		t.Fatal(o.asked[len(o.asked)-1].URL)
	}
	if !strings.HasSuffix(o.asked[0].URL, "/repos/o/r/contents/state.json?ref=_bot-state") {
		t.Fatal(o.asked[0].URL)
	}
}

// test_controller.py's test_an_artifact_is_fetched_from_its_redirect_without_the_token.
func TestAnArtifactIsFetchedFromItsRedirectWithoutTheToken(t *testing.T) {
	var asked []*Request
	build, open := BuildOpener, Urlopen
	t.Cleanup(func() { BuildOpener, Urlopen = build, open })
	BuildOpener = func() Opener {
		return func(req *Request, timeout time.Duration) (*Response, error) {
			asked = append(asked, req)
			h := http.Header{}
			h.Set("Location", "https://blob.example/work.zip")
			return nil, &HTTPError{URL: req.URL, Code: 302, Msg: "Found", Header: h}
		}
	}
	Urlopen = func(req *Request, timeout time.Duration) (*Response, error) {
		asked = append(asked, req)
		return &Response{Body: []byte("zip bytes")}, nil
	}
	client := NewGitHub("jgoetzmann/JackiOh", "secret-token", false, nil, nil, "")
	if got := client.DownloadArtifact(7); string(got) != "zip bytes" {
		t.Fatalf("got %q", got)
	}
	if !strings.HasSuffix(asked[0].URL, "/repos/jgoetzmann/JackiOh/actions/artifacts/7/zip") ||
		asked[0].Header.Get("Authorization") != "Bearer secret-token" {
		t.Fatal("the API call carries the token")
	}
	if asked[1].URL != "https://blob.example/work.zip" || len(asked[1].Header) != 0 {
		t.Fatal("the storage URL goes without a header")
	}
}

func TestRequiredChecksAndQueueRemoval(t *testing.T) {
	answer := pyjson.New("protected", true, "protection", pyjson.New("required_status_checks",
		pyjson.New("contexts", []any{"rust"}, "checks", []any{pyjson.New("context", "web"), pyjson.New("app_id", 1)})))
	o := &opener{answer: func(req *Request) (*Response, error) { return jsonAnswer(answer), nil }}
	client := NewGitHub("o/r", "t", false, o.open, nil, "")
	if got := client.RequiredChecks("ma in"); !reflect.DeepEqual(got, map[string]bool{"rust": true, "web": true, "None": true}) {
		t.Fatalf("checks %v", got)
	}
	if !strings.HasSuffix(o.asked[0].URL, "/branches/ma%20in") {
		t.Fatal(o.asked[0].URL)
	}
	answer = pyjson.New("protected", true)
	if got := client.RequiredChecks("main"); got == nil || len(got) != 0 {
		t.Fatalf("a protected branch with none: %v", got)
	}
	answer = pyjson.New("data", pyjson.New("node", pyjson.New("isInMergeQueue", false, "timelineItems",
		pyjson.New("nodes", []any{pyjson.New("__typename", "RemovedFromMergeQueueEvent", "reason", "CI failed",
			"actor", pyjson.New("__typename", "Bot", "login", "github-merge-queue")),
		}))))
	if got := client.QueueRemoval("N"); !reflect.DeepEqual(got, map[string]string{"actor": "github-merge-queue", "type": "Bot", "reason": "CI failed"}) {
		t.Fatalf("removal %v", got)
	}
	answer = pyjson.New("data", pyjson.New("node", nil))
	if got := client.QueueRemoval("N"); got != nil {
		t.Fatalf("removal %v", got)
	}
}

// The merge queue's refs are read by a conditional request (its ETag sent again, so an unchanged
// queue costs no rate limit), and only their head commits kept.
func TestQueueRefs(t *testing.T) {
	Cached.Clear()
	t.Cleanup(Cached.Clear)
	var sent []string
	o := &opener{answer: func(req *Request) (*Response, error) {
		sent = append(sent, req.Header.Get("If-None-Match"))
		if sent[len(sent)-1] == `"q1"` {
			return nil, &HTTPError{URL: req.URL, Code: 304, Msg: "Not Modified"}
		}
		ref := func(sha string) *pyjson.Object {
			return pyjson.New("ref", "refs/heads/gh-readonly-queue/main/pr-7-aaaa", "object", pyjson.New("sha", sha))
		}
		resp := jsonAnswer([]any{ref("b7"), ref("")})
		resp.Header.Set("ETag", `"q1"`)
		return resp, nil
	}}
	client := NewGitHub("o/r", "token-for-queue-refs", false, o.open, nil, "")
	for i := 0; i < 2; i++ {
		if got := client.QueueRefs("main"); !reflect.DeepEqual(got, []string{"b7"}) {
			t.Fatalf("refs %v", got)
		}
	}
	if !reflect.DeepEqual(sent, []string{"", `"q1"`}) {
		t.Fatalf("If-None-Match %q", sent)
	}
	if !strings.HasSuffix(o.asked[0].URL, "/repos/o/r/git/matching-refs/heads/gh-readonly-queue/main") {
		t.Fatalf("url %s", o.asked[0].URL)
	}
}

// The merge queue's pull requests come in their positions' order, whatever order GitHub lists
// them in; a branch with no queue has none.
func TestQueueOrder(t *testing.T) {
	entry := func(position, number int, built any) *pyjson.Object {
		return pyjson.New("position", position, "pullRequest", pyjson.New("number", number), "headCommit", built)
	}
	answer := pyjson.New("data", pyjson.New("repository", pyjson.New("mergeQueue", pyjson.New("entries",
		pyjson.New("nodes", []any{entry(2, 41, pyjson.New("oid", "b41", "committedDate", "2026-12-07T19:13:00Z")),
			entry(1, 7, pyjson.New("oid", "b7", "committedDate", "2026-12-07T19:10:00Z")), entry(3, 12, nil)})))))
	o := &opener{answer: func(req *Request) (*Response, error) { return jsonAnswer(answer), nil }}
	client := NewGitHub("o/r", "t", false, o.open, nil, "")
	at := func(text string) time.Time { built, _ := time.Parse(time.RFC3339, text); return built }
	want := []QueueEntry{{7, "b7", at("2026-12-07T19:10:00Z")}, {41, "b41", at("2026-12-07T19:13:00Z")}, {12, "", time.Time{}}}
	if got := client.QueueOrder("main"); !reflect.DeepEqual(got, want) {
		t.Fatalf("order %v", got)
	}
	sent := string(o.asked[0].Body)
	for _, want := range []string{`"owner": "o"`, `"name": "r"`, `"branch": "main"`, "mergeQueue(branch: $branch)", "headCommit { oid committedDate }"} {
		if !strings.Contains(sent, want) {
			t.Fatalf("%s not in %s", want, sent)
		}
	}
	answer = pyjson.New("data", pyjson.New("repository", pyjson.New("mergeQueue", nil)))
	if got := client.QueueOrder("main"); len(got) != 0 {
		t.Fatalf("no queue: %v", got)
	}
}

// The real opener, against local servers: urllib's redirect rules and its exceptions.
func TestTheOpenerFollowsRedirectsAsUrllib(t *testing.T) {
	var auth string
	target := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		auth = r.Header.Get("Authorization")
		w.Write([]byte(`{"method": "` + r.Method + `"}`))
	}))
	defer target.Close()
	front := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Header.Get("Accept-Encoding") != "identity" || r.Header.Get("Connection") != "close" && !r.Close {
			t.Errorf("headers %v", r.Header)
		}
		http.Redirect(w, r, strings.Replace(target.URL, "127.0.0.1", "localhost", 1)+"/x", http.StatusFound)
	}))
	defer front.Close()
	header := http.Header{}
	header.Set("Authorization", "Bearer tok")
	resp, err := Urlopen(&Request{Method: "GET", URL: front.URL, Header: header}, 5*time.Second)
	if err != nil || string(resp.Body) != `{"method": "GET"}` || auth != "Bearer tok" {
		t.Fatalf("GET: %v %v %q", resp, err, auth)
	}
	_, err = Urlopen(&Request{Method: "PATCH", URL: front.URL, Header: header, Body: []byte("{}")}, 5*time.Second)
	var he *HTTPError
	if !errors.As(err, &he) || he.Code != 302 || he.Msg != "Found" {
		t.Fatalf("a PATCH's redirect is an HTTPError: %v", err)
	}
	_, err = BuildOpener()(&Request{Method: "GET", URL: front.URL, Header: header}, 5*time.Second)
	if !errors.As(err, &he) || he.Code != 302 || !strings.HasSuffix(he.Header.Get("Location"), "/x") {
		t.Fatalf("no redirect followed: %v", err)
	}
}

func TestTheOpenersExceptions(t *testing.T) {
	slow := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		time.Sleep(300 * time.Millisecond)
	}))
	defer slow.Close()
	_, err := Urlopen(&Request{Method: "GET", URL: slow.URL}, 50*time.Millisecond)
	var te *TimeoutError
	if !errors.As(err, &te) || err.Error() != "timed out" {
		t.Fatalf("a slow answer: %v", err)
	}
	listener, _ := net.Listen("tcp", "127.0.0.1:0")
	addr := listener.Addr().String()
	listener.Close()
	_, err = Urlopen(&Request{Method: "GET", URL: "http://" + addr}, time.Second)
	if err == nil || err.Error() != "<urlopen error [Errno 111] Connection refused>" {
		t.Fatalf("a refused connection: %v", err)
	}
	notFound := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		w.WriteHeader(404)
		w.Write([]byte(`{"message": "Not Found"}`))
	}))
	defer notFound.Close()
	_, err = Urlopen(&Request{Method: "GET", URL: notFound.URL}, time.Second)
	var he *HTTPError
	if !errors.As(err, &he) || err.Error() != "HTTP Error 404: Not Found" || string(he.Body) != `{"message": "Not Found"}` {
		t.Fatalf("a 404: %v", err)
	}
}

// #3675: each answer's X-RateLimit headers are kept for its token, a refusal's too.
func TestEachAnswerKeepsItsTokensCallsLeft(t *testing.T) {
	Rate.Clear()
	defer Rate.Clear()
	left := "4321"
	o := &opener{answer: func(req *Request) (*Response, error) {
		header := http.Header{}
		header.Set("X-RateLimit-Remaining", left)
		header.Set("X-RateLimit-Limit", "5000")
		header.Set("X-RateLimit-Reset", "1790000000")
		if left == "0" {
			return nil, &HTTPError{URL: req.URL, Code: 404, Msg: "Not Found", Header: header, Body: []byte("{}")}
		}
		answer := jsonAnswer(pyjson.New("ok", true))
		answer.Header = header
		return answer, nil
	}}
	if _, ok := Rate.Left("tok"); ok {
		t.Fatal("nothing is known before an answer")
	}
	client := NewGitHub("o/r", "tok", false, o.open, nil, "")
	client.Request("GET", "/x", nil, "", false, false)
	got, ok := Rate.Left("tok")
	if !ok || got != (RateLeft{Remaining: 4321, Limit: 5000, Reset: time.Unix(1790000000, 0).UTC()}) {
		t.Fatalf("left %+v %v", got, ok)
	}
	left = "0"
	func() {
		defer func() { _ = recover() }()
		client.Request("GET", "/y", nil, "", false, false)
	}()
	if got, _ := Rate.Left("tok"); got.Remaining != 0 {
		t.Fatalf("a refusal's headers: %+v", got)
	}
	if _, ok := Rate.Left("other"); ok {
		t.Fatal("kept by token")
	}
}

// #3760: GraphQL's points are a limit of their own, so its answers never stand for REST's; each
// REST path's calls are counted, but not a 304 nor the limit's own refusal.
func TestRESTAndGraphQLLimitsAreKeptApartAndEachPathsCallsCounted(t *testing.T) {
	Rate.Clear()
	defer Rate.Clear()
	code, res, left := 200, "core", "4000"
	o := &opener{answer: func(req *Request) (*Response, error) {
		header := http.Header{}
		header.Set("X-RateLimit-Remaining", left)
		header.Set("X-RateLimit-Limit", "5000")
		header.Set("X-RateLimit-Reset", "1790000000")
		header.Set("X-RateLimit-Resource", res)
		if code != 200 {
			return nil, &HTTPError{URL: req.URL, Code: code, Msg: "no", Header: header, Body: []byte("{}")}
		}
		answer := jsonAnswer(pyjson.New("data", pyjson.New()))
		answer.Header = header
		return answer, nil
	}}
	client := NewGitHub("o/r", "tok", false, o.open, nil, "")
	call := func(method, path string) {
		defer func() { _ = recover() }()
		client.Request(method, path, nil, "", false, false)
	}
	call("GET", "/repos/o/r/actions/runs/123/jobs?per_page=100")
	call("GET", "/repos/o/r/actions/runs/456/jobs")
	call("GET", "/repos/o/r/issues?state=open")
	res, left = "graphql", "4900"
	call("POST", "/graphql")
	if got, _ := Rate.Left("tok"); got.Remaining != 4000 {
		t.Fatalf("GraphQL's answer stood for REST's: %+v", got)
	}
	if got, ok := Rate.LeftOf("tok", GraphQL); !ok || got.Remaining != 4900 {
		t.Fatalf("GraphQL's own: %+v %v", got, ok)
	}
	res, code, left = "core", 304, "3999"
	call("GET", "/repos/o/r/issues")
	code, left = 403, "0"
	call("GET", "/repos/o/r/issues")
	if got, _ := Rate.Left("tok"); got.Remaining != 0 {
		t.Fatalf("the refusal's reading: %+v", got)
	}
	spent := Rate.Take("tok", REST)
	want := map[string]int{"GET /actions/runs/{n}/jobs": 2, "GET /issues": 1}
	if len(spent) != len(want) || spent["GET /actions/runs/{n}/jobs"] != 2 || spent["GET /issues"] != 1 {
		t.Fatalf("spent %v, want %v", spent, want)
	}
	if again := Rate.Take("tok", REST); len(again) != 0 {
		t.Fatalf("taken once: %v", again)
	}
	if points := Rate.Take("tok", GraphQL); points["POST /graphql"] != 1 {
		t.Fatalf("GraphQL's calls: %v", points)
	}
}

// #3760: a call counts by method and path, without the query or repository prefix, numbers and
// SHAs as {n}; the costliest come first, ties by path.
func TestSpendPathAndTopSpent(t *testing.T) {
	for in, want := range map[string]string{
		API + "/repos/o/r/actions/workflows/bot-night.yml/runs?per_page=100&page=8":    "GET /actions/workflows/bot-night.yml/runs",
		API + "/repos/o/r/commits/0123456789abcdef0123456789abcdef01234567/check-runs": "GET /commits/{n}/check-runs",
		"/repos/o/r/contents/state.json?ref=_bot-state":                                "GET /contents/state.json",
		"/gists/abc123":    "GET /gists/abc123",
		API + "/repos/o/r": "GET /",
	} {
		if got := SpendPath("GET", in); got != want {
			t.Errorf("SpendPath(%q) = %q, want %q", in, got, want)
		}
	}
	total, top := TopSpent(map[string]int{"GET /b": 3, "GET /a": 3, "GET /c": 9, "GET /d": 1}, 3)
	if total != 16 || len(top) != 3 || top[0] != (PathCount{"GET /c", 9}) || top[1].Path != "GET /a" ||
		top[2].Path != "GET /b" {
		t.Fatalf("TopSpent: %d %v", total, top)
	}
}
