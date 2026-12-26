package gates

import (
	"fmt"
	"os"
	"strconv"
	"strings"
	"testing"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

type configGate = config.Gate

// testdata/python.json is bot/harness/gates.py's answers to the same calls.
func expected(t *testing.T) *pyjson.Object {
	t.Helper()
	data, err := os.ReadFile("testdata/python.json")
	if err != nil {
		t.Fatal(err)
	}
	v, err := pyjson.Loads(data)
	if err != nil {
		t.Fatal(err)
	}
	return v.(*pyjson.Object)
}

func results() []*GateResult {
	return []*GateResult{
		{Name: "unit", Run: "pnpm test", OK: true, ExitCode: 0, Seconds: 12.5, Tail: "fine"},
		{Name: "lint", Run: "eslint", ExitCode: 1, Seconds: 2.5, Tail: "boom", PreExisting: true},
		{Name: "e2e", Run: "cypress", ExitCode: 124, Seconds: 3.5, Tail: "slow", Inconclusive: true},
		{Name: "fmt", Run: "cargo fmt", ExitCode: 2, Seconds: 0.4},
		{Name: "late", Run: "x", ExitCode: -1, Seconds: 0.0, Skipped: "no time left"},
	}
}

func TestReportsAsPython(t *testing.T) {
	data := expected(t)
	rs := results()
	if got := Table(rs); got != data.Str("table") {
		t.Errorf("Table\n%s\nwant\n%s", got, data.Str("table"))
	}
	if got := FailuresText(rs); got != data.Str("failures") {
		t.Errorf("FailuresText\n%s\nwant\n%s", got, data.Str("failures"))
	}
	if Table(nil) != data.Str("empty_table") {
		t.Errorf("Table of none: %s", Table(nil))
	}
	for i, want := range data.List("dicts") {
		if got := rs[i].ToDict(); pyjson.Dumps(got) != pyjson.Dumps(want) {
			t.Errorf("ToDict %s, want %s", pyjson.Dumps(got), pyjson.Dumps(want))
		}
	}
	if Green(rs) {
		t.Error("a gate this change turned red is not green")
	}
	if !Green(rs[:3]) {
		t.Error("passed, pre-existing and inconclusive are green")
	}
}

// Only a gate that ran out of time is inconclusive, and only as a gate (`RunAll`): an install that
// times out (`RunGate` alone) still fails.
func TestRunAllMarksOnlyTheGatesThatTimedOutInconclusive(t *testing.T) {
	saved := RunGate
	t.Cleanup(func() { RunGate = saved })
	codes := map[string]int{"unit": TimedOut, "lint": 1, "fmt": 0}
	RunGate = func(g *configGate, _ string, _ map[string]string, _ *int) *GateResult {
		return &GateResult{Name: g.Name, ExitCode: codes[g.Name], OK: codes[g.Name] == 0}
	}
	rs := RunAll([]*configGate{{Name: "unit"}, {Name: "lint"}, {Name: "fmt"}}, ".", nil, nil)
	if !rs[0].Inconclusive || rs[1].Inconclusive || rs[2].Inconclusive {
		t.Errorf("inconclusive: %v %v %v", rs[0].Inconclusive, rs[1].Inconclusive, rs[2].Inconclusive)
	}
	late := &GateResult{Name: "late", ExitCode: TimedOut, Skipped: "no time left"}
	if late.TimedOutRun() || inconclusive(late).Inconclusive {
		t.Error("a gate skipped for want of time did not run out of time")
	}
	install := RunGate(&configGate{Name: "unit"}, ".", nil, nil)
	if install.Inconclusive || Green([]*GateResult{install}) {
		t.Error("an install that timed out fails")
	}
}

func TestATimedOutGateShowsItsLastLines(t *testing.T) {
	saved := TimeoutLines
	TimeoutLines = 2
	defer func() { TimeoutLines = saved }()
	table := Table([]*GateResult{{Name: "cargo tests", Run: "cargo test", ExitCode: TimedOut, Inconclusive: true,
		Seconds: 900, Tail: "compiling a\ncompiling b\ncompiling c\n(timed out after 900s)\n"}})
	want := "**cargo tests** ran out of time after 900s; its last lines:\n\n```\ncompiling c\n(timed out after 900s)\n```"
	if !strings.Contains(table, want) || strings.Contains(table, "compiling b") {
		t.Errorf("table:\n%s", table)
	}
}

// #6045: a gate that timed out in most of its last twenty builds is due an issue, once.
func TestNoteTimeoutsCountsTheLastTwentyBuilds(t *testing.T) {
	state := pyjson.New()
	build := func(timedOut bool) []string {
		return NoteTimeouts(state, []*GateResult{
			{Name: "cargo tests", ExitCode: map[bool]int{true: TimedOut}[timedOut], Inconclusive: timedOut, OK: !timedOut},
			{Name: "clippy", OK: true},
			{Name: "web tests", OK: true, Skipped: "nothing it reads changed"},
		})
	}
	for i := 1; i < TimeoutMost; i++ {
		if due := build(true); len(due) != 0 {
			t.Fatalf("build %d: due %v", i, due)
		}
	}
	if due := build(true); len(due) != 1 || due[0] != "cargo tests" {
		t.Fatalf("at most: due %v", due)
	}
	SetTimeoutIssue(state, "cargo tests", 77)
	for i := 0; i < TimeoutWindow; i++ {
		if due := build(true); len(due) != 0 {
			t.Fatalf("with its issue open: due %v", due)
		}
	}
	if timedOut, builds := TimedOutIn(state, "cargo tests"); timedOut != TimeoutWindow || builds != TimeoutWindow {
		t.Errorf("kept %d of %d", timedOut, builds)
	}
	if _, builds := TimedOutIn(state, "web tests"); builds != 0 {
		t.Error("a skipped gate ran in no build")
	}
	// Back under the line, the issue's number is dropped, so a relapse asks again.
	for i := 0; i < TimeoutWindow-TimeoutMost+1; i++ {
		build(false)
	}
	if state.Obj(TimeoutsKey).Obj("cargo tests").Has("issue") {
		t.Error("the issue's number is kept under the line")
	}
	if asked := AskedIssue(state, "cargo tests"); asked != 77 {
		t.Errorf("asked %d, want the dropped issue 77 (#6696)", asked)
	}
	relapsed := 0
	for i := 1; i <= TimeoutWindow && relapsed == 0; i++ {
		if due := build(true); len(due) == 1 {
			relapsed = i
		}
	}
	if relapsed == 0 {
		t.Error("a relapse is never due")
	}
}

func TestRunAllRecordsAScopedOutGateAsPassingWithoutRunningIt(t *testing.T) {
	saved := RunGate
	defer func() { RunGate = saved }()
	RunGate = func(*config.Gate, string, map[string]string, *int) *GateResult {
		t.Fatal("a scoped-out gate ran")
		return nil
	}
	rs := RunAll([]*config.Gate{{Name: "clippy", Run: "cargo clippy", Skip: "nothing it reads changed"}}, "", nil, nil)
	if len(rs) != 1 || !rs[0].OK || rs[0].Skipped != "nothing it reads changed" || !Green(rs) {
		t.Errorf("results: %+v", rs[0])
	}
}

func TestRunAllSkipsWithNoTimeLeft(t *testing.T) {
	ran := 0
	saved := RunGate
	t.Cleanup(func() { RunGate = saved })
	var timeouts []any
	RunGate = func(_ *configGate, _ string, _ map[string]string, timeoutS *int) *GateResult {
		ran++
		if timeoutS == nil {
			timeouts = append(timeouts, nil)
		} else {
			timeouts = append(timeouts, *timeoutS)
		}
		return &GateResult{OK: true}
	}
	gates := []*configGate{{Name: "a", Run: "x"}, {Name: "b", Run: "y"}}
	left := []float64{120.9, 59.9}
	out := RunAll(gates, ".", nil, func() float64 { l := left[0]; left = left[1:]; return l })
	if ran != 1 || out[1].Skipped != "no time left" || out[1].ExitCode != -1 || out[1].OK {
		t.Errorf("skipped: %+v", out[1])
	}
	RunAll(gates, ".", nil, nil)
	if !pyjson.Equal(timeouts, []any{120, nil, nil}) {
		t.Errorf("timeouts %v", timeouts)
	}
}

func TestRunIsSubprocessRun(t *testing.T) {
	dir := t.TempDir()
	env := map[string]string{"PATH": os.Getenv("PATH"), "ONLY": "this"}
	p := run([]string{"bash", "-c", `printf 'a\r\nb\rc'; printf 'err' >&2; echo "$ONLY ${HOME:-nohome}" > f; exit 3`},
		dir, env, 30*time.Second)
	if p.timedOut || p.code != 3 || py.Universal(py.DecodeReplace(p.stdout)) != "a\nb\nc" || string(p.stderr) != "err" {
		t.Errorf("run: %+v", p)
	}
	if got, _ := os.ReadFile(dir + "/f"); string(got) != "this nohome\n" {
		t.Errorf("the child has exactly env, in cwd: %q", got)
	}
	p = run([]string{"bash", "-c", "kill -TERM $$"}, dir, env, 30*time.Second)
	if p.code != -15 {
		t.Errorf("a signal is minus its number: %d", p.code)
	}
	started := time.Now()
	p = run([]string{"bash", "-c", "printf partial; sleep 30"}, dir, env, time.Second)
	if !p.timedOut || string(p.stdout) != "partial" || time.Since(started) > 10*time.Second {
		t.Errorf("timeout: %+v after %s", p, time.Since(started))
	}
	// A background process that keeps the pipe open holds the run until the timeout, as
	// communicate() does; then it returns without waiting for that process.
	started = time.Now()
	p = run([]string{"bash", "-c", "sleep 30 & echo started"}, dir, env, 2*time.Second)
	if !p.timedOut || !strings.HasPrefix(string(p.stdout), "started") || time.Since(started) > 10*time.Second {
		t.Errorf("held pipe: %+v after %s", p, time.Since(started))
	}
}

// The cargo tests' gate runs out of time in nearly every build (`rest_minutes`): what its shell started must
// end with it, or cargo's rustc processes compile on beside the web's tests and the next model call.
func TestAGateOutOfTimeTakesWhatItStartedWithIt(t *testing.T) {
	dir := t.TempDir()
	gate := &configGate{Name: "cargo tests", Run: "x", TimeoutMinutes: 1}
	limit := 1
	saved := MinSeconds
	MinSeconds = 1
	t.Cleanup(func() { MinSeconds = saved })
	gate.Run = "(echo $BASHPID > pid; exec sleep 60) && true"
	if r := runGate(gate, dir, map[string]string{"PATH": os.Getenv("PATH")}, &limit); r.ExitCode != TimedOut {
		t.Fatalf("not out of time: %+v", r)
	}
	data, err := os.ReadFile(dir + "/pid")
	if err != nil {
		t.Fatal(err)
	}
	pid, err := strconv.Atoi(strings.TrimSpace(string(data)))
	if err != nil {
		t.Fatal(err)
	}
	for end := time.Now().Add(10 * time.Second); ; time.Sleep(20 * time.Millisecond) {
		stat, err := os.ReadFile(fmt.Sprintf("/proc/%d/stat", pid))
		if err != nil || strings.Contains(string(stat), ") Z ") {
			return // gone, or dead and not yet reaped
		}
		if time.Now().After(end) {
			t.Fatalf("still running: %s", stat)
		}
	}
}
