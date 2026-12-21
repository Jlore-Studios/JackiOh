package plan

// A question a person answers and the bot carries out (#2986, sections 2 and 3; #3009, section 1;
// `queue/decision.go` has the record). `SyncDecisions`, in every plan's housekeeping and in the sweep, keeps
// the stops for a decision, and `SyncDecisionsOn` does it at once for the item a comment that is no command
// lands on (`events.OnComment`):
//
//   - one whose thread closed loses `needs decision`, the people it assigned and its record;
//   - one handed to a person (`human required`) loses the label and its record, and a hand-over of #2986's is
//     archived as #3009's are (`queue.Archive`);
//   - one that waits no more (a person queued it with a command, or took the label or `bot:blocked` off)
//     loses its record, the label and the people it assigned;
//   - one a trusted person answered (`reply`) is taken up again at once (`answer`): the subscription that
//     asked owns it, on the model that asked, in a fresh session, as a build of an issue or a revision
//     (`source: decision`) of a pull request, with the reply quoted as the decision;
//   - one with a default past its end (`decision_wait_hours`) and no answer goes ahead (`goAhead`) the same
//     way, to build its default; each other option is filed as an issue for a person to approve.
//
// A question with no default never goes ahead, and one on an item a person labelled `human` or `tracking`
// waits for them.

import (
	"fmt"
	"sort"
	"strconv"
	"strings"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/commands"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/precedents"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/prompts"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/queue"
	hstate "github.com/Jlore-Studios/JackiOh/bot/go/internal/state"
)

// OptionTitleChars is how much of its thread's title an option's issue keeps.
var OptionTitleChars = 200

func DecisionClock(ctx *hctx.Context, at time.Time) string {
	return at.In(clock.Zone(ctx.Cfg.Timezone)).Format("Mon 2 Jan 15:04 MST")
}

// SyncDecisions keeps the stops for a decision. Returns what it did.
func SyncDecisions(ctx *hctx.Context) []string {
	return syncDecisions(ctx, 0)
}

// SyncDecisionsOn is SyncDecisions for the stops a comment on thread `thread` may answer: the item itself, or
// the issue whose pull request it is (#3009).
func SyncDecisionsOn(ctx *hctx.Context, thread int) []string {
	return syncDecisions(ctx, thread)
}

func syncDecisions(ctx *hctx.Context, thread int) []string {
	notes := []string{}
	state := ctx.Store.Load()
	for _, number := range queue.Decisions(state) {
		record := recordOf(state, strconv.Itoa(number))
		if thread != 0 && number != thread && py.MustInt(py.Or(record.Get("pr"), 0)) != thread {
			continue
		}
		decision := queue.DecisionOf(record)
		var note string
		if exc := herr.Try(func() { note = syncDecision(ctx, number, record, decision) }); exc != nil {
			note = fmt.Sprintf("#%d: could not see whether its question is answered or goes ahead (%s)", number,
				py.SliceTo(herr.Str(exc), 200))
		}
		if note != "" {
			notes = append(notes, note)
		}
	}
	for _, number := range queue.Judged(state) {
		record := recordOf(state, strconv.Itoa(number))
		if thread != 0 && number != thread && py.MustInt(py.Or(record.Get("pr"), 0)) != thread {
			continue
		}
		var note string
		if exc := herr.Try(func() { note = syncJudged(ctx, number, record, queue.JudgedOf(record)) }); exc != nil {
			note = fmt.Sprintf("#%d: could not see whether a person overruled the judge's choice (%s)", number,
				py.SliceTo(herr.Str(exc), 200))
		}
		if note != "" {
			notes = append(notes, note)
		}
	}
	return notes
}

func dropDecision(ctx *hctx.Context, number int) {
	ctx.Store.Update(func(s *pyjson.Object) any {
		hstate.Item(s, number).Pop(queue.DecisionKey)
		return nil
	}, fmt.Sprintf("decision #%d dropped", number))
}

func unassign(ctx *hctx.Context, number int, decision *pyjson.Object) {
	if who := queue.Assigned(decision); len(who) > 0 {
		herr.Catch[*herr.GitHubError](func() { ctx.GH.RemoveAssignees(number, who) })
	}
}

func labelOff(ctx *hctx.Context, number int, names map[string]bool) {
	if names[config.LabelNeedsDecision] {
		ctx.GH.RemoveLabel(number, config.LabelNeedsDecision)
	}
}

