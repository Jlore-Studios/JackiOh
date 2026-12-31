package dashboard

import (
	"fmt"
	"slices"
	"strings"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/plan"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/providers"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/queue"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/waiting"
)

// ExcessHeading is the heading of the issue's first section (#3659): which lanes stand idle, and why.
var ExcessHeading = "## 🩺 Idle lanes, and why"

// ExcessSection is the issue's first section (#3659, #5731): every lane that is not working once the
// planner has handed out all it can start, and exactly why. A spare lane (`plan.Spare`: free on a
// subscription that may start a build or a plan now, with runner room) has no issue it can pick up, so
// people should queue more (`NeedsWork` above says how many of each difficulty), or a survey may fill
// it; any other free lane may not start, and its row says why (near a cap, outside its hours, backing
// off, no runner room). A verdict line, a table of the lanes a person may want to act on, and one line
// for the subscriptions switched off. GitHub's runners are shared with the other bots, so their runs
// (`others`, `MarkedLanes`) take their room first. `issues` are the open threads, for the suggestions
// open now.
func ExcessSection(ctx *hctx.Context, state *pyjson.Object, explained *waiting.Explained,
	others []string, issues []*pyjson.Object) []string {
	pool := ctx.Cfg.Pool
	lines := []string{ExcessHeading, ""}
	if explained.Halted != "" || explained.After == nil {
		why := "nothing may start"
		if explained.Halted != "" {
			why = "the bot is halted"
		}
		return append(lines, "> ⚪ **Every lane is idle**: "+why+".", "")
	}
	after := *explained.After
	after.Shared = othersOnGitHub(others)
	spare := plan.Spare(ctx, state, &after, false)
	total := plan.SpareTotal(spare)
	idle := Idle(ctx, state, explained, &after, spare)
	if total > 0 {
		var ids []string
		for _, s := range spare {
			ids = append(ids, "`"+s.Provider.ID+"`")
		}
		lines = append(lines, fmt.Sprintf("> ❌ **%s idle for want of work** on %s: nothing queued can "+
			"start on them (%s).%s", plural(total, "lane", "lanes"), strings.Join(ids, ", "),
			IdleWhy[MostIdle(idle)],
			SurveyVerdict(ctx, state, spare, openSuggestions(issues), QueuedIn(explained))))
	}
	var table, off []string
	offBy := map[string][]string{}
	blocked := map[string]int{}
	var blockedOrder []string
	for _, row := range idle {
		if detail, isOff := strings.CutPrefix(row.Diagnosis, bold(IdleOff)+": "); isOff {
			if _, seen := offBy[detail]; !seen {
				off = append(off, detail)
			}
			offBy[detail] = append(offBy[detail], "`"+row.Provider.ID+"`")
			continue
		}
		if row.Spare == 0 {
			mark, _, _ := strings.Cut(row.Diagnosis, " ")
			if blocked[mark] == 0 {
				blockedOrder = append(blockedOrder, mark)
			}
			blocked[mark] += row.Free
		}
		queued := row.Why
		if queued == "" {
			queued = "—"
		}
		table = append(table, fmt.Sprintf("| `%s` | %d | %s | %s |", row.Provider.ID, row.Free,
			row.Diagnosis, queued))
	}
	if len(blockedOrder) > 0 {
		var parts []string
		for _, mark := range blockedOrder {
			parts = append(parts, fmt.Sprintf("%s %s", mark, plural(blocked[mark], "lane", "lanes")))
		}
		if total > 0 {
			lines = append(lines, ">")
		}
		lines = append(lines, "> ⏸️ **Free but may not start**: "+strings.Join(parts, " · ")+
			" (the table says why).")
	}
	if total == 0 && len(blockedOrder) == 0 {
		lines = append(lines, "> "+NoneIdle)
	}
	lines = append(lines, "")
	if len(table) > 0 {
		lines = append(lines, "| Subscription | Free lanes | Why it is not working | What is queued, as it falls for it |",
			"|---|---|---|---|")
		lines = append(append(lines, table...), "")
	}
	if len(off) > 0 {
		var parts []string
		for _, detail := range off {
			parts = append(parts, strings.Join(offBy[detail], ", ")+" ("+detail+")")
		}
		lines = append(lines, bold(IdleOff)+": "+strings.Join(parts, " · ")+".", "")
	}
	if len(table) > 0 {
		headroom := ""
		if text := headroomText(pool); text != "" {
			headroom = ", " + text
		}
		lines = append(lines, "<sub>"+fmt.Sprintf(IdleLegend, headroom)+"</sub>", "")
	}
	return lines
}

