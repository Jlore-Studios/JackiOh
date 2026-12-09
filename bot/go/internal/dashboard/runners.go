package dashboard

import (
	"crypto/sha256"
	"encoding/hex"
	"fmt"
	"slices"
	"sort"
	"strconv"
	"strings"
	"unicode/utf8"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/cigate"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/events"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/memory"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/plan"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/providers"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/status"
)

// RunnersMinutes is how often the `bot-status` loop redraws the runners section alone, between its
// rewrites (`RUNNERS_EVERY_SECONDS` in bot-status.yml).
var RunnersMinutes = 1

var (
	RunnersStart = "<!-- jackioh-bot:runners -->"
	RunnersEnd   = "<!-- /jackioh-bot:runners -->"
)

// Explained marks the comment on the status issue that says what each runner is for (`explain`);
// it changes only with the pool or workflows, so it stays out of the full body.
var Explained = "<!-- jackioh-bot:runners-explained -->"

// HostedRunners is GitHub's runners the organization may hold at once, every repository's jobs
// together (the Team plan's 60 since 2026-11-11, #3740).
var HostedRunners = 60

// RunnerRuns is the runs going or queued whose jobs the section reads, oldest first: a call each,
// which costs no rate limit while the run's jobs are as they were (`gh._CACHED`).
var RunnerRuns = 40

var RunnerRows = 25

// Workflows is what each workflow is for, by file. One added without a line here fails `bot
// selftest` (test_dashboard.RunnersTests).
var Workflows = map[string]string{
	"bot-broke.yml": "after a bot-night run ends red, and hourly for any workflow GitHub could not start: " +
		"one issue for a person, or a comment on it",
	"bot-cache.yml":    "the night bot's Rust build cache, built from main for its jobs on GitHub's",
	"bot-commands.yml": "the night bot's ears: commands, labels, reviews, CI results; its sweep",
	"bot-night.yml": "the night bot: gate, plan, `work` (one item planned, built, checked, " +
		"reviewed), deliver",
	"bot-status.yml": "this issue's loop: rewrites it, sweeps, plans and starts night runs, " +
		"delivers them",
	"cf-spend.yml":    "daily: an issue once Cloudflare's usage spend is on course past its alert",
	"ci-finished.yml": "the one workflow a finished CI run starts for the bots' ears and CI's budget",
	"ci-duration.yml": "after a queue build: an issue per job over ten minutes at its median, and for the full build's ceilings",
	"ci.yml":          "CI: the five required checks on a pull request; everything on a push to main",
	"claude-wake.yml": "starts each Claude account's 5-hour session every 4 hours from 06:00 " +
		"Central",
	"claude-3-cap.yml":       "on 2026-12-11: reverts claude-3's 50% cap, and itself, at 14:00 Central",
	"comments.yml":           "the one workflow a comment starts: calls the four that answer a command in one",
	"code-audit.yml":         "by hand: the code audit's issue for the night bot (the hygiene run opens it weekly)",
	"cutover.yml":            "by hand: production's sign-in settings, email key, statistics logins and dev statistics",
	"db-size.yml":            "twice a day: an issue once either Supabase database nears its plan's cap",
	"deploy-staging.yml":     "deploys the _staging branch to staging.jackioh.com each time it moves",
	"gather-production.yml":  "daily: each finished gather run into production's statistics, one batch a run",
	"gather.yml":             "the newest version's dev games without a pause, filed into staging's statistics as they finish (GATHER_ON_PATCH)",
	"hygiene-delete.yml":     "deletes the branches a person ticked in the hygiene issue",
	"hygiene.yml":            "weekly: the reading list for a person, and the hygiene and code audit issues for the bots",
	"issues.yml":             "the one workflow an issue's opening, label or assignment starts: calls the four that act on one",
	"lock-conversations.yml": "locks every conversation to collaborators",
	"owner-check.yml":        "daily: an issue once a guarded workflow's scheduled run is skipped here",
	"mutants.yml":            "weekly: a shard of every area's mutation testing, each area's score in its summary",
	"patches-ship.yml":       "ships the pending card-patch fragments after a merge",
	"pr-title.yml":           "holds a pull request's title to the convention",
	"promote-production.yml": "production daily, from a passing super run on staging; /promote sooner",
	"promote-staging.yml":    "every two hours: staging takes main's newest commit whose CI passed",
	"releases.yml":           "a GitHub release per shipped patch, a pre-release while only staging has it",
	"spec-fold.yml":          "folds the pending §11 paragraphs and rewrites the rulings index once a day",
	"squishy-commands.yml":   "Squishy's ears and its sweep",
	"squishy-run.yml":        "Squishy: gate, plan, `work` on its own Claude account, deliver",
	"super.yml":              "the daily super run, on staging: 10,000 fuzz seeds, the full gates, every e2e spec, the db",
	"sweep.yml":              "sweeps the shadow bans again when the AI's generation moves",
	"triage.yml":             "labels each new issue and pull request from fixed rules",
	"voice.yml":              "renders a branch's voice lines (macOS `say`, Windows SAPI), checked on Linux",
	"winrates-refresh.yml":   "daily: the Tech decks' win-rate table, once a patch",
}

var HostedRoles = [][3]string{
	{"ubuntu-latest", "GitHub's Linux: a fresh machine each job, four vCPUs",
		"nearly every job: CI, every bot job that holds a write token (gate, plan, deliver, the " +
			"sweeps, this issue's loop), the Claude accounts' and Squishy's model jobs, every other " +
			"workflow"},
	{"macos-15", "GitHub's macOS", "`voice`'s macOS `say` lines"},
	{"windows-2022", "GitHub's Windows", "`voice`'s Windows SAPI lines"},
}

var BoxesNote = "The night box and the Muse box (a runner name ending `-b2`) are the bot's two AWS " +
	"machines, 2 vCPUs and 8 GB each; each starts when one of its jobs queues and stops " +
	"after 30 idle minutes. A lane past a subscription's first is `-2`, `-3` …. " +
	"bot/machine/README.md has the rest."

