// The runner gate (bot/go/internal/cigate, bot/README.md "The runner gate"): it fills the hosted
// runners to its target (95% of the 60), counting what every workflow's runs hold now and a share of
// what CI's will soon ask for, in the owner's order: the merge queue's builds and the deploys never
// wait and take theirs first, then staging's and production's checks, then `main`'s CI, then pull
// requests'. A run waits for its turn in `ci-runners`, holding no runner, until the night bot's
// account, its one required reviewer, approves it.
package tests

import (
	"errors"
	"fmt"
	"net/http"
	"regexp"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/cardsets"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/cigate"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/cli"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/dashboard"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/fakes"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/gh"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/sweep"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/testsupport"
)

type cigateWorld struct {
	gh  *fakes.FakeGitHub
	ctx *hctx.Context
}

// newCigateWorld is a world whose shares are round (half of what a run has yet to ask for, all of a
// merge-queue build's, half of a run that starts), so its tests read the order and the arithmetic;
// `newLiveCigateWorld` keeps the gate's own (`TestCigate_TheSharesAreThoseMeasuredOn20261211`).
func newCigateWorld(t *testing.T) *cigateWorld {
	t.Helper()
	patch(t, &cigate.AheadPercent, 50)
	patch(t, &cigate.QueuePercent, 100)
	patch(t, &cigate.StartPercent, 50)
	return newLiveCigateWorld(t)
}

func newLiveCigateWorld(t *testing.T) *cigateWorld {
	t.Helper()
	gh := fakes.NewFakeGitHub()
	ctx := testsupport.MakeCtx(gh, testsupport.Ctx{At: testsupport.Day})
	patch(t, &cigate.Sizes, map[string]int{})
	return &cigateWorld{gh: gh, ctx: ctx}
}

// sized gives a run its `gate` job, whose name carries the run's size in jobs (ci.yml).
func (w *cigateWorld) sized(id, jobs int) {
	w.gh.Jobs[fmt.Sprint(id)] = []*pyjson.Object{pyjson.New("id", id*10, "name",
		fmt.Sprintf("runner gate (%d jobs)", jobs), "status", "waiting")}
}

// overdue makes a waiting run one that has waited `minutes`.
func (w *cigateWorld) waited(id, minutes int) {
	w.gh.Runs.Obj(fmt.Sprint(id)).Set("created_at",
		clock.ISO(testsupport.Day.Add(-time.Duration(minutes)*time.Minute)))
}

// waiting is a CI run of `event` that has waited `minutes` in `ci-runners`, which this account
// may approve.
func (w *cigateWorld) waiting(id int, event string, minutes int) {
	w.waitingIn(id, "ci.yml", event, minutes)
}

func (w *cigateWorld) waitingIn(id int, workflow, event string, minutes int) {
	key := fmt.Sprint(id)
	w.gh.Runs.Set(key, pyjson.New("id", id, "name", workflow, "workflow", workflow, "status", "waiting",
		"event", event, "head_branch", fmt.Sprintf("branch-%d", id),
		"created_at", clock.ISO(testsupport.Day.Add(-time.Duration(minutes)*time.Minute))))
	w.gh.Pending[key] = []*pyjson.Object{pyjson.New("environment", pyjson.New("id", 77, "name", "ci-runners"),
		"current_user_can_approve", true)}
}

func (w *cigateWorld) running(workflow, event string, ids ...int) {
	for _, id := range ids {
		w.gh.Runs.Set(fmt.Sprint(id), pyjson.New("id", id, "workflow", workflow, "status", "in_progress",
			"event", event, "head_branch", fmt.Sprintf("branch-%d", id)))
	}
}

// queued is runs GitHub lists as `queued`, just made, each with a job (so none is dead).
func (w *cigateWorld) queued(workflow, event string, ids ...int) {
	for _, id := range ids {
		w.gh.Runs.Set(fmt.Sprint(id), pyjson.New("id", id, "workflow", workflow, "status", "queued",
			"event", event, "head_branch", fmt.Sprintf("branch-%d", id), "created_at", clock.ISO(testsupport.Day),
			"updated_at", clock.ISO(testsupport.Day)))
	}
}

func (w *cigateWorld) approved() []string {
	out := []string{}
	for _, a := range w.gh.Approvals {
		out = append(out, a.Run)
	}
	return out
}

// With room, a pull request's run starts at once: approved in `ci-runners`.
func TestCigate_AWaitingRunStartsAtOnceWhenThereIsRoom(t *testing.T) {
	w := newCigateWorld(t)
	w.waiting(1, "pull_request", 0)
	w.sized(1, 30)
	note := cigate.Tick(w.ctx)
	assertEqual(t, w.approved(), []string{"1"})
	assertEqual(t, w.gh.Approvals[0].Environments, []any{77})
	assertIn(t, "0 of the 57 hosted runners it fills held or promised (0 by CI and CD, 0 by other workflows), "+
		"and it asks for about 15 of its 30 job(s) at first", w.gh.Approvals[0].Comment)
	assertIn(t, "started 1 of 1 waiting run(s) (run 1 on branch-1, 30 job(s))", note)
	assertEqual(t, w.gh.Runs.Obj("1").Get("status"), "queued")
	assertEqual(t, cigate.Tick(w.ctx), "") // nothing waits now
}

// onRunner gives a run a job of each name, `in_progress` on GitHub's Linux.
func (w *cigateWorld) onRunner(id int, names ...string) {
	for _, name := range names {
		w.gh.Jobs[fmt.Sprint(id)] = append(w.gh.Jobs[fmt.Sprint(id)], pyjson.New("name", name,
			"status", "in_progress", "labels", []any{"ubuntu-latest"}))
	}
}

