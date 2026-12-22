package plan

import (
	"fmt"
	"slices"
	"strconv"
	"strings"
	"time"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/clock"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/herr"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/providers"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/py"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/queue"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/reviewrule"
)

// Assignment is one run's work: its subscription, and the seat each role runs on there.
// `action` is `plan` (a planning run of its own), `build`, `revise` or `review` (a review run).
type Assignment struct {
	Provider   *providers.Provider
	Action     string
	Difficulty string
	// A planning session before the build, in this run.
	Plan *providers.Seat // default: None
	// The builder (and its fixes).
	Build *providers.Seat // default: None
	// The reviewer: in a build or revise run, its own adversarial reviewer (None hands the change
	// to a review run); in a review run, the one reviewing.
	Review *providers.Seat // default: None
	Notes  []string        // default: field(default_factory=list)
	RunsOn string          // default: ""
	// Why the item leaves its owner for this subscription, when it does (`Owning`'s `Gone`): the
	// claim records it as the new owner's `owner_why` (#2748).
	OwnerWhy string // default: ""
	// A review run that is the change's own review (#2748, 2026-11-02): the model that built it reviews it
	// (`Review`) and fixes what it finds (`Build`), in the same run (#2903).
	OwnReview bool // default: False
	// A planning run in a lane of its own subscription, not the planning lane (#2903, `InLanePlanners`): its
	// delivery keeps the lane for the item's build on the same model (`queue.BuildNextKey`).
	InLane bool // default: False
}

// LaneAction is what the run counts as in the lanes (`Lanes.WithRun`): a planning run in a lane of its own
// subscription (`InLane`) holds that lane as a build does.
func (x *Assignment) LaneAction() string {
	if x.Action == "plan" && x.InLane {
		return "build"
	}
	return x.Action
}

// FillsIn is: it runs in another subscription's lane, on its fill-in runners
// (`Provider.fill_in`).
func (x *Assignment) FillsIn() bool {
	fill := x.Provider.FillIn
	return fill != nil && x.RunsOn == fill.RunsOn
}

// Describe is plan.Assignment.describe.
func (x *Assignment) Describe() string {
	var parts []string
	for _, role := range []struct {
		name string
		seat *providers.Seat
	}{{"plan", x.Plan}, {"build", x.Build}, {"review", x.Review}} {
		if role.seat != nil {
			parts = append(parts, role.name+" on "+role.seat.Describe())
		}
	}
	if x.Build != nil && x.Review == nil && x.Action != "review" {
		parts = append(parts, "review in a review run")
	}
	if len(parts) == 0 {
		return "on " + x.Provider.Describe()
	}
	return strings.Join(parts, "; ")
}

// seatDict is `seat.to_dict() if seat else None`.
func seatDict(seat *providers.Seat) any {
	if seat == nil {
		return nil
	}
	return seat.ToDict()
}

// Seats is what the model job runs each role on (`work.py`).
func (x *Assignment) Seats() *pyjson.Object {
	return pyjson.New("plan", seatDict(x.Plan), "build", seatDict(x.Build),
		"review", seatDict(x.Review))
}

// FreeProviders is plan.free_providers.
func FreeProviders(ctx *hctx.Context, state *pyjson.Object, lanes *Lanes, role string, forced bool, quietOK string) []*providers.Provider {
	return filter(ctx.Cfg.Pool.Ordered(), func(p *providers.Provider) bool {
		return Usable(ctx, state, p, lanes, role, forced, quietOK)
	})
}

// Balance is a subscription's place in the load balancer (`balance`): minus its room in steps,
// then the runs it holds. Lower goes first.
type Balance map[string][2]int

// Level is LEVEL: every subscription's place while the load balancer is off: all level, so the
// usage order decides.
var Level = [2]int{0, 0}

// place is `spread.get(provider_id, LEVEL)`.
func (b Balance) place(providerID string) [2]int {
	if at, ok := b[providerID]; ok {
		return at
	}
	return Level
}

// Balance_ is plan.balance: the load balancer (`balance` in providers.json). Among seats the usage order alone
// would rank, the subscription with the most room under its caps (`providers.room`, in steps of
// `BALANCE_STEP`) goes first, then the one holding the fewest runs. Empty when it is off.
func Balance_(ctx *hctx.Context, state *pyjson.Object, lanes *Lanes) Balance {
	pool := ctx.Cfg.Pool
	if !pool.Balance {
		return Balance{}
	}
	at := ctx.Now()
	spread := Balance{}
	for _, provider := range pool.Ordered() {
		room := providers.Room(provider, providers.PeekRecord(state, provider.ID), at, ctx.Cfg.Timezone)
		held := lanes.Count(provider.ID) + lanes.PlanningBy(provider.ID)
		spread[provider.ID] = [2]int{-py.Round(room / providers.BalanceStep), held}
	}
	return spread
}

// Ranked is `seats` in the order the router tries them: the load balancer's (`spread`), then
// the usage order (`priority`), then the tier's own preference order.
func Ranked(pool *providers.Pool, seats []*providers.Seat, spread Balance /* = None */) []*providers.Seat {
	order := map[string]int{}
	for i, name := range pool.Priority {
		order[name] = i
	}
	return py.SortedBy(seats, func(seat *providers.Seat) []any {
		place, ok := order[seat.Provider.ID]
		if !ok {
			place = len(order)
		}
		return []any{spread.place(seat.Provider.ID), place, seat.Rank}
	})
}

// seatKey is `(TIER_RANK[s.tier], s.rank)`.
func seatKey(seat *providers.Seat) []any { return []any{tierRank[seat.Tier], seat.Rank} }

