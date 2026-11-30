// Package dashboard is bot/harness/dashboard.py: the pinned status issue (#148), which the
// `bot-status` loop rewrites every two minutes with what the night bot is doing and has done, on a
// clock of its own: the sweep, its deliveries, the statistics count and the runner gate each run on
// a goroutine of their own (#3675), so none holds the issue up.
//
// It opens with its date, a bar chart of how far the gather lane has played on GitHub's runners
// (`progress`), a headline (what runs, what waits and on what, which subscriptions can start work),
// the excess compute (`ExcessSection`, #3659: spare lanes, so whether people should open more
// issues, and of which difficulty), then the same facts as `/harness status` (`status.py`): what
// each lane is doing and a timeline of the runs going now; every subscription as a box with what it
// is doing or why not, and its usage; every subscription's lanes, held and open, Squishy's too
// (`lanes_table`); the queue, each item with the tier its difficulty needs and what it waits for
// (`waiting.py`, the planner's own rules on the lanes held now); usage as bars and charts against
// the caps; the last runs; the statistics (`stats.py`: the last six hours, day, week and all time,
// counted every 10 minutes and kept between, with which set's cards win most, `cardsets.py`, read
// from production once a day); and the full status text folded underneath (left out first when the
// issue would pass GitHub's limit, `fit`). Times are clock times, which stay true between rewrites;
// hovering one shows how long the run had been going when the issue was written. Editing an issue's
// body notifies nobody, so the rewrites stay quiet. The issue's number is kept in the state file;
// when it is missing or the issue was closed, an open issue with the title and the marker, opened
// by the bot or someone on the trust list, is adopted, or a new one is opened and pinned.
//
// Every runner has a section too, low in the issue (`runners_section`): each job a runner holds,
// the step it is on and what it is for, and the jobs queued for one, as boxes and as a table, with
// the gather workflow's state (`read_runners`). Between rewrites the loop redraws that section and
// the progress chart every minute (`refresh_runners`). What each runner and workflow is for changes
// only with the pool or the workflows, so it is a comment on the issue (`explain`).
//
// Squishy (#60) has a section of its own, apart from the night bot's: Squishy's own process draws
// it (`section`), the night bot's status loop runs that process each tick and puts the section in
// (`update`'s `extra`), so each bot's facts come from its own state and labels. Its record goes in
// the statistics, folded (`stats.bot_section`).
//
// The live lanes (`dict[int, str]` in the Python, item number to provider id) are a *pyjson.Object
// keyed by the item's number in decimal, in the Python dict's order.
package dashboard

import (
	"fmt"
	"regexp"
	"slices"
	"sort"
	"strconv"
	"strings"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/plan"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/providers"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/queue"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/stats"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/status"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/waiting"
)

var Title = "Night bot status"

var Marker = "<!-- jackioh-bot:dashboard -->"

// Labels are the status issue's labels, `tracking` among them (#2748), which keeps every queue
// path off it; `update` puts any it lacks on the issue it finds.
var Labels = []string{"night bot", config.LabelTracking}

// EveryMinutes is how often the `bot-status` loop rewrites the issue (`REWRITE_EVERY_SECONDS` in
// bot-status.yml, #3675).
var EveryMinutes = 2

// MaxBody: GitHub refuses an issue body over 65,536 characters; the issue keeps under this
// (`fit`). A variable the tests replace.
var MaxBody = 65_000

// defaultRoom is `runners_section`'s default `room`: MAX_BODY as the Python defined the function.
var defaultRoom = MaxBody

var (
	QueueRows = 15
	RunRows   = 8
	BarCells  = 10
	BoxCells  = 5
)

var Result = map[string]string{"success": "✅", "failure": "❌", "cancelled": "⏹️", "skipped": "⏭️",
	"timed_out": "⌛", "startup_failure": "❌"}

// ShownSteps is how the statistics block shrinks when the issue would pass `MAX_BODY`.
var ShownSteps = []int{stats.MergesShown, py.FloorDiv(stats.MergesShown, 2), 10, 0}