// It fills the hosted runners to its target, counting what is on them (the owner's call of
// 2026-12-11). A run's size is its `gate` job's count, read once, else by its kind (a merge-queue
// build's, a deploy's, a super run's, CI's full run's). A merge-queue build and a deploy, which never
// wait, hold all they have yet to ask for; any other CI run going `AheadPercent` of it; a person's
// dispatch of CI never waits. The other workflows' runs hold the jobs they have on GitHub's runners
// (the bots' own machines none). A run starts once the target has room for what it asks for at first.
func TestCigate_TheGateFillsTheHostedRunnersToItsTarget(t *testing.T) {
	assertEqual(t, []int{cigate.Runners, cigate.Target}, []int{60, 57})
	assertEqual(t, dashboard.HostedRunners, cigate.Runners)
	assertEqual(t, []int{cigate.FullJobs, cigate.QueueJobs, cigate.SuperJobs, cigate.DeployJobs}, []int{43, 17, 20, 2})
	w := newCigateWorld(t)
	w.running("ci.yml", "merge_group", 1, 2) // 17 each
	w.running("deploy-staging.yml", "push", 4)
	w.running("ci.yml", "workflow_dispatch", 5)
	w.sized(5, 9) // 5 of them
	w.running("ci.yml", "pull_request", 6)
	w.sized(6, 20) // 10
	w.running("bot-night.yml", "workflow_dispatch", 7)
	w.onRunner(7, "gate") // GitHub's: 1
	w.gh.Jobs["7"] = append(w.gh.Jobs["7"], pyjson.New("name", "work", "status", "in_progress",
		"labels", []any{"night-vm-claude"})) // the bot's own machine: none
	w.running("gather.yml", "schedule", 8)
	w.onRunner(8, "gather the newest patch, part 1")
	w.waiting(10, "pull_request", 2)
	w.sized(10, 20) // it asks for 10 at first: half of it past the target at 53
	assertIn(t, "started 0 of 1 waiting run(s); 1 wait for room (53 of 57 runner(s) held or promised)", cigate.Tick(w.ctx))
	going, read := cigate.Read(w.ctx)
	assertEqual(t, []any{read, going.Jobs, going.Others, going.Held()}, []any{true, 17 + 17 + 2 + 5 + 10, 2, 53})
	assertEqual(t, going.Rung, [4]int{0, 0, 10, 0})
	w.gh.Runs.Obj("1").Set("status", "completed") // a build ends: 36 held, room for it
	cigate.Tick(w.ctx)
	assertEqual(t, w.approved(), []string{"10"})
	assertIn(t, "36 of the 57 hosted runners it fills held or promised (34 by CI and CD, 2 by other workflows), "+
		"and it asks for about 10 of its 20 job(s) at first", w.gh.Approvals[0].Comment)
	// Every read is conditional, which costs no rate limit while the run is unchanged.
	var reads []bool
	w.gh.Patch.ListJobs = func(runID any, cached bool) []*pyjson.Object {
		reads = append(reads, cached)
		return w.gh.Own().ListJobs(runID, cached)
	}
	cigate.Read(w.ctx)
	assertTrue(t, len(reads) > 0, "it reads the runs' jobs")
	for _, cached := range reads {
		assertEqual(t, cached, true)
	}
	w2 := newCigateWorld(t)
	w2.running("promote-staging.yml", "workflow_run", 1)
	w2.running("promote-production.yml", "workflow_run", 2)
	w2.running("super.yml", "schedule", 3)
	going, _ = cigate.Read(w2.ctx)
	assertEqual(t, going.Jobs, 2+2+cigate.SuperJobs/2)
	// A run whose `gate` job was skipped has only bot selftest to do (ci.yml skips it on
	// `full == 'false'`), whatever GitHub made of the name of a job it never ran.
	w3 := newCigateWorld(t)
	w3.running("ci.yml", "pull_request", 1)
	w3.gh.Jobs["1"] = []*pyjson.Object{pyjson.New("id", 10, "name", "runner gate (${{ needs.changes.outputs.jobs }} jobs)",
		"status", "completed", "conclusion", "skipped")}
	going, _ = cigate.Read(w3.ctx)
	assertEqual(t, going.Jobs, cigate.SelftestJobs)
	assertEqual(t, cigate.SelftestJobs, 1)
}

// Pull requests' runs start while hosted runners sit idle (2026-12-11: 21 of the 60 busy, the merge
// queue's three builds near their ends, the status loop and gather's two parts, and the pull requests
// waited, since the budget of 45 counted each build's 17 jobs whole). Each build holds the two jobs
// it has on runners; three pull requests' full runs start, and a fourth waits for room.
func TestCigate_PullRequestsStartWhileHostedRunnersSitIdle(t *testing.T) {
	w := newCigateWorld(t)
	at := clock.ISO(testsupport.Day.Add(-20 * time.Minute))
	for _, id := range []int{1, 2, 3} {
		w.running("ci.yml", "merge_group", id)
		jobs := []*pyjson.Object{pyjson.New("name", "runner gate (17 jobs)", "status", "completed",
			"conclusion", "success", "started_at", at)}
		for range 15 {
			jobs = append(jobs, pyjson.New("name", "a piece", "status", "completed", "conclusion", "success",
				"started_at", at))
		}
		w.gh.Jobs[fmt.Sprint(id)] = append(jobs, pyjson.New("name", "e2e smoke (3/4)", "status", "in_progress",
			"started_at", at), pyjson.New("name", "e2e smoke (4/4)", "status", "in_progress", "started_at", at))
	}
	w.running("bot-status.yml", "schedule", 4)
	w.onRunner(4, "refresh")
	w.running("gather.yml", "schedule", 5, 6)
	w.onRunner(5, "gather the newest patch, part 1")
	w.onRunner(6, "gather the newest patch, part 2")
	going, _ := cigate.Read(w.ctx)
	assertEqual(t, []int{going.Jobs, going.Others}, []int{6, 3})
	for id := 10; id <= 13; id++ {
		w.waiting(id, "pull_request", 20-id)
		w.sized(id, 30) // each asks for 15 at first
	}
	note := cigate.Tick(w.ctx)
	assertEqual(t, w.approved(), []string{"10", "11", "12"})
	assertIn(t, "1 wait for room (54 of 57 runner(s) held or promised)", note)
}

// The gate sees every CI and CD run (#6037). On 2026-12-08 the 100 newest queued runs of the
// repository held no CI run (97 were triage's and lock conversations'), 29 live CI runs sat behind
// them, and the gate read an empty pool and started 22 pull requests' runs in 102 seconds. It lists
// by workflow now, so six CI runs behind 150 newer queued runs of other workflows are six runs
// counted, and a run GitHub moves from `queued` to `in_progress` between the two reads is counted
// once.
func TestCigate_ItCountsTheRunsGoingBehindABurstOfOtherWorkflowsRuns(t *testing.T) {
	assertEqual(t, cigate.Counted(), []string{"ci.yml", "super.yml", "promote-staging.yml", "deploy-staging.yml",
		"promote-production.yml", "comments.yml"})
	w := newCigateWorld(t)
	for id := 1000; id < 1150; id++ { // the newest: GitHub lists these first
		w.queued([]string{"triage.yml", "lock.yml"}[id%2], "issues", id)
	}
	w.queued("ci.yml", "pull_request", 1, 2, 3, 4, 5, 6)
	for id := 1; id <= 6; id++ {
		w.sized(id, 14) // 7 each
	}
	going, read := cigate.Read(w.ctx)
	assertEqual(t, read, true)
	assertEqual(t, len(going.Holding), 6)
	assertEqual(t, going.Jobs, 42)
	// The burst's queued runs each ask for a runner, those the gate reads (`OtherRuns`): GitHub
	// queues a run only while no runner is free for it.
	assertEqual(t, going.Others, cigate.OtherRuns)
	w.waiting(10, "pull_request", 1)
	w.sized(10, 30)
	assertIn(t, "started 0 of 1 waiting run(s); 1 wait for room (142 of 57 runner(s) held or promised)", cigate.Tick(w.ctx))
	assertEqual(t, len(w.approved()), 0)
	// The runs waiting and the `pending` ones are listed by workflow too.
	for id := 2000; id < 2150; id++ {
		w.gh.Runs.Set(fmt.Sprint(id), pyjson.New("id", id, "workflow", "deploy-production.yml", "status", "waiting",
			"event", "push"))
	}
	for id := 1; id <= 6; id++ {
		w.gh.Runs.Obj(fmt.Sprint(id)).Set("status", "completed")
	}
	cigate.Tick(w.ctx)
	assertEqual(t, w.approved(), []string{"10"})
	// A run in both lists is one run.
	both := newCigateWorld(t)
	both.running("ci.yml", "merge_group", 1)
	both.gh.Patch.ListRunsWhole = func(workflow, status string, limit int) ([]*pyjson.Object, bool) {
		return both.gh.Own().ListRunsWhole(workflow, "in_progress", limit)
	}
	going, read = cigate.Read(both.ctx)
	assertEqual(t, []any{read, len(going.Holding), going.Jobs}, []any{true, 1, cigate.QueueJobs})
}

