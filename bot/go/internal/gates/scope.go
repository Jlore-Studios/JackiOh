package gates

// Scoped gates (#6045). A gate with a `scope` in `.harness/config.json` runs what CI would run for
// the change, and nothing CI would leave out. The workspace-wide `cargo test` ran past its 30
// minutes on GitHub's runners in 200 of 231 builds, deciding nothing; CI does not run the workspace
// as one command either.
//
// What a change turns on is read, never restated: `scripts/ci-scope.sh` (the path-to-job map CI
// uses) prints the lines a diff turns on, and `.github/ci/matrix.py matrix` prints
// `.github/ci/rust-test.toml`'s groups as CI's jobs run them (a `tests` pattern expanded to one
// part a test binary). A gate scoped to a line (`clippy`, `web`) runs when the line is on. The
// `rust` gate runs its command once for each group whose `rust_<group>` line is on, `{group}` being
// the group's `test`, all inside the gate's `timeout_minutes`: the groups of the crates the diff
// touches first (`cargo metadata` says which crate holds a file), then the rest in the file's order,
// until the time runs out. What did not fit is named in the run's summary and left to CI. A run that
// finished every group of the crates the diff touches and ran out of time only in the others is left
// to CI that way and not counted as running out of time (#6310): CI runs those groups whatever the
// gate does, and a broad change's downstream groups can never fit one runner's 15 minutes.
//
// One runner compiles what CI spreads over many, so the order and the builds save compiles here (#8277):
// of the groups of crates the diff does not touch, those a touched group's build already compiled come
// first in `rest_minutes`, any other is left to CI without being started (its compile outlasted the
// `rest_minutes` in 98 of 101 builds), and the groups of a crate in OneBuild compile once, not once per
// opt-level.

import (
	"encoding/json"
	"fmt"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
)

// ScopeRust is the `scope` of the gate that runs .github/ci/rust-test.toml's groups. Any other
// scope names a line of ci-scope.sh's output (`clippy`, `web`), and the gate runs when it is on.
const ScopeRust = "rust"

// RustLine starts the name of a group's line in ci-scope.sh's output: `rust_<scope>`.
const RustLine = "rust_"

// GroupSlot is where a `rust` gate's `run` takes a group's `test`.
const GroupSlot = "{group}"

// Workspace is cargo's flag for every crate; a group whose `test` holds it tests each one it does not exclude.
const Workspace = "--workspace"

// Everything is what GroupSlot takes when the groups cannot be read: every crate as one command, with the
// engine's testkit (its tests need it) and its `ts` (the gate then checks apps/web/src/wire is unchanged).
// bot-cache.yml builds this command's tests, which a test in bot/go/tests holds it to.
const Everything = Workspace + " --features jackioh-engine/testkit,jackioh-engine/ts"

// EverythingName names that one command in the run's summary.
const EverythingName = "every crate"

// OneBuild are the crates whose groups all build here at Cargo.toml's opt-levels. CI compiles the
// server's groups on a runner of their own, on an engine and cards optimized less than Cargo.toml says
// (rust-test.toml); one runner that also compiles the cards', the AI's or the tools' groups would compile the
// engine, the cards and the AI twice. At the opt-level kept, a compile takes 14 s longer than at the other and
// the tests run no faster, so one build costs less than the two.
var OneBuild = []string{"jackioh-server"}

// ScopeSeconds bounds each command the scope reads (ci-scope.sh, matrix.py, `cargo metadata`).
const ScopeSeconds = 120

// MatrixOutput is the line of `matrix.py matrix` that holds the groups, build by build.
const MatrixOutput = "rust_test_build="

// ScopeNote tells a builder how the scoped gates run, under the list of them (`work.GateList`).
const ScopeNote = "A check with a scope runs only what `scripts/ci-scope.sh` turns on for the change: " +
	"one scoped to a line (`clippy`, `web`) when that line is on, and the one with `" + GroupSlot + "` once " +
	"for each group of `.github/ci/rust-test.toml` whose `rust_<group>` line is on, `" + GroupSlot + "` " +
	"being the group's `test`, the groups of the crates the change touches first. A check that runs out " +
	"of time is inconclusive and left to CI."

// Member is one crate of the workspace: its package name and its directory relative to the
// repository root.
type Member struct {
	Name string
	Dir  string
}

// Group is one part of a group of rust-test.toml as CI runs it: its name (`engine rules 2`), its
// line in ci-scope.sh's output (`rust_engine_rules`) and what its `cargo test` takes. Touched is set
// by `Order`: the group tests a crate that holds one of the diff's files. Build is the build of
// rust-test.toml that compiles it, and Warm, set by `Order` too, whether a touched group's build does.
// Cold, also `Order`'s, is a group known to be neither Touched nor Warm.
type Group struct {
	Name    string
	Line    string
	Test    string
	Build   string
	Touched bool
	Warm    bool
	Cold    bool
}

