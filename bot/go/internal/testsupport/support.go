// Package testsupport is bot/tests/support.py: shared setup, a Config for tests and a Context
// around a FakeGitHub.
//
// Its keyword arguments follow internal/fakes' conventions (its package doc): one trailing
// options struct whose zero fields are the Python defaults, which may be left out
// (MakeConfig(), MakeConfig(Config{Env: env, Machine: Machine}), MakeCtx(gh, Ctx{At: Day,
// Cfg: cfg})), and a trailing positional argument with a default is variadic (IdleFor(ctx),
// IdleFor(ctx, 45); WithLanes(cfg, 3), WithLanes(cfg, 8, 20)).
package testsupport

import (
	"fmt"
	"maps"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"sync"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/fakes"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/providers"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/state"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/trust"
)

var Root = config.RepoRoot

// 2026-09-30 03:00 UTC is 22:00 CDT on the 29th: inside the night window.
var Night = time.Date(2026, 9, 30, 3, 0, 0, 0, time.UTC)

// 2026-09-29 17:00 UTC is 12:00 CDT: outside it.
var Day = time.Date(2026, 9, 29, 17, 0, 0, 0, time.UTC)

// Only the first Claude account's secret is set; tests of the others set `HARNESS_SECRETS_SET`.
var TestEnv = map[string]string{"GITHUB_RUN_ID": "777", "GITHUB_REPOSITORY": "jgoetzmann/JackiOh",
	"HARNESS_SECRETS_SET": "CLAUDE_CODE_OAUTH_TOKEN"}

func RawConfig() *pyjson.Object {
	raw := loadObject(filepath.Join(Root, config.ConfigPath))
	// The committed `hold_exempt` and `suggestions.survey_on` name the four Muse subscriptions; the tests'
	// Muse is one (MachineMuse).
	if raw.Has("hold_exempt") {
		raw.Set("hold_exempt", oneMuse(raw.Get("hold_exempt")))
	}
	if suggestions, ok := raw.Get("suggestions").(*pyjson.Object); ok && suggestions.Has("survey_on") {
		suggestions.Set("survey_on", oneMuse(suggestions.Get("survey_on")))
	}
	return raw
}

// oneMuse is a committed list of subscription ids with `muse-1` to `muse-4` as the tests' one `muse`.
func oneMuse(ids any) any {
	list, ok := ids.([]any)
	if !ok {
		return ids
	}
	mapped := []any{}
	for _, id := range list {
		if museSecret.MatchString(py.Str(id)) {
			id = "muse"
		}
		if !slices.ContainsFunc(mapped, func(x any) bool { return x == id }) {
			mapped = append(mapped, id)
		}
	}
	return mapped
}

// museSecret is a committed Muse subscription on GitHub's runners (`muse-1` to `muse-4`, #5779).
var museSecret = regexp.MustCompile(`\Amuse-\d+\z`)

// MachineMuse is the tests' Muse: one subscription on the machine with four lanes, filling gpt's and
// agy's lanes there (`fill_in`), as the committed one was until #5779 moved Muse to GitHub's runners
// as `muse-1` to `muse-4`. The harness still runs machine logins and fill-ins, so the tests keep a
// subscription that has both; the committed file's own tests (providers_test.go) hold what it says.
var MachineMuse = pyjson.New(
	"note", "The tests' Muse: on the machine, four lanes, filling gpt's and agy's (testsupport).",
	"enabled", true, "cli", "muse", "family", "muse", "model", "muse-spark-1.3-contributor",
	"effort", "xhigh", "tier", "medium", "login", "machine", "runs_on", "night-vm-muse", "lanes", 4,
	"fill_in", pyjson.New("runs_on", "night-vm-muse-fill", "for", []any{"gpt", "agy"}),
	"usage_since", "2026-10-11T00:00:00Z", "schedule", pyjson.New("mode", "always"),
	"limits", pyjson.New("mode", "caps", "five_hour", 1.0, "seven_day", 1.0),
	"start_headroom", pyjson.New("seven_day", 0), "quiet_check", false)

