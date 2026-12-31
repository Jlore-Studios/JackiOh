// A code scanning alert's issue (`.github/ci/codeql_report.py`) is public and its alert is not: the work job
// reads the alert with its own token and tells the model alone, nothing of the alert's words reaches GitHub or
// the run's artifact. An alert two separate reads find false is dismissed by a job with no model, and its issue
// closes only once GitHub says the alert is closed (#10608, `internal/alerts`).
package tests

import (
	"path/filepath"
	"strings"
	"testing"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/fakes"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/runner"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/work"
)

const (
	codeAlertRule    = "zz/planted-rule-of-the-test"
	codeAlertSaid    = "A planted description of the flaw"
	codeAlertMessage = "This planted value reaches a planted sink."
	codeAlertPath    = "/repos/%s/code-scanning/alerts/77"
	codeAlertClose   = "<!-- bot: {\"status\": \"close\"} -->\nThe planted evidence."
)

var codeAlertWords = []string{codeAlertRule, codeAlertSaid, codeAlertMessage}

// codeAlertWorld is a night with issue #12 about alert 77, opened by `login`, and an alert API that answers with
// `status` (0 gives the alert). It returns the paths asked for.
func codeAlertWorld(t *testing.T, login, body string, status int) (*flowHarness, *[]string) {
	t.Helper()
	h := newFlowHarness(t)
	h.gh.AddIssue(12, fakes.Issue{Title: "Patch: fix code scanning alert 77 (critical severity)", Body: body,
		User: pyjson.New("login", login, "id", 41898282), Labels: flowLabels(config.LabelBuild, "difficulty:medium")})
	asked := &[]string{}
	h.gh.Patch.Request = func(method, path string, _ any, _ string, _ bool, _ bool) any {
		*asked = append(*asked, method+" "+path)
		if status != 0 {
			herr.Raise(&herr.GitHubError{Msg: "refused: " + codeAlertMessage, Status: status})
		}
		return pyjson.New("number", 77, "state", "open",
			"rule", pyjson.New("id", codeAlertRule, "name", codeAlertRule, "description", codeAlertSaid,
				"security_severity_level", "critical", "help", "How to fix it."),
			"most_recent_instance", pyjson.New("commit_sha", "abc123",
				"message", pyjson.New("text", codeAlertMessage),
				"location", pyjson.New("path", "src/game.txt", "start_line", 4, "end_line", 5)))
	}
	return h, asked
}

const codeAlertBody = "- [Alert 77](https://github.com/o/r/security/code-scanning/77), critical\n\n<!-- codeql-alert: 77 -->"

// codeAlertPublic is all a run leaves where anyone can read it: its result, #12's comments and the pull requests.
func codeAlertPublic(t *testing.T, h *flowHarness, result *pyjson.Object) string {
	t.Helper()
	said := append([]string{pyjson.Dumps(result), pyjson.Dumps(h.ctx.Store.Load())}, h.gh.BotComments(12)...)
	for _, pull := range h.gh.ListPulls("all", "", 200) {
		said = append(said, pyjson.Dumps(pull))
	}
	return strings.Join(said, "\n")
}

func TestCodeAlert_EveryCallIsToldTheAlertAndNothingPublicRepeatsIt(t *testing.T) {
	h, asked := codeAlertWorld(t, "github-actions[bot]", codeAlertBody, 0)
	leaky := "<!-- bot: {\"status\": \"done\", \"title\": \"Patch: fix " + codeAlertRule + "\"} -->\n" +
		codeAlertSaid + ": " + codeAlertMessage
	r := workFake(map[string]runner.Handler{
		"build":  workBuilder(map[string]string{"src/game.txt": "fixed\n"}, leaky),
		"review": workReviewer(workApprove)})
	planned, result := h.night(r)
	assertEqual(t, result.Get("status"), "approved", result.Get("reason"))
	assertEqual(t, *asked, []string{"GET " + strings.Replace(codeAlertPath, "%s", h.cfg.Repo, 1)})
	assertTrue(t, len(r.Calls) >= 2, len(r.Calls))
	for _, call := range r.Calls {
		for _, word := range append([]string{work.AlertRules, "src/game.txt, lines 4 to 5", "How to fix it."}, codeAlertWords...) {
			assertIn(t, word, call.SystemAppend, call.Role)
		}
	}
	assertEqual(t, len(h.gh.ListPulls("open", "", 200)), 1)
	public := codeAlertPublic(t, h, result) + pyjson.Dumps(planned)
	for _, word := range codeAlertWords {
		assertNotIn(t, word, public)
	}
}