func Local(ctx *hctx.Context, at time.Time) time.Time {
	if at.IsZero() {
		panic(noneAttr("astimezone"))
	}
	return at.In(clock.Zone(ctx.Cfg.Timezone))
}

func clockText(ctx *hctx.Context, at time.Time) string {
	local, today := Local(ctx, at), Local(ctx, ctx.Now())
	ly, lm, ld := local.Date()
	ty, tm, td := today.Date()
	if ly == ty && lm == tm && ld == td {
		return local.Format("15:04")
	}
	return local.Format("Mon 15:04")
}

// hover is `text` that shows `title` when hovered: a link when there is somewhere to go, else a
// span (GitHub keeps `title` on both, and strips `<abbr>`).
func hover(text, title, url string) string {
	if url != "" {
		return "[" + text + "](" + url + ` "` + strings.ReplaceAll(title, `"`, "'") + `")`
	}
	return `<span title="` + htmlEscape(title) + `">` + text + "</span>"
}

func runningFor(ctx *hctx.Context, since time.Time) string {
	written := clockText(ctx, ctx.Now())
	elapsed := clock.HumanDelta(ctx.Now().Sub(since))
	if elapsed == "now" {
		return "just started when this was written at " + written
	}
	return "running " + elapsed + " when this was written at " + written
}

func runURL(ctx *hctx.Context, runID any) string {
	if !pyjson.Truthy(runID) || strings.HasPrefix(py.Str(runID), "pending:") {
		return "" // the status loop started it and has not found its run yet (#1455)
	}
	return ctx.Cfg.ServerURL + "/" + ctx.Cfg.Repo + "/actions/runs/" + py.Str(runID)
}

func Cell(text any, limit int /* = 70 */) string {
	flat := strings.ReplaceAll(strings.Join(strings.Fields(py.OrStr(text, "")), " "), "|", `\|`)
	if py.Len(flat) <= limit {
		return flat
	}
	return py.SliceTo(flat, limit-1) + "…"
}

// Bar is `▰▰▰▱▱▱▱▱▱▱ 30%`, or a dash with no reading (nil).
func Bar(fraction *float64, cells int /* = BAR_CELLS */) string {
	if fraction == nil {
		return "—"
	}
	f := *fraction // min(max(float(fraction), 0.0), 1.0), Python's way round with NaN and -0.0
	if 0.0 > f {
		f = 0.0
	}
	if 1.0 < f {
		f = 1.0
	}
	full := py.Round(f * float64(cells))
	return strings.Repeat("▰", full) + strings.Repeat("▱", max(0, cells-full)) + " " + py.Percent(f, 0)
}

func barOf(fraction float64, cells int) string { return Bar(&fraction, cells) }

// windowReading is a usage window as (used now, when it reset since the reading, what the reading
// said, whether there is one). Used now is 0 once the window has reset since the reading, or none
// with no reading or one from before the plan changed.
func windowReading(ctx *hctx.Context, provider *providers.Provider, entry *pyjson.Object,
	window string) (used float64, reset time.Time, read float64, ok bool) {
	usage := providers.CurrentUsage(provider, entry)
	reading, _ := usage.Get(window).(*pyjson.Object)
	if reading == nil {
		return 0, time.Time{}, 0, false
	}
	read, err := py.Float(reading.GetOr("utilization", 0))
	if err != nil {
		return 0, time.Time{}, 0, false
	}
	resets := clock.ParseISOValue(reading.Get("resets_at"))
	if !resets.IsZero() && !resets.After(ctx.Now()) {
		return 0.0, resets, read, true
	}
	return read, time.Time{}, read, true
}

