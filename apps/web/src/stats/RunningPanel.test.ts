// R5694000: the Experimental tab's Running and Versions rows badge an X-cost card X,
// as the Cards tab's rows do, while a plain 0-cost card keeps its number.

import { describe, expect, it } from "vitest";

import type { CardDef } from "@jackioh/shared";

import type { PublicCardStat, PublicPlayVersion } from "../net/api.ts";
import { sortCreated, type CreatedSort } from "./CreatedPanel.tsx";
import { runningRows, versionRows } from "./RunningPanel.tsx";
import { aiCompetence } from "../wasm/index.ts";

/** Plague Chalice: an X-cost card, which the server sends as cost 0 with the trait (R5694000). */
const CHALICE: Pick<PublicCardStat, "id" | "cost" | "rarity" | "traits"> = {
  id: "classic-087",
  cost: 0,
  rarity: "Epic",
  traits: ["xCost", "oneOutcome"],
};

/** A plain card that genuinely costs 0, with no traits. */
const FREE: Pick<PublicCardStat, "id" | "cost" | "rarity" | "traits"> = {
  id: "core-002",
  cost: 0,
  rarity: "Rare",
  traits: [],
};

/** A card from a server deployed before traits, so the field is absent. */
const OLD_SERVER: Pick<PublicCardStat, "id" | "cost" | "rarity" | "traits"> = {
  id: "core-001",
  cost: 1,
  rarity: "Common",
};

/** A live play version as `GET /api/stats/versions` sends it. */
function liveVersion(card: string): PublicPlayVersion {
  return {
    id: `${card}~v0.2.0`,
    card,
    name: card,
    first: "v0.2.0",
    last: "v0.2.0",
    live: true,
    patches: 1,
    firstShipped: 0,
    iteration: "v1",
    iterationSort: [1, 0, ""],
    games: 10,
    adjustedWinRate: 0.5,
    adjustedLow: 0.4,
    adjustedHigh: 0.6,
    decisiveness: null,
    tier: null,
    hasEnoughGames: false,
    winRate: null,
    playRate: null,
  };
}

describe("R5694000 the Experimental tab's rows", () => {
  it("R5694000 runningRows reads an X-cost card as X and a plain 0-cost card as 0", () => {
    const rows = runningRows([CHALICE, FREE, OLD_SERVER], [liveVersion(CHALICE.id), liveVersion(FREE.id), liveVersion(OLD_SERVER.id)]);
    expect(rows.map((row) => [row.card, row.cost])).toEqual([
      ["classic-087", "X"],
      ["core-002", 0],
      ["core-001", 1],
    ]);
  });

  it("R5694000 versionRows reads the live version as X and an old version from its definition", () => {
    const closed: PublicPlayVersion = { ...liveVersion(CHALICE.id), id: `${CHALICE.id}~v0.1.0`, first: "v0.1.0", live: false };
    const def = { cost: 5, rarity: "Epic" } as CardDef;
    const rows = versionRows([CHALICE], [closed, liveVersion(CHALICE.id)], false, (version) =>
      version.live ? null : def,
    );
    expect(rows.map((row) => [row.id, row.cost])).toEqual([
      [`${CHALICE.id}~v0.1.0`, 5],
      [`${CHALICE.id}~v0.2.0`, "X"],
    ]);
  });
});

describe("R8228000 AI competence on a version row", () => {
  const row = (id: string, card: string) => ({
    id,
    card,
    name: card,
    games: 0,
    adjustedWinRate: null,
    decisiveness: null,
    hasEnoughGames: false,
    tier: null,
  });
  const byName = (_id: string, name: string): string => name;
  const percent = (card: string): number => aiCompetence(card)!.percent;

  it("R8228000 sortCreated reads a version row's card for AI competence", () => {
    // A play version's id is not its card's, so a sort by the row's id would find no figure for any of them.
    const rows = [
      row("none~v0.1.4", "no-such-card"),
      row("core-001~v0.1.4", "core-001"),
      row("core-003~v0.2.0", "core-003"),
      row("core-001~v0.2.0", "core-001"),
    ];
    expect(percent("core-001")).not.toBe(percent("core-003"));
    const cardsOf = (sort: CreatedSort): string[] => sortCreated(rows, sort, undefined, byName).map((r) => r.card);
    const known = (cards: string[]): string[] => cards.slice(0, -1);

    const high = cardsOf({ col: "aiCompetence", dir: "desc" });
    expect(high.at(-1)).toBe("no-such-card");
    expect(known(high).map(percent)).toEqual(known(high).map(percent).sort((a, b) => b - a));
    expect(new Set(known(high))).toEqual(new Set(["core-001", "core-003"]));

    const low = cardsOf({ col: "aiCompetence", dir: "asc" });
    expect(low.at(-1)).toBe("no-such-card");
    expect(known(low).map(percent)).toEqual(known(low).map(percent).sort((a, b) => a - b));
  });
});