// BuilderSeat is who builds an item of `difficulty`: the first free seat in the lane's tier order (#695), on
// its weakest seat that meets the tier, with a note when that seat is above it. One lane, one owner (#725,
// #2748): an item stays with the subscription that owns it (`avoid`, `queue.OwnerOf`) when that one can build
// it. A revision that answers a final audit (`audit_tier`) is the auditor's own fix (`deliver.SecondReview`,
// #2748 section 4), on its seat of the audit's tier.
func BuilderSeat(pool *providers.Pool, offered []*providers.Provider, difficulty string, avoid string /* = "" */, auditTier string /* = "" */, spread Balance /* = None */) (*providers.Seat, string) {
	return builderSeat(pool, offered, difficulty, config.MinTier[config.AsDifficulty(difficulty)], avoid, auditTier, spread)
}

// builderSeat is `BuilderSeat` for an item that a seat of at least `floor` builds (`queue.BuildFloor`: an
// escalated item's is above its difficulty's).
func builderSeat(pool *providers.Pool, offered []*providers.Provider, difficulty, floor, avoid, auditTier string, spread Balance) (*providers.Seat, string) {
	ownFloor := floor
	if auditTier != "" && rankOr(auditTier, -1) > rankOr(floor, -1) {
		ownFloor = auditTier
	}
	floorOf := func(provider *providers.Provider) string {
		if avoid != "" && provider.ID == avoid {
			return ownFloor
		}
		return floor
	}
	builds := func(provider *providers.Provider, seat *providers.Seat) bool {
		return seat.Does("build") && providers.TierAtLeast(seat.Tier, floorOf(provider))
	}
	buildingSeats := func(provider *providers.Provider) []*providers.Seat {
		return filter(pool.Seats(provider), func(seat *providers.Seat) bool { return builds(provider, seat) })
	}

	weakestKey := func(provider *providers.Provider) []any {
		seats := buildingSeats(provider)
		if len(seats) == 0 {
			return []any{len(tierRank), 0}
		}
		return seatKey(py.MinBy(seats, seatKey))
	}

	ownerFirst := slices.ContainsFunc(offered, func(p *providers.Provider) bool {
		return p.ID == avoid && !p.BuildLast && len(buildingSeats(p)) > 0
	})
	base := filter(offered, func(p *providers.Provider) bool { return p.ID != avoid })
	if ownerFirst {
		base = offered
	}
	order := py.SortedBy(base, func(provider *providers.Provider) []any {
		place := slices.Index(pool.Priority, provider.ID)
		if place < 0 {
			place = len(pool.Priority)
		}
		return []any{weakestKey(provider), provider.BuildLast, spread.place(provider.ID), place}
	})
	if ownerFirst {
		owned := filter(order, func(p *providers.Provider) bool { return p.ID == avoid })
		order = append(owned, filter(order, func(p *providers.Provider) bool { return p.ID != avoid })...)
	}
	type candidateSeats struct {
		provider *providers.Provider
		seats    []*providers.Seat
	}
	usable := make([]candidateSeats, 0, len(order))
	for _, provider := range order {
		usable = append(usable, candidateSeats{provider, buildingSeats(provider)})
	}
	for index, entry := range usable {
		provider, seats := entry.provider, entry.seats
		if len(seats) == 0 {
			continue
		}
		seat := py.MinBy(seats, seatKey)
		prefix := ""
		if ownerFirst && provider.ID == avoid {
			prefix = fmt.Sprintf("its owner `%s` keeps it: one lane, one owner. ", avoid)
		}
		if seat.Tier == floorOf(provider) {
			return seat, py.Rstrip(prefix)
		}
		var later []string
		for _, rest := range usable[index+1:] {
			for _, s := range rest.seats {
				if s.Tier == floor {
					later = append(later, s.Describe())
				}
			}
		}
		if len(later) > 0 {
			return seat, prefix + fmt.Sprintf("built on %s though difficulty:%s allows %s: the tier "+
				"order puts `%s` before %s", seat.Tier, difficulty, floor, provider.ID,
				strings.Join(later, ", "))
		}
		var names []string
		for _, entry := range pool.TierEntries(floor) {
			names = append(names, entry.Model)
		}
		models := strings.Join(names, ", ")
		if models == "" {
			models = "none listed"
		}
		return seat, prefix + fmt.Sprintf("stepped up from %s to %s to build it: no %s-tier model "+
			"(%s) is free now", floor, seat.Tier, floor, models)
	}
	return nil, ""
}

// LanePlanners is the planning lane's planners: every seat of at least medium of each subscription that may
// plan now, strong ones first, within a tier the one holding the fewest plans first, then the load balancer's
// and the usage order. `Pairs` gives each item the weakest that meets its plan floor (`queue.plan_floor`): a
// medium or unrated item goes to a medium planner first (#2748), a hard item to a strong one only. A planning
// run takes none of its subscription's lanes, but it takes a runner (`machine_full`, `Lanes.free`, #1455). A
// plan is no short call (an Opus planner spent 20 minutes on #37), so it starts only `start_headroom` under
// each cap.
func LanePlanners(ctx *hctx.Context, state *pyjson.Object, lanes *Lanes, forced bool, quietOK string) []*providers.Seat {
	if lanes.PlanFree() <= 0 {
		return nil
	}
	cfg := ctx.Cfg
	var seats []*providers.Seat
	for _, provider := range cfg.Pool.Ordered() {
		own := filter(cfg.Pool.Seats(provider), func(seat *providers.Seat) bool {
			return seat.Does("plan") && providers.TierAtLeast(seat.Tier, "medium")
		})
		if len(own) == 0 || !slices.Contains(provider.Roles, "plan") {
			continue
		}
		planning := lanes.PlanningBy(provider.ID)
		if planning >= lanes.LanesOf(provider) {
			continue
		}
		if (provider.QuietCheck || pyjson.Truthy(provider.Limits.Stops())) && lanes.Full(provider) {
			continue // a guarded or capped subscription: its plans take its own lanes (`Lanes.used`)
		}
		if MachineFull(cfg.Pool, provider, lanes) || FillInFull(cfg.Pool, provider, lanes) {
			continue
		}
		if !cfg.Pool.OnMachine(provider.ID) && lanes.Free() <= 0 {
			continue // GitHub's lanes are full, and a planning run there takes one (#1455)
		}
		if quietHolds(cfg, provider, forced, quietOK) {
			continue
		}
		if providers.Availability(provider, state, ctx.Now(), cfg.Timezone, cfg.Secrets,
			forced, true) == "" {
			seats = append(seats, own...)
		}
	}
	return py.SortedBy(Ranked(cfg.Pool, seats, Balance_(ctx, state, lanes)), func(seat *providers.Seat) []any {
		return []any{-tierRank[seat.Tier], lanes.PlanningBy(seat.Provider.ID)}
	})
}