// doing is what a held lane is doing: its verb (`building`), the item (`#37`, or `survey`), and
// since when.
func doing(state *pyjson.Object, number int) (string, string, time.Time) {
	record := status.Record(state, number)
	if plan.IsSurveyLane(number) {
		return "surveying", "survey", clock.ParseISOValue(record.Get("last_run"))
	}
	return status.DoingOf(record), "#" + strconv.Itoa(number), clock.ParseISOValue(record.Get("started_at"))
}

// lane is one live lane: the item's number (0 or less for a suggestion survey, #4026), its provider's id.
type lane struct {
	number   int
	provider string
}

func lanesIn(live *pyjson.Object) []lane {
	var out []lane
	live.Items(func(key string, v any) bool {
		n, _ := strconv.Atoi(key)
		out = append(out, lane{n, py.Str(v)})
		return true
	})
	return out
}

func byStart(ctx *hctx.Context, state *pyjson.Object, live *pyjson.Object) []lane {
	lanes := lanesIn(live)
	started := make(map[int]time.Time, len(lanes))
	for _, l := range lanes {
		_, _, since := doing(state, l.number)
		if since.IsZero() {
			since = ctx.Now()
		}
		started[l.number] = since
	}
	sort.SliceStable(lanes, func(i, j int) bool {
		a, b := started[lanes[i].number], started[lanes[j].number]
		if !a.Equal(b) {
			return a.Before(b)
		}
		return lanes[i].number < lanes[j].number
	})
	return lanes
}

// RunningTable is what each lane is doing now. The start time links to the run doing it.
func RunningTable(ctx *hctx.Context, state *pyjson.Object, live *pyjson.Object,
	issues []*pyjson.Object) []string {
	if live.Len() == 0 {
		return nil
	}
	cfg := ctx.Cfg
	titles := map[int]any{}
	for _, issue := range issues {
		titles[py.MustInt(issue.Get("number"))] = issue.Get("title")
	}
	var rows []string
	for _, l := range byStart(ctx, state, live) {
		record := status.Record(state, l.number)
		verb, item, since := doing(state, l.number)
		where := "GitHub"
		if cfg.Pool.OnMachine(l.provider) {
			where = "machine"
		}
		model := ""
		if provider := cfg.Pool.Get(l.provider); provider != nil {
			model = " `" + provider.Model + "`"
		}
		url := runURL(ctx, record.Get("run_id"))
		var started string
		switch {
		case !since.IsZero():
			started = hover(clockText(ctx, since), runningFor(ctx, since), url)
		case url != "":
			started = "[run](" + url + ")"
		default:
			started = "—"
		}
		title, ok := titles[l.number]
		if !ok {
			title = ""
		}
		if plan.IsSurveyLane(l.number) {
			item, verb = "—", "suggestion survey"
			if area := status.Record(state, l.number).Str("area"); area != "" {
				verb += " of `" + area + "`"
			}
		}
		rows = append(rows, "| "+item+" | "+Cell(title, 50)+" | "+verb+" | `"+l.provider+"`"+model+
			" ("+where+") | "+started+" |")
	}
	return append([]string{"| Item | Title | Doing | Subscription | Started (Central) |",
		"|---|---|---|---|---|"}, rows...)
}

func tick(span time.Duration) string {
	for _, t := range []struct {
		limit time.Duration
		tick  string
	}{{time.Hour, "10minute"}, {3 * time.Hour, "30minute"}, {8 * time.Hour, "1hour"}} {
		if span <= t.limit {
			return t.tick
		}
	}
	return "2hour"
}

// TimelineStyle: the bars carry their own colours, as the boxes do (`BOX_STYLES`). A bar too short
// for its name draws it beside the bar, on the page itself, in GitHub's muted grey, which reads on
// its light page and its dark one alike. Bars are plain tasks, not `active` ones: Mermaid gives an
// active bar's name one colour inside and beside it, and GitHub's dark theme made it unreadable.
var TimelineStyle = `%%{init: {"themeVariables": {"taskBkgColor": "#ddf4ff", "taskBorderColor": ` +
	`"#54aeff", "taskTextColor": "#0a3069", "taskTextOutsideColor": "#6e7781"}}}%%`

