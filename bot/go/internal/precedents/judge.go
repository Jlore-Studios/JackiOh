package precedents

// What the decision judge reads (`prompts/decide.md`) and what it answers.

import (
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"strconv"
	"strings"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/prompts"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/verdicts"
)

// Count is how many precedents the judge reads by default (`decision_judge.precedents_read`).
var Count = 8

// WhyAsk is how long the judge is asked to keep its `why`; WhyChars is how much of it the harness keeps.
var (
	WhyAsk   = 400
	WhyChars = 600
)

// Question is the question a run stopped on, as the judge reads it.
type Question struct {
	Number     int
	Title      string
	Kind       string
	Problem    string
	Question   string
	Options    []Option
	Suggestion int
	Why        string
}

// Text is what its precedents are retrieved by.
func (q *Question) Text() string {
	d := &Decision{Title: q.Title, Problem: q.Problem, Question: q.Question, Options: q.Options}
	return d.Text()
}

// Brief is the question as the judge reads it: the problem, the question, the numbered options and the
// asker's suggestion.
func (q *Question) Brief() string {
	lines := []string{fmt.Sprintf("#%d (%s): %s", q.Number, q.Kind, q.Title), ""}
	if p := py.Strip(q.Problem); p != "" {
		lines = append(lines, p, "")
	}
	if s := py.Strip(q.Question); s != "" {
		lines = append(lines, "The question: "+s, "")
	}
	lines = append(lines, optionLines(q.Options)...)
	if q.Suggestion > 0 {
		lines = append(lines, "", fmt.Sprintf("The asker suggested option %d, because %s", q.Suggestion,
			py.Strip(q.Why)))
	} else {
		lines = append(lines, "", "The asker suggested none of them.")
	}
	return strings.Join(lines, "\n")
}

func optionLines(options []Option) []string {
	var lines []string
	for i, o := range options {
		line := fmt.Sprintf("%d. %s", i+1, oneLine(o.Change))
		if o.Tradeoff != "" {
			line += " (trade-off: " + oneLine(o.Tradeoff) + ")"
		}
		lines = append(lines, line)
	}
	return lines
}

func oneLine(text string) string { return strings.Join(strings.Fields(text), " ") }

// Ended is how a precedent ended, in one or two sentences.
func (d *Decision) Ended() string {
	quote := func(text string) string { return fmt.Sprintf("%q", oneLine(clip(text, 300))) }
	switch d.Outcome {
	case Answered, Command:
		how := "replied"
		if d.Outcome == Command {
			how = "queued it with a command"
		}
		if d.Option > 0 {
			return fmt.Sprintf("@%s %s choosing option %d: %s", d.By, how, d.Option, quote(d.Answer))
		}
		return fmt.Sprintf("@%s %s in their own words, choosing no option by number: %s", d.By, how, quote(d.Answer))
	case Default:
		text := fmt.Sprintf("Nobody answered in time, so the bot went ahead on its suggestion, option %d (no person "+
			"chose it).", d.Suggestion)
		var filed []string
		for _, f := range d.Filed {
			state := "still open"
			if f.State == "closed" {
				state = "closed as " + strings.ReplaceAll(py.OrStr(f.Reason, "closed"), "_", " ")
			}
			filed = append(filed, fmt.Sprintf("option %d as #%d, %s", f.Option, f.Number, state))
		}
		if len(filed) > 0 {
			text += " Its other options were filed for a person: " + strings.Join(filed, "; ") + "."
		}
		return text
	case Judged:
		return fmt.Sprintf("The decision judge chose option %d, and nobody overruled it.", d.Option)
	case Overruled:
		chose := "in their own words"
		if d.Option > 0 {
			chose = fmt.Sprintf("choosing option %d", d.Option)
		}
		return fmt.Sprintf("The decision judge chose option %d; @%s overruled it, %s: %s", d.JudgeOption, d.By, chose,
			quote(d.Answer))
	}
	return "No answer yet."
}

// Precedent is a decision as the judge reads it, under its label (`P1`, `P2`, …).
func (d *Decision) Precedent(label string) string {
	lines := []string{fmt.Sprintf("### %s: #%d (%s), asked %s: %s", label, d.Thread, d.Kind,
		py.SliceTo(d.AskedAt, 10), oneLine(d.Title)), ""}
	if p := py.Strip(d.Problem); p != "" {
		lines = append(lines, clip(p, 1200), "")
	}
	if q := py.Strip(d.Question); q != "" {
		lines = append(lines, "The question: "+q, "")
	}
	if len(d.Options) > 0 {
		lines = append(lines, optionLines(d.Options)...)
		lines = append(lines, "")
	}
	if d.Suggestion > 0 {
		lines = append(lines, fmt.Sprintf("The asker suggested option %d, because %s", d.Suggestion, oneLine(d.Why)))
	}
	lines = append(lines, "How it ended: "+d.Ended())
	return strings.Join(lines, "\n")
}

