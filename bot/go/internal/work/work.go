// Package work is bot/harness/work.py.
//
// The model job: one item through builder -> checks -> adversarial review, a review run of a bot pull request,
// a planning run, or a suggestion survey, all on the one subscription `plan` chose.
//
// Each role runs on the seat `plan` gave it (`plan["seats"]`): a planning session first when the item has no
// plan yet, the builder and its fixes, and the run's own adversarial reviewer, whose approval at the item's
// tier ships the change (2026-11-02, #2748; without it, a review run's final audit does). With
// `own_review_run` (the night bot's) that review is a run of its own: a build or revision builds, runs the
// checks, fixes the ones it turned red, and stops (`ChainsReview`), and the change's own review run, the next
// run on the same subscription, reviews the head it pushed in fresh adversarial sessions with the pull
// request's CI (`ci.go`), and fixes what it finds in the same run (`OwnReview`). A run whose subscription has no seat of at least medium to review in the run ends with
// the change built, for a review run to judge.
//
// This job holds no GitHub write credential. It writes `result.json` and a git bundle of the branch to the
// output directory; the deliver job checks the bundle itself and pushes it. Prompts are read into memory when
// the job starts, so nothing the model writes to disk can change what a later call is asked.
package work

import (
	"fmt"
	"math"
	"os"
	"os/signal"
	"path/filepath"
	"slices"
	"strings"
	"sync"
	"syscall"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/disk"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/gates"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/gh"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/git"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/memory"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/prompts"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/providers"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/queue"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/redact"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/resolve"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/runner"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/usage"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/verdicts"
)

// BuilderTools is BUILDER_TOOLS.
var BuilderTools = []string{
	"Agent", "Task", "Bash", "Read", "Edit", "Write", "MultiEdit", "Glob", "Grep",
	"NotebookEdit", "TodoWrite", "EnterWorktree", "ExitWorktree",
}

// ReaderTools is READER_TOOLS.
var ReaderTools = []string{"Agent", "Task", "Bash", "Read", "Glob", "Grep", "TodoWrite"}

// PlannerTools: a planner reads like a reviewer, and writes one file: its draft (`PLAN_DRAFT_FILE`).
var PlannerTools = joined(ReaderTools, "Edit", "Write", "MultiEdit")

// NetworkDeny: speed bumps, not a sandbox: a shell can always reach the network another way. The model job
// holds no GitHub write token, and the deliver job checks everything it publishes.
var NetworkDeny = func() []string {
	var out []string
	for _, tool := range []string{
		"curl", "wget", "nc", "ncat", "netcat", "ssh", "scp", "sftp", "rsync", "telnet", "gh",
		"git push", "git remote",
	} {
		out = append(out, "Bash("+tool+":*)")
	}
	return out
}()

// BuilderDeny is BUILDER_DENY.
var BuilderDeny = joined([]string{"WebFetch", "WebSearch"}, NetworkDeny...)

// ReaderDeny is READER_DENY.
var ReaderDeny = joined(BuilderDeny, "Edit", "Write", "MultiEdit", "NotebookEdit", "Bash(git commit:*)")

// PlannerDeny is PLANNER_DENY.
var PlannerDeny = joined(BuilderDeny, "NotebookEdit", "Bash(git commit:*)")

func joined(a []string, b ...string) []string {
	return append(append([]string{}, a...), b...)
}

// DiffInPrompt is DIFF_IN_PROMPT.
var DiffInPrompt = 60_000

// InstantFailureS: a call that fails sooner than this with nothing to show is the subscription's failure, not
// the item's: its CLI or login is broken (#317 part 1). A weak subscription's CLI failed every call in seconds
// from 2026-10-05, and each was charged to its item as a build or an unreadable review.
var InstantFailureS = 60

// NotesFile: the builder's running notes, at the top of the worktree. Git ignores it (`info/exclude`); the
// harness reads it when the run ends and hands it to the next agent.
var NotesFile = ".bot-notes.md"

// NotesChars is NOTES_CHARS.
var NotesChars = 8000

// NotesAsk is NOTES_ASK.
var NotesAsk = "\n\n## Keep notes for whoever picks this up\n\nKeep `" + NotesFile + "` at the " +
	"top of this worktree (git ignores it, so it is never delivered) in two\nparts, and update " +
	"it as you go, not only at the end:\n\n- `## State`, rewritten in place: the plan, what is " +
	"done, what is next, the decisions you made\n  and why, and the dead ends you hit. Keep it " +
	"short enough to read in a minute: it is what the\n  next agent reads first, so it must say " +
	"where the work stands without the log.\n- `## Log`, added to: before each step that takes " +
	"a while (a subagent, a test run, a merge, a\n  large edit), one line saying what you are " +
	"about to do and why; after it, one line saying what\n  came of it.\n\nYour session can be " +
	"cut off before its budget (below) is spent (a usage limit, a cancelled job), and the\nnext agent, " +
	"possibly another model, starts from this file, the journal of earlier runs and the\nbranch."

// PlanDraftFile: a planner's draft: the plan as it stands, which the planner keeps at the top of the worktree
// while it reads (`DRAFT_ASK`). A planning call cut off mid-way (a usage cap, the clock, a cancel) once ended
// with nothing kept: #37 lost 20 Opus minutes of planning so. Its draft now goes into the handoff and the
// journal, and the next planner, on any subscription, goes on from it. Git ignores it.
var PlanDraftFile = ".bot-plan.md"

// DraftAsk is DRAFT_ASK.
var DraftAsk = "\n\n## Keep a draft as you go\n\nKeep your plan as it stands in `" + PlanDraftFile +
	"` at the top of this worktree (git ignores it,\nand it is the one file you may write): what " +
	"you have read and found, the files to touch so far,\nand the plan's sections as far as you " +
	"have got. Write it once you know the shape of the change,\nand update it after each step " +
	"that takes a while, not only at the end. Your session can be cut\noff before its budget (below) " +
	"is spent (a usage limit, a cancelled job): the next planner, possibly another\nmodel, starts " +
	"from that file and this run's journal. That file is the plan: the harness reads it when you stop."

// TurnCappedCLIs are the CLIs that stop a call at `max_turns` (`--max-turns`, Muse's `--max-model-steps`):
// only theirs is told a turn count in its budget (`BudgetAsk`).
var TurnCappedCLIs = []string{"claude", "muse"}

// BudgetAsk tells a call what it may spend (#8032): a model that does not know its budget holds back, or
// rushes for a stop it cannot see. `minutes` is the call's limit as `Call` sets it (its role's
// `call_timeout_minutes`, or less when the run's time budget ends first, `bound`); `turns` is its
// `max_turns`, 0 when its CLI does not count turns.
func BudgetAsk(minutes, turns int, bound bool) string {
	limit := fmt.Sprintf("up to %d minutes", minutes)
	if turns > 0 {
		limit += fmt.Sprintf(" and %d turns", turns)
	}
	why := "its own limit"
	if bound {
		why = "what is left of this run's time budget"
	}
	return "\n\n## Your budget\n\nThis call has " + limit + " (" + why + "). Spend what the task needs " +
		"within it:\nreading, building and running the checks that prove the change are what it is " +
		"for, and a\nchange finished well inside it is worth more than one cut short to stop early. " +
		"A usage limit or\na cancelled job can still end the call sooner."
}

