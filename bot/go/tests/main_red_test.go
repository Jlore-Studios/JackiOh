package tests

// No model run for a CI failure that `main` has too (#6048): a bot pull request red on a job that is
// red on `main` at the same step queues no CI fix and is held (`bot:waiting`, `main_red`); one red on
// a job green on `main` gets its fix as before. The sweep lifts the hold once the job is green on
// `main`, running the pull request's failed jobs again once before any fix; the status issue lists
// what is held; and the fix for `main` itself is never held.

import (
	"strconv"
	"strings"
	"testing"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/events"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/fakes"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/status"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/sweep"
)

// mainRedJob is a finished job `name` that ended `conclusion`, failing at `step` when it failed.
func mainRedJob(name, conclusion, step string) *pyjson.Object {
	steps := []any{pyjson.New("name", "checkout", "conclusion", "success")}
	if conclusion == "failure" {
		steps = append(steps, pyjson.New("name", step, "conclusion", "failure"))
	} else {
		steps = append(steps, pyjson.New("name", step, "conclusion", conclusion))
	}
	return pyjson.New("name", name, "status", "completed", "conclusion", conclusion, "steps", steps)
}

// mainRedRun puts a finished CI run `id` on `branch` started by `event` at `at` on `gh`, with `jobs`.
func mainRedRun(gh *fakes.FakeGitHub, id int, branch, event, at, conclusion string, jobs ...*pyjson.Object) {
	gh.Runs.Set(strconv.Itoa(id), pyjson.New("id", id, "name", "CI", "event", event, "status", "completed",
		"conclusion", conclusion, "head_branch", branch, "head_sha", "m"+strconv.Itoa(id), "created_at", at,
		"html_url", "https://github.com/x/actions/runs/"+strconv.Itoa(id)))
	gh.Jobs[strconv.Itoa(id)] = jobs
}

// mainRedWorld is bot pull request #9 whose CI run 99 failed `rust` at `cargo test`.
func mainRedWorld() *eventsReviewWorld {
	w := newEventsReviewWorld()
	w.gh.Jobs["99"] = []*pyjson.Object{mainRedJob("rust", "failure", "cargo test"), mainRedJob("web", "success", "vitest")}
	return w
}

func TestMainRed_APullRequestRedOnAJobRedOnMainQueuesNoFixAndIsHeld(t *testing.T) {
	w := mainRedWorld()
	mainRedRun(w.gh, 500, "main", "push", "2026-09-30T08:00:00Z", "failure",
		mainRedJob("rust", "failure", "cargo test"), mainRedJob("web", "success", "vitest"))
	assertEqual(t, w.ci(1, "s1"), []string{"#9: held, not fixed: `main` is red on rust too"})
	labels := w.gh.LabelNames(9)
	assertNotIn(t, config.LabelRevise, labels)
	assertIn(t, config.LabelWaiting, labels)
	record := dig(t, w.ctx.Store.Load(), "items", "9")
	assertEqual(t, []any{dig(t, record, "main_red", "jobs"), dig(t, record, "main_red", "main_run"),
		dig(t, record, "main_red", "pr_run"), record.(*pyjson.Object).Has("ci_fixes")},
		[]any{[]any{"rust"}, 500, 99, false})
	comment := lastOf(t, w.gh.BotComments(9))
	assertIn(t, "https://github.com/x/actions/runs/500", comment)
	assertIn(t, "`rust` (at `cargo test`)", comment)
	comments := len(w.gh.BotComments(9))
	// The sweep's replay of the same red run reads nothing and says nothing again.
	assertEqual(t, w.ci(1, "s1"), []string{"#9: held while `main` is red on rust"})
	assertEqual(t, len(w.gh.BotComments(9)), comments)
	assertIn(t, "- **`main` is red: 1 pull request waits** (`bot:waiting`", status.Report(w.ctx))
	assertNotIn(t, "Waiting for their owners", status.Report(w.ctx))
}

func TestMainRed_APullRequestRedOnAJobGreenOnMainQueuesItsFixAsToday(t *testing.T) {
	w := mainRedWorld()
	mainRedRun(w.gh, 500, "main", "push", "2026-09-30T08:00:00Z", "failure",
		mainRedJob("rust", "success", "cargo test"), mainRedJob("web", "failure", "vitest"))
	assertEqual(t, w.ci(1, "s1"), []string{"#9: queued a CI fix"})
	assertIn(t, config.LabelRevise, w.gh.LabelNames(9))
	assertNotIn(t, config.LabelWaiting, w.gh.LabelNames(9))
	assertEqual(t, dig(t, w.ctx.Store.Load(), "items", "9", "ci_fixes"), 1)
}

// Red on `main` at another step is another failure: the pull request's own, so it is fixed.
func TestMainRed_ARedJobFailingAtAnotherStepOnMainIsFixed(t *testing.T) {
	w := mainRedWorld()
	mainRedRun(w.gh, 500, "main", "push", "2026-09-30T08:00:00Z", "failure", mainRedJob("rust", "failure", "cargo clippy"))
	assertEqual(t, w.ci(1, "s1"), []string{"#9: queued a CI fix"})
}

