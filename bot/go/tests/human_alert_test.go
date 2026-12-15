// #6078: an issue a workflow opens for a person names one as it opens, from the repository variable
// HUMAN_ALERT_ASSIGNEES, and the stuck-promotion watch opens no issue for a promotion whose checks ran
// before the last stuck issue's fix. Two "could not open" alerts sat 7.3 and 4.8 days labelled
// `human` and assigned to nobody (#3872, #5711), and two of the seven "stuck" alerts of the month to
// 2026-12-08 had nothing to build and waited on a person to say so (#3921, #5472).
package tests

import (
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"runtime"
	"sort"
	"strconv"
	"strings"
	"testing"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

const (
	humanAlertVariable = "${{ vars.HUMAN_ALERT_ASSIGNEES }}"
	humanAlertEnv      = "ASSIGNEES: " + humanAlertVariable
)

var (
	// An issue opened with the label that keeps every bot off it: written out, through the scripts'
	// HUMAN_LABEL, or through spec-fold.yml's `who`.
	humanAlertOpens = regexp.MustCompile(`--label "?human\b|"\$HUMAN_LABEL"|who="human"`)
	// Assigned in the call that opens it, or one login at a time right after.
	humanAlertAssigns = regexp.MustCompile(`--assignee "\$ASSIGNEES"|for \w+ in [^\n]*ASSIGNEES[^\n]*; do\n[^\n]*--add-assignee "\$\w+"`)
	humanAlertWritten = regexp.MustCompile(`(?m)^\s*(?:ASSIGNEES|assignees): *(.*)$`)
)

// humanAlertUnits is every place an issue can be opened from: each workflow's steps, each action and
// each shell script the workflows run, by a name that says where it is.
func humanAlertUnits(t *testing.T) map[string]string {
	t.Helper()
	units := map[string]string{}
	for _, name := range ownerWorkflows(t) {
		for i, step := range workflowsNextStep.Split(workflowsRead(t, name), -1) {
			units[name+" step "+strconv.Itoa(i)] = step
		}
	}
	for _, pattern := range []string{".github/actions/*/*.yml", ".github/actions/*/*.sh", "scripts/*.sh", "training/*.sh"} {
		paths, err := filepath.Glob(filepath.Join(config.RepoRoot, pattern))
		if err != nil {
			t.Fatal(err)
		}
		for _, path := range paths {
			rel, _ := filepath.Rel(config.RepoRoot, path)
			units[filepath.ToSlash(rel)] = readText(t, path)
		}
	}
	return units
}

// humanAlertUnassigned is the units that open an issue for a person and assign nobody, sorted.
func humanAlertUnassigned(units map[string]string) []string {
	missing := []string{}
	for name, text := range units {
		if !strings.Contains(text, "gh issue create") || !humanAlertOpens.MatchString(text) {
			continue
		}
		if !humanAlertAssigns.MatchString(text) {
			missing = append(missing, name)
			continue
		}
		// A workflow's own step reads the variable; a script takes ASSIGNEES from the step that runs it.
		if strings.Contains(name, ".yml step ") && !strings.Contains(text, humanAlertEnv) {
			missing = append(missing, name+" (no "+humanAlertEnv+")")
		}
	}
	sort.Strings(missing)
	return missing
}

func TestHumanAlert_EveryIssueOpenedForAPersonIsAssignedAsItOpens(t *testing.T) {
	units := humanAlertUnits(t)
	assertEqual(t, humanAlertUnassigned(units), []string{})
	// The ones the audit counted are among them, so the scan reads what it should.
	opening := 0
	for _, text := range units {
		if strings.Contains(text, "gh issue create") && humanAlertOpens.MatchString(text) {
			opening++
		}
	}
	assertTrue(t, opening >= 12, opening)
	for _, name := range []string{".github/actions/bot-token/check.sh", "training/gather-alert.sh", "scripts/deploy-rollback.sh", "scripts/promote-production.sh"} {
		assertTrue(t, humanAlertOpens.MatchString(units[name]), name)
	}
	// A step that runs the gather lane's alert hands it the people.
	for name, text := range units {
		if strings.Contains(text, `sh training/gather-alert.sh "`) {
			assertIn(t, humanAlertEnv, text, name)
		}
	}
}

func TestHumanAlert_AnAlertWithNoAssigneeFails(t *testing.T) {
	ship := workflowsRead(t, "patches-ship.yml")
	step := workflowsStep(t, workflowsJob(t, ship, "ship"), "name: report a refused promotion")
	assertEqual(t, humanAlertUnassigned(map[string]string{"patches-ship.yml step 1": step}), []string{})
	// #3872's and #5711's alert, as it was: labelled `human`, assigned to nobody.
	loop := regexp.MustCompile(`(?m)^ *for who in \$\{ASSIGNEES//,/ \}; do\n.*\n.*\n *done\n`)
	assertTrue(t, loop.MatchString(step))
	assertEqual(t, humanAlertUnassigned(map[string]string{"patches-ship.yml step 1": loop.ReplaceAllString(step, "")}),
		[]string{"patches-ship.yml step 1"})
	// One that assigns but reads no variable.
	assertEqual(t, humanAlertUnassigned(map[string]string{"patches-ship.yml step 1": strings.Replace(step, humanAlertEnv, "ASSIGNEES: someone", 1)}),
		[]string{"patches-ship.yml step 1 (no " + humanAlertEnv + ")"})
	// A script, and an issue queued for a bot, which is not a person's.
	assertEqual(t, humanAlertUnassigned(map[string]string{
		"scripts/a.sh": `gh issue create --title x --label "$HUMAN_LABEL" --body y`,
		"scripts/b.sh": `gh issue create --title x --label "bot:build" --body y`,
		"scripts/c.sh": `gh issue create --title x --label human --assignee "$ASSIGNEES" --body y`,
	}), []string{"scripts/a.sh"})
}

// The Python a workflow runs opens issues too (#6078). Each script that opens one labelled `human`
// hands `gh issue create` the people the step passes it as ASSIGNEES, and the step that runs it with
// the command that opens the issue reads them from the variable. A new such script fails here until
// it is listed with that command.
var humanAlertPython = map[string]*regexp.Regexp{
	".github/ci/owner_check.py":   regexp.MustCompile(`python3 \.github/ci/owner_check\.py --repo`),
	".github/hygiene/audit.py":    regexp.MustCompile(`python3 \.github/hygiene/audit\.py issue `),
	".github/hygiene/branches.py": regexp.MustCompile(`python3 \.github/hygiene/branches\.py issue skills `),
}

func TestHumanAlert_APythonScriptThatOpensAnIssueForAPersonAssignsIt(t *testing.T) {
	opens := regexp.MustCompile(`"issue", "create"`)
	human := regexp.MustCompile(`"human"`)
	found := []string{}
	for _, pattern := range []string{".github/*/*.py", "scripts/*.py", "training/*.py"} {
		paths, err := filepath.Glob(filepath.Join(config.RepoRoot, pattern))
		if err != nil {
			t.Fatal(err)
		}
		for _, path := range paths {
			text := readText(t, path)
			if !opens.MatchString(text) || !human.MatchString(text) {
				continue
			}
			rel, _ := filepath.Rel(config.RepoRoot, path)
			rel = filepath.ToSlash(rel)
			found = append(found, rel)
			// It reads the people from ASSIGNEES, or calls the helper beside it that does.
			assertTrue(t, strings.Contains(text, `os.environ.get("ASSIGNEES"`) || strings.Contains(text, "branches.assignees()"), rel)
		}
	}
	sort.Strings(found)
	listed := []string{}
	for name := range humanAlertPython {
		listed = append(listed, name)
	}
	sort.Strings(listed)
	assertEqual(t, found, listed)
	// The step that runs each one's issue command hands it the people.
	for name, command := range humanAlertPython {
		steps := 0
		for unit, text := range humanAlertUnits(t) {
			if strings.Contains(unit, ".yml step ") && command.MatchString(text) {
				steps++
				assertIn(t, humanAlertEnv, text, name+" in "+unit)
			}
		}
		assertTrue(t, steps >= 1, name)
	}
}

// No login is written into a workflow or the token check: the variable lists them.
func TestHumanAlert_NoWorkflowWritesALogin(t *testing.T) {
	for name, text := range humanAlertUnits(t) {
		if !strings.Contains(name, ".yml step ") {
			continue
		}
		for _, m := range humanAlertWritten.FindAllStringSubmatch(text, -1) {
			assertEqual(t, m[1], humanAlertVariable, name)
		}
		if strings.Contains(text, "/.github/actions/bot-token\n") {
			assertIn(t, "assignees: "+humanAlertVariable, text, name)
		}
	}
	night := loadsObject(t, readText(t, filepath.Join(config.RepoRoot, ".harness", "config.json")))
	action := readText(t, filepath.Join(config.RepoRoot, botTokenAction, "action.yml"))
	for _, login := range pyjson.Strings(night.Get("decision_assignees")) {
		assertNotIn(t, login, action)
	}
	// Its script assigns what it is handed, never a login of its own.
	assertNotRegex(t, readText(t, filepath.Join(config.RepoRoot, botTokenAction, "check.sh")), `--(add-)?assignee "?[A-Za-z]`)
	// The variable is declared where the repository's settings are, and described where they are listed.
	tf := readText(t, filepath.Join(config.RepoRoot, "infra", "github.tf"))
	assertRegex(t, tf, `(?s)resource "github_actions_variable" "human_alert_assignees" \{.*?variable_name = "HUMAN_ALERT_ASSIGNEES"`)
	assertIn(t, "| `HUMAN_ALERT_ASSIGNEES` |", readText(t, filepath.Join(config.RepoRoot, "docs", "repository-secrets.md")))
}

const humanAlertWatch = "escalate each promotion or log still stuck 2 hours after it opened"

// A stuck alert of the month to 2026-12-08, as its thread and its promotion's record give it.
type humanAlertStuck struct {
	issue, promotion  string
	opened, fired     string // the promotion's createdAt, and the alert's
	closed            string // the alert's closedAt
	closedBy          string
	firesUnderTheRule bool
}

// What closed each (read from the threads, #6078). The five the night bot's own fix closed still
// fire: the alert is what queued that fix, and nothing else would have. The two that had nothing to
// build, because their promotions' checks ran before the fix of the alert before theirs, do not.
var humanAlertSeven = []humanAlertStuck{
	{"3917", "3916", "2026-11-14T07:31:18Z", "2026-11-14T09:39:24Z", "2026-11-14T12:00:29Z", "the night bot's fix #3918", true},
	{"3921", "3919", "2026-11-14T11:16:52Z", "2026-11-14T13:24:48Z", "2026-11-15T08:40:46Z", "by hand: #3918 had fixed its red test 44 minutes after it opened", false},
	{"4272", "4269", "2026-11-19T16:26:20Z", "2026-11-19T18:53:14Z", "2026-11-19T21:12:44Z", "the night bot's fix #4277", true},
	{"4321", "4312", "2026-11-20T13:12:05Z", "2026-11-20T15:19:48Z", "2026-11-20T17:29:37Z", "the night bot's fix #4326", true},
	{"5339", "5329", "2026-11-28T17:24:57Z", "2026-11-28T19:37:30Z", "2026-11-28T22:54:03Z", "the night bot's fix #5361", true},
	{"5461", "5450", "2026-11-29T17:39:20Z", "2026-11-29T19:40:33Z", "2026-11-29T22:42:19Z", "the night bot's fix #5469", true},
	{"5472", "5464", "2026-11-29T20:43:42Z", "2026-11-29T22:55:12Z", "2026-11-30T00:29:10Z", "by hand: #5469 fixed its red tests two hours after it opened", false},
}

// humanAlertWatchRun runs the watch's script at `now` (an RFC 3339 time) on one stuck promotion, red
// on one check, with the stuck issues that exist then. It returns what the fake gh was asked to do.
func humanAlertWatchRun(t *testing.T, now, promotion, opened, base, main, issues string) string {
	t.Helper()
	if runtime.GOOS != "linux" {
		t.Skip("the step's `date -d` is GNU's, as the runner's is")
	}
	script := workflowsScript(t, workflowsJob(t, workflowsRead(t, "patches-ship.yml"), "watch"), humanAlertWatch)
	dir := t.TempDir()
	fake := `#!/bin/sh
for last; do :; done
case "$1 $2" in
  "api repos/o/r/commits/main") echo "$FAKE_MAIN" ;;
  "api -H") echo "[]" ;;
  "pr list") printf '%s' "$FAKE_PRS" | jq -r "$last" ;;
  "pr view") printf '%s' '{"mergeable":"MERGEABLE","statusCheckRollup":[{"name":"rust (test cards lib)","status":"COMPLETED","conclusion":"FAILURE","detailsUrl":"https://example.invalid/job"}]}' ;;
  "issue list") printf '%s' "$FAKE_ISSUES" | jq -c "$last" ;;
  "issue create") echo "issue create" >> "$FAKE_LOG"; echo https://example.invalid/issues/9 ;;
  "issue edit" | "issue comment" | "workflow run") echo "$1 $2 $3" >> "$FAKE_LOG" ;;
  "run list") echo "[]" ;;
  *) echo "unexpected gh $*" >&2; exit 1 ;;
esac
`
	assertEqual(t, os.WriteFile(filepath.Join(dir, "gh"), []byte(fake), 0o755), nil)
	epoch, err := exec.Command("date", "-u", "-d", now, "+%s").Output()
	if err != nil {
		t.Fatal(err)
	}
	prs := `[{"number":` + promotion + `,"headRefName":"patches/ship-0123456789","createdAt":"` + opened +
		`","url":"https://example.invalid/pull/` + promotion + `","body":"Promotes the card patches pending on main at ` + base + ` (SPEC R646): v0.1.1."}]`
	log := filepath.Join(dir, "log")
	cmd := exec.Command("bash", "-e", "-c", script)
	cmd.Env = append(os.Environ(),
		"PATH="+dir+":"+os.Getenv("PATH"), "FAKE_LOG="+log, "FAKE_MAIN="+main, "FAKE_PRS="+prs, "FAKE_ISSUES="+issues,
		"NOW="+strings.TrimSpace(string(epoch)), "REPO=o/r", "STUCK_AFTER_SECONDS=7200", "LOG_ESCALATIONS=3",
		"NIGHT_BOT=a-bot", "TITLE=CI: a patches promotion or log is stuck", "TECHNICAL=crates/cards/patches/technical.json")
	out, err := cmd.CombinedOutput()
	if err != nil {
		t.Fatalf("the watch failed: %v\n%s", err, out)
	}
	did, _ := os.ReadFile(log)
	return string(did) + string(out)
}

// humanAlertIssues is the stuck issues of the seven that were open or closed at `now`, as `gh issue
// list --json number,title,state,body,comments,closedAt` gives them.
func humanAlertIssues(now string) string {
	rows := []string{}
	for _, a := range humanAlertSeven {
		if a.fired >= now {
			continue
		}
		state, closed := "OPEN", "null"
		if a.closed < now {
			state, closed = "CLOSED", `"`+a.closed+`"`
		}
		rows = append(rows, `{"number":`+a.issue+`,"title":"CI: a patches promotion or log is stuck","state":"`+state+
			`","body":"<!-- stuck #`+a.promotion+` -->","comments":[],"closedAt":`+closed+`}`)
	}
	return "[" + strings.Join(rows, ",") + "]"
}

func TestHumanAlert_ReplayingTheSevenStuckAlerts(t *testing.T) {
	base, main := strings.Repeat("a", 40), strings.Repeat("b", 40)
	fired := 0
	for _, a := range humanAlertSeven {
		did := humanAlertWatchRun(t, a.fired, a.promotion, a.opened, base, main, humanAlertIssues(a.fired))
		if a.firesUnderTheRule {
			fired++
			assertIn(t, "issue create\nissue edit https://example.invalid/issues/9\n", did, a.issue+", closed by "+a.closedBy)
			assertNotIn(t, "workflow run", did, a.issue)
			continue
		}
		// Nothing to build: it ships again from the newer main, and no issue waits on a person.
		assertNotIn(t, "issue create", did, a.issue+", closed "+a.closedBy)
		assertIn(t, "workflow run patches-ship.yml\n", did, a.issue)
		assertIn(t, "so its checks ran without that fix; shipping again from main at "+main, did, a.issue)
	}
	assertEqual(t, fired, 5)
	assertEqual(t, len(humanAlertSeven)-fired, 2)
}

// The rule spares only a promotion a fix can have reached: one opened after the last stuck issue
// closed fires, and so does one whose main has not moved since it shipped.
func TestHumanAlert_APromotionAFixCannotHaveReachedStillFires(t *testing.T) {
	base, main := strings.Repeat("a", 40), strings.Repeat("b", 40)
	closed := `[{"number":7,"title":"CI: a patches promotion or log is stuck","state":"CLOSED","body":"<!-- stuck #5 -->","comments":[],"closedAt":"2026-11-14T12:00:29Z"}]`
	spared := humanAlertWatchRun(t, "2026-11-14T13:24:48Z", "9", "2026-11-14T11:16:52Z", base, main, closed)
	assertIn(t, "#9: stuck, it opened before #7 closed", spared)
	assertNotIn(t, "issue create", spared)
	// Opened a second after that issue closed: its checks ran with the fix.
	assertIn(t, "issue create\n", humanAlertWatchRun(t, "2026-11-14T15:00:00Z", "9", "2026-11-14T12:00:30Z", base, main, closed))
	// Main is where it was when this shipped, so no fix has landed since.
	assertIn(t, "issue create\n", humanAlertWatchRun(t, "2026-11-14T13:24:48Z", "9", "2026-11-14T11:16:52Z", base, base, closed))
	// While that issue is still open, the escalation joins it, as before.
	open := strings.Replace(strings.Replace(closed, "CLOSED", "OPEN", 1), `"2026-11-14T12:00:29Z"`, "null", 1)
	joined := humanAlertWatchRun(t, "2026-11-14T13:24:48Z", "9", "2026-11-14T11:16:52Z", base, main, open)
	assertIn(t, "issue comment 7\n", joined)
	assertNotIn(t, "issue create", joined)
	// Younger than STUCK_AFTER_SECONDS: left alone.
	young := humanAlertWatchRun(t, "2026-11-14T13:00:00Z", "9", "2026-11-14T11:16:52Z", base, main, "[]")
	assertIn(t, "#9: open 103 minutes; waiting", young)
	assertNotIn(t, "issue create", young)
}

// The delay is a named number in the workflow, with the seven as its reason.
func TestHumanAlert_TheDelayIsNamedWithTheSevenAsItsReason(t *testing.T) {
	ship := workflowsRead(t, "patches-ship.yml")
	step := workflowsStep(t, workflowsJob(t, ship, "watch"), "name: "+humanAlertWatch)
	assertIn(t, `STUCK_AFTER_SECONDS: "7200"`, step)
	for _, a := range humanAlertSeven {
		assertIn(t, "#"+a.issue, ship)
	}
	assertIn(t, "bot/go/tests/human_alert_test.go replays the seven.", ship)
}