// A run GitHub counts and never lists does not blind the gate (#6037): on 2026-12-14 CI's `queued`
// list counted two runs and listed one, page after page, and the gate that took the count's word
// for a list it could not finish read itself blind on every tick and started no pull request's CI.
// The real client against GitHub's answers as they were: the one run it lists is the dead one of
// 2026-12-07, which holds nothing, and a merge-queue build in progress holds what it is on.
func TestCigate_ARunGitHubCountsButNeverListsDoesNotBlindTheGate(t *testing.T) {
	w := newCigateWorld(t)
	answer := func(v any) (*gh.Response, error) {
		return &gh.Response{Header: http.Header{}, Body: []byte(pyjson.Dumps(v))}, nil
	}
	dead := pyjson.New("id", 47900712412, "path", ".github/workflows/ci.yml", "status", "queued",
		"event", "pull_request", "head_branch", "claude/issue-2629-security-code-items",
		"created_at", clock.ISO(testsupport.Day.Add(-7*24*time.Hour)),
		"updated_at", clock.ISO(testsupport.Day.Add(-7*24*time.Hour)))
	build := pyjson.New("id", 5, "path", ".github/workflows/ci.yml", "status", "in_progress",
		"event", "merge_group", "head_branch", "gh-readonly-queue/main/pr-1-abc")
	open := func(req *gh.Request, _ time.Duration) (*gh.Response, error) {
		switch url := req.URL; {
		case strings.Contains(url, "/actions/workflows/ci.yml/runs?status=queued"):
			return answer(pyjson.New("total_count", 2, "workflow_runs", []any{dead}))
		case strings.Contains(url, "/actions/workflows/ci.yml/runs?status=in_progress"):
			return answer(pyjson.New("total_count", 1, "workflow_runs", []any{build}))
		case strings.Contains(url, "/actions/workflows/"):
			return answer(pyjson.New("total_count", 0, "workflow_runs", []any{}))
		case strings.Contains(url, "/actions/runs/5/jobs"):
			return answer(pyjson.New("total_count", 2, "jobs", []any{
				pyjson.New("id", 51, "name", "rust (test)", "status", "in_progress", "labels", []any{"ubuntu-latest"}),
				pyjson.New("id", 52, "name", "web (unit)", "status", "in_progress", "labels", []any{"ubuntu-latest"}),
			}))
		case strings.Contains(url, "/jobs"):
			return answer(pyjson.New("total_count", 0, "jobs", []any{}))
		case strings.Contains(url, "/actions/runs?"):
			return answer(pyjson.New("total_count", 1, "workflow_runs", []any{}))
		}
		t.Fatalf("unexpected call %s %s", req.Method, req.URL)
		return nil, nil
	}
	w.ctx.GH = gh.NewGitHub("o/r", "t", false, open, func(float64) {}, "")
	going, read := cigate.Read(w.ctx)
	assertEqual(t, read, true)
	assertEqual(t, len(going.Dead), 1)
	assertEqual(t, len(going.Holding), 1)
	assertEqual(t, going.Held(), 2+(cigate.QueueJobs-2)) // its two on runners and all it has yet to ask for, at this world's 100%
}

// A run of `SmallJobs` or fewer never waits, and a small run goes past a large one that does not
// fit (#6038): with the pool at 44, a 4-job run starts and a 55-job one does not.
func TestCigate_ASmallRunDoesNotWait(t *testing.T) {
	assertEqual(t, cigate.SmallJobs, 6)
	w := newCigateWorld(t)
	w.running("ci.yml", "merge_group", 1, 2) // 34
	w.running("ci.yml", "pull_request", 3)
	w.sized(3, 20) // 44
	w.waiting(10, "pull_request", 5)
	w.sized(10, 55)
	w.waiting(11, "pull_request", 1)
	w.sized(11, 4)
	note := cigate.Tick(w.ctx)
	assertEqual(t, w.approved(), []string{"11"})
	assertIn(t, "44 of the 57 hosted runners it fills held or promised (44 by CI and CD, 0 by other workflows), "+
		"and it asks for about 2 of its 4 job(s) at first", w.gh.Approvals[0].Comment)
	assertIn(t, "1 wait for room (46 of 57 runner(s) held or promised)", note)
}

// A large run is not starved by a stream of smaller ones (#6038): they go past it while it is not
// overdue; once it has waited `MaxWaitPull` it holds its rung's later runs back (a small one still
// goes) until it fits, and then it starts.
func TestCigate_ALargeRunIsNotStarvedBySmallerOnes(t *testing.T) {
	w := newCigateWorld(t)
	w.running("ci.yml", "merge_group", 1, 2) // 34
	w.running("ci.yml", "pull_request", 3)
	w.sized(3, 20) // 44
	w.waiting(20, "pull_request", 5)
	w.sized(20, 70) // it asks for 35 at first, and starts while 18 fit
	w.waiting(21, "pull_request", 1)
	w.sized(21, 14) // 7: within the target
	cigate.Tick(w.ctx)
	assertEqual(t, w.approved(), []string{"21"})
	w.gh.Runs.Obj("3").Set("status", "completed")
	w.waited(20, int(cigate.MaxWaitPull/time.Minute))
	w.waiting(22, "pull_request", 1)
	w.sized(22, 8) // it would fit the target: 41 + 4
	w.waiting(23, "pull_request", 0)
	w.sized(23, 4)
	cigate.Tick(w.ctx)
	assertEqual(t, w.approved(), []string{"21", "23"})
	w.gh.Runs.Obj("21").Set("status", "completed")
	cigate.Tick(w.ctx)
	assertEqual(t, w.approved(), []string{"21", "23", "20"})
	cigate.Tick(w.ctx)
	assertEqual(t, w.approved(), []string{"21", "23", "20"}) // 22 waits for room
}

// The owner's order: staging's and production's checks (a super run, CI on a promotion's pull
// request into `_production`), within `ReleaseJobs`, then `main`'s CI, then pull requests'. Past
// the budget each rung starts one run of more than `SmallJobs` when none of its own goes.
func TestCigate_StagingAndProductionThenMainThenPullRequests(t *testing.T) {
	w := newCigateWorld(t)
	w.running("ci.yml", "merge_group", 1, 2, 3) // 51: the budget is spent
	w.waiting(10, "pull_request", 9)            // a draft, the oldest
	w.gh.CreatePull("Patch: ten", "branch-10", "main", "", true)
	w.waiting(11, "pull_request", 8)
	w.waiting(12, "push", 1)
	for _, id := range []int{10, 11, 12} {
		w.sized(id, cigate.FullJobs)
	}
	w.waitingIn(13, "super.yml", "workflow_dispatch", 3)
	w.waiting(14, "pull_request", 2)
	w.sized(14, 14)
	w.gh.Runs.Obj("14").Set("pull_requests", []any{pyjson.New("base", pyjson.New("ref", "_production"))})
	w.waitingIn(15, "super.yml", "pull_request", 1)
	w.gh.Runs.Obj("15").Set("head_branch", "promote/2026-11-13-abc")
	assertEqual(t, cigate.ReleaseJobs, 40)
	cigate.Tick(w.ctx)
	assertEqual(t, w.approved(), []string{"13", "12", "11"})
	w.gh.Runs.Obj("13").Set("status", "completed")
	cigate.Tick(w.ctx)
	assertEqual(t, w.approved(), []string{"13", "12", "11", "14"})
	w.gh.Runs.Obj("14").Set("status", "completed")
	cigate.Tick(w.ctx)
	assertEqual(t, w.approved(), []string{"13", "12", "11", "14", "15"})
	w.gh.Runs.Obj("11").Set("status", "completed")
	cigate.Tick(w.ctx)
	assertEqual(t, w.approved(), []string{"13", "12", "11", "14", "15", "10"})
}

