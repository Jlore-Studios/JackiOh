package gates

import (
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
)

// scopeWorld is the workspace as `cargo metadata` gave it (testdata/metadata.json, rooted at /repo)
// and the committed rust-test.toml's groups.
func scopeWorld(t *testing.T) ([]Member, map[string][]string) {
	t.Helper()
	raw, err := os.ReadFile(filepath.Join("testdata", "metadata.json"))
	if err != nil {
		t.Fatal(err)
	}
	members, err := ParseMetadata(raw, "/repo")
	if err != nil {
		t.Fatal(err)
	}
	toml, err := os.ReadFile(filepath.Join(config.RepoRoot, ".github", "ci", "rust-test.toml"))
	if err != nil {
		t.Fatal(err)
	}
	return members, ParseGroups(string(toml), members)
}

// docsOnly is ci-scope.sh's output for a diff of skip-list files: every line false.
func docsOnly() map[string]bool {
	return ParseLines("full=false\ndb=false\nclippy=false\nrust_engine=false\nrust_cards=false\nweb=false\ne2e=false\n")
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

func TestTheMetadataFixtureIsTheWorkspace(t *testing.T) {
	members, _ := scopeWorld(t)
	if len(members) < 8 {
		t.Fatalf("members: %v", members)
	}
	for _, m := range members {
		if _, err := os.Stat(filepath.Join(config.RepoRoot, m.Dir, "Cargo.toml")); err != nil {
			t.Errorf("%s: %v (regenerate testdata/metadata.json from `cargo metadata --no-deps`)", m.Name, err)
		}
	}
}

func TestADocsOnlyChangeRunsNoCargoGate(t *testing.T) {
	members, groups := scopeWorld(t)
	files := []string{"docs/architecture.md", "spec/01-overview.md", "README.md"}
	lines := docsOnly()
	c := &Change{Lines: lines, Crates: Crates(files, lines, members, groups)}
	if len(c.Crates) != 0 {
		t.Fatalf("crates: %v", c.Crates)
	}
	for _, g := range ForChange(committedGates(t), c) {
		runsCargoBuild := strings.Contains(g.Run, "cargo fmt") || strings.Contains(g.Run, "cargo clippy") ||
			strings.Contains(g.Run, "cargo test") || strings.Contains(g.Run, "vitest")
		if runsCargoBuild && g.Skip == "" {
			t.Errorf("%s runs on a docs-only change", g.Name)
		}
		if g.Name == "rulings" && g.Skip != "" {
			t.Error("spec check runs on every change")
		}
	}
}

func TestACardScriptRunsTheCardsAlone(t *testing.T) {
	members, groups := scopeWorld(t)
	files := []string{"crates/cards/src/scripts/set1/c002_speciesist.rs"}
	lines := ParseLines("full=true\nclippy=true\nrust_engine=true\nrust_cards=true\nrust_ai=true\nweb=true\n")
	crates := Crates(files, lines, members, groups)
	if !slices.Equal(crates, []string{"jackioh-cards"}) {
		t.Fatalf("crates: %v", crates)
	}
	gs := ForChange(committedGates(t), &Change{Lines: lines, Crates: crates})
	tests := gateNamed(t, gs, "cargo tests")
	if !strings.HasPrefix(tests.Run, "cargo test -p jackioh-cards --features jackioh-engine/testkit") || tests.Skip != "" {
		t.Errorf("cargo tests: %q (skip %q)", tests.Run, tests.Skip)
	}
	if clippy := gateNamed(t, gs, "clippy"); clippy.Run != "cargo clippy -p jackioh-cards --all-targets -- -D warnings" {
		t.Errorf("clippy: %q", clippy.Run)
	}
}

func TestAnEngineChangeRunsTheEngineAndEveryCrateOnIt(t *testing.T) {
	members, groups := scopeWorld(t)
	crates := Crates([]string{"crates/engine/src/combat.rs"}, nil, members, groups)
	for _, want := range []string{"jackioh-engine", "jackioh-cards", "jackioh-ai", "jackioh-server", "jackioh-tools",
		"jackioh-wasm-core"} {
		if !slices.Contains(crates, want) {
			t.Errorf("%s missing from %v", want, crates)
		}
	}
	// Every crate builds on the engine, so the gate runs as committed, over the workspace.
	c := &Change{Crates: crates, All: len(crates) == len(members)}
	if !c.All {
		t.Fatalf("crates: %v of %d", crates, len(members))
	}
	tests := gateNamed(t, ForChange(committedGates(t), c), "cargo tests")
	if !strings.HasPrefix(tests.Run, "cargo test --workspace ") {
		t.Errorf("cargo tests: %q", tests.Run)
	}
}

func TestALeafCrateRunsItselfAndWhatBuildsOnIt(t *testing.T) {
	members, groups := scopeWorld(t)
	server := Crates([]string{"crates/server/src/api/catalog.rs"}, nil, members, groups)
	if !slices.Equal(server, []string{"jackioh-server"}) {
		t.Errorf("server: %v", server)
	}
	// crates/wasm/core is its own crate, not crates/wasm's.
	core := Crates([]string{"crates/wasm/core/src/lib.rs"}, nil, members, groups)
	if slices.Contains(core, "jackioh-engine") || !slices.Contains(core, "jackioh-wasm-core") ||
		!slices.Contains(core, "jackioh-tools") {
		t.Errorf("wasm core: %v", core)
	}
}

func TestAFileOutsideTheCratesRunsTheGroupsCiScopeTurnsOn(t *testing.T) {
	members, groups := scopeWorld(t)
	// spec/07-tokens.md is read by the cards' catalog test (ci-scope.sh: rust_cards).
	lines := ParseLines("full=true\nclippy=false\nrust_cards=true\nrust_engine=false\nweb=false\n")
	crates := Crates([]string{"spec/07-tokens.md"}, lines, members, groups)
	if !slices.Equal(crates, []string{"jackioh-cards"}) {
		t.Fatalf("crates: %v", crates)
	}
	gs := ForChange(committedGates(t), &Change{Lines: lines, Crates: crates})
	if gateNamed(t, gs, "cargo tests").Skip != "" {
		t.Error("the cards' tests read spec/07-tokens.md")
	}
	if gateNamed(t, gs, "clippy").Skip == "" || gateNamed(t, gs, "rustfmt").Skip == "" {
		t.Error("no Rust source changed, so neither clippy nor rustfmt runs")
	}
	if gateNamed(t, gs, "web tests").Skip == "" {
		t.Error("ci-scope.sh says web=false")
	}
}

func TestWhatTheScopeCannotReadRunsEverything(t *testing.T) {
	c := &Change{All: true}
	for _, g := range ForChange(committedGates(t), c) {
		if g.Skip != "" || strings.Contains(g.Run, " -p ") {
			t.Errorf("%s: %q (skip %q)", g.Name, g.Run, g.Skip)
		}
	}
}

func TestTheCommittedGatesAreScoped(t *testing.T) {
	for _, root := range []string{".harness", ".squishy"} {
		cfg, err := os.ReadFile(filepath.Join(config.RepoRoot, root, "config.json"))
		if err != nil {
			t.Fatal(err)
		}
		for _, want := range []string{`"scope": "clippy"`, `"scope": "rust"`, `"scope": "web"`} {
			if !strings.Contains(string(cfg), want) {
				t.Errorf("%s/config.json has no %s", root, want)
			}
		}
	}
	scopes := map[string]string{}
	for _, g := range committedGates(t) {
		scopes[g.Name] = g.Scope
	}
	want := map[string]string{"rustfmt": "clippy", "catalog": "", "patches": "", "rulings": "",
		"clippy": "clippy", "cargo tests": ScopeRust, "web tests": "web"}
	for name, scope := range want {
		if scopes[name] != scope {
			t.Errorf("%s: scope %q, want %q", name, scopes[name], scope)
		}
	}
}
