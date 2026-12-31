package deliver

import (
	"fmt"
	"strconv"
	"strings"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/alerts"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/asks"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/declined"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/human"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/issueplan"
	journalmod "github.com/Jlore-Studios/JackiOh/bot/go/internal/journal"
	planmod "github.com/Jlore-Studios/JackiOh/bot/go/internal/plan"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/providers"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/queue"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/redact"
	statemod "github.com/Jlore-Studios/JackiOh/bot/go/internal/state"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/stepup"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/threads"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/triage"
)

func (x *Deliverer) lateStop(number int, status string) string {
	if status == "failed" || status == "infra" || status == "stopped" {
		return status
	}
	state := x.Ctx.Store.Load()
	record := state.Obj("items").Obj(strconv.Itoa(number))
	started := clock.ParseISO(py.OrStr(record.Get("started_at"), ""))
	stopped := clock.ParseISO(py.OrStr(record.Get("stopped_at"), ""))
	if record.Truthy("stop_requested") && (started.IsZero() || stopped.IsZero() || !stopped.Before(started)) {
		x.Result.Set("status", "stopped")
		x.Result.Set("reason", "stopped by @"+py.Str(record.Get("stopped_by")))
		return "stopped"
	}
	switch status {
	case "approved", "built", "not_approved", "blocked", "close", alerts.Status:
		if state.Truthy("halted") || x.Ctx.RepoHalted() {
			x.Result.Set("status", "interrupted")
			x.Result.Set("interrupt", "halt")
			x.Result.Set("reason", "the bot was halted before this work could be published")
			return "interrupted"
		}
	}
	return status
}

func (x *Deliverer) resultPlan() *pyjson.Object { return x.Result.Obj("plan") }

func (x *Deliverer) hasResultPlan() bool {
	_, ok := x.Result.Get("plan").(*pyjson.Object)
	return ok
}

// ratedOnly is whether the run's planner rated the item above its own seat and stopped there (#6087,
// `work.Worker.ratedOnly`): its result carries a rating and no plan, so nothing is recorded as planned.
func (x *Deliverer) ratedOnly() bool { return x.resultPlan().Truthy("rated_only") }

// readFirst is whether a person asked to read this plan before it is built (`config.LabelPlanFirst`, #6046).
func (x *Deliverer) readFirst(number int) bool { return x.Labels(number)[config.LabelPlanFirst] }

// Item is Deliverer._item.
func (x *Deliverer) Item() {
	number := py.MustInt(x.Plan.Get("number"))
	x.RatingNote = ""
	action := x.Plan.Get("action")
	if x.Result.Get("status") == alerts.Status {
		x.Result.Pop("plan") // nothing is built, so nothing is rated or planned
	}
	if (action == "plan" || action == "build") && x.hasResultPlan() {
		x.RatingNote = x.ApplyRating(number)
	}
	if x.Record(number).Truthy("paused") {
		x.Ctx.Store.Update(func(s *pyjson.Object) any {
			statemod.Item(s, number).Pop("paused")
			return nil
		}, fmt.Sprintf("paused #%d delivered", number))
	}
	if action == "build" && x.hasResultPlan() && !x.ratedOnly() {
		who, tier := x.planner()
		x.remember(number, pyjson.New("planned_at", clock.ISO(x.Ctx.Now()), "planned_by", who,
			"planned_by_id", x.Provider.ID, "planned_tier", tier))
		x.notePlanModel(number, false) // planned in a build's run: its builder's model builds it
		x.planIntoIssue(number, who)
		if x.RatingNote != "" && x.Result.Get("status") != "planned" {
			x.try(func() { x.GH.CreateComment(number, x.RatingNote) })
		}
	}
	x.deliverItem(number)
	x.keepHandoff(number)
	x.keepSession(number) // a Claude run's own session, for its next run there (#2748)
	x.journal(number)
	x.closeAsks(number)
	x.try(func() {
		if said := planmod.DeliverHandoff(x.Ctx, number); said != "" {
			x.log(fmt.Sprintf("#%d: handed off as asked: %s", number, said))
		}
	})
}

func (x *Deliverer) deliverItem(number int) {
	if x.Plan.Get("action") == "review" && x.Plan.Truthy("spot_check") {
		x.SpotCheck(number, x.lateStop(number, py.Str(x.Result.Get("status"))))
		return
	}
	thread := x.GH.GetIssue(number)
	if thread.Get("state") != "open" {
		x.closed(number, thread)
		return
	}
	status := x.lateStop(number, py.Str(x.Result.Get("status")))
	if status == "blocked" && !x.Result.Truthy("human_required") {
		// No run stops on a question (`work.Worker.decideNow`), and nobody would answer it: only what a person
		// alone can do reaches people. A result that says otherwise is a failed run, which goes again.
		status = "failed"
		x.Result.Set("status", status)
		x.Result.Set("reason", "it stopped on a question instead of deciding it")
	}
	if status == alerts.Status {
		x.falsePositive(number)
		return
	}
	action := x.Plan.Get("action")
	if status == "blocked" && action == "review" && !x.ownReviewDelivery() {
		// A final audit that found its alert false, which a second read did not confirm (#10608).
		x.holdAutoMerge(number)
		x.NeedsPerson(number, py.OrStr(x.Result.Get("question"), ""), "revise this", "", "")
		return
	}
	if action == "plan" || (action == "build" && status == "planned") {
		x.planned(number, status)
		return
	}
	if x.ownReviewDelivery() {
		x.OwnReview(number, status) // a change's own review run (#2748, 2026-11-02)
		if status != "infra" && status != "interrupted" && status != "failed" {
			x.settle(number)
		}
		return
	}
	if action == "review" {
		x.SecondReview(number, status)
		if status != "infra" && status != "interrupted" && status != "failed" {
			x.settle(number) // a comment left during the review gets its pass
		}
		return
	}
	kind := "build"
	if action == "revise" {
		kind = "revise"
	}
	if status == "infra" {
		if !x.Result.Truthy("no_result") {
			// A login or CLI that broke mid-run (#317 part 1) leaves the work it had, like a pause does.
			x.keepWork(number, kind)
		}
		x.infra(number, kind, "")
		return
	}
	if status == "interrupted" {
		x.Interrupted(number, kind)
		return
	}
	mode := py.OrStr(x.Plan.Get("mode"), "")
	if status == "split" && strings.HasPrefix(mode, "split") {
		x.SplitOut(number)
		x.settle(number)
		return
	}
	if kind == "revise" {
		x.Revise(number, status)
	} else {
		x.build(number, status)
	}
	x.settle(number)
}

