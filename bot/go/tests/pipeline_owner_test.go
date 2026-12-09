// The pipeline owner (#6036, infra/README.md "The pipeline owner"): every workflow that deploys,
// promotes, ships, pushes to `main`, `_staging` or `_production`, files an alert, drives the bots or
// runs on a schedule starts only where the repository variable PIPELINE_OWNER is `true`, so a fork,
// a mirror or a moved copy of this repository fires none of it, and exactly one repository deploys.
//
// A workflow is guarded unless pipelineOwnerExempt names it, so a new workflow is guarded by default.
// In a guarded workflow each job that could start without the others carries the guard: one with no
// `needs:`, and one whose `if:` holds `always()` or `cancelled()`, which still runs when the jobs it
// needs were skipped. Every other job needs one of those and is skipped with it.
package tests

import (
	"os"
	"path/filepath"
	"regexp"
	"sort"
	"strings"
	"testing"
)

// pipelineOwnerGuard is the condition, as it opens a job's `if:`.
const pipelineOwnerGuard = "vars.PIPELINE_OWNER == 'true'"

// pipelineOwnerExempt are the workflows a copy of this repository may run: they test, check a
// title or render voice lines onto a branch with the run's own token, and touch nothing outside it.
var pipelineOwnerExempt = map[string]string{
	"ci.yml":       "CI: a copy should be able to test its pull requests",
	"pr-title.yml": "reads a pull request's title with a read-only token",
	"voice.yml":    "opt-in, commits rendered lines to the branch it runs on, never main or _production",
}

var (
	pipelineOwnerJobHead  = regexp.MustCompile(`^  ([a-z][\w-]*):\s*$`)
	pipelineOwnerStatusFn = regexp.MustCompile(`always\(\)|cancelled\(\)`)
	pipelineOwnerWrapped  = regexp.MustCompile(`^\$\{\{\s*(.*?)\s*\}\}$`)
	pipelineOwnerSchedule = regexp.MustCompile(`(?m)^  schedule:`)
)

type pipelineOwnerJob struct {
	name  string
	needs bool
	cond  string // the `if:` expression on one line, `${{ }}` taken off; "" when there is none
}

// pipelineOwnerJobs reads the top-level keys `needs:` and `if:` of each job under `jobs:`.
func pipelineOwnerJobs(text string) []pipelineOwnerJob {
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
	var jobs []pipelineOwnerJob
	for i := start; i < len(lines); i++ {
		l := lines[i]
		if m := pipelineOwnerJobHead.FindStringSubmatch(l); m != nil {
			jobs = append(jobs, pipelineOwnerJob{name: m[1]})
			continue
		}
		if len(jobs) == 0 {
			continue
		}
		job := &jobs[len(jobs)-1]
		switch {
		case strings.HasPrefix(l, "    needs:"):
			job.needs = true
		case strings.HasPrefix(l, "    if:") && job.cond == "":
			v := strings.TrimSpace(strings.TrimPrefix(l, "    if:"))
			if v == ">-" || v == ">" || v == "|" || v == "|-" {
				var parts []string
				for i+1 < len(lines) && strings.HasPrefix(lines[i+1], "      ") {
					i++
					parts = append(parts, strings.TrimSpace(lines[i]))
				}
				v = strings.Join(parts, " ")
			}
			if m := pipelineOwnerWrapped.FindStringSubmatch(v); m != nil {
				v = m[1]
			}
			job.cond = v
		}
	}
	return jobs
}

