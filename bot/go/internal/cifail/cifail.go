// Package cifail is what a CI fix is told about a red job (#6010): its failing tests, from the
// `failures.json` the job uploaded, or else the last lines of its failed step's log.
//
// A test job that fails in ci.yml or super.yml runs .github/actions/failures, which has
// scripts/failures.py write each failing test's name, its error and the command that replays it,
// at most 4 KB, into failures.json, uploaded as the artifact `failures-<slug>`. The harness fetches
// them with its own token before the run, so the model starts from the failing test's name instead
// of replaying a whole fuzz quarter or e2e shard to learn it. A job with none (it ran no tests, or
// what failed was a build or a lint) gives the last TailLines of its failed step instead.
//
// What reaches the prompt is test output of our own code: a fork's pull request gets none of it,
// as the action uploads nothing for one and Blocks reads nothing of a run whose head is outside
// the repository.
package cifail

import (
	"archive/zip"
	"bytes"
	"encoding/json"
	"io"
	"strings"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/gh"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

// Prefix is the artifacts' names' (.github/actions/failures), File the one file each holds.
const (
	Prefix = "failures-"
	File   = "failures.json"
)

// FileBytes is the most one failures.json may hold (scripts/failures.py FILE_BYTES): a larger one
// is not ours, and is skipped.
const FileBytes = 4096

// TailLines is how much of a failed step's log a job with no failures.json gives (#6010), and
// TailChars the most of it, when its lines are long.
const (
	TailLines = 60
	TailChars = 6000
)

// LogChars is how much of a job's log is fetched to find that step's end in: past it come the
// job's cleanup steps, which can run long.
const LogChars = 60000

// errorMark is how GitHub's log marks the line where a step failed.
const errorMark = "##[error]"

// Failures is one job's failures.json.
type Failures struct {
	Job   string `json:"job"`
	Count int    `json:"count"`
	Text  string `json:"text"`
}

// Blocks is each failed job's failures.json in run `runID`, by the job's name. None when the run's
// head is outside `repo` (a fork's), and none of an artifact that is gone or unreadable: its job
// falls back to its log.
func Blocks(g gh.Client, runID any, repo string) map[string]Failures {
	found := map[string]Failures{}
	if g == nil || !pyjson.Truthy(runID) {
		return found
	}
	if _, failed := herr.Catch[*herr.GitHubError](func() {
		if repo != "" {
			run := g.GetRun(runID)
			if head, _ := run.Obj("head_repository").Get("full_name").(string); head != "" && head != repo {
				return
			}
		}
		for _, artifact := range g.ListArtifacts(runID) {
			name := py.Str(artifact.Get("name"))
			if !strings.HasPrefix(name, Prefix) || artifact.Truthy("expired") {
				continue
			}
			var data []byte
			if _, gone := herr.Catch[*herr.GitHubError](func() { data = g.DownloadArtifact(artifact.Get("id")) }); gone {
				continue
			}
			if f, ok := FromZip(data); ok {
				found[f.Job] = f
			}
		}
	}); failed {
		return found
	}
	return found
}

// FromZip is the failures.json in an artifact's zip, when it holds one we wrote.
func FromZip(data []byte) (Failures, bool) {
	archive, err := zip.NewReader(bytes.NewReader(data), int64(len(data)))
	if err != nil {
		return Failures{}, false
	}
	for _, member := range archive.File {
		if member.Name != File || member.UncompressedSize64 > FileBytes {
			continue
		}
		r, err := member.Open()
		if err != nil {
			return Failures{}, false
		}
		raw, err := io.ReadAll(io.LimitReader(r, FileBytes+1))
		r.Close()
		if err != nil || len(raw) > FileBytes {
			return Failures{}, false
		}
		var f Failures
		if json.Unmarshal(raw, &f) != nil || f.Job == "" || strings.TrimSpace(f.Text) == "" {
			return Failures{}, false
		}
		return f, true
	}
	return Failures{}, false
}

// Tail is the last TailLines of a job's log up to its failed step's end: the first line GitHub
// marks `##[error]`, which the job's cleanup steps follow; with no such line, the log's end.
func Tail(log string) string {
	lines := strings.Split(strings.TrimRight(log, "\n"), "\n")
	end := len(lines)
	for i, line := range lines {
		if strings.Contains(line, errorMark) {
			end = i + 1
			break
		}
	}
	return py.SliceFrom(strings.Join(lines[max(0, end-TailLines):end], "\n"), -TailChars)
}

// ForJob is what a prompt shows of the red job `name`: its failing tests when its failures.json
// was found, else the tail of its log (`log`, read only then).
func ForJob(blocks map[string]Failures, name string, log func() string) string {
	if f, ok := blocks[name]; ok {
		return "Failing tests (the job's failures.json; each replay command runs one alone):\n\n" + f.Text
	}
	return "The last lines of the failed step's log (the job left no failures.json):\n\n" + Tail(log())
}
