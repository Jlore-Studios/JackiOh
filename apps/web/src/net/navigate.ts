// Client routing (§9.4 redirects). `pushState` fires no `popstate`, so `navigate` dispatches its own event.
// Moves wait on a leave guard (R1754000), cross-fade menus (R2117000) and give an open overlay Back first (R2127000).

import { useLayoutEffect, useState, useSyncExternalStore } from "react";
import type { Dispatch, SetStateAction } from "react";
import { flushSync } from "react-dom";

import { boardShownNow } from "../game/boardShown.ts";
import { reducedMotionNow } from "../settings/motion.ts";
import { stripTrailingSlashes } from "../wire/trailingSlashes.ts";
import { moveOverBackEntry, popBackLayer } from "./backLayers.ts";
import { battlegroundsOpenNow } from "./battlegroundsOpen.ts";
import { jlardsOpenNow } from "./jlardsOpen.ts";
import { fullLoadPage, updateWaiting } from "./update.ts";

const NAVIGATED = "jackioh:navigated";

// The loop lives in `../wire/trailingSlashes.ts` (import-free, shared with the edge Worker);
// re-exported here so the site's client keeps its import path.
export { stripTrailingSlashes };

/** The path the screens are told of: the address's, without a Chinese twin's prefix (R9232000). */
export function currentPath(): string {
  if (typeof window === "undefined") return "/";
  return plainPathOf(addressPath());
}

/** The address's own path, prefix and all. */
function addressPath(): string {
  return stripTrailingSlashes(window.location.pathname) || "/";
}

/** R9232000: what every Chinese twin's address starts with. No other first segment is a prefix. */
export const CHINESE_PREFIX = "/zh-cn";

/** R9232000: the path under `/zh-cn` a prefixed one names (`/` for `/zh-cn` itself), or null without the prefix. */
function underPrefix(path: string): string | null {
  if (path === CHINESE_PREFIX) return "/";
  return path.startsWith(`${CHINESE_PREFIX}/`) ? path.slice(CHINESE_PREFIX.length) : null;
}

/** R9232000: `path` without its prefix where the rest has a Chinese twin, else as it is (so it stays a 404). */
export function plainPathOf(path: string): string {
  const rest = underPrefix(path);
  return rest !== null && hasChineseTwin(rest) ? rest : path;
}

/** R9232000: the Chinese twin's path of a plain path that has one. */
export function chinesePathOf(path: string): string {
  return path === "/" ? CHINESE_PREFIX : `${CHINESE_PREFIX}${path}`;
}

/** R9232000: whether the current address is a Chinese twin's, so its screen reads in Chinese. */
export function isChineseAddress(): boolean {
  return typeof window !== "undefined" && currentPath() !== addressPath();
}

function splitTarget(path: string): { pathname: string; search: string; hash: string } {
  const hashAt = path.indexOf("#");
  const fragment = hashAt === -1 ? "" : path.slice(hashAt + 1);
  const bare = hashAt === -1 ? path : path.slice(0, hashAt);
  const at = bare.indexOf("?");
  const rawPath = at === -1 ? bare : bare.slice(0, at);
  const query = at === -1 ? "" : bare.slice(at + 1);
  return {
    pathname: stripTrailingSlashes(rawPath) || "/",
    search: query.length === 0 ? "" : `?${query}`,
    hash: fragment.length === 0 ? "" : `#${fragment}`,
  };
}

/** An address (a path with any query or fragment) with a twin's prefix taken off. */
function plainAddress(address: string): string {
  const { pathname, search, hash } = splitTarget(address);
  return `${plainPathOf(pathname)}${search}${hash}`;
}

/** R1754000: the one guarded page, and its address, which a held Back puts back. */
let leaveGuard: { hold: (leave: () => void) => void; here: string } | null = null;

function here(): string {
  return window.location.pathname + window.location.search;
}