// In the pull requests' rung, a ready one's before a draft's, each the oldest first, but a run
// that waited `MaxWaitPull` goes first, so a draft never starves; every pull request counts as
// ready when the open ones cannot be read.
func TestCigate_AReadyPullRequestsRunGoesBeforeADraftsUnlessTheDraftWaitedTooLong(t *testing.T) {
	w := newCigateWorld(t)
	w.running("ci.yml", "merge_group", 1, 2, 3) // a spent budget: one pull request's at a time
	w.waiting(10, "pull_request", 9)            // a draft, the oldest
	w.waiting(11, "pull_request", 3)
	w.waiting(12, "pull_request", 5)
	w.gh.CreatePull("Patch: ten", "branch-10", "main", "", true)
	w.gh.CreatePull("Patch: eleven", "branch-11", "main", "", false)
	w.gh.CreatePull("Patch: twelve", "branch-12", "main", "", false)
	for _, want := range [][]string{{"12"}, {"12", "11"}, {"12", "11", "10"}} {
		cigate.Tick(w.ctx)
		assertEqual(t, w.approved(), want)
		w.gh.Runs.Obj(want[len(want)-1]).Set("status", "completed") // its run ends
	}
	w2 := newCigateWorld(t)
	w2.running("ci.yml", "merge_group", 1, 2, 3)
	w2.waiting(10, "pull_request", int(cigate.MaxWaitPull/time.Minute))
	w2.waiting(11, "pull_request", 1) // ready
	w2.gh.CreatePull("Patch: ten", "branch-10", "main", "", true)
	cigate.Tick(w2.ctx)
	assertEqual(t, w2.approved(), []string{"10"})
	w3 := newCigateWorld(t)
	w3.running("ci.yml", "merge_group", 1, 2, 3)
	w3.waiting(10, "pull_request", 9)
	w3.waiting(11, "pull_request", 5)
	w3.gh.CreatePull("Patch: ten", "branch-10", "main", "", true)
	w3.gh.Patch.ListPulls = func(string, string, int) []*pyjson.Object {
		panic(&herr.GitHubError{Msg: "rate limited", Status: 403})
	}
	cigate.Tick(w3.ctx)
	assertEqual(t, w3.approved(), []string{"10"})
}

// A run GitHub lists as `queued` with no job, unchanged for `DeadAfter`, is dead and holds nothing
// (#6037: on 2026-12-07 a pull request's CI stayed so for good, holding a slot and the pull
// requests' own one). Live runs count; a day-old dead one does not; the dead pull request's run
// leaves the pull requests their run; the gate cancels it and says so. A queued run with a job (one
// waiting in `ci-runners`), one queued less long, or one whose jobs cannot be read, still counts.
func TestCigate_ADeadQueuedRunHoldsNoSlot(t *testing.T) {
	assertEqual(t, cigate.DeadAfter, 30*time.Minute)
	dead := func(w *cigateWorld, id int, event string, age time.Duration) {
		w.gh.Runs.Set(fmt.Sprint(id), pyjson.New("id", id, "workflow", "ci.yml", "status", "queued",
			"event", event, "head_branch", fmt.Sprintf("branch-%d", id),
			"created_at", clock.ISO(testsupport.Day.Add(-age)), "updated_at", clock.ISO(testsupport.Day.Add(-age))))
	}
	w := newCigateWorld(t)
	w.running("ci.yml", "merge_group", 1, 2)
	dead(w, 6, "push", 24*time.Hour)
	going, _ := cigate.Read(w.ctx)
	assertEqual(t, going.Jobs, 34)
	assertEqual(t, len(going.Dead), 1)
	assertEqual(t, len(going.Holding), 2)
	// With a dead pull request's run and a spent budget, a new pull request still gets its run.
	w2 := newCigateWorld(t)
	w2.running("ci.yml", "merge_group", 1, 2, 3)
	dead(w2, 7, "pull_request", 24*time.Hour)
	w2.waiting(10, "pull_request", 1)
	note := cigate.Tick(w2.ctx)
	assertEqual(t, w2.approved(), []string{"10"})
	assertIn(t, "51 of the 57 hosted runners it fills held or promised", w2.gh.Approvals[0].Comment)
	assertEqual(t, w2.gh.Cancels, []any{7})
	assertIn(t, "cancelled run 7 on branch-7, dead (queued with no job since ", note)
	// GitHub refuses to cancel one (409, as it did every tick for a week of run 47900712412): the
	// gate forces the cancel, and the note says so.
	w3 := newCigateWorld(t)
	w3.running("ci.yml", "merge_group", 1, 2, 3)
	dead(w3, 7, "push", 24*time.Hour)
	w3.waiting(10, "push", 1)
	w3.gh.Patch.CancelRun = func(any) {
		panic(&herr.GitHubError{Msg: "Cannot cancel a workflow run that has not been queued yet.", Status: 409})
	}
	note = cigate.Tick(w3.ctx)
	assertEqual(t, w3.approved(), []string{"10"})
	assertEqual(t, w3.gh.ForceCancels, []any{7})
	assertIn(t, "cancelled run 7 on branch-7 by force, dead (queued with no job since ", note)
	assertIn(t, "a cancel was refused: Cannot cancel a workflow run that has not been queued yet.", note)
	// One that cannot be cancelled even by force is still not counted, and the note says so.
	w3 = newCigateWorld(t)
	w3.running("ci.yml", "merge_group", 1, 2, 3)
	dead(w3, 7, "push", 24*time.Hour)
	w3.waiting(10, "push", 1)
	w3.gh.Patch.CancelRun = func(any) { panic(&herr.GitHubError{Msg: "conflict", Status: 409}) }
	w3.gh.Patch.ForceCancelRun = func(any) { panic(&herr.GitHubError{Msg: "refused too", Status: 409}) }
	note = cigate.Tick(w3.ctx)
	assertEqual(t, w3.approved(), []string{"10"})
	assertIn(t, "run 7 on branch-7 is dead (queued with no job since ", note)
	assertIn(t, "could not be cancelled (conflict", note)
	assertIn(t, "nor by force (refused too", note)
	// A queued run with a job, one queued for less than `DeadAfter`, or one whose jobs cannot be
	// read, counts.
	w4 := newCigateWorld(t)
	dead(w4, 4, "pull_request", 24*time.Hour)
	w4.gh.Jobs["4"] = []*pyjson.Object{pyjson.New("id", 40, "name", "runner gate (8 jobs)", "status", "waiting")}
	dead(w4, 5, "pull_request", cigate.DeadAfter-time.Minute)
	dead(w4, 6, "push", 24*time.Hour)
	w4.gh.Patch.ListJobs = func(runID any, cached bool) []*pyjson.Object {
		if fmt.Sprint(runID) == "6" {
			panic(&herr.GitHubError{Msg: "server error", Status: 502})
		}
		return w4.gh.Own().ListJobs(runID, cached)
	}
	going, _ = cigate.Read(w4.ctx)
	assertEqual(t, len(going.Holding), 3)
	assertEqual(t, len(going.Dead), 0)
	// A pull request's run whose gate waits holds half its 8; one whose `changes` has not ended
	// (no gate job yet) one, for `changes` itself; one whose jobs cannot be read its whole size.
	assertEqual(t, going.Rung, [4]int{0, cigate.FullJobs, 4 + 1, 0})
}

