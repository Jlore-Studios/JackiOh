package queue

import (
	"fmt"
	"slices"
	"sort"
	"strings"
	"unicode"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/issueplan"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/providers"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/reviewrule"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/spotcheck"
)

// PriorityTiers are the pickup tiers by label (#90). A thread with none is in tier 2.
var PriorityTiers = map[string]int{config.LabelPriorityHigh: 0, config.LabelPriorityMedium: 1,
	config.LabelPriorityLow: 3}

var NoPriority int = 2

// GateTitles are the issues super.yml's `report` opens when the super run production waits on
// fails (#3275: the daily run on `_staging`, and a promotion pull request's, scripts/promote-
// production.sh's SUPER_TITLE), and the one promote-production.yml's `report` opens when the
// promotion or its deploy fails (PROMOTION_TITLE). Production moves only once that run passes, so
// the queue takes such an issue's build before every priority tier.
var GateTitles = map[string]bool{"CI: daily super run failed": true,
	"CI: super run failed on a production candidate": true,
	"CI: production promotion failed":                true}

// GatePriority is a GateTitles issue's pickup tier, ahead of `priority:high`'s.
var GatePriority int = -1

var PriorityNames = map[int]string{GatePriority: "production gate", 0: "high", 1: "medium",
	NoPriority: "none", 3: "low"}

// PriorityTier is the thread's pickup tier, the lowest first: `priority:high` 0, `priority:medium`
// 1, none 2, `priority:low` 3. The highest label wins; names match whatever their case.
func PriorityTier(names map[string]bool) int {
	tier := NoPriority
	found := false
	for name := range names {
		if t, ok := PriorityTiers[py.Lower(name)]; ok && (!found || t < tier) {
			tier, found = t, true
		}
	}
	return tier
}

// Candidate is a queued item. Build one with NewCandidate, which sets its defaults.
type Candidate struct {
	Number     int
	Kind       string // "build" | "revise" | "review" (a review run on a bot PR)
	Title      string
	Forced     bool
	QueuedAt   string
	Difficulty string
	Builder    string
	// For a review: the subscription whose run built the change (not recorded before #2748). A final
	// audit goes to it only when no other subscription of the tier is free, or never (`BarsBuilder`;
	// `plan.ReviewSeat`).
	BuiltBy string
	// For a review: a risky change's final audit (`AuditKey`), which another set-up subscription can give
	// (`providers.Pool.StrongElsewhere`), so the builder's own approval would not count (`deliver.audited`).
	AuditElsewhere bool
	// Its pickup tier (GatePriority for a GateTitles build), which comes before everything but `forced`.
	Priority int
	Planned  bool
	PlanTier string
	// The subscription that wrote that plan, so a medium or hard build stays with it (#725).
	PlannedBy string
	Approved  []string
	// For a review: the tiers whose approval of the head would ship it, weakest first
	// (`review_rule.tiers`).
	ReviewTiers []string
	BotPR       bool
	Rated       bool
	// A revision queued because `main` left the pull request with conflicts: only a builder with its
	// own reviewer in the run takes it (#317 part 2).
	Conflict    bool
	ReviewFloor string
	// For a build: how it is built (`mode_of`, #60): "" for a plain build, or `split` or `split-bot`.
	Mode string
	// For a revision: the tier of the final audit it answers (#725), at which its owner, the
	// auditor's subscription, fixes and pushes it (#2748; "" when none has asked for changes).
	AuditTier  string
	RoundsUsed int
	RoundTier  string
	// For a build or a revision: the subscription that owns the item (`OwnerOf`, #2748): the one that
	// planned it or took it up last, until a handoff ("" for none).
	Owner     string
	Waiting   bool
	HoldSince string
	WasHeld   bool
	// It continues work a run left unfinished (paused or cut off, or its `handoff` of kind `work` or
	// `draft`, or a revision's `wip`); with its owner, it goes before new builds (`plan.Pairs`).
	Continues bool
	// For a review: an after-merge spot-check (#2748, section 5), queued in the state file, not by a
	// label; it goes on a strong seat after every other review run.
	SpotCheck  bool
	ApprovedBy string
	// For a review: the change's own review run (#2748; `own_review_run`): a run of the subscription
	// that built the head (`Owner`, `BuiltBy`), queued in the state file (`OwnReviewsWaiting`), as its
	// own work (`plan.Pairs`), held for it a while or handed off as a final audit (`plan.Owning`).
	OwnReview bool
	// For a build: its planner's lane is reserved for it (#2903, `BuildNextOf`): its owner's own work,
	// on its planner's model.
	BuildNext bool
	// For a build: the model whose planning run wrote its plan (`PlanModelKey`, #2903).
	PlanModel string
	BuiltOn   string
	// For a revision: its turn came after it waited behind a pull request ahead of it (#2948,
	// `TurnOf`): its lane is kept for it, on the model that approved it (`TurnModel`).
	TurnNext  bool
	TurnModel string
	// Escalated: its item failed `config.StepUpAfter` times (#8718, `EscalatedOf`), so a strong model plans
	// and builds it, at the higher efforts, whatever its difficulty.
	Escalated bool
}