// JournalRunsShown: how many earlier runs a first prompt lists from the journal; the file in the worktree has
// them all.
var JournalRunsShown = 20

// DiedReason: what a killed job's last checkpoint says (`Worker._checkpoint`, #342): `result.json` holds this
// until the run's own end writes over it, so a job that never gets there still hands its work on.
var DiedReason = "the model job stopped before it finished (cancelled, past its time limit, or its " +
	"runner was lost); this is its last checkpoint, after {calls} model call(s)"

// SwitchUpAfter: rounds in a row the reviewer sends back while the builder runs on a lane's weaker model,
// before the run moves the builder to the lane's strongest one (`Worker._switch`).
var SwitchUpAfter = 2

// SwitchAsk: what a builder on a lane with two models is told (`Worker._switch_ask`).
var SwitchAsk = "\n\n## Your model\n\nThis run's lane can run {models}, and this pass runs on " +
	"`{model}`. You choose what the next pass of\nthis run runs on: when this needs more than you " +
	"can give it (a subtle rule, a hard conflict, a fix\nyou could not find), put " +
	"`\"next_model\": \"{up}\"` in your report's header; when what is left is plain\nwork, " +
	"`\"next_model\": \"{down}\"`. Leave it out to stay on `{model}`.{floor}"

// PlanCut is PLAN_CUT.
var PlanCut = "\n\n…(the plan was cut here; the planner wrote more)"

// HardFiles is how many changed files make an item hard by their number alone (`DifficultyRule`; CLAUDE.md
// rule 11 and docs/issues-and-patches.md, How hard it is, say "about 40").
var HardFiles = 40

// DifficultyRule is the rule a planner rates an item by (#2748: medium or hard), as the plan and split prompts
// read it (`$difficulty_rule`). `$hard_files` is `HardFiles`.
var DifficultyRule = "" +
	"An item is **hard** if any line below holds; otherwise it is **medium**.\n" +
	"\n" +
	"1. **Engine rules:** the rules or the resolution loop (`crates/engine/src/`).\n" +
	"2. **The AI:** its decisions or its search (`crates/ai/src/`).\n" +
	"3. **Design across crates:** a change several crates or apps must agree on, beyond a call\n" +
	"   site or a test.\n" +
	"4. **A migration:** a database migration (`crates/server/migrations/`), or moving data or\n" +
	"   state between shapes.\n" +
	"5. **Big:** about $hard_files files or more changed in all, the tests included.\n" +
	"\n" +
	"Torn between the two, take the harder: rate **hard**. A medium item is planned, built and\n" +
	"approved by a medium model (Muse, Gemini, GPT or Sonnet); a hard one by Opus alone."

// SettingsFiles is SETTINGS_FILES.
var SettingsFiles = []string{".claude/settings.json", ".claude/settings.local.json", ".mcp.json"}

// Manifests: the files that say what the install installs: the web's pnpm workspace and the Rust workspace. A
// change to one runs the install again.
var Manifests = []string{"package.json", "pnpm-lock.yaml", "pnpm-workspace.yaml", ".npmrc",
	"Cargo.toml", "Cargo.lock", "rust-toolchain.toml"}

// LongActions: the runs that start only `start_headroom` under each cap (`_start_check`; the router holds the
// same line in `plan._usable` and `plan.lane_planners`): a build, a revision, and a plan, which an Opus
// planner can spend 20 minutes on (#37 was cut off 4 minutes into a plan that started just under its cap).
var LongActions = []string{"build", "revise", "plan"}

// KindStatus: how an interruption ends the item: `stop` and `infra` have statuses of their own; the rest
// (`budget`, `usage`, `halt`, and `disk`) are `interrupted` and requeue.
var KindStatus = map[string]string{"stop": "stopped", "infra": "infra"}

// Interrupt: stop the item now and hand what exists to the deliver job.
type Interrupt struct {
	Reason string
	Kind   string
	// ResetAt is "" for None.
	ResetAt string
}

// NewInterrupt is Interrupt(...).
func NewInterrupt(reason string, kind string /* = "budget" */, resetAt string /* = None */) *Interrupt {
	return &Interrupt{Reason: reason, Kind: kind, ResetAt: resetAt}
}

func (e *Interrupt) Error() string { return e.Reason }

// Probe is what a probe returns when the run must stop: the reason, and its kind (`halt`, `stop` for a person
// stopping this item, `suspend` for the run's subscription suspended, or `usage`). ok false is Python's None.
type Probe func(lastUsage *pyjson.Object) (reason, kind string, ok bool)

// IsManifest is work._is_manifest.
func IsManifest(path string) bool {
	return contains(Manifests, path[strings.LastIndex(path, "/")+1:])
}

func contains(list []string, s string) bool {
	for _, e := range list {
		if e == s {
			return true
		}
	}
	return false
}

func or(s, def string) string {
	if s != "" {
		return s
	}
	return def
}

func fixWhy(after string, findings []*verdicts.Finding) string {
	if len(findings) == 0 {
		return after + " sent it back"
	}
	first := findings[0]
	return fmt.Sprintf("%s sent it back with %d blocking finding(s); first `%s`: %s", after,
		len(findings), first.Where, first.Claim)
}

func verdictOutcome(review *verdicts.Review, result *runner.RunResult) string {
	if !review.Readable {
		return "no verdict could be read: " + callOutcome(result)
	}
	blocking := review.Blocking()
	if len(blocking) == 0 {
		return fmt.Sprintf("approve (%d note(s))", len(review.Notes()))
	}
	first := blocking[0]
	return fmt.Sprintf("changes: %d blocking; first `%s`: %s", len(blocking), first.Where, first.Claim)
}

func callOutcome(result *runner.RunResult) string {
	turns := ""
	if result.Turns != nil && *result.Turns != 0 {
		turns = fmt.Sprintf(", %d turns", *result.Turns)
	}
	if result.Extra.Truthy("usage_stop") {
		return "cut off at its usage cap: " + py.Str(result.Extra.Get("usage_stop"))
	}
	if result.RateLimited() {
		return "refused: the usage limit"
	}
	if result.TimedOut {
		return "timed out" + turns
	}
	if !result.OK {
		return py.SliceTo(redact.Redact("failed"+turns+": "+or(result.Error, "no error given"), nil), 300)
	}
	return "ended" + turns
}

type modelRunner interface {
	Run(request *runner.RunRequest) *runner.RunResult
}

type trailer interface {
	Trail(transcript string) string
}

// AskedModel is the model the builder asked its next pass to run on, and the round it asked in.
type AskedModel struct {
	Model string
	Cycle int
}

