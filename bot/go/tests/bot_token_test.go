package tests

// A refused BOT_GITHUB_TOKEN is reported once, by its cause, by every workflow that uses it
// (#6012): each runs `.github/actions/bot-token` before its first step that uses the token, and its
// own failure report stays quiet about a refusal. bot/tests/test_bot_token.py runs the check's
// script itself.

import (
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
	"testing"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
)

const (
	botTokenSecret = "secrets.BOT_GITHUB_TOKEN"
	botTokenStep   = "name: BOT_GITHUB_TOKEN is accepted"
	botTokenAction = ".github/actions/bot-token"
)

// claude-3-cap.yml ends itself on 2026-12-11 by reverting the commit that added it (#5735), and an
// edit to the file since would make that revert conflict, so it keeps reading the token unchecked
// until it is gone.
var botTokenExempt = map[string]bool{"claude-3-cap.yml": true}

var botTokenJobHead = regexp.MustCompile(`(?m)^  ([a-z][\w-]*):\n`)

// botTokenReaders is every workflow that reads the secret, to its text.
func botTokenReaders(t *testing.T) map[string]string {
	t.Helper()
	entries, err := os.ReadDir(workflowsDir)
	if err != nil {
		t.Fatal(err)
	}
	found := map[string]string{}
	for _, entry := range entries {
		if !strings.HasSuffix(entry.Name(), ".yml") {
			continue
		}
		text := workflowsRead(t, entry.Name())
		if strings.Contains(text, botTokenSecret) {
			found[entry.Name()] = text
		}
	}
	return found
}

// botTokenJobs is a workflow's jobs, by name, each its block.
func botTokenJobs(t *testing.T, text string) map[string]string {
	t.Helper()
	start := strings.Index(text, "\njobs:\n")
	if start < 0 {
		t.Fatal("no jobs:")
	}
	body := text[start+len("\njobs:\n"):]
	heads := botTokenJobHead.FindAllStringSubmatchIndex(body, -1)
	jobs := map[string]string{}
	for i, h := range heads {
		end := len(body)
		if i+1 < len(heads) {
			end = heads[i+1][0]
		}
		jobs[body[h[2]:h[3]]] = body[h[1]:end]
	}
	return jobs
}

// botTokenSteps is a job's steps, in order.
func botTokenSteps(job string) []string {
	parts := workflowsNextStep.Split(job, -1)
	return parts[1:]
}

func TestBotToken_EveryWorkflowThatReadsTheTokenChecksItFirst(t *testing.T) {
	readers := botTokenReaders(t)
	names := []string{}
	for name := range readers {
		names = append(names, name)
	}
	sort.Strings(names)
	// The eleven of #6012.
	assertEqual(t, names, []string{"bot-commands.yml", "bot-night.yml", "bot-status.yml", "claude-3-cap.yml",
		"patches-ship.yml", "promote-production.yml", "promote-staging.yml", "releases.yml", "spec-fold.yml",
		"sweep.yml", "winrates-refresh.yml"})
	checked := 0
	for _, name := range names {
		if botTokenExempt[name] {
			continue
		}
		text := readers[name]
		for job, block := range botTokenJobs(t, text) {
			if !strings.Contains(block, botTokenSecret) {
				continue
			}
			where := name + " " + job
			steps := botTokenSteps(block)
			first := -1
			for i, step := range steps {
				if strings.Contains(step, botTokenSecret) {
					first = i
					break
				}
			}
			assertTrue(t, first >= 0, where)
			check := steps[first]
			assertTrue(t, strings.HasPrefix(check, botTokenStep+"\n"), where+": the first step that reads the token is its check")
			assertIn(t, "        id: token\n", check, where)
			assertRegex(t, check, `(?m)^        uses: \./(\.bot-token/)?`+regexp.QuoteMeta(botTokenAction)+`\n`, where)
			assertIn(t, "          token: ${{ secrets.BOT_GITHUB_TOKEN }}\n", check, where)
			// Nothing before the check checks out with a secret's token.
			for _, step := range steps[:first] {
				assertNotIn(t, "token: ${{ secrets.", step, where)
			}
			// The action's own files come from somewhere: the job's checkout, or a sparse one of
			// the action alone into `.bot-token/`, kept nowhere.
			if strings.Contains(check, "uses: ./.bot-token/") {
				sparse := steps[first-1]
				assertTrue(t, strings.HasPrefix(sparse, "uses: actions/checkout@") ||
					strings.Contains(sparse, "\n        uses: actions/checkout@"), where)
				assertIn(t, "          sparse-checkout: .github/actions/bot-token\n", sparse, where)
				assertIn(t, "          path: .bot-token\n", sparse, where)
				assertIn(t, "          persist-credentials: false\n", sparse, where)
			} else {
				before := strings.Join(steps[:first], "")
				assertIn(t, "uses: actions/checkout@", before, where)
			}
			// The check opens its issue with the run's token, which needs issues: write.
			grants := text[:strings.Index(text, "\njobs:\n")]
			if strings.Contains(block, "    permissions:\n") {
				grants = block
			}
			assertRegex(t, grants, `(?m)^\s+issues: write`, where)
			checked++
		}
	}
	assertEqual(t, checked, 12) // the jobs of the ten, two each in bot-night and promote-production
}

