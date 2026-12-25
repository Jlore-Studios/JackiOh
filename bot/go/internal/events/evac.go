package events

// Evacuating the merge queue (2026-11-07): a pull request whose merge-queue build failed a
// required job of its own leaves the queue at once, not when the build's slowest job ends.
//
// GitHub's merge queue (infra/github.json `main-merge-queue`) takes a pull request out only once a
// required check reports red, and each of ci.yml's summary checks (`rust`, `web`, `e2e smoke`,
// `db`) reports only once every job it gathers has ended: a job that failed in a build's third
// minute held the queue, and every pull request behind it, often twenty minutes. So at each tick
// of the runner gate (every 30 seconds in the status loop, `--gate-every`, and every sweep) the
// night bot's process looks at the queue's builds still going. Once a required job
// (`config.RequiredJob`) has failed in the current build of a queued pull request, and the failure
// is that pull request's own, it
//
//  1. takes the pull request out of the queue (`gh.Dequeue`, with the bot's token: the Actions
//     token may not), and goes on only once GitHub says it is out: a build cancelled while its
//     pull request is still queued leaves its summary checks skipped, which count as passing, which
//     is why ci.yml's `queue-cancel-*` wait for the summary job;
//  2. records the build in `ci_stopped` (`markStopped`), so `OnCI` ignores its completed event;
//  3. cancels the rest of the build, which only holds runners now;
//  4. queues the CI fix of a bot pull request as `OnQueueCI` would (`queueFix`), marked
//     `ci_early`, in the same tick, so the housekeeping pass never finds it out of the queue
//     unheld and puts it back (`queue.RequeueCleared`). A person's pull request is told why in a
//     comment. Another bot's (Squishy's) is that bot's: its `OnQueueCI` hears of the cancelled
//     build.
//
// Which build is current, and whose failure it is. The queue builds each pull request on top of
// every one ahead of it, on `gh-readonly-queue/<base>/pr-<n>-<sha>`, <sha> being the commit the
// build stands on: the head of the build ahead of it, or the base branch's own for the first. So
// the current build of each pull request is its newest on that commit; any other was rebuilt
// (ci.yml's `queue-supersede` cancels it) and is never looked at. The name alone does not tell them
// apart: a pull request built again on the same commit gets the same one, and until CI lists that
// build its last is the newest (#9245 went out for an old failure, 2026-12-25). So only a build whose
// own commit is the head of a queue ref now is read. A job that failed in the k-th
// build may have failed for a pull request ahead of it, whose changes that build holds too, and
// then the queue takes that one out and builds the k-th again without it. So a failure is the
// k-th's own only when every build ahead of it has already passed that job (or skipped it, or
// passed whole). The look goes down the queue and stops at the first build with a required job
// red: that pull request goes out when the failure is its own, otherwise the look waits, a tick at
// a time.
//
// A build that ended without passing is left to the queue, which takes its pull request out within
// seconds of a required check reporting red, for `EvacEndedAfter` (a minute). One still queued
// past that waits on a required check that never reported (GitHub dropped the jobs it gathers, or
// the check itself) and would hold every pull request behind it for the whole check timeout
// (`EvacEndedWithin`, 90 minutes, and 240 until #6042; #3505's build of 2026-11-09 ended at 18:15
// and nothing landed until 22:01). The look takes such a pull request out (`unstick`): as a red build's when a
// required job of its own failed, otherwise straight back in at the back of the queue.
//
// A build GitHub never started (it dropped the `merge_group` event: #5789's on 2026-12-07, whose
// ref stood with no CI run while the queue held it and everything behind it) has no run for the
// look to read: it would end the walk down the queue at it, and there may be no red or stuck build
// to start the walk at all (the builds behind it pass). So at every tick the look reads the
// queue's refs (`gh.QueueRefs`, free while unchanged), and the queue's order only when one has no
// run among CI's newest; and a pull request with no current build whose `gh-readonly-queue` ref (the head
// commit the queue made for its build, which it makes only for the entries it builds) has stood
// `EvacUnbuiltAfter`, with no `merge_group` run of that commit at all, goes out and back in the
// same way (`unbuilt`).