// Timeline is a Mermaid timeline of the runs going now: GitHub's runners, then the machine, the
// longest-running first, each bar named by its subscription, what it does and for how long (a
// gantt chart reads `#` as a comment, so items are named without it).
func Timeline(ctx *hctx.Context, state *pyjson.Object, live *pyjson.Object) []string {
	if live.Len() == 0 {
		return []string{"Nothing is running right now."}
	}
	pool := ctx.Cfg.Pool
	now := Local(ctx, ctx.Now())
	const layout = "2006-01-02 15:04" // "%Y-%m-%d %H:%M"
	rows := map[string][]string{"hosted": nil, "night": nil}
	earliest := now

	add := func(where, name string, since time.Time) {
		start := now
		if !since.IsZero() {
			start = Local(ctx, since)
		}
		if start.Before(earliest) {
			earliest = start
		}
		end := now // a run that just started still shows
		if start.Add(time.Minute).After(now) {
			end = start.Add(time.Minute)
		}
		took := clock.HumanDelta(now.Sub(start))
		if took == "now" {
			took = "just started"
		}
		name += " · " + took
		name = strings.ReplaceAll(strings.ReplaceAll(name, ":", " "), "#", "")
		rows[where] = append(rows[where], "    "+name+" :"+start.Format(layout)+", "+end.Format(layout))
	}
	for _, l := range byStart(ctx, state, live) {
		verb, item, since := doing(state, l.number)
		where := "hosted"
		if pool.OnMachine(l.provider) {
			where = "night"
		}
		add(where, l.provider+" · "+verb+" "+strings.TrimLeft(item, "#"), since)
	}
	lines := []string{"```mermaid", TimelineStyle, "gantt",
		"    title Runs going now, as of " + now.Format("15:04") + " (Central time)",
		"    dateFormat YYYY-MM-DD HH:mm", "    axisFormat %H:%M",
		"    tickInterval " + tick(now.Sub(earliest)), "    todayMarker off"}
	for _, s := range [][2]string{{"hosted", "GitHub's runners"}, {"night", "The night box"}} {
		if len(rows[s[0]]) > 0 {
			lines = append(lines, "    section "+s[1])
			lines = append(lines, rows[s[0]]...)
		}
	}
	return append(lines, "```")
}

// BoxStyles are the boxes' colours: their own text colour, so they read in both GitHub themes.
var BoxStyles = []string{
	"    classDef busy fill:#1f883d,stroke:#116329,color:#ffffff",
	"    classDef next fill:#0969da,stroke:#0550ae,color:#ffffff",
	"    classDef idle fill:#ddf4ff,stroke:#54aeff,color:#0a3069",
	"    classDef paused fill:#fff8c5,stroke:#d4a72c,color:#4d2d00",
	"    classDef closed fill:#eaeef2,stroke:#8c959f,color:#24292f",
	"    classDef broken fill:#ffebe9,stroke:#cf222e,color:#82071e",
	"    classDef off fill:#f6f8fa,stroke:#d0d7de,color:#6e7781,stroke-dasharray:4 3",
}

var styleUse = regexp.MustCompile(`:::(\w+)`)

// Styles is the `classDef`s of `BOX_STYLES` and `extra` that `lines` use: declaring the rest only
// spends the issue's room.
func Styles(lines []string, extra []string /* = () */) []string {
	used := map[string]bool{}
	for _, m := range styleUse.FindAllStringSubmatch(strings.Join(lines, "\n"), -1) {
		used[m[1]] = true
	}
	var out []string
	for _, style := range slices.Concat(BoxStyles, extra) {
		if used[strings.Fields(style)[1]] {
			out = append(out, style)
		}
	}
	return out
}

var Style = map[string]string{"busy": "busy", "next": "next", "idle": "idle", "reviews": "paused",
	"full": "paused", "capped": "paused", "closed": "closed", "broken": "broken", "off": "off"}

