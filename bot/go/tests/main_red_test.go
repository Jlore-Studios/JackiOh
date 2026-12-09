package tests

// No model run for a CI failure that `main` has too (#6048): a bot pull request red on a job that is
// red on `main` at the same step queues no CI fix and is held (`bot:main-red`, a label of its own,
// and `main_red`); one red on a job green on `main` gets its fix as before. The sweep lifts the hold
// once the job is green on `main`, running the pull request again with no commit once before any fix
// (its failed jobs, or its place in the merge queue), a run that is not one of `ci_reruns`; the
// status issue lists what is held; and the fix for `main` itself is never held.

import (
	"strconv"
	"strings"
	"testing"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/events"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/fakes"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/queue"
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
	// A label of its own: `bot:waiting` is an item held for the subscription that owns it.
	assertIn(t, config.LabelMainRed, labels)
	assertNotIn(t, config.LabelWaiting, labels)
	assertEqual(t, config.LabelMainRed, "bot:main-red")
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
	assertIn(t, "- **`main` is red: 1 pull request waits** (`bot:main-red`", status.Report(w.ctx))
	assertNotIn(t, "Waiting for their owners", status.Report(w.ctx))
}

func TestMainRed_APullRequestRedOnAJobGreenOnMainQueuesItsFixAsToday(t *testing.T) {
	w := mainRedWorld()
	mainRedRun(w.gh, 500, "main", "push", "2026-09-30T08:00:00Z", "failure",
		mainRedJob("rust", "success", "cargo test"), mainRedJob("web", "failure", "vitest"))
	assertEqual(t, w.ci(1, "s1"), []string{"#9: queued a CI fix"})
	assertIn(t, config.LabelRevise, w.gh.LabelNames(9))
	assertNotIn(t, config.LabelMainRed, w.gh.LabelNames(9))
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
	assertIn(t, config.LabelMainRed, w.gh.LabelNames(9))
	mainRedRun(w.gh, 502, "main", "push", "2026-09-30T09:00:00Z", "success", mainRedJob("rust", "success", "cargo test"))
	assertEqual(t, events.LiftMainHolds(w.ctx), []string{"#9: `main` is green again, so it re-ran its failed jobs"})
	assertEqual(t, w.gh.Reruns, []any{99})
	assertNotIn(t, config.LabelMainRed, w.gh.LabelNames(9))
	assertNotIn(t, config.LabelRevise, w.gh.LabelNames(9))
	// The lift's run again is its own count (`main_red_rerun`), not one of `ci_reruns`: the CI fix
	// that may follow still has its re-run of a check that passes locally.
	lifted := w.ctx.Store.Load().Obj("items").Obj("9")
	assertEqual(t, lifted.Has("ci_reruns"), false)
	assertEqual(t, dig(t, lifted, "main_red_rerun", "sha"), "s1")
	assertIn(t, "No longer held", lastOf(t, w.gh.BotComments(9)))
	assertEqual(t, w.ctx.Store.Load().Obj("items").Obj("9").Has("main_red"), false)
	assertNotIn(t, "`main` is red", status.Report(w.ctx))
	// The red attempt read again (a replay before the new one started) is no reason for a fix.
	assertEqual(t, w.ci(1, "s1"), []string{"#9: its failed jobs run again now that `main` is green"})
	assertNotIn(t, config.LabelRevise, w.gh.LabelNames(9))
	// The re-run red too: its fix is queued as any.
	assertEqual(t, w.ci(2, "s1"), []string{"#9: queued a CI fix"})
	assertEqual(t, w.gh.Reruns, []any{99})
	record := w.ctx.Store.Load().Obj("items").Obj("9")
	assertEqual(t, queue.CIRerunsLeft(record, w.ctx.Cfg.CIReruns), w.ctx.Cfg.CIReruns)
}

// mainRedQueueBuild is a failed merge queue build `id` of pull request #9 ending, as `OnQueueCI` hears it.
func mainRedQueueBuild(w *eventsQueueWorld, id int) []string {
	w.gh.Jobs[strconv.Itoa(id)] = []*pyjson.Object{eventsQueueJob("rust (test engine)", "failure"),
		eventsQueueJob("rust", "failure"), eventsQueueJob("web", "cancelled")}
	run := pyjson.New("name", "CI", "conclusion", "cancelled", "head_branch", eventsQueueBranch, "head_sha", "mg",
		"id", id, "html_url", "q", "pull_requests", []any{}, "event", "merge_group", "status", "completed",
		"created_at", "2026-09-30T07:00:00Z")
	w.gh.Runs.Set(strconv.Itoa(id), run)
	return events.Handle(w.ctx, "workflow_run", pyjson.New("action", "completed", "sender", fakes.Bot, "workflow_run", run))
}

