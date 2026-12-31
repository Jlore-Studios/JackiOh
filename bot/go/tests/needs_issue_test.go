package tests

// #10499: "Night bot needs new work" (internal/dashboard/needs.go), one issue for the hard and the medium
// work the night bot is short of: the status loop opens it once a survey runs on a lane that wants work,
// keeps its counts, closes it once there is enough, and reopens the same one the next time.

import (
	"strings"
	"testing"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/dashboard"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/fakes"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/testsupport"
)

// needsNight is the bot with room for `lanes` runs on GitHub's runners and `machine` on its own, `minutes`
// into the night. With no room no lane may start, so none wants work.
func needsNight(gh *fakes.FakeGitHub, minutes, lanes, machine int) *hctx.Context {
	cfg := testsupport.MakeConfig(testsupport.Config{Env: crossAll, Machine: []string{"muse"}})
	return testsupport.MakeCtx(gh, testsupport.Ctx{Cfg: testsupport.WithLanes(cfg, lanes, machine),
		At: testsupport.Night.Add(time.Duration(minutes) * time.Minute)})
}

func needsTick(gh *fakes.FakeGitHub, minutes, lanes, machine int) string {
	return dashboardUpdateStats(needsNight(gh, minutes, lanes, machine), false)
}

// needsSurvey starts a survey on `provider`, or ends the one running ("").
func needsSurvey(gh *fakes.FakeGitHub, provider string) {
	gh.Runs.Set("9", pyjson.New("status", "in_progress"))
	flowUpdate(needsNight(gh, 0, 0, 0), func(s *pyjson.Object) {
		running := pyjson.New()
		if provider != "" {
			running.Set("1", pyjson.New("provider", provider, "run_id", "9", "area", "client"))
		}
		s.Set("suggest", pyjson.New("running", running))
	}, "survey")
}

func needsIssues(gh *fakes.FakeGitHub) []*pyjson.Object {
	var found []*pyjson.Object
	for _, issue := range gh.ListIssues("", "all", 300, "") {
		if pyjson.Equal(issue.Get("title"), dashboard.NeedsTitle) {
			found = append(found, issue)
		}
	}
	return found
}

// theNeeds is the one needs issue, checked to be in `state`.
func theNeeds(t *testing.T, gh *fakes.FakeGitHub, state string) *pyjson.Object {
	t.Helper()
	found := needsIssues(gh)
	if len(found) != 1 {
		t.Fatalf("%d needs issues, want one", len(found))
	}
	assertEqual(t, found[0].Str("state"), state)
	return found[0]
}

func statusBody(gh *fakes.FakeGitHub) string {
	return gh.Threads.Get(dashboardOpened(gh)[0]).Str("body")
}

func TestNeeds_OneIssueOpensForHardAndMediumOnceASurveyRuns(t *testing.T) {
	gh := fakes.NewFakeGitHub()
	// Lanes want work, but the bot makes no suggestion yet: #148 alone says so, in its two lines.
	needsTick(gh, 0, 2, 2)
	assertEqual(t, len(needsIssues(gh)), 0)
	assertIn(t, "NIGHT-BOT NEEDS MORE HARD WORK: queue 2 more issues", statusBody(gh))
	assertIn(t, "NIGHT-BOT NEEDS MORE MEDIUM WORK: queue 2 more issues", statusBody(gh))

	needsSurvey(gh, "muse")
	gh.Runs.Set("9", pyjson.New("status", "completed")) // its run died, so nothing is being suggested
	needsTick(gh, 1, 2, 2)
	assertEqual(t, len(needsIssues(gh)), 0)
	needsSurvey(gh, "muse") // on one of Muse's two lanes, which still wants an issue
	assertIn(t, "the work it needs", needsTick(gh, 2, 2, 2))
	issue := theNeeds(t, gh, "open")
	number := issue.Int("number")
	assertIn(t, "It could take **2 hard and 2 medium issues** now.", issue.Str("body"))
	assertIn(t, "- 🔴 **Hard**: 2 issues labeled `bot:build` and `difficulty:hard`", issue.Str("body"))
	assertIn(t, "- 🟡 **Medium**: 2 issues labeled `bot:build` and `difficulty:medium`", issue.Str("body"))
	// `tracking` keeps every bot from taking it as work.
	assertEqual(t, gh.LabelNames(number), map[string]bool{"night bot": true, config.LabelTracking: true})
	// #148 collapses its two lines into one that links it.
	body := statusBody(gh)
	assertIn(t, "NIGHT-BOT NEEDS NEW WORK: 2 hard and 2 medium issues (#", body)
	assertNotIn(t, "NEEDS MORE HARD WORK", body)
	assertNotIn(t, "NEEDS MORE MEDIUM WORK", body)

	// The same counts write nothing; other ones rewrite it in place.
	assertNotIn(t, "the work it needs", needsTick(gh, 4, 2, 2))
	assertIn(t, "; rewrote #", needsTick(gh, 6, 1, 2))
	assertIn(t, "**1 hard and 2 medium issues**", theNeeds(t, gh, "open").Str("body"))
	// It stays open after the survey ends while lanes still want work.
	needsSurvey(gh, "")
	needsTick(gh, 8, 1, 0)
	assertIn(t, "It could take **1 hard issue** now.", theNeeds(t, gh, "open").Str("body"))
}