var Legend = "🟢 working · ▶️ takes queued work at the next run · ⚪ idle: it may start work, and " +
	"nothing queued is for it · ⏸️ at or near a usage cap (when it can start a build or a " +
	"plan again), or no lane free where it runs · 🌙 outside its hours · ⛔ backing off " +
	"after a run that could not work (a login or the CLI) · ⚫ off or suspended. Usage is " +
	"the last reading (5h: the 5-hour session, 7d: the week), against its cap now."

// miniUsage is a box's usage lines: `5h ▰▰▱▱▱ 42% · cap 40%`, one per window with a reading or cap.
func miniUsage(ctx *hctx.Context, provider *providers.Provider, entry *pyjson.Object) []string {
	caps := provider.CapsAt(ctx.Now(), ctx.Cfg.Timezone, providers.CurrentUsage(provider, entry),
		time.Time{})
	var lines []string
	for _, w := range [][2]string{{"five_hour", "5h"}, {"seven_day", "7d"}} {
		window, short := w[0], w[1]
		used, reset, _, ok := windowReading(ctx, provider, entry, window)
		capValue := caps.Get(window)
		if !ok && capValue == nil {
			continue
		}
		capText := ""
		if capValue != nil {
			if c, _ := pyjson.AsFloat(capValue); c < 1.0 {
				capText = " · cap " + py.Percent(c, 0)
			}
		}
		switch {
		case !ok:
			lines = append(lines, short+" not read yet"+capText)
		case !reset.IsZero():
			lines = append(lines, short+" "+barOf(0.0, BoxCells)+" · reset "+clockText(ctx, reset)+capText)
		default:
			lines = append(lines, short+" "+barOf(used, BoxCells)+capText)
		}
	}
	provider.Limits.Budgets().Items(func(window string, budget any) bool {
		spent := providers.MinutesSpent(entry, ctx.Now().Add(-lookup(providers.Windows, window)))
		lines = append(lines, lookup(providers.WindowNames, window)+" "+fmt.Sprintf("%.0f", spent)+"/"+
			py.Str(budget)+" min")
		return true
	})
	if len(lines) == 0 {
		return []string{"usage not read yet"}
	}
	return lines
}

func nowFor(now *pyjson.Object, providerID string) *waiting.Now {
	v, ok := now.Lookup(providerID)
	if !ok {
		panic(fmt.Errorf("KeyError: %s", py.Repr(providerID)))
	}
	switch n := v.(type) {
	case *waiting.Now:
		return n
	case waiting.Now:
		return &n
	}
	panic(fmt.Errorf("dashboard: %T is not a waiting.Now", v))
}

// box is one subscription's box: its name, what it is doing or why not, and its usage.
func box(ctx *hctx.Context, state *pyjson.Object, provider *providers.Provider, now *waiting.Now,
	runs []int, name string) string {
	runLine := func(number int) string {
		verb, item, since := doing(state, number)
		line := "🟢 " + verb + " " + item
		if !since.IsZero() {
			line += " · since " + clockText(ctx, since)
		}
		return line
	}

	lines := []string{"<b>" + provider.ID + "</b>"}
	var style string
	if len(runs) > 0 {
		for _, n := range runs {
			lines = append(lines, runLine(n))
		}
		style = "busy"
		var queued []string
		for _, n := range now.Items {
			if !slices.Contains(runs, n) {
				queued = append(queued, "#"+strconv.Itoa(n))
			}
		}
		if len(queued) > 0 {
			lines = append(lines, "▶️ takes "+strings.Join(queued, ", ")+" next")
		}
	} else {
		lines = append(lines, now.Text)
		style = lookup(Style, now.Kind)
	}
	lines = append(lines, miniUsage(ctx, provider, providers.PeekRecord(state, provider.ID))...)
	text := strings.ReplaceAll(strings.Join(lines, "<br/>"), `"`, "'")
	return "        " + name + `["` + text + `"]:::` + style
}