// MachineGpt and MachineAgy are the tests' gpt and agy: machine logins with a lane each, which Muse
// fills (`MachineMuse`), as the committed ones were until #6053 removed them with their machine
// (#5779). The harness still runs machine logins, so the tests keep two subscriptions on the machine.
var MachineGpt = pyjson.New(
	"note", "The tests' gpt: on the machine, one lane (testsupport).", "enabled", false, "cli", "codex",
	"family", "gpt", "model", "gpt-5.6-sol", "effort", "xhigh", "tier", "medium", "login", "machine",
	"runs_on", "night-vm-gpt", "schedule", pyjson.New("mode", "always"),
	"limits", pyjson.New("mode", "caps", "five_hour", 1.0, "seven_day", 1.0), "quiet_check", false)

var MachineAgy = pyjson.New(
	"note", "The tests' agy: on the machine, one lane (testsupport).", "enabled", false, "cli", "agy",
	"family", "gemini", "model", "gemini-3.8-flash-high", "effort", "high", "tier", "medium",
	"login", "machine", "runs_on", "night-vm-agy", "schedule", pyjson.New("mode", "always"),
	"limits", pyjson.New("mode", "caps", "five_hour", 1.0, "seven_day", 1.0), "quiet_check", false)

// WithMachineGptAgy is `raw` (providers.json's JSON) with the tests' gpt and agy (MachineGpt,
// MachineAgy) before its first Muse, agy then gpt just before claude-2 in the usage order, and their
// models among the medium tier's after Muse's, where the committed file had them until #6053. A file
// with no Muse (Squishy's) is left as it is.
func WithMachineGptAgy(raw *pyjson.Object) *pyjson.Object {
	if !slices.ContainsFunc(pyjson.Obj(item(raw, "providers")).Keys(), museSecret.MatchString) {
		return raw
	}
	kept := pyjson.New()
	pyjson.Obj(item(raw, "providers")).Items(func(id string, p any) bool {
		if museSecret.MatchString(id) && !kept.Has("gpt") {
			kept.Set("gpt", pyjson.DeepCopy(MachineGpt))
			kept.Set("agy", pyjson.DeepCopy(MachineAgy))
		}
		kept.Set(id, p)
		return true
	})
	raw.Set("providers", kept)
	priority := []any{}
	for _, id := range pyjson.List(item(raw, "priority")) {
		if id == "claude-2" {
			priority = append(priority, "agy", "gpt")
		}
		priority = append(priority, id)
	}
	raw.Set("priority", priority)
	medium := pyjson.List(pyjson.Obj(item(raw, "tiers")).Get("medium"))
	tier := append([]any{}, medium[:1]...)
	tier = append(tier, pyjson.New("model", "gemini-3.8-flash-high"), pyjson.New("model", "gpt-5.6-sol"))
	pyjson.Obj(item(raw, "tiers")).Set("medium", append(tier, medium[1:]...))
	return raw
}

// CommittedPool is the committed providers.json with the tests' gpt and agy (WithMachineGptAgy), for
// a test about the committed file that also needs a machine login.
func CommittedPool() *providers.Pool {
	return providers.Parse(WithMachineGptAgy(loadObject(filepath.Join(Root, providers.ProvidersPath))))
}

// RawProviders is the committed providers.json, with claude-3 uncapped: the tests' one Claude
// account with no caps, which the committed one is not while the owner caps it for a few days
// (.github/workflows/claude-3-cap.yml reverts that commit, and this with it, at its deadline), and
// with the tests' Muse on the machine (WithMachineMuse).
func RawProviders() *pyjson.Object {
	raw := WithMachineMuse(WithMachineGptAgy(loadObject(filepath.Join(Root, providers.ProvidersPath))))
	if claude3, ok := pyjson.Obj(item(raw, "providers")).Get("claude-3").(*pyjson.Object); ok {
		claude3.Set("limits", pyjson.New("mode", "none"))
	}
	return raw
}

