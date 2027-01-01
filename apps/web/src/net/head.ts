// The tab title and the canonical link of every path the client serves, with no React and no DOM,
// so the build's static pages (`apps/web/static-pages.ts`) name a page as the app does. `main.tsx`
// re-exports them and writes them into the document (`useDocumentHead`).

import { ASSAULT_OPEN } from "../assault/config.ts";
import { t } from "../i18n/i18n.ts";
import { PUZZLES_OPEN } from "../puzzles/config.ts";
import { BOT_API_LIVE } from "../wire/serverConfig.ts";
import { battlegroundsOpenNow } from "./battlegroundsOpen.ts";
import { jlardsOpenNow } from "./jlardsOpen.ts";
import {
  almanacCardIdOf,
  battlegroundsLobbyCodeOf,
  chinesePathOf,
  dailyIdOf,
  duosIdOf,
  hasChineseTwin,
  isBattlegroundsPath,
  isJlardsPath,
  lobbyCodeOf,
  matchIdOf,
  paths,
  plainPathOf,
  seriesIdOf,
  siteOrigin,
  watchIdOf,
} from "./navigate.ts";

export const SITE_NAME = "JackiOh";

/** R9262000: a missing page's title while the mode is closed, the site's own until the server has said. */
function battlegroundsName(path: string): string | null {
  const open = battlegroundsOpenNow();
  if (open !== true) return open === null ? "" : null;
  if (path === paths.battlegroundsHowTo) return "How to play Battlegrounds";
  if (path === paths.battlegroundsLeaderboard) return "Battlegrounds leaderboard";
  if (path === paths.battlegroundsStats) return "Battlegrounds statistics";
  if (path === paths.battlegroundsPuzzles) return "Battlegrounds puzzles";
  return battlegroundsLobbyCodeOf(path) === null ? "Battlegrounds" : "Battlegrounds lobby";
}

/** As `battlegroundsName`; a dev build has the practice game whatever a server says (`jlards/JlardsRoutes.tsx`). */
function jlardsName(path: string): string | null {
  const open = (path === paths.jlardsPractice && import.meta.env.MODE !== "production") || jlardsOpenNow();
  if (open !== true) return open === null ? "" : null;
  return path === paths.jlardsHowTo ? "How to play Jlore Jlards" : "Jlore Jlards";
}

/** The screen's name, for its tab title; null for a path the client serves nothing at. */
export function screenNameFor(path: string): string | null {
  switch (path) {
    case paths.landing:
      return "";
    case paths.login:
      return "Sign in";
    case paths.resetPassword:
      return "Reset password";
    case paths.activate:
    case paths.invite:
      return "Finish signing up";
    case paths.decks:
      return "Decks";
    case paths.play:
      return "Play";
    case paths.account:
      return "Account";
    case paths.accountBots:
      return "Bots";
    case paths.arena:
      return "Bot Arena";
    case paths.developers:
      return "Developers";
    case paths.practice:
      return "Practice";
    case paths.tutorial:
      return "Tutorial";
    case paths.privacy:
      return "Privacy policy";
    case paths.terms:
      return "Terms of service";
    case paths.copyright:
      return "Copyright";
    case paths.patchNotes:
      return "Patch notes";
    case paths.almanac:
      return "Almanac";
    case paths.leaderboard:
      return "Leaderboard";
    case paths.stats:
      return "Statistics";
    case paths.replays:
      return "Replays";
    case paths.together:
      return "Friends";
    case paths.daily:
      return "Daily games";
    case paths.collection:
      return "Collection";
    case paths.shop:
      return "Shop";
    case paths.purchases:
      return "Purchases";
    case paths.dungeon:
      return "Dungeon run";
    case paths.dungeonStats:
      return "Dungeon run statistics";
    case paths.tower:
      return "The Tower";
    case paths.towerInfiniteAssault:
      return "Infinite Assault";
    case paths.puzzles:
      return "Puzzles";
    case paths.puzzlesInfinite:
      return "Infinite puzzles";
    case paths.puzzlesDaily:
      return "Daily puzzle";
    case paths.puzzlesRush:
      return "Puzzle Rush";
    case paths.puzzlesBattle:
      return "Rush battle";
    case paths.puzzlesLeaderboards:
      return "Puzzle leaderboards";
    case paths.puzzlesHall:
      return "Puzzle hall of fame";
    case paths.hotseat:
      // Read here, not at load: Vite's config loader runs this file with no `import.meta.env`.
      return import.meta.env.MODE !== "production" ? "Hotseat" : null;
    case paths.duosDev:
      return import.meta.env.MODE !== "production" ? "Duos hotseat" : null;
    case paths.battlegroundsDev:
      return import.meta.env.MODE !== "production" ? "Battlegrounds" : null;
    case paths.jlardsDev:
      return import.meta.env.MODE !== "production" ? "Jlore Jlards" : null;
    case paths.fxGallery:
      return import.meta.env.MODE !== "production" ? "Effects gallery" : null;
  }
  // R9231000: the card's own title and a 404 for an unknown id are the route's, which has the catalog.
  if (almanacCardIdOf(path) !== null) return "Almanac";
  if (isBattlegroundsPath(path)) return battlegroundsName(path);
  if (isJlardsPath(path)) return jlardsName(path);
  if (matchIdOf(path) !== null) return "Match";
  if (seriesIdOf(path) !== null) return "Conquest";
  if (watchIdOf(path) !== null) return "Watching";
  if (duosIdOf(path) !== null) return "Duos";
  if (lobbyCodeOf(path) !== null) return "Private lobby";
  if (dailyIdOf(path) !== null) return "Daily game";
  return null;
}

