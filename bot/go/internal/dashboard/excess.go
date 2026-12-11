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

// ExcessHeading is the excess compute's heading, the issue's first section (#3659).
var ExcessHeading = "## 🧮 Excess compute"

// ExcessSection is the excess compute (#3659), the issue's first section: whether lanes are spare
// (`plan.Spare`: free on subscriptions that may start a build or a plan now, with runner room,
// once the planner has handed out every queued item it can start), so whether people should open
// more issues, and of which difficulty: a strong seat (Opus) takes a hard or medium issue, any
// other a medium one only. A verdict line, then a table by subscription, folded. GitHub's runners
// are shared with the other bots, so their runs (`others`, `MarkedLanes`) take their room first.
// `issues` are the open threads, for the suggestions open now.
func ExcessSection(ctx *hctx.Context, state *pyjson.Object, explained *waiting.Explained,
	others []string, issues []*pyjson.Object) []string {
	pool := ctx.Cfg.Pool
	lines := []string{ExcessHeading, ""}
	if explained.Halted != "" || explained.After == nil {
		why := "nothing may start"
		if explained.Halted != "" {
			why = "the bot is halted"
		}
		return append(lines, "> ⚪ **No excess compute**: "+why+".", "")
	}
	after := *explained.After
	after.Shared = othersOnGitHub(others)
	spare := plan.Spare(ctx, state, &after, false)
	total := plan.SpareTotal(spare)
	var hardIDs, mediumIDs []string
	hard := 0
	for _, s := range spare {
		if s.Hard {
			hard += s.Lanes
			hardIDs = append(hardIDs, "`"+s.Provider.ID+"`")
		} else {
			mediumIDs = append(mediumIDs, "`"+s.Provider.ID+"`")
		}
	}
	if total == 0 {
		lines = append(lines, "> ⚪ **No excess compute**: every lane that may start work now has "+
			"queued work for it, or none may start a build or a plan (each is busy, near a cap, "+
			"outside its hours or off). No more issues are needed for now.", "")
	} else {
		var parts []string
		if hard > 0 {
			parts = append(parts, fmt.Sprintf("**%d hard or medium**, for %s (a strong model takes "+
				"either)", hard, strings.Join(hardIDs, ", ")))
		}
		if medium := total - hard; medium > 0 {
			parts = append(parts, fmt.Sprintf("**%d medium**, for %s (medium models only)", medium,
				strings.Join(mediumIDs, ", ")))
		}
		lines = append(lines, fmt.Sprintf("> ❌ **%s NOT WORKING: no issue they can pick up.** They are "+
			"free on subscriptions that may start work now, and nothing queued can start on them. "+
			"**Queue %s** to fill them: %s.",
			plural(total, "lane", "lanes"), plural(total, "more issue", "more issues"),
			strings.Join(parts, ", and ")), "")
	}
	idle := Idle(ctx, state, explained, &after, spare)
	if total > 0 {
		lines[len(lines)-2] += " Why: " + IdleWhy[MostIdle(idle)] + "." +
			SurveyVerdict(ctx, state, spare, openSuggestions(issues), QueuedIn(explained))
	}
	var table []string
	if len(idle) > 0 {
		table = append(table, "| Subscription | Working? | Diagnosis | Runs on | Free | Spare | "+
			"Queued, as it falls for it |", "|---|---|---|---|---|---|---|")
		free := 0
		for _, row := range idle {
			queued := row.Why
			if queued == "" {
				queued = "—"
			}
			free += row.Free
			table = append(table, fmt.Sprintf("| `%s` | %s | %s | %s | %d | %d | %s |", row.Provider.ID,
				NotWorking, row.Diagnosis, lanesWhere(pool, row.Provider), row.Free, row.Spare, queued))
		}
		if total > 0 {
			table = append(table, fmt.Sprintf("| **All** | ❌ **%d NOT WORKING** | **Queue %s**: %d hard "+
				"or medium, %d medium | | **%d** | **%d** | |", free, plural(total, "more issue",
				"more issues"), hard, total-hard, free, total))
		}
		table = append(table, "")
	}
	headroom := ""
	if text := headroomText(pool); text != "" {
		headroom = ", " + text + " under it as `.harness/providers.json` sets it"
	}
	where := fmt.Sprintf("GitHub's runners have %d free", after.Free())
	if pool.MachineParallel != 0 {
		where += fmt.Sprintf(", the AWS boxes %d", after.MachineFree())
	}
	table = append(table, "<sub>A lane is spare when it is free on a subscription that may start a "+
		"build or a plan now, a runner where it runs has room for it ("+where+", once the planner "+
		"has handed out every queued item it can start), and nothing queued is for it. A "+
		"subscription inside its start headroom of a cap (`start_headroom`"+headroom+"), outside "+
		"its hours, backing off or off counts none. A strong seat (Opus) takes a hard issue as well "+
		"as a medium one; a medium model only a medium one.</sub>", "", "<sub>"+IdleLegend+"</sub>")
	if cfg := ctx.Cfg; cfg.SuggestionsEnabled {
		table = append(table, "", fmt.Sprintf("<sub>With %d or more spare, the bot runs a suggestion "+
			"survey (`suggestions.spare_lanes`) on a spare lane, up to %d at once, one an area "+
			"(`suggestions.areas`, #4026), each asking for up to %d (`suggestions.per_survey`), for as long "+
			"as lanes stand spare, with no cap on how many in all (#6293).%s%s</sub>",
			cfg.SuggestionsSpareLanes, plan.MaxSurveys(cfg), cfg.SuggestionsPerSurvey,
			awaiting(cfg, openSuggestions(issues)), surveysNow(ctx, state, spare, QueuedIn(explained))))
	}
	return append(lines, Fold("Which subscriptions have lanes free, why each is not working, and what "+
		"counts", table)...)
}