func TestCodeAlert_OnlyAWorkflowsIssueWithOneMarkIsReadFor(t *testing.T) {
	for _, c := range [][2]string{
		{"someone", codeAlertBody},
		{"github-actions[bot]", "No mark."},
		{"github-actions[bot]", codeAlertBody + "\n<!-- codeql-alert: 78 -->"},
	} {
		h, asked := codeAlertWorld(t, c[0], c[1], 0)
		r := workFake(map[string]runner.Handler{
			"build": workBuilder(map[string]string{"src/game.txt": "v2\n"}), "review": workReviewer(workApprove)})
		h.night(r)
		assertEqual(t, len(*asked), 0, c)
		assertTrue(t, len(r.Calls) > 0, c)
		for _, call := range r.Calls {
			assertNotIn(t, work.AlertRules, call.SystemAppend, c)
		}
	}
}

// A builder that finds nothing to change and says no more has read the alert once: a second read that does not
// agree leaves the issue open and people's, as any answer of the first read's alone did before #10608.
func TestCodeAlert_ABuilderThatChangesNothingHandsItToPeopleAndLeavesTheIssueOpen(t *testing.T) {
	h, _ := codeAlertWorld(t, "github-actions[bot]", codeAlertBody, 0)
	_, result := h.night(workFake(map[string]runner.Handler{"build": workBuilder(map[string]string{}, codeAlertClose),
		"alert": workReviewer(codeAlertSecond("unsure"))}))
	assertEqual(t, result.Get("status"), "blocked", result.Get("reason"))
	assertEqual(t, h.gh.GetIssue(12).Get("state"), "open")
	assertIn(t, config.LabelHumanRequired, h.gh.LabelNames(12))
	said := strings.Join(h.gh.BotComments(12), "\n")
	assertIn(t, "Code scanning alert 77 looks like a false positive", said)
	assertNotIn(t, "The planted evidence.", said)
}

func TestCodeAlert_AnAlertTheRunMayNotReadGoesToPeopleBeforeAnyCall(t *testing.T) {
	for _, status := range []int{403, 404} {
		h, _ := codeAlertWorld(t, "github-actions[bot]", codeAlertBody, status)
		r := workFake(map[string]runner.Handler{})
		_, result := h.night(r)
		assertEqual(t, len(r.Calls), 0)
		assertEqual(t, result.Get("status"), "blocked", result.Get("reason"))
		assertIn(t, config.LabelHumanRequired, h.gh.LabelNames(12))
		assertIn(t, "security-events: read", strings.Join(h.gh.BotComments(12), "\n"))
		assertNotIn(t, codeAlertMessage, codeAlertPublic(t, h, result))
	}
}

func TestCodeAlert_AFailureThatPassesKeepsTheIssueQueued(t *testing.T) {
	h, _ := codeAlertWorld(t, "github-actions[bot]", codeAlertBody, 502)
	r := workFake(map[string]runner.Handler{})
	_, result := h.night(r)
	assertEqual(t, len(r.Calls), 0)
	assertEqual(t, result.Get("status"), "infra", result.Get("reason"))
	assertIn(t, config.LabelBuild, h.gh.LabelNames(12))
	assertNotIn(t, codeAlertMessage, codeAlertPublic(t, h, result))
}

func TestCodeAlert_OnlyTheModelJobMayReadAlertsAndItMayNotDismissThem(t *testing.T) {
	night := workflowsRead(t, "bot-night.yml")
	assertIn(t, "      security-events: read\n", workflowsJob(t, night, "work"))
	assertEqual(t, strings.Count(night, "security-events:"), 1)
	// The job that may dismiss one is not that workflow's: it runs no model and may write nothing else (#10608).
	dismissing := workflowsRead(t, "code-alerts.yml")
	assertEqual(t, strings.Count(dismissing, "security-events: write"), 1)
	dismiss := workflowsJob(t, dismissing, "dismiss")
	assertIn(t, "      security-events: write", dismiss)
	assertEqual(t, strings.Count(dismiss, ": write"), 1)
	assertIn(t, "run: harness alerts dismiss", dismiss)
	assertIn(t, "run: harness alerts close", workflowsJob(t, dismissing, "close"))
	for _, not := range []string{"secrets.", "harness work", "download-artifact", "self-hosted", "inputs"} {
		assertNotIn(t, not, dismissing)
	}
	files, err := filepath.Glob(filepath.Join(workflowsDir, "*.yml"))
	assertTrue(t, err == nil && len(files) > 10, err)
	may := map[string]bool{}
	for _, file := range files {
		if strings.Contains(readText(t, file), "security-events: write") {
			may[filepath.Base(file)] = true
		}
	}
	// Beside it only the scans may, to upload what they find.
	assertEqual(t, may, setOf("code-alerts.yml", "codeql.yml", "zap-baseline.yml"))
	// The mark this package looks for is the one the report writes.
	assertIn(t, `MARKER = "<!-- codeql-alert: %d -->"`,
		readText(t, filepath.Join(config.RepoRoot, ".github", "ci", "codeql_report.py")))
}
