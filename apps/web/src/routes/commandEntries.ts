// R2118000: the command menu's entries. Every entry is a `navigate` move, so R1754000's leave
// guard still holds one. The labels are built per call, from a render, never cached across a
// language switch. Presentation only (CLAUDE.md rule 7).

import type { CardDefs } from "@jackioh/shared";

import { ASSAULT_OPEN } from "../assault/config.ts";
import { readerName } from "../cards/chinese.ts";
import { currentCatalog } from "../game/currentCatalog.ts";
import { almanacCardPath, almanacShelf, type CardTab } from "../game/deckbuilder/shelf.ts";
import { t } from "../i18n/i18n.ts";
import { PUZZLES_OPEN } from "../puzzles/config.ts";
import { foldForSearch } from "../i18n/searchFold.ts";
import { battlegroundsOpenNow } from "../net/battlegroundsOpen.ts";
import { jlardsOpenNow } from "../net/jlardsOpen.ts";
import {
  battlegroundsGameIdOf,
  dailyIdOf,
  duosIdOf,
  matchIdOf,
  newDeckPath,
  paths,
  seriesIdOf,
  watchIdOf,
} from "../net/navigate.ts";

/** R2118000: how many card results the menu lists at most, in catalog order, unranked. */
export const COMMAND_MENU_CARDS_SHOWN = 8;

export type CommandEntry = {
  readonly id: string;
  readonly kind: "action" | "page" | "card";
  readonly label: string;
  readonly path: string;
};

/**
 * R2118000: whether the shell mounts the command menu on `path`: never on a board (a Conquest
 * series's pick clock runs). A practice game or a replay shares its path with a menu, so Game.tsx
 * marks itself instead (`game/boardShown.ts`).
 */
export function commandMenuOn(path: string): boolean {
  if (path === paths.hotseat || path === paths.duosDev || path === paths.puzzleDev || path === paths.battlegroundsDev || path === paths.jlardsDev) return false;
  if (matchIdOf(path) !== null || seriesIdOf(path) !== null) return false;
  if (watchIdOf(path) !== null || duosIdOf(path) !== null) return false;
  if (dailyIdOf(path) !== null) return false;
  if (battlegroundsGameIdOf(path) !== null && battlegroundsOpenNow() !== false) return false;
  return true;
}

/**
 * R2118000: the common actions. Practice, the Tutorial (R8375000), Play and (#2705) the Dungeon run are not
 * repeated as pages and start no game.
 */
export function commandActions(): CommandEntry[] {
  return [
    { id: "action-new-deck", kind: "action", label: t("New deck"), path: newDeckPath() },
    { id: "action-practice", kind: "action", label: t("Practice"), path: paths.practice },
    { id: "action-tutorial", kind: "action", label: t("Tutorial"), path: paths.tutorial },
    { id: "action-play", kind: "action", label: t("Play"), path: paths.play },
    // R9262000
    ...(battlegroundsOpenNow() === true
      ? [{ id: "action-battlegrounds", kind: "action" as const, label: t("Battlegrounds"), path: paths.battlegrounds }]
      : []),
    // R10378000
    ...(jlardsOpenNow() === true ? [{ id: "action-jlards", kind: "action" as const, label: t("Jlore Jlards"), path: paths.jlards }] : []),
    { id: "action-dungeon", kind: "action", label: t("Dungeon run"), path: paths.dungeon },
    ...(ASSAULT_OPEN
      ? [{ id: "action-assault", kind: "action" as const, label: t("The Tower"), path: paths.tower }]
      : []),
    ...(PUZZLES_OPEN ? [{ id: "action-puzzles", kind: "action" as const, label: t("Puzzles"), path: paths.puzzles }] : []),
  ];
}

/** Not listed: the Collection's sections and the sign-in, reset, activation and dev screens. */
export function commandPages(): CommandEntry[] {
  return [
    { id: "page-home", kind: "page", label: t("Home"), path: paths.landing },
    { id: "page-decks", kind: "page", label: t("Decks"), path: paths.decks },
    { id: "page-collection", kind: "page", label: t("Collection"), path: paths.collection },
    { id: "page-shop", kind: "page", label: t("Shop"), path: paths.shop },
    { id: "page-purchases", kind: "page", label: t("Purchases"), path: paths.purchases },
    { id: "page-almanac", kind: "page", label: t("Almanac"), path: paths.almanac },
    { id: "page-patch-notes", kind: "page", label: t("Patch notes"), path: paths.patchNotes },
    { id: "page-stats", kind: "page", label: t("Statistics"), path: paths.stats },
    { id: "page-leaderboard", kind: "page", label: t("Leaderboard"), path: paths.leaderboard },
    { id: "page-replays", kind: "page", label: t("Replays"), path: paths.replays },
    { id: "page-together", kind: "page", label: t("Friends"), path: paths.together },
    { id: "page-daily", kind: "page", label: t("Daily games"), path: paths.daily },
    { id: "page-account", kind: "page", label: t("Account"), path: paths.account },
    { id: "page-privacy", kind: "page", label: t("Privacy policy"), path: paths.privacy },
    { id: "page-terms", kind: "page", label: t("Terms of service"), path: paths.terms },
    { id: "page-copyright", kind: "page", label: t("Copyright"), path: paths.copyright },
  ];
}

/**
 * The Almanac's cards (R1420: no unshipped card), each opening its inspect detail (R630), named
 * in the reader's language (R711000).
 */
export function commandCards(cards: CardDefs = currentCatalog().cards): CommandEntry[] {
  // R10561001: every tab's, a closed mode's left out.
  const tabs: readonly CardTab[] = ["cards", "infinite-assault", ...(jlardsOpenNow() === true ? (["jlards"] as const) : [])];
  return tabs.flatMap((tab) => almanacShelf(cards, tab)).flatMap((id): CommandEntry[] => {
    const def = cards[id];
    if (def === undefined) return [];
    return [{ id: `card-${id}`, kind: "card", label: readerName(def), path: almanacCardPath(def) }];
  });
}

/** Every word of `query` is in `label`, however its case, accents and apostrophes are typed (`foldForSearch`, R2118000). */
export function matchesQuery(label: string, query: string): boolean {
  const words = foldForSearch(query).split(/\s+/u).filter((word) => word.length > 0);
  if (words.length === 0) return true;
  const folded = foldForSearch(label);
  return words.every((word) => folded.includes(word));
}

export function commandEntries(query: string, cards: CardDefs = currentCatalog().cards): CommandEntry[] {
  const actions = commandActions().filter((entry) => matchesQuery(entry.label, query));
  const pages = commandPages().filter((entry) => matchesQuery(entry.label, query));
  if (query.trim().length === 0) return [...actions, ...pages];
  const matches = commandCards(cards).filter((entry) => matchesQuery(entry.label, query));
  return [...actions, ...pages, ...matches.slice(0, COMMAND_MENU_CARDS_SHOWN)];
}