/** R1754000: unforced moves off the page go to `hold`. Returns the release. */
export function guardLeaving(hold: (leave: () => void) => void): () => void {
  const guard = { hold, here: here() };
  leaveGuard = guard;
  return () => {
    if (leaveGuard === guard) leaveGuard = null;
  };
}

/** R1754000: a leave guard held while `atStake`; the held move waits for `leave` or `setLeaving(null)`. */
export function useLeaveGuard(
  atStake: boolean,
): [{ leave: () => void } | null, Dispatch<SetStateAction<{ leave: () => void } | null>>] {
  const [leaving, setLeaving] = useState<{ leave: () => void } | null>(null);
  // Before the frame is drawn: a passive effect left a gap where a press moved unasked.
  useLayoutEffect(() => {
    if (!atStake) return;
    const release = guardLeaving((leave) => {
      setLeaving({ leave });
    });
    return () => {
      release();
      setLeaving(null);
    };
  }, [atStake]);
  return [leaving, setLeaving];
}

/** R2117000: `testid.board` spelled out, since e2e's typecheck cannot compile `game/contract.ts`'s imports. */
const BOARD_ON_SCREEN = '[data-testid="board"]';

/** R2117000: the pathname the screens were last told of; by a `popstate` the address has moved on. */
let shown = "/";

/** R2117000: so one `popstate` tells every reader in one transition. */
const readers = new Set<() => void>();

/** R2117000: only between two menu screens (a query, a fragment or a card's address is the same screen). */
function crossFades(from: string, to: string): boolean {
  if (screenOf(from) === screenOf(to) || isBoardPath(from) || isBoardPath(to)) return false;
  if (document.querySelector(BOARD_ON_SCREEN) !== null) return false;
  return !reducedMotionNow() && typeof document.startViewTransition === "function";
}

let flushing = false;

/**
 * R2117000: `update` flushed at once in a view transition. A move during that flush joins it: a second
 * transition would flush inside React's commit (React #177, B37). A skipped one's rejected `ready` is no error.
 */
function showMove(from: string, update: () => void): void {
  const to = currentPath();
  shown = to;
  if (flushing || !crossFades(from, to)) {
    update();
    return;
  }
  const transition = document.startViewTransition(() => {
    flushing = true;
    try {
      flushSync(update);
    } finally {
      flushing = false;
    }
  });
  transition.ready.catch(() => undefined);
}

/** R9232000: whether the language in force may stand under a prefixed address (`addressLanguage.ts` says). */
let prefixAllowed: () => boolean = () => true;

/** R9232000: a move or Back onto a prefixed address while `allowed` says no drops the prefix. Returns the release. */
export function holdPrefixTo(allowed: () => boolean): () => void {
  prefixAllowed = allowed;
  return () => {
    if (prefixAllowed === allowed) prefixAllowed = () => true;
  };
}

/**
 * R9232000: replaces a Chinese twin's address with its plain one, in place, keeping the query and fragment. The
 * path the screens read does not change, so none is told of a move, and no leave guard holds it.
 */
export function dropChinesePrefix(): void {
  if (!isChineseAddress()) return;
  const before = here();
  const target = plainAddress(`${window.location.pathname}${window.location.search}${window.location.hash}`);
  // R2127000: an open overlay's entry is taken over, so the next Back still closes it.
  if (!moveOverBackEntry(target, true)) window.history.replaceState(null, "", target);
  // R1754000: a held Back puts this address back, not the prefixed one.
  if (leaveGuard !== null && leaveGuard.here === before) leaveGuard.here = here();
}

function dropDisallowedPrefix(): void {
  if (!prefixAllowed()) dropChinesePrefix();
}