// InLanePlanners is the planners that may plan an item in a lane of their own subscription (#2903), so its
// build and own review run follow in that lane on the same model: every seat of at least medium of each
// subscription that plans and builds, may start a build now (`Usable`) and has a lane of its own free
// (`Lanes.Full`), in the load balancer's and the usage order. Not a `build_last` subscription (claude-2).
func InLanePlanners(ctx *hctx.Context, state *pyjson.Object, lanes *Lanes, forced bool, quietOK string) []*providers.Seat {
	cfg := ctx.Cfg
	if !cfg.OwnReviewRun || lanes.PlanLimit <= 0 {
		return nil
	}
	var seats []*providers.Seat
	for _, provider := range cfg.Pool.Ordered() {
		if provider.BuildLast || !slices.Contains(provider.Roles, "plan") || lanes.Full(provider) ||
			!Usable(ctx, state, provider, lanes, "build", forced, quietOK) {
			continue
		}
		seats = append(seats, filter(cfg.Pool.Seats(provider), func(seat *providers.Seat) bool {
			return seat.Does("plan") && providers.TierAtLeast(seat.Tier, "medium")
		})...)
	}
	return Ranked(cfg.Pool, seats, Balance_(ctx, state, lanes))
}

// PlanChains is: an item planned now may be planned in its planner's own lane and built there next on the same
// model (#2903): a plain build of the night bot's (`own_review_run`). Not a split, nor an item planned in its
// description (`plan_in_issue`).
func PlanChains(cfg *config.Config, c *queue.Candidate) bool {
	return cfg.OwnReviewRun && c.Kind == "build" && c.Mode == ""
}

// inLanePlan is the planning run `c` gets in a lane of its own subscription (#2903), or nil: the weakest of
// `seats` (`InLanePlanners`) that meets both its plan floor and the tier that builds it, in the tier's own
// order; its owner's first when it has one.
func inLanePlan(c *queue.Candidate, seats []*providers.Seat, owner string) *Assignment {
	build := queue.BuildFloor(c)
	fitting := py.SortedBy(filter(seats, func(s *providers.Seat) bool {
		return providers.TierAtLeast(s.Tier, queue.PlanFloor(c)) && providers.TierAtLeast(s.Tier, build)
	}), func(s *providers.Seat) []any { return []any{tierRank[s.Tier], s.Rank} })
	if len(fitting) == 0 {
		return nil
	}
	seat := fitting[0]
	if own := filter(fitting, func(s *providers.Seat) bool { return s.Provider.ID == owner }); owner != "" && len(own) > 0 {
		seat = own[0]
	}
	what := "writes it"
	if !c.Rated {
		what = "rates and plans it"
	}
	return &Assignment{Provider: seat.Provider, Action: "plan", Difficulty: c.Difficulty, Plan: seat, InLane: true,
		Notes: []string{fmt.Sprintf("#%d: needs a plan; %s %s in a lane of `%s`, which its build then takes",
			c.Number, seat.Describe(), what, seat.Provider.ID)}}
}

// plannersSeat is the seat a build of `c` runs on when its planner's subscription builds it (#2903): the model
// that wrote its plan (`queue.PlanModelKey`), on `builder`'s subscription, when that subscription planned and
// owns it and the model may build it; else nil. Only where `PlanChains` holds.
func plannersSeat(cfg *config.Config, c *queue.Candidate, builder *providers.Seat) *providers.Seat {
	if !PlanChains(cfg, c) || c.PlanModel == "" || c.PlannedBy == "" || builder.Provider.ID != c.PlannedBy ||
		c.Owner != c.PlannedBy || !queue.PlanMeets(c) {
		return nil
	}
	seat := cfg.Pool.Seat(c.PlannedBy, c.PlanModel)
	if seat == nil || !providers.TierAtLeast(seat.Tier, queue.BuildFloor(c)) ||
		cfg.Pool.BuilderFor(seat, queue.BuildFloor(c)) != seat {
		return nil // or a seat of the subscription that only builds takes it (#8718), as `BuilderSeat` says
	}
	return seat
}

func turnSeat(cfg *config.Config, c *queue.Candidate, builder *providers.Seat) *providers.Seat {
	if c.Kind != "revise" || !c.TurnNext || c.TurnModel == "" || builder.Provider.ID != c.Owner {
		return nil
	}
	seat := cfg.Pool.Seat(c.Owner, c.TurnModel)
	if seat == nil || !providers.TierAtLeast(seat.Tier, queue.BuildFloor(c)) {
		return nil
	}
	return seat
}

