// Package stepup is bot/harness/stepup.py.
//
// An item's own failures, and what three of them lead to (#317 parts 4 and 8).
//
// A strike is a run that failed for the item's own sake: a run that failed, a build or revision its
// reviewer would not approve, a review run that rejected its head, CI still red after its fixes, a
// run that died. Infra, a usage pause, a halt or a stop is no strike. Strikes count on the issue (a
// bot pull request's count on the issue it closes), and nothing a person asks resets them: only a
// head that meets the review rule and is green in CI (`ClearIfGreen`, from the sweep), a merge, an
// escalation or a block does.
//
// At `config.StepUpAfter` (3) strikes the item is escalated (#8718): its difficulty stands, a strong
// model is consulted at `config.ConsultEffort` on why it failed and plans it anew, and a strong model
// builds that plan at `config.EscalatedEffort`, from `main` rather than on the pull request that
// failed (`Rebuild`): #141, #203 and #214 were revised for days, a weak builder committing conflict
// markers each time, until a person closed them. If that build fails too, the item is blocked for a
// person. An item with nothing to plan (a pull request that closes no issue, a split) goes straight to
// its try at the higher effort.
//
// `/harness rebuild` rebuilds at once, at the same difficulty.
package stepup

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

var StrikeLog int = 10

// EscalatedWhyChars is how much of an item's failures its escalation records.
const EscalatedWhyChars = 1000

func stateItem(s *pyjson.Object, number int) *pyjson.Object { return state.Item(s, number) }

func recordOf(s *pyjson.Object, number int) *pyjson.Object {
	if record := s.Obj("items").Obj(strconv.Itoa(number)); record != nil {
		return record
	}
	return pyjson.New()
}

func numberOf(thread *pyjson.Object) int {
	v, ok := thread.Lookup("number")
	if !ok {
		panic(fmt.Errorf("KeyError: 'number'"))
	}
	return py.MustInt(py.Or(v, 0))
}

func threadsOf(target int, pr *int) []int {
	members := []int{target}
	if pr != nil && *pr != 0 {
		members = append(members, *pr)
	}
	var table [8]int
	var used [8]bool
	for _, x := range members {
		i, perturb := uint(x)&7, uint(x)
		for used[i] && table[i] != x {
			perturb >>= 5
			i = (i*5 + 1 + perturb) & 7
		}
		table[i], used[i] = x, true
	}
	var order []int
	for i, taken := range used {
		if taken {
			order = append(order, table[i])
		}
	}
	return order
}

func Try(action func()) {
	herr.Catch[*herr.GitHubError](action)
}

// Pair is `(the thread strikes count on, its open bot pull request or nil)` for an issue or a pull
// request: a bot pull request's issue (its record's `issue`, else the one it says it closes), or
// the pull request itself when it closes none.
func Pair(ctx *hctx.Context, number int) (int, *int) {
	thread := ctx.GH.GetIssue(number)
	if !thread.Has("pull_request") {
		pull := queue.OpenPullForBranch(ctx, queue.BranchForIssue(number))
		if pull.Len() > 0 {
			n := numberOf(pull)
			return number, &n
		}
		return number, nil
	}
	record := recordOf(ctx.Store.Load(), number)
	issue := py.MustInt(py.Or(record.Get("issue"), 0))
	if issue == 0 {
		if linked := threads.LinkedIssue(thread); linked != nil {
			issue = *linked
		}
	}
	var openPR *int
	if thread.Get("state") == "open" {
		openPR = &number
	}
	if issue == 0 {
		issue = number
	}
	return issue, openPR
}

func lastN(xs []any, n int) []any {
	if n >= len(xs) {
		return xs
	}
	return xs[len(xs)-n:]
}

// consulting is: an escalated item whose new plan is not written yet.
func consulting(record *pyjson.Object) bool {
	return queue.EscalatedOf(record).Truthy("consult") && !record.Truthy("planned_at")
}