function go(path: string, replace: boolean): void {
  // R4605000: with an update waiting, a full page load to the target; over a board the load waits.
  if (updateWaiting() && !boardShownNow()) {
    fullLoadPage(path, replace);
    return;
  }
  const from = currentPath();
  if (!moveOverBackEntry(path, replace)) {
    if (replace) window.history.replaceState(null, "", path);
    else window.history.pushState(null, "", path);
  }
  dropDisallowedPrefix();
  const moved = screenOf(currentPath()) !== screenOf(from);
  showMove(from, () => {
    if (moved) window.scrollTo(0, 0);
    window.dispatchEvent(new Event(NAVIGATED));
  });
}

/**
 * No stacking on the current address. A new screen (`screenOf`) opens at the top (#1756), scrolled after
 * the push so Back keeps its position. R1754000: false when a leave guard held the move.
 */
export function navigate(path: string, options: { replace?: boolean; force?: boolean } = {}): boolean {
  if (typeof window === "undefined") return true;
  const target = splitTarget(path);
  // #4742: a fragment is part of the address.
  const sameFragment = target.hash === "" || window.location.hash === target.hash;
  if (currentPath() === target.pathname && window.location.search === target.search && sameFragment) return true;
  const replace = options.replace === true;
  const guard = leaveGuard;
  if (guard !== null && options.force !== true) {
    guard.hold(() => {
      go(path, replace);
    });
    return false;
  }
  go(path, replace);
  return true;
}

/** R1754000, R1831000: work that leaves without a `navigate` waits on the guard; false when held. */
export function leaveFirst(then: () => void): boolean {
  const guard = leaveGuard;
  if (guard === null) {
    then();
    return true;
  }
  guard.hold(then);
  return false;
}

/**
 * The error reporter's per-screen hook: every screen change, Back/Forward included. Unlike the
 * private `subscribe`, this wires no reader bookkeeping; the handler compares pathnames itself,
 * so overlay-only `popstate` consumption resets nothing.
 */
export function onNavigated(onChange: () => void): () => void {
  window.addEventListener(NAVIGATED, onChange);
  window.addEventListener("popstate", onChange);
  return () => {
    window.removeEventListener(NAVIGATED, onChange);
    window.removeEventListener("popstate", onChange);
  };
}

/** R1754000: a `popstate` off a guarded page puts its address back before any screen reads it. */
function heldPop(): boolean {
  const guard = leaveGuard;
  if (guard === null || here() === guard.here) return false;
  const popped = here();
  window.history.pushState(null, "", guard.here);
  guard.hold(() => {
    if (leaveGuard !== guard) return;
    leaveGuard = null;
    window.addEventListener(
      "popstate",
      () => {
        // R9232000: compared without the prefix, which the Back may already have dropped.
        if (plainAddress(here()) !== plainAddress(popped)) go(popped, false);
      },
      { once: true },
    );
    window.history.back();
  });
  return true;
}

function tellReaders(): void {
  for (const onChange of [...readers]) onChange();
}

/** One listener: an overlay's or held Back tells no reader (R2127000, R1754000); others are one move (R2117000). */
function onPop(event: PopStateEvent): void {
  if (popBackLayer(event)) return;
  if (heldPop()) return;
  dropDisallowedPrefix();
  showMove(shown, tellReaders);
}

function subscribe(onChange: () => void): () => void {
  if (readers.size === 0) {
    shown = currentPath();
    window.addEventListener("popstate", onPop);
  }
  readers.add(onChange);
  window.addEventListener(NAVIGATED, onChange);
  return () => {
    window.removeEventListener(NAVIGATED, onChange);
    readers.delete(onChange);
    if (readers.size === 0) window.removeEventListener("popstate", onPop);
  };
}

export function usePathname(): string {
  return useSyncExternalStore(subscribe, currentPath, currentPath);
}

function currentSearch(): string {
  if (typeof window === "undefined") return "";
  return window.location.search;
}

export function useSearch(): string {
  return useSyncExternalStore(subscribe, currentSearch, currentSearch);
}

/** The address the static pages spell, which `static-pages.ts` replaces with the build's own (#696). */
export const SITE_ORIGIN = "https://staging.jackioh.com";

