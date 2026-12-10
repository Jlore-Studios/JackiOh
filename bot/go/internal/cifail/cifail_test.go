package cifail_test

import (
	"archive/zip"
	"bytes"
	"fmt"
	"strings"
	"testing"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/cifail"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/fakes"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

func zipped(t *testing.T, name, body string) []byte {
	t.Helper()
	var buf bytes.Buffer
	archive := zip.NewWriter(&buf)
	w, err := archive.Create(name)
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

const engine = `{"job": "rust (test engine)", "count": 1, "text": "rules::r58_trap\n  replay: cargo test --workspace --test rules -- --exact rules::r58_trap"}`

// world is run 7 of the repository, its artifacts the failures of `rust (test engine)`, one of
// another name, one expired and one that is not a failures.json.
func world(t *testing.T, head string) *fakes.FakeGitHub {
	g := fakes.NewFakeGitHub()
	g.Runs.Set("7", pyjson.New("id", 7, "head_repository", pyjson.New("full_name", head)))
	g.Artifacts["7"] = []*pyjson.Object{
		pyjson.New("id", 1, "name", "failures-rust-test-engine", "expired", false),
		pyjson.New("id", 2, "name", "web-build", "expired", false),
		pyjson.New("id", 3, "name", "failures-web-unit-1-4", "expired", true),
		pyjson.New("id", 4, "name", "failures-e2e-smoke-1-4", "expired", false),
		pyjson.New("id", 5, "name", "failures-e2e-smoke-2-4", "expired", false),
	}
	g.ArtifactZips[1] = zipped(t, "failures.json", engine)
	g.ArtifactZips[2] = zipped(t, "failures.json", `{"job": "web build", "count": 1, "text": "not read"}`)
	g.ArtifactZips[3] = zipped(t, "failures.json", `{"job": "web (unit 1/4)", "count": 1, "text": "gone"}`)
	g.ArtifactZips[4] = zipped(t, "other.txt", `{"job": "e2e smoke (1/4)", "count": 1, "text": "x"}`)
	// 5 is missing: its download is a 404.
	return g
}

func TestBlocksReadsEachFailedJobsFailuresJSON(t *testing.T) {
	blocks := cifail.Blocks(world(t, "o/r"), 7, "o/r")
	if len(blocks) != 1 || !strings.Contains(blocks["rust (test engine)"].Text, "rules::r58_trap") {
		t.Fatalf("blocks = %v", blocks)
	}
	// A run that does not say where its head is (as the tests' fakes leave it) is the repository's.
	g := world(t, "o/r")
	g.Runs.Set("7", pyjson.New("id", 7))
	if blocks := cifail.Blocks(g, 7, "o/r"); len(blocks) != 1 {
		t.Fatalf("no head repository: blocks = %v", blocks)
	}
}

// A fork's run gives nothing to the prompt (#6010): its test names and output are outside text.
func TestBlocksReadNothingOfAForksRun(t *testing.T) {
	if blocks := cifail.Blocks(world(t, "someone/fork"), 7, "o/r"); len(blocks) != 0 {
		t.Fatalf("blocks = %v", blocks)
	}
	if blocks := cifail.Blocks(world(t, "o/r"), 8, "o/r"); len(blocks) != 0 {
		t.Fatalf("an unknown run: blocks = %v", blocks)
	}
}

func TestFromZipRefusesWhatWeDidNotWrite(t *testing.T) {
	big := fmt.Sprintf(`{"job": "j", "count": 1, "text": %q}`, strings.Repeat("x", cifail.FileBytes))
	for name, data := range map[string][]byte{
		"not a zip":   []byte("plain"),
		"too large":   zipped(t, "failures.json", big),
		"not JSON":    zipped(t, "failures.json", "{"),
		"no job":      zipped(t, "failures.json", `{"count": 1, "text": "x"}`),
		"empty text":  zipped(t, "failures.json", `{"job": "j", "count": 0, "text": "  "}`),
		"wrong entry": zipped(t, "x/failures.json", engine),
	} {
		if f, ok := cifail.FromZip(data); ok {
			t.Errorf("%s: read %v", name, f)
		}
	}
}

// With no failures.json, the failed step's last TailLines lines: up to the line GitHub marks
// `##[error]`, not the cleanup steps after it.
func TestForJobFallsBackToTheFailedStepsLastLines(t *testing.T) {
	var lines []string
	for i := 1; i <= 100; i++ {
		lines = append(lines, fmt.Sprintf("line %d", i))
	}
	lines = append(lines, "##[error]Process completed with exit code 101.", "Post job cleanup.", "cleanup")
	got := cifail.ForJob(nil, "rust (test engine)", func() string { return strings.Join(lines, "\n") })
	if !strings.Contains(got, "line 42\n") || strings.Contains(got, "line 41\n") ||
		!strings.Contains(got, "exit code 101") || strings.Contains(got, "cleanup") {
		t.Fatalf("got %q", got)
	}
	if got := cifail.Tail("a\nb\n"); got != "a\nb" {
		t.Fatalf("no error line: %q", got)
	}
	if got := cifail.Tail(strings.Repeat("y", 2*cifail.TailChars)); len(got) != cifail.TailChars {
		t.Fatalf("long lines: %d chars", len(got))
	}
	read := false
	got = cifail.ForJob(map[string]cifail.Failures{"j": {Job: "j", Count: 1, Text: "the test"}}, "j",
		func() string { read = true; return "" })
	if read || !strings.HasSuffix(got, "the test") {
		t.Fatalf("got %q (log read: %v)", got, read)
	}
}