// A hold on a merge queue build lifts as one on the head's own CI does, with a run with no commit
// before any fix: a queue build cannot be run again, so the pull request goes back in the merge
// queue, once a head, and a fix is queued only when its build there is red too.
func TestMainRed_AHoldOnAMergeQueueBuildGoesBackInTheQueueBeforeAnyFix(t *testing.T) {
	w := newEventsQueueWorld()
	red := []*pyjson.Object{eventsQueueJob("rust (test engine)", "failure"), eventsQueueJob("rust", "failure")}
	green := []*pyjson.Object{eventsQueueJob("rust (test engine)", "success"), eventsQueueJob("rust", "success")}
	mainRedRun(w.gh, 500, "main", "push", "2026-09-30T08:00:00Z", "failure", red...)
	assertEqual(t, mainRedQueueBuild(w, 77), []string{"#9: held, not fixed: `main` is red on rust (test engine), rust too"})
	assertIn(t, config.LabelMainRed, w.gh.LabelNames(9))
	assertNotIn(t, config.LabelRevise, w.gh.LabelNames(9))
	assertIn(t, "I put this pull request back in the merge queue once", lastOf(t, w.gh.BotComments(9)))
	assertEqual(t, events.LiftMainHolds(w.ctx), []string(nil)) // still red on `main`
	assertEqual(t, w.gh.AutoMerge, map[string]string{})

	mainRedRun(w.gh, 502, "main", "push", "2026-09-30T09:00:00Z", "success", green...)
	assertEqual(t, events.LiftMainHolds(w.ctx), []string{"#9: `main` is green again, so it went back in the merge queue"})
	assertEqual(t, []any{len(w.gh.AutoMerge), w.gh.AutoMergeHeads["PR_9"], w.gh.Reruns}, []any{1, "s1", []any{}})
	labels := w.gh.LabelNames(9)
	assertNotIn(t, config.LabelMainRed, labels)
	assertNotIn(t, config.LabelRevise, labels) // no fix, no model run
	assertIn(t, config.LabelMerging, labels)
	record := w.ctx.Store.Load().Obj("items").Obj("9")
	assertEqual(t, []any{record.Has("main_red"), record.Has("ci_fixes"), record.Has("ci_reruns"),
		dig(t, record, "main_red_rerun", "requeued")}, []any{false, false, false, true})
	assertIn(t, "back in the merge queue, which builds it on `main` as it is now", lastOf(t, w.gh.BotComments(9)))
	// The build that was red, read again, is no reason for a fix.
	assertEqual(t, mainRedQueueBuild(w, 77), []string{"#9: back in the merge queue now that `main` is green"})
	assertNotIn(t, config.LabelRevise, w.gh.LabelNames(9))

	// Its new build is red while `main` is red again: held again, and this time the lift queues
	// the fix, since the head went back in once already.
	w.gh.DisableAutoMerge("PR_9") // the queue took it out
	mainRedRun(w.gh, 503, "main", "push", "2026-09-30T10:00:00Z", "failure", red...)
	assertEqual(t, mainRedQueueBuild(w, 78), []string{"#9: held, not fixed: `main` is red on rust (test engine), rust too"})
	mainRedRun(w.gh, 504, "main", "push", "2026-09-30T11:00:00Z", "success", green...)
	assertEqual(t, events.LiftMainHolds(w.ctx), []string{"#9: queued a CI fix"})
	assertIn(t, config.LabelRevise, w.gh.LabelNames(9))
	assertEqual(t, len(w.gh.AutoMerge), 0)
}

// A new build that is red with `main` green gets its fix at once, as any build the queue took out.
func TestMainRed_ARequeuedBuildRedOnAGreenMainIsFixed(t *testing.T) {
	w := newEventsQueueWorld()
	red := []*pyjson.Object{eventsQueueJob("rust (test engine)", "failure"), eventsQueueJob("rust", "failure")}
	mainRedRun(w.gh, 500, "main", "push", "2026-09-30T08:00:00Z", "failure", red...)
	mainRedQueueBuild(w, 77)
	mainRedRun(w.gh, 502, "main", "push", "2026-09-30T09:00:00Z", "success",
		eventsQueueJob("rust (test engine)", "success"), eventsQueueJob("rust", "success"))
	events.LiftMainHolds(w.ctx)
	w.gh.DisableAutoMerge("PR_9")
	assertEqual(t, mainRedQueueBuild(w, 78), []string{"#9: queued a CI fix"})
	assertEqual(t, dig(t, w.ctx.Store.Load(), "items", "9", "ci_run_id"), 78)
}

// A held head that cannot go back in (it no longer merges cleanly) gets its fix when `main` is green.
func TestMainRed_AHeldQueueBuildThatCannotGoBackInIsFixed(t *testing.T) {
	w := newEventsQueueWorld()
	mainRedRun(w.gh, 500, "main", "push", "2026-09-30T08:00:00Z", "failure",
		eventsQueueJob("rust (test engine)", "failure"), eventsQueueJob("rust", "failure"))
	mainRedQueueBuild(w, 77)
	w.gh.Threads.Item(9).Set("mergeable_state", "dirty")
	mainRedRun(w.gh, 502, "main", "push", "2026-09-30T09:00:00Z", "success",
		eventsQueueJob("rust (test engine)", "success"), eventsQueueJob("rust", "success"))
	assertEqual(t, events.LiftMainHolds(w.ctx), []string{"#9: queued a CI fix"})
	assertEqual(t, w.gh.AutoMerge, map[string]string{})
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
	assertIn(t, config.LabelMainRed, w.gh.LabelNames(9))
	pull.Obj("head").Set("sha", "s2")
	notes := strings.Join(sweep.Sweep(w.ctx), "\n")
	assertIn(t, "#9: closed or at a new head, so no longer held for a red `main`", notes)
	assertNotIn(t, config.LabelMainRed, w.gh.LabelNames(9))
	assertEqual(t, w.gh.Reruns, []any{})
}