// A gate that cannot see starts nothing (#6037): when a list of the runs going fails, or GitHub
// holds more of one than the gate read (`Listed`), it does not know what the budget holds, so no
// waiting run starts that tick and the note says why; the tick that reads them again goes on. The
// gate that started every waiting run on a failed read is the one that started 22 at once.
func TestCigate_NoWaitingRunStartsWhenTheRunsGoingCannotBeRead(t *testing.T) {
	assertEqual(t, cigate.Listed, 1000)
	w := newCigateWorld(t)
	w.running("ci.yml", "merge_group", 1, 2, 3, 4, 5, 6)
	w.waiting(10, "pull_request", 1)
	w.waiting(11, "pull_request", 2)
	w.sized(11, 4) // not even a small run
	w.waiting(12, "pull_request", 0)
	w.gh.Patch.ListRunsWhole = func(workflow, status string, limit int) ([]*pyjson.Object, bool) {
		if status == "in_progress" && workflow == "deploy-staging.yml" {
			panic(&herr.GitHubError{Msg: "rate limited", Status: 403})
		}
		return w.gh.Own().ListRunsWhole(workflow, status, limit)
	}
	_, read := cigate.Read(w.ctx)
	assertEqual(t, read, false)
	note := cigate.Tick(w.ctx)
	assertEqual(t, w.approved(), []string{})
	assertEqual(t, note, "started 0 of 3 waiting run(s): "+cigate.Blind)
	assertIn(t, "cannot see the runs going", cigate.Blind)
	// A list longer than the gate reads was not read to its end.
	w.gh.Patch.ListRunsWhole = nil
	patch(t, &cigate.Listed, 5)
	_, read = cigate.Read(w.ctx)
	assertEqual(t, read, false)
	assertEqual(t, cigate.Tick(w.ctx), "started 0 of 3 waiting run(s): "+cigate.Blind)
	assertEqual(t, w.approved(), []string{})
	// Nor when the other workflows' runs cannot be read: it cannot see what they hold.
	patch(t, &cigate.Listed, 6)
	w.gh.Patch.ListRepoRuns = func(string, int, bool) []*pyjson.Object {
		panic(&herr.GitHubError{Msg: "server error", Status: 502})
	}
	assertEqual(t, cigate.Tick(w.ctx), "started 0 of 3 waiting run(s): "+cigate.Blind)
	w.gh.Patch.ListRepoRuns = nil
	going, read := cigate.Read(w.ctx)
	assertEqual(t, []any{read, len(going.Holding)}, []any{true, 6})
	cigate.Tick(w.ctx)
	// The small one and the pull requests' one large run; the next full run waits for room.
	assertEqual(t, w.approved(), []string{"11", "10"})
}

// GitHub lists some runs whose `changes` job waits in `ci-runners` as `pending`, as it lists a run
// held behind another of its concurrency group (2026-12-08: `main`'s CI so for eight hours, holding
// its group, so no later push to `main` ran its CI). The gate starts those too, in their rung, and
// leaves alone a run its group holds, which waits on nothing, and one whose wait cannot be read.
func TestCigate_ARunListedAsPendingThatWaitsHereStartsToo(t *testing.T) {
	w := newCigateWorld(t)
	w.running("ci.yml", "merge_group", 1, 2, 3)
	w.running("ci.yml", "pull_request", 5)
	w.sized(5, 30)
	w.waiting(10, "pull_request", 20)
	w.waiting(11, "push", 480)
	w.gh.Runs.Obj("11").Set("status", "pending")
	w.gh.Runs.Set("12", pyjson.New("id", 12, "workflow", "ci.yml", "status", "pending", "event", "push",
		"head_branch", "main", "created_at", clock.ISO(testsupport.Day)))
	w.waiting(13, "pull_request", 600)
	w.gh.Runs.Obj("13").Set("status", "pending")
	w.gh.Patch.PendingDeployments = func(runID any) []*pyjson.Object {
		if fmt.Sprint(runID) == "13" {
			panic(&herr.GitHubError{Msg: "server error", Status: 502})
		}
		return w.gh.Own().PendingDeployments(runID)
	}
	note := cigate.Tick(w.ctx)
	assertEqual(t, w.approved(), []string{"11"})
	assertIn(t, "started 1 of 2 waiting run(s) (run 11 on branch-11, 43 job(s)); 1 wait for room", note)
	w.gh.Patch.PendingDeployments = nil
	w.gh.Runs.Obj("5").Set("status", "completed")
	cigate.Tick(w.ctx)
	assertEqual(t, w.approved(), []string{"11", "13"})
	w.gh.Runs.Obj("13").Set("status", "completed")
	cigate.Tick(w.ctx)
	assertEqual(t, w.approved(), []string{"11", "13", "10"})
	assertEqual(t, cigate.Tick(w.ctx), "")
	assertEqual(t, w.gh.Runs.Obj("12").Get("status"), "pending")
}

// It approves only `ci-runners`, and only what this account may approve; it leaves alone a run
// that is not waiting, a dispatch of CI's (a person's), a merge-queue build's and another
// workflow's, and it never runs for another bot (Squishy), which is not the environment's
// reviewer.
func TestCigate_ItApprovesOnlyItsOwnEnvironmentForTheGatedEvents(t *testing.T) {
	w := newCigateWorld(t)
	w.waiting(1, "pull_request", 1)
	w.gh.Pending["1"] = []*pyjson.Object{pyjson.New("environment", pyjson.New("id", 5, "name", "staging"),
		"current_user_can_approve", true)}
	w.waiting(2, "pull_request", 2)
	w.gh.Pending["2"][0].Set("current_user_can_approve", false)
	w.waiting(4, "workflow_dispatch", 4)
	w.waiting(5, "merge_group", 5)
	w.waitingIn(6, "deploy-staging.yml", "push", 6)
	note := cigate.Tick(w.ctx)
	assertEqual(t, w.approved(), []string{})
	assertIn(t, "run 1 on branch-1: it waits on nothing this account may approve", note)
	assertIn(t, "run 2 on branch-2: it waits on nothing this account may approve", note)
	assertIn(t, "of 2 waiting run(s)", note)
	w.waiting(3, "push", 3)
	w.waitingIn(7, "super.yml", "workflow_dispatch", 1)
	w.waitingIn(8, "super.yml", "pull_request", 0)
	assertIn(t, "started 3 of 5 waiting run(s) (super run 7 on branch-7, 20 job(s), super run 8 on branch-8, "+
		"20 job(s), run 3 on branch-3, 43 job(s))",
		cigate.Tick(w.ctx))
	squishy := newCigateWorld(t)
	squishy.ctx.Cfg.BotLogin = "squishy-squooby"
	squishy.waiting(1, "pull_request", 1)
	assertEqual(t, cigate.Tick(squishy.ctx), "")
	assertEqual(t, squishy.approved(), []string{})
}