// Change is what a diff turns on.
type Change struct {
	// Lines is ci-scope.sh's output; nil when it could not run, which turns every line on.
	Lines map[string]bool
	// Groups are the groups the `rust` gate runs, in order.
	Groups []Group
	// Unread: the groups could not be read, so the `rust` gate runs every crate as one command.
	Unread bool
}

// On is ci-scope.sh's line `name`; true when the script could not run.
func (c *Change) On(name string) bool {
	if c.Lines == nil {
		return true
	}
	return c.Lines[name]
}

// anyRust is whether any group's line is on.
func (c *Change) anyRust() bool {
	if c.Lines == nil {
		return true
	}
	for name, on := range c.Lines {
		if on && strings.HasPrefix(name, RustLine) {
			return true
		}
	}
	return false
}

// ParseLines reads ci-scope.sh's `<name>=true|false` lines.
func ParseLines(out string) map[string]bool {
	lines := map[string]bool{}
	for _, line := range strings.Split(out, "\n") {
		name, value, ok := strings.Cut(strings.TrimSpace(line), "=")
		if ok {
			lines[name] = value == "true"
		}
	}
	return lines
}

// ParseMetadata reads `cargo metadata --no-deps --format-version 1` into the workspace's members.
func ParseMetadata(out []byte, root string) ([]Member, error) {
	var meta struct {
		Packages []struct {
			Name         string `json:"name"`
			ManifestPath string `json:"manifest_path"`
		} `json:"packages"`
	}
	if err := json.Unmarshal(out, &meta); err != nil {
		return nil, err
	}
	members := []Member{}
	for _, p := range meta.Packages {
		dir, err := filepath.Rel(root, filepath.Dir(p.ManifestPath))
		if err != nil {
			return nil, err
		}
		members = append(members, Member{Name: p.Name, Dir: filepath.ToSlash(dir)})
	}
	return members, nil
}

// ParseMatrix reads `matrix.py matrix`'s output into the groups, in the order CI's builds hold
// them: the groups that share a build's compile stay side by side.
func ParseMatrix(out string) ([]Group, error) {
	for _, line := range strings.Split(out, "\n") {
		raw, ok := strings.CutPrefix(line, MatrixOutput)
		if !ok {
			continue
		}
		var builds []struct {
			Build string `json:"build"`
			Parts []struct {
				Name  string `json:"name"`
				Scope string `json:"scope"`
				Test  string `json:"test"`
			} `json:"parts"`
		}
		if err := json.Unmarshal([]byte(raw), &builds); err != nil {
			return nil, err
		}
		groups := []Group{}
		for _, build := range builds {
			for _, part := range build.Parts {
				if part.Name == "" || part.Scope == "" || part.Test == "" {
					return nil, fmt.Errorf("a group with no name, scope or test: %+v", part)
				}
				groups = append(groups, oneBuild(Group{Name: part.Name, Line: RustLine + part.Scope, Test: part.Test,
					Build: build.Build}))
			}
		}
		if len(groups) == 0 {
			return nil, fmt.Errorf("%s holds no group", MatrixOutput)
		}
		return groups, nil
	}
	return nil, fmt.Errorf("no %s line", MatrixOutput)
}

// optLevel is a `--config` word that sets how a crate is optimized for the tests.
var optLevel = regexp.MustCompile(`\s--config\s+profile\.test\.package\.\S+\.opt-level=\S+`)

// oneBuild is the group as this gate compiles it: one that tests a crate of OneBuild alone loses its
// opt-levels and shares that crate's one build. The tests it runs stay the same.
func oneBuild(g Group) Group {
	for _, crate := range OneBuild {
		if strings.HasPrefix(g.Test, "-p "+crate+" ") {
			g.Test, g.Build = optLevel.ReplaceAllString(g.Test, ""), crate
		}
	}
	return g
}

var packageArg = regexp.MustCompile(`(?:^|\s)(-p|--exclude)\s+(\S+)`)

// Tests is whether the group's `cargo test` builds `crate`'s tests: its `test` names it with `-p`,
// or takes the workspace without excluding it. Only what comes before ` -- ` is cargo's.
func (g Group) Tests(crate string) bool {
	cargo, _, _ := strings.Cut(" "+g.Test+" ", " -- ")
	named := false
	for _, arg := range packageArg.FindAllStringSubmatch(cargo, -1) {
		if arg[2] != crate {
			continue
		}
		if arg[1] == "--exclude" {
			return false
		}
		named = true
	}
	return named || slices.Contains(strings.Fields(cargo), Workspace)
}

// owner is the member whose directory holds `path` (the deepest, so crates/wasm/core is not
// crates/wasm), or nil.
func owner(path string, members []Member) *Member {
	var best *Member
	for i := range members {
		m := &members[i]
		if strings.HasPrefix(path, m.Dir+"/") && (best == nil || len(m.Dir) > len(best.Dir)) {
			best = m
		}
	}
	return best
}

