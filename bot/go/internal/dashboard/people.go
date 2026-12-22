package dashboard

// The status issue's "Needs a person" section (#2986, section 3; #3009), drawn only when there is
// something in it: every open item labelled `human required`, and since when the bot handed it over
// (its `archived` entry); and the items labelled `bot:blocked`. The night bot draws it near the top
// of the issue, and Squishy its own table at the top of its section.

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

// PeopleHeading is the section's heading; HandedTitle heads its table.
var (
	PeopleHeading = "## 🙋 Needs a person"
	HandedTitle   = "**🙋 Handed to a person**"
)

// PeopleSection is what only a person can unblock, or nothing when there is none: the items handed
// to a person, and those waiting for one (`bot:blocked`, `WaitingForPeople`).
func PeopleSection(ctx *hctx.Context, state *pyjson.Object, issues []*pyjson.Object) []string {
	var lines []string
	if rows := HandedRows(ctx, state, issues, true); len(rows) > 0 {
		lines = append(append(append(lines, HandedTitle, ""), rows...), "")
	}
	if people := WaitingForPeople(issues); people != "" {
		lines = append(lines, people, "")
	}
	if len(lines) == 0 {
		return nil
	}
	return append([]string{PeopleHeading, ""}, lines...)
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
		rows = append(rows, fmt.Sprintf("| %s | %s | %s |", item, plan.LocalClock(ctx, at),
			clock.HumanDelta(ctx.Now().Sub(at))))
	}
	if len(rows) == 2 {
		return nil
	}
	return rows
}
