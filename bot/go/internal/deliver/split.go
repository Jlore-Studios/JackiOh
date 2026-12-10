package deliver

import (
	"fmt"
	"strings"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/failures"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/issueplan"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/queue"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/redact"
	splitmod "github.com/Jlore-Studios/JackiOh/bot/go/internal/split"
)

// SplitOut is Deliverer._split_out: a split's end: open its sub-issues, or close a tree whose close-out found
// it done. The sub-issues are opened in build order, each with its plan as the **Plan** section of its
// description (which both bots build from without planning again), its type labels as far as the repository
// has them, the parent's priority, its difficulty, and the queue label of whoever builds it: this bot's for
// `split`, the other bot's for `split-bot`. Then they become GitHub sub-issues of the parent, linked by
// "blocked by", and the parent becomes a tree (`squishy:tree`) with a checklist.
func (x *Deliverer) SplitOut(number int) {
	tree := splitmod.FromDict(x.Result.Get("tree"), splitmod.Difficulties)
	mode := py.OrStr(x.Plan.Get("mode"), "split")
	names := x.Labels(number)
	if !tree.OK() {
		x.Result.Set("reason", "the split could not be used: "+strings.Join(tree.Problems, "; "))
		x.Fail(number, "build")
		return
	}
	queue.SetStateLabel(x.Ctx, number, names, "")
	queue.SetMode(x.Ctx, number, names, "")
	if tree.Done {
		if names[config.LabelTree] {
			x.try(func() { x.GH.RemoveLabel(number, config.LabelTree) })
		}
		x.GH.CreateComment(number, fmt.Sprintf("Every sub-issue of this has closed, and its end state "+
			"holds on `main` (%s), so I am closing it.\n\n"+
			"%s", x.link(), tree.Summary))
		x.try(func() {
			x.GH.UpdateIssue(number, pyjson.New("state", "closed", "state_reason", "completed"))
		})
		x.remember(number, pyjson.New("tree_done", clock.ISO(x.Ctx.Now())))
		x.log(fmt.Sprintf("#%d: its tree is done; closed it", number))
		return
	}
	queueLabel, builder := config.LabelBuild, "me"
	if all := config.Others; mode == "split-bot" && len(all) > 0 {
		other := all[0]
		queueLabel = other.LabelPrefix + "build"
		builder = fmt.Sprintf("%s (@%s)", other.Name, other.Login)
	}
	who := fmt.Sprintf("%s (`%s`, %s)", config.Title, x.BuildSeat.Model, x.link())
	repoLabels := map[string]bool{}
	for _, label := range x.GH.ListLabels() {
		repoLabels[py.Str(label.Get("name"))] = true
	}
	var priority []string
	for _, n := range sortedKeys(names) {
		if isPriorityTier(strings.ToLower(n)) {
			priority = append(priority, n)
		}
	}
	type madeIssue struct {
		issue *splitmod.SubIssue
		child int
	}
	var made []madeIssue
	ids := map[string]int{}
	numbers := map[string]int{}
	for _, issue := range splitmod.Ordered(tree.Issues) {
		waits := []int{}
		for _, k := range issue.BlockedBy {
			if n, ok := numbers[k]; ok {
				waits = append(waits, n)
			}
		}
		waits = append(waits, issue.BlockedByIssues...)
		text := splitmod.Body(issue, number, who, waits)
		if issue.Plan != "" {
			text = issueplan.WithPlan(text, redact.Redact(issue.Plan, nil), who, "")
		}
		labels := []string{}
		for _, label := range issue.Labels {
			if repoLabels[label] && !reservedLabel(label) {
				labels = append(labels, label)
			}
		}
		if d := config.AsDifficulty(issue.Difficulty); d != "" { // a retired `easy` is medium (#2748)
			labels = append(labels, "difficulty:"+d)
		}
		labels = append(labels, priority...)
		labels = append(labels, queueLabel)
		var created *pyjson.Object
		if exc, ok := herr.Catch[*herr.GitHubError](func() {
			created = x.GH.CreateIssue(issue.Title, text, labels)
		}); ok {
			x.log(fmt.Sprintf("could not open %s: %s", py.Repr(issue.Key), exc.Error()))
			continue
		}
		numbers[issue.Key] = py.MustInt(py.Or(created.Get("number"), 0))
		ids[issue.Key] = py.MustInt(py.Or(created.Get("id"), 0))
		made = append(made, madeIssue{issue, numbers[issue.Key]})
	}
	for _, m := range made {
		issue, child := m.issue, m.child
		c := ids[issue.Key]
		x.try(func() { x.GH.AddSubIssue(number, c) })
		for _, key := range issue.BlockedBy {
			if b, ok := ids[key]; ok {
				x.try(func() { x.GH.AddBlockedBy(child, b) })
			}
		}
		for _, blocker := range issue.BlockedByIssues {
			x.try(func() { x.GH.AddBlockedBy(child, py.MustInt(py.Or(x.GH.GetIssue(blocker).Get("id"), 0))) })
		}
	}
	if len(made) == 0 {
		x.Result.Set("reason", "none of the sub-issues could be opened")
		x.Fail(number, "build")
		return
	}
	if !x.Labels(number)[config.LabelTree] {
		x.GH.AddLabels(number, []string{config.LabelTree})
	}
	pairs := make([]splitmod.Made, len(made))
	children := make([]int, len(made))
	for i, m := range made {
		pairs[i] = splitmod.Made{Issue: m.issue, Number: m.child}
		children[i] = m.child
	}
	x.GH.CreateComment(number, splitmod.Checklist(number, pairs, builder, tree.Summary, x.link()))
	treeRecord := pyjson.New("mode", mode, "children", pyjson.ListOf(children), "at", clock.ISO(x.Ctx.Now()))
	x.remember(number, pyjson.New("tree", treeRecord, "closeout", false))
	shown := make([]string, len(children))
	for i, c := range children {
		shown[i] = fmt.Sprintf("#%d", c)
	}
	x.log(fmt.Sprintf("#%d: split into %s", number, strings.Join(shown, ", ")))
}