// `--gate-every 30`, as bot-status runs it: the gate ticks every 30 seconds on a clock of its
// own (#3675), the runners keep their two minutes, and a failed tick is only a warning.
func TestCigate_TheStatusLoopTicksTheGateOnAClockOfItsOwn(t *testing.T) {
	now := 0.0
	var ticks []string
	update := func(*hctx.Context, []string, bool, func() []string, bool, cardsets.Fetch) string {
		ticks = append(ticks, fmt.Sprintf("rewrite %g", now))
		return "rewrote #148"
	}
	refresh := func(*hctx.Context) string {
		ticks = append(ticks, fmt.Sprintf("runners %g", now))
		return "redrew #148's runners"
	}
	gate := func(*hctx.Context) string {
		ticks = append(ticks, fmt.Sprintf("gate %g", now))
		if now == 60 {
			panic(errors.New("network down"))
		}
		return "started 1 of 1 waiting run(s)"
	}
	patch[dashboardUpdateFunc](t, &dashboard.Update, update)
	patch(t, &dashboard.RefreshRunners, refresh)
	patch(t, &cigate.Tick, gate)
	dashboardOffline(t, nil)
	patch(t, &cli.Monotonic, func() float64 { return now })
	patch(t, &cli.Sleep, func(s float64) { now += s })
	patch(t, &cli.Background, inPlace)
	out, _ := capture(t, &cli.Stdout)
	cli.CmdDashboard(testsupport.MakeConfig(), &cli.Args{Every: 300, RunnersEvery: 120, GateEvery: 30, ForSeconds: 300})
	assertEqual(t, ticks, []string{"rewrite 0", "gate 30", "gate 60", "gate 90", "gate 120", "runners 120",
		"gate 150", "gate 180", "gate 210", "gate 240", "runners 240", "gate 270", "gate 300", "rewrite 300"})
	assertIn(t, "::warning::the runner gate did not tick: network down", out.String())
	assertIn(t, "runner gate: started 1 of 1 waiting run(s)", out.String())
}

// Every sweep ticks the gate too, so CI still starts while the status loop is down.
func TestCigate_EverySweepTicksTheGate(t *testing.T) {
	w := newCigateWorld(t)
	eventsUpdateState(w.ctx, "last_sweep", pyjson.New("since", clock.ISO(testsupport.Day.Add(-time.Hour))))
	w.waiting(1, "pull_request", 0)
	assertIn(t, "runner gate: started 1 of 1 waiting run(s) (run 1 on branch-1, 43 job(s))", sweep.Sweep(w.ctx))
	assertEqual(t, w.approved(), []string{"1"})
}

// ci.yml's `gate` job waits in the environment the repository variable names for a pull request's
// run and a push to `main`, the events cigate.Gated names (never a merge-queue build or a dispatch);
// `changes` waits for nothing (#6038), and the gate's name carries the run's size from it, as
// cigate.GateJob reads it; every job that does the run's heavy work, past `changes`, needs the gate,
// and the gate is skipped where they are (`full`). super.yml's every first job waits there too (one
// that needs nothing but `limits`, which reads the run's limits in seconds and waits for nothing,
// #6079), but not its schedule's, which only starts the daily run; and nothing waits with the
// variable unset.
func TestWorkflows_CIAndTheSuperRunWaitForTheRunnerGate(t *testing.T) {
	text := workflowsRead(t, "ci.yml")
	gate := workflowsJob(t, text, "gate")
	// A push whose commit a merge-queue build already passed does not wait (`after_queue`, #6039):
	// that build proved the commit, and the run holds only what it skipped and what main alone does.
	assertIn(t, "    environment: ${{ (github.event_name == 'pull_request' || (github.event_name == 'push' && "+
		"needs.changes.outputs.after_queue != 'true')) && vars.CI_GATE_ENVIRONMENT || '' }}\n", gate)
	assertIn(t, "      after_queue: ${{ steps.scope.outputs.after_queue }}\n", workflowsJob(t, text, "changes"))
	assertIn(t, "    name: runner gate (${{ needs.changes.outputs.jobs }} jobs)\n", gate)
	assertEqual(t, cigate.GateJob.FindStringSubmatch("runner gate (48 jobs)"), []string{"runner gate (48 jobs)", "48"})
	assertIn(t, "    needs: changes\n    if: ${{ needs.changes.outputs.full == 'true' }}\n", gate)
	assertEqual(t, strings.Count(text, "environment:"), 1, "only `gate` names an environment")
	assertIn(t, "      jobs: ${{ steps.jobs.outputs.jobs }}\n", workflowsJob(t, text, "changes"))
	for _, job := range []string{"rust-lint", "rust-test-build", "rust-test-build-engine-rules",
		"rust-test-build-cards-ai", "rust-test-build-server", "rust-test-build-tools", "rust-build", "rust-scans", "rust-base-build", "wasm",
		"db-suite", "db-deploy-crates"} {
		assertIn(t, "    needs: [changes, gate]\n", workflowsJob(t, text, job))
	}
	// `rust (test …)` starts on `!cancelled()`, whatever its build did (#6040), so it asks for the
	// gate's approval itself.
	for _, pair := range []string{"", "-engine-rules", "-cards-ai", "-server", "-tools"} {
		rustTest := workflowsJob(t, text, "rust-test"+pair)
		assertIn(t, "    needs: [changes, gate, rust-test-build"+pair+"]\n", rustTest)
		assertIn(t, "needs.gate.result == 'success'", rustTest)
	}
	// So does the store contract, on the server's build (#9802).
	store := workflowsJob(t, text, "db-store")
	assertIn(t, "    needs: [changes, gate, rust-test-build-server]\n", store)
	assertIn(t, "needs.gate.result == 'success'", store)
	// bot selftest waits too (#9282), and starts at once where the gate is skipped (`!cancelled()`).
	selftest := workflowsJob(t, text, "bot-selftest")
	assertIn(t, "    needs: [changes, gate]\n    if: ${{ !cancelled() && ", selftest)
	// Every other job needs one of those, or is a summary, or the queue's own.
	for _, m := range regexp.MustCompile(`(?m)^  ([a-z0-9-]+):\n`).FindAllStringSubmatch(text[strings.Index(text, "\njobs:\n"):], -1) {
		if job := workflowsJob(t, text, m[1]); strings.Contains(job, "    needs: changes\n") {
			assertEqual(t, m[1], "gate")
		}
	}
	assertEqual(t, cigate.Gated["ci.yml"], []string{"pull_request", "push"})
	super := workflowsRead(t, "super.yml")
	firsts := 0
	for _, m := range regexp.MustCompile(`(?m)^  ([a-z0-9-]+):\n`).FindAllStringSubmatch(super[strings.Index(super, "\njobs:\n"):], -1) {
		job := workflowsJob(t, super, m[1])
		if m[1] == "daily" || m[1] == "limits" || (strings.Contains(job, "    needs:") && !strings.Contains(job, "    needs: limits\n")) {
			assertNotIn(t, "environment:", job)
			continue
		}
		assertIn(t, "    environment: ${{ vars.CI_GATE_ENVIRONMENT || '' }}\n", job)
		firsts++
	}
	assertEqual(t, firsts, 6) // rust-build, wasm, daily-tests, coverage, notebooks, db
	assertEqual(t, cigate.Gated["super.yml"], []string{"pull_request", "workflow_dispatch"})
	for _, name := range cigate.Deploys {
		assertNotIn(t, "vars.CI_GATE_ENVIRONMENT", workflowsRead(t, name))
	}
	// The gate lists the runs going workflow by workflow (#6037): each of `Counted` is a workflow
	// file here, so none is a name GitHub knows no runs of.
	for _, name := range cigate.Counted() {
		assertTrue(t, workflowsRead(t, name) != "", name+" is a workflow")
	}
	supersede := workflowsJob(t, text, "queue-supersede")
	assertNotIn(t, "needs:", supersede) // it cancels older builds at once, beside `changes`
	status := workflowsRead(t, "bot-status.yml")
	assertIn(t, `GATE_EVERY_SECONDS: "30"`, status)
	assertIn(t, `--gate-every "${GATE_EVERY_SECONDS}"`, status)
}