// Strike counts one failure of the item's own. At `config.StepUpAfter` it escalates the item, and at
// `config.EscalatedStrikes` more it blocks it, and returns true: the caller's own ending (a block, a requeue)
// is then replaced by it. A consult that failed before it wrote its plan is no strike: nothing was built from
// it, and the caller's own count of failures in a row ends those.
func Strike(ctx *hctx.Context, number int, why string, link string /* = "" */) bool {
	target, pr := Pair(ctx, number)
	if consulting(recordOf(ctx.Store.Load(), target)) {
		return false
	}

	change := func(s *pyjson.Object) any {
		entry := stateItem(s, target)
		entry.Set("strikes", py.MustInt(py.Or(entry.Get("strikes"), 0))+1)
		log := append(slices.Clone(pyjson.List(entry.Get("strike_log"))), py.SliceTo(why, 200))
		entry.Set("strike_log", slices.Clone(lastN(log, StrikeLog)))
		return nil
	}
	s := ctx.Store.Update(change, fmt.Sprintf("strike #%d", target))
	entry := stateItem(s, target)
	count := py.MustInt(py.Or(entry.Get("strikes"), 0))
	escalated := queue.EscalatedOf(entry) != nil
	limit := config.StepUpAfter
	if escalated {
		limit = config.EscalatedStrikes
	}
	if count < limit {
		return false
	}
	var reasons []string
	for _, r := range lastN(pyjson.List(entry.Get("strike_log")), count) {
		reasons = append(reasons, py.OrStr(r, ""))
	}
	if escalated {
		Block(ctx, target, pr, reasons, link)
	} else {
		Escalate(ctx, target, pr, reasons, link)
	}
	return true
}

// reset ends an item's strikes and its escalation.
func reset(entry *pyjson.Object) {
	entry.Set("strikes", 0).Set("strike_log", []any{})
	entry.Pop(queue.EscalatedKey)
}

func Clear(ctx *hctx.Context, number int) {
	target, _ := Pair(ctx, number)
	ctx.Store.Update(func(s *pyjson.Object) any {
		reset(stateItem(s, target))
		return nil
	}, fmt.Sprintf("strikes #%d cleared", target))
}

func Green(ctx *hctx.Context, sha string) bool {
	wanted := ctx.Cfg.RequiredChecks
	if len(wanted) == 0 || sha == "" {
		return false
	}
	passed := map[string]bool{}
	for _, run := range ctx.GH.CheckRuns(sha) {
		if c := run.Get("conclusion"); c == "success" || c == "neutral" || c == "skipped" {
			passed[py.Str(run.Get("name"))] = true
		}
	}
	for _, name := range wanted {
		if !passed[name] {
			return false
		}
	}
	return true
}

// ClearIfGreen: a bot pull request's head that met the review rule (its record's `cleared`) and is
// green in CI ends its item's strikes (#316) and its escalation; a person's request never does. Returns whether it
// cleared.
func ClearIfGreen(ctx *hctx.Context, pr int, head string) bool {
	record := recordOf(ctx.Store.Load(), pr)
	cleared := record.Obj("cleared")
	if head == "" || cleared.Get("sha") != head {
		return false
	}
	target, _ := Pair(ctx, pr)
	item := recordOf(ctx.Store.Load(), target)
	if py.MustInt(py.Or(item.Get("strikes"), 0)) == 0 && queue.EscalatedOf(item) == nil {
		return false
	}
	if !Green(ctx, head) {
		return false
	}
	Clear(ctx, pr)
	return true
}

func reasonsText(reasons []string) string {
	var kept []string
	for _, r := range reasons {
		if r != "" && !slices.Contains(kept, r) {
			kept = append(kept, r)
		}
	}
	if len(kept) == 0 {
		return "no reason recorded"
	}
	return strings.Join(kept, "; ")
}

func linked(link string) string {
	if link == "" {
		return ""
	}
	return fmt.Sprintf(" (%s)", link)
}

// Block hands `target`, whose escalated build failed too, to a person: `blocked` on it and its open pull
// request, which does not merge. Its strikes and its escalation end here, so a person's requeue starts anew.
// Returns what it did, in words.
func Block(ctx *hctx.Context, target int, pr *int, reasons []string, link string /* = "" */) string {
	consulted := queue.EscalatedOf(recordOf(ctx.Store.Load(), target)).Truthy("consult")
	ctx.Store.Update(func(s *pyjson.Object) any {
		reset(stateItem(s, target))
		return nil
	}, fmt.Sprintf("block #%d", target))
	for _, number := range threadsOf(target, pr) {
		Try(func() {
			names := queue.LabelNames(ctx.GH.GetIssue(number))
			queue.SetStateLabel(ctx, number, names, config.LabelBlocked)
		})
	}
	if pr != nil && *pr != 0 {
		Try(func() {
			pull := ctx.GH.GetPull(*pr)
			if pull.Truthy("auto_merge") && pull.Truthy("node_id") {
				ctx.GH.DisableAutoMerge(py.Str(pull.Get("node_id")))
			}
			queue.NotMerging(ctx, *pr, queue.LabelNames(pull))
		})
	}
	tried := fmt.Sprintf("a try at `%s` effort", config.EscalatedEffort)
	if consulted {
		tried = fmt.Sprintf("a consult at `%s` effort and a build of its plan at `%s`", config.ConsultEffort,
			config.EscalatedEffort)
	}
	Try(func() {
		ctx.GH.CreateComment(target, fmt.Sprintf("This failed again%s: %s. That was after %d failures and then %s, "+
			"so it needs a person. Split it, or write what to do differently into it, then `%s build` (or `%s rebuild` on its "+
			"pull request) tries again.", linked(link), reasonsText(reasons), config.StepUpAfter, tried,
			config.Slash, config.Slash))
	})
	return fmt.Sprintf("blocked #%d", target)
}