func syncDecision(ctx *hctx.Context, number int, record, decision *pyjson.Object) string {
	thread := ctx.GH.GetIssue(number)
	names := queue.LabelNames(thread)
	if !eqStr(thread.Get("state"), "open") {
		labelOff(ctx, number, names)
		unassign(ctx, number, decision)
		dropDecision(ctx, number)
		return fmt.Sprintf("#%d closed, so it waits for no decision (`%s` off)", number, config.LabelNeedsDecision)
	}
	if names[config.LabelHumanRequired] || decision.Truthy("human_required") {
		labelOff(ctx, number, names)
		ctx.Store.Update(func(s *pyjson.Object) any {
			entry := hstate.Item(s, number)
			entry.Pop(queue.DecisionKey)
			if names[config.LabelHumanRequired] && decision.Truthy("human_required") &&
				queue.ArchivedOf(entry) == nil {
				linked := py.MustInt(py.Or(entry.Get("pr"), py.Or(entry.Get("issue"), 0)))
				queue.Archive(s, number, linked, pyjson.New("at", py.OrStr(decision.Get("asked_at"), clock.ISO(ctx.Now())),
					"why", py.OrStr(decision.Get("question"), ""), "older", true))
			}
			return nil
		}, fmt.Sprintf("decision #%d handed over", number))
		return fmt.Sprintf("#%d is handed to a person, so it waits for no decision (`%s` off)", number,
			config.LabelNeedsDecision)
	}
	if queue.Resumes(decision) != "" {
		return "" // its answer's or its default's run is queued or going: its delivery forgets it
	}
	if !names[config.LabelNeedsDecision] || !names[config.LabelBlocked] {
		labelOff(ctx, number, names)
		unassign(ctx, number, decision)
		dropDecision(ctx, number)
		return fmt.Sprintf("#%d waits for no decision any more", number)
	}
	if queue.IsHuman(names) {
		return "" // `human` or `tracking`: people's, and it waits for them
	}
	if found := reply(ctx, number, record, decision, names); found != nil {
		return answer(ctx, number, thread, names, decision, found)
	}
	ends := clock.ParseISOValue(decision.Get("ends"))
	if !queue.HasDefault(decision) || ends.IsZero() || ctx.Now().Before(ends) {
		return ""
	}
	return goAhead(ctx, number, thread, names, decision)
}

// reply is the first trusted person's answer to `number`'s question (#3009): their first comment (no bot's:
// the other bot's are its account's with its marker, `identity.Other.Wrote`, #3508) after it was asked, on the
// item or its pull request, that is no command (`commands.Parse`, a mention of the bot, a vote on a
// suggestion) and no session's handoff (`config.IsSessionHandoff`). nil for none.
func reply(ctx *hctx.Context, number int, record, decision *pyjson.Object, names map[string]bool) *pyjson.Object {
	since := clock.ParseISOValue(decision.Get("asked_at"))
	bots := map[string]bool{strings.ToLower(ctx.Cfg.BotLogin): true, "github-actions[bot]": true}
	otherBots := func(login, body string) bool {
		for _, other := range config.Others {
			if other.Wrote(login, body) {
				return true
			}
		}
		return false
	}
	read := []int{number}
	if pr := py.MustInt(py.Or(record.Get("pr"), 0)); pr != 0 && pr != number {
		read = append(read, pr)
	}
	var first *pyjson.Object
	var firstAt time.Time
	for _, n := range read {
		var comments []*pyjson.Object
		if _, failed := herr.Catch[*herr.GitHubError](func() { comments = ctx.GH.ListComments(n, 300) }); failed {
			continue
		}
		for _, comment := range comments {
			user := comment.Obj("user")
			login := py.OrStr(user.Get("login"), "")
			at := clock.ParseISOValue(comment.Get("created_at"))
			body := py.OrStr(comment.Get("body"), "")
			if bots[strings.ToLower(login)] || otherBots(login, body) || at.IsZero() || !at.After(since) || strings.Contains(body, config.Marker) ||
				config.IsSessionHandoff(body) || len(commands.Parse(body, ctx.Cfg.BotLogin)) > 0 ||
				commands.NamesTheBot(body, ctx.Cfg.BotLogin) {
				continue
			}
			if voted, _ := commands.Vote(body, ctx.Cfg.BotLogin); voted != "" && n == number &&
				names[config.LabelSuggestion] {
				continue // a vote on one of my suggestions (`events.AnswerVote`)
			}
			var id *int
			if uid, ok := pyjson.AsInt(user.Get("id")); ok {
				id = &uid
			}
			if ctx.Trust == nil || ctx.Trust.Level(login, id, py.OrStr(comment.Get("author_association"), "")) < 1 {
				continue
			}
			if first == nil || at.Before(firstAt) {
				first, firstAt = comment, at
			}
			break
		}
	}
	return first
}

