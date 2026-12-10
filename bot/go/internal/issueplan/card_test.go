package issueplan

import (
	"strings"
	"testing"
)

// A plan under the card's template (#6046): a delta to its issue, with no Goal where the issue's
// own text is the goal, and no Steps.
const card = `## Decisions

- The cap is read from ` + "`crates/engine/src/config.rs`" + `, never restated: rule 9.
- Tests pass when the cap is 10, so do not hard-code it.

## Files to touch

| Path | new or change | What |
|---|---|---|
| ` + "`crates/engine/src/config.rs`" + ` | change | the cap's constant |
| ` + "`crates/engine/tests/rules.rs`" + ` | change | its proving test |
| docs/new-note.md | new | why |

## Acceptance

- ` + "`r6046000_the_cap_holds`" + ` in ` + "`crates/engine/tests/rules.rs`" + `: ` + "`cargo test -p jackioh-engine r6046000`" + `

## Open questions

None.`

// A plan under the template before it, as the plans in open issues still stand: seven numbered
// sections in bold.
const older = `1. **Goal.** Make the cap a constant.
2. **Files to touch.**

| File | | |
|---|---|---|
| ` + "`crates/engine/src/config.rs`" + ` | change | the cap |
| ` + "`bot/README.md`" + ` | change | say so |

Do not touch ` + "`crates/ai/`" + `.
3. **Steps.**
   1. Tests for the cap first.
   2. Then the constant.
4. **Tests.** ` + "`cargo test -p jackioh-engine cap`" + `
5. **Done when.** The checks pass.
6. **Risks.** Replay: the cap is in the state hash.
7. **Open questions.** None.`

func TestACardYieldsItsFilesToTouch(t *testing.T) {
	want := []string{"crates/engine/src/config.rs", "crates/engine/tests/rules.rs", "docs/new-note.md"}
	if got := FilesToTouch(card); strings.Join(got, " ") != strings.Join(want, " ") {
		t.Errorf("FilesToTouch(card) = %q, want %q", got, want)
	}
}

// The heading stays exactly `Files to touch` (#6046): the plans in open issues use it, and under
// any other `FilesToTouch` finds nothing and `human.PlanNeeds` loses its route.
func TestAPlanUnderTheOlderTemplateStillYieldsItsFilesToTouch(t *testing.T) {
	want := []string{"crates/engine/src/config.rs", "bot/README.md"}
	if got := FilesToTouch(older); strings.Join(got, " ") != strings.Join(want, " ") {
		t.Errorf("FilesToTouch(older) = %q, want %q", got, want)
	}
	if got := FilesToTouch(strings.Replace(card, "## Files to touch", "## Files", 1)); len(got) != 0 {
		t.Errorf("a table under another heading yielded %q", got)
	}
}

func names(sections []Section) string {
	var out []string
	for _, s := range sections {
		out = append(out, s.Name)
	}
	return strings.Join(out, ",")
}

func TestSectionsCutAPlanAtItsHeadingsAndDropNothing(t *testing.T) {
	for _, c := range []struct{ plan, want string }{
		{card, "decisions,files to touch,acceptance,open questions"},
		{older, "goal,files to touch,steps,tests,done when,risks,open questions"},
		{"**Human required:** set the secret.\n\n## Goal\nNone.", ",goal"},
		{"Just do it, in my own words.", ""},
		// A sentence that begins with a section's name is no heading, a name alone on its line is.
		{"Tests pass when the checks do.\nGoals differ.\n1. Tests for the parser\nRisks\nnone", ",risks"},
	} {
		sections := Sections(c.plan)
		if got := names(sections); got != c.want {
			t.Errorf("Sections(%q) names = %q, want %q", c.plan, got, c.want)
		}
		whole := ""
		for _, s := range sections {
			whole += s.Text
		}
		if whole != c.plan {
			t.Errorf("Sections(%q) joined = %q", c.plan, whole)
		}
	}
	if IsPlan("Planned.") || IsPlan("") || !IsPlan(card) || !IsPlan(older) {
		t.Error("IsPlan: a one-line message is no plan, a card and an older plan are")
	}
}

func TestOnlyKeepsTheSectionsNamed(t *testing.T) {
	got := Only(card, Decisions, Files)
	for _, want := range []string{"## Decisions", "## Files to touch", "docs/new-note.md"} {
		if !strings.Contains(got, want) {
			t.Errorf("Only(card) lacks %q:\n%s", want, got)
		}
	}
	for _, gone := range []string{"## Acceptance", "r6046000_the_cap_holds", "Open questions"} {
		if strings.Contains(got, gone) {
			t.Errorf("Only(card) kept %q:\n%s", gone, got)
		}
	}
	got = Only(older, Goal, Files, Tests, Risks)
	for _, gone := range []string{"**Steps.**", "Then the constant", "**Done when.**", "**Open questions.**"} {
		if strings.Contains(got, gone) {
			t.Errorf("Only(older) kept %q:\n%s", gone, got)
		}
	}
	for _, want := range []string{"**Goal.**", "bot/README.md", "**Tests.**", "**Risks.** Replay"} {
		if !strings.Contains(got, want) {
			t.Errorf("Only(older) lacks %q:\n%s", want, got)
		}
	}
	// What stands before the first heading stays, and a plan with no heading stays whole.
	if got := Only("**Human required:** x\n\n## Goal\ng\n\n## Steps\ns", Goal); got != "**Human required:** x\n\n## Goal\ng" {
		t.Errorf("Only kept %q", got)
	}
	if free := "Just do it, in my own words."; Only(free, Goal) != free {
		t.Error("a plan with no heading was cut")
	}
}

func TestNarrowedAndDroppedCutOnlyAWholePlanSection(t *testing.T) {
	body := WithPlan("Make the cap a constant.", older, "`opus`", "run 7") + "\n---\nComment by @a:\n\nplease"
	narrowed := Narrowed(body, Goal, Files)
	for _, want := range []string{"Make the cap a constant.", Start, End, "## Plan", "_Written by `opus` (run 7)",
		"**Goal.**", "bot/README.md", SliceNote, "Comment by @a:"} {
		if !strings.Contains(narrowed, want) {
			t.Errorf("Narrowed lacks %q:\n%s", want, narrowed)
		}
	}
	if strings.Contains(narrowed, "Then the constant") || strings.Contains(narrowed, "**Risks.**") {
		t.Errorf("Narrowed kept a section it was not asked for:\n%s", narrowed)
	}
	if got := FilesToTouch(PlanOf(narrowed)); len(got) != 2 {
		t.Errorf("the narrowed plan's table reads %q", got)
	}
	if got := Narrowed(narrowed, Goal, Files); got != narrowed {
		t.Error("narrowing twice changed it")
	}
	dropped := Dropped(body)
	if strings.Contains(dropped, "Goal") || !strings.Contains(dropped, "Make the cap a constant.") ||
		!strings.Contains(dropped, "Comment by @a:") {
		t.Errorf("Dropped = %q", dropped)
	}
	if In(body) != older {
		t.Errorf("In = %q", In(body))
	}
	// A description cut short of its end marker is left alone: what follows could not be told from it.
	cut := body[:strings.Index(body, End)]
	if Narrowed(cut, Goal) != cut || Dropped(cut) != cut || In(cut) != "" {
		t.Error("a Plan section with no end marker was cut")
	}
	if plain := "No plan here."; Narrowed(plain, Goal) != plain || Dropped(plain) != plain || In(plain) != "" {
		t.Error("a body with no plan changed")
	}
}