func (x *Deliverer) planned(number int, status string) {
	if status == "infra" {
		x.infra(number, "build", "")
		return
	}
	if status == "stopped" {
		queue.SetStateLabel(x.Ctx, number, x.Labels(number), "")
		x.GH.CreateComment(number, "Stopped, as asked, before any plan was written.")
		return
	}
	if status == "blocked" {
		// Its plan leaves nothing the bot may build (#793): it goes into the description for the person who builds
		// it, and the item to them.
		who, tier := x.planner()
		x.remember(number, pyjson.New("planned_at", clock.ISO(x.Ctx.Now()), "planned_by", who,
			"planned_by_id", x.Provider.ID, "planned_tier", tier))
		x.notePlanModel(number, false) // a person builds it
		placed := x.planIntoIssue(number, who)
		rated := x.RatingNote
		kept := fmt.Sprintf(" Planned on %s (%s)", who, x.link())
		if placed {
			kept += ", and the plan is in this issue's description, under **Plan**."
		} else {
			kept += "."
		}
		if rated != "" {
			kept = " " + rated + kept
		}
		x.NeedsPerson(number, py.OrStr(x.Result.Get("question"), ""), "build this", kept, "")
		return
	}
	if status != "planned" {
		if status == "interrupted" {
			x.requeueLabel(number, "build")
			handoff := x.Result.Obj("handoff")
			kept := ""
			if strings.TrimSpace(py.OrStr(handoff.Get("draft"), "")) != "" {
				kept = " Its draft so far is kept, and the next planning run goes on from it."
			} else if handoff.Truthy("planning") && strings.TrimSpace(py.OrStr(handoff.Get("trail"), "")) != "" {
				kept = " The end of its session is kept for the next planning run."
			}
			x.GH.CreateComment(number, fmt.Sprintf("Planning was cut short (%s): %s.%s It stays queued.",
				x.link(), py.Str(x.Result.Get("reason")), kept))
			return
		}
		x.Fail(number, "build")
		return
	}
	who, tier := x.planner()
	rated := x.RatingNote
	if rated != "" {
		rated += " "
	}
	difficulty := x.Difficulty(number)
	if x.ratedOnly() {
		// It stopped at its rating, which is above its seat (#6087): no plan was written, so none is recorded,
		// and the item waits for a model that may plan it.
		x.requeueLabel(number, "build")
		x.try(func() {
			if !x.Labels(number)[config.LabelNeedsPlan] {
				x.GH.AddLabels(number, []string{config.LabelNeedsPlan})
			}
		})
		x.GH.CreateComment(number, fmt.Sprintf("%sRated on %s (%s), which stopped at the rating and wrote no "+
			"plan: a %s model plans `difficulty:%s` work, so one plans it next; it is queued for that.",
			rated, who, x.link(), config.PlanFloor[difficulty], difficulty))
		return
	}
	x.remember(number, pyjson.New("planned_at", clock.ISO(x.Ctx.Now()), "planned_by", who,
		"planned_by_id", x.Provider.ID, "planned_tier", tier))
	x.notePlanModel(number, true) // its subscription builds it on this model (#2903)
	x.requeueLabel(number, "build")
	var next, kept string
	if x.readFirst(number) && (tier == "" || providers.TierAtLeast(tier, config.PlanFloor[difficulty])) {
		// A person reads this plan before it is built (#6046): no lane is kept for a build that waits on them.
		next = fmt.Sprintf("It is not built yet: it carries `%s`, so a person reads the plan first. Take the "+
			"label off to have it built.", config.LabelPlanFirst)
	} else if tier != "" && !providers.TierAtLeast(tier, config.PlanFloor[difficulty]) {
		next = fmt.Sprintf("A %s model plans `difficulty:%s` work, so one plans it next; it is queued for that.",
			config.PlanFloor[difficulty], difficulty)
	} else if kept = x.keepLane(number, difficulty); kept != "" {
		next = "Cleared and queued to build. " + kept
	} else {
		next = fmt.Sprintf("Cleared and queued to build, on the cheapest model `difficulty:%s` allows.", difficulty)
		if x.Plan.Truthy(queue.EscalatedKey) {
			next = fmt.Sprintf("Cleared and queued to build, on a %s model at `%s` effort.", config.EscalatedTier,
				config.EscalatedEffort)
		}
	}
	if x.planIntoIssue(number, who) {
		x.GH.CreateComment(number, fmt.Sprintf("%sPlanned on %s (%s). The plan is in this issue's "+
			"description, under **Plan**: the builder starts from that section, so edit it there to "+
			"change the plan. %s", rated, who, x.link(), next))
		return
	}
	plan := x.resultPlan()
	text := py.SliceTo(redact.Redact(py.OrStr(plan.Get("text"), ""), nil), issueplan.PlanChars)
	queued := "It is queued to build from this plan, on the cheapest model its difficulty allows."
	if kept != "" {
		queued = "It is queued to build from this plan. " + kept
	}
	x.GH.CreateComment(number, fmt.Sprintf("Planned on %s (%s), but the description could not take "+
		"the plan, so it is here. %s\n\n<details><summary>The plan</summary>\n\n%s\n\n</details>", who,
		x.link(), queued, text))
}

// ApplyRating is Deliverer._apply_rating: label the item with the difficulty its planner rated (#317 part 8),
// and say so: only when no person set one (`queue.rating_source`), and never lower than the bot's own earlier
// rating. A retired `easy` is medium (`config.as_difficulty`).
func (x *Deliverer) ApplyRating(number int) string {
	plan := x.resultPlan()
	rated := plan.Obj("rating")
	labels := x.Labels(number)
	record := x.Record(number)
	if queue.RatingSource(labels, record) == "person" {
		return ""
	}
	if rated.Len() == 0 || config.AsDifficulty(py.Str(rated.Get("difficulty"))) == "" {
		// The planner left its rating line out (a weaker model may): the item routes as medium anyway, so say so on
		// the thread. An earlier rating of the bot's own stands, and a later planner may raise this one.
		if queue.RatingSource(labels, record) == "bot" {
			return ""
		}
		who, tier := x.planner()
		x.setDifficulty(number, "medium", labels)
		x.remember(number, pyjson.New("difficulty_by", pyjson.New(
			"difficulty", "medium", "provider", x.Provider.ID, "tier", tier,
			"at", clock.ISO(x.Ctx.Now()), "why", "the planner gave no rating line")))
		return fmt.Sprintf("%s gave no rating, so it is `difficulty:medium`, which is how an unrated "+
			"item is routed anyway.", who)
	}
	wanted := config.AsDifficulty(py.Str(rated.Get("difficulty")))
	earlier := config.AsDifficulty(py.OrStr(record.Obj("difficulty_by").Get("difficulty"), ""))
	if hasString(config.Difficulties, earlier) && indexOf(config.Difficulties, wanted) < indexOf(config.Difficulties, earlier) {
		wanted = earlier // a rating stands: nobody lowers it
	}
	who, tier := x.planner()
	x.setDifficulty(number, wanted, labels)
	x.remember(number, pyjson.New("difficulty_by", pyjson.New(
		"difficulty", wanted, "provider", x.Provider.ID, "tier", tier, "at", clock.ISO(x.Ctx.Now()),
		"why", py.SliceTo(py.OrStr(rated.Get("why"), ""), 300))))
	why := ""
	if rated.Truthy("why") {
		why = ": " + py.Str(rated.Get("why"))
	}
	given := py.Str(rated.Get("difficulty"))
	said := fmt.Sprintf("Rated `difficulty:%s` by %s%s.", given, who, why)
	if config.AsDifficulty(given) != given {
		said += fmt.Sprintf(" `difficulty:%s` is retired, so it is `difficulty:%s`.", given, wanted)
	} else if given != wanted {
		said += fmt.Sprintf(" It was rated `difficulty:%s` before, and a rating is never lowered.", wanted)
	}
	return said
}