// NoneIdle is the verdict when no lane is free: each is working or switched off. (Spare lanes, the
// work they want, are `NeedsWork`'s, at the top.)
var NoneIdle = "✅ **No lane is idle**: each is working, or switched off."

// NeedsWork is the issue's first word (#148): in capitals, how many more hard and how many more
// medium issues the night bot's spare lanes want (`ExcessSection`'s count: a strong seat's spare
// lanes want hard work, which it takes as well as medium, and a medium model's want medium), or
// that it has enough. While the needs issue is open (#10499), both are its one line, with its number.
// Nothing when nothing may start (halted, or no plan to read).
func NeedsWork(ctx *hctx.Context, state *pyjson.Object, explained *waiting.Explained, others []string) []string {
	if number := needsOpen(state); number > 0 {
		if short, _, known := wanted(ctx, state, explained, others); known && !short.none() {
			return []string{"> [!IMPORTANT]", fmt.Sprintf(NeedsBoth, short.text(), number), ""}
		}
	}
	short, known := spareWork(ctx, state, explained, others)
	if !known {
		return nil
	}
	hard, medium := short.Hard, short.Medium
	if short.none() {
		return []string{NeedsNone, ""}
	}
	lines := []string{"> [!IMPORTANT]"}
	if hard > 0 {
		lines = append(lines, fmt.Sprintf(NeedsHard, plural(hard, "more issue", "more issues")))
	}
	if medium > 0 {
		lines = append(lines, fmt.Sprintf(NeedsMedium, plural(medium, "more issue", "more issues")))
	}
	return append(lines, "> Label each `"+config.LabelBuild+"` with its `difficulty:*`; **Idle lanes, and why** "+
		"below says which lanes stand idle.", "")
}

// NeedsHard, NeedsMedium and NeedsNone are `NeedsWork`'s lines.
var (
	NeedsHard   = "> ## 🔴 NIGHT-BOT NEEDS MORE HARD WORK: queue %s (`difficulty:hard`, for Opus)"
	NeedsMedium = "> ## 🟡 NIGHT-BOT NEEDS MORE MEDIUM WORK: queue %s (`difficulty:medium`)"
	NeedsNone   = "✅ **NIGHT-BOT has enough work**: every lane that may start has queued work for it."
)

// SurveyMay and SurveyNot say on a spare lane's row whether a survey may use it (#5841), so a lane that is
// not working says whether that is for want of an issue alone or of a survey too.
var (
	SurveyMay = "🔍 a survey may run here"
	SurveyNot = "🔍 **no survey here**"
)

// SurveyHere is a spare lane's word on surveys (#5841): it may run one, and of how many suggestions, or why
// not (`plan.SurveyExcess`, `plan.SurveyCount`). `queued`: the queue holds work that may start (`QueuedIn`).
func SurveyHere(ctx *hctx.Context, state *pyjson.Object, p *providers.Provider, queued bool) string {
	if why := plan.SurveyExcess(ctx, state, p, queued); why != "" {
		return SurveyNot + ": " + why
	}
	n := plan.SurveyCount(ctx, state, p, queued, ctx.Cfg.SuggestionsPerSurvey)
	return fmt.Sprintf("%s, of %s", SurveyMay, plural(n, "suggestion", "suggestions"))
}

// QueuedIn is whether the queue holds work the planner may start at all, not on hold (`plan.Queued`): only
// such work reserves room a survey may not take (#6293).
func QueuedIn(explained *waiting.Explained) bool {
	for _, row := range explained.Rows {
		if !row.Held {
			return true
		}
	}
	return false
}

