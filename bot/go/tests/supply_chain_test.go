// The workflows' supply chain and token (#2629, section 5): what an action's owner could change
// under us, and what a workflow's token may do.
package tests

import (
	"io/fs"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"testing"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
)

// supplyChainFiles is every workflow and every local action.
func supplyChainFiles(t *testing.T) []string {
	t.Helper()
	files, err := filepath.Glob(filepath.Join(workflowsDir, "*.yml"))
	if err != nil || len(files) == 0 {
		t.Fatalf("no workflows: %v", err)
	}
	actions, err := filepath.Glob(filepath.Join(config.RepoRoot, ".github", "actions", "*", "action.yml"))
	if err != nil || len(actions) == 0 {
		t.Fatalf("no local actions: %v", err)
	}
	return append(files, actions...)
}

var supplyChainUses = regexp.MustCompile(`(?m)^\s*(?:- )?uses: (\S+)(.*)$`)

// A tag or branch is the owner's to move, so a third-party action runs only at the commit it was
// reviewed at, the tag it came from kept as a comment for the next bump. GitHub's own `actions/*`
// and the repository's `./.github/actions` are trusted as they are.
func TestSupplyChain_ThirdPartyActionsArePinnedToACommit(t *testing.T) {
	pinned := regexp.MustCompile(`^[^@]+@[0-9a-f]{40}$`)
	comment := regexp.MustCompile(`^ # \S+$`)
	for _, path := range supplyChainFiles(t) {
		for _, m := range supplyChainUses.FindAllStringSubmatch(readText(t, path), -1) {
			uses, rest := m[1], m[2]
			if strings.HasPrefix(uses, "./") || strings.HasPrefix(uses, "actions/") {
				continue
			}
			assertTrue(t, pinned.MatchString(uses) && comment.MatchString(rest),
				filepath.Base(path)+": "+uses+rest+" is not `owner/repo@<40-hex sha> # <tag>`")
		}
	}
}

// The repository's default token is read-only (infra/github.json), but a workflow without its own
// `permissions:` reads every scope; each names what it needs, and its jobs grant more.
func TestSupplyChain_EveryWorkflowNamesItsTokensPermissions(t *testing.T) {
	top := regexp.MustCompile(`(?m)^permissions:`)
	files, _ := filepath.Glob(filepath.Join(workflowsDir, "*.yml"))
	for _, path := range files {
		assertRegex(t, readText(t, path), top.String(), filepath.Base(path))
	}
}

// The bots' command workflows hold their secrets and a write token on a pull request's events (and a
// `pull_request_target` run, should one come back, holds the base's), so each checks out the default
// branch only, never the pull request's code.
func TestSupplyChain_PullRequestWorkflowsWithSecretsCheckOutTheDefaultBranch(t *testing.T) {
	files, _ := filepath.Glob(filepath.Join(workflowsDir, "*.yml"))
	checked := 0
	for _, path := range files {
		text := readText(t, path)
		commands := slices.Contains([]string{"bot-commands.yml", "squishy-commands.yml"}, filepath.Base(path))
		if !commands && !regexp.MustCompile(`(?m)^  pull_request_target:`).MatchString(text) {
			continue
		}
		lines := strings.Split(text, "\n")
		for i, line := range lines {
			col := strings.Index(line, "uses: actions/checkout@")
			if col < 0 {
				continue
			}
			// The step's other keys sit at the column of its `uses:`, its inputs deeper.
			body := []string{}
			for _, next := range lines[i+1:] {
				if len(next)-len(strings.TrimLeft(next, " ")) < col || strings.TrimSpace(next) == "" ||
					strings.HasPrefix(strings.TrimSpace(next), "- ") {
					break
				}
				body = append(body, next)
			}
			step := strings.Join(body, "\n")
			assertRegex(t, step, `ref: \$\{\{ github\.event\.repository\.default_branch\b`, filepath.Base(path))
			assertNotIn(t, "pull_request.head", step, filepath.Base(path))
			checked++
		}
	}
	assertTrue(t, checked > 0, "neither command workflow checks out the repository")
}

// dependabotEntry is one ecosystem's block of .github/dependabot.yml, comments left out.
func dependabotEntry(t *testing.T, ecosystem string) string {
	t.Helper()
	text := readText(t, filepath.Join(config.RepoRoot, ".github", "dependabot.yml"))
	text = regexp.MustCompile(`(?m)^\s*#.*\n`).ReplaceAllString(text, "")
	for _, entry := range strings.Split(text, "\n  - package-ecosystem: ")[1:] {
		if name, body, _ := strings.Cut(entry, "\n"); name == ecosystem {
			return body
		}
	}
	t.Fatalf("dependabot.yml has no %s entry", ecosystem)
	return ""
}

// Dependabot moves only the lock files of the directories it is given. Without /e2e its npm bump moved
// e2e/package.json and left e2e/pnpm-lock.yaml behind, which failed every `e2e smoke` shard (#9826).
func TestSupplyChain_DependabotCoversEveryPnpmLock(t *testing.T) {
	entry := dependabotEntry(t, "npm")
	locks := 0
	err := filepath.WalkDir(config.RepoRoot, func(path string, d fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		if d.IsDir() && slices.Contains([]string{"node_modules", "target", ".git"}, d.Name()) {
			return filepath.SkipDir
		}
		if d.Name() != "pnpm-lock.yaml" {
			return nil
		}
		rel, err := filepath.Rel(config.RepoRoot, filepath.Dir(path))
		if err != nil {
			return err
		}
		dir := "/" + strings.TrimPrefix(filepath.ToSlash(rel), ".")
		assertIn(t, `      - "`+dir+`"`+"\n", entry, dir+"/pnpm-lock.yaml is in no directory Dependabot's npm entry lists")
		locks++
		return nil
	})
	assertTrue(t, err == nil, err)
	assertTrue(t, locks > 0, "no pnpm-lock.yaml found")
}

// TypeScript 7's main entry no longer exports the compiler API typescript-eslint and the web's tests import,
// so a major is a person's to take: in the weekly group it turned the other bumps red with it (#9826).
func TestSupplyChain_DependabotLeavesTypeScriptMajorsToAPerson(t *testing.T) {
	assertIn(t, "    ignore:\n      - dependency-name: \"typescript\"\n        update-types: [\"version-update:semver-major\"]\n",
		dependabotEntry(t, "npm"))
}

// The page serves copies of the two Fontsource packages' files, named by version (R9598000), so a bump of the
// packages alone is always red (#10228). `update-types` leaves security updates on, which a bare name would not.
func TestSupplyChain_DependabotLeavesFontsourceToAPerson(t *testing.T) {
	entry := dependabotEntry(t, "npm")
	for _, name := range []string{"alegreya", "inter"} {
		assertIn(t, "      - dependency-name: \"@fontsource-variable/"+name+"\"\n"+
			"        update-types: [\"version-update:semver-major\", \"version-update:semver-minor\", \"version-update:semver-patch\"]\n",
			entry)
	}
}