// CyclesCap is Deliverer._cycles_cap: in-run review verdict rounds for this item's difficulty (#725).
func (x *Deliverer) CyclesCap() int {
	return py.MustInt(x.Cfg.MaxReviewCycles.GetOr(py.OrStr(x.Plan.Get("difficulty"), "medium"), 3))
}

func (x *Deliverer) rounds() (int, string) {
	return py.MustInt(py.Or(x.Result.Get("verdict_rounds"), 0)), py.OrStr(x.Result.Get("round_tier"), "")
}

func (x *Deliverer) auditTier() string {
	seats := x.Plan.Obj("seats")
	tier := ""
	if review, ok := seats.Get("review").(*pyjson.Object); ok {
		tier = py.OrStr(review.Get("tier"), "")
	}
	if tier != "" {
		return tier
	}
	return x.Provider.Tier
}

func (x *Deliverer) notApprovedHead() string {
	rounds := pyLen(py.Or(x.Result.Get("cycles"), []any{}))
	limit := x.CyclesCap()
	if failures.Stuck(objList(x.Result.Get("cycles")), limit) {
		return fmt.Sprintf("After all %d rounds the reviewer still had blocking findings", limit)
	}
	reason := py.OrStr(x.Result.Get("reason"), "no reason recorded")
	return fmt.Sprintf("It stopped without an approval after %d of %d round(s): %s", rounds, limit, reason)
}

func (x *Deliverer) whyMd() string {
	return failures.Why(objList(x.Result.Get("cycles")), x.CyclesCap(), py.OrStr(x.Result.Get("reason"), ""))
}

func (x *Deliverer) markStuck(numbers ...int) string {
	if !failures.Stuck(objList(x.Result.Get("cycles")), x.CyclesCap()) {
		return ""
	}
	for _, number := range numbers {
		if number != 0 {
			x.try(func() { x.GH.AddLabels(number, []string{config.LabelStuck}) })
		}
	}
	return fmt.Sprintf("Labelled `%s`: it failed every round, so a person should read the "+
		"above before anyone tries again. ", config.LabelStuck)
}

