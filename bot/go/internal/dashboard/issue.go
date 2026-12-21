package dashboard

import (
	"fmt"
	"slices"
	"strings"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/cardsets"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/disk"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/memory"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/plan"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/stats"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/status"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/waiting"
)

// View is what both bots' views are drawn from, read from GitHub once per rewrite: the state, the
// open threads, the live lanes, why nothing may start (halted), the queue and subscriptions
// explained, the last runs and the full status text. `runners` is the runners' section drawn from
// the runs `found` (None: `render` reads them; in Go an empty Runners and a nil Found).
type View struct {
	State     *pyjson.Object
	Issues    []*pyjson.Object
	Live      *pyjson.Object
	Halted    string
	Explained *waiting.Explained
	Runs      []string
	Report    string
	Runners   string
	Found     *Found
}

func Look(ctx *hctx.Context) *View {
	state := ctx.Store.Load()
	issues := ctx.GH.ListIssues("", "open", 300, "")
	_, live := status.LanesNow(ctx, state)
	halted := plan.Stops(ctx, state, false)
	explained := waiting.Explain(ctx, state, live, issues, halted)
	runs := RunsLine(ctx)
	report := status.Report(ctx)
	return &View{State: state, Issues: issues, Live: live, Halted: halted, Explained: explained,
		Runs: runs, Report: report}
}

// Section is this bot's section of the shared status issue (#60): Squishy's, drawn by its own
// process and put into the night bot's issue. As the night bot's, it says what needs a person, what
// each lane is doing or exactly why not (its boxes), its queue and its last runs, and nothing twice.
func Section(ctx *hctx.Context) string {
	view := Look(ctx)
	state, issues, live, halted, explained := view.State, view.Issues, view.Live, view.Halted,
		view.Explained
	title, slash := config.Title, config.Slash
	lines := []string{SectionStart, LanesMark_(ctx, state, live, halted), "## 🫧 " + title, ""}
	if halted != "" {
		lines = append(lines, "> [!WARNING]", "> 🛑 **Halted**: "+halted+". Nothing starts until it is lifted.", "")
	}
	lines = append(lines, "> "+Headline(ctx, live, explained), "",
		"<sub>@"+ctx.Cfg.BotLogin+", on its own Claude account and GitHub's runners. `"+slash+
			" status` gives the full status.</sub>", "")
	if rows := DecisionRows(ctx, state, issues, false); len(rows) > 0 {
		lines = append(append(append(lines, DecisionsTitle, ""), rows...), "")
	}
	if rows := JudgedRows(ctx, state, issues); len(rows) > 0 {
		lines = append(append(append(lines, JudgedTitle, ""), rows...), "")
	}
	if rows := HandedRows(ctx, state, issues, false); len(rows) > 0 {
		lines = append(append(append(lines, HandedTitle, ""), rows...), "")
	}
	if running := RunningTable(ctx, state, live, issues); len(running) > 0 {
		lines = append(append(lines, running...), "")
	} else {
		lines = append(lines, NothingRunning, "")
	}
	lines = append(append(lines, LanesBoxes(ctx, state, live, explained.Now)...), "")
	lines = append(append(lines, view.Runs...), "")
	lines = append(append(append(lines, "### Its queue", ""), QueueTable(ctx, explained, issues)...), "")
	if pyjson.Truthy(config.Modes) {
		lines = append(append(append(lines, "### Its trees", ""), TreesTable(ctx, state)...), "")
	}
	return strings.Join(append(lines, SectionEnd), "\n")
}

// NothingRunning stands for the running table when no lane runs.
var NothingRunning = "Nothing is running right now."

var (
	SectionStart = "<!-- jackioh-bot:section -->"
	SectionEnd   = "<!-- /jackioh-bot:section -->"
)

// Fold is `lines` in a dropdown under the heading. It starts open: GitHub can draw a chart blank
// that sat in a closed one.
func Fold(summary string, lines []string) []string {
	return slices.Concat([]string{"<details open><summary>" + summary + "</summary>", ""}, lines,
		[]string{"", "</details>", ""})
}

