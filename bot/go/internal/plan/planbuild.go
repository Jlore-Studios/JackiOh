package plan

// One run plans and builds when the same lane will build (#6046; `plan_and_build`).
//
// A planner cannot be told who builds its plan, since the builder is assigned after it; but an item planned
// in a lane of its planner's own subscription (`inLanePlan`) is built there next, on the model that planned
// it. With `plan_and_build` on, that item is claimed as one build that plans first, on that seat: the work job
// reads the plan as it does after any planning call, and the session that planned goes on to build
// (`work.Worker.chainFrom`). Where another model of the subscription only builds (#8718), that one builds it in
// the same run, in a session of its own. The run still stops at its plan when the planner rates the item above its seat,
// when the plan leaves the bot nothing it may build, and for an item a person wants to read first
// (`config.LabelPlanFirst`, `work.Worker.readFirst`).

import (
	"fmt"

	"github.com/Jlore-Studios/JackiOh/bot/go/internal/config"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/hctx"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/pyjson"
	"github.com/Jlore-Studios/JackiOh/bot/go/internal/queue"
)

// PlanBuilds is: an item planned now in its planner's own lane is planned and built by one run (#6046):
// `plan_and_build` is on, and its plan would chain into its build there anyway (`PlanChains`).
func PlanBuilds(cfg *config.Config, c *queue.Candidate) bool {
	return cfg.PlanAndBuild && PlanChains(cfg, c)
}

// planRoles is what a planning run of `c` in its planner's own lane costs its subscription (`Fits`): the
// plan, and the build too when the same run builds it.
func planRoles(cfg *config.Config, c *queue.Candidate) []string {
	if PlanBuilds(cfg, c) {
		return []string{"plan", "build"}
	}
	return []string{"plan"}
}

// planAndBuild is the one run that plans and builds `c` in place of `planned`, its planning run in a lane of
// its own subscription (`inLanePlan`): a build that plans first, the planner's seat building what it planned (or
// the subscription's seat that only builds, `providers.Pool.BuilderFor`, #8718),
// with the run's own reviewer and runner as any build has them (`Assign`). `planned` itself where
// `PlanBuilds` does not hold.
func planAndBuild(ctx *hctx.Context, state *pyjson.Object, c *queue.Candidate, planned *Assignment, lanes *Lanes) *Assignment {
	if planned == nil || !PlanBuilds(ctx.Cfg, c) {
		return planned
	}
	seat := planned.Plan
	builder := ctx.Cfg.Pool.BuilderFor(seat, queue.BuildFloor(c))
	what := "plans it"
	if !c.Rated {
		what = "rates and plans it"
	}
	how := "builds it in the same run and session: one lane, one model, the code read once"
	if builder != seat {
		how = fmt.Sprintf("%s builds it in the same run, in a fresh session: one lane", builder.Describe())
	}
	return &Assignment{Provider: seat.Provider, Action: "build", Difficulty: c.Difficulty, Plan: seat, Build: builder,
		Review: RunReviewer(ctx.Cfg.Pool, seat.Provider, c.Difficulty),
		RunsOn: RunnerFor(ctx, state, seat.Provider, lanes, "build"),
		Notes: []string{fmt.Sprintf("#%d: needs a plan; %s %s in a lane of `%s` and, unless the plan stops it, "+
			"%s", c.Number, seat.Describe(), what, seat.Provider.ID, how)}}
}