// ReadsFirst is: a person reads this item's plan before it is built (`config.LabelPlanFirst`, #6046), and
// its plan is written and may be built from (`planned`, `PlanMeets`): it is not built while the label is
// on. One with no such plan yet is planned as any other, in a run that stops at its plan
// (`work.Worker.readFirst`).
func ReadsFirst(names map[string]bool, planned bool) bool {
	return names[config.LabelPlanFirst] && planned
}

// AuditKey is the head at which a bot pull request waits for a strong model's final audit
// (`deliver.auditFirst`).
const AuditKey = "audit_waits"

// auditWaits is whether a bot pull request waits for a strong model's final audit from outside its builder's
// subscription: held for one at this very head (`AuditKey`), or waiting for a strong review of a head its
// builder's own strong model has approved, which another approval from there would not move. No longer once
// another subscription's strong model approved it.
func auditWaits(record, votes *pyjson.Object, familyTier func(string) string) bool {
	sha, builtBy := py.OrStr(votes.Get("sha"), ""), py.OrStr(votes.Get("built_by"), "")
	if sha == "" || builtBy == "" {
		return false
	}
	strong := reviewrule.StrongFrom(votes, familyTier)
	if slices.ContainsFunc(strong, func(by string) bool { return by != builtBy }) {
		return false
	}
	return record.Get(AuditKey) == sha || (record.Get("review_floor") == "strong" && len(strong) > 0)
}

// BarsBuilder is whether the review run `c` waits for may not go to subscription `id`, whose run built the
// change: an after-merge spot-check, or an audit another subscription can give.
func (c *Candidate) BarsBuilder(id string) bool {
	return (c.SpotCheck || c.AuditElsewhere) && c.BuiltBy != "" && id == c.BuiltBy
}

func NewCandidate(number int, kind string, title string, forced bool, queuedAt string) *Candidate {
	return &Candidate{Number: number, Kind: kind, Title: title, Forced: forced, QueuedAt: queuedAt,
		Difficulty: config.DefaultDifficulty, Priority: NoPriority, Approved: []string{},
		ReviewTiers: []string{}, Rated: true}
}

// Cleared is the last commit of a bot pull request that met the review rule, as deliver recorded
// it, or `{}`. Keyed by commit: a head that moved since is not cleared.
func Cleared(record *pyjson.Object) *pyjson.Object {
	if found := record.Obj("cleared"); found.Truthy("sha") {
		return found
	}
	return pyjson.New()
}

func Carries(record *pyjson.Object) bool {
	return record.Get("source") == "conflict" && Cleared(record).Len() > 0
}

