package events

// No model run for a CI failure that `main` has too (#6048). When CI is red on a bot pull request,
// a CI fix is queued (`fixCI`); but when the same job is red on `main` with the same failing step,
// the pull request is not what is broken and no change to it can help (#5945: 52 changed lines of
// docs took 11 runs and 17 hours while `main` was red). So, before a CI fix is queued:
//
//  1. `MainJobs` reads `main`'s newest finished CI run and the merge queue's newest finished build,
//     and takes each job's verdict from the newer of the two that ran it. When every job that failed
//     on the pull request's run failed there too, at the same step, the pull request is held
//     (`holdForMain`): `bot:main-red` (a label of its own: `bot:waiting` is an item held for a
//     subscription), its record's `main_red`, one comment naming the red run on `main`, no CI fix
//     queued, no strike and no model run.
//  2. The sweep lifts the hold (`LiftMainHolds`) once those jobs are no longer red on `main`, and
//     runs the pull request again with no commit before any fix is considered, once a head
//     (`main_red_rerun`): a hold on its own head's CI runs that run's failed jobs again
//     (`rerun-failed-jobs`); a hold on a merge queue build, which cannot be run again, puts the
//     pull request back in the merge queue (`requeueHeld`), which builds it on `main` as it is now.
//     Red again, that run's CI event queues the fix as any.
//  3. The status issue lists the held pull requests under "`main` is red: N pull requests wait".
//  4. While `main` is red the one item that still gets its CI fix is the fix for `main` itself
//     (`IsMainFix`): a pull request that closes a workflow's red-run alert (`CI: …`, `titles.LEFT_ALONE`).
//
// This run with no commit is not one of `ci_reruns` (#2948), and the two do not share a count.
// `ci_reruns` (1 a head) is the re-run a CI fix's model run asks for when the failing check passed
// locally; this one (1 a head, the record's `main_red_rerun`) the harness decides with no model,
// because `main` changed under the pull request. A head held for `main` and then fixed may so run
// again with no commit twice, once for each reason, and never more.

import (
	"fmt"
	"slices"
	"strconv"
	"strings"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/queue"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/state"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/threads"
)

// MainRunsRead is how many of `main`'s newest finished runs (every workflow) and of the merge
// queue's are read to find the newest of CI's.
var MainRunsRead = 30

// MainFixPrefix starts the title of a workflow's red-run alert (`CI: daily super run failed`), whose
// pull request is the fix for `main` and is never held for it.
var MainFixPrefix = "CI: "

// JobFailed is the conclusions of a job that failed on its own; a cancelled or skipped one says
// nothing about what is broken.
var JobFailed = []string{"failure", "timed_out"}

// MainJob is one job's newest verdict on `main`: its conclusion, the step it failed at, and the run.
type MainJob struct {
	Conclusion string
	Step       string
	Run        *pyjson.Object
}

// Red is whether the job failed on `main` at `step`.
func (j MainJob) Red(step string) bool {
	return j.Run != nil && py.In(j.Conclusion, JobFailed...) && j.Step == step
}

// FailedStep is the name of the first step a job failed at, or "".
func FailedStep(job *pyjson.Object) string {
	for _, step := range pyjson.Objs(job.GetOr("steps", []any{})) {
		if py.In(step.Get("conclusion"), JobFailed...) {
			return py.OrStr(step.Get("name"), "")
		}
	}
	return ""
}

// newestCI is the newest finished CI run of `runs`, or nil. A merge queue build of pull request `own`
// is left out: it is that pull request's own run, not `main`'s.
func newestCI(ctx *hctx.Context, runs []*pyjson.Object, own int) *pyjson.Object {
	var best *pyjson.Object
	mine := fmt.Sprintf("/pr-%d-", own)
	for _, run := range runs {
		if !py.In(run.Get("name"), CIWorkflows(ctx)...) || run.Get("status") != "completed" ||
			(own != 0 && strings.Contains(py.OrStr(run.Get("head_branch"), ""), mine)) {
			continue
		}
		if best == nil || py.OrStr(run.Get("created_at"), "") > py.OrStr(best.Get("created_at"), "") {
			best = run
		}
	}
	return best
}

