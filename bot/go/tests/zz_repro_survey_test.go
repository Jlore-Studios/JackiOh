package tests

import (
	"testing"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/fakes"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/plan"
)

// Repro: one item can start, the rest of the lanes stand spare, and the idle clock is empty (the sweep
// cleared it because something could start). After that item is claimed, does a survey follow?
func TestRepro_ASurveyFollowsWorkOnTheOtherLanes(t *testing.T) {
	ctx := spareNight(20, 6)
	ctx.GH.(*fakes.FakeGitHub).AddIssue(7, fakes.Issue{Labels: []string{config.LabelBuild}})
	look := plan.Peek_(ctx, false, nil, "auto")
	t.Logf("peek: work=%v idle=%v spare=%d reason=%s", look.Work, look.Idle, look.Spare, look.Reason)
	first := surveyClaim(ctx, "101")
	t.Logf("first: %v #%v on %v", first.Get("action"), first.Get("number"), first.Get("provider"))
	second := surveyClaim(ctx, "102")
	t.Logf("second: %v on %v (%v)", second.Get("action"), second.Get("provider"), second.Get("reason"))
	assertEqual(t, second.Get("action"), "suggest")
}

// Repro: nothing queued, lanes spare, clock empty: is the first sweep's peek already work?
func TestRepro_TheFirstIdleTickIsWork(t *testing.T) {
	ctx := spareNight(20, 6)
	look := plan.Peek_(ctx, false, nil, "auto")
	t.Logf("peek: work=%v idle=%v spare=%d reason=%s", look.Work, look.Idle, look.Spare, look.Reason)
	assertTrue(t, look.Work, "the first idle tick is work")
}