// PlanOf is whether a build is planned, and by what tier: the bot's own record, or a Plan section
// in the issue's description, which counts as strong (the bot must not plan over it), but for an
// escalated item (#8718), whose every earlier plan failed. A mode (#60) plans for itself: a split is
// the planning, a one-shot writes its own spec first.
func PlanOf(record *pyjson.Object, thread *pyjson.Object, kind string, mode string /* = "" */) *pyjson.Object {
	if kind == "build" && mode != "" {
		return pyjson.New("planned", true, "plan_tier", "strong", "planned_by", "")
	}
	if record.Truthy("planned_at") {
		return pyjson.New("planned", true, "plan_tier", py.OrStr(record.Get("planned_tier"), ""),
			"planned_by", py.OrStr(record.Get("planned_by_id"), ""))
	}
	if kind == "build" && EscalatedOf(record) == nil && issueplan.PlanOf(py.OrStr(thread.Get("body"), "")) != "" {
		return pyjson.New("planned", true, "plan_tier", "strong", "planned_by", "")
	}
	return pyjson.New("planned", false, "plan_tier", "", "planned_by", "")
}

// PlanFloor is the weakest tier whose plan this item builds from (`config.PLAN_FLOOR`); medium to
// rate and plan an unrated or unplanned item. One planned but never rated needs its difficulty's floor. An
// escalated item's is `config.EscalatedTier`.
func PlanFloor(candidate *Candidate) string {
	if candidate.Escalated {
		return config.EscalatedTier
	}
	if !candidate.Rated && !candidate.Planned {
		return config.UnratedPlanFloor
	}
	return config.PlanFloor[candidate.Difficulty]
}

// BuildFloor is the weakest tier that may build this item (`config.MinTier`), or `config.EscalatedTier` once it
// is escalated.
func BuildFloor(candidate *Candidate) string {
	if candidate.Escalated {
		return config.EscalatedTier
	}
	return config.MinTier[config.AsDifficulty(candidate.Difficulty)]
}

// CostDifficulty is the difficulty whose run costs this item's runs are counted at (`plan.Fits`): a hard
// item's once it is escalated, since the same model does the same work.
func CostDifficulty(candidate *Candidate) string {
	if candidate.Escalated {
		return "hard"
	}
	return candidate.Difficulty
}

// EscalatedKey is where an item's record holds its escalation (`stepup.Escalate`, #8718): when, why, and
// whether a new plan comes first (`consult`).
const EscalatedKey = "escalated"

// EscalatedOf is the escalation an item's record holds, or nil.
func EscalatedOf(record *pyjson.Object) *pyjson.Object {
	if found := record.Obj(EscalatedKey); found.Truthy("at") {
		return found
	}
	return nil
}

// PlanMeets: its plan was written by a model of at least its plan floor (#317 part 6). A plan from
// before planners' tiers were recorded, or one a person wrote, counts as strong.
func PlanMeets(candidate *Candidate) bool {
	tier := candidate.PlanTier
	if tier == "" {
		tier = "strong"
	}
	return candidate.Planned && providers.TierAtLeast(tier, PlanFloor(candidate))
}

func NeedsPlan(candidate *Candidate) bool {
	return candidate.Kind == "build" && !PlanMeets(candidate)
}

func OwnerItem(s *pyjson.Object, number int) int {
	if issue := py.MustInt(py.Or(recordOf(s, number).Get("issue"), 0)); issue != 0 {
		return issue
	}
	return number
}

// OwnerOf is the subscription that owns thread `number`'s item (#2748): its record's `owner`,
// written by a claim (never a review) and cleared by a handoff, or `planned_by_id` in an old record.
func OwnerOf(s *pyjson.Object, number int) string {
	record := recordOf(s, OwnerItem(s, number))
	if owner, ok := record.Lookup("owner"); ok {
		return py.OrStr(owner, "")
	}
	return py.OrStr(record.Get("planned_by_id"), "")
}

// Continues: a run left the item's work unfinished (`paused`, `handoff`, a revision's `wip`).
func Continues(record *pyjson.Object) bool {
	return record.Truthy("paused") || record.Truthy("wip") ||
		py.In(record.Obj("handoff").Get("kind"), "work", "draft")
}

// KindOrder is the order of urgency after forced items, priority tier and difficulty.
var KindOrder = map[string]int{"review": 0, "revise": 1, "build": 2}

func blank(r rune) bool { return r != '\n' && py.IsSpace(r) }

func skipBlank(rs []rune, i int) int {
	for i < len(rs) && blank(rs[i]) {
		i++
	}
	return i
}

