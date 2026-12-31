// The two owners (#6036, infra/README.md "The two owners"): two repository variables say what this
// repository owns, so a fork, a mirror or a moved copy fires none of it, and at most one repository
// does each. PIPELINE_OWNER guards what deploys or promotes; RELEASE_LINE_OWNER guards what writes
// the release line: `main`, its issues and the bots. ownerOf is the two lists.
//
// Every workflow file is in ownerOf or in ownerExempt, so a new one fails here until it is put in
// one. In a guarded workflow every job carries its variable's guard, in an `if:` that is the job's
// first key, in one of two forms:
//
//   - strict, `vars.X == 'true'` alone or `&& (…)`: nowhere else, not even by hand;
//   - loose, `github.event_name == 'workflow_dispatch' || vars.X == 'true'` alone or `(…) && (…)`
//     (gather.yml's own switch has this form), which a person may start by hand anywhere; a job that
//     tests a pull request may also start with `github.event_name == 'pull_request' || `.
//
// So a guard runs only where its variable reads `true`, and a fork or a copy with neither runs none of it
// (#8241; `!= 'false'`, which ran on an unset variable, is no guard here).
//
// A job that can write (a write permission, or a secret) is strict. A job that calls another workflow
// (`uses:`) carries the guard of the workflow it calls.
package tests

import (
	"fmt"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
	"testing"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
)

const (
	pipelineOwner    = "PIPELINE_OWNER"
	releaseLineOwner = "RELEASE_LINE_OWNER"
	// ownerCheck is the daily check that names a guarded workflow whose scheduled run was skipped
	// (.github/ci/owner_check.py). It reads, and carries no guard: it must run when a variable is lost.
	ownerCheck = "owner-check.yml"
)

// ownerOf is which variable guards each workflow (#6036's two lists, and the workflows it does not
// name that file an alert or run on a schedule, under the variable of what they write to).
var ownerOf = map[string]string{
	// What deploys or promotes.
	"deploy-staging.yml":     pipelineOwner,
	"promote-staging.yml":    pipelineOwner,
	"promote-production.yml": pipelineOwner,
	"super.yml":              pipelineOwner, // its scheduled run starts the daily runs on staging
	"db-size.yml":            pipelineOwner,
	"cf-spend.yml":           pipelineOwner,
	"cutover.yml":            pipelineOwner,
	"zap-baseline.yml":       pipelineOwner,
	// What writes the release line.
	"patches-ship.yml":      releaseLineOwner,
	"releases.yml":          releaseLineOwner,
	"spec-fold.yml":         releaseLineOwner,
	"winrates-refresh.yml":  releaseLineOwner,
	"gather-production.yml": releaseLineOwner,
	"gather.yml":            releaseLineOwner,
	"sweep.yml":             releaseLineOwner,
	// The bots.
	"bot-night.yml":        releaseLineOwner,
	"bot-commands.yml":     releaseLineOwner,
	"bot-cache.yml":        releaseLineOwner,
	"bot-status.yml":       releaseLineOwner,
	"bot-broke.yml":        releaseLineOwner,
	"squishy-run.yml":      releaseLineOwner,
	"squishy-commands.yml": releaseLineOwner,
	"claude-wake.yml":      releaseLineOwner,
	"comments.yml":         releaseLineOwner, // each job calls a workflow, and carries that one's guard
	"issues.yml":           releaseLineOwner, // likewise
	"ci-finished.yml":      releaseLineOwner, // likewise
	"triage.yml":           releaseLineOwner,
	// The hygiene workflows.
	"hygiene.yml":        releaseLineOwner,
	"hygiene-delete.yml": releaseLineOwner,
	"code-audit.yml":     releaseLineOwner,
	"translations.yml":   releaseLineOwner,
	// Not named by #6036: each files an issue or runs on a schedule, and writes to this repository.
	"mutants.yml":            releaseLineOwner,
	"ci-duration.yml":        releaseLineOwner,
	"lock-conversations.yml": releaseLineOwner,
	"dependency-audit.yml":   releaseLineOwner,
	"codeql.yml":             releaseLineOwner,
	"code-alerts.yml":        releaseLineOwner,
	"battlegrounds.yml":      releaseLineOwner,
	"ai-decline.yml":         releaseLineOwner,
	"dequeued.yml":           releaseLineOwner,
}