// Each of cigate.Scans waits (#9282): its `gate` job names the environment but for a person's dispatch,
// carries the run's size as cigate.GateJob reads it, and every job that needs no other (or only the
// one that plans the run) comes after it. The events its workflow has are those cigate.Gated names, so
// none waits for an approval the gate never gives. CodeQL runs on no pull request and no push.
func TestWorkflows_EveryScanWaitsForTheRunnerGate(t *testing.T) {
	planner := map[string]string{"mutants.yml": "plan", "sweep.yml": "due"} // sizes the run, before the gate
	for _, name := range cigate.Scans {
		text := workflowsRead(t, name)
		gate := workflowsJob(t, text, "gate")
		assertIn(t, "    environment: ${{ github.event_name != 'workflow_dispatch' && vars.CI_GATE_ENVIRONMENT || '' }}\n", gate)
		assertTrue(t, regexp.MustCompile(`(?m)^    name: runner gate \((\d+|\$\{\{ .+ \}\}) jobs\)$`).MatchString(gate), name+": the gate's name")
		assertEqual(t, strings.Count(text, "    environment:"), 1, name+": only `gate` names an environment")
		on := text[strings.Index(text, "\non:\n"):strings.Index(text, "\njobs:\n")]
		for _, event := range []string{"push", "pull_request", "schedule", "merge_group", "workflow_run"} {
			has := strings.Contains(on, "\n  "+event+":")
			assertEqual(t, has, slices.Contains(cigate.Gated[name], event), name+": "+event)
		}
		for _, m := range regexp.MustCompile(`(?m)^  ([a-z0-9-]+):\n`).FindAllStringSubmatch(text[strings.Index(text, "\njobs:\n"):], -1) {
			job := workflowsJob(t, text, m[1])
			first := !strings.Contains(job, "    needs:") || strings.Contains(job, "    needs: "+planner[name]+"\n")
			if first && m[1] != "gate" {
				assertEqual(t, m[1], planner[name], name+": this job waits for nothing")
			}
		}
	}
	assertEqual(t, cigate.Gated["codeql.yml"], []string{"schedule"})
}

// A scan (#9282) goes behind every other run: with room for all of it it starts, small as it is it waits
// while the runners are full or a pull request's run is still left waiting, and once it has waited
// `MaxWaitScan` it starts whatever they hold.
func TestCigate_AScanGoesBehindEveryOtherRun(t *testing.T) {
	scan := func(w *cigateWorld, minutes int) {
		w.waitingIn(9, "codeql.yml", "schedule", minutes)
		w.sized(9, 5)
	}
	full := func(w *cigateWorld, busy int) {
		w.running("bot-night.yml", "workflow_dispatch", 1)
		for range busy {
			w.onRunner(1, "work")
		}
	}
	w := newLiveCigateWorld(t)
	scan(w, 0)
	full(w, 52) // all five of its jobs fit under 57
	assertIn(t, "started 1 of 1 waiting run(s) (codeql run 9 on branch-9, 5 job(s))", cigate.Tick(w.ctx))
	assertEqual(t, w.approved(), []string{"9"})

	w = newLiveCigateWorld(t)
	scan(w, 119)
	full(w, 53)
	assertIn(t, "started 0 of 1 waiting run(s); 1 wait for room", cigate.Tick(w.ctx))

	w = newLiveCigateWorld(t)
	scan(w, 120)
	full(w, 60)
	assertIn(t, "started 1 of 1 waiting run(s)", cigate.Tick(w.ctx))

	// A pull request's large run goes first, and while another is left waiting the scan does too.
	w = newLiveCigateWorld(t)
	scan(w, 100)
	full(w, 45)
	for i := range 2 {
		w.waiting(2+i, "pull_request", 5-i)
		w.sized(2+i, 45)
	}
	cigate.Tick(w.ctx) // 45, then 12 asked for by the first: 57, and no room for the second
	assertEqual(t, w.approved(), []string{"2"})

	// The pull request's done with, the scan starts behind it.
	w = newLiveCigateWorld(t)
	scan(w, 0)
	w.waiting(2, "pull_request", 0)
	w.sized(2, 45)
	cigate.Tick(w.ctx)
	assertEqual(t, w.approved(), []string{"2", "9"})
}