// Worker is work.Worker.
type Worker struct {
	Cfg     *config.Config
	Plan    *pyjson.Object
	Runner  any
	Repo    *git.Git
	WorkDir string
	OutDir  string
	Probe   Probe
	// AfterCall: run after every model call: keeps a login the CLI just refreshed (`logins.seal`), so a job that
	// is killed later still hands it on.
	AfterCall func()
	Now       func() time.Time
	Env       map[string]string
	Started   time.Time
	Deadline  time.Time
	Templates map[string]string
	System    string
	Provider  *providers.Provider
	// OnMachine and Gates: the checks this run runs. On the bot's machine, only those marked for it
	// (`Gate.machine`): every job there shares two vCPUs, and CI on the pull request runs the rest anyway.
	OnMachine bool
	Gates     []*config.Gate
	// DiskReader: how full the disk is (`disk.reading`), read on the machine only: its subscriptions share one
	// disk, and a full one fails whichever job writes next.
	DiskReader   func() *pyjson.Object
	MemoryReader func() *pyjson.Object
	// Memory is what the readings came to (`memory.Add`), `result.json`'s `memory`. WatchMemory adds to it from
	// its own goroutine, so memoryMu guards it.
	Memory   *pyjson.Object
	memoryMu sync.Mutex
	// BuildSeat, ReviewSeat and PlanSeat: the model each role runs on. A plan from before seats runs every role
	// on the subscription's main model.
	BuildSeat  *providers.Seat
	ReviewSeat *providers.Seat
	PlanSeat   *providers.Seat
	MainSeat   *providers.Seat
	// Switchable: the seats this run may move its builder between (`_switch`): the account's own seats, when they
	// span more than one tier.
	Switchable      []*providers.Seat
	SentBack        int
	Asked           *AskedModel
	PlanText        string
	Minutes         float64
	Tokens          *pyjson.Object
	CostUSD         float64
	BuildTranscript string
	Planning        bool
	Who             *git.Identity
	LastUsage       *pyjson.Object
	StartUsage      *pyjson.Object
	// LastHour: the reset of the 5-hour session whose last hour this run took (`providers.last_hour_of`): its
	// 5-hour cap stays lifted until then. The zero time is None.
	LastHour      time.Time
	Calls         int
	Wt            *git.Git
	BaseRef       string
	BaseSHA       string
	StartSHA      string
	InstalledAt   string
	ApprovedSHA   string
	BaseWt        *git.Git
	BaseGateCache *pyjson.Object
	// ScopedGates are the gates as the last check ran them (`gates.ForChange`), which the base runs too.
	ScopedGates []*config.Gate
	PutBack     []string
	WipUsed     string
	Resolved    []*resolve.Resolution
	// CarryBuild and CarryReview: for a conflict revision of a cleared change: what its builder and its reviewer
	// are told (`_cleared_notes`).
	CarryBuild  string
	CarryReview string
	Result      *pyjson.Object
	Steps       []*pyjson.Object
	Dying       bool
	// Signalled: the stop a signal asked for (`_on_signal`), kept so that one swallowed by a reading's `except
	// Exception` is raised again at the next checkpoint or call (`_signalled`).
	Signalled  string
	Trapped    map[syscall.Signal]bool
	ReviewFunc func(cycle int, report *verdicts.BuildReport, results []*gates.GateResult,
		previous []*verdicts.Finding, context string, maxCycles *int, role string) *verdicts.Review
	// Sessions: what lets this run keep its own Claude session and resume the one the item's last run on this
	// subscription kept (`session.go`, #2748); nil keeps and resumes none.
	Sessions *Sessions
	session  sessionState

	// EarlierPlan: this run plans an item again, and the plan it had is its planner's draft (`earlierPlan`).
	EarlierPlan bool
	// lastLimit: the limit the last model call ran under (`Call`, #6086).
	lastLimit callLimit

	GH     gh.Client
	ciRead string
	// Alert is the code scanning alert this run's issue is about (`readAlert`), 0 for none, and AlertOpen whether
	// it was open as the run started.
	Alert     int
	AlertOpen bool
	// alertSeverity is the alert's, falseAlert whether the planner found it a
	// false positive, and alertSeat the model of its second read (`readerSeat`).
	alertSeverity string
	falseAlert    bool
	alertSeat     *providers.Seat

	final finalState
	// readings is every usage reading this run took, for the usage history (#2749, `usage.Note`); readingsMu
	// guards it, since a call's watch adds to it from its own goroutine. None is kept without `usage_history`.
	readings   []any
	readingsMu sync.Mutex

	sigMu sync.Mutex
	sigCh chan os.Signal
}

func NewWorker(cfg *config.Config, plan *pyjson.Object, runner any, repoDir string, workDir string, outDir string, probe Probe /* = None */, afterCall func() /* = None */, now func() time.Time /* = None */, env map[string]string /* = None */, diskReader func() *pyjson.Object /* = None */, memoryReader func() *pyjson.Object /* = None */) *Worker {
	x := &Worker{Cfg: cfg, Plan: plan, Runner: runner, Memory: pyjson.New()}
	x.Repo = git.NewGit(repoDir, env)
	x.WorkDir = workDir
	x.OutDir = outDir
	x.Probe = probe
	x.AfterCall = afterCall
	x.Now = now
	if x.Now == nil {
		x.Now = func() time.Time { return clock.Now(cfg.NowOverride) }
	}
	if env != nil {
		x.Env = make(map[string]string, len(env))
		for k, v := range env {
			x.Env[k] = v
		}
	} else {
		x.Env = config.ChildEnv(nil, nil)
	}
	x.Started = x.Now()
	x.Deadline = x.Started.Add(time.Duration(cfg.JobBudgetMinutes) * time.Minute)
	x.Templates = map[string]string{}
	for _, name := range prompts.Names {
		template, err := prompts.Load(name, promptsDir())
		herr.Must(err)
		x.Templates[name] = template.Template
	}
	name := config.Name
	who := name + ", a bot"
	if strings.HasPrefix(name, "the ") {
		who = name
	}
	x.System = x.substitute("system", map[string]string{
		"bot": cfg.BotLogin, "repo": cfg.Repo, "title": strings.TrimPrefix(name, "the "),
		"who": who})
	x.Provider = cfg.Pool.Get(py.OrStr(plan.Get("provider"), ""))
	if x.Provider == nil {
		x.Provider = cfg.Pool.Ordered()[0]
	}
	x.OnMachine = !providers.Hosted(py.OrStr(plan.Get("runs_on"), x.Provider.RunsOn))
	x.Gates = []*config.Gate{}
	for _, gate := range cfg.Gates {
		if gate.Machine || !x.OnMachine {
			x.Gates = append(x.Gates, gate)
		}
	}
	x.DiskReader = diskReader
	if x.DiskReader == nil {
		x.DiskReader = func() *pyjson.Object {
			dir := x.WorkDir
			if !exists(dir) {
				dir = cfg.Root
			}
			return disk.Reading(dir, x.Now())
		}
	}
	x.MemoryReader = memoryReader
	if x.MemoryReader == nil {
		x.MemoryReader = func() *pyjson.Object { return memory.Reading(x.Now(), py.Str(memory.Proc)) }
	}
	main := cfg.Pool.Seats(x.Provider)[0]
	seats := pyjson.Obj(plan.Get("seats"))
	x.BuildSeat = x.seat(seats, "build")
	if x.BuildSeat == nil {
		x.BuildSeat = main
	}
	x.ReviewSeat = main
	if seats != nil {
		x.ReviewSeat = x.seat(seats, "review")
	}
	x.PlanSeat = x.seat(seats, "plan")
	x.MainSeat = main
	own := cfg.Pool.Seats(x.Provider)
	tiers := map[string]bool{}
	for _, seat := range own {
		tiers[seat.Tier] = true
	}
	x.Switchable = []*providers.Seat{}
	if len(tiers) > 1 {
		x.Switchable = own
	}
	x.Tokens = pyjson.New("input", 0, "output", 0, "cache_read", 0, "cache_write", 0)
	x.Who = git.IdentityBot(cfg.BotLogin, cfg.BotUserID)
	x.BaseRef = "origin/" + cfg.DefaultBranch
	x.BaseGateCache = pyjson.New()
	x.PutBack = []string{}
	x.Resolved = []*resolve.Resolution{}
	x.Result = pyjson.New(
		"version", 1,
		"action", plan.Get("action"),
		"number", plan.Get("number"),
		"status", "failed",
		"reason", "",
		"started_at", clock.ISO(x.Started),
		"cycles", []any{},
		"provider", x.Provider.ID,
		"family", x.Provider.Family,
		"seats", pyjson.New("plan", seatDict(x.PlanSeat),
			"build", x.BuildSeat.ToDict(),
			"review", seatDict(x.ReviewSeat)),
		"switches", []any{},
		"steps", []any{},
	)
	x.Steps = []*pyjson.Object{}
	x.Trapped = map[syscall.Signal]bool{}
	return x
}

