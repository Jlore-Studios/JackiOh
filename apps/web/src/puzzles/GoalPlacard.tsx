// The goal over a puzzle's board (§17.7, R9689005): an icon, the goal in a few words, its rule, and what is left of it.
// Presentation only (rule 7): it counts what the view shows, and the engine's judge decides (R8352004).

import type { ReactElement } from "react";

import type { PlayerView, SideView } from "@jackioh/shared";

import { formatNumber, t } from "../i18n/i18n.ts";
import { Icon, type IconName } from "../icons/Icon.tsx";
import type { PuzzleGoal } from "../wire/generated/PuzzleGoal.ts";
import { puzzlesTestid } from "./testids.ts";
import { goalWords } from "./words.ts";

const ICONS: Record<PuzzleGoal["kind"], IconName> = {
  lethal: "skull",
  win: "crown",
  clearBoard: "swords",
  clearAll: "blast",
  mirror: "mirror",
  reachHealth: "heart",
  survive: "shield",
};

/** The Units of one side: a GIGA Unit stands in more than one lane. */
function units(side: SideView): number {
  return new Set(side.units.filter((unit) => unit !== null).map((unit) => unit.instanceId)).size;
}

function permanents(side: SideView): number {
  return units(side) + side.backrow.filter((card) => card !== null).length;
}

interface Tally {
  label: string;
  /** As drawn: a count that falls to 0, or a share of the goal. */
  value: string;
  met: boolean;
}

/** What is left of `goal` on the board, for the goals a number says it for. */
function tallyOf(goal: PuzzleGoal, view: PlayerView): Tally | null {
  const down = (label: string, left: number): Tally => ({ label, value: formatNumber(left), met: left <= 0 });
  switch (goal.kind) {
    case "lethal":
      return down(t("Enemy Health"), Math.max(0, view.opponent.hero.health));
    case "clearBoard":
      return down(t("Enemy Units left"), units(view.opponent));
    case "clearAll":
      return down(t("Permanents left"), permanents(view.you) + permanents(view.opponent));
    case "reachHealth":
      return {
        label: t("Your Health"),
        value: `${formatNumber(view.you.hero.health)}/${formatNumber(goal.n)}`,
        met: view.you.hero.health >= goal.n,
      };
    case "win":
    case "mirror":
    case "survive":
      return null;
  }
}

export function GoalPlacard({ goal, view }: { goal: PuzzleGoal; view: PlayerView }): ReactElement {
  const { title, rule } = goalWords(goal);
  const tally = tallyOf(goal, view);
  return (
    <section className="goal-placard" data-testid={puzzlesTestid.goal} data-goal={goal.kind} data-met={tally?.met === true ? "true" : undefined} aria-label={t("Goal")}>
      <span className="goal-placard__seal">
        <Icon name={ICONS[goal.kind]} size="2xl" />
      </span>
      <div className="goal-placard__words">
        <span className="goal-placard__eyebrow" aria-hidden="true">
          {t("Goal")}
        </span>
        <p className="goal-placard__title">{title}</p>
        <p className="goal-placard__rule">{rule}</p>
      </div>
      {tally === null ? null : (
        <p className="goal-placard__tally" data-testid={puzzlesTestid.goalLeft}>
          <span className="goal-placard__count">{tally.value}</span> <span className="goal-placard__label">{tally.label}</span>
        </p>
      )}
    </section>
  );
}