export function originOf(configured: unknown): string {
  return typeof configured === "string" && configured.length > 0 ? stripTrailingSlashes(configured) : SITE_ORIGIN;
}

/** Read here, not at load: Vite's config loader runs this file with no `import.meta.env`. */
export function siteOrigin(): string {
  const configured: unknown = import.meta.env.VITE_SITE_ORIGIN;
  return originOf(configured);
}

/** #4742: the Play hub's Solo group fragment. */
export const SOLO_ANCHOR = "solo";

/** `public/_redirects` must serve every route here (deploy-routes.test.ts); other paths are real 404s. */
export const paths = {
  landing: "/",
  login: "/login",
  resetPassword: "/reset-password",
  /** R10423000: the step that makes a new account active. */
  activate: "/activate",
  /** R10423004: where that step was; it leads to `activate`. */
  invite: "/invite",
  decks: "/decks",
  play: "/play",
  account: "/account",
  /** #7863: the account's bot tokens; a 404 while the Bot API is off. */
  accountBots: "/account/bots",
  /** #7863, R7861009: the Bot Arena's public leaderboard; a 404 while the Bot API is off. */
  arena: "/arena",
  /** #7864: the Bot API's documentation, public and static. */
  developers: "/developers",
  practice: "/practice",
  /** R8375000 */
  tutorial: "/tutorial",
  privacy: "/privacy",
  terms: "/terms",
  /** #757 */
  copyright: "/copyright",
  /** R388 */
  patchNotes: "/patch-notes",
  /** R630 */
  almanac: "/almanac",
  /** R9231000: a card's own address. A card with no page keeps `?card=` (`shelf.ts`'s `almanacCardPath`). */
  almanacCard: (cardId: string): string => `/almanac/${encodeURIComponent(cardId)}`,
  /** R608, R612 */
  leaderboard: "/leaderboard",
  /** R654 */
  stats: "/stats",
  /** R654: one card's drill-down. */
  statsCard: (cardId: string): string => `/stats?tab=cards&card=${encodeURIComponent(cardId)}`,
  /** R768000 */
  replays: "/replays",
  /** #936 S8: Play together. */
  together: "/together",
  /** #1307 */
  collection: "/collection",
  /** R1579000, R3734000: by `?section=`. */
  collectionSection: (section: "cards" | "decks" | "cosmetics" | "progress"): string => `/collection?section=${section}`,
  /** #1577, R1580000 */
  shop: "/shop",
  /** #1665, R1665000: public; the account's counters need a session. */
  purchases: "/purchases",
  /** #2705, DR14: played offline. */
  dungeon: "/dungeon",
  /** #2705: on the device. Kept, it goes to `statsPath("dungeon")` (R10561000). */
  dungeonStats: "/dungeon/stats",
  /** #4581: offline against the AI. Since #8350 (R8350001) a redirect to `towerInfiniteAssault`. */
  assault: "/assault",
  /** #8350, R8350000: The Tower's version picker. */
  tower: "/tower",
  /** #8350: the Infinite Assault version of The Tower, the day screen and its levels. */
  towerInfiniteAssault: "/tower/infinite-assault",
  /** #8351, #8360: the Puzzles hub; a 404 in production while `PUZZLES_OPEN` is off. */
  puzzles: "/puzzles",
  /** #8360: one puzzle after another, by `?tier=`. */
  puzzlesInfinite: "/puzzles/infinite",
  /** #8360: the day's puzzles; one played by `?tier=`, a past day by `?day=`. Not Daily games' `/daily`. */
  puzzlesDaily: "/puzzles/daily",
  /** #8361: a Puzzle Rush, the one named by `?run=` once started. */
  puzzlesRush: "/puzzles/rush",
  /** #8361: the rated queue, or the Rush battle named by `?id=`. */
  puzzlesBattle: "/puzzles/battle",
  /** #8362: the puzzle leaderboards, by `?board=` and `?tab=`. */
  puzzlesLeaderboards: "/puzzles/leaderboards",
  /** #8366: the Puzzle Hall of Fame, one played by `?puzzle=`. */
  puzzlesHall: "/puzzles/hall-of-fame",
  hotseat: "/dev/hotseat",
  match: (matchId: string): string => `/match/${matchId}`,
  /** R338 */
  series: (seriesId: string): string => `/series/${seriesId}`,
  /** #936 S8 (B50): watched from the friend's seat (`?friend=`). */
  watch: (matchId: string): string => "/watch/" + matchId,
  /** #936 B61–B64 */
  duos: (matchId: string): string => `/duos/${matchId}`,
  /** R3730000 */
  lobby: (code: string): string => `/lobby/${code}`,
  /** #3727 */
  daily: "/daily",
  /** #3727: read on every move (no socket). */
  dailyGame: (matchId: string): string => `/daily/${matchId}`,
  /** #9262: Ranked and custom lobbies; this and the five under it are a 404 where the server says the mode is closed. */
  battlegrounds: "/battlegrounds",
  battlegroundsHowTo: "/battlegrounds/how-to-play",
  battlegroundsLeaderboard: "/battlegrounds/leaderboard",
  battlegroundsStats: "/battlegrounds/stats",
  /** `BG_LOBBY_PATH` in `crates/server/src/config.rs`, the link a lobby answers with. */
  battlegroundsLobby: (code: string): string => `/battlegrounds/lobby/${code}`,
  battlegroundsGame: (gameId: string): string => `/battlegrounds/game/${gameId}`,
  /** Kept for old links: the mode's puzzles are in the Puzzles tab (R10668000, R9974001). */
  battlegroundsPuzzles: "/battlegrounds/puzzles",
  /** #10378: Jlore Jlards; this and the two under it are a 404 where the server says the mode is closed. */
  jlards: "/jlards",
  jlardsHowTo: "/jlards/how-to-play",
  /** #10376: a game against the AI. */
  jlardsPractice: "/jlards/practice",
  /** #936 B65; a 404 in production. */
  duosDev: "/dev/duos",
  /** R2784000; a 404 in production. */
  fxGallery: "/dev/fx",
  /** R8355000; a 404 in production. */
  puzzleDev: "/dev/puzzle",
  /** #9260; a 404 in production. */
  battlegroundsDev: "/dev/battlegrounds",
  /** #10376: Jlore Jlards from both seats, at a fixed point of a game; a 404 in production. */
  jlardsDev: "/dev/jlards",
} as const;