func issueAt(rs []rune, i int) (int, int, bool) {
	if i >= len(rs) || rs[i] != '#' {
		return 0, 0, false
	}
	j := i + 1
	for j < len(rs) && unicode.IsDigit(rs[j]) {
		j++
	}
	if j == i+1 {
		return 0, 0, false
	}
	return j, py.Atoi(string(rs[i+1 : j])), true
}

// blockedWords are _BLOCKED_BY's alternatives: `blocked by|depends on|do not start until|waits
// (?:on|for)`.
var blockedWords = []string{"blocked by", "depends on", "do not start until", "waits on", "waits for"}

// blockedAt is _BLOCKED_BY matched at rs[p], a description line naming an issue that must close
// first: "Blocked by #125", "Depends on #12 and #14", "Do not start until #125 has merged". The
// pattern, case-insensitive:
//
//	\b(?:blocked by|depends on|do not start until|waits (?:on|for))[^\S\n]*:?[^\S\n]*
//	(#\d+(?:[^\S\n]*(?:,|\band\b|&)?[^\S\n]*#\d+)*)
//
// It returns where the match ends and the numbers its group 1 names.
func blockedAt(rs []rune, p int) (int, []int, bool) {
	if !py.Boundary(rs, p) {
		return 0, nil, false
	}
	for _, word := range blockedWords {
		i, ok := py.FoldAt(rs, p, word)
		if !ok {
			continue
		}
		i = skipBlank(rs, i)
		if i < len(rs) && rs[i] == ':' {
			i++
		}
		i = skipBlank(rs, i)
		end, n, ok := issueAt(rs, i)
		if !ok {
			continue
		}
		numbers := []int{n}
		for {
			j := skipBlank(rs, end)
			switch {
			case j < len(rs) && (rs[j] == ',' || rs[j] == '&'):
				j++
			case py.Boundary(rs, j):
				if k, ok := py.FoldAt(rs, j, "and"); ok && py.Boundary(rs, k) {
					j = k
				}
			}
			j = skipBlank(rs, j)
			next, n, ok := issueAt(rs, j)
			if !ok {
				break
			}
			numbers = append(numbers, n)
			end = next
		}
		return end, numbers, true
	}
	return 0, nil, false
}

func NamedBlockers(body string) map[int]bool {
	return blockersIn(issueplan.WithoutPlan(body))
}

func blockersIn(text string) map[int]bool {
	found := map[int]bool{}
	rs := []rune(text)
	for i := 0; i < len(rs); {
		end, numbers, ok := blockedAt(rs, i)
		if !ok {
			i++
			continue
		}
		for _, n := range numbers {
			found[n] = true
		}
		i = end
	}
	return found
}

// partMatch is `_PART.match(title)`, a multi-part patch's part (docs/issues-and-patches.md):
// "Patch (part 2 of 4): …", or an older "Patch v0.2.X (part 2 of 4): …"; n is the merge order and
// every part of a patch carries the same m. The pattern: `^(.*?)\s*\(part (\d+) of (\d+)\)`.
func partMatch(title string) (string, int, int, bool) {
	rs := []rune(title)
	for e := 0; e <= len(rs); e++ {
		if e > 0 && rs[e-1] == '\n' {
			break // `.` stops at a newline
		}
		i := e
		for i < len(rs) && py.IsSpace(rs[i]) {
			i++
		}
		i, ok := py.FoldAt(rs, i, "(part ")
		if !ok {
			continue
		}
		j := i
		for j < len(rs) && unicode.IsDigit(rs[j]) {
			j++
		}
		if j == i {
			continue
		}
		n := py.Atoi(string(rs[i:j]))
		k, ok := py.FoldAt(rs, j, " of ")
		if !ok {
			continue
		}
		l := k
		for l < len(rs) && unicode.IsDigit(rs[l]) {
			l++
		}
		if l == k || l >= len(rs) || rs[l] != ')' {
			continue
		}
		return string(rs[:e]), n, py.Atoi(string(rs[k:l])), true
	}
	return "", 0, 0, false
}