func Explanation(ctx *hctx.Context) string {
	pool := ctx.Cfg.Pool
	var rows []string
	for _, role := range HostedRoles {
		rows = append(rows, "| `"+role[0]+"` | "+role[1]+" | "+role[2]+" |")
	}
	for _, provider := range pool.Ordered() {
		if !pool.OnMachine(provider.ID) {
			continue
		}
		lanes := "1 lane"
		if provider.Lanes > 1 {
			lanes = fmt.Sprintf("%d lanes", provider.Lanes)
		}
		rows = append(rows, "| `"+provider.RunsOn+"` | the bot's AWS boxes, "+lanes+" | `bot-night`'s "+
			"`work` for `"+provider.ID+"`: the `"+provider.CLI+"` CLI with "+
			"`"+provider.Model+"`, as the Linux user `agent-"+provider.ID+"`, which holds "+
			"that login alone |")
		if provider.FillIn != nil {
			var of []string
			for _, i := range provider.FillIn.Of {
				of = append(of, "`"+i+"`")
			}
			rows = append(rows, "| `"+provider.FillIn.RunsOn+"` | the bot's AWS boxes, in the lanes "+
				"of "+strings.Join(of, ", ")+" | `"+provider.ID+"`'s `work` in those lanes while they "+
				"cannot start work (capped, off, backing off), as the same user |")
		}
	}
	names := make([]string, 0, len(Workflows))
	for name := range Workflows {
		names = append(names, name)
	}
	sort.Strings(names)
	var flows []string
	for _, name := range names {
		flows = append(flows, "| `"+strings.TrimSuffix(name, ".yml")+"` | "+Workflows[name]+" |")
	}
	lines := []string{"## 🖥️ What each runner is for", "",
		"<sub>The status issue's runners section says what each runner is doing now; this says " +
			"what each is for. The bot rewrites it when a runner or a workflow changes.</sub>", "",
		"| Runner | Where | What it runs |", "|---|---|---|"}
	lines = append(lines, rows...)
	lines = append(lines, "", "<sub>"+BoxesNote+"</sub>",
		"", "### Each workflow", "", "| Workflow | What it is for |", "|---|---|")
	lines = append(lines, flows...)
	lines = append(lines, "", Explained)
	return strings.Join(lines, "\n")
}

func explainedURL(ctx *hctx.Context, state *pyjson.Object) string {
	kept := state.Obj("runners_explained")
	if !kept.Truthy("issue") || !kept.Truthy("id") {
		return ""
	}
	return ctx.Cfg.ServerURL + "/" + ctx.Cfg.Repo + "/issues/" + py.Str(kept.Get("issue")) +
		"#issuecomment-" + py.Str(kept.Get("id"))
}

// Explain keeps the status issue's comment on what each runner is for: written once, and again
// only when its text changes (the state file keeps its id and a digest). `state` takes the record
// too, so the rewrite in hand links the comment.
func Explain(ctx *hctx.Context, number int, state *pyjson.Object) {
	text := Explanation(ctx)
	sum := sha256.Sum256([]byte(text))
	digest := hex.EncodeToString(sum[:])[:16]
	kept := state.Obj("runners_explained")
	if pyjson.Equal(kept.Get("issue"), number) && pyjson.Equal(kept.Get("digest"), digest) &&
		kept.Truthy("id") {
		return
	}
	var commentID any
	if pyjson.Equal(kept.Get("issue"), number) {
		commentID = kept.Get("id")
	}
	if exc, failed := herr.Catch[*herr.GitHubError](func() {
		if pyjson.Truthy(commentID) {
			ctx.GH.UpdateComment(py.MustInt(commentID), text)
		}
	}); failed {
		if exc.Status != 404 {
			herr.Raise(exc)
		}
		commentID = nil // deleted by hand: written again
	}
	if !pyjson.Truthy(commentID) {
		commentID = ctx.GH.CreateComment(number, text).Get("id")
	}
	record := pyjson.New("issue", number, "id", commentID, "digest", digest)
	ctx.Store.Update(func(s *pyjson.Object) any {
		s.Set("runners_explained", record)
		return nil
	}, "runners explained")
	state.Set("runners_explained", record)
}

var GatherWorkflow = "gather.yml"

// BoxRow and BoxSteps: how many boxes a row of the runners diagram holds, and how many of GitHub's
// runners it draws at most when the issue is short of room.
var (
	BoxRow   = 6
	BoxSteps = []int{12, 6, 0}
)

var RunnerLegend = "🟢 in a job · ⏳ queued for a runner · ⚪ idle, waiting for a job · 💤 no job: " +
	"idle, or its box is off · ⚫ off · ❌ its last run failed. GitHub's runners exist only while " +
	"they hold a job."

// Found is what the runners section draws, read once: busy and queued jobs with their run ([run,
// job] pairs), how many runs were not read, and the gather workflow's last runs.
type Found struct {
	Busy   [][2]*pyjson.Object
	Queued [][2]*pyjson.Object
	Unread int
	Failed bool
	Gather []*pyjson.Object

	// Read is every run read, with all its jobs: the early stop of red CI looks at them (#2948).
	Read []RunJobs
	// Runs is every run going and queued, read or not: the runner gate's line counts them (#6037).
	Runs []*pyjson.Object
}

type RunJobs struct {
	Run  *pyjson.Object
	Jobs []*pyjson.Object
}

