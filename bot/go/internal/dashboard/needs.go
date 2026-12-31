package dashboard

import (
	"fmt"
	"strings"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/gh"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/plan"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/providers"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/waiting"
)

// The needs issue (#10499): **Night bot needs new work**, one issue for the hard and the medium work the night
// bot is short of. The status loop opens it once lanes want work and a suggestion survey runs to fill them,
// rewrites it as the counts change, and closes it once every lane that may start has had work for `EnoughFor`.
// The same issue is reopened the next time. One a person closes stays closed until the bot has had enough work
// in between.

// NeedsTitle and NeedsMarker are the needs issue's title and the marker it is found again by.
var (
	NeedsTitle  = "Night bot needs new work"
	NeedsMarker = "<!-- jackioh-bot:needs-work -->"
)

// NeedsKey is where the state file keeps the needs issue: its number (`issue`), whether the loop has it open
// (`open`), whether a person closed it (`muted`), and since when the bot has had enough work (`enough_since`).
var NeedsKey = "needs_issue"

// EnoughFor is how long every lane must have had work before the issue closes, so a lane between two runs
// does not close and reopen it.
var EnoughFor = 30 * time.Minute

// NeedsBoth is the status issue's one line while the needs issue is open.
var NeedsBoth = "> ## 🔴 NIGHT-BOT NEEDS NEW WORK: %s (#%d)"

// Short is how many more hard and how many more medium issues the night bot could work on now.
type Short struct{ Hard, Medium int }

func (s Short) none() bool { return s.Hard == 0 && s.Medium == 0 }

// text is the counts in words: "3 hard and 2 medium issues".
func (s Short) text() string {
	switch {
	case s.Medium == 0:
		return plural(s.Hard, "hard issue", "hard issues")
	case s.Hard == 0:
		return plural(s.Medium, "medium issue", "medium issues")
	}
	return fmt.Sprintf("%d hard and %s", s.Hard, plural(s.Medium, "medium issue", "medium issues"))
}

// spareWork counts the spare lanes by the work they want (`plan.Spare`): a strong seat's hard, a medium
// model's medium. Not known when nothing may start (halted, or no plan to read).
func spareWork(ctx *hctx.Context, state *pyjson.Object, explained *waiting.Explained, others []string) (Short, bool) {
	if explained.Halted != "" || explained.After == nil {
		return Short{}, false
	}
	after := *explained.After
	after.Shared = othersOnGitHub(others)
	var short Short
	for _, s := range plan.Spare(ctx, state, &after, false) {
		if s.Hard {
			short.Hard += s.Lanes
		} else {
			short.Medium += s.Lanes
		}
	}
	return short, true
}

// wanted is `spareWork` with the lanes the live surveys hold counted too, and how many those are: a survey runs
// only for want of an issue, so the lane it fills still wants one.
func wanted(ctx *hctx.Context, state *pyjson.Object, explained *waiting.Explained, others []string) (Short, int, bool) {
	short, known := spareWork(ctx, state, explained, others)
	if !known {
		return short, 0, false
	}
	pool, surveys := ctx.Cfg.Pool, 0
	for lane, id := range explained.After.Held {
		p := pool.Get(id)
		if !plan.IsSurveyLane(lane) || p == nil {
			continue
		}
		surveys++
		if best := pool.BestSeat(p, "medium"); best != nil && providers.TierAtLeast(best.Tier, "strong") {
			short.Hard++
		} else {
			short.Medium++
		}
	}
	return short, surveys, true
}

// needsOpen is the needs issue's number while the loop has it open, or 0.
func needsOpen(state *pyjson.Object) int {
	record := state.Obj(NeedsKey)
	number, err := py.Int(record.Get("issue"))
	if err != nil || !record.Truthy("open") {
		return 0
	}
	return number
}

// needsBody is the needs issue while it is open.
func needsBody(ctx *hctx.Context, short Short) string {
	lines := []string{"The night bot has lanes with nothing to build, so it is making suggestions of its own to " +
		"fill them. It could take **" + short.text() + "** now.", ""}
	if short.Hard > 0 {
		lines = append(lines, "- 🔴 **Hard**: "+plural(short.Hard, "issue", "issues")+
			" labeled `"+config.LabelBuild+"` and `difficulty:hard`")
	}
	if short.Medium > 0 {
		lines = append(lines, "- 🟡 **Medium**: "+plural(short.Medium, "issue", "issues")+
			" labeled `"+config.LabelBuild+"` and `difficulty:medium`")
	}
	return strings.Join(append(lines, "",
		fmt.Sprintf("[Open an issue](%s/%s/issues/new/choose), or add the labels to one that is waiting.",
			ctx.Cfg.ServerURL, ctx.Cfg.Repo), "",
		fmt.Sprintf("<sub>The bot keeps these counts current, and closes this issue once every lane that may start "+
			"has had work for %d minutes. It opens it again the next time it runs short. Close it yourself and it "+
			"stays closed until then.</sub>", int(EnoughFor.Minutes())), "", NeedsMarker), "\n")
}