// Order is the groups a diff runs: those whose line is on (`lines`; nil turns every line on), the
// groups that test a crate holding one of `files` first, each half in the order given. So a card
// script's own tests run before the engine's, and an engine change's before the server's: when the
// time runs out, what ran is what the change is most likely to have broken. Of the rest, those a touched
// group's build compiled (`Group.Warm`) come first and the others are Cold; with no files or no members
// read, which crates the diff touches is unknown and no group is Cold.
func Order(groups []Group, lines map[string]bool, files []string, members []Member) []Group {
	touched := []string{}
	for _, f := range files {
		if m := owner(f, members); m != nil && !slices.Contains(touched, m.Name) {
			touched = append(touched, m.Name)
		}
	}
	var first, rest []Group
	for _, g := range groups {
		if lines != nil && !lines[g.Line] {
			continue
		}
		if slices.ContainsFunc(touched, g.Tests) {
			g.Touched = true
			first = append(first, g)
		} else {
			rest = append(rest, g)
		}
	}
	for i := range rest {
		rest[i].Warm = slices.ContainsFunc(first, func(g Group) bool { return g.Build == rest[i].Build })
		rest[i].Cold = !rest[i].Warm && len(files) > 0 && len(members) > 0
	}
	slices.SortStableFunc(rest, func(a, b Group) int {
		switch {
		case a.Warm == b.Warm:
			return 0
		case a.Warm:
			return -1
		}
		return 1
	})
	return append(first, rest...)
}

// ReadMembers is the workspace's crates in `cwd`, from `cargo metadata`; nil when it cannot be read,
// which only leaves the groups in the file's order. A variable so the tests need no toolchain.
var ReadMembers = func(cwd string, env map[string]string) []Member {
	meta := run([]string{"cargo", "metadata", "--no-deps", "--format-version", "1"}, cwd, env, ScopeSeconds*time.Second)
	if meta.timedOut || meta.code != 0 {
		return nil
	}
	root, err := filepath.Abs(cwd)
	if err != nil {
		return nil
	}
	if resolved, err := filepath.EvalSymlinks(root); err == nil {
		root = resolved
	}
	members, err := ParseMetadata(meta.stdout, root)
	if err != nil {
		return nil
	}
	return members
}

// ReadChange reads what the diff from `base` to HEAD in `cwd` turns on. Whatever it cannot read runs
// everything: ci-scope.sh failing turns every line on, and the groups failing to read runs every
// crate as one command, inside the same time.
func ReadChange(cwd, base string, env map[string]string) *Change {
	c := &Change{}
	limit := ScopeSeconds * time.Second
	if out := run([]string{"sh", "scripts/ci-scope.sh", base, "HEAD"}, cwd, env, limit); !out.timedOut && out.code == 0 {
		c.Lines = ParseLines(string(out.stdout))
	}
	if !c.anyRust() {
		return c
	}
	matrix := run([]string{"python3", ".github/ci/matrix.py", "matrix"}, cwd, env, limit)
	groups, err := ParseMatrix(string(matrix.stdout))
	if matrix.timedOut || matrix.code != 0 || err != nil {
		c.Unread = true
		return c
	}
	var files []string
	if diff := run([]string{"git", "diff", "--no-renames", "--name-only", base + "...HEAD"}, cwd, env, limit); !diff.timedOut && diff.code == 0 {
		files = strings.Fields(string(diff.stdout))
	}
	c.Groups = Order(groups, c.Lines, files, ReadMembers(cwd, env))
	return c
}

// AnyScoped is true when a gate has a scope, so the change is worth reading.
func AnyScoped(gs []*config.Gate) bool {
	return slices.ContainsFunc(gs, func(g *config.Gate) bool { return g.Scope != "" })
}

// ForChange is the gates as this change runs them. A gate scoped to a line the change leaves off
// is skipped (as passing, `Gate.Skip`). The `rust` gate is skipped when no group's line is on, and
// else runs in parts (`Gate.Parts`), one a group, its `run` with the group's `test` in GroupSlot.
// Unscoped gates are returned as they are.
func ForChange(gs []*config.Gate, c *Change) []*config.Gate {
	out := make([]*config.Gate, 0, len(gs))
	for _, g := range gs {
		if g.Scope == "" {
			out = append(out, g)
			continue
		}
		scoped := *g
		switch {
		case g.Scope != ScopeRust:
			if !c.On(g.Scope) {
				scoped.Skip = "nothing it reads changed (`scripts/ci-scope.sh`: " + g.Scope + "=false)"
			}
		case !c.anyRust() || (!c.Unread && len(c.Groups) == 0):
			scoped.Skip = "nothing a Rust test reads changed (`scripts/ci-scope.sh`: every `" + RustLine + "*` line is false)"
		case c.Unread:
			scoped.Parts = []config.GatePart{{Name: EverythingName, Run: strings.ReplaceAll(g.Run, GroupSlot, Everything),
				Touched: true}}
		default:
			for _, group := range c.Groups {
				scoped.Parts = append(scoped.Parts, config.GatePart{Name: group.Name,
					Run: strings.ReplaceAll(g.Run, GroupSlot, group.Test), Touched: group.Touched, Cold: group.Cold})
			}
		}
		out = append(out, &scoped)
	}
	return out
}