// ReadRunners reads the jobs of the runs going and queued from GitHub (a repository's own runners
// only to an admin, which the bot is not), and the gather workflow's last runs; every read is
// conditional (`gh._CACHED`).
func ReadRunners(ctx *hctx.Context) *Found {
	var runs []*pyjson.Object
	if _, failed := herr.Catch[*herr.GitHubError](func() {
		going := ctx.GH.ListRepoRuns("in_progress", 100, true)
		queued := ctx.GH.ListRepoRuns("queued", 100, true)
		runs = slices.Concat(going, queued)
	}); failed {
		return &Found{Failed: true}
	}
	sort.SliceStable(runs, func(i, j int) bool {
		return py.OrStr(runs[i].Get("created_at"), "") < py.OrStr(runs[j].Get("created_at"), "")
	})
	found := &Found{Unread: max(0, len(runs)-RunnerRuns), Runs: runs}
	for _, run := range upTo(runs, RunnerRuns) {
		var jobs []*pyjson.Object
		id, has := run.Lookup("id")
		failed := !has // run["id"]'s KeyError
		if !failed {
			_, failed = herr.Catch[*herr.GitHubError](func() { jobs = ctx.GH.ListJobs(id, true) })
		}
		if failed {
			found.Unread++
			continue
		}
		found.Read = append(found.Read, RunJobs{Run: run, Jobs: jobs})
		for _, job := range jobs {
			switch job.Str("status") {
			case "in_progress":
				found.Busy = append(found.Busy, [2]*pyjson.Object{run, job})
			case "queued":
				found.Queued = append(found.Queued, [2]*pyjson.Object{run, job})
			}
		}
	}
	sort.SliceStable(found.Busy, func(i, j int) bool {
		a, _ := Where(found.Busy[i][1])
		b, _ := Where(found.Busy[j][1])
		if a != b {
			return a < b
		}
		return py.OrStr(found.Busy[i][1].Get("started_at"), "") < py.OrStr(found.Busy[j][1].Get("started_at"), "")
	})
	herr.Catch[*herr.GitHubError](func() {
		var gather []*pyjson.Object
		for _, run := range ctx.GH.ListRuns(GatherWorkflow, "", 5, true) {
			if isGather(run) {
				gather = append(gather, run)
			}
		}
		found.Gather = gather
	})
	return found
}

// GateTitle is how much of a run's title the runner gate's line shows.
var GateTitle = 40

// GateLine is the runner gate's budget (`cigate`, #6037, #6038): how many jobs the runs going hold
// of it, by which runs and how many each, and the dead runs it does not count, from the runs and jobs already read; a run whose jobs were not read
// counts, as the gate counts it.
func GateLine(ctx *hctx.Context, found *Found) string {
	jobs := map[string][]*pyjson.Object{}
	for _, read := range found.Read {
		jobs[py.Str(read.Run.Get("id"))] = read.Jobs
	}
	going := cigate.Count(found.Runs, func(run *pyjson.Object) ([]*pyjson.Object, bool) {
		got, read := jobs[py.Str(run.Get("id"))]
		return got, read
	}, func(run *pyjson.Object) int { return cigate.SizeOf(run, jobs[py.Str(run.Get("id"))]) }, ctx.Now())
	name := func(run *pyjson.Object) string {
		text := "run " + py.Str(run.Get("id"))
		if title := py.OrStr(run.Get("display_title"), py.OrStr(run.Get("name"), "")); title != "" {
			text += " " + Cell(title, GateTitle)
		}
		if url := py.OrStr(run.Get("html_url"), ""); url != "" {
			text = "[" + text + "](" + url + ")"
		}
		what := []string{py.OrStr(run.Get("event"), "?")}
		if branch := py.OrStr(run.Get("head_branch"), ""); branch != "" {
			what = append(what, "`"+branch+"`")
		}
		if at := clock.ParseISOValue(run.Get("created_at")); !at.IsZero() {
			what = append(what, clock.HumanDelta(ctx.Now().Sub(at)))
		}
		return text + " (" + strings.Join(what, ", ") + ")"
	}
	var held []string
	for _, h := range going.Holding {
		held = append(held, fmt.Sprintf("%s: %d", name(h.Run), h.Jobs))
	}
	line := fmt.Sprintf("🚦 **The runner gate: %d of %d job(s) budgeted**", going.Jobs, cigate.Budget)
	if len(held) > 0 {
		line += ", by " + strings.Join(held, ", ")
	}
	if len(going.Dead) > 0 {
		var dead []string
		for _, run := range going.Dead {
			dead = append(dead, name(run))
		}
		line += fmt.Sprintf(" · 💀 not counted, queued with no job for %s or more (the gate cancels it): %s",
			clock.HumanDelta(cigate.DeadAfter), strings.Join(dead, ", "))
	}
	return line
}

func isGather(run *pyjson.Object) bool {
	return strings.HasSuffix(py.OrStr(run.Get("path"), ""), "/"+GatherWorkflow)
}

func Where(job *pyjson.Object) (int, string) {
	name := py.OrStr(job.Get("runner_name"), "")
	label := ""
	if labels := pyjson.List(job.Get("labels")); len(labels) > 0 {
		label = py.Str(labels[0])
	}
	if strings.HasPrefix(name, "night-vm-") || strings.HasPrefix(label, "night-vm-") {
		if memory.BoxOf(name, label) != "" {
			return 2, "Muse box"
		}
		return 1, "night box"
	}
	for _, s := range [][2]string{{"ubuntu", "Linux"}, {"macos", "macOS"}, {"windows", "Windows"}} {
		if strings.HasPrefix(label, s[0]) {
			return 0, s[1]
		}
	}
	if providers.Hosted(label) {
		return 0, "GitHub's"
	}
	return 3, "unknown box"
}

// StepWords: steps whose names say less than they seem to: bot-night's model step is named one way
// on the shared Claude account and the other elsewhere, for the partner bot's sake
// (bot-night.yml), and both build, check and review.
var StepWords = map[string]string{"Build, check and review": "build, check and review",
	"Work on another subscription (build, check and review)": "build, check and review"}

func Step_(job *pyjson.Object, limit int /* = 45 */) string {
	steps := pyjson.Objs(job.Get("steps"))
	for _, s := range steps {
		if s.Str("status") == "in_progress" {
			name := py.OrStr(s.Get("name"), "")
			if words, ok := StepWords[name]; ok {
				name = words
			}
			return Cell(name, limit)
		}
	}
	var done []*pyjson.Object
	for _, s := range steps {
		if s.Str("status") == "completed" {
			done = append(done, s)
		}
	}
	if len(done) > 0 {
		return "after " + Cell(done[len(done)-1].Get("name"), limit-6)
	}
	return "setting up"
}

