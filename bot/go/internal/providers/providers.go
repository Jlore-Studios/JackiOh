// Package providers is bot/harness/providers.py: the subscriptions the bot can spend
// (`.harness/providers.json`), and whether each is usable now.
//
// A *provider* is one subscription behind one CLI: a Claude account (`claude`), ChatGPT through the
// Codex CLI (`codex`), Google through the Antigravity CLI (`agy`), or Meta through Muse Code
// (`muse`). Each has its own hours (`schedule`), limits (`limits`), the runner its model job runs
// on (`runs_on`: GitHub's `ubuntu-latest`, or its own runner on the bot's machine,
// `night-vm-<id>`, a Linux user of its own; `bot/archive/aws-machine/README.md`), and its login (`login`): a
// `secret` the workflows hand to that model job and nothing else, or a login made once on the
// machine (`machine`), which never leaves it. A run uses exactly one provider from start to
// finish; `plan` chooses it and records it on the item it claims, so a provider works on one item
// at a time and at most `max_parallel` items run at once.
//
// Every model a provider can run is a *seat* with a *tier* (`medium` or `strong`): its main
// `model` with its `tier`, and any `extra_models` (every Claude account runs Sonnet, medium, as
// well as Opus, strong, and a run switches between them: `work.Worker._switch`). The top-level
// `tiers` map lists each tier's models in the order the router tries them, after the
// subscriptions' own order (`priority`).
//
// Whether a provider may start a run now is `availability()`; its reading of the state file is
// `state["providers"][<id>]` (usage readings, a refusal's reset time, minutes spent), which
// `deliver` keeps up to date after every run.
//
// In Go, Python's None is the zero value where a type has no nil: "" for a reason or a zone name,
// the zero time.Time for a datetime or a date.
package providers