func (x *Deliverer) unstick(numbers ...int) {
	for _, number := range numbers {
		if number != 0 && x.Labels(number)[config.LabelStuck] {
			x.try(func() { x.GH.RemoveLabel(number, config.LabelStuck) })
		}
	}
}

func (x *Deliverer) inRunVerdicts() int {
	n := 0
	for _, c := range objList(x.Result.Get("cycles")) {
		if review, ok := c.Get("review").(*pyjson.Object); ok {
			if v := review.Get("verdict"); v == "approve" || v == "changes" {
				n++
			}
		}
	}
	return n
}

// unreviewedSaid is what the pull request says of a change no reviewer in the run approved.
func (x *Deliverer) unreviewedSaid() string {
	if verdicts := x.inRunVerdicts(); verdicts != 0 {
		return fmt.Sprintf("Its own reviewer read it %d time(s) in the run and asked for "+
			"changes; the kept work goes to its final audit, which judges it from "+
			"scratch.", verdicts)
	}
	return "No model on its subscription may review it."
}

func (x *Deliverer) createPull(title string, branch string, body string, draft bool) *pyjson.Object {
	var pull *pyjson.Object
	if exc, ok := herr.Catch[*herr.GitHubError](func() {
		pull = x.GH.CreatePull(title, branch, x.Cfg.DefaultBranch, body, draft)
	}); ok {
		existing := x.openPull()
		if exc.Status == 422 && existing != nil {
			x.GH.UpdatePull(py.MustInt(existing.Get("number")), pyjson.New("title", title, "body", body))
			return existing
		}
		herr.Raise(exc)
	}
	return pull
}