func hasString(xs []string, s string) bool { return indexOf(xs, s) >= 0 }

func indexOf(xs []string, s string) int {
	for i, e := range xs {
		if e == s {
			return i
		}
	}
	return -1
}

func (x *Deliverer) setDifficulty(number int, difficulty string, labels map[string]bool) {
	wanted := "difficulty:" + difficulty
	for _, name := range sortedKeys(labels) {
		if _, ok := config.LabelDifficulty(strings.ToLower(name)); ok && name != wanted {
			x.try(func() { x.GH.RemoveLabel(number, name) })
		}
	}
	if !labels[wanted] {
		x.try(func() { x.GH.AddLabels(number, []string{wanted}) })
	}
}

func (x *Deliverer) planner() (string, string) {
	plan := x.resultPlan()
	seat := plan.Obj("seat")
	planner := x.Cfg.Pool.Seat(x.Provider.ID, py.OrStr(seat.Get("model"), ""))
	if planner == nil {
		return x.Provider.Describe(), py.OrStr(seat.Get("tier"), "")
	}
	return planner.Describe(), planner.Tier
}

func (x *Deliverer) planIntoIssue(number int, who string) bool {
	plan := x.resultPlan()
	text := strings.TrimSpace(redact.Redact(py.OrStr(plan.Get("text"), ""), nil))
	if text == "" {
		return false
	}
	if _, ok := herr.Catch[*herr.GitHubError](func() {
		thread := x.GH.GetIssue(number)
		x.GH.SetIssueBody(number, issueplan.WithPlan(py.OrStr(thread.Get("body"), ""), text, who, x.link()))
	}); ok {
		return false
	}
	labels := x.Labels(number)
	_, tier := x.planner()
	planningOnly := x.Plan.Get("action") == "plan" || x.Result.Get("status") == "planned"
	meets := !planningOnly || tier == "" ||
		providers.TierAtLeast(tier, config.PlanFloor[x.Difficulty(number)])
	herr.Catch[*herr.GitHubError](func() {
		if meets {
			if labels[config.LabelNeedsPlan] {
				x.GH.RemoveLabel(number, config.LabelNeedsPlan)
			}
			if !labels[config.LabelPlanned] {
				x.GH.AddLabels(number, []string{config.LabelPlanned})
			}
		} else if !labels[config.LabelNeedsPlan] {
			x.GH.AddLabels(number, []string{config.LabelNeedsPlan})
		}
	}) // a GitHubError passes: the next plan job's sync puts the labels right
	return true
}

func (x *Deliverer) closed(number int, thread *pyjson.Object) {
	queue.SetStateLabel(x.Ctx, number, queue.LabelNames(thread), "")
	if queue.OwnReviewOf(x.Record(number)) != nil {
		x.dropOwnReview(number)
	}
	if thread.Has("pull_request") {
		x.dropWip(number)
	}
	where := "issue"
	if thread.Has("pull_request") {
		where = "pull request"
	}
	x.GH.CreateComment(number, fmt.Sprintf("This %s was closed while a run was working on it "+
		"(%s), so that run's work was not delivered. Reopen it and ask again (`%s build`) to have "+
		"it done.", where, x.link(), config.Slash))
	x.log(fmt.Sprintf("#%d was closed during the run: nothing delivered", number))
}

func (x *Deliverer) closeAsks(number int) {
	if !x.Record(number).Truthy("taken_asks") {
		return
	}
	status := py.Str(x.Result.Get("status"))
	blocked := x.Labels(number)[config.LabelBlocked]
	again := !blocked && (status == "interrupted" || status == "infra" || status == "failed" || status == "planned")
	var settled []string

	change := func(state *pyjson.Object) any {
		entry := statemod.Item(state, number)
		if again {
			asks.GiveBack(entry)
		} else {
			settled = asks.PopTaken(entry)
		}
		return nil
	}

	x.Ctx.Store.Update(change, fmt.Sprintf("asks #%d", number))
	answered := !blocked && (status == "approved" || status == "built" || status == "reviewed" ||
		status == "split" || status == alerts.Status)
	content := asks.NoAnswer
	if answered {
		content = asks.Done
	}
	asks.React(x.GH, settled, content)
}

// Keep what a run that did not finish the item leaves for the next agent: its notes and the end of its session
// (`work.py`). A planning session cut off before its plan was done leaves its draft (`work.PLAN_DRAFT_FILE`)
// and the end of its session: that handoff is a `draft`, which the next planner goes on from and no builder
// reads (#37).
func (x *Deliverer) keepHandoff(number int) {
	status := py.Str(x.Result.Get("status"))
	handoff, isDict := x.Result.Get("handoff").(*pyjson.Object)
	finished := status == "approved" || status == "reviewed" || status == "split" || status == alerts.Status
	if !finished && !isDict {
		return
	}
	var kept *pyjson.Object
	if !finished && isDict {
		notes := redact.Redact(py.OrStr(handoff.Get("notes"), ""), nil)
		draft := strings.TrimSpace(redact.Redact(py.OrStr(handoff.Get("draft"), ""), nil))
		planned := status == "planned" && !x.ratedOnly() // a run that stopped at its rating left no plan (#6087)
		kind := "work"
		if planned {
			kind = "plan"
		} else if draft != "" || handoff.Truthy("planning") {
			kind = "draft"
		}
		var keptNotes string
		if planned {
			keptNotes = cut(notes, HandoffNotes, true)
		} else {
			keptNotes = journalmod.Compact(notes, HandoffNotes)
		}
		kept = pyjson.New("provider", x.Provider.ID, "family", x.Provider.Family,
			"kind", kind,
			"at", py.OrStr(handoff.Get("at"), ""),
			"reason", py.SliceTo(redact.Redact(py.OrStr(x.Result.Get("reason"), ""), nil), 500),
			"notes", keptNotes,
			"trail", py.SliceFrom(redact.Redact(py.OrStr(handoff.Get("trail"), ""), nil), -HandoffTrail))
		if kind == "draft" && draft != "" {
			kept.Set("draft", cut(draft, issueplan.PlanChars, true))
		}
	}
	change := func(state *pyjson.Object) any {
		entry := statemod.Item(state, number)
		if kept == nil {
			entry.Pop("handoff")
		} else {
			entry.Set("handoff", kept)
		}
		if pr := x.OwnReviewPR; pr != 0 && pr != number && kept != nil {
			statemod.Item(state, pr).Set("handoff", kept.Copy())
		}
		return nil
	}
	x.Ctx.Store.Update(change, fmt.Sprintf("handoff #%d", number))
}