// answer takes `number` up again on a trusted person's reply to its question (#3009): owned by the
// subscription that asked, queued for it on the model that asked, in a fresh session, the reply kept as the
// decision (`answered_at`, which its claim reads); `bot:blocked`, `needs decision` and the assigned people
// off, and a comment that says so.
func answer(ctx *hctx.Context, number int, thread *pyjson.Object, names map[string]bool, decision,
	found *pyjson.Object) string {
	who := py.OrStr(found.Obj("user").Get("login"), "")
	provider, model := decision.Str("provider"), decision.Str("model")
	now := ctx.Now()
	verb := CarryAnswer(ctx, number, thread.Has("pull_request"), names, provider,
		"a person answered its question, so the lane that asked carries the answer out", func(entry *pyjson.Object) bool {
			kept := queue.DecisionOf(entry)
			if kept == nil {
				return false
			}
			kept.Update(pyjson.New("answered_at", clock.ISO(now), "answered_by", who,
				"answer", py.SliceTo(strings.TrimSpace(py.OrStr(found.Get("body"), "")), queue.QuestionChars),
				"answer_url", py.OrStr(found.Get("html_url"), "")))
			kept.Pop("ends")
			kept.Pop("replied")
			return true
		}, fmt.Sprintf("decision #%d answered", number))
	unassign(ctx, number, decision)
	ctx.GH.CreateComment(number, fmt.Sprintf("✅ **Answered** (`%s` off): I take @%s's reply above as the "+
		"decision: %s, and %s it that way. `%s stop` stops it.", config.LabelNeedsDecision, who,
		laneThatAsked(provider, model), verb, config.Slash))
	return fmt.Sprintf("#%d: @%s answered its question, so it is queued again with the answer", number, who)
}

// laneThatAsked says who carries an answer out: the subscription and model that asked, in a fresh session.
func laneThatAsked(provider, model string) string {
	if provider != "" && model != "" {
		return fmt.Sprintf("`%s` takes it up again on `%s`, the model that asked, in a fresh session (held for it "+
			"while only its 5-hour window keeps it, else handed off)", provider, model)
	}
	return "the next lane that can takes it up in a fresh session"
}

// CarryAnswer queues `number` again to carry out the answer to its question (#3009): a person's reply, the
// decision judge's choice or a person's reply that overrules it (#8630). It is owned by `provider`, the
// subscription that asked (none: any lane), as a build of an issue or a revision (`source: decision`) of a
// pull request (`isPR`), and the claim gives it the model that asked and a fresh session. `keep` writes the
// answer into the record (false: the record changed meanwhile, and only the label moves). Returns the verb for
// what it does ("builds" or "revises").
func CarryAnswer(ctx *hctx.Context, number int, isPR bool, names map[string]bool, provider, why string,
	keep func(entry *pyjson.Object) bool, note string) string {
	kind, label, verb := "build", config.LabelBuild, "builds"
	if isPR {
		kind, label, verb = "revise", config.LabelRevise, "revises"
	}
	now := ctx.Now()
	ctx.Store.Update(func(s *pyjson.Object) any {
		entry := hstate.Item(s, number)
		if !keep(entry) {
			return nil
		}
		fields := pyjson.New("kind", kind, "queued_at", clock.ISO(now), "failures", 0, "stop_requested", false,
			"forced", false)
		if isPR {
			fields.Set("source", "decision")
		}
		entry.Update(fields)
		if provider != "" {
			Own(s, number, provider, why, now)
		}
		return nil
	}, note)
	queue.SetStateLabel(ctx, number, names, label) // as #3009 did, even when the record changed meanwhile
	return verb
}

