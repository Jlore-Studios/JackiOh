package gates

// Scoped gates (#6045). A gate with a `scope` in `.harness/config.json` runs only when the change
// touches what it reads, and a `--workspace` in its command becomes one `-p` per crate it touches.
// The workspace-wide `cargo test` ran past its 30 minutes on GitHub's runners in 188 of 211 builds,
// deciding nothing; CI on the pull request still runs everything before anything merges.
//
// What a change touches is read, not restated: `scripts/ci-scope.sh` (the path-to-job map CI uses)
// says which of its lines a diff turns on, `cargo metadata` gives the crates and their edges, and
// `.github/ci/rust-test.toml` gives the crates each `rust_<group>` line tests.

import (
	"encoding/json"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"sort"
	"strings"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
)

// ScopeRust is the `scope` of a gate that runs when the change touches a Rust crate: its own code,
// or a file outside the crates that ci-scope.sh maps to a Rust test group. Any other scope names a
// line of ci-scope.sh's output (`clippy`, `web`), and the gate runs when that line is true.
const ScopeRust = "rust"

// CardScripts holds one file per card (CLAUDE.md rule 6), each reached by the other crates only
// through the registry: a change confined to them tests the cards alone, not every crate that
// builds on the cards (which is every crate).
const CardScripts = "crates/cards/src/scripts/"

// ScopeSeconds bounds each command the scope reads (ci-scope.sh, `cargo metadata`).
const ScopeSeconds = 120

// Member is one crate of the workspace: its package name, its directory relative to the repository
// root, and the workspace crates it builds on (normal, build and dev dependencies alike).
type Member struct {
	Name string
	Dir  string
	Deps []string
}

// Change is what a diff touches.
type Change struct {
	// Lines is ci-scope.sh's output; nil when it could not run, which turns every line on.
	Lines map[string]bool
	// Crates are the workspace crates to test and lint, sorted; All when that is every one.
	Crates []string
	All    bool
}

// On is ci-scope.sh's line `name`; true when the script could not run.
func (c *Change) On(name string) bool {
	if c.Lines == nil {
		return true
	}
	return c.Lines[name]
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
			Dependencies []struct {
				Name string `json:"name"`
				Path string `json:"path"`
			} `json:"dependencies"`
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
		m := Member{Name: p.Name, Dir: filepath.ToSlash(dir)}
		for _, d := range p.Dependencies {
			if d.Path != "" && !slices.Contains(m.Deps, d.Name) {
				m.Deps = append(m.Deps, d.Name)
			}
		}
		members = append(members, m)
	}
	return members, nil
}

var (
	groupStart = regexp.MustCompile(`(?m)^\[\[group\]\]`)
	groupScope = regexp.MustCompile(`(?m)^scope\s*=\s*"([^"]*)"`)
	groupTest  = regexp.MustCompile(`(?m)^test\s*=\s*"([^"]*)"`)
	packageArg = regexp.MustCompile(`(?:^|\s)(-p|--exclude)\s+(\S+)`)
)

