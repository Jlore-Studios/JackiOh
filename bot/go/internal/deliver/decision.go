package deliver

// A question a person answers and the bot carries out (#2986, sections 2 and 3; #3009, section 1;
// `queue/decision.go` has the record, `plan/decision.go` the answer and the go-ahead). A question goes on
// `bot:blocked` with `needs decision` beside it and assigns `decision_assignees`; its comment explains the
// problem, numbers the options with their trade-offs, names the one it suggests and says how to answer and
// when it goes ahead.

import (
	"fmt"
	"strconv"
	"strings"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	planmod "github.com/Jlore-Studios/JackiOh/bot/go/internal/plan"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/precedents"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/queue"
	statemod "github.com/Jlore-Studios/JackiOh/bot/go/internal/state"
)

func (x *Deliverer) needsDecision(number int) {
	x.try(func() {
		spec := pyjson.List(py.Item(config.Labels, config.LabelNeedsDecision))
		x.GH.SyncLabel(config.LabelNeedsDecision, py.Str(spec[0]), py.Str(spec[1]))
	})
	if !x.Labels(number)[config.LabelNeedsDecision] {
		x.GH.AddLabels(number, []string{config.LabelNeedsDecision})
	}
}

// askDecision stops `number` on its question (`lead`, then what it kept, then the problem, the numbered
// options, the one it suggests and why, and how to answer, #3009): `bot:blocked` and `needs decision` go on,
// `decision_assignees` are assigned, and the record keeps the question and what was asked
// (`queue.DecisionKey`), with the people it assigned.
func (x *Deliverer) askDecision(number int, kind, lead, kept, question string) {
	if x.judgeDecision(number, kind, lead, kept, question) {
		return
	}
	queue.SetStateLabel(x.Ctx, number, x.Labels(number), config.LabelBlocked)
	x.needsDecision(number)
	now := x.Ctx.Now()
	decision := x.askedDecision(kind, question)
	if chosen := py.MustInt(py.Or(decision.Get("default"), 0)); chosen > 0 {
		if x.Cfg.DecisionsGoAhead() {
			decision.Set("hours", x.Cfg.DecisionWaitHours)
			decision.Set("ends", clock.ISO(now.Add(time.Duration(x.Cfg.DecisionWaitHours)*time.Hour)))
		}
	}
	if left := strings.TrimSpace(py.OrStr(x.Result.Obj("decision").Get("judge_left"), "")); left != "" &&
		x.Cfg.DecisionJudge.Enabled {
		decision.Set("judge_left", left)
	}
	decision.Set("assigned", x.assignDecision(number))
	x.remember(number, pyjson.New("question", question, queue.DecisionKey, decision))
	x.GH.CreateComment(number, lead+kept+"\n\n"+x.decisionMd(decision))
}

// askedDecision is what the run asked (`queue.DecisionKey`'s fields): when, the kind of run, the question and
// its problem, the subscription and model that asked, the options and, when one stays inside its limits, the
// suggestion (`default`) and why.
func (x *Deliverer) askedDecision(kind, question string) *pyjson.Object {
	asked := x.Result.Obj("decision")
	model := py.OrStr(asked.Get("model"), "")
	if model == "" && x.BuildSeat != nil {
		model = x.BuildSeat.Model
	}
	decision := pyjson.New("asked_at", clock.ISO(x.Ctx.Now()), "kind", kind,
		"question", py.SliceTo(question, queue.QuestionChars), "provider", x.Provider.ID, "model", model)
	if problem := strings.TrimSpace(py.OrStr(asked.Get("problem"), "")); problem != "" {
		decision.Set("problem", py.SliceTo(problem, queue.QuestionChars))
	}
	options := pyjson.List(asked.Get("options"))
	chosen := py.MustInt(py.Or(asked.Get("default"), 0))
	if chosen < 1 || chosen > len(options) {
		chosen = 0
	}
	if len(options) > 0 {
		decision.Set("options", options)
	}
	if chosen > 0 {
		decision.Update(pyjson.New("default", chosen, "why", py.OrStr(asked.Get("why"), "")))
	}
	return decision
}

