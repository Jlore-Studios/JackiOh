// Package gates is bot/harness/gates.py.
//
// The repository's own checks, run in a worktree after each build pass.
//
// The list is `gates` in `.harness/config.json`. It is never widened by the bot: a red gate the
// bot cannot fix is reported, not skipped. A gate that is also red on the untouched base is marked
// pre-existing, so the change is not blamed for it. A gate that runs out of time fails, with its last
// lines in the run's summary (#6045): a limit nothing can meet is a bug in the limit, and a timeout
// that passed as "inconclusive" let 188 of 211 builds through untested. It never runs again on the
// base, where it would only time out too and pass as pre-existing. A gate with a `scope` runs only
// for what the change touches (scope.go); CI on the pull request runs every check before anything
// merges.
package gates

import (
	"fmt"
	"strings"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/redact"
)

var TailChars int = 6000

// TimeoutLines is how many of a timed-out gate's last lines the run's summary shows.
var TimeoutLines = 20

// TimedOut is the exit code `run_gate` gives a gate that ran out of time (as `timeout(1)` does).
var TimedOut int = 124

type GateResult struct {
	Name        string
	Run         string
	OK          bool
	ExitCode    int
	Seconds     float64
	Tail        string
	PreExisting bool
	Skipped     string
}

// TimedOutRun is a gate that ran out of time (`run_gate` gives it timeout(1)'s exit code).
func (x *GateResult) TimedOutRun() bool {
	return x.ExitCode == TimedOut && x.Skipped == ""
}

func (x *GateResult) ToDict() *pyjson.Object {
	return pyjson.New("name", x.Name, "run", x.Run, "ok", x.OK, "exit_code", x.ExitCode,
		"seconds", x.Seconds, "tail", x.Tail, "pre_existing", x.PreExisting, "skipped", x.Skipped)
}

// RunGate is gates.run_gate; a variable so the tests can replace it.
var RunGate = runGate

func runGate(gate *config.Gate, cwd string, env map[string]string, timeoutS *int /* = None */) *GateResult {
	started := time.Now()
	limit := gate.TimeoutMinutes * 60
	if timeoutS != nil && *timeoutS != 0 {
		limit = min(gate.TimeoutMinutes*60, *timeoutS)
	}
	var output string
	var code int
	proc := run([]string{"bash", "-c", gate.Run}, cwd, env, time.Duration(max(30, limit))*time.Second)
	if !proc.timedOut {
		output = py.Universal(py.DecodeReplace(proc.stdout))
		if len(proc.stderr) > 0 {
			output += "\n" + py.Universal(py.DecodeReplace(proc.stderr))
		}
		code = proc.code
	} else {
		output = py.DecodeReplace(proc.stdout) + "\n" + py.DecodeReplace(proc.stderr) + fmt.Sprintf("\n(timed out after %ds)", limit)
		code = TimedOut
	}
	return &GateResult{
		Name:     gate.Name,
		Run:      gate.Run,
		OK:       code == 0,
		ExitCode: code,
		Seconds:  py.RoundN(time.Since(started).Seconds(), 1),
		Tail:     redact.Redact(py.SliceFrom(output, -TailChars), nil),
	}
}

// RunAll is every gate in order. A gate with no time left is recorded as skipped, never as passed; a
// gate `ForChange` scoped out is recorded as skipped and passing, never run.
func RunAll(gates []*config.Gate, cwd string, env map[string]string, secondsLeft func() float64 /* = None */) []*GateResult {
	results := []*GateResult{}
	for _, gate := range gates {
		if gate.Skip != "" {
			results = append(results, &GateResult{Name: gate.Name, Run: gate.Run, OK: true, Skipped: gate.Skip})
			continue
		}
		if secondsLeft != nil {
			left := secondsLeft()
			if left < 60 {
				results = append(results, &GateResult{Name: gate.Name, Run: gate.Run, OK: false, ExitCode: -1,
					Seconds: 0.0, Tail: "", Skipped: "no time left"})
				continue
			}
			seconds := int(left)
			results = append(results, RunGate(gate, cwd, env, &seconds))
			continue
		}
		results = append(results, RunGate(gate, cwd, env, nil))
	}
	return results
}

// Green is true when every gate passed or was already red on the base.
func Green(results []*GateResult) bool {
	for _, r := range results {
		if !(r.OK || r.PreExisting) {
			return false
		}
	}
	return true
}

func Table(results []*GateResult) string {
	if len(results) == 0 {
		return "_No gates ran._"
	}
	rows := []string{"| Gate | Result | Time |", "|---|---|---|"}
	var timedOut []string
	for _, r := range results {
		var verdict string
		switch {
		case r.Skipped != "":
			verdict = "skipped (" + r.Skipped + ")"
		case r.OK:
			verdict = "pass"
		case r.TimedOutRun():
			verdict = "**timed out**"
			timedOut = append(timedOut, fmt.Sprintf("**%s** timed out after %.0fs; its last lines:\n\n```\n%s\n```",
				r.Name, r.Seconds, lastLines(r.Tail, TimeoutLines)))
		case r.PreExisting:
			verdict = fmt.Sprintf("fail (exit %d), also red on main", r.ExitCode)
		default:
			verdict = fmt.Sprintf("**fail** (exit %d)", r.ExitCode)
		}
		rows = append(rows, fmt.Sprintf("| %s (`%s`) | %s | %.0fs |", r.Name, r.Run, verdict, r.Seconds))
	}
	return strings.Join(append([]string{strings.Join(rows, "\n")}, timedOut...), "\n\n")
}

// lastLines is the last `n` lines of `text`, without a trailing blank.
func lastLines(text string, n int) string {
	lines := strings.Split(strings.TrimRight(text, "\n"), "\n")
	return strings.Join(lines[max(0, len(lines)-n):], "\n")
}

// FailuresText is the output of every gate this change turned red, for the next build pass.
func FailuresText(results []*GateResult) string {
	parts := []string{}
	for _, r := range results {
		if r.OK || r.PreExisting {
			continue
		}
		tail := r.Tail
		if tail == "" {
			tail = r.Skipped
		}
		parts = append(parts, fmt.Sprintf("### %s: `%s` exited %d\n\n%s", r.Name, r.Run, r.ExitCode, tail))
	}
	return strings.Join(parts, "\n\n")
}
