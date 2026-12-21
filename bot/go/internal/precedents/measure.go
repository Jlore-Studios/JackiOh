package precedents

// The judge's agreement with what people chose, on held-out past decisions (`harness precedents measure`).

import (
	"fmt"
	"strings"
)

// HoldOut is the latest `n` decisions a person made among two or more numbered options, oldest first: what
// the measurement holds the judge to. Each is judged reading only the precedents decided before it.
func HoldOut(set *Set, n int) []*Decision {
	set.Sort()
	var chosen []*Decision
	for _, d := range set.Decisions {
		if d.Structured() && PersonChose(d.Outcome) && d.Option > 0 {
			chosen = append(chosen, d)
		}
	}
	if n > 0 && len(chosen) > n {
		chosen = chosen[len(chosen)-n:]
	}
	return chosen
}

// QuestionOf is a past decision's question as the judge reads it, without how it ended.
func QuestionOf(d *Decision) *Question {
	return &Question{Number: d.Thread, Title: d.Title, Kind: d.Kind, Problem: d.Problem, Question: d.Question,
		Options: d.Options, Suggestion: d.Suggestion, Why: d.Why}
}

// Trial is the judge's answer to one held-out decision: its choice (0: it left it to a person), why, the
// threads it cited, how many precedents it read, and why it gave no answer when it failed.
type Trial struct {
	Decision *Decision
	Choice   int
	Why      string
	Cited    []int
	Read     int
	Failed   string
}

// Agrees is: the judge chose what the person chose.
func (t *Trial) Agrees() bool { return t.Failed == "" && t.Choice == t.Decision.Option }

func (t *Trial) Line() string {
	switch {
	case t.Failed != "":
		return "failed: " + t.Failed
	case t.Choice == 0:
		return fmt.Sprintf("left to a person (the person chose %d)", t.Decision.Option)
	}
	return fmt.Sprintf("chose %d, the person %d, the asker suggested %d", t.Choice, t.Decision.Option, t.Decision.Suggestion)
}

func percent(k, n int) string {
	if n == 0 {
		return "n/a"
	}
	return fmt.Sprintf("%d of %d (%.0f%%)", k, n, 100*float64(k)/float64(n))
}

// Report is the measurement as Markdown: the agreement rate, the asker's suggestion beside it as the baseline,
// how the judge's misses fell, and each trial.
func Report(set *Set, trials []*Trial, judgedBy, at string) string {
	answered, agree, suggestion, left, failed, bothMiss := 0, 0, 0, 0, 0, 0
	for _, t := range trials {
		if t.Decision.Suggestion == t.Decision.Option {
			suggestion++
		}
		switch {
		case t.Failed != "":
			failed++
			continue
		case t.Choice == 0:
			left++
		}
		answered++
		if t.Agrees() {
			agree++
		} else if t.Decision.Suggestion != t.Decision.Option {
			bothMiss++
		}
	}
	counts := set.Counts()
	lines := []string{
		"# The decision judge's agreement with people's past decisions",
		"",
		fmt.Sprintf("Measured %s by `harness precedents measure`, judged by %s, on the precedents collected %s "+
			"from `%s` (%d questions: %s).", at, judgedBy, set.CollectedAt, set.Repo, len(set.Decisions),
			countsText(counts)),
		"",
		"## Result",
		"",
		fmt.Sprintf("- **The judge agreed with the person on %s** of the held-out decisions it answered (a "+
			"choice of 0, leaving it to a person, counts as a disagreement).", percent(agree, answered)),
		fmt.Sprintf("- Over all %d held out, counting a failed call as a disagreement: %s.", len(trials),
			percent(agree, len(trials))),
		fmt.Sprintf("- **Baseline: the asker's own suggestion** matched the person on %s.",
			percent(suggestion, len(trials))),
		fmt.Sprintf("- The judge left %d to a person and failed to answer %d; on %d the person chose an option "+
			"the asker had not suggested and the judge missed it too.", left, failed, bothMiss),
		"",
		"## Method",
		"",
		"The held-out set is the latest decisions where a person chose one of two or more numbered options (a reply " +
			"or a command naming its number; an answer in their own words names no option and is left out, as is " +
			"a default taken at the deadline, which nobody chose). Each is asked exactly as a run would ask the " +
			"judge (`bot/prompts/decide.md`), reading only the precedents decided before it was asked (by " +
			"`asked_at`), never its own outcome, and the rulings it cites. The judge reads the repository as it " +
			"is now, not as it was when the question was asked.",
		"",
		"## Each decision",
		"",
		"| Decision | Options | Suggested | Person | Judge | Agrees | Cited |",
		"|---|---|---|---|---|---|---|",
	}
	for _, t := range trials {
		d := t.Decision
		judge := fmt.Sprintf("%d", t.Choice)
		if t.Failed != "" {
			judge = "failed"
		}
		agrees := "no"
		if t.Agrees() {
			agrees = "yes"
		}
		var cited []string
		for _, n := range t.Cited {
			cited = append(cited, fmt.Sprintf("#%d", n))
		}
		lines = append(lines, fmt.Sprintf("| [#%d](%s) %s | %d | %d | %d | %s | %s | %s |", d.Thread, d.URL,
			py10(d.AskedAt), len(d.Options), d.Suggestion, d.Option, judge, agrees, strings.Join(cited, " ")))
	}
	var misses []string
	for _, t := range trials {
		if !t.Agrees() {
			why := t.Why
			if t.Failed != "" {
				why = "failed: " + t.Failed
			}
			misses = append(misses, fmt.Sprintf("- #%d (%s): the person chose %d, the judge %d. %s", t.Decision.Thread,
				py10(t.Decision.AskedAt), t.Decision.Option, t.Choice, oneLine(why)))
		}
	}
	if len(misses) > 0 {
		lines = append(append(lines, "", "## Where it disagreed, and its reason", ""), misses...)
	}
	return strings.Join(lines, "\n") + "\n"
}

func py10(at string) string {
	if len(at) >= 10 {
		return at[:10]
	}
	return at
}

func countsText(counts map[string]int) string {
	order := []string{Answered, Command, Default, Judged, Overruled, Open}
	var parts []string
	for _, k := range order {
		if counts[k] > 0 {
			parts = append(parts, fmt.Sprintf("%d %s", counts[k], k))
		}
	}
	parts = append(parts, fmt.Sprintf("%d with numbered options, of which a person chose one by number in %d and "+
		"answered in their own words in %d", counts["structured"], counts["person_chose_an_option"],
		counts["person_wrote_their_own"]))
	return strings.Join(parts, ", ")
}