func askedSeat(cfg *config.Config, c *queue.Candidate, builder *providers.Seat) *providers.Seat {
	if c.Resumes == "" || c.AskedModel == "" || builder.Provider.ID != c.Owner {
		return nil
	}
	seat := cfg.Pool.Seat(c.Owner, c.AskedModel)
	if seat == nil || !providers.TierAtLeast(seat.Tier, queue.BuildFloor(c)) {
		return nil
	}
	return seat
}

// RunReviewer is a build or revise run's own adversarial reviewer: its strongest seat of at least medium, or
// None, and the change goes to a review run. (A hard item's builder is strong, so its own reviewer is too.)
func RunReviewer(pool *providers.Pool, provider *providers.Provider, difficulty string) *providers.Seat {
	if !slices.Contains(provider.Roles, "review") {
		return nil
	}
	return pool.BestSeat(provider, "medium")
}

// ReviewSeat is a review run's reviewer: the lane's final audit (#725), which an item gets only when its own
// run's reviewer did not approve it. It tries the tiers whose approval ships the head (`review_rule.tiers`),
// weakest first: a medium item takes a medium seat, then a strong one; a hard item waits for a strong seat.
// Any subscription's approval ships the head (2026-11-02, #2748), so the one whose run built it
// (`candidate.built_by`) may review it, but within a tier every other subscription goes first; then a family
// that has not approved the head yet, then the tier's own order, then the load balancer's. An after-merge
// spot-check (`candidate.spot_check`, strong alone) never goes to the builder's subscription, and puts the one
// whose approval shipped the head (`approved_by`) last.
func ReviewSeat(pool *providers.Pool, offered []*providers.Provider, candidate *queue.Candidate, spread Balance /* = None */) *providers.Seat {
	var seats []*providers.Seat
	for _, provider := range offered {
		if candidate.SpotCheck && candidate.BuiltBy != "" && provider.ID == candidate.BuiltBy {
			continue // a spot-check measures its builder's lane from outside it
		}
		for _, seat := range pool.Seats(provider) {
			if !seat.Does("review") {
				continue
			}
			if candidate.BuiltBy != "" && !pool.SelfApproves(candidate.BuiltBy) &&
				reviewrule.SelfApproval(candidate.Builder, seat.Family(), seat.Tier) {
				continue // its approval would not count (#8157): a Muse build is audited by another family
			}
			seats = append(seats, seat)
		}
	}
	tiers := slices.Clone(candidate.ReviewTiers)
	if len(tiers) == 0 {
		tiers = reviewrule.Shipping(config.AsDifficulty(candidate.Difficulty))
	}
	// A person asking `/harness review <tier>` gets that tier first.
	if (candidate.ReviewFloor == "medium" || candidate.ReviewFloor == "strong") &&
		!slices.Contains(tiers, candidate.ReviewFloor) {
		tiers = append([]string{candidate.ReviewFloor}, tiers...)
	}
	for _, tier := range tiers {
		if candidate.ReviewFloor != "" && !providers.TierAtLeast(tier, candidate.ReviewFloor) {
			continue // a person asked for this tier or stronger (`/harness review strong`)
		}
		found := Ranked(pool, filter(seats, func(seat *providers.Seat) bool { return seat.Tier == tier }), spread)
		found = py.SortedBy(found, func(seat *providers.Seat) []any { // stable: keeps the order
			own := candidate.BuiltBy != "" && seat.Provider.ID == candidate.BuiltBy
			approver := candidate.ApprovedBy != "" && seat.Provider.ID == candidate.ApprovedBy
			return []any{own, approver, slices.Contains(candidate.Approved, seat.Family()), seat.Rank}
		})
		if len(found) > 0 {
			return found[0]
		}
	}
	return nil
}