// Append this run to the item's journal on `_bot-journal` (#342): what it was, each step the work job took and
// why, how it ended, and the builder's notes. A record, never a gate: a failure is logged and the delivery
// stands.
func (x *Deliverer) journal(number int) {
	key := journalmod.Key(x.Plan)
	if key == 0 {
		key = number
	}
	var seats []string
	for _, s := range []*providers.Seat{x.BuildSeat, x.ReviewSeat} {
		if s != nil {
			seats = append(seats, fmt.Sprintf("`%s` (%s)", s.Model, s.Tier))
		}
	}
	models := strings.Join(uniqStrings(seats), ", ")
	if models == "" {
		models = x.Provider.CLI
	}
	text := journalmod.Section(x.Result, x.Provider.ID, models, py.OrStr(x.Plan.Get("action"), "?"),
		number, clock.ISO(x.Ctx.Now()), x.Cfg.RunURL())
	if x.Cfg.DryRun {
		x.log(fmt.Sprintf("dry run: would add this run to the journal of #%d", key))
		return
	}
	if err := herr.Try(func() {
		journalmod.Append(x.GH, key, text, pySleep)
		x.log(fmt.Sprintf("added this run to the journal of #%d", key))
	}); err != nil { // the delivery already stands
		x.log(fmt.Sprintf("the journal of #%d could not be written: %s", key, redact.Redact(err.Error(), nil)))
	}
}

func (x *Deliverer) journalLink(number int) string {
	key := journalmod.Key(x.Plan)
	if key == 0 {
		key = number
	}
	return fmt.Sprintf("[journal](%s)", journalmod.URL(x.Cfg.ServerURL, x.Cfg.Repo, key))
}

func (x *Deliverer) Labels(number int) map[string]bool {
	return queue.LabelNames(x.GH.GetIssue(number))
}

func (x *Deliverer) Record(number int) *pyjson.Object {
	return x.Ctx.Store.Load().Obj("items").Obj(strconv.Itoa(number)).Copy()
}

func (x *Deliverer) remember(number int, fields *pyjson.Object) {
	x.Ctx.Store.Update(func(s *pyjson.Object) any {
		statemod.Item(s, number).Update(fields)
		return nil
	}, fmt.Sprintf("deliver #%d", number))
}

func (x *Deliverer) link() string {
	if url := x.Cfg.RunURL(); url != "" {
		return fmt.Sprintf("[run](%s)", url)
	}
	return "the run"
}

func (x *Deliverer) builtOn() string {
	var moves []string
	for _, m := range py.Each(x.Result.Get("switches")) {
		move, ok := m.(*pyjson.Object)
		if !ok {
			continue
		}
		when := "before round 1"
		if move.Truthy("n") {
			when = "after round " + py.Str(move.Get("n"))
		}
		moves = append(moves, fmt.Sprintf("%s it switched to `%s`: %s", when, py.Str(move.Get("to")),
			py.Str(move.Get("why"))))
	}
	text := x.BuildSeat.Describe()
	if len(moves) > 0 {
		text += " (" + strings.Join(moves, "; ") + ")"
	}
	return text
}

func (x *Deliverer) requeueLabel(number int, kind string) {
	label := config.LabelBuild
	if kind == "revise" {
		label = config.LabelRevise
	}
	queue.SetStateLabel(x.Ctx, number, x.Labels(number), label)
}

// A run that could not work. Its subscription is left alone for a while (`providers.INFRA_BACKOFFS`), so the
// item goes to another one. When the model job reported why (its login, its CLI, an install on untouched
// main), that is all. When the job left no result at all (its runner died or timed out), it may be this item
// too: it goes to the back of the queue, and two in a row block it.
func (x *Deliverer) infra(number int, kind string, requeue string /* = None */) {
	reason := py.OrStr(x.Result.Get("reason"), NoResult)
	now := clock.ISO(x.Ctx.Now())
	label := requeue
	if label == "" {
		label = config.LabelBuild
		if kind == "revise" {
			label = config.LabelRevise
		}
	}
	x.noteInfra(reason)
	where := fmt.Sprintf("on `%s`", x.Provider.ID)
	if !x.Result.Truthy("no_result") {
		queue.SetStateLabel(x.Ctx, number, x.Labels(number), label)
		x.GH.CreateComment(number, fmt.Sprintf("The run could not work on this %s (%s): %s\n\nThat is "+
			"not this item's fault; it stays queued, for another subscription meanwhile.", where, x.link(), reason))
		return
	}
	if x.strike(number, "a run died: "+reason) {
		return
	}
	state := x.Ctx.Store.Update(func(s *pyjson.Object) any {
		entry := statemod.Item(s, number)
		entry.Set("died", py.MustInt(statemod.Item(s, number).GetOr("died", 0))+1)
		entry.Set("queued_at", now)
		return nil
	}, fmt.Sprintf("died #%d", number))
	died := py.MustInt(statemod.Item(state, number).GetOr("died", 0))
	if died >= DiedLimit {
		queue.SetStateLabel(x.Ctx, number, x.Labels(number), config.LabelBlocked)
		x.remember(number, pyjson.New("forced", false))
		x.GH.CreateComment(number, fmt.Sprintf("The run working on this died %d times in a row "+
			"(%s), so I stopped trying: %s. It may be too big or too heavy for one run; `%s build` "+
			"tries again.", died, x.link(), reason, config.Slash))
		return
	}
	queue.SetStateLabel(x.Ctx, number, x.Labels(number), label)
	x.GH.CreateComment(number, fmt.Sprintf("The run working on this died %s (%s): %s. It is back in "+
		"the queue, behind the others.", where, x.link(), reason))
}

