package gates

import (
	"os"
	"os/exec"
	"path/filepath"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

// fixtureMembers is the workspace as `cargo metadata` gave it (testdata/metadata.json, rooted at /repo).
func fixtureMembers(t *testing.T) []Member {
	t.Helper()
	raw, err := os.ReadFile(filepath.Join("testdata", "metadata.json"))
	if err != nil {
		t.Fatal(err)
	}
	members, err := ParseMetadata(raw, "/repo")
	if err != nil {
		t.Fatal(err)
	}
	return members
}

func committedGates(t *testing.T) []*config.Gate {
	t.Helper()
	return config.Load("", map[string]string{}).Gates
}

func gateNamed(t *testing.T, gs []*config.Gate, name string) *config.Gate {
	t.Helper()
	for _, g := range gs {
		if g.Name == name {
			return g
		}
	}
	t.Fatalf("no gate named %s", name)
	return nil
}

func partNames(g *config.Gate) []string {
	names := make([]string, len(g.Parts))
	for i, p := range g.Parts {
		names[i] = p.Name
	}
	return names
}

// scopeRepo is a git repository holding the committed scripts/ci-scope.sh, .github/ci/matrix.py and
// the files matrix.py reads (rust-test.toml, ci-shards.toml, the crates' manifests), with one commit
// that changes `files` on top of its base. Returns its directory and the base's commit.
func scopeRepo(t *testing.T, files ...string) (string, string) {
	t.Helper()
	dir := t.TempDir()
	read := []string{"scripts/ci-scope.sh", "scripts/ci-shards.toml", ".github/ci/matrix.py", ".github/ci/rust-test.toml"}
	manifests, err := filepath.Glob(filepath.Join(config.RepoRoot, "crates", "*", "Cargo.toml"))
	if err != nil {
		t.Fatal(err)
	}
	for _, m := range manifests {
		rel, _ := filepath.Rel(config.RepoRoot, m)
		read = append(read, filepath.ToSlash(rel))
	}
	write := func(name string, body []byte) {
		path := filepath.Join(dir, filepath.FromSlash(name))
		if err := os.MkdirAll(filepath.Dir(path), 0o777); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(path, body, 0o666); err != nil {
			t.Fatal(err)
		}
	}
	for _, name := range read {
		body, err := os.ReadFile(filepath.Join(config.RepoRoot, filepath.FromSlash(name)))
		if err != nil {
			t.Fatal(err)
		}
		write(name, body)
	}
	git := func(args ...string) string {
		cmd := exec.Command("git", append([]string{"-c", "user.name=t", "-c", "user.email=t@example.invalid",
			"-c", "commit.gpgsign=false"}, args...)...)
		cmd.Dir = dir
		out, err := cmd.CombinedOutput()
		if err != nil {
			t.Fatalf("git %v: %v\n%s", args, err, out)
		}
		return strings.TrimSpace(string(out))
	}
	git("init", "-q", "-b", "main")
	git("add", "-A")
	git("commit", "-q", "-m", "base")
	base := git("rev-parse", "HEAD")
	for _, name := range files {
		write(name, []byte("changed\n"))
	}
	git("add", "-A")
	git("commit", "-q", "-m", "change")
	return dir, base
}

// readChange is ReadChange in `scopeRepo`, with the fixture's crates for `cargo metadata`'s.
func readChange(t *testing.T, files ...string) (*Change, string) {
	t.Helper()
	saved := ReadMembers
	t.Cleanup(func() { ReadMembers = saved })
	members := fixtureMembers(t)
	ReadMembers = func(string, map[string]string) []Member { return members }
	dir, base := scopeRepo(t, files...)
	c := ReadChange(dir, base, map[string]string{"PATH": os.Getenv("PATH"), "HOME": t.TempDir()})
	if c.Lines == nil {
		t.Fatal("scripts/ci-scope.sh did not run")
	}
	if c.Unread {
		t.Fatal(".github/ci/matrix.py did not print the groups")
	}
	return c, dir
}

func TestTheMetadataFixtureIsTheWorkspace(t *testing.T) {
	members := fixtureMembers(t)
	if len(members) < 8 {
		t.Fatalf("members: %v", members)
	}
	for _, m := range members {
		if _, err := os.Stat(filepath.Join(config.RepoRoot, m.Dir, "Cargo.toml")); err != nil {
			t.Errorf("%s: %v (regenerate testdata/metadata.json from `cargo metadata --no-deps`)", m.Name, err)
		}
	}
}

// #6045, part 4: a change for which ci-scope.sh turns every Rust line off runs no cargo gate.
func TestAChangeThatTurnsEveryRustLineOffRunsNoCargoGate(t *testing.T) {
	for _, files := range [][]string{
		{"bot/README.md", "CLAUDE.md"}, // the skip list: every line false
		{"docs/architecture.md"},       // not on it, and no Rust group reads it
	} {
		c, _ := readChange(t, files...)
		for _, g := range ForChange(committedGates(t), c) {
			cargo := strings.Contains(g.Run, "cargo fmt") || strings.Contains(g.Run, "cargo clippy") ||
				strings.Contains(g.Run, "cargo test")
			if cargo && (g.Skip == "" || len(g.Parts) != 0) {
				t.Errorf("%v: %s runs (parts %v)", files, g.Name, partNames(g))
			}
			if g.Name == "rulings" && g.Skip != "" {
				t.Errorf("%v: spec check runs on every change", files)
			}
		}
	}
}

// "Docs" is not what the script turns off: spec/07-tokens.md is read by the cards' catalog test, so
// its line's group runs, and nothing else does.
func TestAFileOutsideTheCratesRunsTheGroupsCiScopeTurnsOn(t *testing.T) {
	c, _ := readChange(t, "spec/07-tokens.md")
	gs := ForChange(committedGates(t), c)
	tests := gateNamed(t, gs, "cargo tests")
	if !slices.Equal(partNames(tests), []string{"cards"}) || tests.Skip != "" {
		t.Fatalf("cargo tests: %v (skip %q)", partNames(tests), tests.Skip)
	}
	if want := "cargo test -p jackioh-cards --test cards && "; !strings.HasPrefix(tests.Parts[0].Run, want) {
		t.Errorf("the group's command: %q", tests.Parts[0].Run)
	}
	if gateNamed(t, gs, "clippy").Skip == "" || gateNamed(t, gs, "rustfmt").Skip == "" {
		t.Error("no Rust source changed, so neither clippy nor rustfmt runs")
	}
}

// #6045, part 4: a card script runs the cards' groups, first; the script turns every Rust line on
// for crates/cards/, so the other groups follow while the time lasts.
func TestACardScriptRunsTheCardsGroupsFirst(t *testing.T) {
	c, _ := readChange(t, "crates/cards/src/scripts/set1/c002_speciesist.rs")
	gs := ForChange(committedGates(t), c)
	tests := gateNamed(t, gs, "cargo tests")
	names := partNames(tests)
	if len(names) < 3 || !slices.Equal(names[:2], []string{"cards lib", "cards"}) {
		t.Fatalf("groups: %v", names)
	}
	if !slices.Contains(names, "engine") || !slices.Contains(names, "server") {
		t.Errorf("ci-scope.sh turns every Rust group on for a card: %v", names)
	}
	for _, p := range tests.Parts {
		if strings.Contains(p.Run, GroupSlot) || strings.Contains(p.Run, "{test}") || !strings.HasPrefix(p.Run, "cargo test ") {
			t.Errorf("%s: %q", p.Name, p.Run)
		}
	}
	// Clippy follows its own line, as committed: the whole workspace, never one `-p` a crate.
	if clippy := gateNamed(t, gs, "clippy"); clippy.Skip != "" || clippy.Run != "cargo clippy --workspace --all-targets -- -D warnings" {
		t.Errorf("clippy: %q (skip %q)", clippy.Run, clippy.Skip)
	}
}

// #6045, parts 3 and 4: an engine change runs the engine's groups first and stops at the budget; what
// did not fit is named, and the gate is inconclusive, not red.
func TestAnEngineChangeRunsTheEnginesGroupsFirstAndStopsAtTheBudget(t *testing.T) {
	c, dir := readChange(t, "crates/engine/src/combat.rs")
	committed := gateNamed(t, ForChange(committedGates(t), c), "cargo tests")
	names := partNames(committed)
	engine := []string{"engine rules", "engine rules 2", "engine rules 3", "engine", "engine golden"}
	if len(names) <= len(engine) || !slices.Equal(names[:len(engine)], engine) {
		t.Fatalf("groups: %v", names)
	}
	// A stand-in for cargo: the first group passes at once and the second never ends.
	fake := "#!/bin/sh\ncase \"$*\" in *'--test rules_2 '*) exec sleep 60 ;; esac\necho \"ran $*\"\n"
	if err := os.WriteFile(filepath.Join(dir, "fake-cargo.sh"), []byte(fake), 0o777); err != nil {
		t.Fatal(err)
	}
	gate := &config.Gate{Name: "cargo tests", Run: "sh fake-cargo.sh " + GroupSlot, TimeoutMinutes: 15, Scope: ScopeRust}
	scoped := ForChange([]*config.Gate{gate}, c)
	// The gate's budget, cut to two seconds for the test.
	savedMin, savedRun := MinSeconds, RunGate
	MinSeconds = 2
	RunGate = func(g *config.Gate, cwd string, env map[string]string, _ *int) *GateResult {
		second := 1
		return runGate(g, cwd, env, &second)
	}
	t.Cleanup(func() { MinSeconds, RunGate = savedMin, savedRun })
	results := RunAll(scoped, dir, map[string]string{"PATH": os.Getenv("PATH")}, nil)
	r := results[0]
	if !r.Inconclusive || r.OK || r.ExitCode != TimedOut || !Green(results) || FailuresText(results) != "" {
		t.Fatalf("result: %+v", r)
	}
	if !slices.Equal(r.Unfit, names[1:]) {
		t.Errorf("did not fit: %v, want %v", r.Unfit, names[1:])
	}
	// `engine rules 2` tests the engine the change touches, so this run did run out of time (#6310).
	if r.LeftToCI {
		t.Errorf("left to CI with a touched group unfinished: %+v", r)
	}
	if !strings.Contains(r.Tail, "ran -p jackioh-engine --features jackioh-engine/testkit --test rules ") {
		t.Errorf("the first group ran: %q", r.Tail)
	}
	table := Table(results)
	if !strings.Contains(table, "timed out: inconclusive, left to CI (did not fit: engine rules 2, engine rules 3, engine, engine golden,") {
		t.Errorf("table:\n%s", table)
	}
	// The result file keeps what did not fit, for the pull request's summary.
	if back := FromDict(r.ToDict()); !slices.Equal(back.Unfit, r.Unfit) || !back.Inconclusive {
		t.Errorf("round trip: %+v", back)
	}
}

// A group that fails ends the gate red with its exit code: the groups after it are not run.
func TestAFailingGroupEndsTheGateRed(t *testing.T) {
	gate := &config.Gate{Name: "cargo tests", TimeoutMinutes: 1, Parts: []config.GatePart{
		{Name: "a", Run: "echo a-ran"}, {Name: "b", Run: "echo b-ran; exit 101"}, {Name: "c", Run: "echo c-ran"}}}
	results := RunAll([]*config.Gate{gate}, t.TempDir(), map[string]string{"PATH": os.Getenv("PATH")}, nil)
	r := results[0]
	if r.OK || r.ExitCode != 101 || r.Inconclusive || len(r.Unfit) != 0 || Green(results) {
		t.Fatalf("result: %+v", r)
	}
	if !strings.Contains(r.Tail, "a-ran") || !strings.Contains(r.Tail, "== b: echo b-ran; exit 101") || strings.Contains(r.Tail, "c-ran") {
		t.Errorf("tail: %q", r.Tail)
	}
}

func TestOrderPutsTheTouchedCratesGroupsFirst(t *testing.T) {
	members := fixtureMembers(t)
	groups := []Group{
		{Name: "engine", Line: "rust_engine", Test: "-p jackioh-engine --lib"},
		{Name: "cards", Line: "rust_cards", Test: "-p jackioh-cards --test cards"},
		{Name: "server", Line: "rust_server", Test: "-p jackioh-server -- --skip api::"},
		{Name: "tools, wasm", Line: "rust_tools_wasm", Test: "--workspace --exclude jackioh-engine --exclude jackioh-server -- --skip fuzz::"},
	}
	names := func(gs []Group) string {
		out := make([]string, len(gs))
		for i, g := range gs {
			out[i] = g.Name
		}
		return strings.Join(out, "; ")
	}
	every := map[string]bool{"rust_engine": true, "rust_cards": true, "rust_server": true, "rust_tools_wasm": true}
	for _, c := range []struct {
		files []string
		lines map[string]bool
		want  string
	}{
		{[]string{"crates/server/src/app.rs"}, every, "server; engine; cards; tools, wasm"},
		// crates/wasm/core is its own crate, which only the workspace group tests.
		{[]string{"crates/wasm/core/src/lib.rs"}, every, "tools, wasm; engine; cards; server"},
		// A line that is off leaves its group out; with no line read, every group runs.
		{[]string{"crates/cards/src/lib.rs"}, map[string]bool{"rust_cards": true, "rust_server": true}, "cards; server"},
		{[]string{"README.md"}, nil, "engine; cards; server; tools, wasm"},
	} {
		if got := names(Order(groups, c.lines, c.files, members)); got != c.want {
			t.Errorf("%v: %s, want %s", c.files, got, c.want)
		}
	}
	// With no crates read (`cargo metadata` failed), the groups keep the file's order.
	if got := names(Order(groups, every, []string{"crates/server/src/app.rs"}, nil)); got != "engine; cards; server; tools, wasm" {
		t.Errorf("no members: %s", got)
	}
}

// Whatever the scope cannot read runs everything: with no lines every scoped gate runs, and with no
// groups the Rust gate runs every crate as one command, inside the same time.
func TestWhatTheScopeCannotReadRunsEverything(t *testing.T) {
	gs := ForChange(committedGates(t), &Change{Unread: true})
	for _, g := range gs {
		if g.Skip != "" {
			t.Errorf("%s is skipped (%q)", g.Name, g.Skip)
		}
	}
	tests := gateNamed(t, gs, "cargo tests")
	if len(tests.Parts) != 1 || tests.Parts[0].Name != EverythingName || !strings.HasPrefix(tests.Parts[0].Run, "cargo test --workspace --features jackioh-engine/testkit,jackioh-engine/ts && ") {
		t.Errorf("cargo tests: %+v", tests.Parts)
	}
	if _, err := ParseMatrix("web_unit_shards=[1,2]\n"); err == nil {
		t.Error("an output with no groups is unread")
	}
}

func TestTheCommittedGatesAreScoped(t *testing.T) {
	for _, root := range []string{".harness", ".squishy"} {
		data, err := os.ReadFile(filepath.Join(config.RepoRoot, root, "config.json"))
		if err != nil {
			t.Fatal(err)
		}
		raw, err := pyjson.Loads(data)
		if err != nil {
			t.Fatal(err)
		}
		committed := map[string]*pyjson.Object{}
		for _, g := range pyjson.Objs(raw.(*pyjson.Object).Get("gates")) {
			committed[g.Str("name")] = g
		}
		want := map[string]string{"rustfmt": "clippy", "catalog": "", "patches": "", "rulings": "",
			"clippy": "clippy", "cargo tests": ScopeRust, "web tests": "web"}
		for name, scope := range want {
			if got := committed[name].Str("scope"); got != scope {
				t.Errorf("%s: %s: scope %q, want %q", root, name, got, scope)
			}
		}
		// The Rust gate runs the groups inside one budget, a named number in the config (#6045): 30 minutes
		// since #6758, as `tools, wasm` alone takes about 23 to build and run on CI's four-core runners.
		tests := committed["cargo tests"]
		if run := tests.Str("run"); !strings.HasPrefix(run, "cargo test "+GroupSlot+" ") || strings.Contains(run, Workspace) ||
			tests.Int("timeout_minutes") != 30 {
			t.Errorf("%s: cargo tests: %q in %d minutes", root, run, tests.Int("timeout_minutes"))
		}
	}
}

// #6310: a run that passed every group of the crates the change touches and ran out of time only in
// the others leaves those to CI and is not counted as running out of time. A run that leaves a touched
// group unfinished, or finishes nothing, still is.
func TestARunThatPassedTheTouchedGroupsLeavesTheRestToCIUncounted(t *testing.T) {
	savedMin := MinSeconds
	MinSeconds = 1
	t.Cleanup(func() { MinSeconds = savedMin })
	second := 1
	run := func(parts ...config.GatePart) *GateResult {
		gate := &config.Gate{Name: "cargo tests", Run: "cargo test {group}", TimeoutMinutes: 15, Parts: parts}
		return inconclusive(runGate(gate, t.TempDir(), map[string]string{"PATH": os.Getenv("PATH")}, &second))
	}
	quick := func(name string, touched bool) config.GatePart {
		return config.GatePart{Name: name, Run: "echo " + name + "-ran", Touched: touched}
	}
	slow := func(name string, touched bool) config.GatePart {
		return config.GatePart{Name: name, Run: "sleep 30", Touched: touched}
	}
	left := run(quick("cards lib", true), quick("cards", true), slow("server", false), quick("tools, wasm", false))
	if !left.Inconclusive || !left.LeftToCI || !Green([]*GateResult{left}) ||
		!slices.Equal(left.Unfit, []string{"server", "tools, wasm"}) {
		t.Fatalf("left to CI: %+v", left)
	}
	table := Table([]*GateResult{left})
	if !strings.Contains(table, "passed every group of the crates the change touches; out of time for the rest, "+
		"left to CI (did not fit: server, tools, wasm)") || strings.Contains(table, "ran out of time after") {
		t.Errorf("table:\n%s", table)
	}
	if back := FromDict(left.ToDict()); !back.LeftToCI || !back.Inconclusive {
		t.Errorf("round trip: %+v", back)
	}
	touched := run(quick("cards lib", true), slow("cards", true), quick("server", false))
	nothing := run(slow("server", false), quick("tools, wasm", false))
	for _, r := range []*GateResult{touched, nothing} {
		if !r.Inconclusive || r.LeftToCI {
			t.Errorf("counted as running out of time: %+v", r)
		}
	}
	// One build of each: only the two that ran out of time count.
	state := pyjson.New()
	for _, r := range []*GateResult{left, touched, nothing} {
		NoteTimeouts(state, []*GateResult{r})
	}
	if timedOut, builds := TimedOutIn(state, "cargo tests"); timedOut != 2 || builds != 3 {
		t.Errorf("timed out in %d of %d builds, want 2 of 3", timedOut, builds)
	}
}

func TestOrderMarksTheTouchedCratesGroups(t *testing.T) {
	groups := []Group{
		{Name: "engine", Line: "rust_engine", Test: "-p jackioh-engine --lib"},
		{Name: "server", Line: "rust_server", Test: "-p jackioh-server -- --skip api::"},
	}
	ordered := Order(groups, nil, []string{"crates/server/src/app.rs"}, fixtureMembers(t))
	if len(ordered) != 2 || ordered[0].Name != "server" || !ordered[0].Touched || ordered[1].Touched {
		t.Fatalf("ordered: %+v", ordered)
	}
	gate := &config.Gate{Name: "cargo tests", Run: "cargo test " + GroupSlot, Scope: ScopeRust}
	parts := ForChange([]*config.Gate{gate}, &Change{Lines: map[string]bool{"rust_engine": true, "rust_server": true},
		Groups: ordered})[0].Parts
	if len(parts) != 2 || !parts[0].Touched || parts[1].Touched {
		t.Errorf("parts: %+v", parts)
	}
	if every := ForChange([]*config.Gate{gate}, &Change{Unread: true})[0].Parts; len(every) != 1 || !every[0].Touched {
		t.Errorf("every crate as one command: %+v", every)
	}
}

// #148: with `rest_minutes`, once every group of the crates the change touches has passed, the others get
// only that long and the rest is left to CI, recorded as such; 0 runs none of them, and no `rest_minutes`
// gives them the gate's whole time.
func TestRestMinutesLeavesTheUntouchedGroupsToCIAfterTheirShare(t *testing.T) {
	savedMin, savedUnit := MinSeconds, RestUnit
	MinSeconds, RestUnit = 1, 100*time.Millisecond
	t.Cleanup(func() { MinSeconds, RestUnit = savedMin, savedUnit })
	second := 30
	run := func(rest *int, parts ...config.GatePart) *GateResult {
		gate := &config.Gate{Name: "cargo tests", Run: "cargo test {group}", TimeoutMinutes: 15, Parts: parts,
			RestMinutes: rest}
		return inconclusive(runGate(gate, t.TempDir(), map[string]string{"PATH": os.Getenv("PATH")}, &second))
	}
	part := func(name, cmd string, touched bool) config.GatePart {
		return config.GatePart{Name: name, Run: cmd, Touched: touched}
	}
	one, zero := 1, 0
	started := time.Now()
	rested := run(&one, part("cards", "echo cards-ran", true), part("server", "sleep 20", false),
		part("tools", "echo tools-ran", false))
	if took := time.Since(started); took > 10*time.Second {
		t.Fatalf("the untouched groups ran %s, past their rest_minutes", took)
	}
	if !rested.Inconclusive || !rested.LeftToCI || !rested.Rested || !Green([]*GateResult{rested}) ||
		!slices.Equal(rested.Unfit, []string{"server", "tools"}) || !strings.Contains(rested.Tail, "cards-ran") {
		t.Fatalf("rested: %+v", rested)
	}
	if table := Table([]*GateResult{rested}); !strings.Contains(table,
		"passed every group of the crates the change touches; the rest is left to CI (not run: server, tools)") {
		t.Errorf("table:\n%s", table)
	}
	if back := FromDict(rested.ToDict()); !back.Rested || !back.LeftToCI {
		t.Errorf("round trip: %+v", back)
	}
	none := run(&zero, part("cards", "echo cards-ran", true), part("server", "echo server-ran", false))
	if !none.Rested || strings.Contains(none.Tail, "\nserver-ran") || !slices.Equal(none.Unfit, []string{"server"}) {
		t.Errorf("rest_minutes 0 ran an untouched group: %+v", none)
	}
	whole := run(nil, part("cards", "echo cards-ran", true), part("server", "sleep 1; echo server-ran", false))
	if !whole.OK || whole.Rested || !strings.Contains(whole.Tail, "\nserver-ran") {
		t.Errorf("without rest_minutes: %+v", whole)
	}
	// A touched group is never cut short by rest_minutes.
	touched := run(&zero, part("cards", "sleep 1; echo cards-ran", true))
	if !touched.OK || touched.Rested {
		t.Errorf("a touched group was rested: %+v", touched)
	}
}

// #8277: of the groups the change does not touch, those a touched group's build compiled are warm and
// come first, on the committed rust-test.toml.
func TestOrderPutsTheGroupsOnATouchedBuildBeforeTheOthers(t *testing.T) {
	for _, c := range []struct {
		file          string
		touched, warm []string
	}{
		{"crates/cards/src/scripts/core/c001_x.rs", []string{"cards lib", "cards"}, []string{"engine rules", "engine golden", "ai", "ai slow"}},
		{"crates/ai/src/search.rs", []string{"ai", "ai slow"}, []string{"engine golden", "cards"}},
		{"crates/server/src/app.rs", []string{"server", "server api", "server practice"}, nil},
		{"apps/web/src/audio/card-audio.json5", nil, nil}, // the tools' tests read it
	} {
		change, _ := readChange(t, c.file)
		var touched, warm []string
		cold := false
		for _, g := range change.Groups {
			switch {
			case g.Touched:
				touched = append(touched, g.Name)
			case g.Warm:
				if cold {
					t.Errorf("%s: %s comes after a group that compiles first", c.file, g.Name)
				}
				if !strings.HasPrefix(g.Name, "engine rules ") { // the numbered parts of `engine rules`
					warm = append(warm, g.Name)
				}
			default:
				cold = true
			}
		}
		if !slices.Equal(touched, c.touched) || !slices.Equal(warm, c.warm) || (len(change.Groups) == 0) {
			t.Errorf("%s: touched %q, warm %q, want %q, %q", c.file, touched, warm, c.touched, c.warm)
		}
	}
}

// #8277: a group the change does not touch is not started when it needs its own compile, on the committed
// rust-test.toml and in the run; one a touched group's build compiled still runs. When the crates or the
// diff cannot be read, nothing is Cold.
func TestAGroupThatNeedsItsOwnCompileIsLeftToCI(t *testing.T) {
	change, _ := readChange(t, "crates/ai/src/search.rs")
	gate := &config.Gate{Name: "cargo tests", Run: "echo {group}", Scope: ScopeRust, TimeoutMinutes: 1}
	parts := ForChange([]*config.Gate{gate}, change)[0].Parts
	var started, cold []string
	for i, g := range change.Groups {
		if g.Cold != (!g.Touched && !g.Warm) || parts[i].Cold != g.Cold {
			t.Errorf("%s: %+v, part %+v", g.Name, g, parts[i])
		}
		if g.Cold {
			cold = append(cold, g.Name)
		} else {
			started = append(started, g.Name)
		}
	}
	if !slices.Equal(started, []string{"ai", "ai slow", "engine golden", "cards"}) || !slices.Contains(cold, "tools, wasm") {
		t.Fatalf("started %q, cold %q", started, cold)
	}
	for i := range parts {
		parts[i].Run = "echo '" + parts[i].Name + "-ran'"
	}
	r := RunAll([]*config.Gate{{Name: "cargo tests", TimeoutMinutes: 1, Parts: parts}}, t.TempDir(),
		map[string]string{"PATH": os.Getenv("PATH")}, nil)[0]
	if !r.LeftToCI || !r.Rested || !r.Inconclusive || !Green([]*GateResult{r}) || !slices.Equal(r.Unfit, cold) ||
		!strings.Contains(r.Tail, "\ncards-ran") || strings.Contains(r.Tail, "tools, wasm-ran") {
		t.Errorf("result: %+v", r)
	}
	for _, unread := range [][]Group{
		Order(change.Groups, nil, nil, fixtureMembers(t)),
		Order(change.Groups, nil, []string{"crates/ai/src/search.rs"}, nil),
	} {
		if slices.ContainsFunc(unread, func(g Group) bool { return g.Cold }) {
			t.Errorf("cold with the crates or the diff unread: %+v", unread)
		}
	}
}

// #8277: the server's groups run the tests CI runs, in one build at Cargo.toml's opt-levels; no other
// crate's group changes.
func TestTheServersGroupsCompileOnce(t *testing.T) {
	cmd := exec.Command("python3", ".github/ci/matrix.py", "matrix")
	cmd.Dir = config.RepoRoot
	out, err := cmd.Output()
	if err != nil {
		t.Fatal(err)
	}
	groups, err := ParseMatrix(string(out))
	if err != nil {
		t.Fatal(err)
	}
	server := 0
	for _, g := range groups {
		if !g.Tests("jackioh-server") || strings.Contains(g.Test, Workspace) {
			continue
		}
		server++
		if strings.Contains(g.Test, "opt-level") || g.Build != "jackioh-server" || !strings.HasPrefix(g.Test, "-p jackioh-server ") {
			t.Errorf("%s: %q in the build %q", g.Name, g.Test, g.Build)
		}
	}
	if server < 3 { // `server`, `server api`, `server practice`
		t.Errorf("%d server groups", server)
	}
	for _, c := range [][2]string{
		{"-p jackioh-server --config profile.test.package.jackioh-engine.opt-level=1 --config profile.test.package.jackioh-cards.opt-level=1 -- --skip api::",
			"-p jackioh-server -- --skip api::"},
		{"-p jackioh-server --test server -- api::practice::", "-p jackioh-server --test server -- api::practice::"},
		{"-p jackioh-cards --lib --config profile.test.package.jackioh-cards.opt-level=0", "-p jackioh-cards --lib --config profile.test.package.jackioh-cards.opt-level=0"},
	} {
		if got := oneBuild(Group{Test: c[0]}).Test; got != c[1] {
			t.Errorf("%q compiles as %q, want %q", c[0], got, c[1])
		}
	}
}