export function notFoundTitle(): string {
  return `${t("Page not found")} · ${SITE_NAME}`;
}

/** R9231000: a card's page title, the static page's and the client's. */
export function cardTitle(name: string): string {
  return t("{name} · JackiOh card", { name });
}

/**
 * The match and co-op screens replace this tab title with "Your turn · JackiOh" while the game waits
 * on the player (`awaitsYou`, game/net.ts), the Daily screen with "Your move (n) · JackiOh" while
 * n daily games do (#3727), and a daily game's board with "Your move · JackiOh" while its move is the
 * player's (#6480).
 */
export function documentTitleFor(path: string): string {
  const name = screenNameFor(path);
  if (name === null) return notFoundTitle();
  // R9229000: the home page's title says what the site is, for search engines alone.
  return name === "" ? t("JackiOh: 1v1 card game in your browser") : `${t(name)} · ${SITE_NAME}`;
}

let titleOverride: (() => string) | null = null;

/**
 * A board that puts its own words in the tab title (#6480) registers them here, so the shell's `useDocumentHead`,
 * which runs after the board's effects in the same commit when the language switches, rewrites that title rather
 * than the page's own. Returns the unregister. Only the registered one is cleared, so a board that mounts
 * before the previous one's cleanup ran keeps its own.
 */
export function registerTitleOverride(title: () => string): () => void {
  titleOverride = title;
  return () => {
    if (titleOverride === title) titleOverride = null;
  };
}

/** What the tab reads on `path`: a board's registered title, else the page's own (`documentTitleFor`). */
export function currentTitleFor(path: string): string {
  return titleOverride === null ? documentTitleFor(path) : titleOverride();
}

/**
 * The canonical address of a path the client serves on `origin`, or null for one it does not (a 404). A Chinese
 * twin's address keeps its prefix (R9232000).
 */
export function canonicalUrlFor(path: string, origin: string = siteOrigin()): string | null {
  return screenNameFor(plainPathOf(path)) === null ? null : `${origin}${path}`;
}

/** R7864002: false for a screen production does not serve yet, which is in no sitemap and names no alternates. */
export function isListedScreen(path: string): boolean {
  switch (path) {
    case paths.developers:
    case paths.arena:
      // R7864002, R7865000: listed while the Bot API is live (#7865).
      return BOT_API_LIVE;
    case paths.tower:
    case paths.towerInfiniteAssault:
      return ASSAULT_OPEN;
    case paths.puzzles:
    case paths.puzzlesInfinite:
    case paths.puzzlesDaily:
    case paths.puzzlesHall:
    case paths.puzzlesLeaderboards:
      return PUZZLES_OPEN;
    default:
      return true;
  }
}

export type Alternate = { readonly hreflang: "en" | "zh-CN" | "x-default"; readonly href: string };

/**
 * R9232000: the `<link rel="alternate">`s of a plain path and of its Chinese twin, the same on both, so each names
 * the other; `x-default` is the English one. A path with no twin, or one not listed, has none.
 */
export function alternatesFor(path: string, origin: string = siteOrigin()): readonly Alternate[] {
  if (!hasChineseTwin(path) || !isListedScreen(path)) return [];
  const english = `${origin}${path}`;
  return [
    { hreflang: "en", href: english },
    { hreflang: "zh-CN", href: `${origin}${chinesePathOf(path)}` },
    { hreflang: "x-default", href: english },
  ];
}

let missingPath: string | null = null;

/**
 * R9231000: an address the client reads as a screen but finds nothing at (`/almanac/<id>` naming no card), so it has
 * no canonical until the returned release is called.
 */
export function registerMissingPath(path: string): () => void {
  missingPath = path;
  return () => {
    if (missingPath === path) missingPath = null;
  };
}

/**
 * What the canonical link names on `path`, at `address` (the path's own, or its Chinese twin's): none for a path
 * registered missing, else `canonicalUrlFor`'s.
 */
export function currentCanonicalFor(path: string, address: string = path): string | null {
  return path === missingPath ? null : canonicalUrlFor(address);
}