// Assign is who takes `candidate` now, and on which seats, or None when nobody can.
func Assign(ctx *hctx.Context, state *pyjson.Object, candidate *queue.Candidate, lanes *Lanes, force bool, quietOK string) *Assignment {
	pool := ctx.Cfg.Pool
	forced := force || candidate.Forced

	// Free now, with the room in its 5-hour window that this run spends there (`Fits`, #5337): one too full for
	// it is left to a run that fits, a review or a medium item.
	free := func(role string) []*providers.Provider {
		return filter(FreeProviders(ctx, state, lanes, role, forced, quietOK), func(p *providers.Provider) bool {
			return Fits(ctx, state, p, queue.CostDifficulty(candidate), forced, CostRoles(candidate)...)
		})
	}

	if Reserves(candidate) && !candidate.OwnReview {
		lanes = lanes.Without(candidate.Number)
	}
	spread := Balance_(ctx, state, lanes)
	if candidate.Kind == "review" && candidate.OwnReview {
		return ownReviewer(ctx, state, candidate, lanes.Without(candidate.Number), forced, quietOK)
	}
	if candidate.Kind == "review" {
		seat := ReviewSeat(pool, free("review"), candidate, spread)
		if seat == nil {
			return nil
		}
		return &Assignment{Provider: seat.Provider, Action: "review", Difficulty: candidate.Difficulty,
			Review: seat, RunsOn: RunnerFor(ctx, state, seat.Provider, lanes, "review")}
	}
	builders := free(RoleOf[candidate.Kind])
	floor := queue.PlanFloor(candidate)
	if candidate.Kind == "build" && !queue.PlanMeets(candidate) {
		// It has no plan its difficulty may build from (#317 part 6): the planning lane writes one (the Needs plan
		// stage), or a builder whose own seat meets the plan floor plans it first in its run.
		builders = filter(builders, func(p *providers.Provider) bool {
			return slices.Contains(p.Roles, "plan") && pool.BestSeat(p, floor) != nil
		})
	}
	if candidate.Kind == "revise" && (!candidate.BotPR || candidate.Conflict) {
		// A person's pull request never gets a review run: its reviewer must be in this run. A conflict with `main`
		// lands in SPEC §11 and the rulings index nearly every time, which a weak builder resolved badly (#203,
		// #214, #287): only a builder with a real reviewer in its own run takes one (#317 part 2).
		builders = filter(builders, func(p *providers.Provider) bool {
			return RunReviewer(pool, p, candidate.Difficulty) != nil
		})
	}
	avoid, auditTier := "", ""
	if candidate.Kind == "build" || candidate.Kind == "revise" {
		avoid = candidate.Owner
	}
	if candidate.Kind == "revise" {
		auditTier = candidate.AuditTier
	}
	builder, note := builderSeat(pool, builders, candidate.Difficulty, queue.BuildFloor(candidate), avoid, auditTier, spread)
	if builder == nil {
		return nil
	}
	if seat := plannersSeat(ctx.Cfg, candidate, builder); seat != nil {
		note = py.Strip(fmt.Sprintf("%s its planner builds it on %s, the model that planned it: one lane, one "+
			"model.", note, seat.Describe()))
		builder = seat
	} else if seat := turnSeat(ctx.Cfg, candidate, builder); seat != nil {
		note = py.Strip(fmt.Sprintf("%s its turn came: %s, the model that approved it, merges `main` and "+
			"resolves it.", note, seat.Describe()))
		builder = seat
	} else if seat := askedSeat(ctx.Cfg, candidate, builder); seat != nil {
		if candidate.Resumes == "answer" && candidate.ByJudge {
			note = py.Strip(fmt.Sprintf("%s the decision judge answered its question: %s, the model that asked, "+
				"carries its choice out.", note, seat.Describe()))
		} else if candidate.Resumes == "answer" {
			note = py.Strip(fmt.Sprintf("%s a person answered its question: %s, the model that asked, "+
				"carries the answer out.", note, seat.Describe()))
		} else {
			note = py.Strip(fmt.Sprintf("%s nobody answered its question in time: %s, the model that asked, "+
				"goes ahead on its default.", note, seat.Describe()))
		}
		builder = seat
	}
	var notes []string
	if note != "" {
		notes = []string{fmt.Sprintf("#%d: %s", candidate.Number, note)}
	}
	reviewer := RunReviewer(pool, builder.Provider, candidate.Difficulty)
	runsOn := RunnerFor(ctx, state, builder.Provider, lanes, RoleOf[candidate.Kind])
	if runsOn != "" && runsOn != builder.Provider.RunsOn {
		owners := make([]string, 0, len(builder.Provider.FillIn.Of))
		for _, id := range builder.Provider.FillIn.Of {
			owners = append(owners, "`"+id+"`")
		}
		notes = append(notes, fmt.Sprintf("#%d: `%s` fills a lane of %s, which cannot start work "+
			"now, on `%s`", candidate.Number, builder.Provider.ID, strings.Join(owners, ", "), runsOn))
	}
	if candidate.Kind == "build" && !queue.PlanMeets(candidate) {
		var own *providers.Seat
		if slices.Contains(builder.Provider.Roles, "plan") {
			own = pool.BestSeat(builder.Provider, floor)
		}
		if own == nil {
			return nil
		}
		return &Assignment{Provider: builder.Provider, Action: "build", Difficulty: candidate.Difficulty,
			Plan: own, Build: builder, Review: reviewer, Notes: notes, RunsOn: runsOn}
	}
	return &Assignment{Provider: builder.Provider, Action: candidate.Kind, Difficulty: candidate.Difficulty,
		Build: builder, Review: reviewer, Notes: notes, RunsOn: runsOn}
}

// ownReviewer is who takes `candidate`'s own review run (#2748, 2026-11-02): the subscription whose run built
// the change (`candidate.Owner`), when it may start a run as long as a revision now (`RoleFor`), in the lane
// its build reserved (`lanes` has let that go). The model that built the head (`candidate.BuiltOn`) fixes what
// the review finds (#2903): Sonnet what Sonnet built, Opus a hard item; a reservation from before names no
// model, and its weakest seat at the item's tier does both.
//
// The review is the subscription's strongest seat at or above the item's tier (`RunReviewer`), in the same run
// and lane but never the fix's session (`work.Worker.resumes`). nil when the run cannot start (`Owning` then
// holds it for its owner or hands it off to a final audit).
func ownReviewer(ctx *hctx.Context, state *pyjson.Object, candidate *queue.Candidate, lanes *Lanes, forced bool, quietOK string) *Assignment {
	pool := ctx.Cfg.Pool
	provider := pool.Get(candidate.Owner)
	if provider == nil || cannotTake(pool, provider, candidate) != "" ||
		!Usable(ctx, state, provider, lanes, RoleFor(candidate), forced, quietOK) ||
		!Fits(ctx, state, provider, queue.CostDifficulty(candidate), forced, CostRoles(candidate)...) {
		return nil
	}
	floor := queue.BuildFloor(candidate)
	seat := pool.Seat(provider.ID, candidate.BuiltOn)
	if candidate.BuiltOn == "" || seat == nil || !providers.TierAtLeast(seat.Tier, floor) {
		seat, _ = builderSeat(pool, []*providers.Provider{provider}, candidate.Difficulty, floor, "", "", nil)
	}
	if seat == nil {
		return nil
	}
	reviewer, builder := seat, seat
	if best := RunReviewer(pool, provider, candidate.Difficulty); best != nil &&
		providers.TierAtLeast(best.Tier, seat.Tier) {
		reviewer = best
	}
	notes := []string{fmt.Sprintf("#%d: its own review run: `%s`, whose run built it, reviews it on %s and "+
		"fixes what it finds on %s, the model that built it", candidate.Number, provider.ID,
		reviewer.Describe(), seat.Describe())}
	return &Assignment{Provider: provider, Action: "review", Difficulty: candidate.Difficulty,
		Build: builder, Review: reviewer, Notes: notes, OwnReview: true,
		RunsOn: RunnerFor(ctx, state, provider, lanes, RoleFor(candidate))}
}