// TrainingLanes are the AI's training lanes on the training box that keep a pull request open from
// `ai/<lane>` (training/README.md, #1272). None since 2026-10-25: `improve` and `unban` stopped
// (#1677) and `gather` plays on GitHub's runners (gather.yml), so no training box is drawn. A
// variable the tests replace.
var TrainingLanes = []string{}

// TrainingStale: a training lane's draft unchanged for longer than a session
// (`training/loop.sh`'s TRAIN_SESSION_SECONDS, five hours) says the lane stopped.
var TrainingStale = 6 * time.Hour

// TrainingBoxes is the training box's lanes as a subgraph, read from their pull requests: a draft
// is a Muse session at work (or an idle unban lane), one ready for review a promotion waiting on
// CI, none a lane between sessions or stopped. [] with no lane in `TRAINING_LANES`, or when the
// pull requests cannot be read.
func TrainingBoxes(ctx *hctx.Context) []string {
	if len(TrainingLanes) == 0 {
		return nil
	}
	pulls := map[string]*pyjson.Object{}
	if _, failed := herr.Catch[*herr.GitHubError](func() {
		for _, p := range ctx.GH.ListPulls("open", "", 200) {
			pulls[py.Str(p.Obj("head").Get("ref"))] = p
		}
	}); failed {
		return nil
	}
	var boxes []string
	working := 0
	for i, lane := range TrainingLanes {
		pull := pulls["ai/"+lane]
		var text, style string
		if pull == nil {
			text, style = "no pull request open<br/>between sessions, or stopped", "closed"
		} else {
			number, updated := py.Str(pull.Get("number")), clock.ParseISOValue(pull.Get("updated_at"))
			since := ""
			if !updated.IsZero() {
				since = "<br/>updated " + clockText(ctx, updated)
			}
			switch {
			case !pull.Truthy("draft"):
				text, style = "▶️ promotion #"+number+"<br/>waiting on CI"+since, "next"
			case strings.Contains(py.OrStr(pull.Get("title"), ""), "): idle,"):
				text, style = "⏸️ idle on #"+number+"<br/>the AI on main bans no card", "paused"
			case !updated.IsZero() && ctx.Now().Sub(updated) > TrainingStale:
				text, style = "⛔ #"+number+" unchanged"+since+"<br/>is the lane running?", "broken"
			default:
				text, style = "🟢 a Muse session on #"+number+since, "busy"
				working++
			}
		}
		boxes = append(boxes, fmt.Sprintf(`        t%d["<b>%s</b><br/>%s"]:::%s`, i, lane, text, style))
	}
	title := fmt.Sprintf("The training box, on Muse: %d of %d lanes working", working, len(TrainingLanes))
	lines := append([]string{`    subgraph training["` + title + `"]`, "        direction LR"}, boxes...)
	if len(TrainingLanes) > 1 {
		lines = append(lines, "        "+chain("t", len(TrainingLanes)))
	}
	return append(lines, "    end")
}

// chain is a row of invisible links: `" ~~~ ".join(...)`.
func chain(prefix string, n int) string {
	nodes := make([]string, n)
	for i := range nodes {
		nodes[i] = prefix + strconv.Itoa(i)
	}
	return strings.Join(nodes, " ~~~ ")
}