func nightItems(state *pyjson.Object) *pyjson.Object {
	found := pyjson.New()
	state.Obj("items").Items(func(number string, v any) bool {
		if record, ok := v.(*pyjson.Object); ok && record.Truthy("run_id") && py.IsDecimal(number) {
			n, _ := strconv.Atoi(number)
			found.Set(py.Str(record.Get("run_id")), n)
		}
		return true
	})
	if survey := state.Obj("suggest"); survey.Truthy("run_id") { // a survey from before #4026
		found.Set(py.Str(survey.Get("run_id")), 0)
	}
	for _, survey := range plan.Surveys(state) {
		if survey.Lane != 0 && survey.Record.Truthy("run_id") {
			found.Set(py.Str(survey.Record.Get("run_id")), survey.Lane)
		}
	}
	return found
}

// runFor is what a run is for: the night bot's item and what it does to it, the pull request it
// checks, or its title.
func runFor(state *pyjson.Object, items *pyjson.Object, run *pyjson.Object) string {
	number, known := items.Lookup(py.Str(run.Get("id")))
	title := py.OrStr(run.Get("display_title"), "")
	if !known {
		items.Items(func(ref string, n any) bool {
			if strings.HasPrefix(ref, plan.Pending) &&
				strings.HasPrefix(title, "bot-night "+strings.TrimPrefix(ref, plan.Pending)+" ") {
				number, known = n, true
				return false
			}
			return true
		})
	}
	if known && number.(int) == 0 {
		return "the suggestion survey"
	}
	if known {
		verb, item, _ := doing(state, number.(int))
		provider := status.Record(state, number.(int)).Get("provider")
		text := verb + " " + item
		if pyjson.Truthy(provider) {
			text += " on `" + py.Str(provider) + "`"
		}
		return text
	}
	if pulls := pyjson.List(run.Get("pull_requests")); len(pulls) > 0 {
		return "#" + py.Str(pyjson.Obj(pulls[0]).Get("number")) + " " + Cell(title, 36)
	}
	return py.Str(run.Get("event")) + ": " + Cell(title, 36)
}

func flow(run *pyjson.Object) string {
	path := py.OrStr(run.Get("path"), "")
	name := strings.TrimSuffix(path[strings.LastIndex(path, "/")+1:], ".yml")
	if name != "" {
		return name
	}
	return Cell(run.Get("name"), 24)
}

func jobName(run, job *pyjson.Object) string {
	return flow(run) + " · " + Cell(job.Get("name"), 32)
}

var boxMarkup = strings.NewReplacer("`", "", `"`, "'", "<", "‹", ">", "›")

func Text(value any, limit int /* = 34 */) string {
	flat := boxMarkup.Replace(strings.Join(strings.Fields(py.OrStr(value, "")), " "))
	if py.Len(flat) <= limit {
		return flat
	}
	return py.SliceTo(flat, limit-1) + "…"
}

// RunnerWrap: the runner boxes' lines wrap at 280 pixels rather than Mermaid's 200, so a box's few
// lines (clipped at 34 characters) stay one row each.
var RunnerWrap = `%%{init: {"flowchart": {"wrappingWidth": 280}}}%%`

// GhostStyle is an invisible box that pads a short last row so it starts at the left (Mermaid
// lines up rows of unequal length at their right ends).
var GhostStyle = "    classDef ghost fill:transparent,stroke:transparent,color:transparent"

type Box struct {
	Lines []string
	Style string
}

// Boxes is a subgraph of boxes (lines, style), `BOX_ROW` to a row, the last padded with `GHOST_STYLE`.
func Boxes(sid string, title string, boxes []Box) []string {
	if len(boxes) > BoxRow && len(boxes)%BoxRow != 0 {
		boxes = slices.Clone(boxes)
		for pad := BoxRow - len(boxes)%BoxRow; pad > 0; pad-- {
			boxes = append(boxes, Box{[]string{" "}, "ghost"})
		}
	}
	nodes := make([]string, len(boxes))
	for i := range boxes {
		nodes[i] = sid + strconv.Itoa(i)
	}
	lines := []string{"    subgraph " + sid + `["` + Text(title, 120) + `"]`, "        direction LR"}
	for i, b := range boxes {
		var shown []string
		for _, t := range b.Lines {
			if t != "" {
				shown = append(shown, t)
			}
		}
		lines = append(lines, "        "+nodes[i]+`["`+strings.Join(shown, "<br/>")+`"]:::`+b.Style)
	}
	for i := 0; i < len(nodes); i += BoxRow {
		if row := nodes[i:min(i+BoxRow, len(nodes))]; len(row) > 1 {
			lines = append(lines, "        "+strings.Join(row, " ~~~ "))
		}
	}
	return append(lines, "    end")
}

func gatherBox(ctx *hctx.Context, found *Found) Box {
	title := "<b>gather</b>"
	for _, pair := range found.Busy {
		if !isGather(pair[0]) {
			continue
		}
		job := pair[1]
		since := clock.ParseISOValue(job.Get("started_at"))
		took := "?"
		if !since.IsZero() {
			took = clock.HumanDelta(ctx.Now().Sub(since))
		}
		return Box{[]string{title, "🟢 gathering", Text(Step_(job, 45), 34), "for " + took}, "busy"}
	}
	for _, pair := range found.Queued {
		if !isGather(pair[0]) {
			continue
		}
		since := clock.ParseISOValue(pair[1].Get("created_at"))
		waited := ""
		if !since.IsZero() {
			waited = "for " + clock.HumanDelta(ctx.Now().Sub(since))
		}
		return Box{[]string{title, "⏳ waiting for a runner", waited}, "next"}
	}
	var done []*pyjson.Object
	for _, r := range found.Gather {
		if r.Str("status") == "completed" {
			done = append(done, r)
		}
	}
	sort.SliceStable(done, func(i, j int) bool { // sorted(…, reverse=True): equal ones keep their order
		return py.OrStr(done[i].Get("created_at"), "") > py.OrStr(done[j].Get("created_at"), "")
	})
	if len(done) == 0 {
		return Box{[]string{title, "no run yet", "it plays each patch", "as it ships"}, "off"}
	}
	last, at := done[0], clock.ParseISOValue(done[0].Get("created_at"))
	when := "?"
	if !at.IsZero() {
		when = clockText(ctx, at)
	}
	if pyjson.Equal(last.Get("conclusion"), "skipped") {
		return Box{[]string{title, "⚫ off: GATHER_ON_PATCH", "is not true (skipped " + when + ")"}, "off"}
	}
	if pyjson.Equal(last.Get("conclusion"), "success") {
		return Box{[]string{title, "⚪ not gathering", "last played " + when}, "idle"}
	}
	return Box{[]string{title, "❌ its last run: " + Text(last.Get("conclusion"), 12), when}, "broken"}
}