// ownerExempt are the workflows a copy of this repository may run on its own.
var ownerExempt = map[string]string{
	"ci.yml":       "CI: a copy should be able to test its pull requests",
	"pr-title.yml": "reads a pull request's title with a read-only token",
	"voice.yml":    "opt-in, commits rendered lines to the branch it runs on, never main or _production",
	ownerCheck:     "the daily check for a lost variable: guarded, it would skip with what it watches",
}

var (
	ownerJobHead  = regexp.MustCompile(`^  ([A-Za-z][\w-]*):\s*$`)
	ownerWrapped  = regexp.MustCompile(`^\$\{\{\s*(.*?)\s*\}\}$`)
	ownerSchedule = regexp.MustCompile(`(?m)^  schedule:`)
	ownerUses     = regexp.MustCompile(`(?m)^    uses: \./\.github/workflows/([\w.-]+)\s*$`)
	ownerSecret   = regexp.MustCompile(`secrets\.[A-Z]|secrets\[|secrets: inherit`)
	ownerWrite    = regexp.MustCompile(`:\s*write\b`)
)

type ownerJob struct {
	name     string
	body     string // the job's lines, its head left out
	firstKey string // the job's first key
	cond     string // the `if:` expression on one line, `${{ }}` taken off; "" when there is none
}

// ownerJobs reads each job under `jobs:`: its first key and its top-level `if:`.
func ownerJobs(text string) []ownerJob {
	lines := strings.Split(text, "\n")
	start := -1
	for i, l := range lines {
		if l == "jobs:" {
			start = i + 1
			break
		}
	}
	if start < 0 {
		return nil
	}
	var jobs []ownerJob
	var body []string
	flush := func() {
		if len(jobs) > 0 {
			jobs[len(jobs)-1].body = strings.Join(body, "\n")
		}
		body = nil
	}
	for i := start; i < len(lines); i++ {
		l := lines[i]
		if m := ownerJobHead.FindStringSubmatch(l); m != nil {
			flush()
			jobs = append(jobs, ownerJob{name: m[1]})
			continue
		}
		if len(jobs) == 0 {
			continue
		}
		body = append(body, l)
		job := &jobs[len(jobs)-1]
		if job.firstKey == "" && strings.HasPrefix(l, "    ") && !strings.HasPrefix(l, "     ") &&
			!strings.HasPrefix(strings.TrimSpace(l), "#") {
			job.firstKey, _, _ = strings.Cut(strings.TrimSpace(l), ":")
		}
		if strings.HasPrefix(l, "    if:") && job.cond == "" {
			v := strings.TrimSpace(strings.TrimPrefix(l, "    if:"))
			if v == ">-" || v == ">" || v == "|" || v == "|-" {
				var parts []string
				for i+1 < len(lines) && strings.HasPrefix(lines[i+1], "      ") {
					i++
					body = append(body, lines[i])
					parts = append(parts, strings.TrimSpace(lines[i]))
				}
				v = strings.Join(parts, " ")
			}
			if m := ownerWrapped.FindStringSubmatch(v); m != nil {
				v = m[1]
			}
			job.cond = v
		}
	}
	flush()
	return jobs
}

// ownerClosesAtEnd: `rest` is what follows an opening `(`, and that parenthesis closes at the very
// end, so no `||` outside it can start the job without what stands before it.
func ownerClosesAtEnd(rest string) bool {
	depth, quoted := 1, false
	for i, r := range rest {
		switch {
		case r == '\'':
			quoted = !quoted
		case quoted:
		case r == '(':
			depth++
		case r == ')':
			depth--
			if depth == 0 {
				return i == len(rest)-1
			}
		}
	}
	return false
}

// ownerForm is "strict", "loose" or "" (no guard on `variable`), by the forms in this file's header.
func ownerForm(cond, variable string) string {
	// A `${{ }}` inside a longer condition makes it a string, always true (actionlint's if-cond).
	if strings.Contains(cond, "${{") {
		return ""
	}
	guard := "vars." + variable + " == 'true'"
	if cond == guard {
		return "strict"
	}
	if rest, ok := strings.CutPrefix(cond, guard+" && ("); ok && ownerClosesAtEnd(rest) {
		return "strict"
	}
	byHand := "github.event_name == 'workflow_dispatch' || " + guard
	for _, loose := range []string{byHand, "github.event_name == 'pull_request' || " + byHand} {
		if cond == loose {
			return "loose"
		}
		if rest, ok := strings.CutPrefix(cond, "("+loose+") && ("); ok && ownerClosesAtEnd(rest) {
			return "loose"
		}
	}
	return ""
}