// Pair is one item `pairs` yields, with who takes it on which seats.
type Pair struct {
	Candidate  *queue.Candidate
	Assignment *Assignment
}

// Pairs is every queued item that a subscription can take now, with who takes it on which seats, most urgent
// first. (`skipped` is the queue's: the items labelled `human`.) The Python is a generator that works out
// every pair before it yields the first, so a slice is the same.
func Pairs(ctx *hctx.Context, state *pyjson.Object, q []*queue.Candidate, lanes *Lanes, force bool, quietOK string, skipped []string /* = None */) []Pair {
	// Reviews and revisions finish work already begun, so they go before new builds; among builds the harder
	// first, since only the stronger models can take them. A review run unblocks a merge and is short, so it goes
	// before every build or revision (#317 part 9); an after-merge spot-check unblocks nothing, so it goes after
	// every other review run, before the builds (#2748, section 5).
	order := py.SortedBy(q, func(c *queue.Candidate) []any {
		return []any{!(force || c.Forced), c.Kind != "review", c.SpotCheck, c.Priority,
			queue.KindOrder[c.Kind], -difficultyIndex(c.Difficulty), c.QueuedAt, c.Number}
	})
	owning := map[int]*Ownership{}
	for _, c := range order {
		owning[c.Number] = Owning(ctx, state, c, lanes, force, quietOK)
	}
	now := ctx.Now()
	order = filter(order, func(c *queue.Candidate) bool {
		own := owning[c.Number]
		// A build that waits behind work that edits the same files (#6085, `WaitBehind`) is in no pair until
		// `SyncBehind` lifts its wait; one forced never waits.
		behind := c.Kind == "build" && !(force || c.Forced) &&
			queue.FileWaiting(recordOf(state, strconv.Itoa(c.Number)), now)
		return own.Hold == nil && !(c.Waiting && !own.Free) && !behind
	})
	elsewhere := func(c *queue.Candidate, a *Assignment) bool {
		return c.Waiting && a.Provider.ID != owning[c.Number].Owner
	}
	inLane := map[int]*Assignment{}
	if seats := InLanePlanners(ctx, state, lanes, force, quietOK); len(seats) > 0 {
		for _, candidate := range order {
			if !queue.NeedsPlan(candidate) || !PlanChains(ctx.Cfg, candidate) {
				continue
			}
			fitting := filter(seats, func(s *providers.Seat) bool {
				return Fits(ctx, state, s.Provider, queue.CostDifficulty(candidate), force || candidate.Forced,
					planRoles(ctx.Cfg, candidate)...)
			})
			// With `plan_and_build`, the run that plans it there builds it too (#6046, `planAndBuild`).
			a := planAndBuild(ctx, state, candidate, inLanePlan(candidate, fitting, owning[candidate.Number].Owner), lanes)
			if a != nil && !elsewhere(candidate, a) {
				inLane[candidate.Number] = a
			}
		}
	}
	// The Needs plan stage first: a planner on the planning lane, which takes no build lane, plans the items
	// that need a plan, forced ones first, each by a model that meets its plan floor.
	var planning []Pair
	planners := LanePlanners(ctx, state, lanes, force, quietOK)
	if len(planners) > 0 {
		needing := py.SortedBy(filter(order, func(c *queue.Candidate) bool {
			return queue.NeedsPlan(c) && inLane[c.Number] == nil
		}), func(c *queue.Candidate) []any {
			return []any{!(force || c.Forced)}
		})
		for _, candidate := range needing {
			fitting := py.SortedBy(filter(planners, func(s *providers.Seat) bool {
				return providers.TierAtLeast(s.Tier, queue.PlanFloor(candidate)) &&
					Fits(ctx, state, s.Provider, queue.CostDifficulty(candidate), force || candidate.Forced, "plan")
			}), func(s *providers.Seat) []any {
				return []any{tierRank[s.Tier], s.Rank, lanes.PlanningBy(s.Provider.ID)}
			})
			if len(fitting) == 0 {
				continue
			}
			seat := fitting[0]
			if owner := owning[candidate.Number].Owner; owner != "" {
				if own := filter(fitting, func(s *providers.Seat) bool { return s.Provider.ID == owner }); len(own) > 0 {
					seat = own[0]
				}
			}
			what := "writes it"
			if !candidate.Rated {
				what = "rates and plans it"
			}
			assignment := &Assignment{
				Provider: seat.Provider, Action: "plan", Difficulty: candidate.Difficulty, Plan: seat,
				Notes: []string{fmt.Sprintf("#%d: needs a plan; %s %s on the planning lane",
					candidate.Number, seat.Describe(), what)}}
			if elsewhere(candidate, assignment) {
				continue
			}
			handedOff(candidate, assignment, owning[candidate.Number])
			planning = append(planning, Pair{candidate, assignment})
		}
	}
	var found []Pair
	for _, candidate := range order {
		if assignment := inLane[candidate.Number]; assignment != nil {
			handedOff(candidate, assignment, owning[candidate.Number])
			found = append(found, Pair{candidate, assignment})
			continue
		}
		room := lanes
		if Reserves(candidate) {
			room = lanes.Without(candidate.Number)
		}
		if room.Free() <= 0 && room.MachineFree() <= 0 {
			continue
		}
		if assignment := Assign(ctx, state, candidate, lanes, force, quietOK); assignment != nil &&
			!elsewhere(candidate, assignment) {
			handedOff(candidate, assignment, owning[candidate.Number])
			found = append(found, Pair{candidate, assignment})
		}
	}
	planning = py.SortedBy(planning, func(pair Pair) []any { return []any{!(force || pair.Candidate.Forced)} })
	// Own lane first (#2748): a subscription's own work (a paused or cut-off item, a revision of its pull
	// request, an item held for it, or the build its planning run kept its lane for, #2903) goes before new work
	// on it, after the forced plans, so a lane that a run just freed takes its own next while its session can
	// still be resumed.
	ownWork := func(pair Pair) bool {
		c, own := pair.Candidate, owning[pair.Candidate.Number]
		return own.Owner != "" && pair.Assignment.Provider.ID == own.Owner &&
			(c.Kind == "revise" || c.Continues || c.WasHeld || c.OwnReview || c.BuildNext)
	}
	var out, own, plans, rest []Pair
	for _, pair := range planning {
		switch {
		case force || pair.Candidate.Forced:
			out = append(out, pair)
		case ownWork(pair):
			own = append(own, pair)
		default:
			plans = append(plans, pair)
		}
	}
	for _, pair := range found {
		if ownWork(pair) {
			own = append(own, pair)
		} else {
			rest = append(rest, pair)
		}
	}
	return slices.Concat(out, own, plans, rest)
}

