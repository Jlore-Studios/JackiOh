package config

import (
	"strings"
	"testing"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

// `call_timeout_minutes` is one number, or a number per call beside a `default` (#6086).
func TestCallTimeoutsTakeOneNumberOrOnePerCall(t *testing.T) {
	fallback, named := callTimeouts(150)
	if fallback != 150 || len(named) != 0 {
		t.Errorf("callTimeouts(150) = %d, %v", fallback, named)
	}
	fallback, named = callTimeouts(pyjson.New("default", 150, "plan", 45, "split", 90))
	if fallback != 150 || len(named) != 2 || named["plan"] != 45 || named["split"] != 90 {
		t.Errorf("callTimeouts(per call) = %d, %v", fallback, named)
	}
	c := &Config{CallTimeoutMinutes: fallback, CallTimeouts: named}
	for call, want := range map[string]int{"plan": 45, "split": 90, "build": 150, "fix": 150, "revise": 150,
		"review": 150, "suggest": 150, "judge": 150} {
		if got := c.CallTimeout(call); got != want {
			t.Errorf("CallTimeout(%s) = %d, want %d", call, got, want)
		}
	}
	// Every role may be named, and a split and a judge, which are no roles.
	for _, call := range append([]string{"judge", CallLimitSplit}, roles...) {
		if _, named := callTimeouts(pyjson.New("default", 150, call, 10)); named[call] != 10 {
			t.Errorf("callTimeouts names %s as %v", call, named)
		}
	}
}

func TestCallTimeoutsRefuseWhatTheyCannotRead(t *testing.T) {
	for want, raw := range map[string]any{
		"must be above 0":                 0,
		"missing default":                 pyjson.New("plan", 45),
		"unknown calls plans":             pyjson.New("default", 150, "plans", 45),
		"plan must be a whole number":     pyjson.New("default", 150, "plan", "45"),
		"build must be a whole number":    pyjson.New("default", 150, "build", 0),
		"default must be a whole number":  pyjson.New("default", -1),
		"review must be a whole number o": pyjson.New("default", 150, "review", 1.5),
	} {
		failed, ok := herr.Catch[*herr.ConfigError](func() { callTimeouts(raw) })
		if !ok {
			t.Errorf("callTimeouts(%v) raised nothing, want %q", raw, want)
		} else if !strings.Contains(failed.Error(), want) {
			t.Errorf("callTimeouts(%v) = %q, want %q", raw, failed.Error(), want)
		}
	}
}

func TestPlanAndBuildIsOffByDefault(t *testing.T) {
	if on, _ := optional.Get("plan_and_build").(bool); on {
		t.Error("plan_and_build is on by default: #6046 turns it on in a config, for a comparison")
	}
}

// #148: `rest_minutes` is optional, a whole number of at least 0.
func TestAGateReadsItsRestMinutes(t *testing.T) {
	base := func(extra ...any) *pyjson.Object {
		return pyjson.New(append([]any{"name", "cargo tests", "run", "cargo test {group}", "timeout_minutes", 15}, extra...)...)
	}
	if g := gate(base(), "gates[0]"); g.RestMinutes != nil {
		t.Errorf("no rest_minutes read as %d", *g.RestMinutes)
	}
	for _, minutes := range []int{0, 3} {
		if g := gate(base("rest_minutes", minutes), "gates[0]"); g.RestMinutes == nil || *g.RestMinutes != minutes {
			t.Errorf("rest_minutes %d read as %v", minutes, g.RestMinutes)
		}
	}
	for _, bad := range []any{-1, "3", 1.5} {
		failed, ok := herr.Catch[*herr.ConfigError](func() { gate(base("rest_minutes", bad), "gates[0]") })
		if !ok || !strings.Contains(failed.Error(), "rest_minutes must be a whole number") {
			t.Errorf("rest_minutes %v: %v", bad, failed)
		}
	}
}