// noteInfra is a run that could not work, on its subscription's record: it is left alone for a while
// (`providers.INFRA_BACKOFFS`), a person is asked once the streak is long enough (`askAboutInfra`), and no run
// is chained after this one.
func (x *Deliverer) noteInfra(reason string) {
	x.Chain = false
	// A failure that was not the subscription's (an install red on untouched main, a push GitHub refused) backs
	// it off but does not lengthen its streak.
	escalate := !x.Result.Truthy("infra_scope")
	var streak []int
	x.Ctx.Store.Update(func(s *pyjson.Object) any {
		streak = append(streak, providers.NoteInfra(s, x.Provider.ID, reason, x.Ctx.Now(), escalate))
		return nil
	}, "infra "+x.Provider.ID)
	if escalate && len(streak) > 0 {
		x.askAboutInfra(streak[len(streak)-1], reason)
	}
}

// Keep what a run that did not finish made: a build's on its own branch, a revision's on `bot/wip/<pr>` (#317
// part 3), which the next revision starts from (#143 lost 16 Opus runs to a usage cap before this).
func (x *Deliverer) keepWork(number int, kind string) (bool, string) {
	if kind == "build" {
		return x.publish(false)
	}
	return x.publishWip(number)
}

// Push an unfinished revision's bundle to `bot/wip/<pr>`, never to the pull request's branch. The same checks
// as `_publish`, conflict markers aside (a resolution may stop half-way): the head the result names,
// descending from where the work started, the pull request's branch not moved meanwhile, and no forbidden
// path.
func (x *Deliverer) publishWip(number int) (bool, string) {
	name := x.Result.Get("bundle")
	branch := py.OrStr(x.Plan.Get("branch"), "")
	if !pyjson.Truthy(name) || branch == "" {
		return false, ""
	}
	bundle := outPath(x.OutDir, py.Str(name))
	if !isFile(bundle) {
		return false, "the result names a bundle the model job did not upload"
	}
	wip := queue.WipBranch(number)
	defaultBranch := x.Cfg.DefaultBranch
	for _, ref := range []string{defaultBranch, branch, wip} {
		x.fetch(ref, ref == defaultBranch)
	}
	local := "deliver/" + wip
	var head string
	if exc, ok := herr.Catch[*herr.GitError](func() { head = x.Repo.FetchBundle(bundle, branch, local) }); ok {
		return false, "the bundle could not be read: " + exc.Error()
	}
	start := py.OrStr(x.Result.Get("start"), "")
	if head != x.Result.Get("head") || start == "" || x.isAncestor(start, head) != 0 {
		return false, "the bundle does not hold the work the result names"
	}
	remote := x.Repo.Rev("origin/" + branch)
	if remote != "" && remote != start {
		return false, fmt.Sprintf("`%s` moved on GitHub while I worked, so the work was not kept", branch)
	}
	mergedMain := x.Repo.MergeBase("origin/"+defaultBranch, local)
	if len(x.Repo.Unsanctioned(local, []string{start, mergedMain}, x.Cfg.ForbiddenPaths)) > 0 {
		return false, "the work touches paths the bot may not change, so it was not kept"
	}
	if x.Cfg.DryRun {
		x.log(fmt.Sprintf("dry run: would push %s to %s", head, wip))
		return true, ""
	}
	url := x.remoteURL()
	old := x.Repo.Rev("origin/" + wip)
	if exc, ok := herr.Catch[*herr.GitError](func() {
		if old != "" && x.isAncestor(old, head) != 0 {
			x.Repo.Push(url, ":refs/heads/"+wip, x.Cfg.WriteToken(), "")
		}
		x.Repo.Push(url, local+":refs/heads/"+wip, x.Cfg.WriteToken(), "")
	}); ok {
		return false, fmt.Sprintf("keeping the work on `%s` was refused: %s", wip, exc.Error())
	}
	x.remember(number, pyjson.New("wip", pyjson.New("sha", head, "start", start, "at", clock.ISO(x.Ctx.Now()),
		"provider", x.Provider.ID)))
	x.log(fmt.Sprintf("kept the unfinished revision of #%d on %s", number, wip))
	return true, ""
}

func (x *Deliverer) dropWip(number int) {
	if !x.Record(number).Truthy("wip") {
		return
	}
	url := x.remoteURL()
	herr.Catch[*herr.GitError](func() {
		if !x.Cfg.DryRun {
			x.Repo.Push(url, ":refs/heads/"+queue.WipBranch(number), x.Cfg.WriteToken(), "")
		}
	}) // a GitError passes: gone already
	x.Ctx.Store.Update(func(s *pyjson.Object) any {
		statemod.Item(s, number).Pop("wip")
		return nil
	}, fmt.Sprintf("wip #%d done", number))
}

// Whether a cut-off run's kept work moved on: a commit of its own, not a merge of `main`, past `before` (the
// head the last cut-off run kept, `bot/wip/<pr>`), or past where this run started when it did not build on
// that. A revision that resumes from its wip pushes it again every time, so "pushed" alone is no progress.
func (x *Deliverer) progressed(number int, kind string, before string) bool {
	head := py.OrStr(x.Result.Get("head"), "")
	if head == "" {
		return false
	}
	for _, base := range []string{before, py.OrStr(x.Result.Get("start"), "")} {
		if base == "" || x.isAncestor(base, head) != 0 {
			continue
		}
		main := "origin/" + x.Cfg.DefaultBranch
		args := []string{"rev-list", "--no-merges", "--count", head, "^" + base}
		if x.Repo.Rev(main) != "" {
			args = append(args, "^"+main)
		}
		found := x.Repo.Run(false, 600, nil, args...)
		out := found.Stdout
		if out == "" {
			out = "0"
		}
		out = strings.TrimSpace(out)
		return found.Returncode == 0 && out != "" && out != "0"
	}
	return false
}