func handedOff(c *queue.Candidate, assignment *Assignment, own *Ownership) {
	if own == nil || own.Owner == "" || assignment.Provider.ID == own.Owner {
		return
	}
	why := own.Gone
	if why == "" {
		why = fmt.Sprintf("its owner `%s` cannot take it now", own.Owner)
	}
	assignment.OwnerWhy = why
	assignment.Notes = append(assignment.Notes, fmt.Sprintf("#%d: handed off from its owner `%s` (%s); "+
		"`%s` owns it from this run", c.Number, own.Owner, why, assignment.Provider.ID))
}

// SurveyProvider is the subscription a survey runs on (#4026): one with a lane spare (`spare`, from `Spare`),
// the ones `suggestions.survey_on` names first (#5841), then a strong seat's before a medium one's, then the
// one with the most room and the fewest runs (`Balance_`), then the pool's order. Only a forced one (`/harness suggest --force`) still takes the pool's first.
//
// A survey runs on excess compute alone (#5337): on a subscription whose survey seat is strong, and whose
// 5-hour window holds a survey of one suggestion and, after it, the dearest run work could still need there
// before the reset when anything is `queued`, with its week at or under its even pace (`SurveyExcess`).
func SurveyProvider(ctx *hctx.Context, state *pyjson.Object, lanes *Lanes, force bool, quietOK string,
	spare []SpareLanes, queued bool) *providers.Provider {
	spread := Balance_(ctx, state, lanes)
	surveyOn := ctx.Cfg.SuggestionsSurveyOn
	ranked := py.SortedBy(spare, func(s SpareLanes) []any {
		tier := 2
		if slices.Contains(surveyOn, s.Provider.ID) {
			tier = 0 // the subscriptions `suggestions.survey_on` names survey first (#5841)
		} else if s.Hard {
			tier = 1
		}
		return []any{tier, spread.place(s.Provider.ID)}
	})
	for _, s := range ranked {
		if Usable(ctx, state, s.Provider, lanes, "suggest", force, quietOK) &&
			(force || SurveyExcess(ctx, state, s.Provider, queued) == "") {
			return s.Provider
		}
	}
	if !force {
		return nil
	}
	for _, provider := range ctx.Cfg.Pool.Ordered() {
		if Usable(ctx, state, provider, lanes, "suggest", force, quietOK) {
			return provider
		}
	}
	return nil
}

// SurveyExcess is why `provider` may not run a survey on its excess compute now, or "" when it may (#5337):
// its survey seat is not strong, or its windows have no room for a survey of one suggestion that work would
// leave unused (`SurveyCount`).
func SurveyExcess(ctx *hctx.Context, state *pyjson.Object, provider *providers.Provider, queued bool) string {
	_, why := surveyRoom(ctx, state, provider, queued, 1)
	return why
}

// SurveyCount is how many suggestions, at most `most`, a survey on `provider` may ask for (#6293): what its
// 5-hour window's excess holds (`providers.SurveyRoom`, by `run_costs`), keeping `suggestions.work_reserve`
// of the dearest run free only while something is `queued` that could still come to it; on a spare lane
// nothing queued can start now, and work held for a person (`human`, a blocker) reserves nothing. A
// subscription `suggestions.survey_on` names may always ask for `most` (#5841): Muse surveys and builds what
// it suggests. 0 when it may run none.
func SurveyCount(ctx *hctx.Context, state *pyjson.Object, provider *providers.Provider, queued bool, most int) int {
	count, _ := surveyRoom(ctx, state, provider, queued, most)
	return count
}

