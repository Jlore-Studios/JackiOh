// Package gates is bot/harness/gates.py.
//
// The repository's own checks, run in a worktree after each build pass.
//
// The list is `gates` in `.harness/config.json`. It is never widened by the bot: a red gate the
// bot cannot fix is reported, not skipped. A gate that is also red on the untouched base is marked
// pre-existing, so the change is not blamed for it. A gate that runs out of time is inconclusive: it
// said nothing about the change, so it neither blocks it nor runs again on the base (which would only
// time out too), and treated as red it would send a model to fix what the change did not cause. It is
// counted instead (timeouts.go, #6045): a gate that runs out of time in most of its last builds gets
// one issue for a person, so a limit nothing can meet is seen within a day. A gate with a `scope`
// runs only what `scripts/ci-scope.sh` turns on for the change (scope.go); CI on the pull request
// runs every check before anything merges.
package gates

import (
	"fmt"
	"slices"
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

// MinSeconds is the least time a gate is given, whatever is left.
var MinSeconds = 30

type GateResult struct {
	Name        string
	Run         string
	OK          bool
	ExitCode    int
	Seconds     float64
	Tail        string
	PreExisting bool
	Skipped     string
	// Inconclusive: it ran out of time, so it says nothing either way (`RunAll`).
	Inconclusive bool
	// Unfit are the parts of a gate that runs in parts (`config.Gate.Parts`) that did not fit its
	// time: the one that was running when it ran out, and every one after it.
	Unfit []string
	// LeftToCI: it ran out of time only after every part that tests a crate the change touches
	// passed, so only the others were left to CI (#6310). Still inconclusive, but not counted as
	// running out of time (`NoteTimeouts`).
	LeftToCI bool
	// Rested: `LeftToCI` because the groups of crates the change does not touch had their
	// `rest_minutes` (`config.Gate.RestMinutes`, #148) or are Cold (`config.GatePart`, #8277), not because
	// the gate's whole time ran out.
	Rested bool
}

// TimedOutRun is a gate that ran out of time (`run_gate` gives it timeout(1)'s exit code).
func (x *GateResult) TimedOutRun() bool {
	return x.ExitCode == TimedOut && x.Skipped == ""
}

func (x *GateResult) ToDict() *pyjson.Object {
	unfit := make([]any, len(x.Unfit))
	for i, name := range x.Unfit {
		unfit[i] = name
	}
	d := pyjson.New("name", x.Name, "run", x.Run, "ok", x.OK, "exit_code", x.ExitCode,
		"seconds", x.Seconds, "tail", x.Tail, "pre_existing", x.PreExisting, "skipped", x.Skipped,
		"inconclusive", x.Inconclusive, "unfit", unfit, "left_to_ci", x.LeftToCI)
	if x.Rested {
		d.Set("rested", true) // only when set, so every other result reads as before (#148)
	}
	return d
}

// FromDict is the result `ToDict` wrote, as a run's result file and a kept build hold it.
func FromDict(g *pyjson.Object) *GateResult {
	return &GateResult{
		Name:         py.Str(g.Get("name")),
		Run:          py.Str(g.Get("run")),
		OK:           g.Truthy("ok"),
		ExitCode:     g.Int("exit_code"),
		Seconds:      g.Float("seconds"),
		Tail:         py.OrStr(g.Get("tail"), ""),
		PreExisting:  g.Truthy("pre_existing"),
		Skipped:      py.OrStr(g.Get("skipped"), ""),
		Inconclusive: g.Truthy("inconclusive"),
		Unfit:        pyjson.Strings(g.GetOr("unfit", []any{})),
		LeftToCI:     g.Truthy("left_to_ci"),
		Rested:       g.Truthy("rested"),
	}
}

// RestUnit is one of `rest_minutes`' minutes; a variable so the tests can shorten it.
var RestUnit = time.Minute

// RunGate is gates.run_gate; a variable so the tests can replace it.
var RunGate = runGate

// runGate runs the gate's command, or each of its parts in order (`config.Gate.Parts`), inside the
// gate's time: `timeout_minutes`, or `timeoutS` when that is less. The parts share that one budget:
// the first to fail ends the gate with its exit code, and when the time runs out the part that was
// running and those after it are the result's `Unfit`. When at least one part finished and none of
// the unfit ones tests a crate the change touches, the result is `LeftToCI`. A Cold part is never
// started: it and those after it are left to CI (#8277).
func runGate(gate *config.Gate, cwd string, env map[string]string, timeoutS *int /* = None */) *GateResult {
	started := time.Now()
	limit := gate.TimeoutMinutes * 60
	if timeoutS != nil && *timeoutS != 0 {
		limit = min(gate.TimeoutMinutes*60, *timeoutS)
	}
	budget := time.Duration(max(MinSeconds, limit)) * time.Second
	parts := gate.Parts
	if len(parts) == 0 {
		parts = []config.GatePart{{Run: gate.Run}}
	}
	var output string
	var code int
	var unfit []string
	leftToCI, rested := false, false
	var restFrom time.Time // when the first part of a crate the change does not touch began (`RestMinutes`)
	for i, part := range parts {
		left := budget - time.Since(started)
		resting := false
		if gate.RestMinutes != nil && len(gate.Parts) > 0 && !part.Touched {
			if restFrom.IsZero() {
				restFrom = time.Now()
			}
			if rest := time.Duration(*gate.RestMinutes)*RestUnit - time.Since(restFrom); rest < left {
				left, resting = rest, true
			}
		}
		if part.Cold {
			output += "\n(the groups of crates the change does not touch that need their own compile are left to CI)"
			code, leftToCI, rested = TimedOut, true, true
			unfit = append(unfit, names(parts[i:])...)
			break
		}
		var proc completed
		if left > 0 {
			proc = run([]string{"bash", "-c", part.Run}, cwd, env, left)
		} else {
			proc.timedOut = true
		}
		if part.Name != "" {
			output += fmt.Sprintf("\n== %s: %s\n", part.Name, part.Run)
		}
		if proc.timedOut && resting {
			// Every group of the crates the change touches passed; the rest are CI's (#148).
			output += py.DecodeReplace(proc.stdout) + "\n" + py.DecodeReplace(proc.stderr) +
				fmt.Sprintf("\n(the groups of crates the change does not touch had their %d minute(s), `rest_minutes`)",
					*gate.RestMinutes)
			code, leftToCI, rested = TimedOut, true, true
			unfit = append(unfit, names(parts[i:])...)
			break
		}
		if proc.timedOut {
			output += py.DecodeReplace(proc.stdout) + "\n" + py.DecodeReplace(proc.stderr) + fmt.Sprintf("\n(timed out after %ds)", limit)
			code = TimedOut
			leftToCI = len(gate.Parts) > 0 && i > 0
			unfit = append(unfit, names(parts[i:])...)
			leftToCI = leftToCI && !slices.ContainsFunc(parts[i:], func(p config.GatePart) bool { return p.Touched })
			break
		}
		output += py.Universal(py.DecodeReplace(proc.stdout))
		if len(proc.stderr) > 0 {
			output += "\n" + py.Universal(py.DecodeReplace(proc.stderr))
		}
		if code = proc.code; code != 0 {
			break
		}
	}
	return &GateResult{
		Name:     gate.Name,
		Run:      gate.Run,
		OK:       code == 0,
		ExitCode: code,
		Seconds:  py.RoundN(time.Since(started).Seconds(), 1),
		Tail:     redact.Redact(py.SliceFrom(output, -TailChars), nil),
		Unfit:    unfit,
		LeftToCI: leftToCI,
		Rested:   rested,
	}
}

// names are the names of `parts`; a gate that runs as one command has a part with none.
func names(parts []config.GatePart) []string {
	var out []string
	for _, p := range parts {
		if p.Name != "" {
			out = append(out, p.Name)
		}
	}
	return out
}

// RunAll is every gate in order. A gate with no time left is recorded as skipped, never as passed; a
// gate `ForChange` scoped out is recorded as skipped and passing, never run; and one that ran out of
// time is inconclusive. Only the gates run here: an install that times out still fails.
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
			results = append(results, inconclusive(RunGate(gate, cwd, env, &seconds)))
			continue
		}
		results = append(results, inconclusive(RunGate(gate, cwd, env, nil)))
	}
	return results
}