func goAhead(ctx *hctx.Context, number int, thread *pyjson.Object, names map[string]bool, decision *pyjson.Object) string {
	isPR := thread.Has("pull_request")
	kind, label := "build", config.LabelBuild
	if isPR {
		kind, label = "revise", config.LabelRevise
	}
	provider, model := decision.Str("provider"), decision.Str("model")
	chosen := py.MustInt(decision.Get("default"))
	filed, failed := fileOptions(ctx, number, thread, names, decision)
	now := ctx.Now()
	ctx.Store.Update(func(s *pyjson.Object) any {
		entry := hstate.Item(s, number)
		kept := queue.DecisionOf(entry)
		if kept == nil {
			return nil
		}
		kept.Set("went_ahead", clock.ISO(now))
		kept.Set("filed", pyjson.ListOf(filed))
		fields := pyjson.New("kind", kind, "queued_at", clock.ISO(now), "failures", 0, "stop_requested", false,
			"forced", false)
		if isPR {
			fields.Set("source", "default")
		}
		entry.Update(fields)
		Own(s, number, provider, "nobody answered its question in time, so the lane that asked goes ahead on its default", now)
		return nil
	}, fmt.Sprintf("default #%d", number))
	queue.SetStateLabel(ctx, number, names, label)
	unassign(ctx, number, decision)
	var others string
	switch {
	case len(filed) > 0:
		refs := make([]string, len(filed))
		for i, n := range filed {
			refs[i] = "#" + strconv.Itoa(n)
		}
		others = fmt.Sprintf(" Each other option is filed for a person to approve (%s); nothing queues them.",
			strings.Join(refs, ", "))
	case len(pyjson.List(decision.Get("options"))) > 1:
		others = " I could not file the other options as issues (" + strings.Join(failed, "; ") + ")."
	}
	ctx.GH.CreateComment(number, fmt.Sprintf("⏭️ **Going ahead on its default** (`%s` off): no trusted person "+
		"answered the question above within %d hours (`decision_wait_hours`), so `%s` takes it up again on `%s`, "+
		"the model that asked, in a fresh session (held for it while only its 5-hour window keeps it, else "+
		"handed off), and goes ahead on option %d, its default: %s%s `%s stop` stops it.",
		config.LabelNeedsDecision, py.MustInt(py.Or(decision.Get("hours"), ctx.Cfg.DecisionWaitHours)), provider,
		model, chosen, strings.TrimSuffix(strings.Join(strings.Fields(queue.DefaultOption(decision)), " "), ".")+".",
		others, config.Slash))
	return fmt.Sprintf("#%d: nobody answered its question in time, so `%s` goes ahead on its default", number, provider)
}

func fileOptions(ctx *hctx.Context, number int, thread *pyjson.Object, names map[string]bool,
	decision *pyjson.Object) ([]int, []string) {
	var labels []string
	for _, name := range config.TypeLabels {
		if names[name] {
			labels = append(labels, name)
		}
	}
	sorted := make([]string, 0, len(names))
	for name := range names {
		sorted = append(sorted, name)
	}
	sort.Strings(sorted)
	for _, name := range sorted {
		if _, ok := config.LabelDifficulty(py.Lower(name)); ok {
			labels = append(labels, name)
		}
	}
	chosen := py.MustInt(decision.Get("default"))
	title := py.SliceTo(strings.Join(strings.Fields(py.OrStr(thread.Get("title"), "")), " "), OptionTitleChars)
	question := py.OrStr(decision.Get("question"), "")
	if problem := strings.TrimSpace(py.OrStr(decision.Get("problem"), "")); problem != "" {
		question = problem + "\n\n" + question
	}
	filed, failed := []int{}, []string{}
	for i, option := range queue.OptionsOf(decision) {
		if i+1 == chosen {
			continue
		}
		text := option.Change
		if option.Tradeoff != "" {
			text += "\n\nIts trade-off: " + option.Tradeoff
		}
		body := strings.Join([]string{
			fmt.Sprintf("#%d stopped to ask a question that no trusted person answered within %d hours "+
				"(`decision_wait_hours`), so `%s` went ahead on its default, option %d: %s", number,
				py.MustInt(py.Or(decision.Get("hours"), ctx.Cfg.DecisionWaitHours)), decision.Str("provider"), chosen,
				strings.Join(strings.Fields(queue.DefaultOption(decision)), " ")),
			"",
			fmt.Sprintf("This is option %d, which it did not take, filed for a person to decide on.", i+1),
			"",
			"## The question",
			"",
			question,
			"",
			"## This option",
			"",
			text,
			"",
			"---",
			fmt.Sprintf("Nothing queues this issue: a person approves it by queuing it (`%s`, or `%s build`), "+
				"or closes it. Filed by @%s from #%d.", config.LabelBuild, config.Slash, ctx.Cfg.BotLogin, number),
		}, "\n")
		var issue *pyjson.Object
		if exc, ok := herr.Catch[*herr.GitHubError](func() {
			issue = ctx.GH.CreateIssue(fmt.Sprintf("%s (option %d of #%d)", title, i+1, number), body, labels)
		}); ok {
			failed = append(failed, fmt.Sprintf("option %d: %s", i+1, py.SliceTo(exc.Error(), 200)))
			continue
		}
		if n := py.MustInt(py.Or(issue.Get("number"), 0)); n != 0 {
			filed = append(filed, n)
		}
	}
	return filed, failed
}