// ownerPermissions is the `permissions:` key at `indent` and the lines under it.
func ownerPermissions(text, indent string) (string, bool) {
	lines := strings.Split(text, "\n")
	for i, l := range lines {
		if !strings.HasPrefix(l, indent+"permissions:") {
			continue
		}
		out := []string{l}
		for _, next := range lines[i+1:] {
			if strings.TrimSpace(next) != "" && !strings.HasPrefix(next, indent+" ") {
				break
			}
			out = append(out, next)
		}
		return strings.Join(out, "\n"), true
	}
	return "", false
}

// ownerWrites: the job can write. Its own `permissions:`, or the workflow's when it has none, grant a
// write, or it names a secret.
func ownerWrites(workflow string, job ownerJob) bool {
	if ownerSecret.MatchString(job.body) {
		return true
	}
	if perms, ok := ownerPermissions(job.body, "    "); ok {
		return ownerWrite.MatchString(perms)
	}
	head, _, _ := strings.Cut(workflow, "\njobs:\n")
	if perms, ok := ownerPermissions(head, ""); ok {
		return ownerWrite.MatchString(perms)
	}
	// No `permissions:` anywhere is the repository's default token, which may write.
	return true
}

// ownerFaults names what is wrong with a guarded workflow's jobs; nil when every job is guarded.
func ownerFaults(name, text string) []string {
	jobs := ownerJobs(text)
	if len(jobs) == 0 {
		return []string{name + ": no jobs read"}
	}
	var out []string
	for _, job := range jobs {
		variable := ownerOf[name]
		if m := ownerUses.FindStringSubmatch(job.body); m != nil {
			called, ok := ownerOf[m[1]]
			if !ok {
				out = append(out, fmt.Sprintf("%s: job %s calls %s, which no variable guards", name, job.name, m[1]))
				continue
			}
			variable = called
		}
		form := ownerForm(job.cond, variable)
		switch {
		case form == "":
			out = append(out, fmt.Sprintf("%s: job %s can start without vars.%s == 'true'", name, job.name, variable))
		case job.firstKey != "if":
			out = append(out, fmt.Sprintf("%s: job %s opens with `%s:`, not its `if:`", name, job.name, job.firstKey))
		case form == "loose" && ownerWrites(text, job):
			out = append(out, fmt.Sprintf("%s: job %s can write, so by hand is no way past vars.%s", name, job.name, variable))
		}
	}
	return out
}

func ownerWorkflows(t *testing.T) []string {
	t.Helper()
	names, err := filepath.Glob(filepath.Join(workflowsDir, "*.yml"))
	if err != nil || len(names) == 0 {
		t.Fatalf("no workflows in %s: %v", workflowsDir, err)
	}
	for i, n := range names {
		names[i] = filepath.Base(n)
	}
	sort.Strings(names)
	return names
}

func TestOwners_EveryWorkflowIsGuardedOrExempt(t *testing.T) {
	seen := map[string]bool{}
	for _, name := range ownerWorkflows(t) {
		seen[name] = true
		_, guarded := ownerOf[name]
		_, exempt := ownerExempt[name]
		switch {
		case guarded && exempt:
			t.Errorf("%s is both guarded and exempt", name)
		case !guarded && !exempt:
			t.Errorf("%s: put it in ownerOf under the variable of what it writes to (or in ownerExempt, with why a copy may run it)", name)
		}
	}
	for name := range ownerOf {
		if !seen[name] {
			t.Errorf("%s is in ownerOf but no longer exists", name)
		}
	}
	for name := range ownerExempt {
		if !seen[name] {
			t.Errorf("%s is in ownerExempt but no longer exists", name)
		}
	}
}