// needsDone is the needs issue's body once it closes.
func needsDone() string {
	return NeedsNone + "\n\n<sub>This issue opens again the next time the bot runs short.</sub>\n\n" + NeedsMarker
}

// keepNeeds opens, rewrites or closes the needs issue, and says what it did ("" for nothing). A failed call
// leaves the state as it was, and the next rewrite tries again.
func keepNeeds(ctx *hctx.Context, view *View, others []string) string {
	done := ""
	if exc, failed := herr.Catch[*herr.GitHubError](func() { done = needs(ctx, view, others) }); failed {
		return fmt.Sprintf("; the needs issue failed (%d)", exc.Status)
	}
	return done
}

func needs(ctx *hctx.Context, view *View, others []string) string {
	state := view.State
	short, surveys, known := wanted(ctx, state, view.Explained, others)
	if !known {
		return ""
	}
	record := state.Obj(NeedsKey)
	number, _ := py.Int(record.Get("issue"))
	open, muted := record.Truthy("open"), record.Truthy("muted")
	since := py.OrStr(record.Get("enough_since"), "")

	var issue *pyjson.Object
	if number > 0 && (open || muted) {
		if issue = readNeeds(ctx, number); issue == nil {
			number, open, muted = 0, false, false // deleted
		} else {
			open = pyjson.Equal(issue.Get("state"), "open")
			muted = !open // a person closed it, or opened it again
		}
	}

	settled := false
	switch now := ctx.Now(); {
	case !short.none() || !(open || muted):
		since = ""
	case since == "":
		since = clock.ISO(now)
	default:
		settled = now.Sub(clock.ParseISO(since)) >= EnoughFor
	}

	done := ""
	switch {
	case settled:
		if open {
			ctx.GH.UpdateIssue(number, pyjson.New("body", needsDone(), "state", "closed", "state_reason", "completed"))
			done = fmt.Sprintf("; closed #%d, there is enough work", number)
		}
		open, muted, since = false, false, ""
	case short.none():
	case open:
		if body := needsBody(ctx, short); py.OrStr(issue.Get("body"), "") != gh.WithMarker(body) {
			ctx.GH.UpdateIssue(number, pyjson.New("body", body))
			done = fmt.Sprintf("; rewrote #%d, the work it needs", number)
		}
	case !muted && surveys > 0:
		if number == 0 || readNeeds(ctx, number) == nil {
			number = findNeeds(ctx)
		}
		if number == 0 {
			number = py.MustInt(ctx.GH.CreateIssue(NeedsTitle, needsBody(ctx, short), Labels).Get("number"))
		} else {
			ctx.GH.UpdateIssue(number, pyjson.New("body", needsBody(ctx, short), "state", "open"))
		}
		open = true
		done = fmt.Sprintf("; opened #%d, the work it needs", number)
	}

	fresh := pyjson.New()
	if number > 0 {
		fresh = pyjson.New("issue", number, "open", open, "muted", muted, "enough_since", since)
	}
	if !(record.Len() == 0 && fresh.Len() == 0) && !pyjson.Equal(record, fresh) {
		ctx.Store.Update(func(s *pyjson.Object) any {
			s.Set(NeedsKey, fresh)
			return nil
		}, "needs issue")
		state.Set(NeedsKey, fresh) // this rewrite's view draws it
	}
	return done
}

// readNeeds is the needs issue as GitHub has it, or nil when it was deleted.
func readNeeds(ctx *hctx.Context, number int) *pyjson.Object {
	var issue *pyjson.Object
	exc, failed := herr.Catch[*herr.GitHubError](func() { issue = ctx.GH.GetIssue(number) })
	if failed && exc.Status != 404 && exc.Status != 410 {
		panic(exc)
	}
	return issue
}

// findNeeds is a needs issue the state file lost, open or closed, or 0: one with its labels, title and marker
// by the bot or someone on the trust list (`Trusted`).
func findNeeds(ctx *hctx.Context) int {
	for _, issue := range ctx.GH.ListIssues(strings.Join(Labels, ","), "all", 300, "") {
		if !issue.Has("pull_request") && pyjson.Equal(issue.Get("title"), NeedsTitle) &&
			strings.Contains(py.OrStr(issue.Get("body"), ""), NeedsMarker) && Trusted(ctx, issue) {
			return py.MustInt(issue.Get("number"))
		}
	}
	return 0
}
