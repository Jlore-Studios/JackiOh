// Package reviewrule is bot/harness/review_rule.py.
//
// The review rule: which approvals a commit needs before it ships. The deliver job counts the votes
// against it (`deliver.py`), and the router uses it to pick a review run's reviewer
// (`plan.review_seat`), so the two cannot disagree.
//
// A commit ships when no model's rejection of it stands and its lane's final audit approved it
// (#725, #2748): one approval from a medium or strong model for a medium item, one strong model's
// (Opus) for a hard item. The approval may come from any subscription, the builder's own included
// (the owner's decision of 2026-11-02): the run's own adversarial reviewer, a fresh session on the
// builder's lane, ships the commit it approves, so an item normally ships at the end of its own
// build or revision run. Only when those rounds end without an approval does a review run audit
// it, on another subscription of the item's tier when one is free and on its own when none is
// (`plan.ReviewSeat`). Approvals count per review, never per family. A weak approval never ships
// anything; it is a finding round, not a vote. Nor, on a subscription with `self_approval: false`, does a
// medium model's approval of a build its own family made (`SelfApproval`, #8157): a Muse build its own
// Muse lane approved goes on to a final audit by another family (Claude). Votes record the subscription whose run built the
// head (`built_by`) and each review's (`provider`), so the statistics and the after-merge
// spot-check (`spotcheck`) can tell a head its own lane approved from one another subscription
// did. A commit whose votes were recorded before #2748 names no builder subscription and keeps the
// rule it was reviewed under: one strong approval (`Counted`, `Tiers`).
//
// A commit that met the rule is recorded as cleared. When `main` then leaves it with conflicts, the
// clearance carries to the revision that resolves them (`carried`), so no review run is needed
// again: the revision started from the cleared commit, changed nothing but the files the merge left
// conflicted, and its own run's adversarial reviewer (medium or strong) approved it
// (`deliver._carry`). A revision that changed anything more goes back under the rule above.
package reviewrule

import (
	"fmt"
	"slices"
	"strings"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
)

// Summary is the rule in one line, for prompts, comments and the status issue.
var Summary string = "its lane's final audit (a medium or strong model's approval for a medium item, " +
	"a strong model's for a hard one, its builder's own lane's included unless its subscription turns " +
	"`self_approval` off)"

// Shipping is the tiers whose approval ships an item of `difficulty`, weakest first (#2748).
func Shipping(difficulty string) []string {
	if difficulty == "hard" {
		return []string{"strong"}
	}
	return []string{"medium", "strong"}
}

// Recorded is whether `votes` names the subscription whose run built its head (`built_by`), as
// votes written since #2748 do.
func Recorded(votes *pyjson.Object) bool {
	_, ok := votes.Get("built_by").(string)
	return ok
}

// Tiers is the tiers whose approval of this head would count, weakest first: `Shipping`, or for
// votes from before #2748 the strong tier alone.
func Tiers(votes *pyjson.Object, difficulty string) []string {
	if !Recorded(votes) {
		return []string{"strong"}
	}
	return Shipping(difficulty)
}

// Counted is the tiers of the head's approvals that count toward the rule, one per review, from any
// subscription, the builder's own included (#2748). Votes from before #2748 count their strong
// approvals alone (`Tiers`).
func Counted(votes *pyjson.Object, familyTier func(string) string) []string {
	return CountedFor(votes, familyTier, nil)
}

// CountedFor is `Counted` where `selfApproves` says, for the subscription whose run built the head
// (`built_by`), whether a medium model of its own family may ship it (`self_approval` in providers.json,
// #8157); nil lets every one.
func CountedFor(votes *pyjson.Object, familyTier func(string) string, selfApproves func(string) bool) []string {
	found := []string{}
	reviews, isList := votes.Get("reviews").([]any)
	if !Recorded(votes) || !isList {
		for _, a := range Approvals(votes, familyTier) {
			if a[1] == "strong" {
				found = append(found, a[1])
			}
		}
		return found
	}
	builder := py.OrStr(votes.Get("builder"), "")
	gated := selfApproves != nil && !selfApproves(py.OrStr(votes.Get("built_by"), ""))
	for _, r := range pyjson.Objs(reviews) {
		family := py.OrStr(r.Get("family"), "")
		tier := py.OrStr(r.Get("tier"), "")
		if tier == "" {
			tier = familyTier(family)
		}
		if gated && SelfApproval(builder, family, tier) {
			continue // a finding round, not a vote (#8157)
		}
		found = append(found, tier)
	}
	return found
}

