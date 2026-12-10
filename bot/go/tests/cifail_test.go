package tests

import (
	"archive/zip"
	"bytes"
	"testing"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/fakes"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/runner"
)

// cifailZip is an upload of .github/actions/failures: the zip of one failures.json.
func cifailZip(t *testing.T, body string) []byte {
	t.Helper()
	var buf bytes.Buffer
	archive := zip.NewWriter(&buf)
	w, err := archive.Create("failures.json")
	if err != nil {
		t.Fatal(err)
	}
	if _, err := w.Write([]byte(body)); err != nil {
		t.Fatal(err)
	}
	if err := archive.Close(); err != nil {
		t.Fatal(err)
	}
	return buf.Bytes()
}

// #6010: the CI fix of a pull request whose `rust (test engine)` is red is told the failing test's
// name and the command that replays it, which the harness fetched from the job's failures.json with
// its own token: the run cannot open the job's log, and need not replay the group to learn them.
func TestCIFail_ACIFixPromptHoldsTheFailingTestsName(t *testing.T) {
	h, pr, head := ciEarlyCleared(t)
	h.gh.Artifacts["900"] = []*pyjson.Object{
		pyjson.New("id", 61, "name", "failures-rust-test-engine", "expired", false)}
	h.gh.ArtifactZips[61] = cifailZip(t, `{"job": "rust (test engine)", "count": 1, "text": `+
		`"rules::r58_trap_fires_on_the_opponents_turn\n  thread 'rules::r58_trap_fires_on_the_opponents_turn' panicked at crates/engine/tests/rules.rs:9:5:\n  `+
		`replay: cargo test --workspace --test rules -- --exact rules::r58_trap_fires_on_the_opponents_turn"}`)
	ciEarlyStop(t, h, pr, head, 900)
	fakes.PushBranch(h.origin, h.root, "main", map[string]string{"README.md": "news\n"})
	crossNextRun(h, "779")
	r := workFake(map[string]runner.Handler{"revise": workBuilder(map[string]string{}, ciEarlyPass)})
	planned, _ := h.night(r)
	feedback := planned.Str("feedback")
	assertIn(t, "## Job: rust (test engine) (failure)", feedback)
	assertIn(t, "Failing tests (the job's failures.json", feedback)
	assertIn(t, "rules::r58_trap_fires_on_the_opponents_turn", feedback)
	assertIn(t, "replay: cargo test --workspace --test rules -- --exact", feedback)
	assertNotIn(t, "log of job 9001", feedback)
}

// A red job that left no failures.json gets its failed step's last lines, as before #6010.
func TestCIFail_AJobWithNoFailuresJSONGetsItsLogsTail(t *testing.T) {
	h, pr, head := ciEarlyCleared(t)
	ciEarlyStop(t, h, pr, head, 900)
	fakes.PushBranch(h.origin, h.root, "main", map[string]string{"README.md": "news\n"})
	crossNextRun(h, "779")
	r := workFake(map[string]runner.Handler{"revise": workBuilder(map[string]string{}, ciEarlyPass)})
	planned, _ := h.night(r)
	feedback := planned.Str("feedback")
	assertIn(t, "The last lines of the failed step's log (the job left no failures.json)", feedback)
	assertIn(t, "log of job 9001", feedback)
}