func (x *Deliverer) Interrupted(number int, kind string) {
	interrupt := py.OrStr(x.Result.Get("interrupt"), "budget")
	reason := x.Result.Get("reason")
	var kept any
	if kind == "revise" {
		kept = x.Record(number).Get("wip")
	}
	before := ""
	if k, ok := kept.(*pyjson.Object); ok {
		before = py.OrStr(k.Get("sha"), "")
	}
	pushed, problem := x.keepWork(number, kind)
	moved := pushed && x.progressed(number, kind, before)
	calls, _ := py.Int(py.Or(x.Result.Get("model_calls"), 0))
	// A cut-off run that made progress is a step of a long job, not a failure; one that made none counts,
	// whatever cut it off, except a halt, the machine's disk, or a run stopped before any model call (#317 part
	// 3), or a usage pause could repeat for ever.
	if (interrupt == "budget" || interrupt == "usage" || interrupt == "died") && calls != 0 {
		count := func(s *pyjson.Object) any {
			entry := statemod.Item(s, number)
			if moved {
				entry.Set("interruptions", 0)
			} else {
				entry.Set("interruptions", py.MustInt(entry.GetOr("interruptions", 0))+1)
			}
			return nil
		}
		state := x.Ctx.Store.Update(count, fmt.Sprintf("interrupted #%d", number))
		countNow := py.MustInt(statemod.Item(state, number).GetOr("interruptions", 0))
		if countNow >= x.Cfg.MaxFailures {
			queue.SetStateLabel(x.Ctx, number, x.Labels(number), config.LabelBlocked)
			x.remember(number, pyjson.New("forced", false))
			x.GH.CreateComment(number, fmt.Sprintf("This was cut off %d runs in a row "+
				"without its work moving on (%s; last: %s), so I stopped. It may be too big for one "+
				"run: split it into smaller issues, or queue it again to keep going.",
				countNow, x.link(), py.Str(reason)))
			return
		}
	}
	x.requeueLabel(number, kind)
	rounds, roundTier := x.rounds()
	// `paused`: the next run goes on from this one's work, on its owner first when it is free, ahead of new work
	// there (#2748, `plan.Pairs`), or held for it while only its 5-hour window keeps it.
	x.remember(number, pyjson.New("last_findings", py.Or(x.Result.Get("findings"), []any{}),
		"verdict_rounds", rounds, "round_tier", roundTier,
		"paused", pyjson.New("at", clock.ISO(x.Ctx.Now()), "provider", x.Provider.ID, "interrupt", interrupt)))
	where := "on the branch"
	if kind == "revise" {
		where = fmt.Sprintf("on `%s`, where the next revision starts", queue.WipBranch(number))
	}
	keptText := ""
	if pushed {
		keptText = fmt.Sprintf(" The work so far is %s.", where)
	}
	tail := ""
	if problem != "" {
		tail = "\n\n" + problem
	}
	x.GH.CreateComment(number, fmt.Sprintf("Paused: %s.%s It stays queued and the next "+
		"run picks it up from its notes and its %s.", py.Str(reason), keptText, x.journalLink(number))+tail)
}

func (x *Deliverer) builderWorked() bool {
	cycles := x.Result.Get("cycles")
	if !pyjson.Truthy(cycles) {
		return true // a result from before rounds were recorded, or a test's
	}
	for _, e := range py.Each(cycles) {
		c, ok := e.(*pyjson.Object)
		if !ok {
			continue
		}
		if c.Obj("builder").Truthy("ok") || c.Obj("builder").Truthy("changed") {
			return true
		}
	}
	return false
}

func (x *Deliverer) strike(number int, why string) bool {
	var struck bool
	if exc, ok := herr.Catch[*herr.GitHubError](func() {
		struck = stepup.Strike(x.Ctx, number, why, x.link())
	}); ok {
		x.log(fmt.Sprintf("could not count a strike on #%d: %s", number, exc.Error()))
		return false
	}
	return struck
}

// Fail is Deliverer._fail: a run that produced nothing usable: requeue it, or block it after too many.
func (x *Deliverer) Fail(number int, kind string) {
	if x.strike(number, "the run failed: "+py.OrStr(x.Result.Get("reason"), "unknown")) {
		return
	}
	state := x.Ctx.Store.Update(func(s *pyjson.Object) any {
		statemod.Item(s, number).Set("failures", py.MustInt(statemod.Item(s, number).GetOr("failures", 0))+1)
		return nil
	}, fmt.Sprintf("failure #%d", number))
	fails := py.MustInt(statemod.Item(state, number).GetOr("failures", 0))
	reason := py.OrStr(x.Result.Get("reason"), "unknown")
	if fails >= x.Cfg.MaxFailures {
		queue.SetStateLabel(x.Ctx, number, x.Labels(number), config.LabelBlocked)
		x.remember(number, pyjson.New("forced", false))
		x.cameToNothing(number, fmt.Sprintf("it failed %d times in a row: %s", fails, reason))
		x.GH.CreateComment(number, fmt.Sprintf("This failed %d times in a row "+
			"(%s), so I stopped trying. Last error: %s"+
			"\n\nFix the cause, then `%s build` (or `revise`) "+
			"queues it again.", fails, x.link(), reason, config.Slash))
	} else {
		x.requeueLabel(number, kind)
		rounds, roundTier := x.rounds()
		x.remember(number, pyjson.New("verdict_rounds", rounds, "round_tier", roundTier))
		x.GH.CreateComment(number, fmt.Sprintf("This run failed (%s): %s\n\nIt "+
			"is back in the queue (attempt %d of %d).", x.link(), reason, fails, x.Cfg.MaxFailures))
	}
}

// NeedsPerson is Deliverer._needs_person: only a person can do it (#793, `human.py`): the bot hands the thread
// over, as a person's `human` would (`triage.hand_to_people`). Its own labels come off (`human.LETS_GO`), it
// unassigns itself and assigns the people, `human required` goes on, and the bot archives its work on the item (#3009, section 2): its open bot pull request
// goes back to a draft with auto-merge off and its queue labels off (the branch is kept), the item's record
// and that pull request's forget it (`queue.Archive`), and one summary names the people and says why it
// stopped, where its work is and what a person must do (`human.Ask`).
func (x *Deliverer) NeedsPerson(number int, question string, what string /* = "build this" */, kept string /* = "" */, again string /* = "" */) {
	thread := x.GH.GetIssue(number)
	handover := &triage.Plan{}
	triage.HandToPeople(handover, thread, x.Cfg.BotLogin)
	remove := []string{}
	for _, name := range sortedKeys(queue.LabelNames(thread)) {
		if human.LetsGo[name] {
			remove = append(remove, name)
		}
	}
	handover.Remove = remove
	for _, done := range triage.Apply(x.GH, number, handover) {
		x.log(fmt.Sprintf("#%d: %s", number, done))
	}
	// Its colour and description first: a label GitHub makes as it is put on is grey and bare (#796's was), and
	// the sweep only creates missing ones (`sweep._labels`).
	x.try(func() {
		spec := pyjson.List(py.Item(config.Labels, config.LabelHumanRequired))
		color, description := py.Str(spec[0]), py.Str(spec[1])
		x.GH.SyncLabel(config.LabelHumanRequired, color, description)
	})
	if !queue.LabelNames(thread)[config.LabelHumanRequired] {
		x.GH.AddLabels(number, []string{config.LabelHumanRequired})
	}
	entry, linked, where := x.archiveWork(number, thread, question)
	body := human.Ask(question, x.Cfg.BotLogin, what, kept, where, again)
	x.GH.CreateComment(number, body)
	if pr := py.MustInt(py.Or(entry.Get("pr"), 0)); pr != 0 && pr != number {
		x.try(func() { x.GH.CreateComment(pr, body) }) // the same summary on its pull request
	}
	x.Ctx.Store.Update(func(s *pyjson.Object) any {
		statemod.Item(s, number).Set("question", question)
		queue.Archive(s, number, linked, entry)
		return nil
	}, fmt.Sprintf("archived #%d", number))
	x.cameToNothing(number, "the bot could not build it: "+question)
	x.log(fmt.Sprintf("#%d needs a person: handed to people, %s, its work archived", number, config.LabelHumanRequired))
}