// GatherHours is how long each part of a gather run plays on GitHub's runners (gather.yml's
// GATHER_HOURS), so a part's time so far reads as how far it has played (`Progress`, #3740).
var GatherHours = 5

func hostedGather(found *Found) [][2]string {
	var parts [][2]string
	for _, read := range found.Read {
		if !isGather(read.Run) {
			continue
		}
		for _, job := range read.Jobs {
			if job.Str("status") != "in_progress" {
				continue
			}
			part := job.Str("name")
			if _, after, ok := strings.Cut(part, ", "); ok {
				part = after
			}
			parts = append(parts, [2]string{part, py.OrStr(job.Get("started_at"), "")})
		}
	}
	sort.SliceStable(parts, func(i, j int) bool { return parts[i][0] < parts[j][0] })
	return parts
}

// ProgressStart and ProgressEnd bracket how far the training lanes have played, so the runners'
// redraw keeps it as fresh as the runners (`refresh_runners`).
var (
	ProgressStart = "<!-- jackioh-bot:progress -->"
	ProgressEnd   = "<!-- /jackioh-bot:progress -->"
)

// ProgressChart is the progress chart's colours (as `USAGE_CHART`'s): a grey bar to 100% behind,
// the games played in green over it, low enough to sit at the top of the issue.
var ProgressChart = `%%{init: {"xyChart": {"height": 220}, "themeVariables": {"xyChart": ` +
	`{"plotColorPalette": "#d0d7de, #1f883d"}}}}%%`

// Progress is the top of the issue: how far the gather lane has played on GitHub's runners (#3740),
// as a Mermaid bar chart in percent, with a line under it: each part of gather its time so far of
// `GatherHours`, or a bar at 0 that says it is not playing. Without `found` it reads as not playing.
func Progress(ctx *hctx.Context, found *Found /* = None */) string {
	if found == nil {
		found = &Found{}
	}
	type bar struct {
		label string
		value float64
	}
	var bars []bar
	var notes []string
	gather := hostedGather(found)
	for _, part := range gather {
		played, label := 0.0, "gather "+part[0]+": started"
		if at := clock.ParseISOValue(part[1]); !at.IsZero() {
			so := ctx.Now().Sub(at)
			played = so.Hours() / float64(GatherHours)
			label = fmt.Sprintf("gather %s: %s of %dh", part[0], clock.HumanDelta(so), GatherHours)
		}
		bars = append(bars, bar{label, played})
	}
	if len(gather) > 0 {
		notes = append(notes, "gather plays on GitHub's runners")
	} else {
		bars = append(bars, bar{"gather: not playing", 0.0})
	}
	if len(notes) == 0 {
		notes = []string{"gather is not playing on GitHub's runners now"}
	}
	title := "How far the gather lane has played, %"
	var labels, full, values []string
	for _, b := range bars {
		labels = append(labels, `"`+Text(b.label, 40)+`"`)
		full = append(full, "100")
		v := b.value // min(max(v, 0.0), 1.0)
		if 0.0 > v {
			v = 0.0
		}
		if 1.0 < v {
			v = 1.0
		}
		values = append(values, fmt.Sprintf("%.1f", v*100))
	}
	note := strings.Join(notes, " · ")
	lines := []string{ProgressStart, "```mermaid", ProgressChart, "xychart-beta horizontal",
		`    title "` + title + `"`,
		"    x-axis [" + strings.Join(labels, ", ") + "]", `    y-axis "% played" 0 --> 100`,
		"    bar [" + strings.Join(full, ", ") + "]",
		"    bar [" + strings.Join(values, ", ") + "]", "```",
		"<sub>" + strings.ToUpper(py.SliceTo(note, 1)) + py.SliceFrom(note, 1) + ".</sub>",
		ProgressEnd}
	return strings.Join(lines, "\n")
}

type BoxSlot struct {
	Place  string
	Owners []string
	Extras []string
}

// BoxSlots is each AWS box as its slots, as register-runners.sh lays the runners out (its header,
// bot/machine/README.md, The Muse box; #2069): the place `_where` names it, the subscription whose
// lane each slot is, and those whose runners there take no slot of their own (none now), drawn
// after the slots while they hold a job. A fill-in (`FillIn`) takes the slot of a subscription it
// fills while that one has no job in it. A variable the tests replace.
var BoxSlots = []BoxSlot{
	{"night box", []string{"gpt", "agy", "muse"}, nil},
	{"Muse box", []string{"muse", "muse", "muse"}, nil},
}

var placeOrder = map[string]int{"night box": 1, "Muse box": 2}