func TestOwners_EveryJobOfAGuardedWorkflowOpensWithItsGuard(t *testing.T) {
	for _, name := range ownerWorkflows(t) {
		if _, ok := ownerOf[name]; !ok {
			continue
		}
		for _, fault := range ownerFaults(name, workflowsRead(t, name)) {
			t.Error(fault)
		}
	}
}

// The check is the only scheduled workflow with no guard, and its job cannot write but to the issues.
func TestOwners_NoExemptWorkflowRunsOnAScheduleButTheCheck(t *testing.T) {
	for name := range ownerExempt {
		path := filepath.Join(workflowsDir, name)
		if !isFile(path) {
			continue
		}
		if name != ownerCheck && ownerSchedule.MatchString(readText(t, path)) {
			t.Errorf("%s runs on a schedule, so it must carry a guard, not be exempt", name)
		}
	}
	text := workflowsRead(t, ownerCheck)
	assertRegex(t, text, ownerSchedule.String())
	assertNotIn(t, "vars.", strings.Join(workflowsFindall(regexp.MustCompile(`(?m)^    if:.*$`), text), "\n"))
	assertNotRegex(t, text, `secrets\.|secrets\[`)
	assertNotRegex(t, text, `(?m)^\s+(contents|actions|pull-requests): write`)
	assertIn(t, "python3 .github/ci/owner_check.py", text)
}

// A copy tests its pull requests with neither variable set, so no workflow without a guard names one:
// ci.yml's five required checks can never skip on an owner.
func TestOwners_NoExemptWorkflowReadsAnOwnerButTheCheck(t *testing.T) {
	for name := range ownerExempt {
		if name == ownerCheck {
			continue
		}
		text := workflowsRead(t, name)
		assertNotIn(t, pipelineOwner, text, name)
		assertNotIn(t, releaseLineOwner, text, name)
	}
}

// The acceptance item: the check fails when the guard is taken off any one job, moved from the top of
// one, or put on the other variable.
func TestOwners_TakingTheGuardOffAnyJobFails(t *testing.T) {
	cut := 0
	for _, name := range ownerWorkflows(t) {
		if _, ok := ownerOf[name]; !ok {
			continue
		}
		text := workflowsRead(t, name)
		for _, job := range ownerJobs(text) {
			lines := strings.Split(job.body, "\n")
			at := -1
			for i, l := range lines {
				if strings.HasPrefix(l, "    if:") {
					at = i
					break
				}
			}
			if at < 0 {
				t.Errorf("%s: job %s has no `if:` to take off", name, job.name)
				continue
			}
			end := at + 1
			if v := strings.TrimSpace(strings.TrimPrefix(lines[at], "    if:")); v == ">-" || v == ">" {
				for end < len(lines) && strings.HasPrefix(lines[end], "      ") {
					end++
				}
			}
			guard := strings.Join(lines[at:end], "\n")
			without := strings.Join(append(append([]string{}, lines[:at]...), lines[end:]...), "\n")
			moved := without + "\n" + guard
			other := strings.NewReplacer(pipelineOwner, releaseLineOwner, releaseLineOwner, pipelineOwner).Replace(guard)
			swapped := strings.Replace(job.body, guard, other, 1)
			for what, body := range map[string]string{"taken off": without, "moved to the end": moved, "on the other variable": swapped} {
				changed := strings.Replace(text, job.body, body, 1)
				if changed == text {
					t.Fatalf("%s: job %s: the guard was not %s", name, job.name, what)
				}
				if len(ownerFaults(name, changed)) == 0 {
					t.Errorf("%s: job %s: with its guard %s, the check still passes", name, job.name, what)
				}
			}
			cut++
		}
	}
	if cut == 0 {
		t.Fatal("no guarded job read")
	}
}