func promptsDir() string { return config.PromptsDir }

func seatDict(seat *providers.Seat) any {
	if seat == nil {
		return nil
	}
	return seat.ToDict()
}

func (x *Worker) planItem(key string) any {
	v, ok := x.Plan.Lookup(key)
	if !ok {
		herr.Raise(py.KeyError(key))
	}
	return v
}

func (x *Worker) planIn(key string, values ...string) bool {
	s, ok := x.Plan.Get(key).(string)
	return ok && contains(values, s)
}

func (x *Worker) seat(seats *pyjson.Object, role string) *providers.Seat {
	entry := pyjson.Obj(seats.Get(role))
	if entry == nil {
		return nil
	}
	return x.Cfg.Pool.Seat(x.Provider.ID, py.OrStr(entry.Get("model"), ""))
}

// SeatFor is work.Worker.seat_for.
// RoleEffort is the effort a call in `role` runs at on `seat`: a fix at the subscription's `fix_effort`, a
// review at its `review_effort` (`high` with none), the builder's own calls (build and revise) at
// its `build_effort` (#5841), a seat's own `fix_effort` and `build_effort` first (#8718), and the rest (plans, surveys, the judge) at the seat's own effort.
func RoleEffort(provider *providers.Provider, seat *providers.Seat, role string) string {
	switch {
	case role == "fix" && or(seat.FixEffort, provider.FixEffort) != "":
		return or(seat.FixEffort, provider.FixEffort)
	case role == "review":
		return or(provider.ReviewEffort, "high")
	case role == "plan" && provider.PlanEffort != "":
		return provider.PlanEffort
	case slices.Contains(BuilderRoles, role) && or(seat.BuildEffort, provider.BuildEffort) != "":
		return or(seat.BuildEffort, provider.BuildEffort)
	}
	return seat.Effort
}

// EscalatedRoleEffort is `RoleEffort` for an escalated item (#8718): its plan, the consult, at
// `config.ConsultEffort` at least, and its build, revisions and fixes at `config.EscalatedEffort` at least. A
// review keeps its own.
func EscalatedRoleEffort(provider *providers.Provider, seat *providers.Seat, role string) string {
	effort := RoleEffort(provider, seat, role)
	switch {
	case role == "plan":
		return providers.HarderEffort(effort, config.ConsultEffort)
	case role == "fix" || slices.Contains(BuilderRoles, role):
		return providers.HarderEffort(effort, config.EscalatedEffort)
	}
	return effort
}

// escalated is: this item failed `config.StepUpAfter` times (#8718; the plan's `escalated`, `plan.Claim`).
func (x *Worker) escalated() bool { return x.Plan.Truthy(queue.EscalatedKey) }

// buildFloor is the weakest tier that may build this run's item (`queue.BuildFloor`).
func (x *Worker) buildFloor() string {
	if x.escalated() {
		return config.EscalatedTier
	}
	return config.MinTier[x.Difficulty()]
}

// BuilderRoles are the calls `build_effort` sets (#5841): the builder's, which follow a plan.
var BuilderRoles = []string{"build", "revise"}

func (x *Worker) SeatFor(role string) *providers.Seat {
	switch role {
	case "plan":
		if x.PlanSeat != nil {
			return x.PlanSeat
		}
		return x.MainSeat
	case "review":
		if x.ReviewSeat != nil {
			return x.ReviewSeat
		}
		return x.BuildSeat
	case "suggest":
		return x.MainSeat
	case "alert":
		if x.alertSeat != nil {
			return x.alertSeat
		}
		return x.MainSeat
	case "judge":
		// A second look at a survey's suggestions (`suggestions.auto_approve`): the review seat where the
		// subscription has one, so another model judges where it can.
		if x.ReviewSeat != nil {
			return x.ReviewSeat
		}
		return x.MainSeat
	}
	return x.BuildSeat // build, fix and revise
}

// CyclesCap is in-run review verdict rounds for this item's difficulty (#725): 3 for a medium item, then it
// goes to its final audit; 10 for a hard one, which stays with Opus.
func (x *Worker) CyclesCap() int {
	return py.MustInt(x.Cfg.MaxReviewCycles.GetOr(x.Difficulty(), 3))
}

// Verdict rounds earlier runs used with this owner tier (#725): usage pauses, infra failures, halts and stops
// never reach a verdict, so they never spend one.
func (x *Worker) roundsSpent() int {
	if py.OrStr(x.Plan.Get("round_tier"), "") != x.BuildSeat.Tier {
		return 0
	}
	used := x.Plan.Get("rounds_used")
	if !pyjson.Truthy(used) {
		used = 0
	}
	return py.MustInt(used)
}

// The run used every verdict round with this owner (#725): a hard item stays unapproved, for the strike path;
// a medium item's kept work goes to its lane's final audit, on another subscription when one is free (#2748).
func (x *Worker) roundsOut(total int) (string, string) {
	if x.Difficulty() == "hard" {
		return "not_approved", fmt.Sprintf("no approval after %d review cycles", total)
	}
	return "built", fmt.Sprintf("used its %d review rounds with this owner; the work is kept for %s",
		total, "its final audit, another subscription's when one is free")
}