// PartOf is `((the patch's name, m), n)` for a part's title, or None (ok false). Patches can share
// a name such as "Patch v0.2.X", so a patch's parts are those with its name and m.
func PartOf(title string) (name string, total int, n int, ok bool) {
	prefix, n, total, ok := partMatch(py.Strip(title))
	if !ok {
		return "", 0, 0, false
	}
	return strings.Join(py.Split(py.Lower(prefix)), " "), total, n, true
}

func ParentOf(thread *pyjson.Object) int {
	rs := []rune(py.OrStr(thread.Get("parent_issue_url"), ""))
	for i := range rs {
		start, ok := literalAt(rs, i, "/issues/")
		if !ok {
			continue
		}
		j := start
		for j < len(rs) && unicode.IsDigit(rs[j]) {
			j++
		}
		// `$` is the end, or just before a newline that ends the text.
		if j > start && (j == len(rs) || (j == len(rs)-1 && rs[j] == '\n')) {
			return py.Atoi(string(rs[start:j]))
		}
	}
	return 0
}

func literalAt(rs []rune, i int, lit string) (int, bool) {
	for _, c := range lit {
		if i >= len(rs) || rs[i] != c {
			return 0, false
		}
		i++
	}
	return i, true
}

type PatchKey struct {
	Parent int
	Name   string
}

type PatchPart struct {
	Patch PatchKey
	Total int
	N     int
}

// PatchOf is `((the patch, m), n)` for a part, or nil (#1370): the patch is the parent it is a
// sub-issue of, so two patches' parts never mix when their titles both open `Patch (part 2 of 4)`.
// A part with no parent link falls back to its title's name.
func PatchOf(thread *pyjson.Object) *PatchPart {
	name, total, n, ok := PartOf(py.OrStr(thread.Get("title"), ""))
	if !ok {
		return nil
	}
	key := PatchKey{Name: name}
	if parent := ParentOf(thread); parent != 0 {
		key = PatchKey{Parent: parent}
	}
	return &PatchPart{Patch: key, Total: total, N: n}
}

// WaitsFor are the issues among `threads` that wait for another to close first, with what they
// wait for: the issues a "Blocked by #n" line names, GitHub's own blocked-by links, and the earlier
// parts of the same patch (a part builds only once every part before it has closed). Only open ones
// count. GitHub is asked about open issues only when some thread names one or is a part.
func WaitsFor(ctx *hctx.Context, threads []*pyjson.Object) map[int][]int {
	named := map[int]map[int]bool{}
	for _, t := range threads {
		named[numberOf(t)] = NamedBlockers(py.OrStr(t.Get("body"), ""))
	}
	parts := map[int]*PatchPart{}
	var partOrder []int // the dict's order
	for _, t := range threads {
		n := numberOf(t)
		if _, seen := parts[n]; !seen {
			partOrder = append(partOrder, n)
		}
		parts[n] = PatchOf(t)
	}
	anyNamed, anyPart := false, false
	for _, blockers := range named {
		anyNamed = anyNamed || len(blockers) > 0
	}
	for _, part := range parts {
		anyPart = anyPart || part != nil
	}
	openNumbers := map[int]bool{}
	earlier := map[int][]int{}
	if anyNamed || anyPart {
		var everything []*pyjson.Object
		if _, ok := herr.Catch[*herr.GitHubError](func() {
			everything = ctx.GH.ListIssues("", "open", 500, "")
		}); ok {
			everything = nil
		}
		for _, t := range everything {
			openNumbers[numberOf(t)] = true
		}
		for _, number := range partOrder {
			part := parts[number]
			if part == nil {
				continue
			}
			before := []int{}
			for _, t := range everything {
				if t.Has("pull_request") {
					continue
				}
				if other := PatchOf(t); other != nil && other.Patch == part.Patch &&
					other.Total == part.Total && other.N < part.N {
					before = append(before, numberOf(t))
				}
			}
			sort.Ints(before)
			earlier[number] = before
		}
	}
	waiting := map[int][]int{}
	for _, thread := range threads {
		number := numberOf(thread)
		blockers := map[int]bool{}
		for n := range named[number] {
			if openNumbers[n] && n != number {
				blockers[n] = true
			}
		}
		for _, n := range earlier[number] {
			blockers[n] = true
		}
		if summary := thread.Obj("issue_dependencies_summary"); summary != nil &&
			py.MustInt(py.Or(summary.Get("blocked_by"), 0)) > 0 {
			herr.Catch[*herr.GitHubError](func() {
				for _, b := range ctx.GH.BlockedBy(number) {
					if b.Get("state") == "open" {
						blockers[numberOf(b)] = true
					}
				}
			})
		}
		if len(blockers) > 0 {
			waiting[number] = sortedKeys(blockers)
		}
	}
	return waiting
}