// judgeDecision carries out the decision judge's choice on `number`'s question at once (#8630,
// `decision_judge`), when it is on and the run's judge chose one of the options (`work.Worker.decide`): no
// `bot:blocked`, `needs decision` or assignees; the record keeps the question answered by the judge
// (`answered_at`, `judged`, which the claim carries out as an answer, `plan.AnswerNote`) and, apart, the
// judged decision a person may overrule (`queue.JudgedKey`, until `overrule_hours` from now); the item is
// queued again for the lane that asked (`plan.CarryAnswer`); and one comment gives the question, the judge's
// choice, why, the precedents it followed and how to overrule it. False, and nothing done, otherwise.
func (x *Deliverer) judgeDecision(number int, kind, lead, kept, question string) bool {
	judged := x.Result.Obj("decision").Obj("judged")
	if !x.Cfg.DecisionJudge.Enabled || judged == nil || x.Result.Truthy("human_required") {
		return false
	}
	decision := x.askedDecision(kind, question)
	choice := py.MustInt(py.Or(judged.Get("choice"), 0))
	if choice < 1 || choice > len(queue.OptionsOf(decision)) {
		return false
	}
	now := x.Ctx.Now()
	decision.Update(pyjson.New("answered_at", clock.ISO(now), "answer", strconv.Itoa(choice), "judged", judged))
	record := decision.Copy()
	record.Pop("answered_at")
	record.Pop("answer")
	record.Update(pyjson.New("judged_at", clock.ISO(now), "choice", choice))
	if hours := x.Cfg.DecisionJudge.OverruleHours; hours > 0 {
		record.Set("until", clock.ISO(now.Add(time.Duration(hours)*time.Hour)))
	}
	thread := x.GH.GetIssue(number)
	verb := planmod.CarryAnswer(x.Ctx, number, thread.Has("pull_request"), queue.LabelNames(thread), x.Provider.ID,
		"the decision judge answered its question, so the lane that asked carries its choice out",
		func(entry *pyjson.Object) bool {
			entry.Update(pyjson.New("question", question, queue.DecisionKey, decision, queue.JudgedKey, record))
			return true
		}, fmt.Sprintf("decision #%d judged", number))
	x.GH.CreateComment(number, lead+kept+"\n\n"+x.judgedMd(decision, record, verb))
	x.log(fmt.Sprintf("#%d: the decision judge chose option %d, so it goes on without a person", number, choice))
	return true
}

// judgedMd is the judge's comment (#8630): the question as `decisionMd` gives it, then the judge's choice and
// why, the precedents it followed, who carries it out and how a person overrules it, and the judged marker the
// precedents' collector reads (`precedents.JudgedMark`).
func (x *Deliverer) judgedMd(decision, record *pyjson.Object, verb string) string {
	judged := decision.Obj("judged")
	choice := py.MustInt(judged.Get("choice"))
	lines := x.questionMd(decision, false)
	why := oneLine(py.OrStr(judged.Get("why"), ""))
	if why == "" {
		why = "it gave no reason"
	}
	lines = append(lines, fmt.Sprintf("**The judge's choice:** option %d, because %s", choice, sentence(why)), "")
	var cited []string
	for _, raw := range pyjson.Objs(judged.Get("precedents")) {
		how := raw.Str("outcome")
		if option := raw.Int("option"); option > 0 {
			how = fmt.Sprintf("option %d", option)
			if by := raw.Str("by"); by != "" && by != "judge" {
				how += ", chosen by " + by
			}
		}
		ref := fmt.Sprintf("#%d", raw.Int("thread"))
		if url := raw.Str("url"); url != "" {
			ref = fmt.Sprintf("[#%d](%s)", raw.Int("thread"), url)
		}
		cited = append(cited, fmt.Sprintf("%s (%s)", ref, how))
	}
	if len(cited) > 0 {
		lines = append(lines, "**The precedents it followed:** "+strings.Join(cited, ", ")+".", "")
	} else {
		lines = append(lines, fmt.Sprintf("**The precedents it followed:** none of the %d it read.",
			py.MustInt(py.Or(judged.Get("read"), 0))), "")
	}
	by := "within its window"
	if until := clock.ParseISOValue(record.Get("until")); !until.IsZero() {
		by = "by " + planmod.DecisionClock(x.Ctx, until)
	}
	lines = append(lines, fmt.Sprintf("⚖️ **Decided by the judge** (`decision_judge`): this goes on without "+
		"waiting for a person, so no `%s` and nobody assigned. `%s` takes it up again on `%s`, the model that "+
		"asked, in a fresh session, and %s it on option %d. **To overrule it:** reply here with a plain comment "+
		"from your own account %s (the option's number or your own words; leave `@%s` and `%s` out of it), and I "+
		"take your reply up as the decision instead, as with any question. `%s stop` stops it.",
		config.LabelNeedsDecision, py.Str(decision.Get("provider")), py.Str(decision.Get("model")), verb, choice, by,
		strings.TrimLeft(x.Cfg.BotLogin, "@"), config.Slash, config.Slash), "", precedents.JudgedMark)
	return strings.Join(lines, "\n")
}