// A refusal is the check's to report: each workflow's own failure report stays quiet about it.
func TestBotToken_ARefusalOpensNoFailureIssueOfTheWorkflowsOwn(t *testing.T) {
	staging := workflowsRead(t, "promote-staging.yml")
	assertIn(t, "refused: ${{ steps.token.outputs.refused }}", workflowsJob(t, staging, "promote"))
	assertIn(t, "needs.promote.outputs.refused != 'true'", workflowsJob(t, staging, "report"))
	production := workflowsRead(t, "promote-production.yml")
	assertIn(t, "refused: ${{ steps.token.outputs.refused }}", workflowsJob(t, production, "promote"))
	assertIn(t, "needs.promote.outputs.refused != 'true'", workflowsJob(t, production, "report"))
	releases := workflowsRead(t, "releases.yml")
	assertIn(t, "refused: ${{ steps.token.outputs.refused }}", workflowsJob(t, releases, "publish"))
	assertIn(t, "needs.publish.outputs.refused != 'true'", workflowsJob(t, releases, "report"))
	assertIn(t, "if: failure() && steps.token.outputs.refused != 'true'",
		workflowsStep(t, workflowsRead(t, "patches-ship.yml"), "name: report a refused promotion"))
	fold := workflowsRead(t, "spec-fold.yml")
	assertIn(t, "if: failure() && steps.token.outputs.refused != 'true'",
		workflowsStep(t, fold, "name: report a failed fold"))
	// bot-night's breaks go to bot-broke, which skips a run that failed at the check alone.
	broke := workflowsRead(t, "bot-broke.yml")
	assertIn(t, "TOKEN_STEP: "+strings.TrimPrefix(botTokenStep, "name: ")+"\n", broke)
	assertIn(t, `if [ "$steps" = "$TOKEN_STEP" ]; then`, broke)
	// bot-status's loop would restart itself into the same refusal every few seconds.
	status := workflowsRead(t, "bot-status.yml")
	assertIn(t, "steps.token.outputs.refused != 'true'", status[strIndex(t, status, "- name: Start the next loop"):])
}

// spec-fold runs the check daily with every permission and the expiry warning, and goes on past a
// refusal so the fold still goes up on its branch, but the run ends red.
func TestBotToken_SpecFoldIsTheDailyCheck(t *testing.T) {
	text := workflowsRead(t, "spec-fold.yml")
	assertRegex(t, text, `schedule:\n    - cron: "\d+ \d+ \* \* \*"`)
	check := workflowsStep(t, text, botTokenStep)
	assertIn(t, `daily: "true"`, check)
	assertIn(t, "continue-on-error: true", check)
	assertLess(t, strIndex(t, text, botTokenStep), strIndex(t, text, "uses: ./.github/actions/setup"))
	last := workflowsStep(t, text, "name: a refused BOT_GITHUB_TOKEN fails the run")
	assertIn(t, "if: always() && steps.token.outputs.refused == 'true'", last)
	assertIn(t, "exit 1", last)
}

// The issue goes to the people the repository variable HUMAN_ALERT_ASSIGNEES lists (#6078), never to
// the bot: the action holds no login (human_alert_test.go), and each caller passes the variable.
func TestBotToken_TheIssueIsAssignedToPeopleNeverTheBot(t *testing.T) {
	action := readText(t, filepath.Join(config.RepoRoot, botTokenAction, "action.yml"))
	night := loadsObject(t, readText(t, filepath.Join(config.RepoRoot, ".harness", "config.json")))
	assertIn(t, "  assignees:\n", action)
	assertIn(t, "        ASSIGNEES: ${{ inputs.assignees }}\n", action)
	assertNotIn(t, night.Str("bot_login"), action)
	script := readText(t, filepath.Join(config.RepoRoot, botTokenAction, "check.sh"))
	// It assigns ASSIGNEES alone, commas or spaces between the logins.
	assertEqual(t, strings.Count(script, "--add-assignee"), 1)
	assertIn(t, `for who in ${ASSIGNEES//,/ }; do`, script)
	assertIn(t, "TITLE='`BOT_GITHUB_TOKEN` was refused'", script)
	assertIn(t, `--label human --label "priority:high"`, script)
	assertIn(t, "GH_TOKEN: ${{ github.token }}", action)
	assertIn(t, `--add-assignee "$who"`, script)
}

// docs/repository-secrets.md says how to rotate it and lists every workflow to run again.
func TestBotToken_TheDocsListEveryWorkflowToRunAgain(t *testing.T) {
	page := readText(t, filepath.Join(config.RepoRoot, "docs", "repository-secrets.md"))
	start := strIndex(t, page, "### When `BOT_GITHUB_TOKEN` is refused")
	section := page[start:]
	section = section[:strIndex(t, section, "\n## ")]
	listed := regexp.MustCompile("`([a-z0-9-]+\\.yml)`").FindAllStringSubmatch(section, -1)
	got := map[string]bool{}
	for _, m := range listed {
		got[m[1]] = true
	}
	want := map[string]bool{}
	for name := range botTokenReaders(t) {
		want[name] = true
	}
	assertEqual(t, got, want)
	assertIn(t, "`public_repo` and `workflow`", section)
	// The script links the section by its anchor.
	assertIn(t, "repository-secrets.md#when-bot_github_token-is-refused",
		readText(t, filepath.Join(config.RepoRoot, botTokenAction, "check.sh")))
}
