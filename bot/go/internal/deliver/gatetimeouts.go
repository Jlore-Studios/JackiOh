package deliver

// A check that keeps running out of time gets one issue for a person (#6045).
//
// A check that runs out of time is inconclusive and blocks nothing (`gates`), so each delivery
// counts it instead: the state file keeps whether each check ran out of time in each of its last
// `gates.TimeoutWindow` builds (`gates.NoteTimeouts`), and once that is most of them
// (`gates.TimeoutMost`) this opens one `human` issue naming the check, its limit and what last did
// not fit. The record keeps the issue's number while the check stays over that line, so no second
// one opens; back under it, a later relapse asks again: on that issue while it is still open, else on a
// new one (#6696).

import (
	"fmt"
	"strings"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/gates"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

// GateTimeoutLabels are the labels of the issue: people's, like the bot's other asks.
var GateTimeoutLabels = []string{"night bot", config.LabelHuman}

// gateTimeouts counts this run's checks and asks a person about each that has now run out of time
// in most of its last builds. A run that ran no check counts nothing.
func (x *Deliverer) gateTimeouts() {
	var results []*gates.GateResult
	for _, g := range objList(x.Result.Get("gates")) {
		results = append(results, gates.FromDict(g))
	}
	if len(results) == 0 {
		return
	}
	var due []string
	x.Ctx.Store.Update(func(s *pyjson.Object) any {
		due = gates.NoteTimeouts(s, results)
		return nil
	}, "gate timeouts")
	for _, name := range due {
		x.askAboutGate(name, results)
	}
}

func (x *Deliverer) askAboutGate(name string, results []*gates.GateResult) {
	timedOut, builds := gates.TimedOutIn(x.Ctx.Store.Load(), name)
	limit := "its time"
	for _, g := range x.Cfg.Gates {
		if g.Name == name {
			limit = fmt.Sprintf("its %d minutes (`timeout_minutes`)", g.TimeoutMinutes)
		}
	}
	last := ""
	for _, r := range results {
		if r.Name == name && len(r.Unfit) > 0 {
			last = fmt.Sprintf(" In the last one (%s) these did not fit: %s.", x.link(), strings.Join(r.Unfit, ", "))
		}
	}
	title := fmt.Sprintf("Night bot: the `%s` check ran out of time in %d of its last %d builds", name, timedOut, builds)
	body := fmt.Sprintf("The bots' `%s` check ran past %s in %d of the last %d builds that ran it.%s\n\n", name, limit,
		timedOut, builds, last) +
		"A check that runs out of time is inconclusive: it blocks nothing and CI decides, so each such " +
		"build spent the check's whole time on a runner and learned nothing from it.\n\n" +
		"To fix it, a person (the bot cannot change `.harness/`, `.squishy/` or `.github/`):\n" +
		"- raises the check's `timeout_minutes` in `.harness/config.json` and `.squishy/config.json`, if the work is " +
		"what a build should wait for;\n" +
		"- or makes what it runs smaller: `scripts/ci-scope.sh` decides which groups of " +
		"`.github/ci/rust-test.toml` a change turns on, and the bots' build cache (`bot-cache.yml`) what is " +
		"already compiled.\n\n" +
		fmt.Sprintf("The bot opens this once. Should the check go back under %d of %d builds and then pass that line "+
			"again, it says so here while this is open, and opens a new issue only once this is closed.",
			gates.TimeoutMost, gates.TimeoutWindow)
	if number := x.openAsk(name); number != 0 {
		if _, ok := herr.Catch[*herr.GitHubError](func() {
			x.GH.CreateComment(number, fmt.Sprintf("The `%s` check is back over the line: it ran out of time in %d "+
				"of its last %d builds.%s", name, timedOut, builds, last))
		}); !ok {
			x.Ctx.Store.Update(func(s *pyjson.Object) any {
				gates.SetTimeoutIssue(s, name, number)
				return nil
			}, fmt.Sprintf("gate timeouts: #%d again", number))
			x.log(fmt.Sprintf("the `%s` check ran out of time in %d of its last %d builds: said so on #%d", name,
				timedOut, builds, number))
			return
		}
	}
	var issue *pyjson.Object
	if exc, ok := herr.Catch[*herr.GitHubError](func() {
		issue = x.GH.CreateIssue(title, body, GateTimeoutLabels)
	}); ok {
		x.log(fmt.Sprintf("could not open an issue about the `%s` check: %s", name, exc.Error()))
		return
	}
	number := py.MustInt(py.Or(issue.Get("number"), 0))
	if number == 0 {
		return
	}
	x.Ctx.Store.Update(func(s *pyjson.Object) any {
		gates.SetTimeoutIssue(s, name, number)
		return nil
	}, fmt.Sprintf("gate timeouts: #%d", number))
	x.log(fmt.Sprintf("the `%s` check ran out of time in %d of its last %d builds: opened #%d", name, timedOut, builds, number))
}

// openAsk is the issue that last asked about check `name`, while it is still open, or 0.
func (x *Deliverer) openAsk(name string) int {
	number := gates.AskedIssue(x.Ctx.Store.Load(), name)
	if number == 0 {
		return 0
	}
	open := false
	herr.Catch[*herr.GitHubError](func() { open = x.GH.GetIssue(number).Str("state") == "open" })
	if !open {
		return 0
	}
	return number
}