func inconclusive(result *GateResult) *GateResult {
	result.Inconclusive = result.TimedOutRun()
	return result
}

// Green is true when every gate passed, was already red on the base, or ran out of time.
func Green(results []*GateResult) bool {
	for _, r := range results {
		if !(r.OK || r.PreExisting || r.Inconclusive) {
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
		case r.Inconclusive && r.Rested:
			verdict = "passed every group of the crates the change touches; the rest is left to CI " +
				"(not run: " + strings.Join(r.Unfit, ", ") + ")"
		case r.Inconclusive && r.LeftToCI:
			verdict = "passed every group of the crates the change touches; out of time for the rest, left to CI" +
				" (did not fit: " + strings.Join(r.Unfit, ", ") + ")"
		case r.Inconclusive:
			verdict = "timed out: inconclusive, left to CI"
			note := fmt.Sprintf("**%s** ran out of time after %.0fs", r.Name, r.Seconds)
			if len(r.Unfit) > 0 {
				verdict += " (did not fit: " + strings.Join(r.Unfit, ", ") + ")"
				note += ", before it could finish " + strings.Join(r.Unfit, ", ")
			}
			timedOut = append(timedOut, fmt.Sprintf("%s; its last lines:\n\n```\n%s\n```", note,
				lastLines(r.Tail, TimeoutLines)))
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
		if r.OK || r.PreExisting || r.Inconclusive {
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