// Render is the whole issue, each fact once: the time and, in capitals, the work the night bot
// needs (#148); the headline; which lanes are idle and exactly why (#3659, #5731); what needs a
// person, when anything does; what each lane is doing, as a table and as boxes, with the last runs
// in a line; every runner, as boxes (redrawn every minute); the queue; each subscription's usage,
// caps and hours, folded; the statistics; each other bot's section (`extra`); then the full status
// folded (or a line saying where to read it, `fit`).
func Render(ctx *hctx.Context, extra []string /* = () */, statistics string /* = "" */, view *View /* = None */, full bool /* = True */) string {
	if view == nil {
		view = Look(ctx)
	}
	state, issues, live, halted, explained := view.State, view.Issues, view.Live, view.Halted,
		view.Explained
	updated := Local(ctx, ctx.Now()).Format("2006-01-02 15:04 MST")
	lines := []string{"**Last updated at " + updated + "**", ""}
	// Then, in capitals, whether the night bot wants more hard or medium work (#148).
	lines = append(lines, NeedsWork(ctx, state, explained, extra)...)
	lines = append(lines, "# 🤖 "+Title, "")
	if halted != "" {
		lines = append(lines, "> [!WARNING]", "> 🛑 **Halted**: "+halted+". Nothing starts until it is lifted.",
			"")
	}
	lines = append(lines, "> "+Headline(ctx, live, explained), "")
	// What a person can act on first: the idle lanes and why (#3659), then what only a person can
	// unblock (#2986, #3009).
	lines = append(lines, ExcessSection(ctx, state, explained, extra, issues)...)
	lines = append(lines, DecisionsSection(ctx, state, issues)...)
	lines = append(lines, "## ⚡ Working now", "")
	if table := RunningTable(ctx, state, live, issues); len(table) > 0 {
		lines = append(append(lines, table...), "")
	} else {
		lines = append(lines, NothingRunning, "")
	}
	lines = append(append(lines, LanesBoxes(ctx, state, live, explained.Now)...), "")
	lines = append(append(lines, view.Runs...), "")
	runners := view.Runners
	if runners == "" {
		runners = RunnersSection(ctx, state, nil, defaultRoom)
	}
	lines = append(lines, runners, "")
	lines = append(lines, "## 📋 Queue", "", QueueLegend(ctx.Cfg.Pool), "")
	lines = append(append(lines, QueueTable(ctx, explained, issues)...), "")
	lines = append(lines, "## 🔋 Usage", "")
	usage := []string{"<details><summary>Each subscription's usage against its caps, its models and " +
		"its hours</summary>", ""}
	usage = append(append(usage, SubscriptionTable(ctx, state, live, explained.Now)...), "", "</details>", "")
	lines = append(lines, usage...)
	for _, line := range []string{UsageIssueLine(state), disk.Line(state), memory.Line(state, ctx.Now())} {
		if line != "" {
			lines = append(lines, line, "")
		}
	}
	if statistics != "" {
		lines = append(lines, strings.TrimSpace(statistics), "")
	}
	for _, part := range extra {
		lines = append(lines, "---", "", strings.TrimSpace(part), "")
	}
	lines = append(lines, "---", "", fmt.Sprintf("<sub>`bot-status` rewrites this issue every %s, "+
		"its runners every %s and its statistics every %s. Times are Central; hover one to see how "+
		"long it ran.</sub>", minutes(EveryMinutes), minutes(RunnersMinutes),
		minutes(int(stats.StatsEvery/time.Minute))), "")
	if full {
		lines = append(lines, "<details><summary>The full status</summary>", "", view.Report, "",
			"</details>")
	} else {
		lines = append(lines, "<sub>"+FullLeftOut+"</sub>")
	}
	lines = append(lines, "", Marker)
	return strings.Join(lines, "\n")
}

// UsageIssueKey is where the state file keeps the usage issue (#2749, `usage.DrawIssue`): its
// number and whether it is pinned.
var UsageIssueKey = "usage_issue"

// UsageIssueText is the status issue's one line about the usage issue, with its number.
var UsageIssueText = "📈 How each subscription's usage works out over time, its charts and the tuning suggestions: #%d."

func UsageIssueLine(state *pyjson.Object) string {
	number, err := py.Int(state.Obj(UsageIssueKey).Get("issue"))
	if err != nil || number <= 0 {
		return ""
	}
	return fmt.Sprintf(UsageIssueText, number)
}

// FullLeftOut stands at the foot of the issue when the full status is left out for room (`fit`).
var FullLeftOut = "The full status is left out to keep this issue under GitHub's limit: " +
	"`" + config.Slash + " status` gives it."