func (x *Deliverer) assignDecision(number int) []any {
	have := map[string]bool{}
	for _, a := range py.Each(x.GH.GetIssue(number).Get("assignees")) {
		have[strings.ToLower(py.OrStr(pyjson.Obj(a).Get("login"), ""))] = true
	}
	var add []string
	for _, login := range x.Cfg.DecisionAssignees {
		if !have[strings.ToLower(login)] {
			have[strings.ToLower(login)] = true
			add = append(add, login)
		}
	}
	if len(add) == 0 {
		return []any{}
	}
	if refused := x.try(func() { x.GH.AddAssignees(number, add) }); refused != "" {
		x.log(fmt.Sprintf("#%d: could not assign %s: %s", number, strings.Join(add, ", "), refused))
		return []any{}
	}
	return pyjson.ListOf(add)
}

func (x *Deliverer) decisionMd(decision *pyjson.Object) string {
	lines := x.questionMd(decision, true)
	chosen := py.MustInt(py.Or(decision.Get("default"), 0))
	options := queue.OptionsOf(decision)
	if left := oneLine(py.OrStr(decision.Get("judge_left"), "")); left != "" {
		lines = append(lines, "**The decision judge** (`decision_judge`) did not answer it: "+sentence(left)+
			" So it waits for a person, as below.", "")
	}
	answer := x.howToAnswer(decision, len(options) > 0)
	switch {
	case chosen > 0 && decision.Truthy("ends"):
		ends := clock.ParseISOValue(decision.Get("ends"))
		answer += fmt.Sprintf(" If nobody answers by %s, I go ahead with option %d. (After %d hours, "+
			"`decision_wait_hours`, `%s` takes it up again on `%s`, the model that asked, in a fresh "+
			"session; each other option is filed as an issue of its own for a person to approve, and "+
			"nothing queues those.)", planmod.DecisionClock(x.Ctx, ends), chosen, x.Cfg.DecisionWaitHours,
			py.Str(decision.Get("provider")), py.Str(decision.Get("model")))
	case chosen > 0:
		answer += " I never go ahead by myself here (`decision_wait_hours` is 0): it waits for your answer."
	default:
		answer += " With no suggestion, it waits for your answer: I never go ahead by myself."
	}
	return strings.Join(append(lines, answer), "\n")
}

// questionMd is a question's lines as its comment gives them: the problem, the question, the numbered options
// with their trade-offs and the suggestion, each paragraph followed by a blank line.
// With no suggestion, `waits` says the question waits for a person's answer.
func (x *Deliverer) questionMd(decision *pyjson.Object, waits bool) []string {
	var lines []string
	problem := strings.TrimSpace(py.OrStr(decision.Get("problem"), ""))
	question := strings.TrimSpace(py.OrStr(decision.Get("question"), ""))
	switch {
	case problem == "":
		lines = append(lines, question, "")
	case question != "":
		lines = append(lines, problem, "", "**The question:** "+question, "")
	default:
		lines = append(lines, problem, "")
	}
	options := queue.OptionsOf(decision)
	chosen := py.MustInt(py.Or(decision.Get("default"), 0))
	if len(options) > 0 {
		lines = append(lines, "**My recommendations:**", "")
		for i, option := range options {
			line := fmt.Sprintf("%d. %s", i+1, oneLine(option.Change))
			if option.Tradeoff != "" {
				line += " *Trade-off:* " + sentence(option.Tradeoff)
			}
			lines = append(lines, line)
		}
		lines = append(lines, "")
	}
	switch {
	case chosen > 0:
		why := oneLine(py.OrStr(decision.Get("why"), ""))
		if why == "" {
			why = "it stays inside the issue's own stated limits"
		}
		lines = append(lines, fmt.Sprintf("**My suggestion:** option %d, because %s", chosen, sentence(why)), "")
	case len(options) > 0 && waits:
		lines = append(lines, "**My suggestion:** none of them: no option stays inside the issue's own "+
			"limits, so this waits for your answer.", "")
	case len(options) > 0:
		lines = append(lines, "**My suggestion:** none of them: no option stays inside the issue's own limits.", "")
	}
	return lines
}