func sortedKeys(set map[int]bool) []int {
	out := make([]int, 0, len(set))
	for n := range set {
		out = append(out, n)
	}
	sort.Ints(out)
	return out
}

// Candidates are the queued threads: forced requests first, then by priority tier, then second
// reviews, revisions, and the oldest builds. Read by label, so no number of open threads hides one
// and a label changed since the last plan counts. Either queue label queues either kind of
// thread; a thread that failed before and was labelled again is taken again. Left out, forced or
// not: a thread labelled `human`, `human required` or `tracking`, and an unforced build that waits
// for another issue (`waits_for`); each gets a line in `skipped` and in `held_back` (number -> why).
func Candidates(ctx *hctx.Context, s *pyjson.Object, skipped *[]string /* = None */, heldBack map[int]string /* = None */) []*Candidate {
	found := map[int]*Candidate{}
	var order []int            // found's insertion order
	human := map[int]string{}  // number -> the label that keeps it from the bot
	others := map[int]string{} // number -> the other bot's name
	unread := map[int]bool{}   // planned, and a person reads the plan before it is built (`ReadsFirst`)
	var builds []*pyjson.Object
	labelPR := config.LabelPR
	labelCross := config.LabelCross
	for _, label := range []string{config.LabelBuild, config.LabelRevise, labelCross} {
		for _, thread := range ctx.GH.ListIssues(label, "open", 300, "") {
			number := numberOf(thread)
			names := LabelNames(thread)
			_, isFound := found[number]
			_, isHuman := human[number]
			_, isOther := others[number]
			if config.IsLive(names) || isFound || isHuman || isOther || unread[number] {
				continue
			}
			isPR := thread.Has("pull_request")
			if label == labelCross && !(isPR && names[labelPR]) {
				continue // a second review is for the bot's own pull requests only
			}
			if IsHuman(names) {
				human[number] = KeptBy(names)
				continue
			}
			if other := Owner(thread); other != nil {
				others[number] = other.Name
				continue
			}
			record := recordOf(s, number)
			kind := "build"
			if label == labelCross {
				kind = "review"
			} else if isPR {
				kind = "revise"
			}
			mode := ""
			if kind == "build" {
				mode = ModeOf(names)
			}
			votes := record.Obj("votes")
			if votes == nil {
				votes = pyjson.New()
			}
			queuedAt := record.Get("queued_at")
			if !pyjson.Truthy(queuedAt) {
				queuedAt = thread.Get("created_at")
			}
			c := NewCandidate(number, kind, py.Str(thread.GetOr("title", "")), record.Truthy("forced"),
				py.OrStr(queuedAt, ""))
			c.Difficulty = DifficultyOf(names, CarriedDifficulty(record))
			c.Builder = py.OrStr(votes.Get("builder"), "")
			c.BuiltBy = py.OrStr(votes.Get("built_by"), "")
			c.Escalated = EscalatedOf(recordOf(s, OwnerItem(s, number))) != nil
			c.Priority = PriorityTier(names)
			if kind == "build" && GateTitles[c.Title] {
				c.Priority = GatePriority
			}
			plan := PlanOf(record, thread, kind, mode)
			c.Planned, c.PlanTier, c.PlannedBy = plan.Bool("planned"), plan.Str("plan_tier"), plan.Str("planned_by")
			c.Rated = kind != "build" || Rated(names, record)
			if kind == "build" && mode == "" && !c.Forced && ReadsFirst(names, PlanMeets(c)) {
				unread[number] = true // planned: it waits for a person to take the label off (#6046)
				continue
			}
			for _, family := range pyjson.List(votes.Get("approvals")) {
				c.Approved = append(c.Approved, py.Str(family))
			}
			c.ReviewTiers = reviewrule.Tiers(votes, c.Difficulty)
			c.BotPR = names[labelPR]
			c.Conflict = kind == "revise" && record.Get("source") == "conflict"
			if kind == "review" {
				c.ReviewFloor = py.OrStr(record.Get("review_floor"), "")
				c.AuditElsewhere = auditWaits(record, votes, ctx.Cfg.Pool.FamilyTier) &&
					ctx.Cfg.Pool.StrongElsewhere(c.BuiltBy, ctx.Cfg.Secrets)
			}
			c.Mode = mode
			if kind == "revise" {
				c.AuditTier = py.OrStr(record.Get("audit_tier"), "")
			}
			if kind == "build" || kind == "revise" {
				c.RoundsUsed = py.MustInt(py.Or(record.Get("verdict_rounds"), 0))
				c.RoundTier = py.OrStr(record.Get("round_tier"), "")
				c.Owner = OwnerOf(s, number)
				c.Waiting = names[config.LabelWaiting]
				hold := record.Obj("hold")
				c.WasHeld = hold != nil
				if c.Waiting && hold != nil && !hold.Truthy("lifted") {
					c.HoldSince = py.OrStr(hold.Get("since"), "")
				}
				c.Continues = Continues(record)
			}
			if kind == "build" {
				c.BuildNext = BuildNextOf(record) != nil
				c.PlanModel = py.OrStr(record.Get(PlanModelKey), "")
			}
			if turn := TurnOf(record); kind == "revise" && turn != nil {
				c.TurnNext, c.TurnModel = true, turn.Str("model")
			}
			found[number] = c
			order = append(order, number)
			if kind == "build" && !c.Forced {
				builds = append(builds, thread)
			}
		}
	}
	// The after-merge spot-checks (#2748, section 5), queued in the state file (`spotcheck.Pending`),
	// since a closed thread is in no label's list.
	for _, entry := range spotcheck.Pending(s) {
		number := py.MustInt(py.Or(entry.Get("pr"), 0))
		if _, isFound := found[number]; isFound || number == 0 {
			continue
		}
		c := NewCandidate(number, "review", entry.Str("title"), false, entry.Str("queued_at"))
		c.SpotCheck = true
		c.Difficulty = config.AsDifficulty(entry.Str("difficulty"))
		if c.Difficulty == "" {
			c.Difficulty = config.DefaultDifficulty
		}
		c.Builder = entry.Obj("builder").Str("family")
		c.BuiltBy = entry.Obj("builder").Str("provider")
		c.ApprovedBy = entry.Obj("approver").Str("provider")
		c.ReviewTiers = []string{spotcheck.Tier}
		c.BotPR = true
		found[number] = c
		order = append(order, number)
	}
	// The own review runs (#2748), queued in the state file (`own_review`), since `bot:reviewing`
	// keeps them out of every label's list.
	for _, number := range OwnReviewsWaiting(s) {
		if _, isFound := found[number]; isFound {
			continue
		}
		if c := ownReviewCandidate(ctx, s, number, human, others); c != nil {
			found[number] = c
			order = append(order, number)
		}
	}
	waiting := map[int][]int{}
	if len(builds) > 0 {
		waiting = WaitsFor(ctx, builds)
	}
	for number := range waiting {
		delete(found, number)
	}
	if heldBack != nil {
		for number, label := range human {
			heldBack[number] = fmt.Sprintf("labelled `%s`", label)
		}
		for number, name := range others {
			heldBack[number] = fmt.Sprintf("it is %s's", name)
		}
		for number, blockers := range waiting {
			heldBack[number] = fmt.Sprintf("waits for %s to close", refs(blockers))
		}
		for number := range unread {
			heldBack[number] = fmt.Sprintf("planned; a person reads its plan, then takes `%s` off",
				config.LabelPlanFirst)
		}
	}
	if skipped != nil {
		for _, number := range sortedNumbers(human) {
			*skipped = append(*skipped, fmt.Sprintf("#%d skipped: labelled `%s`, so no model takes it, "+
				"whatever its tier", number, human[number]))
		}
		for _, number := range sortedNumbers(others) {
			*skipped = append(*skipped, fmt.Sprintf("#%d skipped: it is %s's", number, others[number]))
		}
		for _, number := range sortedNumbers(waiting) {
			*skipped = append(*skipped, fmt.Sprintf("#%d skipped: it waits for %s to close first",
				number, refs(waiting[number])))
		}
		for _, number := range sortedNumbers(unread) {
			*skipped = append(*skipped, fmt.Sprintf("#%d skipped: it is planned, and a person reads its plan "+
				"before it is built (labelled `%s`)", number, config.LabelPlanFirst))
		}
	}
	queue := []*Candidate{}
	for _, number := range order {
		if c, ok := found[number]; ok {
			queue = append(queue, c)
		}
	}
	sort.SliceStable(queue, func(i, j int) bool { return candidateLess(queue[i], queue[j]) })
	return queue
}

