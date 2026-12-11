package dashboard

import (
	"fmt"
	"strings"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/status"
)

// TreesTable is the trees the bot split (#60): each parent, how many sub-issues have closed, and
// who builds them.
func TreesTable(ctx *hctx.Context, state *pyjson.Object) []string {
	var rows []string
	for _, issue := range ctx.GH.ListIssues(config.LabelTree, "open", 300, "") {
		if issue.Has("pull_request") {
			continue
		}
		number := py.MustInt(issue.Get("number"))
		var children []*pyjson.Object
		herr.Catch[*herr.GitHubError](func() { children = ctx.GH.ListSubIssues(number) })
		closed := 0
		for _, child := range children {
			if child.Str("state") == "closed" {
				closed++
			}
		}
		record := status.Record(state, number)
		tree, _ := record.Get("tree").(*pyjson.Object)
		who := config.Title
		if pyjson.Equal(tree.Get("mode"), "split-bot") {
			who = "the night bot"
		}
		done := "—"
		if len(children) > 0 {
			done = barOf(float64(closed)/float64(len(children)), BarCells)
		}
		rows = append(rows, fmt.Sprintf("| #%d | %s | %d of %d closed %s | %s |", number,
			Cell(issue.Get("title"), 50), closed, len(children), done, who))
	}
	if len(rows) == 0 {
		return []string{"No open trees."}
	}
	return append([]string{"| Parent | Title | Sub-issues | Built by |", "|---|---|---|---|"}, rows...)
}

func resultOf(run *pyjson.Object) string {
	conclusion := py.Str(run.Get("conclusion"))
	if mark, ok := Result[conclusion]; ok {
		return mark
	}
	return conclusion
}

// runMark is a run as one mark of the last runs: its result, linked to the run, hovering when it
// started and how long it took.
func runMark(ctx *hctx.Context, run *pyjson.Object, result string) string {
	at := clock.ParseISOValue(run.Get("created_at"))
	title := ""
	if !at.IsZero() {
		title = Local(ctx, at).Format("Mon 15:04") + ", " + took(ctx, run, at)
	}
	if number := py.Str(run.GetOr("run_number", "")); number != "" {
		title = strings.TrimSuffix("run "+number+" · "+title, " · ")
	}
	url := py.OrStr(run.Get("html_url"), "")
	if title == "" && url == "" {
		return result
	}
	return hover(result, title, url)
}

// RunsLine is the workflow's last `RunRows` runs in a line, the newest first: a mark each, linked
// and hovering when it started and how long it took; and, when any of them failed, how many, so a
// run that could not work is seen at a glance. The runs going are the running table's.
func RunsLine(ctx *hctx.Context) []string {
	var runs []*pyjson.Object
	if _, failed := herr.Catch[*herr.GitHubError](func() {
		runs = ctx.GH.ListRuns(config.NightWorkflow, "", RunRows, false)
	}); failed {
		return []string{"🏃 The last runs could not be read."}
	}
	var marks []string
	bad := 0
	for _, run := range upTo(runs, RunRows) {
		result := "🔄"
		if run.Str("status") == "completed" {
			result = resultOf(run)
			if conclusion := run.Str("conclusion"); conclusion != "success" && conclusion != "skipped" {
				bad++
			}
		}
		marks = append(marks, runMark(ctx, run, result))
	}
	if len(marks) == 0 {
		return []string{"🏃 No runs yet."}
	}
	line := fmt.Sprintf("🏃 **Last %s**, newest first: %s", plural(len(marks), "run", "runs"),
		strings.Join(marks, " "))
	if bad > 0 {
		line += fmt.Sprintf(" · ❌ **%d of them did not succeed**: open one to see why", bad)
	}
	return []string{line}
}

func took(ctx *hctx.Context, run *pyjson.Object, created time.Time) string {
	began := clock.ParseISOValue(run.Get("run_started_at"))
	if began.IsZero() {
		began = created
	}
	if run.Str("status") != "completed" {
		return runningFor(ctx, began)
	}
	ended := clock.ParseISOValue(run.Get("updated_at"))
	if ended.IsZero() {
		return "finished"
	}
	t := clock.HumanDelta(ended.Sub(began))
	if t == "now" {
		return "took under a minute"
	}
	return "took " + t
}