func (x *Deliverer) Revise(number int, status string) {
	botPR := x.Plan.Truthy("bot_pr")
	if status == "failed" {
		x.Fail(number, "revise")
		return
	}
	if status == "stopped" {
		queue.SetStateLabel(x.Ctx, number, x.Labels(number), "")
		x.GH.CreateComment(number, "Stopped, as asked. I pushed nothing.")
		return
	}
	if status == "blocked" {
		question := py.Or(x.Result.Get("question"), x.Result.Get("reason"))
		if x.Result.Truthy("human_required") {
			x.holdAutoMerge(0)
			x.NeedsPerson(number, py.OrStr(question, ""), "revise this", "", fmt.Sprintf(
				"`%s revise <notes>` (or `@%s <notes>`) queues the "+
					"rest", config.Slash, x.Cfg.BotLogin))
			return
		}
		x.holdAutoMerge(0)
		x.askDecision(number, "revise", "I need a decision before I can revise this.", "", py.OrStr(question, ""))
		return
	}
	before := x.Record(number)
	started := before.Get("started_at")
	if status == "built" && !botPR {
		status = "not_approved"
	}
	if status != "approved" && status != "built" {
		x.dropWip(number) // nothing of it ships: the next revision starts afresh
		first := x.firstFinding()
		if first == "" {
			first = py.Str(x.Result.Get("reason"))
		}
		if x.strike(number, "a revision was not approved: "+first) {
			return
		}
		queue.SetStateLabel(x.Ctx, number, x.Labels(number), config.LabelBlocked)
		x.holdAutoMerge(0)
		stuck := x.markStuck(number)
		tail := ""
		if stuck != "" {
			tail = "\n\n" + stuck
		}
		x.GH.CreateComment(number, fmt.Sprintf("I pushed nothing from this revision. "+
			"%s (%s).\n\n"+
			"%s\n\n%s", x.notApprovedHead(), x.link(), x.findingsMd(), x.whyMd())+tail)
		rounds, roundTier := x.rounds()
		x.remember(number, pyjson.New("last_findings", py.Or(x.Result.Get("findings"), []any{}),
			"feedback_since", started, "verdict_rounds", rounds, "round_tier", roundTier))
		return
	}
	approved := status == "approved"
	chained := status == "built" && botPR && x.chained()
	pushed, problem := x.publish(approved)
	if problem != "" {
		queue.SetStateLabel(x.Ctx, number, x.Labels(number), config.LabelBlocked)
		x.holdAutoMerge(0)
		x.GH.CreateComment(number, fmt.Sprintf("I could not push the revision (%s): %s.", x.link(), problem))
		return
	}
	x.dropWip(number)
	queue.SetStateLabel(x.Ctx, number, x.Labels(number), "")
	if !pushed && botPR && x.localPassed() {
		x.localPass(number, before) // its failing check passed locally: CI runs again (#2948)
		return
	}
	if approved {
		x.unstick(number)
	}
	report := py.SliceTo(py.OrStr(x.Result.Get("report"), ""), ReportChars)
	rerun := !pushed && x.Record(number).Truthy("ci_run_id")
	onHead := x.Record(number).Truthy("ci_on_head")
	fixed := pyjson.New()
	if pushed && x.Record(number).Get("source") == "ci" {
		fixed.Set("ci_fixed_head", py.OrStr(x.Result.Get("head"), ""))
	}
	rounds, roundTier := x.rounds()
	x.remember(number, pyjson.New("feedback_since", started, "failures", 0, "source", "", "last_findings", []any{},
		"question", "", "verdict_rounds", rounds, "round_tier", roundTier,
		"audit_tier", "").Update(fixed))
	note := ""
	if !pushed && approved {
		note = "\n\nI changed nothing: the reviewer agreed no change was needed."
		switch {
		case rerun && onHead:
			// A CI fix of the head's own CI: run again with no commit while the head has re-runs left (`ci_reruns`,
			// #2948), and a person's once it has none.
			said, ok := x.rerunHead(number, py.OrStr(x.Result.Get("start"), ""), false)
			if !ok {
				x.ciStuck(number, said)
				return
			}
			note += " " + said
		case rerun:
			note += " I asked CI to run the failed jobs again."
			x.rerunCI(number)
		}
	}
	mergeNote := ""
	if botPR {
		pull := x.GH.GetPull(number)
		// The commit the reviewer approved: what was pushed, or with nothing pushed, where the work started. Someone
		// may have pushed meanwhile; that head nobody reviewed.
		reviewed := py.OrStr(x.Result.Get("start"), "")
		if pushed {
			reviewed = py.OrStr(x.Result.Get("head"), "")
		}
		nowHead := x.branchHead(number)
		waiting := x.Record(number).Truthy("pending_request")
		var rule string
		if reviewed != "" && nowHead != "" && reviewed != nowHead {
			x.holdAutoMerge(0)
			rule = x.approved(number, nowHead, !waiting, false, true, nil)
		} else {
			var carry *pyjson.Object
			whyNot := ""
			if pushed {
				carry, whyNot = x.Carry(before, reviewed)
			}
			target := reviewed
			if target == "" {
				target = nowHead
			}
			if chained && !waiting {
				rule = x.handOn(number, target) // its own review run is next (#2748)
			} else if !approved {
				rule = x.awaitReview(number, target, !waiting)
			} else {
				if pull.Truthy("draft") && !waiting {
					x.try(func() { x.GH.MarkReady(py.Str(pull.Get("node_id"))) })
				}
				rule = x.approved(number, target, !waiting, true, true, carry)
			}
			rule = x.carryLine(before, carry, whyNot) + rule
		}
		if !waiting {
			mergeNote = "\n\n" + rule
		}
	}
	var said string
	switch {
	case approved:
		said = x.ReviewSeat.Describe() + " reviewed it adversarially and approved it"
	case chained:
		said = x.checksSaid()
	default:
		said = x.unreviewedSaid()
	}
	done := "done"
	if pushed {
		done = "pushed"
	}
	if built := x.defaultMd(number); built != "" {
		note += "\n\n" + built // nobody answered its question in time (#2986)
	}
	x.GH.CreateComment(number, fmt.Sprintf("Revision %s (%s) on %s; %s%s\n\n%s%s",
		done, x.link(), x.builtOn(), said, note, report, mergeNote))
}
