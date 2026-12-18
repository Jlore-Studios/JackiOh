// The sort the Cards tab's table and Running and Versions share (§9.11, R2089000, R3184002): a row sorts by the one
// sort kept in the address, Tier by tier fit (R3184001), a row with no figure last either way (R4082000, R4083000,
// R5037000, R5033000, R5479000); `SortHeader` is a sortable table header. R8229000: the Tokens group's rows, the Created
// cards, are rows of the Cards table, so the panel that drew them is gone.

import type { ReactElement } from "react";
import type { PublicCreatedStat, PublicIterationSortKey, PublicStatsTiers } from "../net/api.ts";
import { competencePercent } from "./competence.ts";
import { tierRank } from "./TierChip.tsx";
import { cardTierFit, type TierFitCard } from "./tierFit.ts";

/** R3184002, R4083000: the columns, named as the deck table's sort names them. R5037000: Win rate and Play rate are Running's and Versions' only. */
export type CreatedColumn =
  | "name"
  | "games"
  | "tier"
  | "adjustedWinRate"
  | "decisiveness"
  | "winRate"
  | "aiCompetence"
  | "playRate"
  | "date"
  | "iteration";

export type CreatedSort = { col: CreatedColumn; dir: "asc" | "desc" };

/** What a row sorts by: a Created card's or a Running row's (R4678001, R5036000, R5033000, R5037000, R5479000). */
export type SortedRow = TierFitCard &
  Pick<PublicCreatedStat, "id" | "name" | "games" | "adjustedWinRate" | "decisiveness"> & {
    /** R8228000: a Running or Versions row's card, whose AI competence the row shows; a row with none is its own card. */
    card?: string;
    winRate?: number | null | undefined;
    playRate?: number | null | undefined;
    iterationSort?: PublicIterationSortKey | null;
  } & { firstShipped?: number | null };

function adjustedOf(card: SortedRow): number | null {
  return card.hasEnoughGames ? (card.adjustedWinRate ?? null) : null;
}

/** R4552004: null below the floor. */
function decisivenessOf(card: SortedRow): number | null {
  return card.hasEnoughGames ? (card.decisiveness ?? null) : null;
}

function winRateOf(card: SortedRow): number | null {
  return card.hasEnoughGames ? (card.winRate ?? null) : null;
}

function playRateOf(card: SortedRow): number | null {
  return card.playRate ?? null;
}

/** R5037000: the figure a sort by `col` compares; a column with none of its own reads Adjusted. */
function figureOf(card: SortedRow, col: CreatedColumn): number | null {
  if (col === "decisiveness") return decisivenessOf(card);
  // R7324001; R8228000: a play version's row sorts by its card's figure.
  if (col === "aiCompetence") return competencePercent(card.card ?? card.id);
  if (col === "winRate") return winRateOf(card);
  if (col === "playRate") return playRateOf(card);
  return adjustedOf(card);
}

/**
 * R3184002: a row with no figure goes after, either way; ties keep the server's order. R4082000: Tier is S first
 * descending, then Adjusted; R4083000: within a tier by tier fit (R3184001). R5033000: Date is the first version's
 * position in the shipped history. R5479000: Iteration compares the server's tuple by number, then letter count,
 * then lowercase ASCII letters.
 */
export function sortCreated<Row extends SortedRow>(
  created: readonly Row[],
  sort: CreatedSort,
  tiers: Pick<PublicStatsTiers, "bandLow" | "bandHigh"> | undefined,
  nameOf: (id: string, name: string) => string,
  language?: string,
): Row[] {
  const flip = sort.dir === "desc" ? -1 : 1;
  const { col } = sort;
  return [...created].sort((a, b) => {
    if (col === "name") return nameOf(a.id, a.name).localeCompare(nameOf(b.id, b.name), language) * flip;
    if (col === "games") return (a.games - b.games) * flip;
    if (col === "date") {
      const x = a.firstShipped ?? null;
      const y = b.firstShipped ?? null;
      if (x === null || y === null) return x === y ? 0 : x === null ? 1 : -1;
      return (x - y) * flip;
    }
    if (col === "iteration") {
      const x = a.iterationSort ?? null;
      const y = b.iterationSort ?? null;
      if (x === null || y === null) return x === y ? 0 : x === null ? 1 : -1;
      if (x[0] !== y[0]) return (x[0] - y[0]) * flip;
      if (x[1] !== y[1]) return (x[1] - y[1]) * flip;
      return (x[2] < y[2] ? -1 : x[2] > y[2] ? 1 : 0) * flip;
    }
    if (col === "tier") {
      const x = tierRank(a.hasEnoughGames ? a.tier : null);
      const y = tierRank(b.hasEnoughGames ? b.tier : null);
      if (x !== y) return x < 0 || y < 0 ? (x < 0 ? 1 : -1) : (x - y) * flip;
      const p = cardTierFit(a, tiers);
      const q = cardTierFit(b, tiers);
      if (p !== q) return p === null || q === null ? (p === null ? 1 : -1) : (p - q) * flip;
    }
    const x = figureOf(a, col);
    const y = figureOf(b, col);
    if (x === null || y === null) return x === y ? 0 : x === null ? 1 : -1;
    return (x - y) * flip;
  });
}

export function pressedSort(sort: CreatedSort, col: CreatedColumn): CreatedSort {
  return sort.col === col ? { col, dir: sort.dir === "asc" ? "desc" : "asc" } : { col, dir: col === "name" || col === "iteration" ? "asc" : "desc" };
}

/** R3184002, R5479000: a sortable header; Name and Iteration start ascending, the rest descending. */
export function SortHeader({
  col,
  label,
  title,
  sort,
  onSort,
}: {
  col: CreatedColumn;
  label: string;
  title?: string;
  sort: CreatedSort;
  onSort: (col: CreatedColumn) => void;
}): ReactElement {
  const dir = sort.col === col ? sort.dir : null;
  return (
    <th
      scope="col"
      className="stats-th stats-th--sortable"
      title={title}
      aria-sort={dir === null ? "none" : dir === "asc" ? "ascending" : "descending"}
      onClick={() => onSort(col)}
      onKeyDown={(e) => {
        if (e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          onSort(col);
        }
      }}
      tabIndex={0}
    >
      {dir === null ? label : `${label} ${dir === "asc" ? "↑" : "↓"}`}
    </th>
  );
}
