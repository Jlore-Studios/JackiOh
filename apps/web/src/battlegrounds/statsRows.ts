// The rows of the Battlegrounds statistics (#9263): the server's figures beside what this build's content says of each id, and
// how a table filters and sorts them. An id it does not know, a newer patch's, has a row by that id alone.

import type { BgAugmentTier, BgTribe } from "@jackioh/run";

import { getLocale, t } from "../i18n/i18n.ts";
import type { BgStatsRow } from "../net/battlegrounds.ts";
import type { BgStatKind } from "../wire/generated/BgStatKind.ts";
import { bgContent, bgEntry } from "./content.ts";
import { entryName, tribeWord } from "./face.ts";

/** Each table's kind, by the word that names it in an address: the statistics' tabs, and the Almanac's (R10561002). */
export const TABLES = { heroes: "hero", units: "unit", backrow: "backrow", spells: "spell", augments: "augment", tribes: "tribe" } as const satisfies Record<string, BgStatKind>;
export type TableTab = keyof typeof TABLES;

export function tableName(tab: TableTab): string {
  switch (tab) {
    case "heroes":
      return t("Heroes");
    case "units":
      return t("Units");
    case "backrow":
      return t("Backrow");
    case "spells":
      return t("Tavern Spells");
    case "augments":
      return t("Augments");
    case "tribes":
      return t("Tribes");
  }
}

export type StatTier = number | BgAugmentTier;

export type StatLine = {
  row: BgStatsRow;
  name: string;
  /** What the picture and the words are read from; null for a tribe and an id this build does not know. */
  shown: { kind: "card" | "hero" | "augment"; id: string } | null;
  tier: StatTier | null;
  tribes: readonly BgTribe[];
  /** False with too few games for a rate. */
  rated: boolean;
};

const NOTHING = { shown: null, tier: null, tribes: [] } as const;

/** What this build says of an id, with no figures. */
export type SaidLine = Omit<StatLine, "row" | "rated">;

export function said(kind: BgStatKind, id: string): SaidLine {
  if (kind === "tribe") return { ...NOTHING, name: tribeWord(id as BgTribe) };
  if (kind === "hero") {
    const hero = bgContent().heroes[id];
    return hero === undefined ? { ...NOTHING, name: id } : { ...NOTHING, name: entryName(hero), shown: { kind: "hero", id } };
  }
  if (kind === "augment") {
    const augment = bgContent().augments[id];
    if (augment === undefined) return { ...NOTHING, name: id };
    return { name: t(augment.name), shown: { kind: "augment", id }, tier: augment.tier, tribes: augment.tribe === undefined ? [] : [augment.tribe] };
  }
  const card = bgEntry(id);
  if (card === null) return { ...NOTHING, name: id };
  return { name: entryName(card.entry), shown: { kind: "card", id }, tier: card.entry.tier, tribes: card.kind === "unit" ? (card.entry.tribes ?? []) : [] };
}

/** In the reader's language as it is now. */
export function linesOf(rows: readonly BgStatsRow[], kind: BgStatKind, minGames: number): StatLine[] {
  return rows
    .filter((row) => row.kind === kind)
    .map((row) => ({ ...said(kind, row.id), row, rated: row.games >= minGames && row.averagePlace !== null }));
}

export const STAT_COLUMNS = ["name", "averagePlace", "top4Rate", "firstRate", "pickRate", "games"] as const;
export type StatColumn = (typeof STAT_COLUMNS)[number];
export type StatSort = { column: StatColumn; down: boolean };

export const FIRST_SORT: StatSort = { column: "averagePlace", down: false };

/** A column's best first: the lowest place, the highest rate, and names from A. */
export function bestFirst(column: StatColumn): StatSort {
  return { column, down: column !== "name" && column !== "averagePlace" };
}

/** Two figures in order, one that is missing last whichever way the column runs. */
function compared(a: number | null, b: number | null, down: boolean): number {
  if (a === null || b === null) return Number(a === null) - Number(b === null);
  return down ? b - a : a - b;
}

export function sorted(lines: readonly StatLine[], { column, down }: StatSort): StatLine[] {
  const locale = getLocale();
  const byName = (a: StatLine, b: StatLine): number => a.name.localeCompare(b.name, locale);
  const figure = (line: StatLine): number | null => {
    if (column === "name" || column === "games") return line.row.games;
    return line.rated ? line.row[column] : null;
  };
  return [...lines].sort((a, b) => {
    const first = column === "name" ? byName(a, b) * (down ? -1 : 1) : compared(figure(a), figure(b), down);
    return first || b.row.games - a.row.games || byName(a, b);
  });
}

/** The tribe filter's word for a card of none. */
export const NO_TRIBE = "none";

/** What a table is narrowed to, each as its menu's value; "" is all of them. */
export type StatFilter = { tier: string; tribe: string };
export const NO_FILTER: StatFilter = { tier: "", tribe: "" };

export function filtered<T extends SaidLine>(lines: readonly T[], { tier, tribe }: StatFilter): T[] {
  return lines.filter(
    (line) =>
      (tier === "" || String(line.tier) === tier) &&
      (tribe === "" || (tribe === NO_TRIBE ? line.shown !== null && line.tribes.length === 0 : line.tribes.some((each) => each === tribe))),
  );
}

const AUGMENT_TIERS: readonly StatTier[] = ["silver", "gold", "prismatic"];

/** The tiers a table can be narrowed to, lowest first: those its lines have. */
export function tiersIn(lines: readonly SaidLine[]): StatTier[] {
  const order = (tier: StatTier): number => (typeof tier === "number" ? tier : AUGMENT_TIERS.indexOf(tier));
  const held = new Set(lines.flatMap(({ tier }) => (tier === null ? [] : [tier])));
  return [...held].sort((a, b) => order(a) - order(b));
}

export function tribesIn(lines: readonly SaidLine[]): BgTribe[] {
  return [...new Set(lines.flatMap(({ tribes }) => tribes))].sort((a, b) => tribeWord(a).localeCompare(tribeWord(b), getLocale()));
}
