package deliver

// A run that read its code scanning alert twice as a false positive (#10608, `work.Worker.falsePositive`).
// This job holds no token that may dismiss an alert: it keeps the verdict on the state branch, stops the bot's
// work on the item and starts `code-alerts.yml`, which dismisses the alert and closes the issue
// (`internal/alerts`).

import (
	"fmt"
	"strings"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/alerts"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/queue"
	statemod "github.com/Jlore-Studios/JackiOh/bot/go/internal/state"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/threads"
)

// falsePositive delivers that run's verdict on thread `number`, the alert's issue or the bot's pull request
// for it. A verdict that does not count goes to people.
func (x *Deliverer) falsePositive(number int) {
	issue := x.alertIssue(number)
	x.dropOwnReview(number)
	if x.Record(number).Truthy("pending_request") || x.Record(issue).Truthy("pending_request") {
		// Somebody wrote while it read: a run answers them first, and reads the alert again.
		target := number
		if !x.Record(number).Truthy("pending_request") {
			target = issue
		}
		queue.SetStateLabel(x.Ctx, number, x.Labels(number), "")
		x.log(fmt.Sprintf("#%d: a comment arrived while its alert was read, so the verdict is not kept", target))
		x.settle(target)
		return
	}
	verdict, why := x.alertVerdict(issue)
	if verdict == nil {
		x.Result.Set("status", "blocked")
		x.Result.Set("human_required", true)
		what := "build this"
		if number != issue {
			what = "revise this"
		}
		x.NeedsPerson(number, "Its code scanning alert looks like a false positive, and I may not dismiss it: "+why+
			". Read it in Security -> Code scanning, then fix it, or dismiss it there with a reason: its issue closes "+
			"by itself once the alert is closed.", what, "", "")
		return
	}
	queue.SetStateLabel(x.Ctx, number, x.Labels(number), "")
	entry, linked, _ := x.archiveWork(number, x.GH.GetIssue(number), "its alert is a false positive")
	x.Ctx.Store.Update(func(s *pyjson.Object) any {
		queue.Archive(s, number, linked, entry)
		statemod.Item(s, issue).Set(alerts.VerdictKey, verdict)
		return nil
	}, fmt.Sprintf("#%d's alert is a false positive", issue))
	reads := pyjson.Objs(verdict.Get("reads"))
	x.GH.CreateComment(issue, fmt.Sprintf("Its alert was read twice (%s), each read apart from the other: %s, then "+
		"%s. Both found a false positive, so nothing in the code changes. A job with no model in it dismisses the "+
		"alert next, and this closes once it is dismissed.", x.link(), reads[0].Str("who"), reads[1].Str("who")))
	if failed := x.try(func() {
		x.Ctx.Act().DispatchWorkflow(alerts.Workflow, x.Cfg.DefaultBranch, map[string]string{})
	}); failed != "" {
		x.log("its hourly schedule starts " + alerts.Workflow + " instead")
	}
	x.log(fmt.Sprintf("#%d: its alert is a false positive by two reads; %s dismisses it", issue, alerts.Workflow))
}

// alertIssue is the issue whose alert thread `number`'s run read: itself, or the one the bot's pull request is
// for.
func (x *Deliverer) alertIssue(number int) int {
	thread := x.GH.GetIssue(number)
	if !thread.Has("pull_request") {
		return number
	}
	if linked := py.MustInt(py.Or(x.Record(number).Get("issue"), 0)); linked != 0 {
		return linked
	}
	if linked := threads.LinkedIssue(x.GH.GetPull(number)); linked != nil {
		return *linked
	}
	return number
}

// alertVerdict is the record `code-alerts.yml` acts on, or nil and why the run's verdict does not count. The
// alert is the one the workflow's own issue names, whatever the model job's result says, and each reader is
// one of this run's subscription's models, whose tier the pool gives.
func (x *Deliverer) alertVerdict(issue int) (*pyjson.Object, string) {
	thread := x.GH.GetIssue(issue)
	said := x.Result.Obj("alert")
	number := alerts.Number(thread)
	switch {
	case thread.Get("state") != "open":
		return nil, "its issue is closed"
	case number == 0 || said.Int("number") != number:
		return nil, "the alert it read is not the one its issue names"
	case queue.IsHuman(queue.LabelNames(thread)):
		return nil, "its issue is people's"
	case alerts.Reopened(x.GH, x.Cfg.Repo, issue):
		return nil, "somebody reopened its issue, so the decision is a person's"
	}
	reads := []any{}
	for _, read := range pyjson.Objs(said.Get("reads")) {
		model := strings.TrimSpace(py.OrStr(read.Get("model"), ""))
		if seat := x.Cfg.Pool.Seat(x.Provider.ID, model); model != "" && seat != nil {
			reads = append(reads, pyjson.New("who", fmt.Sprintf("`%s` (%s) on `%s`", seat.Model, seat.Tier,
				x.Provider.ID), "tier", seat.Tier))
		}
	}
	if len(reads) != 2 {
		return nil, "it does not name its two readers"
	}
	return pyjson.New("alert", number, "at", clock.ISO(x.Ctx.Now()), "reads", reads, "run", x.Cfg.RunURL()), ""
}