/**
 * R9232000: the public screens whose static page has a Chinese twin under `/zh-cn`, a card's page too
 * (`hasChineseTwin`): each draws in Chinese. A page whose text is English (the legal pages, `/developers`,
 * the patch notes) and `/login` have none. The one list the static pages, the sitemap, `hreflang` and the
 * client read.
 */
export const CHINESE_TWINS: readonly string[] = [
  paths.landing,
  paths.practice,
  paths.almanac,
  paths.stats,
  paths.arena,
  paths.play,
  paths.tutorial,
  paths.dungeon,
  paths.tower,
  paths.towerInfiniteAssault,
  paths.purchases,
  paths.puzzles,
  paths.puzzlesInfinite,
  paths.puzzlesDaily,
  paths.puzzlesHall,
  paths.puzzlesLeaderboards,
];

/** R9232000: whether a plain path has a Chinese twin. */
export function hasChineseTwin(path: string): boolean {
  return CHINESE_TWINS.includes(path) || almanacCardIdOf(path) !== null;
}

function idUnder(path: string, first: string): string | null {
  const parts = path.split("/").filter((part) => part.length > 0);
  if (parts.length !== 2 || parts[0] !== first) return null;
  return parts[1] ?? null;
}

export function matchIdOf(path: string): string | null {
  return idUnder(path, "match");
}

export function seriesIdOf(path: string): string | null {
  return idUnder(path, "series");
}