import (
	"fmt"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/cigate"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/gh"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/queue"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/state"
)

var EvacRuns = 100

// EvacEndedAfter is how long a build that ended without passing is left to the queue: one still in
// the queue a minute on waits on a check that never reported (the file's comment).
var EvacEndedAfter = time.Minute

// EvacEndedWithin is how long after a build ended the look still reads it: the queue's own check
// timeout (infra/github.json `check_response_timeout_minutes`, #6042).
var EvacEndedWithin = 90 * time.Minute

// EvacUnbuiltAfter is how long a queue entry's `gh-readonly-queue` ref may stand with no CI run of
// it before the look takes its build for one GitHub never started (the file's comment): a build's
// run appears within seconds of its ref.
var EvacUnbuiltAfter = 5 * time.Minute

var evacPassed = []string{"success", "skipped", "neutral"}

// groupBuild is a merge-queue build of pull request `number`, standing on commit `base`, with its
// jobs (read only for a build going) and the required ones red among them.
type groupBuild struct {
	run    *pyjson.Object
	number int
	base   string
	jobs   []*pyjson.Object
	red    []string
}

func (b *groupBuild) going() bool { return !pyjson.Equal(b.run.Get("status"), "completed") }

// stuck is whether this build ended without passing between `EvacEndedAfter` and `EvacEndedWithin`
// before `now` (its `updated_at`): its pull request waits on a required check that never reported.
func (b *groupBuild) stuck(now time.Time) bool {
	if b.going() || pyjson.Equal(b.run.Get("conclusion"), "success") {
		return false
	}
	ended := clock.ParseISOValue(b.run.Get("updated_at"))
	return !ended.IsZero() && now.Sub(ended) >= EvacEndedAfter && now.Sub(ended) < EvacEndedWithin
}

func redRequired(ctx *hctx.Context, jobs []*pyjson.Object) []string {
	var red []string
	for _, job := range jobs {
		name := py.Str(job.Get("name"))
		if pyjson.Equal(job.Get("status"), "completed") && py.In(job.Get("conclusion"), config.CIRed...) &&
			config.RequiredJob(name, ctx.Cfg.RequiredChecks) {
			red = append(red, name)
		}
	}
	return red
}

func (b *groupBuild) passed(name string) bool {
	if !b.going() {
		return pyjson.Equal(b.run.Get("conclusion"), "success")
	}
	for _, job := range b.jobs {
		if pyjson.Equal(job.Get("name"), name) && pyjson.Equal(job.Get("status"), "completed") &&
			py.In(job.Get("conclusion"), evacPassed...) {
			return true
		}
	}
	return false
}

