// Package cigate is the runner gate (bot/README.md "The runner gate"): GitHub runs a fixed number of
// hosted jobs at once for the whole organization (the Team plan's 60, #3740) and every CI run asks
// for all of its jobs as soon as it can, so when many runs go at once none finishes soon. So only
// `Slots` CI and CD runs go at once, in the owner's order (2026-11-13). A run waits for its slot in
// the `ci-runners` environment, whose one required reviewer is the night bot's account; a job
// waiting for a reviewer holds no runner. This package is that reviewer.
//
// The order: the merge queue's builds never wait and take their slots first (the queue builds
// `max_entries_to_build`, 3, at once, infra/github.tf); staging's and production's deploys and
// promotions (`Deploys`) never wait either; then their checks (super.yml, and CI on a promotion's
// pull request into `_production`), at most `ReleaseRuns` at once; then `main`'s CI; then pull
// requests': a ready one's, then a draft's, each the oldest first, with always `PullMin` slot(s), so
// pull requests, which feed the merge queue, never stop.
//
// A run that has waited `MaxWaitRelease` or `MaxWaitPull` goes first of its rung, so a draft never
// starves; the gate orders and delays CI and never stops it. When the runs going cannot be read,
// every waiting run starts.
//
// ci.yml's `changes` job names the environment (through the repository variable
// CI_GATE_ENVIRONMENT, set in infra/github.tf) for a pull request's run and a push to `main`;
// super.yml's first jobs name it for every run but its schedule's. A person's dispatch of ci.yml
// never waits. The status loop runs a tick every `--gate-every` seconds, and every sweep runs one
// too, so a stopped loop slows the gate to the sweep's pace rather than stopping CI.
package cigate