// LanesBoxes is every subscription as a box: GitHub's runners (the Claude accounts), then the
// night box's, each saying what it is doing or why not, and its usage.
func LanesBoxes(ctx *hctx.Context, state *pyjson.Object, live *pyjson.Object,
	now *pyjson.Object /* = None */) []string {
	pool := ctx.Cfg.Pool
	if now == nil {
		now = waiting.Subscriptions(ctx, state, waiting.LanesOf(ctx, state, live),
			waiting.LanesOf(ctx, state, live), pyjson.New(), "")
	}
	runs := map[string][]int{}
	for _, l := range byStart(ctx, state, live) {
		runs[l.provider] = append(runs[l.provider], l.number)
	}
	// By name (claude-1 to claude-8), so each keeps its place from one rewrite to the next.
	var hosted, machine []*providers.Provider
	for _, p := range pool.Ordered() {
		if !pool.OnMachine(p.ID) {
			hosted = append(hosted, p)
		}
	}
	for _, p := range pool.Ordered() {
		if pool.OnMachine(p.ID) {
			machine = append(machine, p)
		}
	}
	byID := func(ps []*providers.Provider) {
		sort.SliceStable(ps, func(i, j int) bool { return ps[i].ID < ps[j].ID })
	}
	byID(hosted)
	byID(machine)
	busyHosted, onMachine, claude := 0, 0, true
	for _, p := range hosted {
		if len(runs[p.ID]) > 0 {
			busyHosted++
		}
		if p.CLI != "claude" {
			claude = false
		}
	}
	for _, p := range machine {
		onMachine += len(runs[p.ID])
	}
	hostedTitle := "GitHub's runners"
	if claude && len(hosted) > 0 {
		hostedTitle = "Claude accounts, on GitHub's runners"
	}
	if claude && len(hosted) == 1 && pool.MachineParallel == 0 {
		hostedTitle = config.Title + "'s Claude account, on GitHub's runners"
	}
	lines := []string{"```mermaid", "flowchart TB"}
	if len(hosted) > 0 {
		lines = append(lines, fmt.Sprintf(`    subgraph hosted["%s: %d of %d working"]`, hostedTitle,
			busyHosted, len(hosted)), "        direction LR")
		for i, p := range hosted {
			lines = append(lines, box(ctx, state, p, nowFor(now, p.ID), runs[p.ID], fmt.Sprintf("h%d", i)))
		}
		if len(hosted) > 1 {
			lines = append(lines, "        "+chain("h", len(hosted)))
		}
		lines = append(lines, "    end")
	}
	// A pool that never runs on the machine (Squishy's, #60) draws no machine box and no training box:
	// the training lanes run outside the harness, so their boxes come from their pull requests.
	if len(machine) > 0 && pool.MachineParallel != 0 {
		lines = append(lines, fmt.Sprintf(`    subgraph machine["The night box: %d of %d slots in use"]`,
			onMachine, pool.MachineParallel), "        direction LR")
		for i, p := range machine {
			lines = append(lines, box(ctx, state, p, nowFor(now, p.ID), runs[p.ID], fmt.Sprintf("m%d", i)))
		}
		if len(machine) > 1 {
			lines = append(lines, "        "+chain("m", len(machine)))
		}
		lines = append(lines, "    end")
		if len(hosted) > 0 {
			lines = append(lines, "    hosted ~~~ machine")
		}
		training := TrainingBoxes(ctx)
		lines = append(lines, training...)
		if len(training) > 0 {
			lines = append(lines, "    machine ~~~ training")
		}
	}
	lines = append(lines, Styles(lines, nil)...)
	lines = append(lines, "```")
	planning := map[int]bool{}
	for _, l := range lanesIn(live) {
		if !plan.IsSurveyLane(l.number) && queue.PlanningPool(status.Record(state, l.number)) { // an in-lane plan holds its own lane (#2903)
			planning[l.number] = true
		}
	}
	// GitHub's runners have lanes of their own, apart from the night box's slots (`plan.Lanes`).
	building := 0
	for _, l := range lanesIn(live) {
		if !planning[l.number] && !pool.OnMachine(l.provider) {
			building++
		}
	}
	planNote := ""
	if pool.PlanLanes != 0 {
		planNote = fmt.Sprintf("; planning %d of %d", len(planning), pool.PlanLanes)
	}
	return append(lines, "", "<sub>"+Legend+"</sub>", "",
		fmt.Sprintf("<sub>Lanes on GitHub's runners: %d of %d in use%s.</sub>", building,
			pool.MaxParallel, planNote))
}