// ownReviewCandidate is the own review run thread `number` waits for, or nil when its thread is
// closed, no bot pull request, people's, the other bot's or stopped (a stop drops the reservation
// too, `Stop`).
func ownReviewCandidate(ctx *hctx.Context, s *pyjson.Object, number int, human, others map[int]string) *Candidate {
	var thread *pyjson.Object
	if _, failed := herr.Catch[*herr.GitHubError](func() { thread = ctx.GH.GetIssue(number) }); failed {
		return nil
	}
	names := LabelNames(thread)
	record := recordOf(s, number)
	if thread.Get("state") != "open" || !thread.Has("pull_request") || !names[config.LabelPR] ||
		record.Truthy("stop_requested") {
		return nil
	}
	if IsHuman(names) {
		human[number] = KeptBy(names)
		return nil
	}
	if other := Owner(thread); other != nil {
		others[number] = other.Name
		return nil
	}
	reserved := OwnReviewOf(record)
	queuedAt := py.OrStr(reserved.Get("since"), py.OrStr(record.Get("queued_at"), ""))
	c := NewCandidate(number, "review", py.Str(thread.GetOr("title", "")), record.Truthy("forced"), queuedAt)
	c.OwnReview = true
	c.Difficulty = DifficultyOf(names, CarriedDifficulty(record))
	c.Escalated = EscalatedOf(recordOf(s, OwnerItem(s, number))) != nil
	votes := record.Obj("votes")
	c.Builder = py.OrStr(votes.Get("builder"), "")
	c.BuiltBy = reserved.Str("provider")
	c.BuiltOn = reserved.Str("model")
	c.Owner = reserved.Str("provider")
	c.Priority = PriorityTier(names)
	c.ReviewTiers = reviewrule.Shipping(c.Difficulty)
	c.BotPR = true
	c.RoundsUsed = py.MustInt(py.Or(reserved.Get("rounds_used"), py.Or(record.Get("verdict_rounds"), 0)))
	c.RoundTier = py.OrStr(reserved.Get("round_tier"), py.OrStr(record.Get("round_tier"), ""))
	c.Waiting = names[config.LabelWaiting]
	hold := record.Obj("hold")
	c.WasHeld = hold != nil
	if c.Waiting && hold != nil && !hold.Truthy("lifted") {
		c.HoldSince = py.OrStr(hold.Get("since"), "")
	}
	c.Continues = Continues(record)
	return c
}

func candidateLess(a, b *Candidate) bool {
	if a.Forced != b.Forced {
		return a.Forced
	}
	if a.Priority != b.Priority {
		return a.Priority < b.Priority
	}
	if KindOrder[a.Kind] != KindOrder[b.Kind] {
		return KindOrder[a.Kind] < KindOrder[b.Kind]
	}
	if a.SpotCheck != b.SpotCheck {
		return b.SpotCheck // a spot-check after the other review runs (#2748)
	}
	if a.QueuedAt != b.QueuedAt {
		return a.QueuedAt < b.QueuedAt
	}
	return a.Number < b.Number
}

func sortedNumbers[V any](m map[int]V) []int {
	out := make([]int, 0, len(m))
	for n := range m {
		out = append(out, n)
	}
	sort.Ints(out)
	return out
}