// Decided is: `d` has an outcome a judge can learn from.
func Decided(d *Decision) bool { return d.Outcome != Open && d.Outcome != "" }

// Pick is the precedents the judge reads for `q`, nearest first, among those `keep` lets through (nil: all),
// with their labels.
func Pick(set *Set, q *Question, k int, keep func(*Decision) bool) []Scored {
	return NewIndex(set.Decisions).Nearest(q.Text(), k, func(d *Decision) bool {
		return Decided(d) && (keep == nil || keep(d))
	})
}

// PrecedentsText is the picked precedents as the judge reads them, labelled `P1` on.
func PrecedentsText(picked []Scored) string {
	if len(picked) == 0 {
		return "(none)"
	}
	var parts []string
	for i, s := range picked {
		parts = append(parts, s.Decision.Precedent(fmt.Sprintf("P%d", i+1)))
	}
	return strings.Join(parts, "\n\n")
}

var rulingID = regexp.MustCompile(`\bR(\d{2,7})\b`)

// RulingsRead is the most rulings the judge is given, and RulingChars how much of each.
var (
	RulingsRead = 5
	RulingChars = 1500
)

// Rulings is the text of the rulings (`spec/rulings/`, under `root`) the question cites, as context: at most
// `RulingsRead`, each clipped. "" for none.
func Rulings(root, text string) string {
	seen := map[string]bool{}
	var parts []string
	for _, m := range rulingID.FindAllStringSubmatch(text, -1) {
		n, err := strconv.Atoi(m[1])
		if err != nil || seen[m[1]] || len(parts) >= RulingsRead {
			continue
		}
		seen[m[1]] = true
		name := fmt.Sprintf("R%04d.md", n)
		data, err := os.ReadFile(filepath.Join(root, "spec", "rulings", name))
		if err != nil {
			continue
		}
		parts = append(parts, fmt.Sprintf("### spec/rulings/%s\n\n%s", name, clip(string(data), RulingChars)))
	}
	return strings.Join(parts, "\n\n")
}

// Verdict is the judge's answer: the option it chose (0: none, a person decides), why, and the labels of the
// precedents it followed.
type Verdict struct {
	Choice int
	Why    string
	Cited  []string
}

// ParseVerdict reads the judge's answer, its `<!-- decision: {...} -->` line; nil when it gave none. A choice
// outside the options is no choice (0).
func ParseVerdict(text string, count int) *Verdict {
	value, _ := verdicts.Header(text, "decision")
	o, ok := value.(*pyjson.Object)
	if !ok {
		return nil
	}
	v := &Verdict{Why: clip(py.Str(o.Get("why")), WhyChars)}
	if n, err := py.Int(o.Get("choice")); err == nil && n >= 1 && n <= count {
		v.Choice = n
	}
	for _, raw := range pyjson.List(o.Get("precedents")) {
		if label := py.Strip(py.Str(raw)); label != "" {
			v.Cited = append(v.Cited, label)
		}
	}
	return v
}

// CitedOf is the picked precedents a verdict cites, by their labels (`P1` …), in its order.
func CitedOf(v *Verdict, picked []Scored) []*Decision {
	var out []*Decision
	seen := map[int]bool{}
	for _, label := range v.Cited {
		n, err := strconv.Atoi(strings.TrimPrefix(strings.ToUpper(label), "P"))
		if err != nil || n < 1 || n > len(picked) || seen[n] {
			continue
		}
		seen[n] = true
		out = append(out, picked[n-1].Decision)
	}
	return out
}

// BaseRate is how often people chose the asker's suggestion, among the decisions `keep` lets through (nil:
// all) where a person chose one of two or more numbered options: the judge's prompt starts from it.
func BaseRate(set *Set, keep func(*Decision) bool) string {
	chose, took := 0, 0
	for _, d := range set.Decisions {
		if keep != nil && !keep(d) {
			continue
		}
		if d.Structured() && PersonChose(d.Outcome) && d.Option > 0 {
			chose++
			if d.Option == d.Suggestion {
				took++
			}
		}
	}
	if chose == 0 {
		return "every case so far (no past decision of a person's is on record yet)"
	}
	return fmt.Sprintf("%d of the %d past questions where a person chose one of its numbered options", took, chose)
}

// Values are `prompts/decide.md`'s placeholders for question `q`, its picked precedents, the rulings it cites
// ("" for none) and how often people took the suggestion (`BaseRate`).
func Values(repo string, q *Question, picked []Scored, rulings, baseRate string) *pyjson.Object {
	if py.Strip(rulings) == "" {
		rulings = "(none)"
	}
	return pyjson.New("repo", repo, "why_chars", WhyAsk, "base_rate", baseRate,
		"question", prompts.Data(q.Brief(), "The question the run stopped on"),
		"rulings", prompts.Data(rulings, "The rulings it cites"),
		"precedents", prompts.Data(PrecedentsText(picked), "The nearest past questions and how each ended"))
}