// Escalate gives `target` a consult and a harder build (#8718): it records the escalation, drops the plan that
// failed, and builds it again (`Rebuild` its open pull request). Its difficulty label is left as it is.
// Returns what it did, in words.
func Escalate(ctx *hctx.Context, target int, pr *int, reasons []string, link string /* = "" */) string {
	thread := ctx.GH.GetIssue(target)
	labels := queue.LabelNames(thread)
	isPull := thread.Has("pull_request")
	consult := !isPull && queue.ModeOf(labels) == ""
	why := reasonsText(reasons)
	now := clock.ISO(ctx.Now())
	ctx.Store.Update(func(s *pyjson.Object) any {
		entry := stateItem(s, target)
		reset(entry)
		entry.Set(queue.EscalatedKey, pyjson.New("at", now, "why", py.SliceTo(why, EscalatedWhyChars),
			"consult", consult))
		if consult {
			// The plan that failed is no plan to build from: the consult reads it and writes its own.
			for _, key := range []string{"planned_at", "planned_by", "planned_by_id", "planned_tier",
				"planned_model", queue.BuildNextKey} {
				entry.Pop(key)
			}
			if kind := entry.Obj("handoff").Get("kind"); kind == "plan" || kind == "draft" {
				entry.Pop("handoff")
			}
		}
		return nil
	}, fmt.Sprintf("escalate #%d", target))
	said := fmt.Sprintf("This failed %d times%s: %s. Its difficulty stays. ", config.StepUpAfter, linked(link), why)
	if consult {
		said += fmt.Sprintf("A %s model now looks into why at `%s` effort and plans it anew, and a %s model builds "+
			"that plan at `%s`; if that fails too, it is blocked for a person", config.EscalatedTier,
			config.ConsultEffort, config.EscalatedTier, config.EscalatedEffort)
	} else {
		said += fmt.Sprintf("A %s model now tries it at `%s` effort; if that fails too, it is blocked for a person",
			config.EscalatedTier, config.EscalatedEffort)
	}
	if pr != nil && *pr != 0 && target != *pr {
		Rebuild(ctx, target, *pr, fmt.Sprintf("it failed %d times (%s), so it is planned anew", config.StepUpAfter,
			why), said)
		return fmt.Sprintf("escalated #%d and rebuilt #%d", target, *pr)
	}
	queued := config.LabelBuild
	if isPull {
		queued = config.LabelRevise // it closes no issue: it is revised again
	}
	Try(func() {
		queue.SetStateLabel(ctx, target, queue.LabelNames(ctx.GH.GetIssue(target)), queued)
	})
	if !isPull {
		ctx.Store.Update(func(s *pyjson.Object) any {
			stateItem(s, target).Set("kind", "build").Set("queued_at", now).Set("failures", 0).
				Set("interruptions", 0).Set("died", 0)
			return nil
		}, fmt.Sprintf("requeue #%d", target))
	}
	Try(func() { ctx.GH.CreateComment(target, said+". It is queued again.") })
	return fmt.Sprintf("escalated #%d", target)
}

