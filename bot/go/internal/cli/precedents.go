package cli

// `harness precedents`: the decision judge's precedents (#8630, `internal/precedents`). `collect` reads every
// question the bots asked and how it ended from GitHub into the committed file the judge reads
// (`decision_judge.precedents`); `measure` holds out the latest decisions a person made and reports how
// often the judge, reading only what came before each, chose as they did.

import (
	"fmt"
	"sort"
	"strings"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/precedents"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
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

func precedentsMeasure(cfg *config.Config, args *Args) int {
	sayErr("precedents measure: not built yet")
	return 1
}
