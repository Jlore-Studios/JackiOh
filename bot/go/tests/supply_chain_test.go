// The workflows' supply chain and token (#2629, section 5): what an action's owner could change
// under us, and what a workflow's token may do.
package tests

import (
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
