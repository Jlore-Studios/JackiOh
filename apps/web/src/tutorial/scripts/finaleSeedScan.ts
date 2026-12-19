// TEMPORARY (#8144): scans tg-finale-N seeds for one the finale suite passes on, now that Vainglorious's
// Call to Chaos editions join the pool the lesson's random effects draw from. Removed before merge.

import { registeredCatalog } from "@jackioh/engine";

import { TUTORIAL_BUBBLES_PER_MOVE_MAX } from "../config.ts";
import { playLesson, type LessonPolicy } from "../harness.ts";
import { lessonById } from "../lessons.ts";
import { barredPlays, gotItRuns, stepsOf } from "./testkit.ts";

const SHOWPIECES: readonly string[] = ["Legendary", "Mythic"];
const OTHER_POLICIES: readonly LessonPolicy[] = ["coach-passive", "autopilot", "reckless"];

/** Why `seed` fails the finale suite's seed-bound checks, empty when it passes them all. */
export function finaleSeedProblems(seed: string, full: boolean): string[] {
  const lesson = lessonById("finale");
  if (lesson === undefined) return ["no lesson"];
  const catalog = registeredCatalog();
  const human = lesson.humanSeat;
  const problems: string[] = [];
  const coach = playLesson("finale", { policy: "coach", seed });
  if (coach.winner !== human) problems.push("coach loses");
  if (coach.view.result?.reason === "turn-cap") problems.push("turn cap");
  if (coach.humanTurns > 12) problems.push(`turns ${String(coach.humanTurns)}`);
  if (!coach.coach.finished) problems.push("coach unfinished");
  const shown = coach.shown.map((entry) => entry.id);
  for (const step of coach.script.steps) {
    if (!shown.includes(step.id)) problems.push(`${step.id} unshown`);
    if (step.final === true ? coach.outcomes[step.id] !== undefined : coach.outcomes[step.id] !== "done")
      problems.push(`${step.id} ${String(coach.outcomes[step.id])}`);
  }
  for (const id of lesson.discoveries) if (!coach.coach.found.includes(id)) problems.push(`${id} unfound`);
  if (coach.humanActions.some((entry) => entry.refused !== null)) problems.push("refused");
  if (barredPlays(coach).length > 0) problems.push("barred");
  if (gotItRuns(coach).runs.some((run) => run.length > TUTORIAL_BUBBLES_PER_MOVE_MAX)) problems.push("got-it run");
  const plays = stepsOf(coach)
    .flatMap((step) => step.events)
    .filter((event) => event.type === "cardPlayed" && event.player === human);
  const played = new Set(plays.map((event) => (event.type === "cardPlayed" ? event.defId : "")));
  for (const id of lesson.humanDeck.filter((card) => SHOWPIECES.includes(catalog[card]?.rarity ?? "")))
    if (!played.has(id)) problems.push(`${id} unplayed`);
  if (problems.length > 0 || !full) return problems;
  for (const policy of OTHER_POLICIES) {
    const run = playLesson("finale", { policy, seed });
    if (run.winner !== human || run.view.result?.reason === "turn-cap" || !run.coach.finished || barredPlays(run).length > 0)
      problems.push(`${policy} fails`);
  }
  for (let n = 1; n <= 8; n += 1) {
    const run = playLesson("finale", { policy: "random", seed, policySeed: `finale:random:${String(n)}` });
    if (run.winner !== human || !run.coach.finished || barredPlays(run).length > 0) problems.push(`random ${String(n)} fails`);
  }
  return problems;
}