export function watchIdOf(path: string): string | null {
  return idUnder(path, "watch");
}

export function duosIdOf(path: string): string | null {
  return idUnder(path, "duos");
}

/** R3730000: as typed (the screen canonicalizes it). */
export function lobbyCodeOf(path: string): string | null {
  return idUnder(path, "lobby");
}

function battlegroundsIdUnder(path: string, second: string): string | null {
  return new RegExp(`^${paths.battlegrounds}/${second}/([^/]+)$`, "u").exec(path)?.[1] ?? null;
}

/** #9262: as typed (the screen canonicalizes it). */
export function battlegroundsLobbyCodeOf(path: string): string | null {
  return battlegroundsIdUnder(path, "lobby");
}

export function battlegroundsGameIdOf(path: string): string | null {
  return battlegroundsIdUnder(path, "game");
}

/** #9262: Battlegrounds' screens, whether or not the server has them open. */
export function isBattlegroundsPath(path: string): boolean {
  return (
    path === paths.battlegrounds ||
    path === paths.battlegroundsHowTo ||
    path === paths.battlegroundsLeaderboard ||
    path === paths.battlegroundsStats ||
    path === paths.battlegroundsPuzzles ||
    battlegroundsLobbyCodeOf(path) !== null ||
    battlegroundsGameIdOf(path) !== null
  );
}

/** #10376: Jlore Jlards' screens, whether or not the server has them open. */
export function isJlardsPath(path: string): boolean {
  return path === paths.jlards || path === paths.jlardsHowTo || path === paths.jlardsPractice;
}

export function dailyIdOf(path: string): string | null {
  return idUnder(path, "daily");
}

/** R9231000: the card an `/almanac/<id>` address names, known to the catalog or not. */
export function almanacCardIdOf(path: string): string | null {
  return idUnder(path, "almanac");
}

/** R9231000: the screen a path shows. A card's address is the Almanac with its detail open, not a new screen. */
export function screenOf(path: string): string {
  return almanacCardIdOf(path) === null ? path : paths.almanac;
}

/** R2117000: the board routes, whose moves the animation queue owns. */
export function isBoardPath(path: string): boolean {
  return (
    matchIdOf(path) !== null ||
    watchIdOf(path) !== null ||
    duosIdOf(path) !== null ||
    dailyIdOf(path) !== null ||
    // R9262000: while the mode is closed it is a missing page like any other.
    (battlegroundsGameIdOf(path) !== null && battlegroundsOpenNow() !== false) ||
    path === paths.practice ||
    // As Battlegrounds' game: a missing page like any other while the mode is closed.
    (path === paths.jlardsPractice && jlardsOpenNow() !== false) ||
    path === paths.tutorial ||
    path === paths.hotseat ||
    path === paths.duosDev ||
    path === paths.puzzleDev ||
    path === paths.battlegroundsDev ||
    path === paths.jlardsDev
  );
}

/** R9586000: the live screens, which refuse the browser's page translation. Every other path stays translatable. */
export function isLivePath(path: string): boolean {
  return (
    isBoardPath(path) ||
    seriesIdOf(path) !== null ||
    lobbyCodeOf(path) !== null ||
    battlegroundsLobbyCodeOf(path) !== null ||
    (isPuzzlesPath(path) && path !== paths.puzzlesLeaderboards) ||
    path === paths.dungeon ||
    path === paths.assault ||
    path === paths.tower ||
    path === paths.towerInfiniteAssault ||
    path === paths.fxGallery
  );
}

// `/login` takes only exact expiry and reset tokens: a URL carries no destination, message or address (B35, R193).

/** `passwordSaved`: a reset that signed nobody in (R9324005). */
export type LoginReason = "expired" | "passwordSaved";
/** `signUp` opens "Create account" (R10420005). */
export type LoginEntryMode = "forgot" | "signUp";