// SurveyVerdict is the verdict line's word on surveys when lanes are spare (#5841): which of them a survey
// may use at the next run, or why none may (the suggestions awaiting a verdict at `suggestions.max_open`, or
// the first spare subscription's reason), so "not working" says whether a survey will put them to work.
func SurveyVerdict(ctx *hctx.Context, state *pyjson.Object, spare []plan.SpareLanes, open int, queued bool) string {
	cfg := ctx.Cfg
	if !cfg.SuggestionsEnabled || len(spare) == 0 {
		return ""
	}
	if cfg.SuggestionsMaxOpen > 0 && open >= cfg.SuggestionsMaxOpen {
		return fmt.Sprintf(" 🔍 **No survey either**: %d suggestions await a verdict, the most "+
			"(`suggestions.max_open`); the judge decides one, or a person does, before the next survey.", open)
	}
	var may []string
	first := ""
	for _, s := range spare {
		if why := plan.SurveyExcess(ctx, state, s.Provider, queued); why == "" {
			may = append(may, "`"+s.Provider.ID+"`")
		} else if first == "" {
			first = "`" + s.Provider.ID + "`: " + why
		}
	}
	if len(may) > 0 {
		return " 🔍 **A survey may use them** at the next run, on " + strings.Join(may, ", ") +
			": its suggestions are new work to fill them."
	}
	return " 🔍 **No survey either**: none of them may run one now (" + first + ")."
}

// othersOnGitHub is how many runs the other bots hold on GitHub's runners (`MarkedLanes`), which
// count against `max_parallel`.
func othersOnGitHub(others []string) int {
	held := 0
	for _, row := range MarkedLanes(others) {
		if row.Truthy("github") {
			held += row.Int("runs")
		}
	}
	return held
}

func openSuggestions(issues []*pyjson.Object) int {
	n := 0
	for _, issue := range issues {
		if !issue.Has("pull_request") && queue.LabelNames(issue)[config.LabelSuggestion] {
			n++
		}
	}
	return n
}

func headroomText(pool *providers.Pool) string {
	var found []string
	for _, p := range pool.Ordered() {
		p.Limits.Headroom.Items(func(_ string, v any) bool {
			if share, ok := pyjson.AsFloat(v); ok && share > 0 {
				if text := py.Percent(share, 0); !slices.Contains(found, text) {
					found = append(found, text)
				}
			}
			return true
		})
	}
	return strings.Join(found, " or ")
}

func plural(n int, one, many string) string {
	if n == 1 {
		return "1 " + one
	}
	return fmt.Sprintf("%d %s", n, many)
}

// NoIssue is a spare lane's diagnosis (#5731): whatever the queued items wait on (on hold, held for
// another subscription, starting on one, too hard, not its kind, waiting on something else), none
// can start on it, so only a new issue puts it to work.
var NoIssue = "📭 **No issue it can pick up**"

// Why a lane is free and not working (#3675). A spare lane (`plan.Spare`) is one nothing queued is
// for; its subscription's cell counts how the queued items fall for it, each in the first state
// that fits; a free lane that is not spare says why it may not start.
var (
	IdleNothingQueued = "📭 nothing queued"
	IdleOnHold        = "✋ on hold"
	IdleHeldFor       = "🔒 held for"
	IdleStarts        = "▶️ starting on another subscription"
	IdleTooHard       = "🔴 too hard for it"
	IdleNotItsKind    = "🧩 not its kind of work"
	IdleWaits         = "⏳ waiting on something else"
	IdleNoRoom        = "🚫 no runner room"
	IdleCapped        = "🪫 near a cap"
	IdleClosed        = "🌙 outside its hours"
	IdleBroken        = "⛔ backing off"
	IdleOff           = "⚫ off"
)

// IdleWhy is the verdict line's word on why the spare lanes are not working (`MostIdle`).
var IdleWhy = map[string]string{
	IdleNothingQueued: IdleNothingQueued[:strings.Index(IdleNothingQueued, " ")] + " nothing is queued",
	IdleOnHold:        "✋ what is queued is on hold",
	IdleHeldFor:       "🔒 what is queued is held for the subscriptions that own it",
	IdleStarts:        "▶️ what is queued starts on other subscriptions at the next run",
	IdleTooHard:       "🔴 what is queued is too hard for them",
	IdleNotItsKind:    "🧩 what is queued is not their kind of work",
	IdleWaits:         "⏳ what is queued waits on something else",
}