func surveyRoom(ctx *hctx.Context, state *pyjson.Object, provider *providers.Provider, queued bool,
	most int) (int, string) {
	pool := ctx.Cfg.Pool
	if slices.Contains(ctx.Cfg.SuggestionsSurveyOn, provider.ID) {
		return most, ""
	}
	if why := surveyOnRecently(ctx, state); why != "" {
		return 0, why
	}
	if seats := pool.Seats(provider); len(seats) == 0 || !providers.TierAtLeast(seats[0].Tier, "strong") {
		return 0, "its survey seat is not strong: surveys run on Opus, as their judge does"
	}
	reserve := 0.0
	if queued {
		reserve = ctx.Cfg.SuggestionsWorkReserve
	}
	return providers.SurveyRoom(provider, providers.PeekRecord(state, provider.ID), ctx.Now(), ctx.Cfg.Timezone,
		pool.RunCosts, reserve, most)
}

// surveyOnRecently is why a subscription `suggestions.survey_on` does not name may not survey yet (#6051):
// one it names is surveying now, or claimed a survey (`suggest.survey_on_at`) under
// `suggestions.fallback_hours` ago. "" once that long has passed, when no claim is on record, or with no
// `fallback_hours`.
func surveyOnRecently(ctx *hctx.Context, state *pyjson.Object) string {
	hours := ctx.Cfg.SuggestionsFallbackHours
	if hours <= 0 || len(ctx.Cfg.SuggestionsSurveyOn) == 0 {
		return ""
	}
	for _, s := range Surveys(state) {
		if slices.Contains(ctx.Cfg.SuggestionsSurveyOn, s.Record.Str("provider")) {
			return "a `suggestions.survey_on` subscription is surveying now; the rest survey only after " +
				strconv.FormatFloat(hours, 'f', -1, 64) + " hours without one (`suggestions.fallback_hours`)"
		}
	}
	at := state.Obj("suggest").Get("survey_on_at")
	if !pyjson.Truthy(at) {
		return ""
	}
	since := ctx.Now().Sub(clock.ParseISOValue(at))
	if since >= time.Duration(hours*float64(time.Hour)) {
		return ""
	}
	return fmt.Sprintf("a `suggestions.survey_on` subscription surveyed %.0f hours ago; the rest survey only "+
		"after %s hours without one (`suggestions.fallback_hours`)", since.Hours(), strconv.FormatFloat(hours, 'f', -1, 64))
}

// Queued is whether the queue holds work the planner may start at all (`queue.Candidates`): not on hold
// (`human`, `tracking`, waiting for another issue). Only such work reserves room a survey may not take
// (`SurveyCount`, #6293).
func Queued(q []*queue.Candidate) bool {
	return len(q) > 0
}

// MachineFull is: `provider` runs on the bot's machine (the night box), and its `machine_parallel` slots are
// all held. GitHub's runners have `max_parallel` of their own.
func MachineFull(pool *providers.Pool, provider *providers.Provider, lanes *Lanes) bool {
	if !pool.OnMachine(provider.ID) {
		return false
	}
	held := 0
	for _, heldID := range lanes.Held {
		if pool.OnMachine(heldID) {
			held++
		}
	}
	return held >= pool.MachineParallel
}

// WhyNone is why each subscription cannot take work now, for the run's summary and `status`.
func WhyNone(ctx *hctx.Context, state *pyjson.Object, lanes *Lanes) string {
	cfg := ctx.Cfg
	var parts []string
	for _, provider := range cfg.Pool.Ordered() {
		if lanes.Full(provider) {
			parts = append(parts, fmt.Sprintf("`%s` is busy", provider.ID))
			continue
		}
		// An idle subscription waits for a build, a revision or a plan, which start only `start_headroom` under each
		// cap (`_usable`, `lane_planners`).
		reason := providers.StartReason(provider, state, ctx.Now(), cfg.Timezone, cfg.Secrets)
		if reason == "" && MachineFull(cfg.Pool, provider, lanes) {
			reason = fmt.Sprintf("waits for room on the machine (%d at once)", cfg.Pool.MachineParallel)
		}
		if reason == "" && FillInFull(cfg.Pool, provider, lanes) {
			reason = fmt.Sprintf("waits for its lane on its box, which `%s` fills now",
				cfg.Pool.FillerOf(provider.ID).ID)
		}
		if reason == "" && provider.QuietCheck && cfg.Quiet.Enabled {
			reason = "waits for its owner to be quiet"
		}
		if reason == "" {
			reason = "is idle, but nothing queued is for it"
		}
		parts = append(parts, fmt.Sprintf("`%s` %s", provider.ID, reason))
	}
	return strings.Join(parts, "; ")
}

func queueOf(ctx *hctx.Context, state *pyjson.Object, item *int, mode string, skipped *[]string) []*queue.Candidate {
	q := queue.Candidates(ctx, state, skipped, nil)
	if item != nil {
		number := *item
		q = filter(q, func(c *queue.Candidate) bool { return c.Number == number })
	}
	if mode == "build" || mode == "revise" || mode == "review" {
		q = filter(q, func(c *queue.Candidate) bool { return c.Kind == mode })
	}
	return q
}

// QuietWaiting is true when another `bot-night` run is waiting for the shared subscription to be quiet, so
// this one should not wait too (each waiting gate reads the usage every ten minutes).
func QuietWaiting(ctx *hctx.Context) bool {
	waiting := false
	if _, failed := herr.Catch[*herr.GitHubError](func() {
		for _, run := range ctx.GH.ListRuns(config.NightWorkflow, "in_progress", 10, false) {
			if py.Str(run.Get("id")) == ctx.Cfg.RunID {
				continue
			}
			for _, job := range ctx.GH.ListJobs(run.Get("id"), false) {
				for _, step := range pyjson.Objs(job.Get("steps")) {
					if eqStr(step.Get("name"), QuietStep) && eqStr(step.Get("status"), "in_progress") {
						waiting = true
						return
					}
				}
			}
		}
	}); failed {
		return false
	}
	return waiting
}