// archiveWork is the GitHub half of archiving `number`'s work (#3009): its bot pull request (the thread
// itself, or the issue's open one) goes back to a draft, auto-merge off, out of the merge queue and with no
// queue label.
func (x *Deliverer) archiveWork(number int, thread *pyjson.Object, question string) (*pyjson.Object, int, string) {
	entry := pyjson.New("at", clock.ISO(x.Ctx.Now()), "why", py.SliceTo(strings.TrimSpace(question), queue.WhyChars))
	var pull *pyjson.Object
	linked := 0
	if thread.Has("pull_request") {
		pull = x.GH.GetPull(number)
		linked = py.MustInt(py.Or(x.Record(number).Get("issue"), 0))
		if issue := threads.LinkedIssue(pull); linked == 0 && issue != nil && queue.LabelNames(pull)[config.LabelPR] {
			linked = *issue // the bot's pull request's issue, whose record owns the item (`queue.OwnerItem`)
		}
	} else if pull = x.openPull(); pull != nil {
		linked = py.MustInt(py.Or(pull.Get("number"), 0))
	}
	branch := py.OrStr(x.Plan.Get("branch"), "")
	head := ""
	if pull != nil {
		branch = py.OrStr(pull.Obj("head").Get("ref"), branch)
		head = py.OrStr(pull.Obj("head").Get("sha"), "")
	} else if branch != "" {
		if ref := x.branchRef(branch); ref != "" {
			head = x.Repo.Rev(ref)
		} else {
			branch = "" // never pushed: nothing of it is on GitHub
		}
	}
	entry.Update(pyjson.New("branch", branch, "head", head))
	if !thread.Has("pull_request") && linked == 0 {
		entry.Set("pr", nil)
	} else if thread.Has("pull_request") {
		entry.Set("pr", number)
		if linked != 0 {
			entry.Set("issue", linked)
		}
	} else {
		entry.Set("pr", linked)
	}
	var parts []string
	if branch != "" {
		parts = append(parts, fmt.Sprintf("branch `%s`", branch))
	}
	if pr := py.MustInt(py.Or(entry.Get("pr"), 0)); pr != 0 {
		parts = append(parts, fmt.Sprintf("pull request #%d", pr))
	}
	if head != "" {
		parts = append(parts, fmt.Sprintf("its head `%s`", py.SliceTo(head, 12)))
	}
	where := strings.Join(parts, ", ")
	if where != "" {
		where += "."
	}
	if pull != nil && pull.Get("state") == "open" && queue.LabelNames(pull)[config.LabelPR] {
		pr := py.MustInt(py.Or(pull.Get("number"), 0))
		queue.HoldMerge(x.Ctx, pull) // auto-merge off, and out of the merge queue
		if pr != number {
			queue.SetStateLabel(x.Ctx, pr, queue.LabelNames(pull), "")
		}
		drafted := pull.Truthy("draft")
		if !drafted && pull.Truthy("node_id") {
			drafted = x.try(func() { x.GH.MarkDraft(py.Str(pull.Get("node_id"))) }) == ""
		}
		if drafted {
			where += " The pull request is a draft now, with auto-merge off; its branch is kept."
		} else {
			where += " Auto-merge is off on the pull request; its branch is kept (GitHub would not make it a draft)."
		}
	} else if branch != "" {
		where += " Its branch is kept."
	}
	return entry, linked, where
}

// closeUnbuilt closes an issue whose builder found that nothing needs changing (`work.Worker.buildPass`: its
// report's `"status": "close"`, with no change on the branch), with the builder's evidence as the comment.
func (x *Deliverer) closeUnbuilt(number int) {
	queue.SetStateLabel(x.Ctx, number, x.Labels(number), "")
	why := strings.TrimSpace(py.OrStr(x.Result.Get("report"), ""))
	x.GH.CreateComment(number, fmt.Sprintf("Nothing needs changing for this (%s), so I am closing it. Reopen it "+
		"and comment `%s build <what is still wrong>` if that is not so.\n\n%s", x.link(), config.Slash, why))
	x.GH.UpdateIssue(number, pyjson.New("state", "closed", "state_reason", "completed"))
	x.cameToNothing(number, "its builder found that nothing needed changing")
	x.log(fmt.Sprintf("#%d: nothing needed changing; closed it", number))
}

func (x *Deliverer) cameToNothing(number int, why string) {
	if !x.Record(number).Truthy("suggestion") {
		return
	}
	title := py.OrStr(x.GH.GetIssue(number).Get("title"), "")
	x.Ctx.Store.Update(func(s *pyjson.Object) any {
		declined.Note(s, number, title, why, clock.ISO(x.Ctx.Now()))
		return nil
	}, fmt.Sprintf("suggestion #%d came to nothing", number))
}

func (x *Deliverer) settle(number int) {
	status := py.Str(x.Result.Get("status"))
	if status == "failed" {
		return
	}
	seen := pyjson.New()

	change := func(state *pyjson.Object) any {
		entry := statemod.Item(state, number)
		seen.Update(entry)
		entry.Update(pyjson.New("forced", false, "interruptions", 0, "died", 0, "pending_request", false))
		return nil
	}

	x.Ctx.Store.Update(change, fmt.Sprintf("settle #%d", number))
	record := seen
	if !record.Truthy("pending_request") {
		return
	}
	if queue.IsHuman(x.Labels(number)) {
		return // people's now (`human`, or `human required`, #793): a person queues it again
	}
	target := number
	pr := 0
	if status == "approved" {
		pr = py.MustInt(py.Or(record.Get("pr"), 0))
	}
	if x.Plan.Get("action") == "build" && pr != 0 {
		target = pr
		x.Ctx.Store.Update(func(s *pyjson.Object) any {
			asks.Add(statemod.Item(s, pr), asks.PopWaiting(statemod.Item(s, number)))
			return nil
		}, fmt.Sprintf("asks #%d to #%d", number, pr))
	}
	isPR := x.GH.GetIssue(target).Has("pull_request")
	if isPR {
		queue.HoldMerge(x.Ctx, x.GH.GetPull(target))
	}
	label, kind := config.LabelBuild, "build"
	if isPR {
		label, kind = config.LabelRevise, "revise"
	}
	queue.SetStateLabel(x.Ctx, target, x.Labels(target), label)
	x.remember(target, pyjson.New("kind", kind, "queued_at", clock.ISO(x.Ctx.Now()),
		"stop_requested", false, "source", "request"))
	x.GH.CreateComment(target, "A comment arrived while I was working on this, so it is "+
		"queued again to answer it.")
}