// NeedsWork is the issue's first word (#148): in capitals, how many more hard and how many more
// medium issues the night bot's spare lanes want (`ExcessSection`'s count: a strong seat's spare
// lanes want hard work, which it takes as well as medium, and a medium model's want medium), or
// that it has enough. Nothing when nothing may start (halted, or no plan to read).
func NeedsWork(ctx *hctx.Context, state *pyjson.Object, explained *waiting.Explained, others []string) []string {
	if explained.Halted != "" || explained.After == nil {
		return nil
	}
	after := *explained.After
	after.Shared = othersOnGitHub(others)
	spare := plan.Spare(ctx, state, &after, false)
	hard := 0
	for _, s := range spare {
		if s.Hard {
			hard += s.Lanes
		}
	}
	medium := plan.SpareTotal(spare) - hard
	if hard == 0 && medium == 0 {
		return []string{NeedsNone, ""}
	}
	lines := []string{"> [!IMPORTANT]"}
	if hard > 0 {
		lines = append(lines, fmt.Sprintf(NeedsHard, plural(hard, "more issue", "more issues")))
	}
	if medium > 0 {
		lines = append(lines, fmt.Sprintf(NeedsMedium, plural(medium, "more issue", "more issues")))
	}
	return append(lines, "> Label each `"+config.LabelBuild+"` with its `difficulty:*`; the excess "+
		"compute below says which lanes stand idle.", "")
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

// awaiting is the survey note's word on `suggestions.max_open` (#6293): the open suggestions are those
// awaiting a verdict, and that many pause the surveys.
func awaiting(cfg *config.Config, open int) string {
	if cfg.SuggestionsMaxOpen <= 0 {
		return ""
	}
	return fmt.Sprintf(" Surveys pause while %d await a verdict (`suggestions.max_open`; `%s`: %d open now).",
		cfg.SuggestionsMaxOpen, config.LabelSuggestion, open)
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

// surveysNow is what the survey note adds where `run_costs` prices a survey (#5337): that it runs
// on excess compute alone, and which spare subscriptions have it now, or why not
// (`plan.SurveyExcess`).
func surveysNow(ctx *hctx.Context, state *pyjson.Object, spare []plan.SpareLanes, queued bool) string {
	pool := ctx.Cfg.Pool
	text := ""
	var may []string
	first := ""
	for _, s := range spare {
		if _, priced := pool.RunCosts.Of(s.Provider, "suggest", providers.RunCostAny); !priced {
			continue
		}
		text = " A survey runs first on the subscriptions `suggestions.survey_on` names, which own and " +
			"build what they suggest; elsewhere on excess compute alone (`run_costs`): on a strong seat " +
			"(Opus), in a 5-hour window that holds it and, after it, while work that may start is queued, " +
			"the share `suggestions.work_reserve` keeps of the dearest run that work could still need there " +
			"before the reset, with its week at or under its even pace. It asks for as many suggestions as " +
			"that room holds (`suggest.each`)."
		if why := plan.SurveyExcess(ctx, state, s.Provider, queued); why == "" {
			may = append(may, "`"+s.Provider.ID+"`")
		} else if first == "" {
			first = "`" + s.Provider.ID + "`: " + why
		}
	}
	switch {
	case text == "":
		return ""
	case len(may) > 0:
		return text + " Now on " + strings.Join(may, ", ") + "."
	case first != "":
		return text + " None has it now (" + first + ")."
	}
	return text
}

// othersOnGitHub is how many runs the other bots hold on GitHub's runners (`MarkedLanes`), which
// `LaneLimits` counts against `max_parallel`.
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

// NotWorking is every row's Working? cell (#5731): a row is a subscription's lanes left free once
// the planner has handed out all it can start, so none of them is doing work, whatever is queued.
var NotWorking = "❌ **NOT WORKING**"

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

// IdleLegend says what each column and state means, under the table.
var IdleLegend = "Working?: " + NotWorking + " on every row, since a row is the lanes left free " +
	"once the planner has handed out all it can start (its other lanes may be busy: ⚡ Running " +
	"now). Diagnosis: on a spare lane, " + NoIssue + ", whatever the queue holds, so queue more " +
	"issues, and whether a survey may put it to work (" + SurveyMay + ", or " + SurveyNot + " and " +
	"why, #5841); on a free lane that is not spare, why it may not start, which more issues would not " +
	"fix: " + IdleNoRoom + " (no room where it runs); " + IdleCapped + " (inside `start_headroom` " +
	"of a cap, or it refused a call); " + IdleClosed + "; " + IdleBroken + " (its last run could " +
	"not work); " + IdleOff + " (switched off, suspended, or no secret set). Queued, as it falls " +
	"for it: on a spare lane, each queued item in the first state that fits, none of which starts " +
	"on it: " + IdleNothingQueued + " (the queue is empty); " + IdleOnHold + " (the planner leaves " +
	"them out: `human`, a blocker, open parts); " + IdleHeldFor + " the subscription that owns " +
	"them; " + IdleStarts + " at the next run; " + IdleTooHard + " (they need a stronger seat: a " +
	"hard item, or a revision that answers a strong audit, needs Opus); " + IdleNotItsKind + " (a " +
	"step it has no role for, a spot-check of its own build, or another lane's own review); " +
	IdleWaits + " (it could take them; they wait on something else)."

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