// boxSlots is one AWS box as its slots: each a subscription's lane, holding its job, a fill-in's,
// or nothing; then its other runners' jobs. The title says how many slots are busy.
func boxSlots(ctx *hctx.Context, state *pyjson.Object, items *pyjson.Object, place string,
	owners []string, extras []string, jobs [][2]*pyjson.Object,
	asked map[string]int) (string, []Box) {
	pool := ctx.Cfg.Pool
	label := map[string]string{}
	for _, p := range pool.Ordered() {
		label[p.ID] = p.RunsOn
	}
	type fillIn struct{ id, runsOn string }
	filler := map[string]fillIn{}
	for _, p := range pool.Ordered() {
		if p.FillIn != nil {
			for _, owner := range p.FillIn.Of {
				filler[owner] = fillIn{p.ID, p.FillIn.RunsOn}
			}
		}
	}
	left := slices.Clone(jobs)

	take := func(wanted string) ([2]*pyjson.Object, bool) {
		for i, pair := range left {
			if containsStr(pyjson.List(pair[1].Get("labels")), wanted) {
				left = slices.Delete(left, i, i+1)
				return pair, true
			}
		}
		return [2]*pyjson.Object{}, false
	}

	working := func(pair [2]*pyjson.Object) []string {
		since := clock.ParseISOValue(pair[1].Get("started_at"))
		took := "?"
		if !since.IsZero() {
			took = clock.HumanDelta(ctx.Now().Sub(since))
		}
		return []string{Text(runFor(state, items, pair[0]), 34), Text(Step_(pair[1], 45), 34), took}
	}

	var slots []Box
	for n, owner := range owners {
		head := fmt.Sprintf("<b>Slot %d · %s's lane</b>", n+1, Text(owner, 34))
		own, hasOwn := take(label[owner])
		fill, hasFill := filler[owner]
		var borrowed [2]*pyjson.Object
		hasBorrowed := false
		if !hasOwn && hasFill {
			borrowed, hasBorrowed = take(fill.runsOn)
		}
		switch {
		case hasOwn:
			slots = append(slots, Box{append([]string{head, "🟢 " + Text(owner, 34)}, working(own)...), "busy"})
		case hasBorrowed:
			slots = append(slots, Box{append([]string{head, "🟢 " + Text(fill.id, 34) + " fills it"},
				working(borrowed)...), "busy"})
		case asked[label[owner]] != 0:
			slots = append(slots, Box{[]string{head, "⏳ a " + Text(owner, 34) + " job is queued",
				"its box is starting, or full"}, "next"})
		default:
			may := ""
			if hasFill {
				may = Text(fill.id, 34) + " may fill it"
			}
			slots = append(slots, Box{[]string{head, "⚪ free", may}, "idle"})
		}
	}
	busy := 0
	for _, s := range slots {
		if s.Style == "busy" {
			busy++
		}
	}
	for _, pair := range left { // its other runners' jobs, and any no slot names
		slots = append(slots, Box{append([]string{"<b>" + Text(pair[1].Get("runner_name"), 34) + "</b>",
			"🟢 " + Text(jobName(pair[0], pair[1]), 34)}, working(pair)...), "busy"})
	}
	name := "The " + place
	if place == "night box" {
		name = "The night box"
	}
	if len(jobs) == 0 {
		return name + " (AWS): no job, so idle or switched off", slots
	}
	others := ""
	if len(left) > 0 {
		others = fmt.Sprintf(" · %d more on its other runners", len(left))
	}
	return fmt.Sprintf("%s (AWS): %d of %d slots busy%s", name, busy, len(owners), others), slots
}