// WithMachineMuse is `raw` (providers.json's JSON) with its Muse subscriptions on GitHub's runners
// (`muse-1` to `muse-4`) taken together as the tests' one Muse on the machine (MachineMuse), in the
// first one's place in the usage order.
func WithMachineMuse(raw *pyjson.Object) *pyjson.Object {
	kept := pyjson.New()
	pyjson.Obj(item(raw, "providers")).Items(func(id string, p any) bool {
		if museSecret.MatchString(id) {
			if !kept.Has("muse") {
				kept.Set("muse", pyjson.DeepCopy(MachineMuse))
			}
		} else {
			kept.Set(id, p)
		}
		return true
	})
	raw.Set("providers", kept)
	priority := []any{}
	for _, id := range pyjson.List(item(raw, "priority")) {
		if museSecret.MatchString(py.Str(id)) {
			id = "muse"
		}
		if !slices.ContainsFunc(priority, func(x any) bool { return x == id }) {
			priority = append(priority, id)
		}
	}
	raw.Set("priority", priority)
	return WithModelAliases(raw)
}

// PinnedModels are the Claude models the committed file pins (#5841), and the aliases the tests name
// them by: the tests are about which seat and tier a call takes, not which release of a family it is.
var PinnedModels = map[string]string{"claude-opus-5-5": "opus", "claude-sonnet-5-5": "sonnet"}

// WithModelAliases is `raw` (providers.json's JSON) with each pinned Claude model (`PinnedModels`) named
// by its alias, in the subscriptions, their extra seats and the tiers.
func WithModelAliases(raw *pyjson.Object) *pyjson.Object {
	alias := func(entry any) {
		if obj, ok := entry.(*pyjson.Object); ok {
			if to, pinned := PinnedModels[py.Str(obj.Get("model"))]; pinned {
				obj.Set("model", to)
			}
		}
	}
	pyjson.Obj(item(raw, "providers")).Items(func(_ string, p any) bool {
		alias(p)
		if obj, ok := p.(*pyjson.Object); ok {
			for _, extra := range pyjson.List(obj.Get("extra_models")) {
				alias(extra)
			}
		}
		return true
	})
	if tiers, ok := raw.Get("tiers").(*pyjson.Object); ok {
		tiers.Items(func(_ string, list any) bool {
			for _, entry := range pyjson.List(list) {
				alias(entry)
			}
			return true
		})
	}
	return raw
}

// A weak subscription for the tests alone (#2129): no committed one is weak any more, and a weak
// seat takes no work since `difficulty:easy` went (#2748). On the machine, any hour, no caps, six
// lanes, last in the usage order, its builds checking themselves (`self_check`).
var Weak = "lite"

var WeakModel = "lite-1"

var WeakProvider = pyjson.New(
	"note", "The tests' weak subscription (tests/support.py).", "enabled", true, "cli", "codex",
	"family", "lite", "model", WeakModel, "effort", "", "tier", "weak", "self_check", true,
	"login", "machine", "runs_on", "night-vm-"+Weak, "lanes", 6,
	"schedule", pyjson.New("mode", "always"), "limits", pyjson.New("mode", "none"), "quiet_check", false)

// WithWeak is `raw` (providers.json's JSON) with the tests' weak subscription, last in the usage
// order, its model the weak tier's.
func WithWeak(raw *pyjson.Object) *pyjson.Object {
	pyjson.Obj(item(raw, "providers")).Set(Weak, pyjson.DeepCopy(WeakProvider))
	raw.Set("priority", append(slices.Clone(pyjson.List(item(raw, "priority"))), Weak))
	pyjson.Obj(raw.SetDefault("tiers", pyjson.New())).Set("weak", []any{pyjson.New("model", WeakModel)})
	return raw
}

// The machine subscriptions the tests switch on by default: no secret switches them on or off. The
// weak one is named by the tests about it.
var Machine = []string{"gpt", "agy", "muse"}

var AllMachine = allMachine()