func optionsText(decision *pyjson.Object) string {
	text := py.OrStr(decision.Get("question"), "")
	if problem := strings.TrimSpace(py.OrStr(decision.Get("problem"), "")); problem != "" {
		text = problem + "\n\n" + text
	}
	var options []string
	for i, option := range queue.OptionsOf(decision) {
		line := fmt.Sprintf("%d. %s", i+1, option.Change)
		if option.Tradeoff != "" {
			line += " Trade-off: " + option.Tradeoff
		}
		options = append(options, line)
	}
	return text + "\n\n" + strings.Join(options, "\n")
}

// DefaultNote is what a run that goes ahead on its question's default reads (#2986): the question, the option
// to build and what it gives up.
func DefaultNote(decision *pyjson.Object) string {
	gives := ""
	if chosen := py.MustInt(py.Or(decision.Get("default"), 0)); chosen >= 1 && chosen <= len(queue.OptionsOf(decision)) {
		if text := queue.OptionsOf(decision)[chosen-1].Tradeoff; text != "" {
			gives = " It gives up: " + text
		}
	}
	return fmt.Sprintf("An earlier run stopped to ask the question below, and no trusted person answered it in "+
		"time, so this run goes ahead on its default: option %d, the one it suggested, which stays inside the "+
		"issue's own stated limits.%s Build that option and do not stop to ask this question again. Leave the "+
		"other options out: each is filed as an issue of its own for a person to decide on. Say in your report "+
		"that it was built on its default.\n\n%s", py.MustInt(decision.Get("default")), gives,
		prompts.Data(optionsText(decision), "The question asked, and its options"))
}

// AnswerNote is what a run that carries a person's answer out reads (#3009): the question, its options, and
// the answer, which is the decision whatever it says. The decision judge's choice (#8630) reads as the
// judge's, with its reason; a reply that overruled the judge says which choice it overrules.
func AnswerNote(decision *pyjson.Object) string {
	options := queue.OptionsOf(decision)
	if choice := queue.JudgedChoice(decision); choice > 0 && decision.Str("answered_by") == "" {
		judged := decision.Obj("judged")
		change := ""
		if choice <= len(options) {
			change = ": " + strings.TrimSuffix(options[choice-1].Change, ".") + "."
		}
		return fmt.Sprintf("An earlier run stopped to ask the question below, and the decision judge, reading "+
			"the maintainers' past decisions on questions like it, chose option %d%s Its choice is the decision: "+
			"carry it out, and do not stop to ask this question again. Say in your report how you carried it out."+
			"\n\n%s\n\n%s", choice, change, prompts.Data(optionsText(decision), "The question asked, and its options"),
			prompts.Data(py.OrStr(judged.Get("why"), ""), "The decision judge's reason"))
	}
	who := py.OrStr(decision.Get("answered_by"), "a trusted person")
	answer := py.OrStr(decision.Get("answer"), "")
	named := ""
	if n, err := py.Int(strings.Trim(strings.TrimPrefix(py.Lower(py.Strip(answer)), "option"), " .!#")); err == nil &&
		n >= 1 && n <= len(options) {
		named = fmt.Sprintf(" It names option %d: %s", n, strings.TrimSuffix(options[n-1].Change, ".")+".")
	}
	if overruled := py.MustInt(py.Or(decision.Get("overrules"), 0)); overruled > 0 {
		named += fmt.Sprintf(" It overrules option %d, which the decision judge chose and an earlier run may have "+
			"built: where what is on the branch follows that choice and not this answer, change it to follow "+
			"this answer.", overruled)
	}
	return fmt.Sprintf("An earlier run stopped to ask the question below, and @%s answered it. Their answer is "+
		"the decision, whether it names an option by its number or its words or says something else: carry "+
		"it out, and do not stop to ask this question again.%s Say in your report how you carried it out.\n\n"+
		"%s\n\n%s", who, named, prompts.Data(optionsText(decision), "The question asked, and its options"),
		prompts.Data(answer, "@"+who+"'s answer, the decision"))
}

