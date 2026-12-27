// The Tower (#8350, R8350000): the single-player mode whose versions the player picks. The list is data, so a later
// version is one more row. What a version is, its rules, stay in SPEC §16 and the run crate (rule 7): this names them.

import type { AssaultConstants, AssaultRecord, AssaultState } from "@jackioh/run";

import { paths } from "../net/navigate.ts";
import { t } from "../i18n/i18n.ts";
import { ASSAULT_FIRST_LEVEL } from "./config.ts";
import { assaultTestid } from "./testids.ts";

/** One version of The Tower. */
export type TowerVersion = {
  id: string;
  /** Worded at render (R711000). */
  name: () => string;
  /** One sentence on what the version is, with no count (the run's length lives in the module). */
  line: () => string;
  href: string;
  testid: string;
};

/** R8350000: the versions, in the order they are listed. Infinite Assault is the first. */
export const TOWER_VERSIONS: readonly TowerVersion[] = [
  {
    id: "infinite-assault",
    name: () => t("Infinite Assault"),
    line: () => t("The weekly gauntlet against the AI: climb level by level. New every week."),
    href: paths.towerInfiniteAssault,
    testid: assaultTestid.version("infinite-assault"),
  },
];

/** The highest checkpoint reached, or the first level: where Try again starts. */
export function highestCheckpoint(checkpoints: readonly number[]): number {
  return checkpoints.length === 0 ? ASSAULT_FIRST_LEVEL : Math.max(...checkpoints);
}

/**
 * The floor the climber stands on, 0 being the foot of the tower. Derived from what the store answers, adding no
 * rule: a repelled week is the summit; a lost or abandoned attempt, the highest floor beaten; an open attempt, the
 * level it stands at; none, the next floor to beat.
 */
export function climberFloor(record: AssaultRecord, constants: AssaultConstants, state: AssaultState | null): number {
  if (state?.phase === "repelled" || record.best >= constants.levels) return constants.levels;
  if (state?.phase === "lost" || state?.phase === "abandoned") return record.best;
  if (state !== null) return state.level;
  return record.best + 1;
}
