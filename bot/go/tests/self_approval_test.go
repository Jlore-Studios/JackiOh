package tests

// #8157: a subscription with `self_approval: false` (the four committed Muse ones) does not ship a build
// on its own family's medium approval: its own reviewer's approval is a finding round, and the change goes
// to a final audit by another family. Plans run at `plan_effort` where a subscription sets one.

import (
	"fmt"
	"strconv"
	"testing"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/fakes"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/providers"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/reviewrule"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/runner"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/testsupport"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/work"
)

// selfApprovalOff makes the tests' Muse a subscription whose own family's approval ships nothing.
func selfApprovalOff(t *testing.T) {
	t.Helper()
	patch(t, &testsupport.MachineMuse, pyjson.DeepCopy(testsupport.MachineMuse).(*pyjson.Object).Set("self_approval", false))
}

func TestSelfApproval_AMuseBuildItsOwnReviewerApprovedGoesToAnotherFamilysAudit(t *testing.T) {
	selfApprovalOff(t)
	h := newFlowHarness(t, flowHarnessOpts{Env: crossAll, Machine: testsupport.Machine, At: testsupport.Day})
	h.gh.AddIssue(12, fakes.Issue{Title: "Make the rules v2", Labels: []string{config.LabelBuild}})
	r := workFake(map[string]runner.Handler{"build": crossTimedBuilder(map[string]string{"src/game.txt": "rules v2\n"}),
		"review": workReviewer(workApprove)})
	planned, result := h.night(r)
	assertEqual(t, []any{planned.Get("provider"), result.Get("status")}, []any{"muse", "approved"})
	pr := crossPullOf(t, h.gh, "bot/issue-12")
	assertEqual(t, h.gh.AutoMerge, map[string]string{})
	assertEqual(t, h.gh.LabelNames(pr), setOf(config.LabelPR, config.LabelCross, "difficulty:medium"))
	record := crossObj(t, h.ctx.Store.Load(), "items", strconv.Itoa(pr))
	assertTrue(t, !record.Has("cleared"), "a Muse approval of a Muse build clears nothing")
	assertEqual(t, dig(t, record, "votes", "approvals"), []any{"muse"})
	assertIn(t, "`muse` (medium) approved it, so it waits for", lastOf(t, h.gh.BotComments(12)))

	crossNextRun(h, "778")
	planned, review := h.night(workFake(map[string]runner.Handler{"review": workReviewer(workApprove)}))
	assertEqual(t, planned.Get("action"), "review")
	assertTrue(t, planned.Get("provider") != "muse", "the final audit is another family's")
	assertEqual(t, review.Get("verdict"), "approve")
	assertIn(t, fmt.Sprintf("PR_%d", pr), h.gh.AutoMerge)
	cleared := crossObj(t, h.ctx.Store.Load(), "items", strconv.Itoa(pr), "cleared")
	assertEqual(t, cleared.Get("built_by"), "muse")
	assertTrue(t, dig(t, cleared, "approver", "family") != "muse", "another family's approval shipped it")
}

func TestSelfApproval_TheRuleCountsOnlyWhatTheBuildersSubscriptionAllows(t *testing.T) {
	votes := pyjson.New("sha", "abc", "builder", "muse", "built_by", "muse-1", "approvals", []any{"muse"},
		"rejections", []any{}, "tiers", pyjson.New("muse", "medium"),
		"reviews", []any{pyjson.New("family", "muse", "tier", "medium", "provider", "muse-2")})
	tier := func(string) string { return "medium" }
	off := func(id string) bool { return id != "muse-1" }
	assertEqual(t, reviewrule.CountedFor(votes, tier, off), []string{})
	assertEqual(t, reviewrule.Counted(votes, tier), []string{"medium"}) // no gate: as before
	votes.Set("reviews", []any{pyjson.New("family", "claude", "tier", "medium", "provider", "claude-1"),
		pyjson.New("family", "muse", "tier", "strong", "provider", "muse-3")})
	assertEqual(t, reviewrule.CountedFor(votes, tier, off), []string{"medium", "strong"})
	assertTrue(t, !reviewrule.SelfApproval("", "muse", "medium"), "a head no bot run built has no builder family")
}

func TestSelfApproval_TheCommittedMuseSubscriptionsTurnItOff(t *testing.T) {
	pool := providers.Parse(providersLoad(testsupport.Root + "/" + providers.ProvidersPath))
	for _, p := range pool.Ordered() {
		switch p.CLI {
		case "muse":
			assertTrue(t, !p.SelfApproval && !pool.SelfApproves(p.ID), p.ID+" lets its own family ship it")
		case "claude":
			assertTrue(t, p.SelfApproval, p.ID+" turned self_approval off")
			assertEqual(t, p.PlanEffort, "high")
		}
	}
	assertTrue(t, pool.SelfApproves(""), "a head no bot run built")
}

func TestSelfApproval_APlanRunsAtItsSubscriptionsPlanEffort(t *testing.T) {
	provider := &providers.Provider{ID: "c", PlanEffort: "high", BuildEffort: "high", FixEffort: "high"}
	seat := &providers.Seat{Effort: "xhigh"}
	assertEqual(t, work.RoleEffort(provider, seat, "plan"), "high")
	assertEqual(t, work.RoleEffort(provider, seat, "suggest"), "xhigh") // surveys and the judge keep the seat's
	assertEqual(t, work.RoleEffort(&providers.Provider{ID: "d"}, seat, "plan"), "xhigh")
}