export function loginPath(options: { reason?: LoginReason; mode?: LoginEntryMode } = {}): string {
  const query = new URLSearchParams();
  if (options.reason !== undefined) query.set("reason", options.reason);
  if (options.mode !== undefined) query.set("mode", options.mode);
  const search = query.toString();
  return search.length === 0 ? paths.login : `${paths.login}?${search}`;
}

/** R10561000, R10561001: the games `/stats` and the Almanac have a part for, `cards` being the card game's own. */
export type GameName = "cards" | "battlegrounds" | "jlards" | "infinite-assault" | "dungeon";

/** The query key that names one; an address without it is the card game's. */
export const GAME_PARAM = "game";

function gamePath(path: string, game: GameName): string {
  return game === "cards" ? path : `${path}?${GAME_PARAM}=${game}`;
}

/** R10561000 */
export function statsPath(game: GameName): string {
  return gamePath(paths.stats, game);
}

/** R9974001: the Puzzles tab on `game`'s side; with no game named it opens on the one last pressed. */
export function puzzlesPath(game: "cards" | "battlegrounds"): string {
  return gamePath(paths.puzzles, game);
}

/** R10561001 */
export function almanacPath(game: GameName): string {
  return gamePath(paths.almanac, game);
}

/** #8361 */
export function rushBattlePath(battleId: string): string {
  return `${paths.puzzlesBattle}?id=${encodeURIComponent(battleId)}`;
}

/** #8360: the puzzle paths, one chunk. */
export function isPuzzlesPath(path: string): boolean {
  return ([paths.puzzles, paths.puzzlesInfinite, paths.puzzlesDaily, paths.puzzlesRush, paths.puzzlesBattle, paths.puzzlesLeaderboards, paths.puzzlesHall] as string[]).includes(path);
}

/** #4742, R4742000: where practice's Menu leaves for. Not a `paths` value: a fragment is no route. */
export function playSoloPath(): string {
  return `${paths.play}#${SOLO_ANCHOR}`;
}

/** #1991: practice's setup with the saved deck at that 1-based place picked; it never starts a game itself. */
export function practiceDeckPath(place: number): string {
  return `${paths.practice}?deck=saved:${String(place)}`;
}

/** #3734: a saved deck in the workshop by id. */
export function deckPath(id: string): string {
  return `${paths.decks}?deck=${encodeURIComponent(id)}`;
}

export function wantedDeck(search: string): string | null {
  const id = queryValue(search, "deck");
  return id === null || id.length === 0 ? null : id;
}

/** R9056000: `/replays` opening one online game once its list is read. */
export function replayPath(matchId: string): string {
  return `${paths.replays}?match=${encodeURIComponent(matchId)}`;
}

export function wantedReplay(search: string): string | null {
  const id = queryValue(search, "match");
  return id === null || id.length === 0 ? null : id;
}

/** R10043002: the wardrobe on `kind`'s tab, a cosmetic kind as the registry names it. */
export function wardrobePath(kind: string): string {
  return `${paths.collectionSection("cosmetics")}&kind=${encodeURIComponent(kind)}`;
}

/** Links from before #10043 open the wardrobe's pictures by `?pick=face` on the account screen. */
export function wantsFacePicker(search: string): boolean {
  return queryValue(search, "pick") === "face";
}

/** R2118000: the workshop makes one, then drops this from the address. */
export function newDeckPath(): string {
  return `${paths.decks}?new=deck`;
}

export function wantsNewDeck(search: string): boolean {
  return queryValue(search, "new") === "deck";
}

function queryValue(search: string, key: string): string | null {
  return new URLSearchParams(search).get(key);
}

export function loginReasonOf(search: string): LoginReason | null {
  const reason = queryValue(search, "reason");
  return reason === "expired" || reason === "passwordSaved" ? reason : null;
}

export function loginModeOf(search: string): LoginEntryMode | null {
  const mode = queryValue(search, "mode");
  return mode === "forgot" || mode === "signUp" ? mode : null;
}