func TestNeeds_ItClosesOnceThereIsEnoughWorkAndTheSameOneReopens(t *testing.T) {
	gh := fakes.NewFakeGitHub()
	needsSurvey(gh, "muse")
	needsTick(gh, 0, 2, 2)
	number := theNeeds(t, gh, "open").Int("number")
	needsSurvey(gh, "")
	// A gap in the need shorter than `EnoughFor` closes nothing, and starts over with the next need.
	needsTick(gh, 10, 0, 0)
	needsTick(gh, 38, 0, 0)
	needsTick(gh, 39, 1, 0)
	needsTick(gh, 41, 0, 0)
	needsTick(gh, 70, 0, 0)
	theNeeds(t, gh, "open")
	assertIn(t, "; closed #", needsTick(gh, 71, 0, 0))
	closed := theNeeds(t, gh, "closed")
	assertEqual(t, closed.Str("state_reason"), "completed")
	assertIn(t, "has enough work", closed.Str("body"))
	assertIn(t, dashboard.NeedsNone, statusBody(gh))

	needsTick(gh, 80, 2, 2) // short again, with no survey yet
	theNeeds(t, gh, "closed")
	needsSurvey(gh, "claude-3")
	needsTick(gh, 82, 2, 2)
	assertEqual(t, theNeeds(t, gh, "open").Int("number"), number)
}

func TestNeeds_OneAPersonClosesStaysClosedUntilThereWasEnoughWork(t *testing.T) {
	gh := fakes.NewFakeGitHub()
	needsSurvey(gh, "muse")
	needsTick(gh, 0, 2, 2)
	number := theNeeds(t, gh, "open").Int("number")
	gh.UpdateIssue(number, pyjson.New("state", "closed"))
	needsTick(gh, 2, 2, 2)
	needsTick(gh, 60, 2, 2)
	theNeeds(t, gh, "closed")
	assertIn(t, "NIGHT-BOT NEEDS MORE HARD WORK", statusBody(gh)) // no link to a closed issue
	needsSurvey(gh, "")
	needsTick(gh, 62, 0, 0)
	needsTick(gh, 92, 0, 0)
	needsSurvey(gh, "muse")
	needsTick(gh, 94, 2, 2)
	assertEqual(t, theNeeds(t, gh, "open").Int("number"), number)
}

func TestNeeds_ALostRecordAdoptsItAndAFailedCallCostsNoRewrite(t *testing.T) {
	gh := fakes.NewFakeGitHub()
	needsSurvey(gh, "muse")
	needsTick(gh, 0, 2, 2)
	number := theNeeds(t, gh, "open").Int("number")
	flowUpdate(needsNight(gh, 0, 0, 0), func(s *pyjson.Object) { s.Delete(dashboard.NeedsKey) }, "lost")
	needsTick(gh, 2, 2, 2)
	assertEqual(t, theNeeds(t, gh, "open").Int("number"), number)

	gh.Patch.GetIssue = func(n int) *pyjson.Object {
		if n == number {
			panic(dashboardGitHubError("down", 502))
		}
		return gh.Own().GetIssue(n)
	}
	note := needsTick(gh, 4, 1, 2)
	assertTrue(t, strings.HasPrefix(note, "rewrote #"), note)
	assertIn(t, "; the needs issue failed (502)", note)
	theNeeds(t, gh, "open")
}

// Only the status loop keeps it: bot-commands.yml's rewrite after a sweep opens nothing, so two rewrites at
// once never open two. A halted bot opens nothing either.
func TestNeeds_NothingButTheLoopOpensItAndNotWhileHalted(t *testing.T) {
	gh := fakes.NewFakeGitHub()
	needsSurvey(gh, "muse")
	dashboardUpdate(needsNight(gh, 0, 2, 2))
	assertEqual(t, len(needsIssues(gh)), 0)
	flowUpdate(needsNight(gh, 0, 0, 0), func(s *pyjson.Object) {
		s.Set("halted", true)
	}, "halt")
	needsTick(gh, 2, 2, 2)
	assertEqual(t, len(needsIssues(gh)), 0)
}