// ParseGroups reads rust-test.toml into the crates each ci-scope.sh line `rust_<scope>` tests: the
// `-p` of its groups' `test`, or every member but the `--exclude`d ones for a `--workspace` group.
func ParseGroups(toml string, members []Member) map[string][]string {
	groups := map[string][]string{}
	for _, block := range groupStart.Split(toml, -1)[1:] {
		scope, test := groupScope.FindStringSubmatch(block), groupTest.FindStringSubmatch(block)
		if scope == nil || test == nil {
			continue
		}
		line := "rust_" + scope[1]
		var picked, excluded []string
		for _, arg := range packageArg.FindAllStringSubmatch(test[1], -1) {
			if arg[1] == "-p" {
				picked = append(picked, arg[2])
			} else {
				excluded = append(excluded, arg[2])
			}
		}
		if strings.Contains(test[1], "--workspace") {
			for _, m := range members {
				if !slices.Contains(excluded, m.Name) {
					picked = append(picked, m.Name)
				}
			}
		}
		for _, name := range picked {
			if !slices.Contains(groups[line], name) {
				groups[line] = append(groups[line], name)
			}
		}
	}
	return groups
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

// Crates maps a diff's paths to the crates to test. A file in a crate tests that crate and every
// crate that builds on it, but a card script tests the cards alone (CardScripts). A diff with no file
// in any crate tests the crates of the `rust_<group>` lines ci-scope.sh turned on (a file a crate's
// tests read from outside it, such as spec/08-catalog/); a mixed diff tests its crates' closure only,
// and leaves the outside files' readers to CI.
func Crates(files []string, lines map[string]bool, members []Member, groups map[string][]string) []string {
	picked := map[string]bool{}
	inCrate := false
	var closure func(name string)
	closure = func(name string) {
		if picked[name] {
			return
		}
		picked[name] = true
		for _, m := range members {
			if slices.Contains(m.Deps, name) {
				closure(m.Name)
			}
		}
	}
	for _, f := range files {
		m := owner(f, members)
		if m == nil {
			continue
		}
		inCrate = true
		if strings.HasPrefix(f, CardScripts) {
			picked[m.Name] = true
		} else {
			closure(m.Name)
		}
	}
	if !inCrate {
		for line, on := range lines {
			if on && strings.HasPrefix(line, "rust_") {
				for _, name := range groups[line] {
					picked[name] = true
				}
			}
		}
	}
	out := []string{}
	for name := range picked {
		out = append(out, name)
	}
	sort.Strings(out)
	return out
}

// ReadChange reads what the diff from `base` to HEAD in `cwd` touches. Whatever it cannot read runs
// everything: ci-scope.sh failing turns every line on, `cargo metadata` failing tests every crate.
func ReadChange(cwd, base string, env map[string]string) *Change {
	c := &Change{All: true}
	limit := ScopeSeconds * time.Second
	if out := run([]string{"sh", "scripts/ci-scope.sh", base, "HEAD"}, cwd, env, limit); !out.timedOut && out.code == 0 {
		c.Lines = ParseLines(string(out.stdout))
	}
	diff := run([]string{"git", "diff", "--no-renames", "--name-only", base + "...HEAD"}, cwd, env, limit)
	meta := run([]string{"cargo", "metadata", "--no-deps", "--format-version", "1"}, cwd, env, limit)
	if diff.timedOut || diff.code != 0 || meta.timedOut || meta.code != 0 {
		return c
	}
	root, err := filepath.Abs(cwd)
	if err != nil {
		return c
	}
	if resolved, err := filepath.EvalSymlinks(root); err == nil {
		root = resolved
	}
	members, err := ParseMetadata(meta.stdout, root)
	if err != nil || len(members) == 0 {
		return c
	}
	toml, _ := os.ReadFile(filepath.Join(cwd, ".github", "ci", "rust-test.toml"))
	groups := ParseGroups(string(toml), members)
	files := strings.Fields(string(diff.stdout))
	c.Crates = Crates(files, c.Lines, members, groups)
	c.All = len(c.Crates) == len(members)
	if c.Lines == nil && len(c.Crates) == 0 {
		c.All = true // nothing says which crates a diff outside them reaches
	}
	return c
}

// AnyScoped is true when a gate has a scope, so the change is worth reading.
func AnyScoped(gs []*config.Gate) bool {
	return slices.ContainsFunc(gs, func(g *config.Gate) bool { return g.Scope != "" })
}

// ForChange is the gates as this change runs them: a scoped gate whose scope the change leaves
// untouched is skipped (as passing, `Gate.Skip`), and a `--workspace` in a scoped gate's command
// becomes one `-p` per crate the change touches. Unscoped gates are returned as they are.
func ForChange(gs []*config.Gate, c *Change) []*config.Gate {
	out := make([]*config.Gate, 0, len(gs))
	for _, g := range gs {
		if g.Scope == "" {
			out = append(out, g)
			continue
		}
		scoped := *g
		switch {
		case g.Scope == ScopeRust && !c.All && len(c.Crates) == 0:
			scoped.Skip = "the change touches no Rust crate"
		case g.Scope != ScopeRust && !c.On(g.Scope):
			scoped.Skip = "nothing it reads changed (`scripts/ci-scope.sh`: " + g.Scope + "=false)"
		case !c.All && len(c.Crates) > 0:
			packages := make([]string, len(c.Crates))
			for i, name := range c.Crates {
				packages[i] = "-p " + name
			}
			scoped.Run = strings.Replace(g.Run, "--workspace", strings.Join(packages, " "), 1)
		}
		out = append(out, &scoped)
	}
	return out
}