import (
	"fmt"
	"regexp"
	"slices"
	"strings"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/identity"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

var ProvidersPath = py.PurePath(identity.Home_, "providers.json")

// DefaultPark is runner.DEFAULT_PARK, here to avoid an import cycle: a refusal that names no reset
// parks its provider this long.
var DefaultPark = "+PT60M"

var Clis = []string{"claude", "codex", "agy", "muse"}

var Logins = []string{"secret", "machine"}

// SecretClis are the CLIs that can be logged in from a secret on a fresh runner (`logins.py`); agy
// keeps its login only on the machine.
var SecretClis = []string{"claude", "codex", "muse"}

// label is `^[A-Za-z0-9._-]+$`. Python's `$` also matches before a trailing newline, so the Go
// pattern allows one.
var label = regexp.MustCompile(`\A[A-Za-z0-9._-]+\n?\z`)

var HostedPrefixes = []string{"ubuntu-", "windows-", "macos-"}

func Hosted(label string) bool {
	for _, prefix := range HostedPrefixes {
		if strings.HasPrefix(label, prefix) {
			return true
		}
	}
	return false
}

var Roles = []string{"plan", "build", "fix", "revise", "review", "suggest"}

var Tiers = []string{"medium", "strong"}

var TierRank = map[string]int{"medium": 0, "strong": 1}

// Retired is what providers.json may no longer say, with why: a stale config fails loudly instead of
// carrying it (#5783). The keys are a provider's; the tiers anywhere a tier is named.
var (
	RetiredKeys  = map[string]string{"self_check": "the self-check loop was removed; every change gets its run's own adversarial review"}
	RetiredTiers = map[string]string{"weak": "no model builds or reviews at it; use medium or strong"}
)

// SecretNames are the secrets a provider may name. The workflows can only hand a run a secret they
// list, so this is `bot-night.yml`'s list (a test checks), never the bot's GitHub token.
var SecretNames = []string{
	"CLAUDE_CODE_OAUTH_TOKEN",
	"CLAUDE_CODE_OAUTH_TOKEN_2",
	"CLAUDE_CODE_OAUTH_TOKEN_3",
	"CLAUDE_CODE_OAUTH_TOKEN_4",
	"CLAUDE_CODE_OAUTH_TOKEN_5",
	"CLAUDE_CODE_OAUTH_TOKEN_6",
	"CLAUDE_CODE_OAUTH_TOKEN_7",
	"CLAUDE_CODE_OAUTH_TOKEN_8",
	"CODEX_AUTH_JSON",
	"MUSE_AUTH",
	"MUSE_1", // muse-1: one login each, so two runs never share one (#5779)
	"MUSE_2",
	"MUSE_3",
	"MUSE_4",
	// Squishy's own Claude account (#60), in `.squishy/providers.json`.
	"CLAUDE_CODE_OAUTH_TOKEN_SQUISHY",
}

// InfraBackoffs: after a run on a provider could not work (its login refused, its CLI would not
// install or start), unforced runs leave that provider alone this long. Each failure in a row
// waits longer (the last wait repeats); the streak ends when a run gets a model call through
// (`clear_infra`).
var InfraBackoffs = []time.Duration{50 * time.Minute, 2 * time.Hour, 8 * time.Hour}

// InfraAskAfter: after this many failures in a row, `deliver` opens an issue asking a person. One
// since #5779: a refused login or a CLI that will not start is broken until a person acts, and the
// third failure came 11 hours after the first (InfraBackoffs); the issue closes itself once a run
// there gets a model call through. A usage refusal or a cap is not such a failure.
var InfraAskAfter int = 1

// Windows are usage windows, and how long each lasts when a reading carries no reset time.
var Windows = map[string]time.Duration{"five_hour": 5 * time.Hour, "seven_day": 7 * 24 * time.Hour}

var windowOrder = []string{"five_hour", "seven_day"}

var WindowNames = map[string]string{"five_hour": "5-hour", "seven_day": "7-day"}

// LastHour is the last hour of a 5-hour session (`last_hour`): what is left of a session is lost at
// its reset, so a subscription its owner left alone may spend it past its cap.
var LastHour = time.Hour

// LastHourSlack is how far over its 5-hour cap a reading may be and still count as the bot's own
// spending: a call the cap stops can end a point past it (its watcher looks every 15 seconds).
// Further over, somebody else spent the session, and its last hour stays capped.
var LastHourSlack float64 = 0.01

// LateWeekSpan is the longest a late week (`late_week`) may last, from its start to the week's
// reset: a reset that moved further off raises nothing, rather than the week's cap for days.
var LateWeekSpan = 24 * time.Hour

// HardCapMargin is how far under its hard cap (`hard_cap`) a run already going stops, since a call
// the cap stops can end a point past it (`LastHourSlack`).
var HardCapMargin = LastHourSlack

var Weekdays = []string{"mon", "tue", "wed", "thu", "fri", "sat", "sun"}

// Schedule is when a provider may start work: `always`, or a daily `window` in the bot's time zone.
type Schedule struct {
	Mode  string
	Start string
	End   string
}

func (x *Schedule) Window(zoneName string) *clock.Window {
	if x.Mode == "window" {
		return clock.WindowOf(zoneName, x.Start, x.End)
	}
	return nil
}

func (x *Schedule) IsOpen(zoneName string, at time.Time) bool {
	window := x.Window(zoneName)
	return window == nil || window.IsOpen(at)
}

func (x *Schedule) Describe(zoneName string) string {
	window := x.Window(zoneName)
	if window == nil {
		return "any time"
	}
	return window.Describe()
}

// Limits is `caps`: no new run past these fractions of the 5-hour or 7-day allowance, or past
// these minutes of model time in a rolling window (for a CLI that reports no usage). `none`: use
// whatever there is; a refusal parks the provider until the limit resets.
type Limits struct {
	Mode            string
	FiveHour        *float64
	SevenDay        *float64
	FiveHourMinutes *int
	SevenDayMinutes *int
	// Headroom is how far under a cap a build, revision or plan must be to start (`start_headroom`):
	// one that starts at 39% under a 40% cap is cut off at once. Window name to a float64 share.
	Headroom *pyjson.Object
}

func (x *Limits) Stops() *pyjson.Object {
	stops := pyjson.New()
	if x.Mode != "caps" {
		return stops
	}
	if x.FiveHour != nil {
		stops.Set("five_hour", *x.FiveHour)
	}
	if x.SevenDay != nil {
		stops.Set("seven_day", *x.SevenDay)
	}
	return stops
}

func (x *Limits) Budgets() *pyjson.Object {
	budgets := pyjson.New()
	if x.Mode != "caps" {
		return budgets
	}
	if x.FiveHourMinutes != nil {
		budgets.Set("five_hour", *x.FiveHourMinutes)
	}
	if x.SevenDayMinutes != nil {
		budgets.Set("seven_day", *x.SevenDayMinutes)
	}
	return budgets
}

type Provider struct {
	ID       string
	Enabled  bool
	CLI      string
	Family   string
	Model    string
	Effort   string
	Secret   string
	Schedule *Schedule
	Limits   *Limits
	Tier     string
	// QuietCheck: wait until nobody else is spending the subscription before an unforced run
	// (`quiet.py`).
	QuietCheck bool
	Roles      []string
	Env        map[string]string
	// Login is `secret` (handed over by the workflow) or `machine` (logged in on the runner
	// already).
	Login  string
	RunsOn string
	// OffFrom is the first day (in the bot's time zone) it takes no new work, and OffReason why (a
	// free offer that ends, say); the planner also opens one issue asking a person to decide. A date at
	// midnight UTC; the zero time is None.
	OffFrom   time.Time
	OffReason string
	// UsageSince is when its plan last changed: a usage reading taken before it is the old plan's, so
	// no cap holds on it (`current_usage`). The zero time is None.
	UsageSince time.Time
	// Lanes is how many items it may work on at once; on the machine each needs a runner of its own
	// with its `runs_on` label (`register-runners.sh`). For one the pool's `lanes_by_cap` matches, the
	// most it may hold: the lanes in force when a run starts are `Pool.LanesAt`'s.
	Lanes  int
	FillIn *FillIn
	// BuildLast: it builds, fixes and revises only after every other subscription that may (claude-2,
	// kept for planning and review); it plans and reviews in its `priority` place.
	BuildLast   bool
	ExtraModels []*ExtraModel
	// OffHours is caps outside its `schedule` window (`{"five_hour": 0.4}`): it may work then, but only
	// under these, and a run going past them stops. No entry: it works in its hours only. Window name
	// to a float64 share (nil for a null in providers.json).
	OffHours *pyjson.Object
	// FixEffort is the effort a fix pass runs at (#160, #317 part 12), which answers named findings
	// and needs less thought than the build. "" runs it at the seat's own effort.
	FixEffort string
	// ReviewEffort is the effort a review runs at (#695). "" runs it at `high`.
	ReviewEffort string
	// BuildEffort is the effort the builder's own calls run at (build and revise), on every seat of the
	// subscription that names none of its own (#5841, `ExtraModel.BuildEffort`): plans think hardest and
	// builds follow the plan. "" runs them at the seat's own effort.
	BuildEffort string
	// PlanEffort is the effort a planning call runs at, on every seat of the subscription (#8157): a plan
	// is a delta to its issue (#6046) and no longer works the change out to code. "" runs it at the seat's own.
	PlanEffort string
	// SelfApproval (`self_approval`, default true) is whether a medium model of this subscription's family
	// may ship a build this subscription made (#8157, `reviewrule.SelfApproval`). Off, its own review
	// run is a finding round and the change goes on to a final audit by another family.
	SelfApproval bool
	// LastHour is its last hour (`last_hour: true`): in the hour before its 5-hour session resets,
	// while its reading is no further over its 5-hour cap than the bot's own spending takes it, that
	// cap is lifted; a run that starts there goes on past it until the reset (`last_hour_of`). Its
	// weekly cap still holds.
	LastHour bool
	// LateWeek is its late week (`late_week`): from a weekday and time until its week resets, higher
	// caps, and its last hour there alone (claude-5's whole week, 80% of a session and its last hour
	// from Sunday 17:00).
	LateWeek *LateWeek
	// HardCap is its hard cap (`hard_cap`, claude-5's 90%): no cap on any window goes past it, and a
	// run going on stops `HardCapMargin` under it.
	HardCap *float64
}

func (x *Provider) ceiling() float64 {
	if x.HardCap != nil {
		return *x.HardCap
	}
	return 1.0
}

func (x *Provider) Describe() string {
	return fmt.Sprintf("`%s` (%s, %s)", x.ID, x.CLI, x.Model)
}

func (x *Provider) Hours(zoneName string) string {
	text := x.Schedule.Describe(zoneName)
	if x.OffHours.Len() > 0 && x.Schedule.Mode == "window" {
		var caps []string
		x.OffHours.Items(func(window string, share any) bool {
			caps = append(caps, fmt.Sprintf("%s of %s", py.Percent(py.MustFloat(share), 0), WindowNames[window]))
			return true
		})
		text += ", outside them up to " + strings.Join(caps, " and ")
	}
	return text
}

// CapsAt is the usage caps that hold at `at`: its own, and outside its window the tighter of those
// and its `off_hours` ones. With its reading (`usage`), its late week raises them
// (`late_week_holds`) and its last hour lifts the 5-hour one (`last_hour_of`), up to its hard cap
// (`hard_cap`), which holds every window. `last_hour` is the reset of a session whose last hour a
// run already took (`work.Worker`): the 5-hour cap stays lifted until then. `usage` is nil for
// None; `lastHour` is the zero time for None.
func (x *Provider) CapsAt(at time.Time, zoneName string, usage any /* = None */, lastHour time.Time /* = None */) *pyjson.Object {
	caps := x.HeldCaps(at, zoneName, usage)
	if !isNone(usage) && caps.Has("five_hour") &&
		((!lastHour.IsZero() && at.Before(lastHour)) || !LastHourOf(x, usage, at, zoneName).IsZero()) {
		caps.Set("five_hour", x.ceiling())
	}
	return caps
}

// HeldCaps is `caps_at` without its last hour: the caps a reading is held to before that lifts the
// 5-hour one, each held to its hard cap.
func (x *Provider) HeldCaps(at time.Time, zoneName string, usage any /* = None */) *pyjson.Object {
	caps := x.Limits.Stops()
	if x.OffHours.Len() > 0 && zoneName != "" && !x.Schedule.IsOpen(zoneName, at) {
		x.OffHours.Items(func(window string, share any) bool {
			caps.Set(window, pyMin(py.MustFloat(caps.GetOr(window, 1.0)), py.MustFloat(share)))
			return true
		})
	}
	if !isNone(usage) && LateWeekHolds(x, usage, at, zoneName) {
		x.LateWeek.Caps().Items(func(window string, limit any) bool {
			if caps.Has(window) {
				caps.Set(window, pyMax(caps.Float(window), limit.(float64)))
			}
			return true
		})
	}
	if x.HardCap != nil {
		for _, window := range windowOrder {
			caps.Set(window, pyMin(py.MustFloat(caps.GetOr(window, 1.0)), *x.HardCap))
		}
	}
	return caps
}

// TakesLastHours: it may take a session's last hour: always (`last_hour`), or in its late week.
func (x *Provider) TakesLastHours() bool {
	return x.LastHour || (x.LateWeek != nil && x.LateWeek.LastHour)
}

// LateWeek is `late_week` in providers.json, `{"from": "Sun 17:00", "seven_day": 1.0,
// "five_hour": 0.8, "last_hour": true}`: from that weekday and time in the bot's time zone until
// the week resets, the weekly cap is `seven_day`, the 5-hour one `five_hour` (if given), and with
// `last_hour` a session's last hour lifts that there and nowhere else. Only while the reset is at
// most `LATE_WEEK_SPAN` after the start.
type LateWeek struct {
	Weekday  int
	Start    clock.TimeOfDay
	SevenDay float64
	FiveHour *float64
	LastHour bool
}

func (x *LateWeek) Caps() *pyjson.Object {
	caps := pyjson.New()
	if x.FiveHour != nil {
		caps.Set("five_hour", *x.FiveHour)
	}
	caps.Set("seven_day", x.SevenDay)
	return caps
}

func (x *LateWeek) Since(at time.Time, zoneName string) time.Time {
	zone := clock.Zone(zoneName)
	local := at.In(zone)
	year, month, day := local.Date()
	day -= py.Mod(weekday(local)-x.Weekday, 7)
	start := localTime(year, month, day, x.Start.Hour, x.Start.Minute, zone)
	if start.After(at) {
		start = localTime(year, month, day-7, x.Start.Hour, x.Start.Minute, zone)
	}
	return start.UTC()
}

func (x *LateWeek) Describe() string {
	name := Weekdays[x.Weekday]
	return fmt.Sprintf("%s%s %02d:%02d", strings.ToUpper(name[:1]), name[1:], x.Start.Hour, x.Start.Minute)
}

// FillIn is the lanes of other machine subscriptions that this one fills in (`fill_in`): Muse runs
// in gpt's and agy's lanes on the night box while one of them cannot start work, on runners of its
// own labelled `runs_on`, one per lane it may fill. They share their lanes, never more at once
// than theirs: a subscription whose lane Muse fills waits for it (`plan.fill_in_full`).
type FillIn struct {
	RunsOn string
	Of     []string
}

type ExtraModel struct {
	Model  string
	Effort string
	Tier   string
	// Roles are the subscription's roles this model takes (#8718): Sonnet's build, fix and revise, so Opus
	// plans and reviews. Empty takes them all.
	Roles []string
	// BuildEffort and FixEffort stand in for the subscription's on this model (#8718). "" keeps its.
	BuildEffort string
	FixEffort   string
}

type TierEntry struct {
	Model string
}

type Seat struct {
	Provider *Provider
	Model    string
	Effort   string
	Tier     string
	Rank     int
	// Roles, BuildEffort and FixEffort are its extra model's (`ExtraModel`); a main seat has none.
	Roles       []string
	BuildEffort string
	FixEffort   string
}

// Does is whether this seat's model takes `role`, of the ones its subscription takes (`ExtraModel.Roles`).
func (x *Seat) Does(role string) bool { return len(x.Roles) == 0 || slices.Contains(x.Roles, role) }

// Efforts are the effort levels, weakest first.
var Efforts = []string{"minimal", "low", "medium", "high", "xhigh", "max"}

// HarderEffort is the higher of two efforts; one that names no level ("" or a CLI's own) gives way.
func HarderEffort(a string, b string) string {
	if slices.Index(Efforts, b) > slices.Index(Efforts, a) {
		return b
	}
	return a
}

func (x *Seat) Family() string { return x.Provider.Family }

func (x *Seat) Describe() string {
	return fmt.Sprintf("`%s` (%s, `%s`, %s)", x.Provider.ID, x.Provider.CLI, x.Model, x.Tier)
}

func (x *Seat) ToDict() *pyjson.Object {
	return pyjson.New("provider", x.Provider.ID, "model", x.Model, "effort", x.Effort,
		"tier", x.Tier)
}

func TierAtLeast(tier string, floor string) bool {
	return tierRank(tier) >= tierRank(floor)
}

func tierRank(tier string) int {
	rank, ok := TierRank[tier]
	if !ok {
		panic(fmt.Errorf("KeyError: %s", py.Repr(tier)))
	}
	return rank
}

type Pool struct {
	// MaxParallel is how many runs may go at once on GitHub's runners (the Claude accounts'), planning
	// runs included (#1455): the organization runs 60 hosted jobs at once (#3740), so this is the
	// share the bots' model jobs may hold while CI, the training lanes and the bots' own short jobs
	// keep the rest. Both bots count each other's runs against it (`plan.others_on_github`).
	MaxParallel int
	Priority    []string
	Providers   *pyjson.Object
	// MachineParallel is how many runs may go at once on the bot's machine, apart from `max_parallel`:
	// its vCPUs run every machine job's checks, while each of GitHub's runners has its own four.
	MachineParallel int
	// PlanLanes is how many planning runs may go at once (the planning lane), on top of each
	// subscription's `lanes`: a strong model plans the Needs plan stage there while builds go on. Each
	// still takes a runner, a machine slot or one of `max_parallel` (#1455).
	PlanLanes int
	Tiers     *pyjson.Object
	// Balance is the load balancer (`plan.balance`): within a tier, the subscription with the most
	// room under its caps goes first, then the one holding the fewest runs, then the usage order. Off,
	// the usage order alone breaks the tie.
	Balance bool
	// LanesByCap is `lanes_by_cap` (#2748): the lanes of the subscriptions it matches, by the 5-hour
	// cap in force when a run starts (`LanesAt`). nil: every subscription has its own `lanes`.
	LanesByCap *LanesByCap
	// RunCosts is `run_costs` (#5337): what each kind of run spends of a 5-hour window on the
	// subscriptions it matches, so a run starts only where its window can hold it (`Unfit`) and a
	// survey only on what no work would use (`Excess`). nil: `start_headroom` alone.
	RunCosts *RunCosts
}

func (x *Pool) provider(providerID string) *Provider {
	p, _ := x.Providers.Get(providerID).(*Provider)
	return p
}

func (x *Pool) providerList() []*Provider {
	var out []*Provider
	x.Providers.Items(func(_ string, v any) bool {
		out = append(out, v.(*Provider))
		return true
	})
	return out
}

func (x *Pool) TierEntries(tier string) []*TierEntry {
	entries, _ := x.Tiers.Get(tier).([]*TierEntry)
	return entries
}

func (x *Pool) OnMachine(providerID string) bool {
	provider := x.Get(providerID)
	return provider != nil && !Hosted(provider.RunsOn)
}

func (x *Pool) FillerOf(providerID string) *Provider {
	for _, p := range x.providerList() {
		if p.FillIn != nil && slices.Contains(x.FilledBy(p), providerID) {
			return p
		}
	}
	return nil
}

// FilledBy is the subscriptions whose lanes `filler` fills (`FillIn`): those of its `for` on the
// machine; one moved to GitHub's runners has no lane to lend.
func (x *Pool) FilledBy(filler *Provider) []string {
	var of []string
	if filler.FillIn != nil {
		of = filler.FillIn.Of
	}
	found := []string{}
	for _, i := range of {
		if x.OnMachine(i) {
			found = append(found, i)
		}
	}
	return found
}

func (x *Pool) Ordered() []*Provider {
	out := make([]*Provider, 0, len(x.Priority))
	for _, name := range x.Priority {
		p := x.provider(name)
		if p == nil {
			panic(fmt.Errorf("KeyError: %s", py.Repr(name)))
		}
		out = append(out, p)
	}
	return out
}

// Get is the provider, or nil. "" stands for None.
func (x *Pool) Get(providerID string) *Provider {
	return x.provider(providerID)
}

func (x *Pool) entry(tier string, model string) (int, *TierEntry) {
	entries := x.TierEntries(tier)
	for rank, entry := range entries {
		if entry.Model == model {
			return rank, entry
		}
	}
	return len(entries), nil
}

func (x *Pool) Seats(provider *Provider) []*Seat {
	found := []*Seat{}
	add := func(seat *Seat) {
		seat.Provider = provider
		seat.Rank, _ = x.entry(seat.Tier, seat.Model)
		found = append(found, seat)
	}
	add(&Seat{Model: provider.Model, Effort: provider.Effort, Tier: provider.Tier})
	for _, m := range provider.ExtraModels {
		add(&Seat{Model: m.Model, Effort: m.Effort, Tier: m.Tier, Roles: m.Roles,
			BuildEffort: m.BuildEffort, FixEffort: m.FixEffort})
	}
	return found
}

// BuilderFor is the seat that builds what `planner` planned when its own subscription builds it: the weakest
// of at least `floor` that builds and does not plan (#8718: Sonnet builds the medium item Opus planned), or
// `planner` itself where the subscription has none.
func (x *Pool) BuilderFor(planner *Seat, floor string) *Seat {
	best := planner
	for _, s := range x.Seats(planner.Provider) {
		if s.Does("build") && !s.Does("plan") && TierAtLeast(s.Tier, floor) &&
			(best == planner || tierRank(s.Tier) < tierRank(best.Tier)) {
			best = s
		}
	}
	return best
}

// Seat is `provider_id`'s seat for `model`, or its main one; None when it has no such model.
// "" stands for None in both.
func (x *Pool) Seat(providerID string, model string /* = None */) *Seat {
	provider := x.Get(providerID)
	if provider == nil {
		return nil
	}
	for _, found := range x.Seats(provider) {
		if model == "" || model == found.Model {
			return found
		}
	}
	return nil
}

// BestSeat is `provider`'s strongest seat of at least `floor`, the first in its tier's order among equals; nil
// when it has none.
func (x *Pool) BestSeat(provider *Provider, floor string) *Seat {
	var best *Seat
	for _, s := range x.Seats(provider) {
		if !TierAtLeast(s.Tier, floor) {
			continue
		}
		// max() keeps the first of equal keys: (TIER_RANK[s.tier], -s.rank).
		if best == nil || tierRank(s.Tier) > tierRank(best.Tier) ||
			(tierRank(s.Tier) == tierRank(best.Tier) && -s.Rank > -best.Rank) {
			best = s
		}
	}
	return best
}

// FamilyTier is the strongest tier any seat of `family` has: how a vote with no tier counts. "" when no seat
// has that family: such a vote counts toward no tier.
// SelfApproves is whether a medium model of the family of the subscription `providerID` may ship a build that
// subscription made (`Provider.SelfApproval`): yes for "" (no bot run built it) and for one not set up.
func (x *Pool) SelfApproves(providerID string) bool {
	if providerID == "" {
		return true
	}
	p := x.Get(providerID)
	return p == nil || p.SelfApproval
}

// StrongElsewhere is whether a set-up subscription other than `providerID` can give a strong review: switched
// on, a reviewer, with its secret set or a machine login, and a strong seat. One its usage or its hours hold
// counts, since it comes back. While one can, `providerID`'s own approval is no final audit of a risky change
// it built (`deliver.audited`), and the planner sends it none (`queue.Candidate.AuditElsewhere`).
func (x *Pool) StrongElsewhere(providerID string, secrets *Secrets) bool {
	for _, provider := range x.Ordered() {
		if provider.ID == providerID || !provider.Enabled || !slices.Contains(provider.Roles, "review") {
			continue
		}
		if provider.Login != "machine" {
			if has := secrets.Has(provider.Secret); has != nil && !*has {
				continue
			}
		}
		for _, seat := range x.Seats(provider) {
			if seat.Tier == "strong" {
				return true
			}
		}
	}
	return false
}

func (x *Pool) FamilyTier(family string) string {
	best := ""
	for _, p := range x.Ordered() {
		if p.Family != family {
			continue
		}
		for _, s := range x.Seats(p) {
			if best == "" || tierRank(s.Tier) > tierRank(best) {
				best = s.Tier
			}
		}
	}
	return best
}