// The merge queue's build is `main` with pull requests on top: the newer of it and `main`'s own run
// speaks for the job.
func TestMainRed_TheMergeQueuesNewerBuildSpeaksForMain(t *testing.T) {
	w := mainRedWorld()
	mainRedRun(w.gh, 500, "main", "push", "2026-09-30T07:00:00Z", "success", mainRedJob("rust", "success", "cargo test"))
	mainRedRun(w.gh, 501, "gh-readonly-queue/main/pr-7-abc", "merge_group", "2026-09-30T08:00:00Z", "failure",
		mainRedJob("rust", "failure", "cargo test"))
	assertEqual(t, w.ci(1, "s1"), []string{"#9: held, not fixed: `main` is red on rust too"})
	assertEqual(t, dig(t, w.ctx.Store.Load(), "items", "9", "main_red", "main_run"), 501)
}

// While `main` is red, the fix for `main` itself (a pull request closing a workflow's `CI: …` alert)
// still gets its CI fix.
func TestMainRed_TheFixForMainIsNeverHeld(t *testing.T) {
	w := mainRedWorld()
	w.gh.Threads.Get(5).Set("title", "CI: daily super run failed") // the issue it closes
	mainRedRun(w.gh, 500, "main", "push", "2026-09-30T08:00:00Z", "failure", mainRedJob("rust", "failure", "cargo test"))
	assertEqual(t, w.ci(1, "s1"), []string{"#9: queued a CI fix"})
}

// The hold lifts when the job goes green on `main`: the sweep runs the pull request's failed jobs
// again once, and a fix is queued only when that attempt is red too.
func TestMainRed_TheHoldLiftsWhenMainGoesGreenWithOneRerunFirst(t *testing.T) {
	w := mainRedWorld()
	mainRedRun(w.gh, 500, "main", "push", "2026-09-30T08:00:00Z", "failure", mainRedJob("rust", "failure", "cargo test"))
	w.ci(1, "s1")
	assertEqual(t, events.LiftMainHolds(w.ctx), []string(nil)) // still red on `main`
	assertIn(t, config.LabelWaiting, w.gh.LabelNames(9))
	mainRedRun(w.gh, 502, "main", "push", "2026-09-30T09:00:00Z", "success", mainRedJob("rust", "success", "cargo test"))
	assertEqual(t, events.LiftMainHolds(w.ctx), []string{"#9: `main` is green again, so it re-ran its failed jobs"})
	assertEqual(t, w.gh.Reruns, []any{99})
	assertNotIn(t, config.LabelWaiting, w.gh.LabelNames(9))
	assertNotIn(t, config.LabelRevise, w.gh.LabelNames(9))
	assertIn(t, "No longer held", lastOf(t, w.gh.BotComments(9)))
	assertEqual(t, w.ctx.Store.Load().Obj("items").Obj("9").Has("main_red"), false)
	assertNotIn(t, "`main` is red", status.Report(w.ctx))
	// The red attempt read again (a replay before the new one started) is no reason for a fix.
	assertEqual(t, w.ci(1, "s1"), []string{"#9: its failed jobs run again now that `main` is green"})
	assertNotIn(t, config.LabelRevise, w.gh.LabelNames(9))
	// The re-run red too: its fix is queued as any.
	assertEqual(t, w.ci(2, "s1"), []string{"#9: queued a CI fix"})
	assertEqual(t, w.gh.Reruns, []any{99})
}

// A hold whose pull request moved to a new head is dropped: that head's CI speaks for itself. The
// sweep runs the lift.
func TestMainRed_ANewHeadDropsTheHold(t *testing.T) {
	w := newSweepBase(t)
	pull := w.gh.AddPull(9, "bot/issue-5", fakes.Pull{Labels: []string{config.LabelPR}, SHA: "s1"})
	w.gh.Jobs["99"] = []*pyjson.Object{mainRedJob("rust", "failure", "cargo test")}
	mainRedRun(w.gh, 500, "main", "push", "2026-09-30T08:00:00Z", "failure", mainRedJob("rust", "failure", "cargo test"))
	run := pyjson.New("name", "CI", "conclusion", "failure", "head_branch", "bot/issue-5", "head_sha", "s1",
		"id", 99, "run_attempt", 1, "html_url", "u", "pull_requests", []any{pyjson.New("number", 9)})
	events.Handle(w.ctx, "workflow_run", pyjson.New("action", "completed", "sender", fakes.Bot, "workflow_run", run))
	assertIn(t, config.LabelWaiting, w.gh.LabelNames(9))
	pull.Obj("head").Set("sha", "s2")
	notes := strings.Join(sweep.Sweep(w.ctx), "\n")
	assertIn(t, "#9: closed or at a new head, so no longer held for a red `main`", notes)
	assertNotIn(t, config.LabelWaiting, w.gh.LabelNames(9))
	assertEqual(t, w.gh.Reruns, []any{})
}
