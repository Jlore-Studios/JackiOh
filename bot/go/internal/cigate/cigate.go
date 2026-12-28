// Package cigate is the runner gate (bot/README.md "The runner gate"): GitHub runs a fixed number of
// hosted jobs at once for the whole organization (the Team plan's 60, #3740) and takes queued jobs
// first come first served, and every CI run asks for all of its jobs as soon as it can, so when
// many runs go at once none finishes soon. So the gate fills the hosted runners to `Target` (95% of
// `Runners`), starting a run while half of what it asks for at first still fits, counting what is
// on them now: every workflow's jobs on a hosted runner
// or queued for one (`Others` for the workflows that never wait), and for CI and CD, what each run
// going holds now plus a share of the jobs it has yet to ask for (`Holds`). A run waits for its
// turn in the `ci-runners` environment, whose one required reviewer is the night bot's account; a
// job waiting for a reviewer holds no runner. This package is that reviewer.
//
// The order (the owner's of 2026-11-13): the merge queue's builds never wait and take their runners
// first (the queue builds `max_entries_to_build`, 3, at once, infra/github.json); staging's and
// production's deploys and promotions (`Deploys`) never wait either; then their checks (super.yml,
// and CI on a promotion's pull request into `_production`), at most `ReleaseJobs` at once; then
// `main`'s CI; then pull requests': a ready one's, then a draft's, each the oldest first. Past the
// target, each rung may always start one run of more than `SmallJobs` when none of its own goes, so
// the pull requests that feed the merge queue never stop. A run of `SmallJobs` or fewer never waits,
// and a small run goes past a large one that does not fit. Last of all come the scans (`Scans`, #9282:
// CodeQL, the mutants, the dependency audit, the shadow-ban sweep, Battlegrounds' daily games), which no
// pull request needs: one starts, whatever its size, only when no run above it is left waiting and all of
// it fits, or once it has waited `MaxWaitScan`.
//
// A run that has waited `MaxWaitRelease` or `MaxWaitPull` goes first of its rung, and one that does
// not fit then holds its rung's later runs back until it does, so a large run never starves behind
// a stream of small ones; the gate orders and delays CI and never stops it of its own accord.
//
// It counts what it can see (#6037): the runs going are listed workflow by workflow (`Counted`), each
// list read to its end, so no burst of other workflows' runs hides one. When a list cannot be read,
// or not to its end, the gate cannot see what the runners hold and starts nothing that tick, saying
// so; the tick after reads again.
//
// ci.yml's `gate` job, after `changes`, names the environment (through the repository variable
// CI_GATE_ENVIRONMENT, set in infra/github.json) for a pull request's run and a push to `main` (but a
// push whose commit a merge-queue build already passed, which does not wait, #6039), and its
// name carries the run's size in jobs (`GateJob`); super.yml's first jobs name it for every run but
// its schedule's, and each scan's `gate` job names it for the events in `Gated`. A person's dispatch of
// ci.yml or a scan never waits. The status loop runs a tick every
// `--gate-every` seconds, and every sweep runs one too, so a stopped loop slows the gate to the
// sweep's pace rather than stopping CI.
package cigate

