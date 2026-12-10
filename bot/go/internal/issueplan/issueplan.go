// Package issueplan is bot/harness/issueplan.py.
//
// An item's plan, kept in its issue's description (the Needs plan stage).
//
// A strong model plans every item before it is built (`plan.py`), and the plan goes into a marked
// **Plan** section at the end of the issue's description, so a person sees it where the task is and
// can correct it there: the builder starts from that section, whatever it says by then. The section
// carries no bot marker (`config.MARKER`), which would make the whole description read as the bot's.
package issueplan

import (
	"fmt"
	"regexp"
	"slices"
	"strings"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
)

var Start string = "<!-- jackioh-bot:plan -->"

var End string = "<!-- /jackioh-bot:plan -->"

// BodyLimit: GitHub refuses a description over 65,536 characters; the plan gives way, never the task.
var BodyLimit int = 65000

// PlanWords is about how many words the plan prompt asks a planner for, by the item's difficulty
// (`bot/prompts/plan.md`, #6046): a soft cap, said in the prompt and enforced nowhere. A plan is a
// delta to its issue, not the change spelled out; 400 would be too tight for a medium item, whose
// Goal, Files and Tests sections had medians that summed to 391 words under the template before.
var PlanWords = map[string]int{"medium": 600, "hard": 1200}

// PlanChars is how much of a plan the harness keeps: its beginning (`work.py`), and how much a
// comment carrying a plan the description could not take shows (`deliver.py`). The hard cap behind
// `PlanWords`' soft ones, and well under BODY_LIMIT and `threads.MAX_CHARS`. #307's plan was cut
// at the old 20,000.
var PlanChars int = 30000

var (
	sectionPattern = regexp.QuoteMeta(Start) + `.*?(?:` + regexp.QuoteMeta(End) + `|\z)`
	section        = regexp.MustCompile(`(?s)` + sectionPattern)
	around         = regexp.MustCompile(`(?s)[` + py.SpaceClass + `]*` + sectionPattern + `[` + py.SpaceClass + `]*`)
	header         = regexp.MustCompile(`\A[` + py.SpaceClass + `]*## Plan[` + py.SpaceClass + `]*\n+(?:_[^\n]*_[` + py.SpaceClass + `]*\n+)?`)
)

// WithoutPlan is the description with its Plan section taken out.
func WithoutPlan(body string) string {
	return py.Strip(around.ReplaceAllLiteralString(body, "\n\n"))
}

// PlanOf is the Plan section's text (a person's edits included), without its heading, or "".
func PlanOf(body string) string {
	match := section.FindString(body)
	if match == "" {
		return ""
	}
	text := match[len(Start):]
	text = strings.TrimSuffix(text, End)
	return py.Strip(header.ReplaceAllLiteralString(text, ""))
}

// WithPlan is the description with `plan` as its Plan section, in place of any earlier one.
func WithPlan(body string, plan string, who string, link string /* = "" */) string {
	task := WithoutPlan(body)
	at := ""
	if link != "" {
		at = fmt.Sprintf(" (%s)", link)
	}
	note := fmt.Sprintf("_Written by %s%s before anyone built this. The night "+
		"bot's builder starts from this section: edit it here to change the plan._", who, at)
	head := fmt.Sprintf("%s\n\n%s\n## Plan\n\n%s\n\n", task, Start, note)
	room := max(0, BodyLimit-py.Len(head)-py.Len(End)-40)
	text := py.Strip(plan)
	if py.Len(text) > room {
		text = strings.TrimRightFunc(py.SliceTo(text, room), py.IsSpace) + "\n\n…(cut to fit the description)"
	}
	return strings.TrimLeft(fmt.Sprintf("%s%s\n%s\n", head, text, End), "\n")
}

var tableHeading = regexp.MustCompile(`(?im)^` + py.ReS + `*(?:#+` + py.ReS + `*)?(?:` + py.DigitClass + `+\.` +
	py.ReS + `*)?\**` + py.ReS + `*files to touch`)

var pathCell = regexp.MustCompile("`([^`]+)`")

var wordChar = regexp.MustCompile(`^` + py.ReW)

func tableHeadingEnd(text string) int {
	for _, m := range tableHeading.FindAllStringIndex(text, -1) {
		if !wordChar.MatchString(text[m[1]:]) {
			return m[1]
		}
	}
	return -1
}

func onlyChars(s, chars string) bool {
	for _, r := range s {
		if !strings.ContainsRune(chars, r) {
			return false
		}
	}
	return true
}

// FilesToTouch is the paths in the first column of the plan's **Files to touch** table, in order
// (`bot/prompts/plan.md` asks for it), which `human.PlanNeeds` reads. A row's first cell may hold
// its path in backticks or bare; a header row, the separator row and a cell that is not a path (no
// `/` or `.`) are skipped.
func FilesToTouch(plan string) []string {
	text := plan
	end := tableHeadingEnd(text)
	if end < 0 {
		return []string{}
	}
	found := []string{}
	started := false
	for _, line := range py.Splitlines(text[end:]) {
		row := strings.TrimSpace(line)
		if !strings.HasPrefix(row, "|") {
			if started {
				break
			}
			continue
		}
		started = true
		cells := strings.Split(strings.Trim(row, "|"), "|")
		first := strings.TrimSpace(cells[0])
		if first == "" || onlyChars(first, "-: ") {
			continue
		}
		path := first
		if quoted := pathCell.FindStringSubmatch(first); quoted != nil {
			path = quoted[1]
		}
		path = strings.TrimSpace(path)
		if !strings.Contains(path, "/") && !strings.Contains(path, ".") {
			continue // the header row ("Path", "File"), or a cell that names no file
		}
		if !slices.Contains(found, path) {
			found = append(found, path)
		}
	}
	return found
}