// howToAnswer is how a person answers the question (#3300), in the form `plan.reply` reads: a plain comment
// from their own account, since one that names the bot is a command (`commands.Parse`, `NamesTheBot`) and a
// bot's is never read. A command still works, as an ordinary run.
func (x *Deliverer) howToAnswer(decision *pyjson.Object, numbered bool) string {
	verb, run := "revise", "revision"
	if decision.Str("kind") == "build" {
		verb, run = "build", "build"
	}
	what := "your answer in your own words"
	if numbered {
		what = "just the option's number (`1`) or your own words"
	}
	return fmt.Sprintf("**How to answer:** reply here with a plain comment from your own account, %s, and "+
		"I'll %s it that way; I say ✅ **Answered** here once I take it. Leave `@%s` and `%s` out of it: I read a "+
		"comment that names me as a command, not as your answer. `%s %s <your answer>` works too, but as an "+
		"ordinary %s that any free lane takes, not as your answer to this question.", what, verb,
		strings.TrimLeft(x.Cfg.BotLogin, "@"), config.Slash, config.Slash, verb, run)
}

func oneLine(text string) string { return strings.Join(strings.Fields(text), " ") }

func sentence(text string) string {
	text = oneLine(text)
	if text == "" || strings.HasSuffix(text, ".") || strings.HasSuffix(text, "!") || strings.HasSuffix(text, "?") {
		return text
	}
	return text + "."
}

func (x *Deliverer) onDefault() *pyjson.Object {
	found, _ := x.Plan.Get("on_default").(*pyjson.Object)
	return found
}

func (x *Deliverer) resumed() *pyjson.Object {
	if found := x.onDefault(); found != nil {
		return found
	}
	found, _ := x.Plan.Get("on_answer").(*pyjson.Object)
	return found
}

func (x *Deliverer) defaultMd(number int) string {
	decision := x.onDefault()
	if decision == nil {
		return ""
	}
	asked := clock.ParseISOValue(decision.Get("asked_at"))
	ends := clock.ParseISOValue(decision.Get("ends"))
	text := fmt.Sprintf("This was built on its default because nobody answered its question by %s: "+
		"#%d asked at %s, and no trusted person answered within %d hours (`decision_wait_hours`), so `%s` went "+
		"ahead on option %d, the one inside the issue's own limits: %s", planmod.DecisionClock(x.Ctx, ends), number,
		planmod.DecisionClock(x.Ctx, asked), py.MustInt(py.Or(decision.Get("hours"), x.Cfg.DecisionWaitHours)),
		py.Str(decision.Get("provider")), py.MustInt(decision.Get("default")),
		strings.Join(strings.Fields(queue.DefaultOption(decision)), " "))
	if chosen := py.MustInt(py.Or(decision.Get("default"), 0)); chosen >= 1 && chosen <= len(queue.OptionsOf(decision)) {
		if gives := queue.OptionsOf(decision)[chosen-1].Tradeoff; gives != "" {
			text += ". Its trade-off: " + strings.Join(strings.Fields(gives), " ")
		}
	}
	text = strings.TrimSuffix(text, ".") + "."
	var filed []string
	for _, n := range pyjson.List(decision.Get("filed")) {
		filed = append(filed, "#"+py.Str(n))
	}
	if len(filed) > 0 {
		text += fmt.Sprintf(" The other options are %s, for a person to approve.", strings.Join(filed, ", "))
	}
	return text
}

// closeDecision drops the stop this run took up again once its run is delivered (anything but a run that goes
// back in the queue to go on: an infrastructure fault, a cut-off run or a failure), unless the delivery asked
// a new question, which keeps its own.
func (x *Deliverer) closeDecision(number int, status string) {
	decision := x.resumed()
	if decision == nil || status == "infra" || status == "interrupted" || status == "failed" {
		return
	}
	x.Ctx.Store.Update(func(s *pyjson.Object) any {
		entry := statemod.Item(s, number)
		if kept := queue.DecisionOf(entry); kept != nil && queue.Resumes(kept) != "" &&
			kept.Str("asked_at") == decision.Str("asked_at") {
			entry.Pop(queue.DecisionKey)
		}
		return nil
	}, fmt.Sprintf("decision #%s delivered", strconv.Itoa(number)))
}