// IdleLegend says what the table's marks mean, under it; %s is the start headroom.
var IdleLegend = "A lane is idle when it is free once the planner has handed out all it can start. " +
	NoIssue + ": only a new issue, or a survey (" + SurveyMay + "), puts it to work; the last column " +
	"says what each queued item waits on instead: ✋ on hold (`human`, a blocker, open parts) · 🔒 held " +
	"for the subscription that owns it · ▶️ starting on another one · 🔴 too hard for it (it needs a " +
	"strong seat) · 🧩 not its kind of work · ⏳ waiting on something else. Otherwise it may not start, " +
	"and more issues would not help: " + IdleNoRoom + " where it runs · " + IdleCapped + " (inside its " +
	"start headroom of a cap%s, or it refused a call) · " + IdleClosed + " · " + IdleBroken + " after a " +
	"run that could not work."

// IdleRow is a subscription with a free lane: how many are free once the planner has handed out
// all it can, how many are spare, whether those take a hard issue, its diagnosis (#5731: no issue
// it can pick up, or why it may not start) and, on a spare lane, how the queue falls for it.
type IdleRow struct {
	Provider  *providers.Provider
	Free      int
	Spare     int
	Hard      bool
	Diagnosis string
	Why       string
	Counts    []IdleCount
}

type IdleCount struct {
	State string
	N     int
	Who   []string // for IdleHeldFor: the subscriptions they are held for
}

// Idle is every subscription that builds on a medium or strong seat with a lane free on `after`,
// in the pool's order, and why each is not working (#3675).
func Idle(ctx *hctx.Context, state *pyjson.Object, explained *waiting.Explained, after *plan.Lanes,
	spare []plan.SpareLanes) []IdleRow {
	pool := ctx.Cfg.Pool
	spareOf := map[string]plan.SpareLanes{}
	for _, s := range spare {
		spareOf[s.Provider.ID] = s
	}
	var found []IdleRow
	for _, p := range pool.Ordered() {
		if pool.BestSeat(p, "medium") == nil || !slices.Contains(p.Roles, "build") {
			continue
		}
		free := max(0, after.LanesOf(p)-after.Used(p))
		s, spare := spareOf[p.ID]
		if free == 0 && !spare {
			continue
		}
		row := IdleRow{Provider: p, Free: max(free, s.Lanes)} // a fill-in's spare lanes are its owners'
		if spare {
			row.Spare, row.Hard = s.Lanes, s.Hard
			row.Counts = idleCounts(pool, p, explained.Rows)
			row.Why = idleText(row.Counts)
			takes := "🟡 medium"
			if row.Hard {
				takes = "🔴 hard or 🟡 medium"
			}
			row.Diagnosis = fmt.Sprintf("%s: queue %d more, %s", NoIssue, row.Spare, takes)
			if more := row.Free - row.Spare; more > 0 {
				row.Diagnosis += fmt.Sprintf("; %s for its other %d", IdleNoRoom, more)
			}
			if ctx.Cfg.SuggestionsEnabled {
				row.Diagnosis += "; " + SurveyHere(ctx, state, p, QueuedIn(explained))
			}
		} else {
			row.Diagnosis = notSpare(ctx, state, explained, p, after)
		}
		found = append(found, row)
	}
	return found
}

func idleCounts(pool *providers.Pool, p *providers.Provider, rows []*waiting.Row) []IdleCount {
	order := []string{IdleOnHold, IdleHeldFor, IdleStarts, IdleTooHard, IdleNotItsKind, IdleWaits}
	counts := map[string]*IdleCount{}
	for _, state := range order {
		counts[state] = &IdleCount{State: state}
	}
	for _, row := range rows {
		state := IdleWaits
		switch {
		case row.Held:
			state = IdleOnHold
		case row.HeldFor != "" && row.HeldFor != p.ID:
			state = IdleHeldFor
			if !slices.Contains(counts[state].Who, row.HeldFor) {
				counts[state].Who = append(counts[state].Who, row.HeldFor)
			}
		case row.Starts != nil:
			state = IdleStarts
		case !slices.Contains(row.Able, p.ID):
			role, ok := plan.RoleOf[row.Step]
			if !ok {
				role = row.Step
			}
			state = IdleNotItsKind
			if slices.Contains(p.Roles, role) && row.Tier != "" && pool.BestSeat(p, row.Tier) == nil {
				state = IdleTooHard
			}
		}
		counts[state].N++
	}
	var found []IdleCount
	for _, state := range order {
		if counts[state].N > 0 {
			found = append(found, *counts[state])
		}
	}
	return found
}