func (x *Deliverer) build(number int, status string) {
	if status == "failed" {
		x.Fail(number, "build")
		return
	}
	if status == "nothing" {
		queue.SetStateLabel(x.Ctx, number, x.Labels(number), "")
		return
	}
	if status == "close" {
		x.closeUnbuilt(number)
		return
	}
	branch := py.Str(x.Plan.Get("branch"))
	if status == "stopped" {
		pushed, _ := x.publish(false)
		queue.SetStateLabel(x.Ctx, number, x.Labels(number), "")
		kept := ""
		if pushed {
			kept = fmt.Sprintf(" What I had is on `%s`.", branch)
		}
		x.GH.CreateComment(number, "Stopped, as asked."+kept)
		return
	}
	if (status == "approved" || status == "built" || status == "not_approved") && !x.builderWorked() {
		// #141 was opened by a run whose builder failed with a 401 in 0.0 minutes, from commits earlier runs had
		// left on the branch (#317 part 4).
		x.Result.Set("reason", "no builder session in the run worked: "+
			py.OrStr(x.Result.Get("reason"), "no reason recorded"))
		x.Fail(number, "build")
		return
	}
	approved := status == "approved"
	built := status == "built" // no model in the run could review it: a review run will
	// Built and checked for its own review run on this subscription (#2748): its pull request opens as a draft,
	// which CI runs on, and is marked ready once that review approves it.
	chained := built && x.chained()
	pushed, problem := x.publish(approved)
	if strings.HasPrefix(problem, "the push was refused") {
		x.Result.Set("status", "infra")
		x.Result.Set("reason", problem)
		x.Result.Set("no_result", true)
		x.Result.Set("infra_scope", "github")
		x.infra(number, "build", "")
		return
	}
	if problem != "" {
		queue.SetStateLabel(x.Ctx, number, x.Labels(number), config.LabelBlocked)
		x.GH.CreateComment(number, fmt.Sprintf("I could not publish this run's work (%s): "+
			"%s. It needs a person to look.", x.link(), problem))
		return
	}
	started := x.Record(number).Get("started_at")
	if status == "blocked" {
		question := py.OrStr(py.Or(x.Result.Get("question"), x.Result.Get("reason")), "")
		x.NeedsPerson(number, question, "build this", "", "") // its summary says where the work is
		x.remember(number, pyjson.New("last_findings", []any{}))
		return
	}
	if !(x.Repo.Rev("origin/"+branch) != "" || pushed) {
		x.Fail(number, "build")
		return
	}
	body := x.pullBody(number, approved, chained)
	title := triage.PullTitle(py.OrStr(x.Result.Get("title"), ""), py.OrStr(x.Plan.Get("title"), ""))
	if title == "" {
		title = fmt.Sprintf("Build #%d", number)
	}
	pull := x.openPull()
	if pull == nil {
		pull = x.createPull(title, branch, body, !(approved || built) || chained)
	} else {
		x.GH.UpdatePull(py.MustInt(pull.Get("number")), pyjson.New("title", title, "body", body))
		if (approved || built) && !chained && pull.Truthy("draft") {
			x.try(func() { x.GH.MarkReady(py.Str(pull.Get("node_id"))) })
		}
	}
	pr := py.MustInt(py.Or(pull.Get("number"), 0))
	if pr != 0 {
		difficulty := x.Difficulty(number)
		x.GH.AddLabels(pr, append([]string{config.LabelPR}, x.Carried(number)...))
		x.remember(pr, pyjson.New("issue", number, "feedback_since", started, "failures", 0, "kind", "revise",
			"difficulty", difficulty))
	}
	issueLabels := x.Labels(number)
	if approved || built {
		queue.SetStateLabel(x.Ctx, number, issueLabels, "")
		if !issueLabels[config.LabelPROpen] {
			x.GH.AddLabels(number, []string{config.LabelPROpen})
		}
		asked := pr != 0 && x.Labels(pr)[config.LabelRevise]
		if pr != 0 && !asked {
			queue.SetStateLabel(x.Ctx, pr, x.Labels(pr), "")
		}
		mergeNote := ""
		if asked {
			mergeNote = "A revision was asked for on it while I built, so it stays queued " +
				"and auto-merge waits for it."
		} else if pr != 0 && x.Record(number).Truthy("pending_request") {
			mergeNote = "A comment arrived during the run, so auto-merge waits for the " +
				"revision that answers it."
		}
		if pr != 0 {
			head := py.OrStr(x.Result.Get("head"), "")
			var rule string
			switch {
			case approved:
				rule = x.approved(pr, head, mergeNote == "", true, true, nil)
			case chained && mergeNote == "":
				rule = x.handOn(pr, head) // its own review run is next (#2748)
			default:
				rule = x.awaitReview(pr, head, mergeNote == "")
			}
			if mergeNote == "" {
				mergeNote = rule
			}
		}
		cycles := pyLen(py.Or(x.Result.Get("cycles"), []any{}))
		var said string
		switch {
		case approved:
			said = fmt.Sprintf("Its adversarial reviewer, %s, approved it on round %d of %d.",
				x.ReviewSeat.Describe(), cycles, x.CyclesCap())
		case chained:
			said = x.checksSaid()
		default:
			said = x.unreviewedSaid()
		}
		if approved {
			x.unstick(number, pr)
		}
		x.GH.CreateComment(number, fmt.Sprintf("Opened #%d, built on %s. %s %s", pr, x.builtOn(), said, mergeNote))
		rounds, roundTier := x.rounds()
		x.remember(number, pyjson.New("last_findings", []any{}, "question", "", "failures", 0, "pr", pr,
			"verdict_rounds", rounds, "round_tier", roundTier))
	} else {
		first := x.firstFinding()
		if first == "" {
			first = py.Str(x.Result.Get("reason"))
		}
		if x.strike(number, "its reviewer did not approve it: "+first) {
			return
		}
		queue.SetStateLabel(x.Ctx, number, issueLabels, config.LabelBlocked)
		if pr != 0 && !x.Labels(pr)[config.LabelRevise] {
			queue.SetStateLabel(x.Ctx, pr, x.Labels(pr), config.LabelBlocked)
		}
		stuck := x.markStuck(number, pr)
		x.GH.CreateComment(number, fmt.Sprintf("%s, so #%d stays a draft "+
			"and will not merge by itself (%s).\n\n"+
			"%s\n\n%s\n\n%s"+
			"Comment `@%s <guidance>` here or on #%d "+
			"to have me try again with your notes.", x.notApprovedHead(), pr, x.link(),
			x.findingsMd(), x.whyMd(), stuck, x.Cfg.BotLogin, pr))
		rounds, roundTier := x.rounds()
		x.remember(number, pyjson.New("last_findings", py.Or(x.Result.Get("findings"), []any{}), "pr", pr,
			"verdict_rounds", rounds, "round_tier", roundTier))
	}
}