// EvacQueue is the look at the merge queue's builds: the notes of what it did or waits for, nil
// when nothing in the queue is red or stuck. Only the night bot's runner-gate process looks; one
// is enough, and Squishy's sweep skips it as it skips the gate.
func EvacQueue(ctx *hctx.Context) []string {
	if !strings.EqualFold(ctx.Cfg.BotLogin, cigate.Reviewer) {
		return nil
	}
	pattern := regexp.MustCompile("^" + regexp.QuoteMeta(QueueBranch+ctx.Cfg.DefaultBranch) + `/pr-(\d+)-([0-9a-f]+)$`)
	now := ctx.Now()
	var builds []*groupBuild
	look := false
	for _, run := range ctx.GH.ListRuns(cigate.Workflow, "", EvacRuns, true) {
		found := pattern.FindStringSubmatch(py.OrStr(run.Get("head_branch"), ""))
		if found == nil || !pyjson.Equal(run.Get("event"), "merge_group") {
			continue
		}
		b := &groupBuild{run: run, number: py.MustInt(found[1]), base: found[2]}
		if pyjson.Equal(run.Get("status"), "in_progress") {
			b.jobs = ctx.GH.ListJobs(run.Get("id"), true)
			b.red = redRequired(ctx, b.jobs)
		}
		look = look || len(b.red) > 0 || b.stuck(now)
		builds = append(builds, b)
	}
	// A build GitHub never started has no run to make `look` true, and the builds behind it pass.
	// With nothing red or stuck, the queue's order (a GraphQL query) is read only when a queue ref
	// (a conditional request, free while the refs are unchanged) has no run here, and the walk goes
	// on only for a ref old enough to be one: an idle queue, or one whose builds all run, costs
	// nothing.
	if !look && !slices.ContainsFunc(ctx.GH.QueueRefs(ctx.Cfg.DefaultBranch), func(head string) bool {
		return !slices.ContainsFunc(builds, func(b *groupBuild) bool { return pyjson.Equal(b.run.Get("head_sha"), head) })
	}) {
		return nil
	}
	entries := ctx.GH.QueueOrder(ctx.Cfg.DefaultBranch)
	if !look && !slices.ContainsFunc(entries, func(e gh.QueueEntry) bool { return unbuiltAfter(e, now) }) {
		return nil
	}
	// Read after the runs and the order, so a build the queue has replaced by now is not among them.
	refs := ctx.GH.QueueRefs(ctx.Cfg.DefaultBranch)
	builds = slices.DeleteFunc(builds, func(b *groupBuild) bool { return !slices.Contains(refs, py.Str(b.run.Get("head_sha"))) })
	base := ctx.GH.BranchSHA(ctx.Cfg.DefaultBranch)
	var ahead []*groupBuild
	for _, entry := range entries {
		b := currentBuild(builds, entry.Number, base)
		if b == nil {
			if unbuiltAfter(entry, now) && !ranOn(ctx, entry.Head) {
				return unbuilt(ctx, entry.Number, base)
			}
			return nil // not built yet on what is ahead of it: nothing from here on can be read
		}
		if len(b.red) > 0 {
			return evacuate(ctx, b, ahead)
		}
		if !b.going() && !pyjson.Equal(b.run.Get("conclusion"), "success") {
			if b.stuck(now) {
				return unstick(ctx, b, ahead)
			}
			return nil // it ended red or cancelled just now: the queue takes it out itself
		}
		ahead = append(ahead, b)
		base = py.Str(b.run.Get("head_sha"))
	}
	return nil
}

// unbuiltAfter is whether queue entry `e`'s ref has stood `EvacUnbuiltAfter` by `now`.
func unbuiltAfter(e gh.QueueEntry, now time.Time) bool {
	return e.Head != "" && !e.Built.IsZero() && now.Sub(e.Built) >= EvacUnbuiltAfter
}

// ranOn is whether CI has a `merge_group` run of commit `head`: asked of the commit itself, since
// a build still going may have left CI's newest `EvacRuns` on a busy day.
func ranOn(ctx *hctx.Context, head string) bool {
	return slices.ContainsFunc(ctx.GH.RunsForSHA(head, EvacRuns), func(run *pyjson.Object) bool {
		return pyjson.Equal(run.Get("event"), "merge_group")
	})
}

func currentBuild(builds []*groupBuild, number int, base string) *groupBuild {
	var found *groupBuild
	for _, b := range builds {
		if b.number == number && base != "" && b.base == base &&
			(found == nil || py.MustInt(b.run.Get("id")) > py.MustInt(found.run.Get("id"))) {
			found = b
		}
	}
	return found
}