func idleText(counts []IdleCount) string {
	if len(counts) == 0 {
		return IdleNothingQueued
	}
	var parts []string
	for _, c := range counts {
		mark, words, _ := strings.Cut(c.State, " ")
		part := fmt.Sprintf("%s %d %s", mark, c.N, words)
		if c.State == IdleHeldFor {
			var who []string
			for _, id := range c.Who {
				who = append(who, "`"+id+"`")
			}
			part += " " + strings.Join(who, ", ")
		}
		parts = append(parts, part)
	}
	return strings.Join(parts, " · ")
}

// notSpare is why `p`'s free lanes are not spare: it may not start now (`waiting.HeldBy`), or
// there is no room where it runs.
func notSpare(ctx *hctx.Context, state *pyjson.Object, explained *waiting.Explained, p *providers.Provider,
	after *plan.Lanes) string {
	if held := waiting.HeldBy(ctx, state, p, false, true); held != nil {
		_, detail, _ := strings.Cut(held.Text, " ")
		why := IdleCapped
		switch held.Kind {
		case "off":
			return bold(IdleOff) + ": " + strings.TrimPrefix(detail, "off: ") // "⚫ **off**: no secret set"
		case "closed":
			why = IdleClosed
		case "broken":
			why = IdleBroken
		}
		if _, rest, cut := strings.Cut(detail, "<br/>"); cut && why != IdleCapped {
			detail = rest // "opens 18:00", "tries again 14:20"
		}
		if why == IdleBroken {
			detail = brokenWhy(state, p) + detail
		}
		return bold(why) + ": " + strings.ReplaceAll(detail, "<br/>", ", ")
	}
	if now, ok := explained.Now.Get(p.ID).(*waiting.Now); ok && now != nil && now.Kind == "full" {
		_, detail, _ := strings.Cut(now.Text, " ")
		return bold(IdleNoRoom) + ": " + strings.ReplaceAll(detail, "<br/>", " ")
	}
	if after.Machine[p.ID] {
		return bold(IdleNoRoom) + ": the AWS boxes have no slot free for it"
	}
	return bold(IdleNoRoom) + ": GitHub's runners have no room for it"
}

// BrokenReason is how much of a failed run's reason a backing-off row shows.
var BrokenReason = 120

// brokenWhy is why `p` backs off, before when it tries again: its last run could not work, how many
// times in a row, what it failed on (`providers.NoteInfra`'s reason) and the issue opened about it.
func brokenWhy(state *pyjson.Object, p *providers.Provider) string {
	infra := providers.PeekRecord(state, p.ID).Obj("infra")
	text := "its last run could not work"
	if streak := infra.Int("streak"); streak > 1 {
		text += fmt.Sprintf(", %d times in a row", streak)
	}
	if reason := strings.Join(strings.Fields(py.OrStr(infra.Get("reason"), "")), " "); reason != "" {
		text += " (" + strings.ReplaceAll(Cell(reason, BrokenReason), "`", "'") + ")"
	}
	if issue := infra.Int("issue"); issue > 0 {
		text += fmt.Sprintf(", #%d", issue)
	}
	return text + "; "
}

// bold is a state's words in bold after its mark, as a diagnosis leads with them: "⚫ **off**".
func bold(state string) string {
	mark, words, _ := strings.Cut(state, " ")
	return mark + " **" + words + "**"
}

// MostIdle is the state that holds the most of the spare subscriptions' queued items, for the verdict line.
func MostIdle(rows []IdleRow) string {
	totals := map[string]int{}
	var order []string
	for _, row := range rows {
		if row.Spare == 0 {
			continue
		}
		if len(row.Counts) == 0 {
			if totals[IdleNothingQueued] == 0 {
				order = append(order, IdleNothingQueued)
			}
			totals[IdleNothingQueued] += row.Spare
		}
		for _, c := range row.Counts {
			if totals[c.State] == 0 {
				order = append(order, c.State)
			}
			totals[c.State] += c.N
		}
	}
	best := IdleNothingQueued
	for _, state := range order {
		if totals[state] > totals[best] {
			best = state
		}
	}
	return best
}