// Fit is the body while it would pass GitHub's limit on an issue's body: without the full status,
// then fewer merged pull requests in the statistics, then fewer busy runners (`room`), and the
// statistics last of all.
func Fit(ctx *hctx.Context, view *View, extra []string, draw func(int) string) string {
	body := Render(ctx, extra, draw(ShownSteps[0]), view, true)
	if py.Len(body) <= MaxBody {
		return body
	}
	for _, shown := range ShownSteps {
		body = Render(ctx, extra, draw(shown), view, false)
		if py.Len(body) <= MaxBody {
			return body
		}
	}
	body = room(ctx, view, body, func() string {
		return Render(ctx, extra, draw(ShownSteps[len(ShownSteps)-1]), view, false)
	})
	if py.Len(body) <= MaxBody {
		return body
	}
	return Render(ctx, extra, "", view, true)
}

// room is `body` drawn `again` with the runners section cut to the room the rest leaves, when it
// would pass GitHub's limit; as it was otherwise, or with no section.
func room(ctx *hctx.Context, view *View, body string, again func() string) string {
	if py.Len(body) <= MaxBody || view.Runners == "" {
		return body
	}
	left := MaxBody - (py.Len(body) - py.Len(view.Runners))
	view.Runners = RunnersSection(ctx, view.State, view.Found, left)
	return again()
}

// Trusted: `issue` was opened by the bot or someone on the trust list, so its body is the bot's to
// rewrite (the status issue's, and the usage issue's, `usage.FindIssue`).
func Trusted(ctx *hctx.Context, issue *pyjson.Object) bool {
	user := issue.Obj("user")
	login := py.OrStr(user.Get("login"), "")
	if strings.ToLower(login) == strings.ToLower(ctx.Cfg.BotLogin) {
		return true
	}
	var userID *int
	if id := user.Get("id"); id != nil {
		if n, err := py.Int(id); err == nil {
			userID = &n
		}
	}
	return ctx.Trust.Level(login, userID, py.OrStr(issue.Get("author_association"), "")) >= 1
}

// Find is the open status issue: the one the state file names, or one to adopt.
func Find(ctx *hctx.Context, state *pyjson.Object) *pyjson.Object {
	if number := state.Obj("dashboard").Get("issue"); pyjson.Truthy(number) {
		var named *pyjson.Object
		herr.Catch[*herr.GitHubError](func() {
			issue := ctx.GH.GetIssue(py.MustInt(number))
			if pyjson.Equal(issue.Get("state"), "open") && !issue.Has("pull_request") {
				named = issue
			}
		})
		if named != nil {
			return named
		}
	}
	for _, issue := range ctx.GH.ListIssues("", "open", 300, "") {
		if !issue.Has("pull_request") && pyjson.Equal(issue.Get("title"), Title) &&
			strings.Contains(py.OrStr(issue.Get("body"), ""), Marker) && Trusted(ctx, issue) {
			return issue
		}
	}
	return nil
}

// labelled puts any of `Labels` it lacks on the status issue (`tracking`, #2748).
func labelled(ctx *hctx.Context, issue *pyjson.Object) {
	names := map[string]bool{}
	for _, label := range pyjson.Objs(issue.GetOr("labels", []any{})) {
		names[py.OrStr(label.Get("name"), "")] = true
	}
	var missing []string
	for _, label := range Labels {
		if !names[label] {
			missing = append(missing, label)
		}
	}
	if len(missing) > 0 {
		ctx.GH.AddLabels(py.MustInt(issue.Get("number")), missing)
	}
}

// Update is update; a variable for the tests.
var Update = update

// Looked is given each rewrite's view once done (or failed), by `update`: the usage history
// records its tick from it (`usage.Recorder.Tick`, #2749), so a tick reads nothing twice. nil
// outside the loop.
var Looked func(ctx *hctx.Context, view *View)