// syncJudged keeps a decision the judge made (#8630, `queue.JudgedKey`) open to a person's overruling: a
// trusted person's reply after it (`reply`, the same as a question's), on the item or its pull request, takes
// the item up again with the reply as the decision, as a revision of its pull request when it has an open one
// (an issue's build that opened one), else as the item's own build or revision, on the lane that asked. It
// waits while a run holds the item, and is forgotten once the item closes, is handed to a person, or its
// window (`decision_judge.overrule_hours`, its `until`) ends.
func syncJudged(ctx *hctx.Context, number int, record, judged *pyjson.Object) string {
	drop := func() {
		ctx.Store.Update(func(s *pyjson.Object) any {
			hstate.Item(s, number).Pop(queue.JudgedKey)
			return nil
		}, fmt.Sprintf("judged #%d forgotten", number))
	}
	thread := ctx.GH.GetIssue(number)
	names := queue.LabelNames(thread)
	if !eqStr(thread.Get("state"), "open") || names[config.LabelHumanRequired] {
		drop()
		return ""
	}
	if until := clock.ParseISOValue(judged.Get("until")); !until.IsZero() && !ctx.Now().Before(until) {
		drop()
		return ""
	}
	if queue.IsHuman(names) {
		return "" // people's now: they answer it themselves
	}
	found := reply(ctx, number, record, pyjson.New("asked_at", judged.Str("judged_at")), names)
	if found == nil {
		return ""
	}
	target, targetNames, isPR := number, names, thread.Has("pull_request")
	if pr := py.MustInt(py.Or(record.Get("pr"), 0)); !isPR && pr != 0 && pr != number {
		if pull := ctx.GH.GetIssue(pr); eqStr(pull.Get("state"), "open") {
			target, targetNames, isPR = pr, queue.LabelNames(pull), true
		}
	}
	if config.IsLive(names) || config.IsLive(targetNames) {
		return "" // a run holds it: the reply overrules once it is delivered
	}
	who := py.OrStr(found.Obj("user").Get("login"), "")
	provider, model := judged.Str("provider"), judged.Str("model")
	choice := py.MustInt(py.Or(judged.Get("choice"), 0))
	decision := pyjson.New()
	for _, key := range []string{"kind", "question", "problem", "options", "default", "why", "provider", "model"} {
		if judged.Has(key) {
			decision.Set(key, judged.Get(key))
		}
	}
	decision.Update(pyjson.New("asked_at", judged.Str("asked_at"), "answered_at", clock.ISO(ctx.Now()),
		"answered_by", who, "answer", py.SliceTo(strings.TrimSpace(py.OrStr(found.Get("body"), "")), queue.QuestionChars),
		"answer_url", py.OrStr(found.Get("html_url"), ""), "overrules", choice))
	verb := CarryAnswer(ctx, target, isPR, targetNames, provider,
		"a person overruled the decision judge, so the lane that asked carries their answer out",
		func(entry *pyjson.Object) bool {
			entry.Set(queue.DecisionKey, decision)
			return true
		}, fmt.Sprintf("judged #%d overruled", number))
	drop()
	where := ""
	if target != number {
		where = fmt.Sprintf(" on #%d", target)
	}
	ctx.GH.CreateComment(number, fmt.Sprintf("%s (the decision judge's option %d): I take @%s's reply above as "+
		"the decision instead: %s, and %s it that way%s. `%s stop` stops it.", precedents.OverruledMark, choice,
		who, laneThatAsked(provider, model), verb, where, config.Slash))
	return fmt.Sprintf("#%d: @%s overruled the decision judge, so it is queued again with their answer", number, who)
}

// OlderKey is the state file's field that says `OlderQuestions` has labelled the older stops.
var OlderKey = "older_questions_labelled"

// QuestionPhrases are what the bot's last comment says when it stopped on a question (`deliver`'s question
// comments).
var QuestionPhrases = []string{"need a decision before", "needs a decision before"}