// evacuate takes the pull request of build `b`, red, out of the queue when its failure is its own
// (`ahead`, the current builds ahead of it, all passed one of its red jobs): out, recorded,
// cancelled, then its fix queued or its person told.
func evacuate(ctx *hctx.Context, b *groupBuild, ahead []*groupBuild) []string {
	number := b.number
	runID := py.Str(b.run.Get("id"))
	var own []string
	for _, name := range b.red {
		cleared := true
		for _, a := range ahead {
			cleared = cleared && a.passed(name)
		}
		if cleared {
			own = append(own, name)
		}
	}
	if len(own) == 0 {
		return []string{fmt.Sprintf("#%d: %s red in its queue build (run %s); waiting for the builds ahead "+
			"of it to pass the same, since it holds their changes too", number, ticks(b.red), runID)}
	}
	if Stopped(ctx.Store.Load(), b.run) {
		return nil // stopped already, by another process
	}
	pull := ctx.GH.GetPull(number)
	node := py.OrStr(pull.Get("node_id"), "")
	if node == "" || pull.Get("state") != "open" {
		return nil
	}
	herr.Catch[*herr.GitHubError](func() { ctx.GH.Dequeue(node) }) // out of the queue already
	var queued bool
	if exc, failed := herr.Catch[*herr.GitHubError](func() { queued = ctx.GH.InMergeQueue(node) }); failed {
		return []string{fmt.Sprintf("#%d: %s red in its queue build (run %s), and whether it left the merge "+
			"queue could not be read (%s), so the build goes on and its check takes it out", number, ticks(own),
			runID, py.SliceTo(exc.Error(), 200))}
	}
	if queued {
		return []string{fmt.Sprintf("#%d: %s red in its queue build (run %s), and the merge queue kept it, so "+
			"the build goes on and its check takes it out", number, ticks(own), runID)}
	}
	if !markStopped(ctx, b.run, number) {
		return nil
	}
	// A build that ended (`unstick`) has nothing left to stop: the queue kept its pull request because
	// a required check never reported. Read before the cancel, which ends the build.
	going := b.going()
	did := " and stopped the rest of the build"
	told := "so I took this out of the queue at once and stopped the rest of that build"
	if !going {
		did = ", which kept it after the build ended, waiting on a required check that never reported"
		told = "and the queue kept this in it after the build ended, waiting on a required check that never " +
			"reported, so I took this out"
	} else if exc, failed := herr.Catch[*herr.GitHubError](func() { ctx.Act().CancelRun(b.run.Get("id")) }); failed {
		did = " and could not stop the rest of the build (" + py.SliceTo(exc.Error(), 200) + ")"
	}
	// What failed, on the pull request (#6042): no `queue-cancel-*` job of a build stopped here runs.
	recordQueueBuild(ctx, number, b.run, own)
	note := fmt.Sprintf("#%d: %s red in its queue build (run %s); took it out of the merge queue%s",
		number, ticks(own), runID, did)
	names := queue.LabelNames(pull)
	switch {
	case names[config.LabelPR]:
		failed := fmt.Sprintf("The merge queue's build of `%s` with this on top failed %s, %s",
			ctx.Cfg.DefaultBranch, ticks(own), told)
		fixed := queueFix(ctx, number, pull, b.run, failed, going)
		return []string{note + "; " + strings.TrimPrefix(fixed, fmt.Sprintf("#%d: ", number))}
	case otherBot(names) != "":
		return []string{note + "; " + otherBot(names) + "'s, whose CI event of the build answers it"}
	}
	link := py.OrStr(b.run.Get("html_url"), "")
	ctx.GH.CreateComment(number, fmt.Sprintf("The merge queue's build of `%s` with this on top failed %s "+
		"([run](%s)), %s; the pull requests behind it go on without it. Fix it and queue it again.",
		ctx.Cfg.DefaultBranch, ticks(own), link, told))
	return []string{note + "; told its author"}
}

// unstick is the look at build `b`, ended without passing while the queue still holds its pull
// request (`stuck`), with `ahead` the current builds ahead of it. With a required job of its own
// red it goes out as a red build's does (`evacuate`). With none it goes out and straight back in
// at the back of the queue (`requeue`).
func unstick(ctx *hctx.Context, b *groupBuild, ahead []*groupBuild) []string {
	number := b.number
	runID := py.Str(b.run.Get("id"))
	b.jobs = ctx.GH.ListJobs(b.run.Get("id"), true)
	if b.red = redRequired(ctx, b.jobs); len(b.red) > 0 {
		return evacuate(ctx, b, ahead)
	}
	pull := ctx.GH.GetPull(number)
	if py.OrStr(pull.Get("node_id"), "") == "" || pull.Get("state") != "open" {
		return nil
	}
	ended := fmt.Sprintf("its queue build (run %s) ended %s with no required job red, the queue waiting on a "+
		"required check that never reported", runID, py.OrStr(b.run.Get("conclusion"), "unfinished"))
	return requeue(ctx, pull, ended, fmt.Sprintf("ended ([run](%s)) without a required check reporting",
		py.OrStr(b.run.Get("html_url"), "")))
}

