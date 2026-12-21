package cli

// `harness precedents`: the decision judge's precedents (#8630, `internal/precedents`). `collect` reads every
// question the bots asked and how it ended from GitHub into the committed file the judge reads
// (`decision_judge.precedents`); `measure` holds out the latest decisions a person made and reports how
// often the judge, reading only what came before each, chose as they did.

import (
	"fmt"
	"os"
	"path/filepath"
	"sort"
	"strconv"
	"strings"
	"sync"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/precedents"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/prompts"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/providers"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/runner"
)

// PrecedentBots are the bots whose questions are collected: this one, and each other bot it knows of
// (Squishy), each with its marker and slash command.
func PrecedentBots(cfg *config.Config) []precedents.Bot {
	bots := []precedents.Bot{{Login: cfg.BotLogin, Marker: config.Marker, Slash: config.Slash}}
	for _, other := range config.Others {
		bots = append(bots, precedents.Bot{Login: other.Login, Marker: other.Marker,
			Slash: "/" + strings.ToLower(strings.Fields(other.Name + " x")[0])})
	}
	return bots
}

// ModelNames is every model the subscriptions name (providers.json), which the collected text leaves out.
func ModelNames(cfg *config.Config) []string {
	seen := map[string]bool{}
	var out []string
	for _, provider := range cfg.Pool.Ordered() {
		for _, seat := range cfg.Pool.Seats(provider) {
			if !seen[seat.Model] {
				seen[seat.Model] = true
				out = append(out, seat.Model)
			}
		}
	}
	sort.Strings(out)
	return out
}

func CmdPrecedents(cfg *config.Config, args *Args) int {
	switch args.PrecedentsCommand {
	case "collect":
		return precedentsCollect(cfg, args)
	case "measure":
		return precedentsMeasure(cfg, args)
	}
	sayErr("precedents: collect or measure")
	return 2
}

func precedentsCollect(cfg *config.Config, args *Args) int {
	ctx := Ctx(cfg, false)
	repo := pyjson.Str(ctx.GH.RepoInfo().Get("full_name"))
	if repo == "" {
		repo = cfg.Repo
	}
	found := precedents.Collect(ctx.GH, repo, PrecedentBots(cfg), say)
	names := ModelNames(cfg)
	for _, d := range found {
		d.Scrub(names)
	}
	set := &precedents.Set{Repo: repo, CollectedAt: clock.ISO(ctx.Now()), Decisions: found}
	out := args.Out
	if out == "" {
		out = cfg.DecisionJudge.Precedents
	}
	precedents.Save(cfg.Root, out, set)
	say(fmt.Sprintf("%d decisions into %s", len(found), out))
	say(CountsLine(set))
	return 0
}

// CountsLine is how the decisions ended, one count each, in a fixed order.
func CountsLine(set *precedents.Set) string {
	counts := set.Counts()
	keys := make([]string, 0, len(counts))
	for k := range counts {
		keys = append(keys, k)
	}
	sort.Strings(keys)
	parts := make([]string, len(keys))
	for i, k := range keys {
		parts[i] = fmt.Sprintf("%s %d", k, counts[k])
	}
	return strings.Join(parts, ", ")
}

// MeasureTurns and MeasureMinutes bound each of the measurement's judge calls; MeasureJobs is how many run at
// once.
var (
	MeasureTurns   = 4
	MeasureMinutes = 20
	MeasureJobs    = 4
)

// MeasureDeny is every tool the measurement's judge goes without, and MeasureNote what its prompt adds. A run's
// judge may read the repository, but every way to read it here also reads the answer: the precedents file
// holds each held-out outcome, the threads hold the replies, and the history holds what was built. So the
// measured judge answers from its prompt alone, in an empty directory.
var (
	MeasureDeny = []string{"Bash", "Read", "Grep", "Glob", "Agent", "Task", "WebFetch", "WebSearch", "Edit",
		"Write", "MultiEdit", "NotebookEdit"}
	MeasureNote = "\n\n## This is a measurement\n\nYou have no tools in this call: decide from the question, " +
		"the rulings and the precedents above alone, and answer at once.\n"
)