// Difficulty is the item's difficulty as this run knows it: the planner's rating when it rated it in this run,
// else the plan's.
func (x *Worker) Difficulty() string {
	rated := pyjson.Obj(x.Result.Obj("plan").Get("rating"))
	planned := py.OrStr(x.Plan.Get("difficulty"), "medium")
	if _, ok := config.MinTier[planned]; !ok {
		planned = "medium"
	}
	found := py.OrStr(rated.Get("difficulty"), planned)
	if _, ok := config.MinTier[found]; !ok {
		found = planned
	}
	if x.ratingSource() == "bot" {
		if difficultyIndex(planned) > difficultyIndex(found) {
			found = planned
		}
	}
	return found
}

func difficultyIndex(d string) int {
	for i, name := range config.Difficulties {
		if name == d {
			return i
		}
	}
	return -1
}

func tierRank(tier string) int {
	for i, name := range providers.Tiers {
		if name == tier {
			return i
		}
	}
	return -1
}

func strongestSeat(seats []*providers.Seat) *providers.Seat {
	best := seats[0]
	for _, s := range seats[1:] {
		if tierRank(s.Tier) > tierRank(best.Tier) {
			best = s
		}
	}
	return best
}

func weakestSeat(seats []*providers.Seat) *providers.Seat {
	best := seats[0]
	for _, s := range seats[1:] {
		if tierRank(s.Tier) < tierRank(best.Tier) {
			best = s
		}
	}
	return best
}

// Switch moves this run's builder to the lane's seat running `model`: each Claude account runs Opus and Sonnet
// both, and its run switches between them as the work needs, never under the item's difficulty (`MIN_TIER`).
// The reviewer stays as assigned, since the review rule counts its tier. Returns whether it moved.
func (x *Worker) Switch(model string, why string, cycle int) bool {
	var target *providers.Seat
	for _, seat := range x.Switchable {
		if seat.Model == model {
			target = seat
			break
		}
	}
	if target == nil || target.Model == x.BuildSeat.Model {
		return false
	}
	if !target.Does("build") || !providers.TierAtLeast(target.Tier, x.buildFloor()) {
		return false
	}
	appendTo(x.Result, "switches", pyjson.New("n", cycle, "from", x.BuildSeat.Model,
		"to", target.Model, "why", why))
	x.BuildSeat = target
	x.SentBack = 0
	return true
}

// budgetAsk is `BudgetAsk` for a call of `timeoutS` seconds and `maxTurns` turns on this worker's CLI.
func (x *Worker) budgetAsk(timeoutS, maxTurns int) string {
	turns := 0
	if x.Provider != nil && slices.Contains(TurnCappedCLIs, x.Provider.CLI) {
		turns = maxTurns
	}
	return BudgetAsk(max(1, timeoutS/60), turns, x.lastLimit.budget)
}

func (x *Worker) switchAsk() string {
	if len(x.Switchable) == 0 {
		return ""
	}
	floor := x.buildFloor()
	strongest := strongestSeat(x.Switchable)
	weakest := weakestSeat(x.Switchable)
	note := ""
	if !providers.TierAtLeast(weakest.Tier, floor) {
		is := "`difficulty:" + x.Difficulty() + "`"
		if x.escalated() {
			is = "escalated"
		}
		note = fmt.Sprintf(" This item is %s, which keeps its builder on `%s`, so "+
			"asking for `%s` changes nothing.", is, strongest.Model, weakest.Model)
	}
	var models []string
	for _, seat := range x.Switchable {
		models = append(models, fmt.Sprintf("`%s` (%s)", seat.Model, seat.Tier))
	}
	return pyFormat(SwitchAsk, map[string]any{"models": strings.Join(models, " and "),
		"model": x.BuildSeat.Model, "up": strongest.Model, "down": weakest.Model, "floor": note})
}

// SecondsLeft is work.Worker.seconds_left.
func (x *Worker) SecondsLeft() float64 {
	return x.Deadline.Sub(x.Now()).Seconds()
}

// Check raises Interrupt when a halt, a stop, the usage stop or the clock says to stop.
func (x *Worker) Check() {
	x.signalled()
	if x.SecondsLeft() < float64(x.Cfg.MinMinutesForACall*60) {
		herr.Raise(NewInterrupt("the run's time budget is spent", "budget", ""))
	}
	if x.Probe != nil {
		if reason, kind, ok := x.Probe(x.LastUsage); ok {
			herr.Raise(NewInterrupt(reason, kind, ""))
		}
	}
}

func (x *Worker) Render(name string, values *pyjson.Object) string {
	strs := map[string]string{}
	values.Items(func(k string, v any) bool {
		strs[k] = py.Str(v)
		return true
	})
	return x.substitute(name, strs)
}

func (x *Worker) substitute(name string, values map[string]string) string {
	text, ok := x.Templates[name]
	if !ok {
		herr.Raise(py.KeyError(name))
	}
	out, err := pyTemplate(text).substitute(values)
	herr.Must(err)
	return out
}

// Delete untracked Claude settings in the worktree, so no call inherits a hook or an MCP server an earlier
// call planted.
func (x *Worker) clearSettings(cwd string) {
	for _, name := range SettingsFiles {
		target := filepath.Join(cwd, name)
		if !exists(target) {
			continue
		}
		if code, _ := run(git.NewGit(cwd, x.Env), false, "ls-files", "--error-unmatch", name); code != 0 {
			unlink(target)
		}
	}
}

// Step records one step of the run for the item's journal (`journal.section`): a model call, a check run, a
// merge of `main`. Returns the entry, which the caller may fill in.
func (x *Worker) Step(step string, why string /* = "" */, fields *pyjson.Object) *pyjson.Object {
	entry := pyjson.New("at", clock.ISO(x.Now()), "step", step, "why", why)
	entry.Update(fields)
	x.Steps = append(x.Steps, entry)
	x.Result.Set("steps", pyjson.ListOf(x.Steps))
	return entry
}

func (x *Worker) cameOfIt(outcome string) {
	for i := len(x.Steps) - 1; i >= 0; i-- {
		if s, _ := x.Steps[i].Get("step").(string); s == "call" {
			x.Steps[i].Set("outcome", py.SliceTo(outcome, 300))
			return
		}
	}
}