// unbuilt is the look at pull request `number`, whose queue ref has stood `EvacUnbuiltAfter` with
// no CI run of it on `base` (what is ahead of it): GitHub never started its build (it dropped the
// `merge_group` event, as #5789's on 2026-12-07), so no check of it will ever report and the queue
// would hold it, and every pull request behind it, for its whole check timeout. It goes out and
// back in as a build that ended with no required job red does (`unstick`).
func unbuilt(ctx *hctx.Context, number int, base string) []string {
	pull := ctx.GH.GetPull(number)
	if py.OrStr(pull.Get("node_id"), "") == "" || pull.Get("state") != "open" {
		return nil
	}
	why := fmt.Sprintf("its queue build on %s never started, no CI run of it %s after its ref was made",
		py.SliceTo(base, 8), EvacUnbuiltAfter)
	return requeue(ctx, pull, why, "never started (GitHub ran no CI for it)")
}

// requeue takes pull request `pull`, stuck in the queue for `why`, out and straight back in at the
// back of it, once for each commit `main` is at (the item's `requeued` record, which
// `queue.RequeueCleared` keeps too). One that sticks again stays out: the night bot's own goes
// back from the housekeeping pass once `main` moves, and anyone else's is told its build `what`.
func requeue(ctx *hctx.Context, pull *pyjson.Object, why, what string) []string {
	number := py.MustInt(pull.Get("number"))
	node := py.OrStr(pull.Get("node_id"), "")
	herr.Catch[*herr.GitHubError](func() { ctx.GH.Dequeue(node) }) // out of the queue already
	var queued bool
	if exc, failed := herr.Catch[*herr.GitHubError](func() { queued = ctx.GH.InMergeQueue(node) }); failed {
		return []string{fmt.Sprintf("#%d: %s, and whether it left the merge queue could not be read (%s)",
			number, why, py.SliceTo(exc.Error(), 200))}
	}
	if queued {
		return []string{fmt.Sprintf("#%d: %s, and the merge queue kept it", number, why)}
	}
	note := fmt.Sprintf("#%d: %s; took it out of the merge queue", number, why)
	head := py.OrStr(pull.Obj("head").Get("sha"), "")
	main := ctx.GH.BranchSHA(ctx.Cfg.DefaultBranch)
	tried := ctx.Store.Load().Obj("items").Obj(strconv.Itoa(number)).Obj("requeued").Copy()
	if head == "" || main == "" || tried.Get(head) == main {
		if queue.LabelNames(pull)[config.LabelPR] {
			return []string{note + ", and it went back once already at this commit of `main`, so it waits for " +
				"`main` to move, when the housekeeping pass puts it back"}
		}
		ctx.GH.CreateComment(number, fmt.Sprintf("The merge queue's build of `%s` with this on top %s, which "+
			"would have held the queue and every pull request behind it for hours, so I took this out. It went "+
			"back in once already at this commit of `%s` and stuck the same way, so queue it again once you have "+
			"looked.", ctx.Cfg.DefaultBranch, what, ctx.Cfg.DefaultBranch))
		return []string{note + ", and it went back once already at this commit of `main`; told its author"}
	}
	if exc, failed := herr.Catch[*herr.GitHubError](func() {
		ctx.GH.EnableAutoMerge(node, ctx.Cfg.MergeMethod, head, queue.MergeTitle(pull, ctx.Cfg.MergeMethod))
	}); failed {
		return []string{fmt.Sprintf("%s, and could not put it back (%s)", note, py.SliceTo(exc.Error(), 200))}
	}
	tried.Set(head, main)
	ctx.Store.Update(func(s *pyjson.Object) any {
		state.Item(s, number).Set("requeued", tried)
		return nil
	}, fmt.Sprintf("requeue stuck #%d", number))
	return []string{note + " and put it back at the back of it"}
}

func otherBot(names map[string]bool) string {
	for _, other := range config.Others {
		if names[other.LabelPrefix+"pr"] {
			return other.Name
		}
	}
	return ""
}