// pipelineOwnerGuarded: the expression is the guard, or the guard `&& (` the rest `)`, the
// parenthesis closing at the very end, so no `||` outside it can start the job without the guard.
func pipelineOwnerGuarded(cond string) bool {
	if cond == pipelineOwnerGuard {
		return true
	}
	// A `${{ }}` inside a longer condition makes it a string, always true (actionlint's if-cond).
	if strings.Contains(cond, "${{") {
		return false
	}
	rest, ok := strings.CutPrefix(cond, pipelineOwnerGuard+" && (")
	if !ok {
		return false
	}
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

// pipelineOwnerUnguarded names the jobs of a workflow that could start without the guard.
func pipelineOwnerUnguarded(text string) []string {
	var out []string
	for _, job := range pipelineOwnerJobs(text) {
		if job.needs && !pipelineOwnerStatusFn.MatchString(job.cond) {
			continue
		}
		if !pipelineOwnerGuarded(job.cond) {
			out = append(out, job.name)
		}
	}
	return out
}

func pipelineOwnerWorkflows(t *testing.T) []string {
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

func TestPipelineOwner_EveryWorkflowButTheExemptStartsOnlyWhereTheVariableSaysSo(t *testing.T) {
	guarded := 0
	for _, name := range pipelineOwnerWorkflows(t) {
		if _, ok := pipelineOwnerExempt[name]; ok {
			continue
		}
		text := workflowsRead(t, name)
		if len(pipelineOwnerJobs(text)) == 0 {
			t.Errorf("%s: no jobs read", name)
			continue
		}
		for _, job := range pipelineOwnerUnguarded(text) {
			t.Errorf("%s: job %s can start without `if: %s` (or `%s && (…)`)", name, job, pipelineOwnerGuard, pipelineOwnerGuard)
		}
		guarded++
	}
	if guarded == 0 {
		t.Fatal("no guarded workflow read")
	}
}

func TestPipelineOwner_NoExemptWorkflowRunsOnASchedule(t *testing.T) {
	for name := range pipelineOwnerExempt {
		path := filepath.Join(workflowsDir, name)
		if !isFile(path) {
			t.Errorf("%s is exempt but no longer exists: take it off pipelineOwnerExempt", name)
			continue
		}
		if pipelineOwnerSchedule.MatchString(readText(t, path)) {
			t.Errorf("%s runs on a schedule, so it must carry the guard, not be exempt", name)
		}
	}
}

// The acceptance item: the check fails when the guard comes off any one job of any scheduled workflow.
func TestPipelineOwner_TakingTheGuardOffAnyScheduledJobFails(t *testing.T) {
	scheduled := 0
	for _, name := range pipelineOwnerWorkflows(t) {
		if _, ok := pipelineOwnerExempt[name]; ok {
			continue
		}
		text := workflowsRead(t, name)
		if !pipelineOwnerSchedule.MatchString(text) {
			continue
		}
		scheduled++
		plain := "    if: " + pipelineOwnerGuard + "\n"
		wrapped := regexp.MustCompile(`(?m)^(    if: (?:>-\n\s*)?(?:\$\{\{ )?)` + regexp.QuoteMeta(pipelineOwnerGuard+" && ("))
		cuts := strings.Count(text, plain) + len(wrapped.FindAllStringIndex(text, -1))
		if cuts == 0 {
			t.Errorf("%s: no guard found to take off", name)
		}
		for n := 0; n < cuts; n++ {
			stripped := pipelineOwnerStripNth(text, plain, wrapped, n)
			if stripped == text {
				t.Fatalf("%s: guard %d not taken off", name, n)
			}
			if len(pipelineOwnerUnguarded(stripped)) == 0 && !pipelineOwnerSpare(text, stripped) {
				t.Errorf("%s: with guard %d taken off, the check still passes", name, n)
			}
		}
	}
	if scheduled == 0 {
		t.Fatal("no scheduled workflow read")
	}
}

// pipelineOwnerSpare is whether the one guard `stripped` lacks sat on a job the rule does not ask
// to carry it: one that needs another job and cannot run when that one was skipped. super.yml's
// first jobs keep theirs although each needs `limits` (#6079), which carries the guard for them.
func pipelineOwnerSpare(text, stripped string) bool {
	before, after := pipelineOwnerJobs(text), pipelineOwnerJobs(stripped)
	if len(before) != len(after) {
		return false
	}
	for i, job := range before {
		if job.cond != after[i].cond {
			return job.needs && !pipelineOwnerStatusFn.MatchString(job.cond)
		}
	}
	return false
}

// pipelineOwnerStripNth takes off the n-th guard: a plain `if:` line goes, and a wrapped one keeps
// its condition, unbalanced by one `(`, which pipelineOwnerGuarded refuses as surely as no guard.
func pipelineOwnerStripNth(text, plain string, wrapped *regexp.Regexp, n int) string {
	type hit struct{ at, end int }
	var hits []hit
	for i := 0; ; {
		j := strings.Index(text[i:], plain)
		if j < 0 {
			break
		}
		hits = append(hits, hit{i + j, i + j + len(plain)})
		i += j + len(plain)
	}
	for _, m := range wrapped.FindAllStringSubmatchIndex(text, -1) {
		hits = append(hits, hit{m[3], m[1]})
	}
	sort.Slice(hits, func(a, b int) bool { return hits[a].at < hits[b].at })
	h := hits[n]
	return text[:h.at] + text[h.end:]
}

func TestPipelineOwner_TheCheckReadsWhatItShould(t *testing.T) {
	cases := []struct {
		cond string
		ok   bool
	}{
		{pipelineOwnerGuard, true},
		{pipelineOwnerGuard + " && (github.event_name == 'schedule')", true},
		{pipelineOwnerGuard + " && (a || b) || c", false},
		{pipelineOwnerGuard + " && (a) && (b)", false},
		{pipelineOwnerGuard + " && (contains(x, ')') || b)", true},
		{"github.event_name == 'schedule' || " + pipelineOwnerGuard, false},
		{"", false},
		{pipelineOwnerGuard + " && (${{ a }})", false},
	}
	for _, c := range cases {
		if got := pipelineOwnerGuarded(c.cond); got != c.ok {
			t.Errorf("pipelineOwnerGuarded(%q) = %v, want %v", c.cond, got, c.ok)
		}
	}
	yml := "on:\n  schedule:\njobs:\n  a:\n    runs-on: x\n  b:\n    needs: a\n    runs-on: x\n" +
		"  c:\n    needs: a\n    if: ${{ always() }}\n    runs-on: x\n  d:\n    if: >-\n      " +
		pipelineOwnerGuard + " && (x\n      || y)\n    runs-on: x\n"
	got := strings.Join(pipelineOwnerUnguarded(yml), ",")
	if got != "a,c" {
		t.Errorf("unguarded = %q, want a,c", got)
	}
}

// infra/github.tf holds the variable, `true` here; infra/README.md says what it is.
func TestPipelineOwner_InfraHoldsTheVariable(t *testing.T) {
	tf, err := os.ReadFile(filepath.Join(filepath.Dir(filepath.Dir(workflowsDir)), "infra", "github.tf"))
	if err != nil {
		t.Fatal(err)
	}
	block := regexp.MustCompile(`(?s)resource "github_actions_variable" "pipeline_owner" \{.*?variable_name = "PIPELINE_OWNER".*?value\s*= "true"`)
	if !block.Match(tf) {
		t.Error(`infra/github.tf has no github_actions_variable "pipeline_owner" setting PIPELINE_OWNER to "true"`)
	}
	readme := readText(t, filepath.Join(filepath.Dir(filepath.Dir(workflowsDir)), "infra", "README.md"))
	if !strings.Contains(readme, "## The pipeline owner") || !strings.Contains(readme, "PIPELINE_OWNER") {
		t.Error("infra/README.md has no section \"The pipeline owner\" naming PIPELINE_OWNER")
	}
}