// precedentsMeasure holds out the latest `--holdout` decisions a person made among numbered options
// (`precedents.HoldOut`) and asks the judge each one as the harness would (`prompts/decide.md`, the same
// precedents, read only from what was decided before it, and the rulings it cites), on `--provider`'s CLI and
// main model, with no tools (`MeasureDeny`), then reports how often it chose as the person did, beside how
// often the asker's own suggestion did. It changes nothing on GitHub.
func precedentsMeasure(cfg *config.Config, args *Args) int {
	set, missing := precedents.Load(cfg.Root, cfg.DecisionJudge.Precedents)
	if missing != "" {
		sayErr("precedents measure: " + missing)
		return 1
	}
	var provider *providers.Provider
	for _, p := range cfg.Pool.Ordered() {
		if (args.Provider == "" && p.CLI == "claude") || p.ID == args.Provider {
			provider = p
			break
		}
	}
	if provider == nil {
		sayErr(fmt.Sprintf("precedents measure: no subscription %q", args.Provider))
		return 2
	}
	held := precedents.HoldOut(set, args.Holdout)
	if len(held) == 0 {
		sayErr("precedents measure: no decision a person made among numbered options to hold out")
		return 1
	}
	backend := runner.GetRunner(cfg, provider, nil)
	scratch, err := os.MkdirTemp("", "harness-measure-")
	herr.Must(err)
	defer os.RemoveAll(scratch)
	trials := make([]*precedents.Trial, len(held))
	jobs := make(chan int)
	var wg sync.WaitGroup
	for w := 0; w < max(1, MeasureJobs); w++ {
		wg.Add(1)
		go func() {
			defer wg.Done()
			for i := range jobs {
				trials[i] = measureOne(cfg, set, held[i], backend, provider, filepath.Join(scratch, strconv.Itoa(i)))
				say(fmt.Sprintf("%d/%d %s: %s", i+1, len(held), held[i].ID(), trials[i].Line()))
			}
		}()
	}
	for i := range held {
		jobs <- i
	}
	close(jobs)
	wg.Wait()
	report := precedents.Report(set, trials, fmt.Sprintf("`%s` (its main model, tier %s)", provider.ID, provider.Tier),
		clock.ISO(clockNow()))
	if args.Out != "" {
		path := args.Out
		if !filepath.IsAbs(path) {
			path = filepath.Join(cfg.Root, path)
		}
		herr.Must(os.WriteFile(path, []byte(report), 0o666))
		say("report written to " + args.Out)
	} else {
		say(report)
	}
	return 0
}

// measureOne asks the judge one held-out decision. A goroutine recovers its own panics: a call that raises is
// a trial that failed, not a measurement that stops.
func measureOne(cfg *config.Config, set *precedents.Set, d *precedents.Decision, backend runner.Runner,
	provider *providers.Provider, dir string) (trial *precedents.Trial) {
	trial = &precedents.Trial{Decision: d}
	defer func() {
		if r := recover(); r != nil {
			trial.Failed = fmt.Sprint(r)
		}
	}()
	herr.Must(os.MkdirAll(dir, 0o777))
	q := precedents.QuestionOf(d)
	before := func(p *precedents.Decision) bool {
		return p.AskedAt < d.AskedAt // only what had been decided when it was asked
	}
	picked := precedents.Pick(set, q, cfg.DecisionJudge.Read, before)
	trial.Read = len(picked)
	values := precedents.Values(cfg.Repo, q, picked, precedents.Rulings(cfg.Root, q.Text()),
		precedents.BaseRate(set, before))
	prompt, err := prompts.Render("decide", config.PromptsDir, values)
	herr.Must(err)
	empty := filepath.Join(dir, "cwd")
	herr.Must(os.MkdirAll(empty, 0o777))
	result := backend.Run(&runner.RunRequest{Role: "decide", Prompt: prompt + MeasureNote, Cwd: empty,
		DisallowedTools: MeasureDeny, MaxTurns: MeasureTurns, TimeoutS: MeasureMinutes * 60,
		Model: provider.Model, Effort: provider.Effort, Transcript: filepath.Join(dir, "decide.jsonl")})
	if !result.OK {
		trial.Failed = py.SliceTo(py.OrStr(result.Error, "the call failed"), 300)
		return trial
	}
	verdict := precedents.ParseVerdict(result.Text, len(d.Options))
	if verdict == nil {
		trial.Failed = "its answer held no decision"
		return trial
	}
	trial.Choice, trial.Why = verdict.Choice, verdict.Why
	for _, c := range precedents.CitedOf(verdict, picked) {
		trial.Cited = append(trial.Cited, c.Thread)
	}
	return trial
}

var clockNow = func() time.Time { return time.Now().UTC() }