// RunnerDiagram is the runners as boxes: GitHub's (at most `boxes`), the night box's and the Muse
// box's, the gather workflow, then the jobs queued for a runner, by label.
func RunnerDiagram(ctx *hctx.Context, state *pyjson.Object, found *Found, boxes int) []string {
	items := nightItems(state)

	busyBox := func(run, job *pyjson.Object, named bool) Box {
		since := clock.ParseISOValue(job.Get("started_at"))
		took := "?"
		if !since.IsZero() {
			took = clock.HumanDelta(ctx.Now().Sub(since))
		}
		what := Text(jobName(run, job), 34)
		lines := []string{"<b>" + what + "</b>"}
		if named {
			lines = []string{"<b>" + Text(job.Get("runner_name"), 34) + "</b>", "🟢 " + what}
		}
		lines = append(lines, Text(runFor(state, items, run), 34), Text(Step_(job, 45), 34), took)
		return Box{lines, "busy"}
	}

	byPlace := map[int][][2]*pyjson.Object{}
	for _, pair := range found.Busy {
		order, _ := Where(pair[1])
		byPlace[order] = append(byPlace[order], pair)
	}
	lines := []string{"```mermaid", RunnerWrap, "flowchart TB"}
	var groups []string
	if hosted := byPlace[0]; len(hosted) > 0 {
		var shown []Box
		for _, pair := range upTo(hosted, boxes) {
			shown = append(shown, busyBox(pair[0], pair[1], false))
		}
		if len(hosted) > boxes {
			shown = append(shown, Box{[]string{fmt.Sprintf("<b>… and %d more</b>", len(hosted)-boxes),
				"not drawn: no room"}, "closed"})
		}
		lines = append(lines, Boxes("gh", fmt.Sprintf("GitHub's runners: %d busy, of the %d "+
			"the organization may hold", len(hosted), HostedRunners), shown)...)
		groups = append(groups, "gh")
	}
	pool := ctx.Cfg.Pool
	held := map[string]bool{}
	for _, pair := range found.Busy {
		for _, l := range pyjson.List(pair[1].Get("labels")) {
			held[py.Str(l)] = true
		}
	}
	asked := map[string]int{}
	for _, pair := range found.Queued {
		for _, l := range pyjson.List(pair[1].Get("labels")) {
			asked[py.Str(l)]++
		}
	}
	placed := map[string]bool{}
	for i, sid := range []string{"nb", "mb"} {
		if i >= len(BoxSlots) {
			break
		}
		slot := BoxSlots[i]
		title, here := boxSlots(ctx, state, items, slot.Place, slot.Owners, slot.Extras,
			byPlace[lookup(placeOrder, slot.Place)], asked)
		lines = append(lines, Boxes(sid, title, here)...)
		groups = append(groups, sid)
		for _, id := range slices.Concat(slot.Owners, slot.Extras) {
			placed[id] = true
		}
	}
	// A machine subscription no box's slots name (one added since `BOX_SLOTS` was written).
	var labels []string
	for _, p := range pool.Ordered() {
		if pool.OnMachine(p.ID) && !placed[p.ID] {
			labels = append(labels, p.RunsOn)
			if p.FillIn != nil {
				labels = append(labels, p.FillIn.RunsOn)
			}
		}
	}
	var idle []Box
	seen := map[string]bool{}
	for _, l := range labels {
		if seen[l] {
			continue
		}
		seen[l] = true
		if held[l] {
			continue
		}
		if asked[l] != 0 {
			idle = append(idle, Box{[]string{"<b>" + Text(l, 34) + "</b>", fmt.Sprintf("⏳ %d queued for it",
				asked[l]), "its box is starting, or full"}, "next"})
		} else {
			idle = append(idle, Box{[]string{"<b>" + Text(l, 34) + "</b>", "💤 no job",
				"idle, or its box is off"}, "closed"})
		}
	}
	if len(idle) > 0 {
		lines = append(lines, Boxes("nj", "Other AWS labels with no job", idle)...)
		groups = append(groups, "nj")
	}
	lines = append(lines, Boxes("ga", "The gather workflow", []Box{gatherBox(ctx, found)})...)
	groups = append(groups, "ga")
	if others := byPlace[3]; len(others) > 0 {
		title := fmt.Sprintf("Other runners: %d busy", len(others))
		var bs []Box
		for _, pair := range others {
			bs = append(bs, busyBox(pair[0], pair[1], true))
		}
		lines = append(lines, Boxes("ob", title, bs)...)
		groups = append(groups, "ob")
	}
	type queuedFor struct {
		label string
		jobs  [][2]*pyjson.Object
	}
	var waiting []*queuedFor
	byLabel := map[string]*queuedFor{}
	for _, pair := range found.Queued {
		var ls []string
		for _, l := range pyjson.List(pair[1].Get("labels")) {
			ls = append(ls, py.Str(l))
		}
		key := strings.Join(ls, ", ")
		if key == "" {
			key = "any"
		}
		if byLabel[key] == nil {
			byLabel[key] = &queuedFor{label: key}
			waiting = append(waiting, byLabel[key])
		}
		byLabel[key].jobs = append(byLabel[key].jobs, pair)
	}
	if len(waiting) > 0 {
		sort.SliceStable(waiting, func(i, j int) bool { return len(waiting[i].jobs) > len(waiting[j].jobs) })
		var queue []Box
		for _, w := range waiting {
			oldest := w.jobs[0] // min(…): the first of the equal ones
			for _, pair := range w.jobs[1:] {
				if py.OrStr(pair[1].Get("created_at"), "") < py.OrStr(oldest[1].Get("created_at"), "") {
					oldest = pair
				}
			}
			since := clock.ParseISOValue(oldest[1].Get("created_at"))
			count := fmt.Sprintf("⏳ %d jobs", len(w.jobs))
			if len(w.jobs) == 1 {
				count = "⏳ 1 job"
			}
			longest := ""
			if !since.IsZero() {
				longest = "the longest " + clock.HumanDelta(ctx.Now().Sub(since))
			}
			queue = append(queue, Box{[]string{"<b>" + Text(w.label, 34) + "</b>", count, longest,
				Text(jobName(oldest[0], oldest[1]), 34)}, "next"})
		}
		word := "jobs"
		if len(found.Queued) == 1 {
			word = "job"
		}
		lines = append(lines, Boxes("qu", fmt.Sprintf("Queued for a runner: %d ", len(found.Queued))+word,
			queue)...)
		groups = append(groups, "qu")
	}
	if len(groups) > 1 {
		lines = append(lines, "    "+strings.Join(groups, " ~~~ "))
	}
	lines = append(lines, Styles(lines, []string{GhostStyle})...)
	return append(lines, "```")
}