// MainJobs is each CI job's newest verdict on `main`, by name: from `main`'s newest finished CI run
// and the merge queue's newest finished build (`main` with pull requests on top), the newer of the
// two in which the job ran (a skipped job did not). The merge queue's builds of pull request `own`
// are left out (0: none). Unreadable runs give no verdict.
func MainJobs(ctx *hctx.Context, own int) map[string]MainJob {
	out := map[string]MainJob{}
	herr.Catch[*herr.GitHubError](func() {
		var found []*pyjson.Object
		if run := newestCI(ctx, ctx.GH.ListBranchRuns(ctx.Cfg.DefaultBranch, "push", "completed", MainRunsRead), own); run != nil {
			found = append(found, run)
		}
		if run := newestCI(ctx, ctx.GH.ListBranchRuns("", "merge_group", "completed", MainRunsRead), own); run != nil {
			found = append(found, run)
		}
		// Oldest first, so the newer run's verdict on a job replaces the older's.
		slices.SortFunc(found, func(a, b *pyjson.Object) int {
			return strings.Compare(py.OrStr(a.Get("created_at"), ""), py.OrStr(b.Get("created_at"), ""))
		})
		for _, run := range found {
			for _, job := range ctx.GH.ListJobs(run.Get("id"), false) {
				conclusion := py.OrStr(job.Get("conclusion"), "")
				if job.Get("status") != "completed" || conclusion == "skipped" || conclusion == "" {
					continue
				}
				out[py.OrStr(job.Get("name"), "")] = MainJob{Conclusion: conclusion, Step: FailedStep(job), Run: run}
			}
		}
	})
	return out
}

// IsMainFix is whether bot pull request `pull` is the fix for `main` itself (#6048, part 4): it
// closes a workflow's red-run alert, titled `CI: …`.
func IsMainFix(ctx *hctx.Context, pull *pyjson.Object) bool {
	issue := threads.LinkedIssue(pull)
	if issue == nil || *issue == 0 {
		return false
	}
	title := ""
	herr.Catch[*herr.GitHubError](func() { title = py.OrStr(ctx.GH.GetIssue(*issue).Get("title"), "") })
	return strings.HasPrefix(title, MainFixPrefix)
}

func runLink(run *pyjson.Object) string {
	if run.Truthy("html_url") {
		return fmt.Sprintf("[run %s](%s)", py.Str(run.Get("id")), py.Str(run.Get("html_url")))
	}
	return "run " + py.Str(run.Get("id"))
}

// holdForMain holds bot pull request `number` instead of queueing its CI fix when every job that
// failed on its red run `run` is red on `main` at the same step (#6048). Returns the note of what it
// did, or "" when the fix goes ahead. One already held for this run is left as it is, unread: the
// sweep's replay of its red run (`failedCI`) costs no lookup, and the hold is lifted by the sweep
// (`LiftMainHolds`).
func holdForMain(ctx *hctx.Context, number int, pull *pyjson.Object, names map[string]bool,
	record *pyjson.Object, run *pyjson.Object, sha string, failed string, early, onHead bool) string {
	if held := queue.MainRedOf(record); held != nil && held.Str("sha") == sha &&
		pyjson.Equal(held.Get("pr_run"), run.Get("id")) {
		return fmt.Sprintf("#%d: held while `main` is red on %s", number, strings.Join(pyjson.Strings(held.Get("jobs")), ", "))
	}
	if rerun := rerunOf(record, sha); rerun != nil && pyjson.Equal(rerun.Get("run"), run.Get("id")) &&
		attemptOf(run) <= py.MustInt(py.Or(rerun.Get("attempt"), 1)) {
		// The attempt the lift already ran again (`LiftMainHolds`), read before the new one started.
		if rerun.Truthy("requeued") {
			return fmt.Sprintf("#%d: back in the merge queue now that `%s` is green", number, ctx.Cfg.DefaultBranch)
		}
		return fmt.Sprintf("#%d: its failed jobs run again now that `%s` is green", number, ctx.Cfg.DefaultBranch)
	}
	var jobs []*pyjson.Object
	if _, bad := herr.Catch[*herr.GitHubError](func() { jobs = ctx.GH.ListJobs(run.Get("id"), false) }); bad {
		return ""
	}
	var red []string
	var steps []string
	var mainRun *pyjson.Object
	var main map[string]MainJob
	for _, job := range jobs {
		if !py.In(job.Get("conclusion"), JobFailed...) {
			continue
		}
		if main == nil {
			main = MainJobs(ctx, number)
		}
		name, step := py.OrStr(job.Get("name"), ""), FailedStep(job)
		verdict, ok := main[name]
		if !ok || !verdict.Red(step) {
			return "" // a job red here and not on `main`: the pull request's own, so its fix goes ahead
		}
		red, steps = append(red, name), append(steps, step)
		if mainRun == nil || py.OrStr(verdict.Run.Get("created_at"), "") > py.OrStr(mainRun.Get("created_at"), "") {
			mainRun = verdict.Run
		}
	}
	if len(red) == 0 || IsMainFix(ctx, pull) {
		return ""
	}
	entry := pyjson.New("jobs", red, "steps", steps, "sha", sha, "pr_run", run.Get("id"), "pr_attempt", attemptOf(run),
		"pr_run_url", run.Get("html_url"), "main_run", mainRun.Get("id"), "main_run_url", mainRun.Get("html_url"),
		"on_head", onHead, "early", early, "failed", failed, "since", clock.ISO(ctx.Now()))
	ctx.Store.Update(func(s *pyjson.Object) any {
		state.Item(s, number).Set(queue.MainRedKey, entry)
		return nil
	}, fmt.Sprintf("hold #%d: main is red", number))
	queue.SetMainRed(ctx, number, names, true)
	ticked := make([]string, len(red))
	for i, name := range red {
		ticked[i] = fmt.Sprintf("`%s` (at `%s`)", name, steps[i])
	}
	again := "I run this pull request's failed jobs again once, and only if they are still red do I queue a fix"
	if !onHead {
		again = "I put this pull request back in the merge queue once, and only if its build there is red again do I queue a fix"
	}
	ctx.GH.CreateComment(number, fmt.Sprintf("⏸️ **Held: `%s` is red too.** %s ([run](%s)) on %s, and the same "+
		"job%s failed at the same step on `%s` (%s), so no change here can turn %s green. I queue no CI fix "+
		"and start no model run for it (`%s`). Once %s green on `%s`, %s.", ctx.Cfg.DefaultBranch, failed,
		py.Str(run.Get("html_url")), strings.Join(ticked, ", "), plural(len(red)), ctx.Cfg.DefaultBranch,
		runLink(mainRun), them(len(red)), config.LabelMainRed, goes(len(red)), ctx.Cfg.DefaultBranch, again))
	return fmt.Sprintf("#%d: held, not fixed: `%s` is red on %s too", number, ctx.Cfg.DefaultBranch, strings.Join(red, ", "))
}