func TestOwners_TheCheckReadsWhatItShould(t *testing.T) {
	g := "vars.PIPELINE_OWNER == 'true'"
	hand := "github.event_name == 'workflow_dispatch' || " + g
	cases := []struct{ cond, form string }{
		{g, "strict"},
		{"vars.PIPELINE_OWNER != 'false'", ""},
		{"vars.PIPELINE_OWNER != 'false' && (a)", ""},
		{"github.event_name == 'workflow_dispatch' || vars.PIPELINE_OWNER != 'false'", ""},
		{"vars.PIPELINE_OWNER", ""},
		{g + " && (github.event_name == 'schedule')", "strict"},
		{g + " && (a || b) || c", ""},
		{g + " && (a) && (b)", ""},
		{g + " && (contains(x, ')') || b)", "strict"},
		{"github.event_name == 'schedule' || " + g, ""},
		{"", ""},
		{g + " && (${{ a }})", ""},
		{"vars.RELEASE_LINE_OWNER == 'true'", ""},
		{hand, "loose"},
		{"(" + hand + ") && (vars.GATHER_ON_PATCH == 'true')", "loose"},
		{"github.event_name == 'pull_request' || " + hand, "loose"},
		{"(github.event_name == 'pull_request' || " + hand + ") && (a)", "loose"},
		{hand + " && (a)", ""},
		{"(" + hand + ") && (a) || b", ""},
		{"github.event_name == 'push' || " + g, ""},
	}
	for _, c := range cases {
		if got := ownerForm(c.cond, pipelineOwner); got != c.form {
			t.Errorf("ownerForm(%q) = %q, want %q", c.cond, got, c.form)
		}
	}
	const name = "deploy-staging.yml"
	yml := "permissions:\n  contents: read\n\njobs:\n" +
		"  a:\n    runs-on: x\n" +
		"  b:\n    # why\n    if: " + g + "\n    runs-on: x\n" +
		"  c:\n    name: c\n    if: " + g + "\n    runs-on: x\n" +
		"  d:\n    if: >-\n      " + g + " && (x\n      || y)\n    runs-on: x\n" +
		"  e:\n    if: " + hand + "\n    runs-on: x\n" +
		"  f:\n    if: " + hand + "\n    runs-on: x\n    permissions:\n      issues: write\n" +
		"  g:\n    if: " + hand + "\n    runs-on: x\n    env:\n      T: ${{ secrets.T }}\n" +
		"  h:\n    if: " + g + "\n    uses: ./.github/workflows/patches-ship.yml\n" +
		"  i:\n    if: vars.RELEASE_LINE_OWNER == 'true'\n    uses: ./.github/workflows/patches-ship.yml\n"
	var got []string
	for _, fault := range ownerFaults(name, yml) {
		got = append(got, strings.Fields(strings.TrimPrefix(fault, name+": job "))[0])
	}
	if strings.Join(got, ",") != "a,c,f,g,h" {
		t.Errorf("faulted jobs = %v, want a c f g h", got)
	}
	// With no `permissions:` at all, the token may write, so by hand is no way past.
	if len(ownerFaults(name, "jobs:\n  e:\n    if: "+hand+"\n    runs-on: x\n")) != 1 {
		t.Error("a loose job under the default token passes")
	}
}

// infra/github.json holds both variables, `true` here; infra/README.md says what each is, that at most
// one repository may have each `true`, and that a guard runs only where its variable reads `true`, so a
// copy that has neither runs nothing (#8241).
func TestOwners_InfraHoldsBothVariables(t *testing.T) {
	variables := readInfraGitHub(t).Variables
	readme := readText(t, filepath.Join(config.RepoRoot, "infra", "README.md"))
	assertIn(t, "\n## The two owners\n", readme)
	section := readme[strIndex(t, readme, "\n## The two owners\n"):]
	section = section[:strIndex(t, section[1:], "\n## ")+1]
	assertIn(t, "at most one repository may have each `true`", section)
	assertIn(t, "A guard runs its job only where its\nvariable reads `true`", section)
	for _, variable := range []string{pipelineOwner, releaseLineOwner} {
		if variables[variable].Value != "true" {
			t.Errorf(`infra/github.json's variables set %s to %q, not "true"`, variable, variables[variable].Value)
		}
		assertIn(t, "`"+variable+"`", section)
	}
	// The README's table names every guarded workflow under its variable, and no other.
	for name, variable := range ownerOf {
		row := regexp.MustCompile("(?m)^\\| `" + regexp.QuoteMeta(name) + "` \\| `" + variable + "` \\|")
		if !row.MatchString(section) {
			t.Errorf("infra/README.md, The two owners: no row for `%s` under `%s`", name, variable)
		}
	}
	assertEqual(t, strings.Count(section, ".yml` | `"), len(ownerOf))
}