import (
	"fmt"
	"regexp"
	"sort"
	"strconv"
	"strings"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/providers"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

// Environment is the environment the runs wait in (infra/github.json `ci-runners`).
var Environment = "ci-runners"

// Reviewer is the environment's one required reviewer: only a process with its token approves.
var Reviewer = "jgoetzmann-bot"

var Workflow = "ci.yml"

var Super = "super.yml"

// Deploys is staging's and production's deploys and promotions: they never wait. A promotion a
// comment asks for (`/promote`) is a run of comments.yml, which calls promote-production.yml
// (#6031), so comments.yml counts too; its other runs that go are the bots' brief handlers of a
// person's command, and a comment that is no command finishes skipped at once.
var Deploys = []string{"promote-staging.yml", "deploy-staging.yml", "promote-production.yml", "comments.yml"}

var Production = "_production"

// Gated is the events whose runs wait, by workflow.
var Gated = map[string][]string{
	Workflow: {"pull_request", "push"},
	Super:    {"pull_request", "workflow_dispatch"},

	"battlegrounds.yml":    {"schedule"},
	"codeql.yml":           {"schedule"},
	"dependency-audit.yml": {"schedule"},
	"mutants.yml":          {"schedule", "pull_request"},
	"sweep.yml":            {"push"},
}

// Scans is the gated workflows whose runs go last (#9282): tests of `main` no pull request waits for.
// Each has a `gate` job whose name carries how many runners the run takes at once. Once going they
// are counted with the other workflows' (`Others`), by the jobs they hold.
var Scans = []string{"battlegrounds.yml", "codeql.yml", "dependency-audit.yml", "mutants.yml", "sweep.yml"}

// Runners is GitHub's hosted runners the organization may hold at once, every repository's jobs
// together (the Team plan's 60 since 2026-11-11, #3740; `dashboard.HostedRunners` reads it).
var Runners = 60

// Target is how many of them the gate fills, counting every workflow's jobs on them, not CI's alone:
// 95% (the owner's call of 2026-12-11). The budget it replaced, 45 jobs of CI and CD by each run's
// whole size, held pull requests back with 21 of the 60 runners busy and 39 idle: the merge queue's
// three builds alone counted 51, and a run counted every job it had not finished, those its later
// stages had not asked for yet among them. The few runners left over take the bots' short jobs as
// they come; a merge-queue build that comes while the pool is full queues for minutes, not hours,
// since every CI job aims to end within eight.
var Target = 57

// AheadPercent is the share of the jobs a run going has yet to ask for (GitHub has made no job for
// them) that the gate keeps room for (`Holds`): a run's jobs go in stages, so they never all hold a
// runner at once, and what it holds now is read, not guessed. On 2026-12-11 a green pull request's
// run held at most 52% to 57% of its jobs at once, those its first stage already held among them,
// and at 50% here the gate counted 45 runners with 34 busy and started one pull request's run at a
// time. Every runner kept for a job not made yet is one GitHub leaves idle, so this stays small: a
// run that fans out past it shows a tick later, in what it holds, and its queued jobs hold the gate
// back until they have runners.
var AheadPercent = 10

// QueuePercent is that share for a merge-queue build's and a deploy's: they never wait, and the merge
// queue comes first, so the gate keeps them more room than a pull request's run: a quarter of what
// they have yet to ask for. At 100% the queue's builds held room for jobs that never ran at once (the
// gate read 70 runners with 36 busy, a build just started counted 20 for its 3 jobs going).
var QueuePercent = 25

// StartPercent is what a run the gate starts is counted to ask for at first (`Ask`), until the tick
// after reads what it holds: a green pull request's run started 25% to 30% of its jobs in its first
// 90 seconds past the gate on 2026-12-11 (9 of 20, 11 of 37, 5 of 19, 11 of 35); the gate takes the
// low end and lets the next tick read the rest.
var StartPercent = 25

// OtherRuns is how many runs of other workflows the gate reads, of each status, for the hosted
// runners they hold (`Others`): GitHub lists the repository's runs newest first, a page of 100 a
// call. A run of theirs going is read for its jobs on hosted runners; a queued one asks for one.
var OtherRuns = 100

// ReleaseJobs is how many runners staging's and production's checks hold at once at most: two super
// runs'.
var ReleaseJobs = 2 * SuperJobs

// SmallJobs: a run of this many jobs or fewer never waits (a pull request that changes only the
// docs or the bot's files holds two to six, #6038).
var SmallJobs = 6

// A run's size in jobs: from its `gate` job's name, `GateJob` (ci.yml writes the count of
// .github/ci/matrix.py's `jobs`); `SelftestJobs` when that job was skipped with no count in its
// name, which ci.yml does for a run with only bot selftest to do; else by its kind: `FullJobs` for
// CI's (a pull request's full run, matrix.py's count, which bot/tests/test_ci_matrix.py holds this
// to), `QueueJobs` for a merge-queue build's, `SuperJobs` for a super run's and `DeployJobs` for a
// deploy's.
var (
	GateJob      = regexp.MustCompile(`^runner gate \((\d+) jobs?\)$`)
	GatePrefix   = "runner gate ("
	SelftestJobs = 1
	FullJobs     = 43
	QueueJobs    = 17
	SuperJobs    = 20
	DeployJobs   = 2
)

// Listed is how many runs of one workflow and one status the gate reads at most: GitHub lists no
// more of a status. A list that holds more was not read to its end, and the gate starts nothing on
// it (`Read`).
var Listed = 1000

// Sizes is the sizes read from runs' `gate` jobs, by run id, so a run's jobs are read once in a
// process (the status loop's lasts five and a half hours).
var Sizes = map[string]int{}

// DeadAfter: a run GitHub lists as `queued` with no job that has not changed for this long is dead
// and holds no slot (#6037). On 2026-12-07 GitHub left about 18 runs so for good, a pull request's
// CI among them, which held one of the six slots the gate then had and, being a pull request's,
// the pull requests' own one too. A run waiting in `Environment` has its job (`gate`, waiting) and
// still counts. The gate cancels
// a dead run when it reads the runs going, and says so.
var DeadAfter = 30 * time.Minute

// MaxWaitRelease and MaxWaitPull: a run of staging's or production's, or of `main`'s or a pull
// request's, that has waited this long goes first of its rung. MaxWaitScan: a scan that has waited this
// long starts whatever the runners hold, so a day whose pull requests never stop still scans `main`.
var (
	MaxWaitRelease = 15 * time.Minute
	MaxWaitPull    = 30 * time.Minute
	MaxWaitScan    = 2 * time.Hour
)

const (
	rungRelease = iota // staging's and production's checks
	rungMain           // `main`'s CI
	rungPulls          // pull requests'
	rungScans          // the scans
	rungs
)

type Going struct {
	Jobs    int              // held or soon asked for by CI and CD (`Holds`): ci.yml's, super.yml's and the `Deploys`, whatever their event
	Others  int              // hosted runners other workflows' runs hold or are queued for (`Others`)
	Rung    [rungs]int       // of `Jobs`, held by runs that waited here, by rung
	Big     [rungs]int       // of those, the runs holding more than `SmallJobs`, by rung
	Holding []Held           // the runs `Jobs` counts
	Dead    []*pyjson.Object // CI and CD runs `queued` with no job, unchanged for `DeadAfter`: not counted
}

// Held is the hosted runners every run going holds or will soon ask for, CI's and the others'.
func (g Going) Held() int { return g.Jobs + g.Others }

// Held is a run going and the runners it holds or will soon ask for (`Holds`).
type Held struct {
	Run  *pyjson.Object
	Jobs int
}

func (g *Going) add(run *pyjson.Object, jobs int) {
	g.Jobs += jobs
	g.Holding = append(g.Holding, Held{run, jobs})
	if gated(run) {
		g.Rung[rung(run)] += jobs
		if jobs > SmallJobs {
			g.Big[rung(run)]++
		}
	}
}

// Tick approves the waiting runs that may start now, and notes what it did, or "" when nothing
// waits. A variable so the tests can replace it.
var Tick = tick

func tick(ctx *hctx.Context) string {
	if !strings.EqualFold(ctx.Cfg.BotLogin, Reviewer) {
		return "" // another bot's process (Squishy's): not the environment's reviewer
	}
	var waiting []*pyjson.Object
	if exc, failed := herr.Catch[*herr.GitHubError](func() { waiting = listGated(ctx, "waiting") }); failed {
		return "could not read the runs waiting (" + py.SliceTo(exc.Error(), 200) + ")"
	}
	waiting = append(waiting, Stalled(ctx)...)
	if len(waiting) == 0 {
		return ""
	}
	now := ctx.Now()
	waited := func(run *pyjson.Object) time.Duration {
		return now.Sub(clock.ParseISOValue(run.Get("created_at")))
	}
	overdue := func(run *pyjson.Object) bool {
		return waited(run) >= [rungs]time.Duration{MaxWaitRelease, MaxWaitPull, MaxWaitPull, MaxWaitScan}[rung(run)]
	}
	drafts := Drafts(ctx, waiting)
	// Each rung in turn; in it, a run that waited too long first, then a ready pull request's, each
	// the oldest first.
	sort.SliceStable(waiting, func(i, j int) bool {
		x, y := waiting[i], waiting[j]
		if rx, ry := rung(x), rung(y); rx != ry {
			return rx < ry
		}
		if ox, oy := overdue(x), overdue(y); ox != oy {
			return ox
		}
		dx, dy := drafts[py.OrStr(x.Get("head_branch"), "")], drafts[py.OrStr(y.Get("head_branch"), "")]
		if dx != dy {
			return dy
		}
		return waited(x) > waited(y)
	})
	going, read := Read(ctx)
	if !read {
		return fmt.Sprintf("started 0 of %d waiting run(s): %s", len(waiting), Blind)
	}
	buried := bury(ctx, going.Dead)
	var started, why []string
	var holding [rungs]bool // an overdue run of the rung did not fit
	left := 0               // the runs passed over so far
	for _, run := range waiting {
		g, size := rung(run), Size(ctx, run)
		ask := Ask(size)
		// Within the target, half of what it asks for at least (a run starts whole, so the target fills
		// to within half a run, not a whole one, #6502), and staging's and production's checks within
		// theirs; or the rung's one large run; or small.
		fits := going.Held()+(ask+1)/2 <= Target && (g != rungRelease || going.Rung[g]+ask <= ReleaseJobs) ||
			going.Big[g] == 0 || size <= SmallJobs
		if g == rungScans {
			// A scan asks for all of its jobs at once, and goes behind every other run.
			ask = size
			fits = left == 0 && going.Held()+ask <= Target || overdue(run)
		}
		if !fits || holding[g] && size > SmallJobs {
			holding[g] = holding[g] || overdue(run)
			left++
			continue
		}
		reason := fmt.Sprintf("%d of the %d hosted runners it fills held or promised (%d by CI and CD, %d by "+
			"other workflows), and it asks for about %d of its %d job(s) at first", going.Held(), Target,
			going.Jobs, going.Others, ask, size)
		if note := approve(ctx, run, reason); note != "" {
			why = append(why, note)
			continue
		}
		started = append(started, fmt.Sprintf("%s, %d job(s)", describe(run), size))
		going.add(run, ask)
	}
	held := len(waiting) - len(started) - len(why)
	note := fmt.Sprintf("started %d of %d waiting run(s)", len(started), len(waiting))
	if len(started) > 0 {
		note += " (" + strings.Join(started, ", ") + ")"
	}
	if held > 0 {
		note += fmt.Sprintf("; %d wait for room (%d of %d runner(s) held or promised)", held, going.Held(), Target)
	}
	if len(why) > 0 {
		note += "; " + strings.Join(why, "; ")
	}
	if len(buried) > 0 {
		note += "; " + strings.Join(buried, "; ")
	}
	return note
}

// Blind is what a tick and the dashboard say when `Read` could not see the runs going.
var Blind = "the gate cannot see the runs going (a list of them could not be read to its end), so it starts none"

// Counted is the workflows whose runs hold jobs of the budget, whatever their event: CI's, the super
// run's and the deploys'.
func Counted() []string { return append([]string{Workflow, Super}, Deploys...) }

// Read is what the runs going and queued hold of the hosted runners, or will soon ask for; false when
// it could not see them all (#6037). It lists each of `Counted`'s runs by workflow, `queued` and
// `in_progress`, each list to its end: the repository's one list holds every workflow's runs, newest
// first, so on 2026-12-08 its first 100 queued runs were 97 of triage and lock conversations and no
// CI run, the gate counted an empty pool with 29 CI runs live, and it started 22 more in 102
// seconds. A list that fails, or that GitHub holds more of than was read (`Listed`), is not seen
// whole: false, and a tick starts nothing. The queued lists are read first, so a run that starts
// between the two reads is in both (counted once) and never in neither. Each run's jobs are read, a
// conditional read that costs no rate limit while they are as they were. Then the other workflows'
// runs (`Others`), from the repository's list.
func Read(ctx *hctx.Context) (Going, bool) {
	var queued, runs []*pyjson.Object
	whole := true
	list := func(status string) []*pyjson.Object {
		var found []*pyjson.Object
		for _, workflow := range Counted() {
			listed, all := ctx.GH.ListRunsWhole(workflow, status, Listed)
			whole = whole && all
			found = append(found, listed...)
		}
		return found
	}
	if _, failed := herr.Catch[*herr.GitHubError](func() {
		queued, runs = list("queued"), list("in_progress")
	}); failed || !whole {
		return Going{}, false
	}
	going := map[string]bool{}
	for _, run := range runs {
		going[py.Str(run.Get("id"))] = true
	}
	for _, run := range queued {
		if !going[py.Str(run.Get("id"))] {
			runs = append(runs, run)
		}
	}
	held := Count(runs, func(run *pyjson.Object) ([]*pyjson.Object, bool) {
		return jobsOf(ctx, run)
	}, func(run *pyjson.Object) int { return Size(ctx, run) }, ctx.Now())
	others, seen := Others(ctx)
	if !seen {
		return Going{}, false
	}
	held.Others = others
	return held, true
}

// Count is what `runs` (CI's and CD's, going and queued) hold at `now`, or will soon ask for
// (`Holds`); `jobs` reads a run's jobs, false when they could not be read, and such a run holds its
// whole size; `size` is a run's size in jobs.
func Count(runs []*pyjson.Object, jobs func(*pyjson.Object) ([]*pyjson.Object, bool),
	size func(*pyjson.Object) int, now time.Time) Going {
	var going Going
	for _, run := range runs {
		if !counted(run) {
			continue
		}
		if Dead(run, jobs, now) {
			going.Dead = append(going.Dead, run)
			continue
		}
		held := size(run)
		if found, read := jobs(run); read {
			held = Holds(run, held, found)
		}
		going.add(run, held)
	}
	return going
}

// Ask is what a run of `size` jobs that starts now is counted to ask for at first: `StartPercent` of
// it, one at least. The tick after reads what it really holds (`Holds`).
func Ask(size int) int { return max(ahead(size, StartPercent), 1) }

// Holds is what a run going of `size` jobs holds of the hosted runners now, or will soon ask for: its
// jobs on a runner or queued for one (`OnRunner`), and `AheadPercent` of those past its `gate` job
// GitHub has not made yet (`QueuePercent` for a merge-queue build's and a deploy's, which never wait);
// one at least. A run's jobs go in stages, and each frees its runner when it ends: on 2026-12-10 the
// gate counted 70 jobs with 19 of CI's running, and on 2026-12-11 pull requests waited with 21 of the
// 60 runners busy. A run of an event that waits here whose `gate` job GitHub has not made yet
// (`changes` still runs) holds only what is on a runner: it waits for the gate's word before the
// rest. A job made before the gate opened (`changes`) and a skipped one are not of the `size` it
// has yet to ask for.
func Holds(run *pyjson.Object, size int, jobs []*pyjson.Object) int {
	var gate *pyjson.Object
	busy := 0
	for _, job := range jobs {
		if gate == nil && strings.HasPrefix(py.OrStr(job.Get("name"), ""), GatePrefix) {
			gate = job
		}
		if OnRunner(job) {
			busy++
		}
	}
	if gate == nil && gated(run) && isWorkflow(run, Workflow) {
		return max(busy, 1)
	}
	var opened time.Time
	if gate != nil {
		opened = clock.ParseISOValue(gate.Get("started_at"))
	}
	made := 0
	for _, job := range jobs {
		if job == gate || pyjson.Equal(job.Get("conclusion"), "skipped") {
			continue
		}
		started := clock.ParseISOValue(job.Get("started_at"))
		if gate == nil || started.IsZero() || !opened.IsZero() && !started.Before(opened) {
			made++
		}
	}
	share := AheadPercent
	if pyjson.Equal(run.Get("event"), "merge_group") || !isWorkflow(run, Workflow) && !isWorkflow(run, Super) {
		share = QueuePercent
	}
	return max(busy+ahead(max(size-made, 0), share), 1)
}

// ahead is `percent` of `jobs`, rounded up.
func ahead(jobs, percent int) int { return (jobs*percent + 99) / 100 }

// OnRunner is whether a job holds a hosted runner or is queued for one: `in_progress` or `queued`, on
// a GitHub-hosted label (or none read yet). A job waiting in an environment holds none, nor one on
// the bot's own machines.
func OnRunner(job *pyjson.Object) bool {
	if !py.In(job.Get("status"), "in_progress", "queued") {
		return false
	}
	labels := pyjson.List(job.Get("labels"))
	for _, label := range labels {
		if providers.Hosted(py.Str(label)) {
			return true
		}
	}
	return len(labels) == 0
}

// Others is the hosted runners the other workflows' runs hold or are queued for (those not of
// `Counted`: the bots' runs, the status loop, gather, triage …, which never wait, and the `Scans`), from the
// repository's list, at most `OtherRuns` of each status: a run going holds its jobs `OnRunner`; a
// queued one asks for one, but one unchanged for `DeadAfter` holds its jobs `OnRunner` (GitHub
// leaves some queued with no job for good, #6037), so only those are read. False when a list cannot
// be read: the gate cannot see the pool then. A run whose jobs cannot be read holds one.
func Others(ctx *hctx.Context) (int, bool) {
	var going, queued []*pyjson.Object
	if _, failed := herr.Catch[*herr.GitHubError](func() {
		going = ctx.GH.ListRepoRuns("in_progress", OtherRuns, true)
		queued = ctx.GH.ListRepoRuns("queued", OtherRuns, true)
	}); failed {
		return 0, false
	}
	now, held, seen := ctx.Now(), 0, map[string]bool{}
	onRunners := func(run *pyjson.Object) int {
		jobs, read := jobsOf(ctx, run)
		if !read {
			return 1
		}
		n := 0
		for _, job := range jobs {
			if OnRunner(job) {
				n++
			}
		}
		return n
	}
	for _, run := range going {
		seen[py.Str(run.Get("id"))] = true
		if !counted(run) {
			held += onRunners(run)
		}
	}
	for _, run := range queued {
		if seen[py.Str(run.Get("id"))] || counted(run) {
			continue
		}
		changed := clock.ParseISOValue(run.Get("updated_at"))
		if changed.IsZero() {
			changed = clock.ParseISOValue(run.Get("created_at"))
		}
		if changed.IsZero() || now.Sub(changed) < DeadAfter {
			held++
		} else {
			held += onRunners(run)
		}
	}
	return held, true
}

func jobsOf(ctx *hctx.Context, run *pyjson.Object) ([]*pyjson.Object, bool) {
	var jobs []*pyjson.Object
	_, failed := herr.Catch[*herr.GitHubError](func() { jobs = ctx.GH.ListJobs(run.Get("id"), true) })
	return jobs, !failed
}

// Size is a run's size in jobs: read once from its `gate` job (`Sizes`), else by its kind.
func Size(ctx *hctx.Context, run *pyjson.Object) int {
	key := py.Str(run.Get("id"))
	if size, ok := Sizes[key]; ok {
		return size
	}
	if !isWorkflow(run, Workflow) && !scan(run) {
		return SizeOf(run, nil)
	}
	jobs, _ := jobsOf(ctx, run)
	size := SizeOf(run, jobs)
	if gateSize(jobs) >= 0 {
		Sizes[key] = size
	}
	return size
}

// SizeOf is a run's size in jobs from its jobs (nil when unread): its `gate` job's count, else by
// its kind.
func SizeOf(run *pyjson.Object, jobs []*pyjson.Object) int {
	if size := gateSize(jobs); size >= 0 {
		return size
	}
	switch {
	case isWorkflow(run, Super):
		return SuperJobs
	case !isWorkflow(run, Workflow):
		return DeployJobs
	case pyjson.Equal(run.Get("event"), "merge_group"):
		return QueueJobs
	}
	return FullJobs
}

// gateSize is the count a `gate` job's name carries, `SelftestJobs` for one skipped with no count,
// or -1.
func gateSize(jobs []*pyjson.Object) int {
	for _, job := range jobs {
		name := py.OrStr(job.Get("name"), "")
		if m := GateJob.FindStringSubmatch(name); m != nil {
			if n, err := strconv.Atoi(m[1]); err == nil {
				return n
			}
		}
		if strings.HasPrefix(name, GatePrefix) && pyjson.Equal(job.Get("conclusion"), "skipped") {
			return SelftestJobs
		}
	}
	return -1
}

// Dead is whether a run is `queued` with no job and unchanged for `DeadAfter` (#6037).
func Dead(run *pyjson.Object, jobs func(*pyjson.Object) ([]*pyjson.Object, bool), now time.Time) bool {
	if !pyjson.Equal(run.Get("status"), "queued") {
		return false
	}
	changed := clock.ParseISOValue(run.Get("updated_at"))
	if changed.IsZero() {
		changed = clock.ParseISOValue(run.Get("created_at"))
	}
	if changed.IsZero() || now.Sub(changed) < DeadAfter {
		return false
	}
	found, read := jobs(run)
	return read && len(found) == 0
}

// counted is whether a run holds jobs of the budget: one of `Counted`'s, whatever its event.
func counted(run *pyjson.Object) bool {
	for _, workflow := range Counted() {
		if isWorkflow(run, workflow) {
			return true
		}
	}
	return false
}

// bury cancels the dead runs, and notes each. GitHub refuses to cancel such a run (409, "Cannot
// cancel a workflow run that has not been queued yet": the gate said so on every tick for a week of
// a pull request's run left so on 2026-12-07), so a refused cancel is forced (`ForceCancelRun`).
func bury(ctx *hctx.Context, dead []*pyjson.Object) []string {
	var notes []string
	for _, run := range dead {
		since := py.OrStr(run.Get("updated_at"), py.OrStr(run.Get("created_at"), "?"))
		exc, failed := herr.Catch[*herr.GitHubError](func() { ctx.GH.CancelRun(run.Get("id")) })
		if !failed {
			notes = append(notes, fmt.Sprintf("cancelled %s, dead (queued with no job since %s)", describe(run), since))
			continue
		}
		forced, refused := herr.Catch[*herr.GitHubError](func() { ctx.GH.ForceCancelRun(run.Get("id")) })
		if !refused {
			notes = append(notes, fmt.Sprintf("cancelled %s by force, dead (queued with no job since %s; a cancel "+
				"was refused: %s)", describe(run), since, py.SliceTo(exc.Error(), 200)))
			continue
		}
		notes = append(notes, fmt.Sprintf("%s is dead (queued with no job since %s), not counted, and could "+
			"not be cancelled (%s), nor by force (%s)", describe(run), since, py.SliceTo(exc.Error(), 200),
			py.SliceTo(forced.Error(), 200)))
	}
	return notes
}

// Drafts is the head branches of the open pull requests that are drafts, read only when two or more
// `waiting` runs are pull requests'; empty when unread, so every pull request counts as ready.
func Drafts(ctx *hctx.Context, waiting []*pyjson.Object) map[string]bool {
	found := map[string]bool{}
	pulls := 0
	for _, run := range waiting {
		if pyjson.Equal(run.Get("event"), "pull_request") {
			pulls++
		}
	}
	if pulls < 2 {
		return found
	}
	var open []*pyjson.Object
	if _, failed := herr.Catch[*herr.GitHubError](func() { open = ctx.GH.ListPulls("open", "", 100) }); failed {
		return found
	}
	for _, pull := range open {
		if pull.Truthy("draft") {
			if ref := py.OrStr(pull.Obj("head").Get("ref"), ""); ref != "" {
				found[ref] = true
			}
		}
	}
	return found
}

// listGated is the gated runs with `status`, listed workflow by workflow (`Gated`'s, in name order)
// as `Read` lists them, so other workflows' runs push none off the list (#6037). Past `Listed` of
// one workflow the newest are read, which only orders them: what may start is `Read`'s to say.
func listGated(ctx *hctx.Context, status string) []*pyjson.Object {
	workflows := make([]string, 0, len(Gated))
	for workflow := range Gated {
		workflows = append(workflows, workflow)
	}
	sort.Strings(workflows)
	var found []*pyjson.Object
	for _, workflow := range workflows {
		listed, _ := ctx.GH.ListRunsWhole(workflow, status, Listed)
		for _, run := range listed {
			if pyjson.Equal(run.Get("status"), status) && gated(run) {
				found = append(found, run)
			}
		}
	}
	return found
}

// Stalled is the gated runs GitHub lists as `pending` whose job waits in `Environment` all the same.
// `pending` is a run held behind another of its concurrency group, which waits on nothing, but
// GitHub leaves some runs so whose `changes` job waits here: on 2026-12-08 `main`'s CI waited so for
// eight hours, holding its group, so no later push to `main` ran its CI and staging could not be
// promoted, and five pull requests' runs for up to ten. Each is read for what it waits on, a
// conditional read that costs no rate limit while it is unchanged; one that cannot be read, or a
// list that cannot be, is left for the next tick.
func Stalled(ctx *hctx.Context) []*pyjson.Object {
	var pending, stalled []*pyjson.Object
	if _, failed := herr.Catch[*herr.GitHubError](func() { pending = listGated(ctx, "pending") }); failed {
		return nil
	}
	for _, run := range pending {
		var ids []any
		if _, failed := herr.Catch[*herr.GitHubError](func() { ids = approvable(ctx, run) }); !failed && len(ids) > 0 {
			stalled = append(stalled, run)
		}
	}
	return stalled
}

// approvable is the ids of the environments named `Environment` a run waits in that this account
// may approve.
func approvable(ctx *hctx.Context, run *pyjson.Object) []any {
	var ids []any
	for _, pending := range ctx.GH.PendingDeployments(run.Get("id")) {
		env := pending.Obj("environment")
		if pyjson.Equal(env.Get("name"), Environment) && pending.Truthy("current_user_can_approve") {
			ids = append(ids, env.Get("id"))
		}
	}
	return ids
}

// approve approves a run's wait in `Environment`, saying why; "" when it did, else why not.
func approve(ctx *hctx.Context, run *pyjson.Object, reason string) string {
	id := run.Get("id")
	var ids []any
	if exc, failed := herr.Catch[*herr.GitHubError](func() {
		ids = approvable(ctx, run)
	}); failed {
		return fmt.Sprintf("%s: could not read what it waits on (%s)", describe(run), py.SliceTo(exc.Error(), 200))
	}
	if len(ids) == 0 {
		return describe(run) + ": it waits on nothing this account may approve"
	}
	if exc, failed := herr.Catch[*herr.GitHubError](func() {
		ctx.GH.ApproveDeployments(id, ids, "The runner gate (cigate): "+reason+".")
	}); failed {
		return fmt.Sprintf("%s: could not approve it (%s)", describe(run), py.SliceTo(exc.Error(), 200))
	}
	return ""
}

func rung(run *pyjson.Object) int {
	switch {
	case scan(run):
		return rungScans
	case release(run):
		return rungRelease
	case pyjson.Equal(run.Get("event"), "push"):
		return rungMain
	}
	return rungPulls
}

func isWorkflow(run *pyjson.Object, workflow string) bool {
	return strings.HasSuffix(py.OrStr(run.Get("path"), ""), "/"+workflow) ||
		pyjson.Equal(run.Get("workflow"), workflow)
}

func gated(run *pyjson.Object) bool {
	for workflow, events := range Gated {
		if isWorkflow(run, workflow) && py.In(run.Get("event"), events...) {
			return true
		}
	}
	return false
}

// scan is whether a run is one of `Scans`'.
func scan(run *pyjson.Object) bool {
	for _, workflow := range Scans {
		if isWorkflow(run, workflow) {
			return true
		}
	}
	return false
}

func release(run *pyjson.Object) bool {
	if isWorkflow(run, Super) || strings.HasPrefix(py.OrStr(run.Get("head_branch"), ""), "promote/") {
		return true
	}
	for _, pull := range pyjson.Objs(run.Get("pull_requests")) {
		if pyjson.Equal(pull.Obj("base").Get("ref"), Production) {
			return true
		}
	}
	return false
}

func describe(run *pyjson.Object) string {
	what := "run"
	if isWorkflow(run, Super) {
		what = "super run"
	}
	for _, workflow := range Scans {
		if isWorkflow(run, workflow) {
			what = strings.TrimSuffix(workflow, ".yml") + " run"
		}
	}
	return fmt.Sprintf("%s %s on %s", what, py.Str(run.Get("id")), py.OrStr(run.Get("head_branch"), ""))
}