// update rewrites the status issue, opening and pinning it first if there is none. `extra` are
// the other bots' sections (`section`).
//
// With `stats`, the issue carries the statistics (`stats.block`): counted afresh when
// `STATS_EVERY` has passed (or `force_stats`, or the issue has none yet, or the kept block no
// longer fits), with `stats_extra` drawing the other bots' records; otherwise the block the issue
// holds is kept, so a rewrite costs a few calls, not a count's hundreds. In the status loop
// (`Counts` set, #3675) a rewrite never counts: it draws the newest count, or keeps the block
// until the first. A body that would not change is not written. Without `stats`
// (bot-commands.yml's rewrite after a sweep) nothing is counted and the block is kept while it
// fits. A count reads which set's cards win most from production once a day
// (`cardsets.section`). A nil `statsExtra` is no other bot's record.
func update(ctx *hctx.Context, extra []string /* = () */, withStats bool /* = False */, statsExtra func() []string /* = tuple */, forceStats bool /* = False */, readCards cardsets.Fetch /* = None */) string {
	if statsExtra == nil {
		statsExtra = func() []string { return nil }
	}
	view := Look(ctx)
	if Looked != nil {
		defer Looked(ctx, view)
	}
	view.Found = ReadRunners(ctx)
	state := view.State
	issue := Find(ctx, state)
	if issue != nil {
		labelled(ctx, issue)
		Explain(ctx, py.MustInt(issue.Get("number")), state)
	}
	view.Runners = RunnersSection(ctx, state, view.Found, defaultRoom)
	bodyNow := ""
	if issue != nil {
		bodyNow = py.OrStr(issue.Get("body"), "")
	}
	kept := stats.Kept(bodyNow) // "" is None: a kept block is never empty
	note := ""

	count := func() (string, string) {
		return counted(ctx, view, extra, statsExtra,
			cardsets.Section(ctx, state, cardsets.Kept(bodyNow), readCards))
	}
	// In the status loop the statistics are counted on a goroutine (`Counts`, #3675): the rewrite
	// draws the newest count, or keeps the block until there is one.
	looped := withStats && Counts != nil
	var held *Count
	fresh := false
	if looped {
		held, fresh = Counts.Newest()
	}
	var body string
	switch {
	case held != nil:
		body = Fit(ctx, view, extra, func(shown int) string { return held.Blocks[shown] })
		if fresh {
			note = ", with the statistics counted afresh"
		}
	case withStats && !looped && (forceStats || kept == "" || stats.Due(ctx, state)):
		body, note = count()
	case kept != "":
		body = Render(ctx, extra, kept, view, true)
		// Without the full status, then fewer runners listed, as `fit` makes room, not a count again.
		if py.Len(body) > MaxBody {
			body = Render(ctx, extra, kept, view, false)
		}
		body = room(ctx, view, body, func() string { return Render(ctx, extra, kept, view, false) })
		if py.Len(body) > MaxBody {
			if withStats && !looped {
				body, note = count()
			} else {
				body, note = Render(ctx, extra, "", view, true), ""
			}
		}
	default:
		body = Render(ctx, extra, "", view, true)
	}
	var number int
	var done string
	if issue == nil {
		issue = ctx.GH.CreateIssue(Title, body, Labels)
		number = py.MustInt(issue.Get("number"))
		done = fmt.Sprintf("opened #%d", number)
		if exc, failed := herr.Catch[*herr.GitHubError](func() {
			ctx.GH.PinIssue(py.OrStr(issue.Get("node_id"), ""))
		}); failed {
			done += fmt.Sprintf("; could not pin it (%d): pin it by hand", exc.Status)
		} else {
			done += " and pinned it"
		}
		Explain(ctx, number, state) // the next rewrite links it
	} else if number = py.MustInt(issue.Get("number")); body == bodyNow {
		// Nothing changed (its times are clock times, which stay true): no write (#3675).
		done = fmt.Sprintf("#%d is as it was, so it was not rewritten", number)
	} else {
		ctx.GH.UpdateIssue(number, pyjson.New("body", body))
		done = fmt.Sprintf("rewrote #%d", number)
	}
	if !pyjson.Equal(state.Obj("dashboard").Get("issue"), number) {
		ctx.Store.Update(func(s *pyjson.Object) any {
			s.Set("dashboard", pyjson.New("issue", number))
			return nil
		}, "dashboard issue")
	}
	return done + note
}

func counted(ctx *hctx.Context, view *View, extra []string, statsExtra func() []string,
	cards string /* = "" */) (string, string) {
	facts := stats.Collect(ctx)
	others := statsExtra()
	body := Fit(ctx, view, extra, func(shown int) string {
		return stats.Block(ctx, facts, shown, others, cards)
	})
	stats.Counted(ctx)
	return body, ", with the statistics counted afresh"
}

func minutes(n int) string {
	if n == 1 {
		return "minute"
	}
	return fmt.Sprintf("%d minutes", n)
}
