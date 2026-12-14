package work

import (
	"testing"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/gates"
)

// #148: a gate out of time is left to CI, never read as red; a real failure still is.
func TestChecksOutcomeLeavesAGateOutOfTimeToCI(t *testing.T) {
	cases := []struct {
		results []*gates.GateResult
		want    string
	}{
		{[]*gates.GateResult{{Name: "fmt", OK: true}, {Name: "cargo tests", Inconclusive: true, LeftToCI: true}},
			"green; left to CI: cargo tests"},
		{[]*gates.GateResult{{Name: "clippy"}, {Name: "cargo tests", Inconclusive: true}},
			"red: clippy; left to CI: cargo tests"},
		{[]*gates.GateResult{{Name: "web", PreExisting: true}}, "red: web (red on main too)"},
		{[]*gates.GateResult{{Name: "web", Skipped: "not touched"}, {Name: "fmt", OK: true, Seconds: 30}}, "green"},
	}
	for _, c := range cases {
		if got, _ := ChecksOutcome(c.results); got != c.want {
			t.Errorf("ChecksOutcome = %q, want %q", got, c.want)
		}
	}
	if _, took := ChecksOutcome([]*gates.GateResult{{Seconds: 60}, {Seconds: 30, Inconclusive: true}}); took != 90 {
		t.Errorf("took %v seconds, want 90 (every gate's time, the ones left to CI included)", took)
	}
}