// RunnersSection is every runner and what it is doing, as boxes (`RunnerDiagram`) and a table: each
// job a runner holds, its step, what it is for and how long it has run, linked to the job; and a
// link to the comment on what each runner is for. Short of `room`, the table lists fewer runners,
// then the boxes show fewer of GitHub's.
func RunnersSection(ctx *hctx.Context, state *pyjson.Object, found *Found /* = None */, room int /* = MAX_BODY */) string {
	if found == nil {
		found = ReadRunners(ctx)
	}
	read := clockText(ctx, ctx.Now())
	explained := "What each runner and workflow is for is in a comment below."
	if url := explainedURL(ctx, state); url != "" {
		explained = "What each runner and workflow is for: [its comment](" + url + ")."
	}
	head := []string{RunnersStart, "## 🖥️ Every runner", ""}
	if found.Failed {
		return strings.Join(append(head, "The runs going could not be read at "+read+".", "",
			"<sub>"+explained+"</sub>", RunnersEnd), "\n")
	}
	busy, queued := found.Busy, found.Queued
	hosted, places := 0, pyjson.New()
	for _, pair := range busy {
		order, place := Where(pair[1])
		if order == 0 {
			hosted++
		} else {
			places.Set(place, places.Int(place)+1)
		}
	}
	counts := []string{fmt.Sprintf("%d on GitHub's (of the %d the organization may hold)", hosted,
		HostedRunners)}
	places.Items(func(place string, n any) bool {
		counts = append(counts, fmt.Sprintf("%d on the %s", n.(int), place))
		return true
	})
	runnersWord, jobsWord := "runners", "jobs"
	if len(busy) == 1 {
		runnersWord = "runner"
	}
	if len(queued) == 1 {
		jobsWord = "job"
	}
	head = append(head, fmt.Sprintf("🟢 **%d %s busy**: ", len(busy), runnersWord)+
		strings.Join(counts, ", ")+fmt.Sprintf(" · ⏳ **%d ", len(queued))+jobsWord+
		" queued** for a runner · read at "+read,
		"", GateLine(ctx, found),
		"", fmt.Sprintf("<sub>Redrawn every %s from the runs going and queued and their jobs. "+
			"%s</sub>", minutes(RunnersMinutes), explained), "")
	items := nightItems(state)
	var rows []string
	for _, pair := range upTo(busy, RunnerRows) {
		run, job := pair[0], pair[1]
		since := clock.ParseISOValue(job.Get("started_at"))
		took := "?"
		if !since.IsZero() {
			took = clock.HumanDelta(ctx.Now().Sub(since))
		}
		link := py.OrStr(job.Get("html_url"), "")
		name := "—"
		if job.Truthy("runner_name") {
			name = "`" + py.Str(job.Get("runner_name")) + "`"
		}
		_, where := Where(job)
		running := took
		if link != "" {
			running = "[" + took + "](" + link + ")"
		}
		rows = append(rows, "| "+name+" ("+where+") | "+jobName(run, job)+" | "+Step_(job, 45)+
			" | "+runFor(state, items, run)+" | "+running+" |")
	}
	var tail []string
	if found.Unread != 0 {
		word := "runs"
		if found.Unread == 1 {
			word = "run"
		}
		tail = append(tail, fmt.Sprintf("<sub>%d more %s not read.</sub>", found.Unread, word), "")
	}
	tail = append(tail, RunnersEnd)

	drawn := func(shown, boxes int) string {
		diagram := []string{"<details open><summary><b>The runners, as boxes</b></summary>", ""}
		diagram = append(diagram, RunnerDiagram(ctx, state, found, boxes)...)
		diagram = append(diagram, "", "<sub>"+RunnerLegend+"</sub>", "", "</details>", "")
		var table []string
		if len(busy) == 0 {
			table = []string{"No runner holds a job right now.", ""}
		} else {
			more := len(busy) - shown
			table = []string{"<details open><summary><b>Every busy runner's job</b>, as a table " +
				fmt.Sprintf("(%d)</summary>", len(busy)), ""}
			if shown != 0 {
				table = append(table, "| Runner | Workflow · job | Step now | For | Running |",
					"|---|---|---|---|---|")
				table = append(table, upTo(rows, shown)...)
			}
			if more > 0 {
				if shown != 0 {
					table = append(table, fmt.Sprintf("\n…and %d more.", more))
				} else {
					table = append(table, fmt.Sprintf("%d not listed: no room.", more))
				}
			}
			table = append(table, "", "</details>", "")
		}
		return strings.Join(slices.Concat(head, diagram, table, tail), "\n")
	}
	hostedBoxes := 0
	for _, pair := range busy {
		if order, _ := Where(pair[1]); order == 0 {
			hostedBoxes++
		}
	}
	var shownSteps []int
	for _, n := range []int{len(rows), len(rows) / 2, min(len(rows), 5), 0} {
		if !slices.Contains(shownSteps, n) {
			shownSteps = append(shownSteps, n)
		}
	}
	sort.Sort(sort.Reverse(sort.IntSlice(shownSteps)))
	var steps [][2]int
	for _, n := range shownSteps {
		steps = append(steps, [2]int{n, hostedBoxes})
	}
	for _, n := range BoxSteps {
		if n < hostedBoxes {
			steps = append(steps, [2]int{0, n})
		}
	}
	var section string
	for _, step := range steps {
		section = drawn(step[0], step[1])
		if py.Len(section) <= room {
			return section
		}
	}
	return section
}

var RefreshRunners = refreshRunners

// StopRed is the early stop of a bot pull request's red CI (#2948, `events.StopRedCI`) over the
// runs the runners refresh read, so it costs no call: the notes of what it did. A run it could not
// judge is a note, never an end to the redraw.
func StopRed(ctx *hctx.Context, found *Found) []string {
	var notes []string
	for _, read := range found.Read {
		if err := herr.Try(func() {
			if note := events.StopRedCI(ctx, read.Run, read.Jobs); note != "" {
				notes = append(notes, note)
			}
		}); err != nil {
			notes = append(notes, fmt.Sprintf("CI run %s was not judged: %s", py.Str(read.Run.Get("id")),
				py.SliceTo(herr.Str(err), 200)))
		}
	}
	return notes
}

// refreshRunners redraws the status issue's runners section and the progress chart alone, between
// the loop's rewrites; the rest of the issue stays as left. The runs it reads go to the early stop
// of red CI first (`StopRed`).
func refreshRunners(ctx *hctx.Context) string {
	var stopped []string
	said := redrawRunners(ctx, func(found *Found) { stopped = StopRed(ctx, found) })
	if len(stopped) > 0 {
		said += "; " + strings.Join(stopped, "; ")
	}
	return said
}

func redrawRunners(ctx *hctx.Context, read func(*Found)) string {
	state := ctx.Store.Load()
	number := state.Obj("dashboard").Get("issue")
	if !pyjson.Truthy(number) {
		return "no status issue yet"
	}
	issue := ctx.GH.GetIssue(py.MustInt(number))
	body := py.OrStr(issue.Get("body"), "")
	start, end := strings.Index(body, RunnersStart), strings.Index(body, RunnersEnd)
	if !pyjson.Equal(issue.Get("state"), "open") || start < 0 || end < start {
		return "#" + py.Str(number) + " has no runners section to redraw: the next rewrite draws it"
	}
	found := ReadRunners(ctx)
	read(found)
	top, bottom := strings.Index(body, ProgressStart), strings.Index(body, ProgressEnd)
	if 0 <= top && top < bottom && bottom < start {
		body = body[:top] + Progress(ctx, found) + body[bottom+len(ProgressEnd):]
		start, end = strings.Index(body, RunnersStart), strings.Index(body, RunnersEnd)
	}
	// Lengths in code points, as Python's len: the indices above are bytes.
	at := func(i int) int { return utf8.RuneCountInString(body[:i]) }
	rest := py.Len(body) - (at(end) + py.Len(RunnersEnd) - at(start))
	fresh := body[:start] + RunnersSection(ctx, state, found, MaxBody-rest) + body[end+len(RunnersEnd):]
	if py.Len(fresh) > MaxBody {
		return "#" + py.Str(number) + " would pass GitHub's limit: the next rewrite makes room"
	}
	if fresh == py.OrStr(issue.Get("body"), "") {
		return "#" + py.Str(number) + "'s runners are as they were, so they were not redrawn" // #3675
	}
	ctx.GH.UpdateIssue(py.MustInt(number), pyjson.New("body", fresh))
	return "redrew #" + py.Str(number) + "'s runners"
}