// Rebuild closes bot pull request `pr`, keeps its branch as `bot/old/issue-<n>-<date>`, and queues
// `issue` to build again from `main`, its plan and last findings kept for the new build (#317
// part 4). Returns the line for the comment.
func Rebuild(ctx *hctx.Context, issue int, pr int, why string, said string /* = "" */) string {
	pull := ctx.GH.GetPull(pr)
	head := pull.Obj("head")
	branch, sha := py.OrStr(head.Get("ref"), ""), py.OrStr(head.Get("sha"), "")
	ctx.Store.Update(func(s *pyjson.Object) any {
		stateItem(s, pr).Set("rebuilt", true)
		return nil
	}, fmt.Sprintf("rebuild #%d", pr))
	if pull.Get("state") == "open" {
		if pull.Truthy("auto_merge") && pull.Truthy("node_id") {
			Try(func() { ctx.GH.DisableAutoMerge(py.Str(pull.Get("node_id"))) })
		}
		Try(func() { queue.SetStateLabel(ctx, pr, queue.LabelNames(pull), "") })
		Try(func() { queue.NotMerging(ctx, pr, queue.LabelNames(pull)) })
		Try(func() { ctx.GH.UpdatePull(pr, pyjson.New("state", "closed")) })
	}
	old := ""
	if branch == queue.BranchForIssue(issue) && sha != "" {
		old = fmt.Sprintf("%sold/issue-%d-%s", config.BranchPrefix, issue,
			ctx.Now().Format("20060102-1504"))
		if _, ok := herr.Catch[*herr.GitHubError](func() {
			ctx.GH.CreateBranch(old, sha)
			ctx.GH.DeleteBranch(branch)
		}); ok {
			old = ""
		}
	}
	Try(func() { ctx.GH.DeleteBranch(queue.WipBranch(pr)) })
	now := clock.ISO(ctx.Now())

	change := func(s *pyjson.Object) any {
		entry := stateItem(s, issue)
		// The pull request's last findings are what killed it: the new build starts from them.
		findings := stateItem(s, pr).Get("last_findings")
		if !pyjson.Truthy(findings) {
			findings = entry.Get("last_findings")
		}
		for _, key := range []string{"pr", "handoff", "wip"} {
			entry.Pop(key)
		}
		entry.Set("kind", "build").Set("queued_at", now).Set("failures", 0).Set("interruptions", 0).
			Set("died", 0).Set("strikes", 0).Set("strike_log", []any{}).Set("stop_requested", false).
			Set("previous_pr", pr).Set("previous_branch", old).Set("previous_why", py.SliceTo(why, 500)).
			Set("last_findings", append([]any{}, pyjson.List(findings)...)).
			Set("verdict_rounds", 0).Set("round_tier", "").Set("audit_tier", "")
		stateItem(s, pr).Pop("wip")
		return nil
	}
	ctx.Store.Update(change, fmt.Sprintf("rebuild #%d", issue))
	labels := queue.LabelNames(ctx.GH.GetIssue(issue))
	if labelPROpen := config.LabelPROpen; labels[labelPROpen] {
		Try(func() { ctx.GH.RemoveLabel(issue, labelPROpen) })
	}
	Try(func() {
		queue.SetStateLabel(ctx, issue, queue.LabelNames(ctx.GH.GetIssue(issue)), config.LabelBuild)
	})
	kept := ""
	if old != "" {
		kept = fmt.Sprintf(" Its branch is kept as `%s`.", old)
	}
	Try(func() {
		ctx.GH.CreateComment(pr, fmt.Sprintf("Closed to build #%d again from `main`: %s.%s", issue, why, kept))
	})
	lead := ""
	if said != "" {
		lead = said + ". "
	}
	line := fmt.Sprintf("%s#%d is closed and #%d is queued to build again from `main`.%s The "+
		"new build is told what went wrong with it.", lead, pr, issue, kept)
	Try(func() { ctx.GH.CreateComment(issue, line) })
	return line
}

// RebuildRequest is `/harness rebuild` on a bot pull request or its issue: rebuild at once, at the
// same difficulty. Returns the reply.
func RebuildRequest(ctx *hctx.Context, number int, by string) string {
	thread := ctx.GH.GetIssue(number)
	if queue.IsHuman(queue.LabelNames(thread)) {
		return queue.HumanReply(number, queue.LabelNames(thread))
	}
	slash := config.Slash
	var issue, pr int
	if thread.Has("pull_request") {
		if !queue.LabelNames(thread)[config.LabelPR] {
			return fmt.Sprintf("#%d is not a pull request I opened, so I will not close it.", number)
		}
		issue, _ = Pair(ctx, number)
		if issue == number {
			return fmt.Sprintf("#%d closes no issue, so there is nothing to build again from `main`.", number)
		}
		pr = number
	} else {
		issue = number
		found := queue.OpenPullForBranch(ctx, queue.BranchForIssue(number))
		if found.Len() == 0 {
			return fmt.Sprintf("#%d has no open pull request of mine to rebuild; `%s build` "+
				"queues it.", number, slash)
		}
		pr = numberOf(found)
	}
	Rebuild(ctx, issue, pr, fmt.Sprintf("@%s asked for it (`%s rebuild`)", by, slash), "")
	return fmt.Sprintf("Closed #%d and queued #%d to build again from `main`.", pr, issue)
}