import (
	"fmt"
	"sort"
	"strings"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

// Environment is the environment the runs wait in (infra/github.tf `ci_runners`).
var Environment = "ci-runners"

// Reviewer is the environment's one required reviewer: only a process with its token approves.
var Reviewer = "jgoetzmann-bot"

var Workflow = "ci.yml"

var Super = "super.yml"

// Deploys is staging's and production's deploys and promotions: they never wait.
var Deploys = []string{"promote-staging.yml", "deploy-staging.yml", "promote-production.yml"}

var Production = "_production"

// Gated is the events whose runs wait, by workflow.
var Gated = map[string][]string{
	Workflow: {"pull_request", "push"},
	Super:    {"pull_request", "workflow_dispatch"},
}

// Slots is how many CI and CD runs go at once (approved and not yet ended): the merge queue's three
// builds and three more.
var Slots = 6

// ReleaseRuns is how many of staging's and production's checks go at once at most.
var ReleaseRuns = 2

// PullMin is how many pull requests' runs may go at once whatever the others hold.
var PullMin = 1

// DeadAfter: a run GitHub lists as `queued` with no job that has not changed for this long is dead
// and holds no slot (#6037). On 2026-12-07 GitHub left about 18 runs so for good, a pull request's
// CI among them, which held one of the `Slots` and, being a pull request's, the `PullMin` one too.
// A run waiting in `Environment` has its job (`changes`, waiting) and still counts. The gate cancels
// a dead run when it reads the runs going, and says so.
var DeadAfter = 30 * time.Minute

// MaxWaitRelease and MaxWaitPull: a run of staging's or production's, or of `main`'s or a pull
// request's, that has waited this long goes first of its rung.
var (
	MaxWaitRelease = 15 * time.Minute
	MaxWaitPull    = 30 * time.Minute
)

const (
	rungRelease = iota // staging's and production's checks
	rungMain           // `main`'s CI
	rungPulls          // pull requests'
	rungs
)

type Going struct {
	All     int              // of CI and CD: ci.yml's, super.yml's and the `Deploys`, whatever their event
	Rung    [rungs]int       // of those that waited here, by rung
	Holding []*pyjson.Object // the runs `All` counts
	Dead    []*pyjson.Object // CI and CD runs `queued` with no job, unchanged for `DeadAfter`: not counted
}

// Tick approves the waiting runs that may start now, and notes what it did, or "" when nothing
// waits. A variable so the tests can replace it.
var Tick = tick

func tick(ctx *hctx.Context) string {
	if !strings.EqualFold(ctx.Cfg.BotLogin, Reviewer) {
		return "" // another bot's process (Squishy's): not the environment's reviewer
	}
	var listed []*pyjson.Object
	if exc, failed := herr.Catch[*herr.GitHubError](func() {
		listed = ctx.GH.ListRepoRuns("waiting", 100, false)
	}); failed {
		return "could not read the runs waiting (" + py.SliceTo(exc.Error(), 200) + ")"
	}
	var waiting []*pyjson.Object
	for _, run := range listed {
		if pyjson.Equal(run.Get("status"), "waiting") && gated(run) {
			waiting = append(waiting, run)
		}
	}
	waiting = append(waiting, Stalled(ctx)...)
	if len(waiting) == 0 {
		return ""
	}
	now := ctx.Now()
	waited := func(run *pyjson.Object) time.Duration {
		return now.Sub(clock.ParseISOValue(run.Get("created_at")))
	}
	overdue := func(run *pyjson.Object) bool {
		return waited(run) >= [rungs]time.Duration{MaxWaitRelease, MaxWaitPull, MaxWaitPull}[rung(run)]
	}
	drafts := Drafts(ctx, waiting)
	// Each rung in turn; in it, a run that waited too long first, then a ready pull request's, each
	// the oldest first.
	sort.SliceStable(waiting, func(i, j int) bool {
		x, y := waiting[i], waiting[j]
		if rx, ry := rung(x), rung(y); rx != ry {
			return rx < ry
		}
		if ox, oy := overdue(x), overdue(y); ox != oy {
			return ox
		}
		dx, dy := drafts[py.OrStr(x.Get("head_branch"), "")], drafts[py.OrStr(y.Get("head_branch"), "")]
		if dx != dy {
			return dy
		}
		return waited(x) > waited(y)
	})
	going, read := Read(ctx)
	buried := bury(ctx, going.Dead)
	var started, why []string
	for _, run := range waiting {
		g := rung(run)
		slot := going.All < Slots
		switch g {
		case rungRelease:
			slot = slot && going.Rung[g] < ReleaseRuns
		case rungPulls:
			slot = slot || going.Rung[g] < PullMin
		}
		if read && !slot {
			continue
		}
		reason := fmt.Sprintf("%d of %d slot(s) taken", going.All, Slots)
		if !read {
			reason = "the runs going could not be read"
		}
		if note := approve(ctx, run, reason); note != "" {
			why = append(why, note)
			continue
		}
		started = append(started, describe(run))
		going.All++
		going.Rung[g]++
	}
	held := len(waiting) - len(started) - len(why)
	note := fmt.Sprintf("started %d of %d waiting run(s)", len(started), len(waiting))
	if len(started) > 0 {
		note += " (" + strings.Join(started, ", ") + ")"
	}
	if held > 0 {
		note += fmt.Sprintf("; %d wait for a slot", held)
	}
	if len(why) > 0 {
		note += "; " + strings.Join(why, "; ")
	}
	if len(buried) > 0 {
		note += "; " + strings.Join(buried, "; ")
	}
	return note
}

// Read is what the runs going and queued hold of the slots; false when they could not be read. A
// run's jobs are read (a conditional read) only for a `queued` run unchanged for `DeadAfter`.
func Read(ctx *hctx.Context) (Going, bool) {
	var runs []*pyjson.Object
	if _, failed := herr.Catch[*herr.GitHubError](func() {
		runs = append(ctx.GH.ListRepoRuns("in_progress", 100, true), ctx.GH.ListRepoRuns("queued", 100, true)...)
	}); failed {
		return Going{}, false
	}
	return Count(runs, func(run *pyjson.Object) ([]*pyjson.Object, bool) {
		var jobs []*pyjson.Object
		_, failed := herr.Catch[*herr.GitHubError](func() { jobs = ctx.GH.ListJobs(run.Get("id"), true) })
		return jobs, !failed
	}, ctx.Now()), true
}

// Count is what `runs` (going and queued) hold of the slots at `now`; `jobs` reads a run's jobs,
// false when they could not be read, and such a run counts. The dashboard counts from the runs and
// jobs it already read.
func Count(runs []*pyjson.Object, jobs func(*pyjson.Object) ([]*pyjson.Object, bool), now time.Time) Going {
	var going Going
	for _, run := range runs {
		if !counted(run) {
			continue
		}
		if Dead(run, jobs, now) {
			going.Dead = append(going.Dead, run)
			continue
		}
		going.All++
		going.Holding = append(going.Holding, run)
		if gated(run) {
			going.Rung[rung(run)]++
		}
	}
	return going
}

// Dead is whether a run is `queued` with no job and unchanged for `DeadAfter` (#6037).
func Dead(run *pyjson.Object, jobs func(*pyjson.Object) ([]*pyjson.Object, bool), now time.Time) bool {
	if !pyjson.Equal(run.Get("status"), "queued") {
		return false
	}
	changed := clock.ParseISOValue(run.Get("updated_at"))
	if changed.IsZero() {
		changed = clock.ParseISOValue(run.Get("created_at"))
	}
	if changed.IsZero() || now.Sub(changed) < DeadAfter {
		return false
	}
	found, read := jobs(run)
	return read && len(found) == 0
}

// counted is whether a run takes a slot: CI's, the super run's or a deploy's, whatever its event.
func counted(run *pyjson.Object) bool {
	for _, workflow := range append([]string{Workflow, Super}, Deploys...) {
		if isWorkflow(run, workflow) {
			return true
		}
	}
	return false
}

// bury cancels the dead runs, and notes each.
func bury(ctx *hctx.Context, dead []*pyjson.Object) []string {
	var notes []string
	for _, run := range dead {
		since := py.OrStr(run.Get("updated_at"), py.OrStr(run.Get("created_at"), "?"))
		if exc, failed := herr.Catch[*herr.GitHubError](func() { ctx.GH.CancelRun(run.Get("id")) }); failed {
			notes = append(notes, fmt.Sprintf("%s is dead (queued with no job since %s), not counted, and could "+
				"not be cancelled (%s)", describe(run), since, py.SliceTo(exc.Error(), 200)))
			continue
		}
		notes = append(notes, fmt.Sprintf("cancelled %s, dead (queued with no job since %s)", describe(run), since))
	}
	return notes
}

// Drafts is the head branches of the open pull requests that are drafts, read only when two or more
// `waiting` runs are pull requests'; empty when unread, so every pull request counts as ready.
func Drafts(ctx *hctx.Context, waiting []*pyjson.Object) map[string]bool {
	found := map[string]bool{}
	pulls := 0
	for _, run := range waiting {
		if pyjson.Equal(run.Get("event"), "pull_request") {
			pulls++
		}
	}
	if pulls < 2 {
		return found
	}
	var open []*pyjson.Object
	if _, failed := herr.Catch[*herr.GitHubError](func() { open = ctx.GH.ListPulls("open", "", 100) }); failed {
		return found
	}
	for _, pull := range open {
		if pull.Truthy("draft") {
			if ref := py.OrStr(pull.Obj("head").Get("ref"), ""); ref != "" {
				found[ref] = true
			}
		}
	}
	return found
}

// Stalled is the gated runs GitHub lists as `pending` whose job waits in `Environment` all the same.
// `pending` is a run held behind another of its concurrency group, which waits on nothing, but
// GitHub leaves some runs so whose `changes` job waits here: on 2026-12-08 `main`'s CI waited so for
// eight hours, holding its group, so no later push to `main` ran its CI and staging could not be
// promoted, and five pull requests' runs for up to ten. Each is read for what it waits on, a
// conditional read that costs no rate limit while it is unchanged; one that cannot be read, or a
// list that cannot be, is left for the next tick.
func Stalled(ctx *hctx.Context) []*pyjson.Object {
	var pending, stalled []*pyjson.Object
	if _, failed := herr.Catch[*herr.GitHubError](func() {
		pending = ctx.GH.ListRepoRuns("pending", 100, false)
	}); failed {
		return nil
	}
	for _, run := range pending {
		if !pyjson.Equal(run.Get("status"), "pending") || !gated(run) {
			continue
		}
		var ids []any
		if _, failed := herr.Catch[*herr.GitHubError](func() { ids = approvable(ctx, run) }); !failed && len(ids) > 0 {
			stalled = append(stalled, run)
		}
	}
	return stalled
}

// approvable is the ids of the environments named `Environment` a run waits in that this account
// may approve.
func approvable(ctx *hctx.Context, run *pyjson.Object) []any {
	var ids []any
	for _, pending := range ctx.GH.PendingDeployments(run.Get("id")) {
		env := pending.Obj("environment")
		if pyjson.Equal(env.Get("name"), Environment) && pending.Truthy("current_user_can_approve") {
			ids = append(ids, env.Get("id"))
		}
	}
	return ids
}

// approve approves a run's wait in `Environment`, saying why; "" when it did, else why not.
func approve(ctx *hctx.Context, run *pyjson.Object, reason string) string {
	id := run.Get("id")
	var ids []any
	if exc, failed := herr.Catch[*herr.GitHubError](func() {
		ids = approvable(ctx, run)
	}); failed {
		return fmt.Sprintf("%s: could not read what it waits on (%s)", describe(run), py.SliceTo(exc.Error(), 200))
	}
	if len(ids) == 0 {
		return describe(run) + ": it waits on nothing this account may approve"
	}
	if exc, failed := herr.Catch[*herr.GitHubError](func() {
		ctx.GH.ApproveDeployments(id, ids, "The runner gate (cigate): "+reason+".")
	}); failed {
		return fmt.Sprintf("%s: could not approve it (%s)", describe(run), py.SliceTo(exc.Error(), 200))
	}
	return ""
}

func rung(run *pyjson.Object) int {
	switch {
	case release(run):
		return rungRelease
	case pyjson.Equal(run.Get("event"), "push"):
		return rungMain
	}
	return rungPulls
}

func isWorkflow(run *pyjson.Object, workflow string) bool {
	return strings.HasSuffix(py.OrStr(run.Get("path"), ""), "/"+workflow) ||
		pyjson.Equal(run.Get("workflow"), workflow)
}

func gated(run *pyjson.Object) bool {
	for workflow, events := range Gated {
		if isWorkflow(run, workflow) && py.In(run.Get("event"), events...) {
			return true
		}
	}
	return false
}

func release(run *pyjson.Object) bool {
	if isWorkflow(run, Super) || strings.HasPrefix(py.OrStr(run.Get("head_branch"), ""), "promote/") {
		return true
	}
	for _, pull := range pyjson.Objs(run.Get("pull_requests")) {
		if pyjson.Equal(pull.Obj("base").Get("ref"), Production) {
			return true
		}
	}
	return false
}

func describe(run *pyjson.Object) string {
	what := "run"
	if isWorkflow(run, Super) {
		what = "super run"
	}
	return fmt.Sprintf("%s %s on %s", what, py.Str(run.Get("id")), py.OrStr(run.Get("head_branch"), ""))
}