// Call is one model call. A `reader` may read and run things but not edit them; a `drafting` reader (the
// planner) may also write its draft (`PLAN_DRAFT_FILE`), and the end of its session goes into the handoff.
func (x *Worker) Call(role string, prompt string, cwd string, reader bool, why string /* = "" */, drafting bool /* = False */) *runner.RunResult {
	x.signalled()    // never start a call after a cancel
	x.callHeadroom() // never start a call the cap will kill halfway (#695)
	x.Calls++
	x.clearSettings(cwd)
	// Each kind of call has its own limit (#6086): a plan is done or lost long before a build is.
	limit := x.Cfg.CallTimeout(limitKey(role, drafting))
	timeout := int(math.Min(float64(limit*60), x.SecondsLeft()-300))
	x.lastLimit = callLimit{minutes: limit, budget: float64(limit*60) > x.SecondsLeft()-300}
	where := x.WorkDir
	if x.Cfg.UploadTranscripts {
		where = x.OutDir
	}
	transcript := filepath.Join(where, "transcripts", fmt.Sprintf("%02d-%s.jsonl", x.Calls, role))
	if !reader {
		prompt += NotesAsk + x.switchAsk()
	}
	if !reader || drafting {
		x.BuildTranscript = transcript
	}
	if drafting {
		prompt += DraftAsk
	}
	seat := x.SeatFor(role)
	step := x.Step("call", or(why, role), pyjson.New("role", role, "model", seat.Model, "n", x.Calls))
	tools, deny := BuilderTools, BuilderDeny
	if drafting {
		tools, deny = PlannerTools, PlannerDeny
	} else if reader {
		tools, deny = ReaderTools, ReaderDeny
	}
	maxTurns := x.Cfg.MaxTurns.Get(role)
	if !pyjson.Truthy(maxTurns) {
		v, ok := x.Cfg.MaxTurns.Lookup("review")
		if !ok {
			herr.Raise(py.KeyError("review"))
		}
		maxTurns = v
	}
	prompt += x.budgetAsk(timeout, py.MustInt(maxTurns))
	effort := RoleEffort(x.Provider, seat, role)
	if x.escalated() {
		effort = EscalatedRoleEffort(x.Provider, seat, role)
	}
	if role == "review" && x.Plan.Truthy("spot_check") {
		effort = config.SpotCheckEffort
	}
	var usageStop func(*pyjson.Object) string
	if x.Provider.Limits.Stops().Len() > 0 {
		usageStop = x.usageStop
	}
	var usageSeen func(*pyjson.Object)
	if x.Cfg.RecordsUsage() {
		usageSeen = func(reading *pyjson.Object) { x.noteReading(reading, x.callSource(), "call", time.Time{}) }
	}
	request := &runner.RunRequest{
		Role:            role,
		Prompt:          prompt,
		Cwd:             cwd,
		SystemAppend:    x.System,
		AllowedTools:    tools,
		DisallowedTools: deny,
		MaxTurns:        py.MustInt(maxTurns),
		TimeoutS:        max(60, timeout),
		Model:           seat.Model,
		Effort:          effort,
		Transcript:      transcript,
		ExtraDirs:       x.gitDirs(cwd),
		UsageStop:       usageStop,
		UsageSeen:       usageSeen,
	}
	// The call, and its tally on `step`: in its own session's continuation when the item's last run here kept
	// one, else (and whenever that fails) fresh (`session.go`, #2748).
	result, step := x.runCall(request, step, reader, drafting)
	x.readMemory()
	if x.AfterCall != nil {
		x.AfterCall()
	}
	if result.Usage.Len() > 0 {
		x.LastUsage = result.Usage
	}
	x.noteCall(result)
	if result.Extra.Truthy("usage_stop") {
		herr.Raise(NewInterrupt(fmt.Sprintf("`%s` stops mid-call: %s", x.Provider.ID,
			py.Str(result.Extra.Get("usage_stop"))), "usage", ""))
	}
	if result.RateLimited() {
		herr.Raise(NewInterrupt(fmt.Sprintf("`%s` reached its usage limit", x.Provider.ID), "usage",
			result.ResetAt))
	}
	if result.Infra() {
		herr.Raise(NewInterrupt(fmt.Sprintf("the %s CLI could not run: %s", x.Provider.CLI,
			py.Str(noneIfEmpty(result.Error))), "infra", ""))
	}
	if !result.OK && !result.TimedOut && strings.TrimSpace(result.Text) == "" &&
		result.DurationS < float64(InstantFailureS) {
		herr.Raise(NewInterrupt(fmt.Sprintf("the %s CLI failed at once: %s", x.Provider.CLI,
			or(result.Error, "it said nothing")), "infra", ""))
	}
	return result
}

func (x *Worker) tally(step *pyjson.Object, result *runner.RunResult) {
	step.Set("minutes", py.RoundN(result.DurationS/60, 1))
	step.Set("outcome", callOutcome(result))
	if result.Tokens.Len() > 0 {
		these := pyjson.New()
		for _, name := range x.Tokens.Keys() {
			n := tokenCount(result.Tokens, name)
			x.Tokens.Set(name, x.Tokens.Int(name)+n)
			these.Set(name, n)
		}
		step.Set("tokens", these)
	}
	if result.CostUSD != nil && *result.CostUSD != 0 {
		x.CostUSD += *result.CostUSD
		step.Set("cost_usd", py.RoundN(*result.CostUSD, 4))
	}
	x.Minutes += result.DurationS / 60
}

func tokenCount(tokens *pyjson.Object, name string) int {
	v := tokens.Get(name)
	if !pyjson.Truthy(v) {
		return 0
	}
	return py.MustInt(v)
}

// noteReading keeps one usage reading for the usage history (#2749, `usage.Note`), read now from `source`
// `during` the run, with the caps in force on it as the run holds them, and a refusal's end. Nothing without
// `usage_history`.
func (x *Worker) noteReading(reading *pyjson.Object, source, during string, refusedUntil time.Time) {
	if !x.Cfg.RecordsUsage() {
		return
	}
	now := x.Now()
	observed := reading.Copy()
	observed.Set("observed_at", clock.ISO(now))
	caps := x.Provider.CapsAt(now, x.Cfg.Timezone, observed, x.LastHour)
	x.readingsMu.Lock()
	defer x.readingsMu.Unlock()
	x.readings = usage.Note(x.readings, now, source, during, reading, caps, refusedUntil)
}

func (x *Worker) noteCall(result *runner.RunResult) {
	switch {
	case result.RateLimited():
		x.noteReading(result.Usage, "refusal", "call", usage.RefusalEnd(result.ResetAt, x.Now()))
	case result.Usage.Len() > 0 && x.polls():
		x.noteReading(result.Usage, "usage-command", "after", time.Time{})
	case result.Usage.Len() > 0:
		x.noteReading(result.Usage, "stream", "call", time.Time{})
	}
}

func (x *Worker) polls() bool {
	poller, ok := x.Runner.(interface{ PollsUsage() bool })
	return ok && poller.PollsUsage()
}

func (x *Worker) callSource() string {
	if x.polls() {
		return "usage-command"
	}
	return "stream"
}

// While a call runs: the reading it just streamed, against the provider's caps (and its `off_hours` ones
// outside its window). A reason stops the call there.
func (x *Worker) usageStop(usage *pyjson.Object) string {
	return x.refusal(usage, false)
}