func allMachine() []string {
	names := []string{}
	pyjson.Obj(item(WithWeak(RawProviders()), "providers")).Items(func(name string, p any) bool {
		if pyjson.Equal(pyjson.Obj(p).Get("login"), "machine") {
			names = append(names, name)
		}
		return true
	})
	return names
}

// The hours every Claude account has in tests unless a test asks for the committed ones.
var NightWindow = pyjson.New("mode", "window", "start", "21:00", "end", "07:00")

// Config is MakeConfig's and TestPool's options; a zero field is the default.
type Config struct {
	Root           string            // root = None: Root
	Env            map[string]string // env = None
	Machine        []string          // machine = ()
	CommittedHours bool              // committed_hours = False
	PlanLanes      int               // plan_lanes = 0
	// CommittedPlanLanes is plan_lanes = None: the committed number (PlanLanes is then unread).
	CommittedPlanLanes bool
	Overrides          *pyjson.Object // **overrides: config.json keys, in order
}

func (o Config) planLanes() *int {
	if o.CommittedPlanLanes {
		return nil
	}
	return &o.PlanLanes
}

// TestPool is the committed subscriptions and the tests' weak one (`WEAK`), with the machine's
// switched off unless named in `machine`. A machine login has no secret to be missing, so it counts
// as set up in every run; tests start with only the subscriptions whose secrets
// `HARNESS_SECRETS_SET` names.
//
// Every Claude account keeps to the night window, whatever hours the owner commits for it
// (`claude-3` runs all day); `committed_hours` keeps the committed ones. The planning lane
// (`plan_lanes`) is off, so a test of building finds the builder planning in its own run; a test
// of the Needs plan stage turns it on (`plan_lanes=None` keeps the committed number).
func TestPool(opts ...Config) *providers.Pool {
	o := one(opts, "TestPool")
	if o.Root != "" || o.Env != nil || o.Overrides != nil {
		panic(fmt.Sprintf("TestPool takes Machine, CommittedHours and the plan lanes, not %+v", o))
	}
	return testPool(o.Machine, o.CommittedHours, o.planLanes())
}

func testPool(machine []string, committedHours bool, planLanes *int) *providers.Pool {
	raw := WithWeak(RawProviders())
	if planLanes != nil {
		raw.Set("plan_lanes", *planLanes)
	}
	pyjson.Obj(item(raw, "providers")).Items(func(name string, p any) bool {
		provider := pyjson.Obj(p)
		if pyjson.Equal(provider.Get("login"), "machine") {
			// Named ones are on whatever the owner commits, so a test of a machine subscription stays about it.
			provider.Set("enabled", slices.Contains(machine, name))
		}
		if pyjson.Equal(provider.Get("cli"), "claude") && !committedHours {
			provider.Set("schedule", NightWindow.Copy())
			provider.Delete("off_hours")
		}
		return true
	})
	return providers.Parse(raw)
}

// WithLanes is `cfg` with other run limits, for a test about lanes filling up. `machineParallel`
// defaults to `maxParallel`.
func WithLanes(cfg *config.Config, maxParallel int, machineParallel ...int) *config.Config {
	machine := optional(machineParallel, "WithLanes", maxParallel)
	pool := *cfg.Pool
	pool.MaxParallel, pool.MachineParallel = maxParallel, machine
	replaced := *cfg
	replaced.Pool = &pool
	return &replaced
}

// SecretLogin is `provider` logged in from a secret on GitHub's runners instead of the machine.
func SecretLogin(provider *providers.Provider, secret string) *providers.Provider {
	replaced := *provider
	replaced.Login, replaced.Secret, replaced.RunsOn = "secret", secret, "ubuntu-latest"
	return &replaced
}

func MakeConfig(opts ...Config) *config.Config {
	o := one(opts, "MakeConfig")
	raw := RawConfig()
	raw.Update(o.Overrides)
	root := o.Root
	if root == "" {
		root = Root
	}
	env := maps.Clone(TestEnv)
	maps.Copy(env, o.Env)
	return config.Parse(raw, root, env, testPool(o.Machine, o.CommittedHours, o.planLanes()))
}