func plural(n int) string {
	if n == 1 {
		return ""
	}
	return "s"
}

func them(n int) string {
	if n == 1 {
		return "it"
	}
	return "them"
}

func goes(n int) string {
	if n == 1 {
		return "it goes"
	}
	return "they go"
}

// LiftMainHolds lifts each hold for a red `main` (#6048) that no longer stands: the pull request
// closed or moved to a new head (that head's CI speaks for itself), or every held job is no longer
// red on `main` at its step. A lifted hold runs the pull request again with no commit before any
// fix, once a head (`main_red_rerun`): one on the pull request's own head runs its failed jobs
// again, and one on a merge queue build goes back in the merge queue (`requeueHeld`). Runs in the
// sweep. Returns what it did.
func LiftMainHolds(ctx *hctx.Context) []string {
	numbers := queue.MainRedHolds(ctx.Store.Load())
	if len(numbers) == 0 {
		return nil
	}
	var notes []string
	for _, number := range numbers {
		if exc := herr.Try(func() {
			if note := liftMainHold(ctx, number, MainJobs(ctx, number)); note != "" {
				notes = append(notes, note)
			}
		}); exc != nil {
			notes = append(notes, fmt.Sprintf("#%d: could not check its hold for a red `%s` (%s)", number,
				ctx.Cfg.DefaultBranch, py.SliceTo(herr.Str(exc), 200)))
		}
	}
	return notes
}

func liftMainHold(ctx *hctx.Context, number int, main map[string]MainJob) string {
	record := ctx.Store.Load().Obj("items").Obj(strconv.Itoa(number))
	held := queue.MainRedOf(record)
	if held == nil {
		return ""
	}
	pull := ctx.GH.GetPull(number)
	names := queue.LabelNames(pull)
	sha := held.Str("sha")
	if pull.Get("state") != "open" || !pyjson.Equal(pull.Obj("head").Get("sha"), sha) {
		dropMainHold(ctx, number, names, nil)
		return fmt.Sprintf("#%d: closed or at a new head, so no longer held for a red `%s`", number, ctx.Cfg.DefaultBranch)
	}
	steps := pyjson.Strings(held.Get("steps"))
	for i, job := range pyjson.Strings(held.Get("jobs")) {
		step := ""
		if i < len(steps) {
			step = steps[i]
		}
		if main[job].Red(step) {
			return "" // still red on `main`: it waits
		}
	}
	if !held.Truthy("on_head") {
		if rerunOf(record, sha) == nil && requeueHeld(ctx, number, pull, names, record, held) {
			return fmt.Sprintf("#%d: `%s` is green again, so it went back in the merge queue", number, ctx.Cfg.DefaultBranch)
		}
		// Back in the queue once already, or held some other way: its fix goes ahead, as a build the
		// queue took out gets (`queueFix`, which leaves a held one alone).
		dropMainHold(ctx, number, names, nil)
		return queueFix(ctx, number, ctx.GH.GetPull(number), ctx.GH.GetRun(held.Get("pr_run")), py.OrStr(held.Get("failed"), "CI failed"), held.Truthy("early"))
	}
	if rerunOf(record, sha) != nil {
		// Ran again once already: its fix goes ahead now, as a red head's does.
		dropMainHold(ctx, number, names, nil)
		pull = ctx.GH.GetPull(number)
		return fixCI(ctx, number, pull, queue.LabelNames(pull), ctx.Store.Load().Obj("items").Obj(strconv.Itoa(number)),
			ctx.GH.GetRun(held.Get("pr_run")), sha, py.OrStr(held.Get("failed"), "CI failed"), held.Truthy("early"), true)
	}
	ctx.GH.RerunFailedJobs(held.Get("pr_run"))
	dropMainHold(ctx, number, names, pyjson.New("sha", sha, "run", held.Get("pr_run"), "attempt", held.Get("pr_attempt")))
	ctx.GH.CreateComment(number, fmt.Sprintf("▶️ **No longer held**: %s %s no longer red on `%s`, so I ran "+
		"this pull request's failed jobs again (%s). If they are still red, I queue a CI fix then.",
		strings.Join(tickedNames(pyjson.Strings(held.Get("jobs"))), ", "), isAre(len(pyjson.Strings(held.Get("jobs")))),
		ctx.Cfg.DefaultBranch, runLink(pyjson.New("id", held.Get("pr_run"), "html_url", held.Get("pr_run_url")))))
	return fmt.Sprintf("#%d: `%s` is green again, so it re-ran its failed jobs", number, ctx.Cfg.DefaultBranch)
}