// The sections of a plan, by their headings in lower case (`bot/prompts/plan.md`). Goal, Decisions,
// Files, Acceptance and Questions are the card's (#6046): a delta to the issue. Steps, Tests,
// DoneWhen and Risks are the template's before it, which the plans in open issues still use: a
// plan under either is read (`FilesToTouch`, `human.PlanNeeds`) and sliced (`Only`).
const (
	Goal       = "goal"
	Decisions  = "decisions"
	Files      = "files to touch"
	Acceptance = "acceptance"
	Questions  = "open questions"
	Steps      = "steps"
	Tests      = "tests"
	DoneWhen   = "done when"
	Risks      = "risks"
)

// SectionNames is every heading that starts a section of a plan, under either template.
var SectionNames = []string{Goal, Decisions, Files, Acceptance, Questions, Steps, Tests, DoneWhen, Risks}

// Section is one section of a plan: its name (one of `SectionNames`; "" for what stands before the
// first heading, where a `**Human required:**` line goes) and its text, heading included.
type Section struct {
	Name string
	Text string
}

// sectionHeading is a line that may start a section: `## Goal`, `**Goal.** …`, `1. **Goal.**`,
// `### 3. Files to touch` or the name on a line of its own. Group 1 is its `#`s, 2 its `**`, 3 the
// name; `isHeading` decides.
var sectionHeading = regexp.MustCompile(`(?im)^[ \t>]*(#+[ \t]*)?(?:` + py.DigitClass + `+\.[ \t]*)?(\*\*)?[ \t]*(` +
	strings.Join(SectionNames, "|") + `)([^\n]*)$`)

var headingTail = regexp.MustCompile(`^[ \t.:*]*$`)

// isHeading is whether a line that begins with a section's name is its heading: it is marked as
// one (`#` or bold), or the name stands alone on the line. "Tests pass when the checks do" and
// "1. Tests for the parser" are sentences of the section they stand in.
func isHeading(text string, m []int) bool {
	rest := text[m[8]:m[9]]
	if wordChar.MatchString(rest) {
		return false // "Goals", "Testsuite"
	}
	return m[2] >= 0 || m[4] >= 0 || headingTail.MatchString(rest)
}

// Sections is `plan` cut at its section headings, in order, nothing dropped: joined, the texts are
// the plan. A plan with no heading is one unnamed section.
func Sections(plan string) []Section {
	var found []Section
	name, last := "", 0
	for _, m := range sectionHeading.FindAllStringSubmatchIndex(plan, -1) {
		if !isHeading(plan, m) {
			continue
		}
		if m[0] > last || name != "" {
			found = append(found, Section{Name: name, Text: plan[last:m[0]]})
		}
		name, last = strings.ToLower(plan[m[6]:m[7]]), m[0]
	}
	return append(found, Section{Name: name, Text: plan[last:]})
}

// IsPlan is whether `text` is itself a plan: it has a section heading. A planner's one-line final
// message is not (`work.Worker.planning`).
func IsPlan(text string) bool {
	for _, section := range Sections(text) {
		if section.Name != "" {
			return true
		}
	}
	return false
}

// Only is `plan` with only the sections named, in the plan's own order, and what stands before its
// first heading. A plan with no heading (a person's, in their own words) stays whole.
func Only(plan string, names ...string) string {
	if !IsPlan(plan) {
		return plan
	}
	var kept []string
	for _, section := range Sections(plan) {
		if section.Name == "" || slices.Contains(names, section.Name) {
			kept = append(kept, strings.TrimRightFunc(section.Text, py.IsSpace))
		}
	}
	return py.Strip(strings.Join(kept, "\n\n"))
}

// SliceNote is the line that ends a Plan section shown in part (`Narrowed`).
var SliceNote = "_(Only part of the plan is shown here: the issue's description holds all of it.)_"

// held is where the Plan section stands in `body`, or false when there is none, or its end marker
// is missing (a description cut short): then nothing can be cut out of it safely.
func held(body string) (start int, end int, ok bool) {
	at := section.FindStringIndex(body)
	if at == nil || !strings.HasSuffix(body[at[0]:at[1]], End) {
		return 0, 0, false
	}
	return at[0], at[1], true
}

// Narrowed is `body` (a description, or a thread that quotes one) with its Plan section cut to the
// sections named (`Only`), its heading and its markers kept; `body` itself when it holds no whole
// Plan section or the section has nothing else.
func Narrowed(body string, names ...string) string {
	start, end, ok := held(body)
	if !ok {
		return body
	}
	inner := body[start+len(Start) : end-len(End)]
	head := header.FindString(inner)
	plan := py.Strip(inner[len(head):])
	sliced := Only(plan, names...)
	if sliced == plan {
		return body
	}
	return body[:start] + Start + head + sliced + "\n\n" + SliceNote + "\n" + End + body[end:]
}

// Dropped is `body` (a description, or a thread that quotes one) without its Plan section, as
// `WithoutPlan` gives it; `body` itself when it holds no whole Plan section.
func Dropped(body string) string {
	if _, _, ok := held(body); !ok {
		return body
	}
	return WithoutPlan(body)
}

// In is the Plan section's text in `body` (`PlanOf`), or "" when it holds no whole Plan section.
func In(body string) string {
	if _, _, ok := held(body); !ok {
		return ""
	}
	return PlanOf(body)
}
