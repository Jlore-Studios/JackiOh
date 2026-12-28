// Whether a card speaks this time (R9967000). Its own seeded draws: the game's chance is the lobby's, and nothing here
// touches it (CLAUDE.md rule 4).

import { lookIdOf } from "../../cards/lookOf.ts";
import { createRng } from "../../fx/rng.ts";

export type LineDice = {
  /** `usually`: every time but right after itself. `always`: even then. */
  wants(defId: string, chance: number, sure?: "usually" | "always"): boolean;
  /** This card has just spoken, whatever it said. */
  said(defId: string): void;
  /** For which line of a pool. */
  random: () => number;
};

export function createLineDice(seed: number): LineDice {
  const random = createRng(seed);
  let last: string | null = null;
  return {
    wants(defId, chance, sure) {
      if (sure === "always") return true;
      if (lookIdOf(defId) === last) return false;
      return sure === "usually" || random() < chance;
    },
    said(defId) {
      last = lookIdOf(defId);
    },
    random,
  };
}