// SelfApproval is whether an approval by a seat of `family` at `tier` is a medium model approving its own
// family's build (`builder`, the family whose run built the head; "" when no bot run did), which counts toward
// no tier when the building subscription says `self_approval: false` (#8157, the four Muse ones). Muse approved 93% of its own builds at their first review, yet the after-merge
// spot-check found blocking problems in 18 of the 54 Muse builds it read (2026-11-30 to 2026-12-17), against 4
// of 27 medium Claude builds that Opus approved. A strong model's approval of its own family's build (Opus of Sonnet's) still
// counts, and so does a medium model's of another family's.
func SelfApproval(builder, family, tier string) bool {
	return tier == "medium" && builder != "" && family == builder
}

// StrongFrom is the subscription of each strong review that approved the head, one per review ("" when the
// review names none).
func StrongFrom(votes *pyjson.Object, familyTier func(string) string) []string {
	found := []string{}
	reviews, _ := votes.Get("reviews").([]any)
	for _, r := range pyjson.Objs(reviews) {
		tier := py.OrStr(r.Get("tier"), "")
		if tier == "" {
			tier = familyTier(py.OrStr(r.Get("family"), ""))
		}
		if tier == "strong" {
			found = append(found, py.OrStr(r.Get("provider"), ""))
		}
	}
	return found
}

// Approvals is each approval of the head as (family, tier), one per review. A record kept before
// reviews were counted one by one holds one per approving family (`family_tier`).
func Approvals(votes *pyjson.Object, familyTier func(string) string) [][2]string {
	found := [][2]string{}
	if reviews, ok := votes.Get("reviews").([]any); ok {
		for _, r := range pyjson.Objs(reviews) {
			family := py.OrStr(r.Get("family"), "")
			tier := r.Get("tier")
			shown := ""
			if pyjson.Truthy(tier) {
				shown = py.Str(tier)
			} else {
				shown = familyTier(family)
			}
			found = append(found, [2]string{family, shown})
		}
		return found
	}
	tiers := votes.Obj("tiers")
	for _, f := range py.Each(votes.Get("approvals")) {
		var tier any
		if key, ok := f.(string); ok {
			tier = tiers.Get(key)
		}
		shown := ""
		if pyjson.Truthy(tier) {
			shown = py.Str(tier)
		} else {
			shown = familyTier(py.Str(f))
		}
		found = append(found, [2]string{py.Str(f), shown})
	}
	return found
}

// Met is whether approvals at these tiers (`Counted`) let an item of `difficulty` ship (#2748).
func Met(tiers []string, difficulty string) bool {
	for _, t := range tiers {
		if slices.Contains(Shipping(difficulty), t) {
			return true
		}
	}
	return false
}

// Carried is whether the head carries a cleared commit's clearance across a conflict resolution,
// and its own run's reviewer approved it: that one approval is enough.
func Carried(votes *pyjson.Object) bool {
	return votes.Truthy("carried") && votes.Truthy("approvals")
}

// Reachable is whether reviewers of the `available` tiers could still take the head to the rule.
func Reachable(tiers []string, available []string, difficulty string) bool {
	if Met(tiers, difficulty) {
		return true
	}
	return Met(available, difficulty)
}

func Missing(votes *pyjson.Object, difficulty string) string {
	switch {
	case !Recorded(votes):
		return "one strong model's final audit (Opus)"
	case difficulty == "hard":
		return "one strong model's approval (Opus) in a final audit, another subscription's when one is " +
			"free or else its own"
	}
	return "one medium or strong model's approval in a final audit, another subscription's when one is free " +
		"or else its own"
}

// Who is "`gemini` (medium), `muse` (medium) twice": the approvals so far, a family's repeats together.
func Who(approved [][2]string) string {
	var order [][2]string
	count := map[[2]string]int{}
	for _, a := range approved {
		if _, ok := count[a]; !ok {
			order = append(order, a)
		}
		count[a]++
	}
	parts := make([]string, len(order))
	for i, a := range order {
		times := ""
		switch n := count[a]; n {
		case 1:
		case 2:
			times = " twice"
		default:
			times = fmt.Sprintf(" %d times", n)
		}
		parts[i] = fmt.Sprintf("`%s` (%s)%s", a[0], a[1], times)
	}
	return strings.Join(parts, ", ")
}