// `usage`, read now, against the provider's caps. A reading that finds its session's last hour
// (`providers.last_hour_of`) lifts the 5-hour cap for the rest of the run, until that session resets: the
// run's own spending past the cap must not stop it.
func (x *Worker) refusal(usage *pyjson.Object, starting bool /* = False */) string {
	now := x.Now()
	reading := usage.Copy()
	reading.Set("observed_at", clock.ISO(now))
	if found := providers.LastHourOf(x.Provider, reading, now, x.Cfg.Timezone); !found.IsZero() {
		x.LastHour = found
	}
	return providers.Refusal(x.Provider, pyjson.New("usage", reading), now, x.Cfg.Timezone,
		starting, x.LastHour)
}

// Before each model call: the latest reading against the caps, with no headroom margin (a run going on stops
// at the cap itself, `providers.refusal`). Short of room the run stops here, with its commits bundled and its
// handoff written (`_interrupted`), instead of starting a call the cap kills halfway (#695).
func (x *Worker) callHeadroom() {
	if x.LastUsage.Len() == 0 {
		return
	}
	if reason := x.refusal(x.LastUsage, false); reason != "" {
		herr.Raise(NewInterrupt(fmt.Sprintf("`%s` stops before its next call: %s", x.Provider.ID,
			reason), "usage", ""))
	}
}

// The fresh reading taken just before the run: a run over its cap, or a build, revision or plan without
// `start_headroom` under it, ends here before any model work. Without it a run started from whatever reading
// the last run left.
func (x *Worker) startCheck() {
	if x.StartUsage.Len() == 0 {
		return
	}
	x.LastUsage = x.StartUsage
	reason := x.refusal(x.StartUsage, x.planIn("action", LongActions...))
	source := "ping" // a Claude account's Haiku turn (`cmd_work`)
	if x.polls() {
		source = "usage-command"
	}
	x.noteReading(x.StartUsage, source, "before", time.Time{})
	if reason != "" {
		herr.Raise(NewInterrupt(fmt.Sprintf("`%s` stops before it starts: %s", x.Provider.ID,
			reason), "usage", ""))
	}
}

func (x *Worker) gitDirs(cwd string) []string {
	code, out := run(git.NewGit(cwd, x.Env), false, "rev-parse", "--path-format=absolute",
		"--git-common-dir")
	found := ""
	if code == 0 {
		found = strings.TrimSpace(out)
	}
	if found != "" {
		return []string{found}
	}
	return []string{}
}

// WriteResult writes `result.json`: the run's end, or (`checkpoint`) what a job killed from here on should
// hand on, as a pause of kind `died` (#342).
func (x *Worker) WriteResult(checkpoint bool /* = False */) string {
	mkdirAll(x.OutDir)
	x.keepSession() // the builder's session as it stands, sealed beside the result (#2748)
	x.Result.Set("usage", objOrNone(x.LastUsage))
	x.readingsMu.Lock()
	if len(x.readings) > 0 { // the usage history's (#2749): numbers and times only
		x.Result.Set(usage.ResultKey, pyjson.DeepCopy(x.readings))
	}
	x.readingsMu.Unlock()
	x.memoryMu.Lock()
	if x.Memory.Len() > 0 {
		x.Result.Set("memory", pyjson.DeepCopy(x.Memory))
	}
	x.memoryMu.Unlock()
	x.Result.Set("finished_at", clock.ISO(x.Now()))
	x.Result.Set("model_calls", x.Calls)
	x.Result.Set("minutes", py.RoundN(x.Minutes, 1))
	x.Result.Set("tokens", x.Tokens.Copy())
	x.Result.Set("cost_usd", py.RoundN(x.CostUSD, 4))
	if handoff := x.Handoff(); handoff.Len() > 0 {
		x.Result.Set("handoff", handoff)
	}
	written := x.Result
	if checkpoint {
		written = x.Result.Copy()
		written.Set("status", "interrupted")
		written.Set("interrupt", "died")
		written.Set("reason", pyFormat(DiedReason, map[string]any{"calls": x.Calls}))
		written.Set("checkpoint", true)
	}
	path := filepath.Join(x.OutDir, "result.json")
	temp := filepath.Join(x.OutDir, "result.json.tmp")
	writeText(temp, pyjson.DumpsIndent(redact.RedactJSON(written), 2)+"\n")
	herr.Must(os.Rename(temp, path)) // a kill mid-write leaves the last whole one
	return path
}

// After a builder pass, a check run or a review: leave in `result.json` what this job should hand on if it is
// killed before its end (#342), its commits bundled. The upload step and the deliver job run whatever happens
// to this one (`if: always()`). A build or a revision only.
func (x *Worker) checkpoint() {
	if x.Wt == nil || x.isDying() || !(x.planIn("action", "build", "revise") || x.OwnReviewRun()) {
		return
	}
	err := herr.Try(func() {
		x.recordHead()
		x.WriteResult(true)
	})
	if err == nil {
		return
	}
	if stop, ok := err.(*Interrupt); ok {
		herr.Raise(stop) // a cancel that arrived while it wrote
	}
	x.Result.Set("checkpoint_error", py.SliceTo(redact.Redact(herr.Str(err), nil), 500))
}

func (x *Worker) isDying() bool {
	x.sigMu.Lock()
	defer x.sigMu.Unlock()
	return x.Dying
}

// OnSignal: GitHub cancels a job (a person, or its time limit) with SIGINT, then SIGTERM, then a kill. Stop as
// a pause, so the work is committed, bundled and handed on (`_interrupted`), instead of ending as `failed`
// with nothing kept. A second signal waits for the save.
//
// Python runs it on the main thread, where its Interrupt unwinds the run. A Go signal arrives on its own
// goroutine (`trapSignals`), which cannot unwind the run's: the stop it keeps (`Signalled`) is raised at the
// run's next checkpoint or call (`_signalled`).
func (x *Worker) OnSignal(signum int, frame any) {
	x.sigMu.Lock()
	if x.Dying {
		x.sigMu.Unlock()
		return
	}
	x.Dying = true
	signal.Ignore(syscall.SIGINT, syscall.SIGTERM)
	x.Signalled = fmt.Sprintf("the job was stopped (%s): cancelled, or past its time limit",
		signalName(signum))
	stop := NewInterrupt(x.Signalled, "died", "")
	x.sigMu.Unlock()
	herr.Raise(stop)
}

func signalName(signum int) string {
	switch syscall.Signal(signum) {
	case syscall.SIGHUP:
		return "SIGHUP"
	case syscall.SIGINT:
		return "SIGINT"
	case syscall.SIGQUIT:
		return "SIGQUIT"
	case syscall.SIGKILL:
		return "SIGKILL"
	case syscall.SIGUSR1:
		return "SIGUSR1"
	case syscall.SIGUSR2:
		return "SIGUSR2"
	case syscall.SIGPIPE:
		return "SIGPIPE"
	case syscall.SIGALRM:
		return "SIGALRM"
	case syscall.SIGTERM:
		return "SIGTERM"
	}
	return fmt.Sprintf("SIG%d", signum)
}

