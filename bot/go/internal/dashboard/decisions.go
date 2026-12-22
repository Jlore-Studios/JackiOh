package dashboard

// The status issue's "Needs a person" section (#2986, section 3; #3009), drawn only when there is
// something in it: every open item labelled `needs decision` (a question, never a hand-over), how
// long it has waited and when it goes ahead on its default (or why it never does); every open item
// whose question the decision judge answered while a reply may still overrule it (#8630); every open item
// labelled `human required`, and since when the bot handed it over (its `archived` entry); and the
// items labelled `bot:blocked`. The night bot draws it near the top of the issue, and Squishy its
// own tables at the top of its section; another bot's item is named, and its own section says when.

import (
	"fmt"
	"strconv"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/plan"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/queue"
)

// DecisionsHeading is the section's heading; DecisionsTitle, JudgedTitle and HandedTitle head its tables.
var (
	DecisionsHeading = "## 🙋 Needs a person"
	DecisionsTitle   = "**❓ Waiting for a decision**"
	JudgedTitle      = "**⚖️ Decided by the judge** (a reply overrules it)"
	HandedTitle      = "**🙋 Handed to a person**"
)

// JudgedRows is each open item in `issues` whose question the decision judge answered (#8630,
// `queue.JudgedKey`) while a person may still overrule it: the option it chose and until when a reply
// overrules it. None with `decision_judge` off and nothing judged.
func JudgedRows(ctx *hctx.Context, state *pyjson.Object, issues []*pyjson.Object) []string {
	rows := []string{"| Item | Chose | Overrule by |", "|---|---|---|"}
	for _, issue := range issues {
		number := py.MustInt(py.Or(issue.Get("number"), 0))
		judged := queue.JudgedOf(state.Obj("items").Obj(strconv.Itoa(number)))
		if judged == nil {
			continue
		}
		until := "until it closes"
		if at := clock.ParseISOValue(judged.Get("until")); !at.IsZero() {
			until = plan.DecisionClock(ctx, at)
		}
		rows = append(rows, fmt.Sprintf("| #%d %s | option %d of %d | %s |", number, Cell(issue.Get("title"), 60),
			py.MustInt(py.Or(judged.Get("choice"), 0)), len(pyjson.List(judged.Get("options"))), until))
	}
	if len(rows) == 2 {
		return nil
	}
	return rows
}

// NeverPerson is what the section says of a stop only a person can unblock.
var NeverPerson = "never: only a person can do this"

// DecisionRows is the section's table: each open item in `issues` labelled `needs decision`, this
// bot's with how long it has waited and when it goes ahead, another's by name; `others` lists
// another bot's too.
func DecisionRows(ctx *hctx.Context, state *pyjson.Object, issues []*pyjson.Object, others bool) []string {
	rows := []string{"| Item | Waiting | Goes ahead |", "|---|---|---|"}
	for _, issue := range issues {
		if names := queue.LabelNames(issue); !names[config.LabelNeedsDecision] || names[config.LabelHumanRequired] {
			continue // a hand-over is no question (#3009): it is in the list below
		}
		number := py.MustInt(py.Or(issue.Get("number"), 0))
		decision := queue.DecisionOf(state.Obj("items").Obj(strconv.Itoa(number)))
		item := fmt.Sprintf("#%d %s", number, Cell(issue.Get("title"), 60))
		if decision == nil {
			if !others {
				continue
			}
			// Not this bot's item: another bot's names it, and one only people can unblock
			// (`human`, `human required`) says so even when no bot's owning label is on it.
			whose := "—"
			if other := queue.Owner(issue); other != nil {
				whose = other.Name + "'s: its section says"
			} else if queue.IsHuman(queue.LabelNames(issue)) {
				whose = NeverPerson
			}
			rows = append(rows, fmt.Sprintf("| %s | — | %s |", item, whose))
			continue
		}
		waited := clock.HumanDelta(ctx.Now().Sub(clock.ParseISOValue(decision.Get("asked_at"))))
		when := goesAhead(ctx, decision)
		if queue.IsHuman(queue.LabelNames(issue)) {
			when = NeverPerson // `human`, `human required`: people's, whatever its default
		}
		rows = append(rows, fmt.Sprintf("| %s | %s | %s |", item, waited, when))
	}
	if len(rows) == 2 {
		return nil
	}
	return rows
}

func goesAhead(ctx *hctx.Context, decision *pyjson.Object) string {
	ends := clock.ParseISOValue(decision.Get("ends"))
	switch {
	case decision.Truthy("human_required"):
		return NeverPerson
	case decision.Truthy("replied"):
		// #2986 kept a trusted comment here and waited; #3009 takes it as the answer.
		return fmt.Sprintf("now: @%s answered, so it is queued again with the answer (at the next sweep)",
			py.Str(decision.Get("replied")))
	case !queue.HasDefault(decision):
		return "never: it names no default, so it waits for a person's answer"
	case ends.IsZero():
		return "never: `decision_wait_hours` is 0"
	case !ctx.Now().Before(ends):
		return fmt.Sprintf("now, on option %d, its default (at the next sweep)", py.MustInt(decision.Get("default")))
	}
	return fmt.Sprintf("%s (in %s), on option %d, its default", plan.DecisionClock(ctx, ends),
		clock.HumanDelta(ends.Sub(ctx.Now())), py.MustInt(decision.Get("default")))
}

// DecisionsSection is what only a person can unblock, or nothing when there is none: the items
// waiting for a decision (when each goes ahead on its default, or that it never does), those handed
// to a person, and those waiting for one (`bot:blocked`, `WaitingForPeople`).
func DecisionsSection(ctx *hctx.Context, state *pyjson.Object, issues []*pyjson.Object) []string {
	var lines []string
	if rows := DecisionRows(ctx, state, issues, true); len(rows) > 0 {
		lines = append(append(append(lines, DecisionsTitle, ""), rows...), "")
	}
	if rows := JudgedRows(ctx, state, issues); len(rows) > 0 {
		lines = append(append(append(lines, JudgedTitle, ""), rows...), "")
	}
	if rows := HandedRows(ctx, state, issues, true); len(rows) > 0 {
		lines = append(append(append(lines, HandedTitle, ""), rows...), "")
	}
	if people := WaitingForPeople(issues); people != "" {
		lines = append(lines, people, "")
	}
	if len(lines) == 0 {
		return nil
	}
	return append([]string{DecisionsHeading, ""}, lines...)
}

// HandedRows is each open item in `issues` labelled `human required`, and since when this bot
// handed it over (its `archived` entry); with `others`, one this bot did not hand over too, with
// no date.
func HandedRows(ctx *hctx.Context, state *pyjson.Object, issues []*pyjson.Object, others bool) []string {
	rows := []string{"| Item | Since | For |", "|---|---|---|"}
	for _, issue := range issues {
		if !queue.LabelNames(issue)[config.LabelHumanRequired] {
			continue
		}
		number := py.MustInt(py.Or(issue.Get("number"), 0))
		item := fmt.Sprintf("#%d %s", number, Cell(issue.Get("title"), 60))
		archived := queue.ArchivedOf(state.Obj("items").Obj(strconv.Itoa(number)))
		if archived == nil {
			if others {
				rows = append(rows, fmt.Sprintf("| %s | — | — |", item))
			}
			continue
		}
		at := clock.ParseISOValue(archived.Get("at"))
		rows = append(rows, fmt.Sprintf("| %s | %s | %s |", item, plan.DecisionClock(ctx, at),
			clock.HumanDelta(ctx.Now().Sub(at))))
	}
	if len(rows) == 2 {
		return nil
	}
	return rows
}