// Clock is a clock that reads `At` until a test moves it.
type Clock struct {
	At time.Time
}

func NewClock(at ...time.Time) *Clock {
	return &Clock{At: optional(at, "NewClock", Night)}
}

func (c *Clock) Call() time.Time { return c.At }

var clocks sync.Map

// ClockOf is `ctx.clock_fn` of a context MakeCtx built, the Clock a test moves
// (`ClockOf(ctx).At = Day`).
func ClockOf(ctx *hctx.Context) *Clock {
	found, _ := clocks.Load(ctx)
	c, ok := found.(*Clock)
	if !ok {
		panic("testsupport.ClockOf: this context's clock is not a Clock MakeCtx made")
	}
	return c
}

type Ctx struct {
	At        time.Time      // at = NIGHT (the zero time is Night)
	Cfg       *config.Config // cfg = None: MakeConfig()
	TrustText *string        // trust_text = None: the committed trust list; TrustText: &text
}

// MakeCtx is a Context around `gh` (a new FakeGitHub when nil).
func MakeCtx(gh *fakes.FakeGitHub, opts ...Ctx) *hctx.Context {
	o := one(opts, "MakeCtx")
	if gh == nil {
		gh = fakes.NewFakeGitHub()
	}
	at := o.At
	if at.IsZero() {
		at = Night
	}
	cfg := o.Cfg
	if cfg == nil {
		cfg = MakeConfig()
	}
	var trusted *trust.Trust
	if o.TrustText != nil {
		trusted = trust.TrustParse(*o.TrustText)
	} else {
		trusted = trust.TrustLoad(filepath.Join(Root, config.TrustPath))
	}
	c := NewClock(at)
	ctx := &hctx.Context{
		Cfg:     cfg,
		GH:      gh,
		Store:   state.NewStateStore(gh, config.StateBranch, config.StateFile, sleep),
		Trust:   trusted,
		ClockFn: c.Call,
	}
	clocks.Store(ctx, c)
	return ctx
}

// IdleFor makes lanes stand spare with nothing to start for `minutes` (#797, #3659; default 31): a
// survey is due once that is `suggestions.idle_minutes` or more.
func IdleFor(ctx *hctx.Context, minutes ...int) {
	m := optional(minutes, "IdleFor", 31)
	ctx.Store.Update(func(s *pyjson.Object) any {
		pyjson.Obj(item(s, "suggest")).Set("idle_since", clock.ISO(ctx.Now().Add(-time.Duration(m)*time.Minute)))
		return nil
	}, "state")
}

func sleep(seconds float64) { time.Sleep(time.Duration(seconds * float64(time.Second))) }

func loadObject(file string) *pyjson.Object {
	text, err := os.ReadFile(file)
	if err != nil {
		panic(err)
	}
	v, err := pyjson.Loads(text)
	if err != nil {
		panic(fmt.Sprintf("testsupport: %s: %v", file, err))
	}
	o, ok := v.(*pyjson.Object)
	if !ok {
		panic(fmt.Sprintf("testsupport: %s is not a JSON object", file))
	}
	return o
}

func item(o *pyjson.Object, key string) any {
	v, ok := o.Lookup(key)
	if !ok {
		panic(&fakes.PyError{Type: "KeyError", Msg: py.Repr(key)})
	}
	return v
}

func one[T any](given []T, fn string) T {
	var zero T
	switch len(given) {
	case 0:
		return zero
	case 1:
		return given[0]
	}
	panic(fmt.Sprintf("testsupport.%s takes one options struct, got %d", fn, len(given)))
}

func optional[T any](given []T, fn string, def T) T {
	switch len(given) {
	case 0:
		return def
	case 1:
		return given[0]
	}
	panic(fmt.Sprintf("testsupport.%s takes at most one optional argument, got %d", fn, len(given)))
}