func (x *Worker) signalled() {
	x.sigMu.Lock()
	reason := x.Signalled
	x.sigMu.Unlock()
	if reason != "" {
		herr.Raise(NewInterrupt(reason, "died", ""))
	}
}

var (
	// trapMu and trapping stand for Python's "only the main thread may": one run at a time in the process catches
	// the signals.
	trapMu   sync.Mutex
	trapping bool
)

func (x *Worker) trapSignals() map[syscall.Signal]bool {
	trapMu.Lock()
	defer trapMu.Unlock()
	if trapping {
		return map[syscall.Signal]bool{}
	}
	trapping = true
	old := map[syscall.Signal]bool{}
	sigs := []os.Signal{syscall.SIGINT, syscall.SIGTERM}
	for _, sig := range sigs {
		old[sig.(syscall.Signal)] = signal.Ignored(sig)
	}
	ch := make(chan os.Signal, len(sigs))
	signal.Notify(ch, sigs...)
	go func() {
		for sig := range ch {
			func() {
				defer func() { _ = recover() }() // the raise ends here: see OnSignal
				x.OnSignal(int(sig.(syscall.Signal)), nil)
			}()
		}
	}()
	x.sigCh = ch
	x.Trapped = old
	return old
}

func (x *Worker) restoreSignals(trapped map[syscall.Signal]bool) {
	if len(trapped) == 0 {
		return
	}
	var sigs []os.Signal
	for _, sig := range []syscall.Signal{syscall.SIGINT, syscall.SIGTERM} {
		if _, ok := trapped[sig]; ok {
			sigs = append(sigs, sig)
		}
	}
	signal.Notify(x.sigCh, sigs...)
	signal.Stop(x.sigCh)
	close(x.sigCh)
	for _, sig := range sigs {
		if trapped[sig.(syscall.Signal)] {
			signal.Ignore(sig)
		}
	}
	trapMu.Lock()
	trapping = false
	trapMu.Unlock()
}

func (x *Worker) holdSignals() {
	x.sigMu.Lock()
	x.Dying = true
	x.sigMu.Unlock()
	for _, sig := range []syscall.Signal{syscall.SIGINT, syscall.SIGTERM} {
		if _, ok := x.Trapped[sig]; ok {
			signal.Ignore(sig)
		}
	}
}

func (x *Worker) Run() *pyjson.Object {
	mkdirAll(x.OutDir)
	trapped := x.trapSignals()
	func() {
		defer func() {
			x.holdSignals()
			defer x.restoreSignals(trapped)
			if x.OnMachine {
				x.readDisk("end")
			}
			x.readMemory()
			x.WriteResult(false)
		}()
		err := herr.Try(func() {
			x.readMemory()
			if x.OnMachine {
				x.diskCheck()
			}
			x.startCheck()
			if !x.readAlert() {
				return
			}
			switch action := x.Plan.Get("action"); {
			case action == "suggest":
				x.suggest()
			case action == "plan":
				x.planRun()
			case action == "build" || action == "revise":
				x.Item()
			case action == "review" && x.OwnReviewRun():
				x.OwnReview() // a change's own review run (#2748, 2026-11-02)
			case action == "review":
				x.SecondReview()
			default:
				x.Result.Set("status", "nothing")
				x.Result.Set("reason", "the plan had nothing to do")
			}
		})
		if err == nil {
			return
		}
		if stop, ok := err.(*Interrupt); ok {
			x.Interrupted(stop)
			return
		}
		x.holdSignals()
		reason := py.SliceTo(redact.Redact(herr.Name(err)+": "+herr.Str(err), nil), 2000)
		if disk.IsFull(err) {
			x.Interrupted(NewInterrupt("the machine's disk filled up ("+reason+")", "disk", ""))
		} else {
			x.Result.Set("status", "failed")
			x.Result.Set("reason", reason)
			x.saveWip("the harness failed")
		}
	}()
	return x.Result
}

func (x *Worker) readMemory() {
	_ = herr.Try(func() { // a reading never stops the work
		found := x.MemoryReader()
		x.memoryMu.Lock()
		defer x.memoryMu.Unlock()
		memory.Add(x.Memory, found)
	})
}

// WatchMemory reads the memory every `every` until the returned stop, since a reading between two calls misses
// what a build took inside one. It says what it saw each time the least free falls by another whole GB under
// `memory.Low`, or the kernel killed another process: a run whose runner is lost leaves its log at most.
func (x *Worker) WatchMemory(every time.Duration, say func(string)) (stop func()) {
	done, ended := make(chan struct{}), make(chan struct{})
	go func() {
		defer close(ended)
		ticker := time.NewTicker(every)
		defer ticker.Stop()
		low, killed := memory.Low/memory.Gib, 0
		for {
			select {
			case <-done:
				return
			case <-ticker.C:
			}
			x.readMemory()
			x.memoryMu.Lock()
			said, free, dead := "", x.Memory.Int("low_available")/memory.Gib, x.Memory.Int("killed")
			if x.Memory.Len() > 0 && (free < low || dead > killed) {
				said, low, killed = memory.Said(x.Memory), min(low, free), dead
			}
			x.memoryMu.Unlock()
			if said != "" {
				say(said)
			}
		}
	}()
	return func() { close(done); <-ended }
}

func (x *Worker) readDisk(when string) *pyjson.Object {
	record, _ := x.Result.SetDefault("disk", pyjson.New()).(*pyjson.Object)
	var found *pyjson.Object
	if err := herr.Try(func() { found = x.DiskReader() }); err != nil {
		if herr.IsOSError(err) {
			return nil
		}
		herr.Raise(err)
	}
	record.Set(when, objOrNone(found))
	return found
}

func number(v any) float64 {
	f, _ := pyjson.AsFloat(v)
	return f
}

func free(found *pyjson.Object) float64 {
	v, ok := found.Lookup("free")
	if !ok {
		herr.Raise(py.KeyError("free"))
	}
	return number(v)
}

// On the machine, before any work: room for this job (`disk.py`). Short of `CLEAN_BELOW` free, clean what this
// user's jobs can do without first; still short of `FLOOR`, stop on the machine's account, never the item's.
func (x *Worker) diskCheck() {
	found := x.readDisk("start")
	x.Result.Obj("disk").Set("runner", os.Getenv("RUNNER_NAME"))
	if found == nil || free(found) >= number(disk.CleanBelow) {
		return
	}
	x.Result.Obj("disk").Set("cleaned", disk.Clean(x.Cfg.Root, x.Env))
	if again := x.readDisk("after_clean"); again.Len() > 0 {
		found = again
	}
	if free(found) < number(disk.Floor) {
		x.Result.Set("infra_scope", "machine")
		herr.Raise(NewInterrupt(fmt.Sprintf("the machine's disk is %s, under the %s a job needs, "+
			"even after cleaning", disk.Describe(found), disk.Size(disk.Floor)), "infra", ""))
	}
}