// OlderQuestions labels, once, the items this bot stopped on a question before #2986: still `bot:blocked`, the
// record keeping their `question` and no stop for a decision, and the bot's last comment on them its question.
// `needs decision` goes on, and the record keeps the stop with no default and no deadline. A hand-over (`human
// required`) is no question (#3009).
func OlderQuestions(ctx *hctx.Context) []string {
	state := ctx.Store.Load()
	if state.Truthy(OlderKey) {
		return []string{}
	}
	notes := []string{}
	seen := map[int]bool{}
	for _, label := range []string{config.LabelBlocked} {
		for _, thread := range ctx.GH.ListIssues(label, "open", 300, "") {
			number := py.MustInt(py.Or(thread.Get("number"), 0))
			record := recordOf(state, strconv.Itoa(number))
			question := strings.TrimSpace(py.OrStr(record.Get("question"), ""))
			if number == 0 || seen[number] || question == "" || queue.DecisionOf(record) != nil {
				continue
			}
			seen[number] = true
			var last *pyjson.Object
			for _, comment := range ctx.GH.ListComments(number, 300) {
				if strings.EqualFold(py.OrStr(comment.Obj("user").Get("login"), ""), ctx.Cfg.BotLogin) {
					last = comment
				}
			}
			body := py.Lower(py.OrStr(last.Get("body"), ""))
			asked := false
			for _, phrase := range QuestionPhrases {
				asked = asked || strings.Contains(body, phrase)
			}
			if !asked {
				continue // blocked for another reason since (CI, failures): its question was answered
			}
			at := clock.ParseISOValue(last.Get("created_at"))
			if at.IsZero() {
				at = ctx.Now()
			}
			if !queue.LabelNames(thread)[config.LabelNeedsDecision] {
				ctx.GH.AddLabels(number, []string{config.LabelNeedsDecision})
			}
			ctx.Store.Update(func(s *pyjson.Object) any {
				hstate.Item(s, number).Set(queue.DecisionKey, pyjson.New("asked_at", clock.ISO(at),
					"older", true, "question", py.SliceTo(question, queue.QuestionChars)))
				return nil
			}, fmt.Sprintf("decision #%d", number))
			notes = append(notes, fmt.Sprintf("#%d stopped on a question before #2986, so `%s`, with no deadline",
				number, config.LabelNeedsDecision))
		}
	}
	ctx.Store.Update(func(s *pyjson.Object) any { s.Set(OlderKey, clock.ISO(ctx.Now())); return nil },
		"older questions labelled")
	return notes
}

// LabelSyncedKey is the state file's field that keeps the `needs decision` colour and description the sweep
// last brought the label to (the sweep's labels part only creates a missing label).
var LabelSyncedKey = "needs_decision_synced"

// HandedOver takes `needs decision` off every open item labelled `human required` (#3009): a hand-over is the
// bot deciding it cannot do the item itself, never a question, and #2986 put both labels on some (#2980,
// Squishy's, among them). It first brings the label to the colour and description in `config.Labels`, once for
// each.
func HandedOver(ctx *hctx.Context) []string {
	notes := []string{}
	spec := pyjson.List(py.Item(config.Labels, config.LabelNeedsDecision))
	want := py.Str(spec[0]) + " " + py.Str(spec[1])
	if !eqStr(ctx.Store.Load().Get(LabelSyncedKey), want) {
		if _, failed := herr.Catch[*herr.GitHubError](func() {
			ctx.GH.SyncLabel(config.LabelNeedsDecision, py.Str(spec[0]), py.Str(spec[1]))
		}); !failed {
			ctx.Store.Update(func(s *pyjson.Object) any { s.Set(LabelSyncedKey, want); return nil },
				"needs decision label synced")
		}
	}
	for _, thread := range ctx.GH.ListIssues(config.LabelHumanRequired, "open", 300, "") {
		number := py.MustInt(py.Or(thread.Get("number"), 0))
		if number == 0 || !queue.LabelNames(thread)[config.LabelNeedsDecision] {
			continue
		}
		if _, failed := herr.Catch[*herr.GitHubError](func() { ctx.GH.RemoveLabel(number, config.LabelNeedsDecision) }); failed {
			continue
		}
		notes = append(notes, fmt.Sprintf("#%d is handed to a person, so it carries no `%s`", number,
			config.LabelNeedsDecision))
	}
	return notes
}