// requeueHeld puts pull request `number`, held on a merge queue build that failed while `main` was
// red, back in `main`'s merge queue now that `main` is green (#6048): a queue build cannot be run
// again, and the queue builds the pull request on `main` as it is now, with no commit and no model.
// Only a head the reviews cleared, that merges cleanly and that nothing else holds (as `queueFix`
// and `queue.RequeueCleared` ask); false when it did not, and the caller queues the fix. A new
// build that is red too comes back through `OnQueueCI`.
func requeueHeld(ctx *hctx.Context, number int, pull *pyjson.Object, names map[string]bool,
	record *pyjson.Object, held *pyjson.Object) bool {
	sha, node := held.Str("sha"), py.OrStr(pull.Get("node_id"), "")
	if node == "" || pull.Get("mergeable_state") == "dirty" || !pyjson.Equal(queue.Cleared(record).Get("sha"), sha) ||
		intersects(names, config.LabelBlocked, config.LabelRevise, config.LabelReady, config.LabelPersonMerges) ||
		config.IsLive(names) || queue.IsHuman(names) || record.Truthy("stop_requested") ||
		queue.ArchivedOf(record) != nil {
		return false
	}
	if _, refused := herr.Catch[*herr.GitHubError](func() {
		ctx.GH.EnableAutoMerge(node, ctx.Cfg.MergeMethod, sha, queue.MergeTitle(pull, ctx.Cfg.MergeMethod))
	}); refused {
		return false
	}
	queue.Merging(ctx, number, names)
	dropMainHold(ctx, number, names, pyjson.New("sha", sha, "run", held.Get("pr_run"), "attempt", held.Get("pr_attempt"),
		"requeued", true))
	jobs := pyjson.Strings(held.Get("jobs"))
	ctx.GH.CreateComment(number, fmt.Sprintf("▶️ **No longer held**: %s %s no longer red on `%s`, so I put this "+
		"pull request back in the merge queue, which builds it on `%s` as it is now, with no commit. If that "+
		"build is red, I queue a CI fix then.", strings.Join(tickedNames(jobs), ", "), isAre(len(jobs)),
		ctx.Cfg.DefaultBranch, ctx.Cfg.DefaultBranch))
	return true
}

// rerunOf is the record's note of what the lift ran again on head `sha` with no commit: the head, the
// run and the attempt that was red, and `requeued` for a merge queue build (`main_red_rerun`), or nil.
func rerunOf(record *pyjson.Object, sha string) *pyjson.Object {
	rerun, ok := record.Get(queue.MainRedRerunKey).(*pyjson.Object)
	if !ok || rerun == nil || rerun.Str("sha") != sha {
		return nil
	}
	return rerun
}

// dropMainHold clears the record's hold and takes `bot:main-red` off; `rerun`, when given, is the
// note of what the lift ran again (`rerunOf`).
func dropMainHold(ctx *hctx.Context, number int, names map[string]bool, rerun *pyjson.Object) {
	ctx.Store.Update(func(s *pyjson.Object) any {
		record := state.Item(s, number)
		record.Delete(queue.MainRedKey)
		if rerun != nil {
			record.Set(queue.MainRedRerunKey, rerun)
		}
		return nil
	}, fmt.Sprintf("hold #%d lifted: main is green", number))
	queue.SetMainRed(ctx, number, names, false)
}

func tickedNames(names []string) []string {
	out := make([]string, len(names))
	for i, n := range names {
		out[i] = "`" + n + "`"
	}
	return out
}

func isAre(n int) string {
	if n == 1 {
		return "is"
	}
	return "are"
}
