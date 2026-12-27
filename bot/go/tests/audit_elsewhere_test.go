// Who audits a risky change (#8695): the merge rule takes the builder's own subscription's approval only when no
// other set-up one can give a strong review (`deliver.audited`), so the planner sends the audit there only then.
package tests

import (
	"slices"
	"strconv"
	"testing"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/fakes"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/queue"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/testsupport"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/waiting"
)

// auditFreeOnly leaves only `ids` of the Claude accounts free: the others refused a call for an hour.
func auditFreeOnly(ctx *hctx.Context, ids ...string) {
	flowUpdate(ctx, func(s *pyjson.Object) {
		for _, p := range ctx.Cfg.Pool.Ordered() {
			if p.CLI != "claude" {
				continue
			}
			entry := pyjson.New()
			if !slices.Contains(ids, p.ID) {
				entry.Set("refused_until", clock.ISO(ctx.Now().Add(time.Hour)))
			}
			s.Obj("providers").Set(p.ID, entry)
		}
	})
}

func auditRow(t *testing.T, ctx *hctx.Context, gh *fakes.FakeGitHub, number int) *waiting.Row {
	t.Helper()
	return waitingRow(t, waiting.Explain(ctx, ctx.Store.Load(), pyjson.New(), gh.ListIssues("", "open", 300, ""), ""), number)
}

func auditOther(builtBy string) string {
	if builtBy == "claude-6" {
		return "claude-8"
	}
	return "claude-6"
}

// The first audit already waits: no run goes to the builder's subscription while it is the only one free, forced
// or not, the status issue says so, and the next plan sends the audit once another is free.
func TestAuditElsewhere_ItWaitsWhileOnlyTheBuildersSubscriptionIsFree(t *testing.T) {
	h, number, said := mergegateBuild(t, nil, map[string]any{"scripts/promote-staging.sh": "echo deploy\n"})
	mergegateWaits(t, h, number, said)
	builtBy := crossStr(t, h.ctx.Store.Load(), "items", strconv.Itoa(number), "votes", "built_by")
	other := auditOther(builtBy)
	auditFreeOnly(h.ctx, builtBy)
	crossNextRun(h, "778")
	assertEqual(t, flowMake(h.ctx).Get("action"), "none")
	assertEqual(t, flowMake(h.ctx, flowPlanArgs{Item: &number, Force: true}).Get("action"), "none")
	row := auditRow(t, h.ctx, h.gh, number)
	assertTrue(t, row.Starts == nil, "it starts")
	assertNotIn(t, builtBy, row.Able)
	assertIn(t, other, row.Able)
	assertEqual(t, row.TierWhy, "its final audit")
	assertIn(t, "on a subscription other than `"+builtBy+"`, which built it", row.Waiting)
	assertNotIn(t, "`"+builtBy+"` free", row.Waiting)

	auditFreeOnly(h.ctx, builtBy, other)
	assertEqual(t, auditRow(t, h.ctx, h.gh, number).Starts.Provider.ID, other)
	planned, _ := h.night(workFake(map[string]any{"review": workReviewer(workApprove)}))
	assertEqual(t, []any{planned.Get("action"), planned.Get("number"), planned.Get("provider")},
		[]any{"review", number, other})
	assertIn(t, h.gh.GetPull(number).Str("node_id"), h.gh.AutoMerge)
}

// With every other strong subscription switched off, the builder's own audits it, and its approval merges it.
func TestAuditElsewhere_TheBuildersSubscriptionTakesItWhenNoOtherIsSetUp(t *testing.T) {
	h, number, said := mergegateBuild(t, nil, map[string]any{"scripts/promote-staging.sh": "echo deploy\n"})
	mergegateWaits(t, h, number, said)
	builtBy := crossStr(t, h.ctx.Store.Load(), "items", strconv.Itoa(number), "votes", "built_by")
	for _, p := range h.ctx.Cfg.Pool.Ordered() {
		p.Enabled = p.ID == builtBy || p.Tier != "strong"
	}
	crossNextRun(h, "778")
	assertEqual(t, auditRow(t, h.ctx, h.gh, number).Starts.Provider.ID, builtBy)
	planned, _ := h.night(workFake(map[string]any{"review": workReviewer(workApprove)}))
	assertEqual(t, []any{planned.Get("action"), planned.Get("provider")}, []any{"review", builtBy})
	assertIn(t, h.gh.GetPull(number).Str("node_id"), h.gh.AutoMerge)
}

// auditRecord is a bot pull request #20 of claude-4's, waiting for a review run, with `fields` in its record.
func auditRecord(fields *pyjson.Object, reviewedBy ...string) (*fakes.FakeGitHub, *hctx.Context) {
	gh := fakes.NewFakeGitHub()
	ctx := testsupport.MakeCtx(gh, testsupport.Ctx{Cfg: testsupport.MakeConfig(testsupport.Config{Env: crossAll})})
	gh.AddIssue(12, fakes.Issue{Labels: []string{config.LabelPROpen}})
	gh.AddPull(20, "bot/issue-12", fakes.Pull{Body: "Closes #12", Labels: []string{config.LabelPR, config.LabelCross}})
	reviews, approvals := []any{}, []any{}
	for i, by := range reviewedBy {
		approvals = []any{"claude"}
		reviews = append(reviews, pyjson.New("family", "claude", "tier", "strong", "provider", by, "run", strconv.Itoa(100+i)))
	}
	record := pyjson.New("issue", 12, "votes", pyjson.New("sha", "abc", "builder", "claude", "built_by", "claude-4",
		"approvals", approvals, "rejections", []any{}, "tiers", pyjson.New(), "reviews", reviews))
	record.Update(fields)
	flowUpdateItem(ctx, 20, record)
	return gh, ctx
}

// A record from before `queue.AuditKey` names no waiting audit: the builder's own strong reviews of the head,
// with a strong review still asked for, say it.
func TestAuditElsewhere_ARecordWithNoMarkIsNotAuditedByItsBuilderAgain(t *testing.T) {
	strong := pyjson.New("review_floor", "strong")
	_, ctx := auditRecord(strong, "claude-4", "claude-4", "claude-4")
	auditFreeOnly(ctx, "claude-4")
	assertEqual(t, flowMake(ctx).Get("action"), "none")
	auditFreeOnly(ctx, "claude-4", "claude-6")
	planned := flowMake(ctx)
	assertEqual(t, []any{planned.Get("action"), planned.Get("number"), planned.Get("provider")},
		[]any{"review", 20, "claude-6"})
}

// Every other review run still goes to the builder's own subscription when it is the only one free: one with no
// audit to wait for, a strong one a person asked for, a head another subscription audited, and one whose mark is
// of an earlier head.
func TestAuditElsewhere_AnOrdinaryReviewStillGoesToTheBuildersSubscription(t *testing.T) {
	for name, c := range map[string]struct {
		fields *pyjson.Object
		by     []string
	}{
		"ordinary":              {pyjson.New(), nil},
		"a person's ask":        {pyjson.New("review_floor", "strong"), nil},
		"already audited":       {pyjson.New("review_floor", "strong", queue.AuditKey, "abc"), []string{"claude-4", "claude-6"}},
		"an earlier head's one": {pyjson.New(queue.AuditKey, "old"), nil},
	} {
		_, ctx := auditRecord(c.fields, c.by...)
		auditFreeOnly(ctx, "claude-4")
		planned := flowMake(ctx)
		if planned.Get("action") != "review" || planned.Get("provider") != "claude-4" {
			t.Errorf("%s: %v on %v, want a review on claude-4", name, planned.Get("action"), planned.Get("provider"))
		}
	}
}