// A run going holds what it has on GitHub's runners and a share of what it has yet to ask for
// (#148, 2026-12-11): its jobs `in_progress` or `queued` there, and `AheadPercent` of its size past
// the jobs GitHub made after its `gate` job opened (all of it for a merge-queue build's). A skipped
// job and one made before the gate (`changes`) are not of its size; a job on the bot's own machines
// or waiting in an environment holds no hosted runner; a pull request's run whose `changes` has not
// ended waits for the gate and holds what it has on runners; and a run holds one at least.
func TestCigate_ARunGoingHoldsWhatItHasOnRunnersAndAShareOfWhatItHasYetToAskFor(t *testing.T) {
	patch(t, &cigate.AheadPercent, 50)
	patch(t, &cigate.QueuePercent, 100)
	patch(t, &cigate.StartPercent, 50)
	at := func(minute int) string { return clock.ISO(testsupport.Day.Add(time.Duration(minute) * time.Minute)) }
	job := func(name, status, conclusion string, minute int) *pyjson.Object {
		return pyjson.New("name", name, "status", status, "conclusion", conclusion, "started_at", at(minute))
	}
	pull := pyjson.New("workflow", "ci.yml", "event", "pull_request")
	queue := pyjson.New("workflow", "ci.yml", "event", "merge_group")
	jobs := []*pyjson.Object{
		job("what the change touches", "completed", "success", 0),
		job("runner gate (30 jobs)", "completed", "success", 10),
		job("rust (base build)", "completed", "success", 10),
		job("web (wasm module)", "completed", "failure", 11),
		job("web (left out)", "completed", "skipped", 11),
		job("rust (build tests tools)", "in_progress", "", 11),
	}
	assertEqual(t, cigate.Holds(pull, 30, jobs), 1+14) // 27 to ask for, half rounded up
	assertEqual(t, cigate.Holds(queue, 30, jobs), 1+27)
	assertEqual(t, cigate.Holds(pull, 2, jobs), 1)
	unopened := []*pyjson.Object{pyjson.New("name", "runner gate (30 jobs)", "status", "queued")}
	assertEqual(t, cigate.Holds(pull, 30, unopened), 1+15)
	assertEqual(t, cigate.Holds(queue, 17, nil), 17)
	assertEqual(t, cigate.Holds(pull, 50, nil), 1)
	changes := []*pyjson.Object{pyjson.New("name", "what the change touches", "status", "in_progress",
		"labels", []any{"ubuntu-latest"})}
	assertEqual(t, cigate.Holds(pull, 50, changes), 1)
	assertEqual(t, cigate.OnRunner(pyjson.New("status", "queued", "labels", []any{"ubuntu-latest"})), true)
	assertEqual(t, cigate.OnRunner(pyjson.New("status", "in_progress", "labels", []any{"night-vm-claude"})), false)
	assertEqual(t, cigate.OnRunner(pyjson.New("status", "waiting", "labels", []any{"ubuntu-latest"})), false)
	assertEqual(t, cigate.OnRunner(pyjson.New("status", "completed", "labels", []any{"ubuntu-latest"})), false)
	assertEqual(t, cigate.Ask(30), 15)
	assertEqual(t, cigate.Ask(1), 1)
	// The gate counts it so: a pull request's run with 22 of its 30 jobs done holds 4.
	w := newCigateWorld(t)
	w.running("ci.yml", "pull_request", 3)
	done := []*pyjson.Object{job("runner gate (30 jobs)", "completed", "success", 10)}
	for range 22 {
		done = append(done, job("rust (a test group)", "completed", "success", 12))
	}
	w.gh.Jobs["3"] = done
	going, read := cigate.Read(w.ctx)
	assertEqual(t, []any{read, going.Jobs, going.Rung}, []any{true, 4, [4]int{0, 0, 4, 0}})
}

// The other workflows' runs hold the hosted runners their jobs are on or queued for: the status loop,
// gather, a bot's run (but its jobs on the bot's own machines); a queued run of theirs asks for one,
// and one GitHub has left so, unchanged, for `DeadAfter` holds the jobs it has queued (none when it
// has no job); a run whose jobs cannot be read holds one.
func TestCigate_TheOtherWorkflowsRunsHoldTheHostedRunnersTheyAreOn(t *testing.T) {
	w := newCigateWorld(t)
	w.running("bot-status.yml", "schedule", 1)
	w.onRunner(1, "refresh")
	w.running("gather.yml", "schedule", 2)
	w.onRunner(2, "part 1", "part 2")
	w.gh.Jobs["2"] = append(w.gh.Jobs["2"], pyjson.New("name", "part 3", "status", "completed",
		"labels", []any{"ubuntu-latest"}))
	w.running("bot-night.yml", "workflow_dispatch", 3)
	w.gh.Jobs["3"] = []*pyjson.Object{pyjson.New("name", "work", "status", "in_progress", "labels", []any{"night-vm-claude"})}
	w.queued("triage.yml", "issues", 4, 5)
	w.gh.Runs.Set("6", pyjson.New("id", 6, "workflow", "triage.yml", "status", "queued", "event", "issues",
		"created_at", clock.ISO(testsupport.Day.Add(-2*cigate.DeadAfter)),
		"updated_at", clock.ISO(testsupport.Day.Add(-2*cigate.DeadAfter))))
	w.gh.Runs.Set("8", w.gh.Runs.Obj("6").Copy().Set("id", 8))
	w.gh.Jobs["8"] = []*pyjson.Object{pyjson.New("name", "sweep", "status", "queued", "labels", []any{"ubuntu-latest"})}
	w.running("voice.yml", "push", 7)
	w.gh.Patch.ListJobs = func(runID any, cached bool) []*pyjson.Object {
		if fmt.Sprint(runID) == "7" {
			panic(&herr.GitHubError{Msg: "server error", Status: 502})
		}
		return w.gh.Own().ListJobs(runID, cached)
	}
	others, seen := cigate.Others(w.ctx)
	assertEqual(t, []any{others, seen}, []any{1 + 2 + 0 + 2 + 0 + 1 + 1, true})
}

// The gate's shares are those measured on 2026-12-11 (`AheadPercent`, `QueuePercent`,
// `StartPercent`): green pull request runs held at most 52% to 57% of their jobs at once and started
// 25% to 30% of them in their first 90 seconds past the gate. At 50% of what a run had yet to ask
// for, all of a merge-queue build's and half of a starting run, the gate read 45 of 57 runners with
// 34 busy, and the oldest waiting run, overdue, asked for 18 of 12 left and held every later pull
// request's back: one ran at a time. At these shares the same pool reads 35, and two more start,
// each while half of its 9 fits: about 56 of the 60 busy once they have.
func TestCigate_TheSharesAreThoseMeasuredOn20261211(t *testing.T) {
	assertEqual(t, []int{cigate.AheadPercent, cigate.QueuePercent, cigate.StartPercent}, []int{10, 25, 25})
	w := newLiveCigateWorld(t)
	gate := clock.ISO(testsupport.Day.Add(-10 * time.Minute))
	run := func(id int, event string, size, done, busy int) {
		w.running("ci.yml", event, id)
		jobs := []*pyjson.Object{pyjson.New("name", fmt.Sprintf("runner gate (%d jobs)", size), "status", "completed",
			"conclusion", "success", "started_at", gate)}
		for range done {
			jobs = append(jobs, pyjson.New("name", "a piece", "status", "completed", "conclusion", "success",
				"started_at", gate))
		}
		for range busy {
			jobs = append(jobs, pyjson.New("name", "a piece", "status", "in_progress", "started_at", gate,
				"labels", []any{"ubuntu-latest"}))
		}
		w.gh.Jobs[fmt.Sprint(id)] = jobs
	}
	run(1, "merge_group", 22, 9, 5)    // 5 on runners, 8 to ask for: 5 + 2
	run(2, "pull_request", 19, 10, 11) // 11, none to ask for
	run(3, "push", 50, 53, 1)          // 1
	w.running("bot-night.yml", "workflow_dispatch", 10)
	for range 16 { // the bots' `work`, gather's parts, mutants and the status loop
		w.onRunner(10, "work")
	}
	going, _ := cigate.Read(w.ctx)
	assertEqual(t, []int{going.Jobs, going.Others, going.Held()}, []int{7 + 11 + 1, 16, 35})
	for i, size := range []int{36, 36, 43, 19, 11} { // every one overdue, the oldest first
		w.waiting(20+i, "pull_request", 300-i)
		w.sized(20+i, size)
	}
	note := cigate.Tick(w.ctx)
	assertEqual(t, w.approved(), []string{"20", "21"}) // 9 each: 44, 53; then 11 more, half of it past
	assertIn(t, "3 wait for room (53 of 57 runner(s) held or promised)", note)
}
