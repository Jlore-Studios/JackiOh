// #2116, R2116000: every lazy screen's `import()` in one map, so a prefetch and the route make one request.

import {
  almanacCardIdOf,
  dailyIdOf,
  duosIdOf,
  isBattlegroundsPath,
  isJlardsPath,
  isPuzzlesPath,
  lobbyCodeOf,
  matchIdOf,
  paths,
  seriesIdOf,
  stripTrailingSlashes,
  watchIdOf,
} from "../net/navigate.ts";
import { jloreLogin } from "../net/jlore.ts";
import type { DecksRouteProps } from "./decks.tsx";
import type { InviteRouteProps } from "./invite.tsx";
import { loadSoundTables } from "../audio/soundTablesLoader.ts";
import { loadSceneData } from "../cards/art/sceneLoader.ts";
import { loadCosmeticOffers } from "../cards/versions.ts";
import { savingData } from "../net/saveData.ts";
import { routeChunk } from "./routeChunk.tsx";

export { routeChunk };

const DEV_ONLY = import.meta.env.MODE !== "production";

export const routeChunks = {
  // Behind DEV_ONLY, the bundler leaves the hotseat chunk (and its developer text) out of production.
  hotseat: DEV_ONLY ? routeChunk(() => import("./dev/hotseat.tsx")) : null,
  // #936 B65: the four-seat Duos hotseat.
  duosDev: DEV_ONLY ? routeChunk(() => import("../duos/DevDuosRoute.tsx")) : null,
  // R2784000: the card-animation motif gallery.
  fxGallery: DEV_ONLY ? routeChunk(() => import("./dev/fx.tsx")) : null,
  // R8355000: a puzzle on the practice machine, for later parts and the e2e spec.
  puzzleDev: DEV_ONLY ? routeChunk(() => import("./dev/puzzle.tsx")) : null,
  // #9260: a whole Battlegrounds game against bots, with no server.
  battlegroundsDev: DEV_ONLY ? routeChunk(() => import("./dev/battlegrounds.tsx")) : null,
  // #10376: a Jlore Jlards game from both seats, with no server.
  jlardsDev: DEV_ONLY ? routeChunk(() => import("./dev/jlards.tsx")) : null,
  // #936 B61–B64: the networked co-op board.
  duos: routeChunk(() => import("../duos/DuosRoute.tsx")),
  // #9262: Battlegrounds' door, its rules and its custom lobbies; a game's board is a chunk of its own.
  battlegrounds: routeChunk(() => import("../battlegrounds/BattlegroundsRoutes.tsx")),
  // #10376: Jlore Jlards' screens: today the game against the AI.
  jlardsPractice: routeChunk(() => import("../jlards/JlardsRoutes.tsx")),
  /** R3730000: a private lobby. */
  lobby: routeChunk(() => import("../lobby/LobbyScreen.tsx")),
  // R768000: the recent games and their replays.
  replays: routeChunk(() => import("./replays.tsx")),
  // R10222005: a site has its own sign-in, or the Jlore Studios login's.
  login: routeChunk(() => (jloreLogin() === null ? import("./login.tsx") : import("./shared-login.tsx"))),
  resetPassword: routeChunk(() => import("./reset-password.tsx")),
  // The defaulted props infer no `P`, so it is named (its `account` is optional).
  invite: routeChunk<InviteRouteProps>(() => import("./invite.tsx")),
  // Same: `account` and `portraitsGated` are optional.
  decks: routeChunk<DecksRouteProps>(() => import("./decks.tsx")),
  play: routeChunk(() => import("./play.tsx")),
  match: routeChunk(() => import("./match.tsx")),
  series: routeChunk(() => import("./series.tsx")),
  practice: routeChunk(() => import("./practice.tsx")),
  // #2705: the Dungeon run and its stats, played offline on the engine in the browser.
  dungeon: routeChunk(() => import("../dungeon/DungeonPage.tsx")),
  dungeonStats: routeChunk(() => import("../dungeon/DungeonStatsPage.tsx")),
  // #4581: the weekly Infinite Assault, played offline on the engine in the browser.
  assault: routeChunk(() => import("../assault/AssaultPage.tsx")),
  // #8360: the Puzzles hub and its screens, played on the engine in the browser.
  puzzles: routeChunk(() => import("../puzzles/PuzzlesPage.tsx")),
  privacy: routeChunk(() => import("./privacy.tsx")),
  terms: routeChunk(() => import("./terms.tsx")),
  purchases: routeChunk(() => import("./purchases.tsx")),
  copyright: routeChunk(() => import("./copyright.tsx")),
  patchNotes: routeChunk(() => import("./patch-notes.tsx")),
  almanac: routeChunk(() => import("./almanac.tsx")),
  leaderboard: routeChunk(() => import("./leaderboard.tsx")),
  collection: routeChunk(() => import("./collection.tsx")),
  // #4714: the shop draws no gate, but its chase choice reads the cosmetic offers (`fittingCards`), which ride a
  // chunk of their own: its code arrives with them.
  shop: routeChunk(() => Promise.all([import("./shop.tsx"), loadCosmeticOffers()]).then(([screen]) => screen)),
  // #4517: `/account` draws inside `EngineGate`, so its screen rides this chunk while the gate's
  // Sign out stays entry-static (`auth/signOut.ts`).
  account: routeChunk(() => import("./account.tsx")),
  // #7863: the account's bot tokens and the Bot Arena's leaderboard; #7864: the Bot API's documentation.
  accountBots: routeChunk(() => import("../bots/BotsPage.tsx")),
  arena: routeChunk(() => import("../bots/ArenaPage.tsx")),
  developers: routeChunk(() => import("../bots/DevelopersPage.tsx")),
  stats: routeChunk(() => import("./stats.tsx")),
  together: routeChunk(() => import("../together/TogetherRoute.tsx").then((module) => ({ default: module.TogetherRoute }))),
  watch: routeChunk(() => import("../together/WatchRoute.tsx").then((module) => ({ default: module.WatchRoute }))),
  // #3727: daily games, the list and one game's board, each read from the server (no socket, no engine run).
  daily: routeChunk(() => import("../daily/DailyRoute.tsx")),
  dailyGame: routeChunk(() => import("../daily/DailyBoard.tsx")),
};

/** R9939001: a friend's Battlegrounds game, watched at `/watch/:id` too, so its path alone names no chunk. */
export const battlegroundsWatchChunk = routeChunk(() => import("../battlegrounds/BattlegroundsWatch.tsx"));

export type RouteChunkName = keyof typeof routeChunks;

/** Intent toward these starts the engine too. */
const ENGINE_CHUNKS: ReadonlySet<RouteChunkName> = new Set<RouteChunkName>([
  "practice",
  "play",
  "match",
  "series",
  "duos",
  "battlegrounds",
  "jlardsPractice",
  "lobby",
  "watch",
  "dungeon",
  "dungeonStats",
  "assault",
  "puzzles",
  // The board's card faces and log lines, and the list's numbers (`dailyConstants`), are the module's.
  "daily",
  "dailyGame",
  // #4288: the catalog screens read the module's currentCatalog() behind EngineGate (#4180, #4222), so intent starts it too.
  "collection",
  "decks",
  "almanac",
  "stats",
  "patchNotes",
  "together",
  "leaderboard",
  // #4517: `/account` draws inside `EngineGate`, like the catalog screens.
  "account",
]);

/** The chunk drawing `path` (query ignored), or null. */
export function chunkAt(path: string): RouteChunkName | null {
  const pathname = stripTrailingSlashes(new URL(path, window.location.origin).pathname) || "/";
  if (matchIdOf(pathname) !== null) return "match";
  if (seriesIdOf(pathname) !== null) return "series";
  if (watchIdOf(pathname) !== null) return "watch";
  if (duosIdOf(pathname) !== null) return "duos";
  if (isBattlegroundsPath(pathname)) return "battlegrounds";
  if (isJlardsPath(pathname)) return "jlardsPractice";
  if (lobbyCodeOf(pathname) !== null) return "lobby";
  if (dailyIdOf(pathname) !== null) return "dailyGame";
  // R9231000
  if (almanacCardIdOf(pathname) !== null) return "almanac";
  // #8350: The Tower, its Infinite Assault version and the kept `/assault` are one chunk.
  if (pathname === paths.tower || pathname === paths.towerInfiniteAssault) return "assault";
  if (isPuzzlesPath(pathname)) return "puzzles";
  if (pathname === paths.tutorial) return "practice";
  for (const name of Object.keys(routeChunks) as RouteChunkName[]) {
    if (paths[name] === pathname) return name;
  }
  return null;
}

/** Each chunk once per page load. */
const prefetched = new Set<RouteChunkName>();

/** Test seam: a new page. */
export function resetRoutePrefetchForTests(): void {
  prefetched.clear();
}

/** A failure is the route's to report. */
export function prefetchRoute(path: string): void {
  if (savingData()) return;
  const name = chunkAt(path);
  if (name === null || prefetched.has(name)) return;
  prefetched.add(name);
  void routeChunks[name]?.load().catch(() => undefined);
  if (ENGINE_CHUNKS.has(name)) {
    // #4180: the sound loader awaits the module before its chunk parses against the catalog,
    // so one call starts both; `loadWasm()` is idempotent, and the test holds the single call.
    void loadSoundTables().catch(() => undefined);
    // #4222: the scene tables start beside the module too, so a face draws once both are in.
    void loadSceneData().catch(() => undefined);
  }
}

/**
 * R2630001: a gated screen's own code, and the engine's module when the screen calls it, asked for as
 * its gate mounts, beside `/api/auth/me` rather than after it. The player is going there, so saving
 * data does not hold either back, as it holds back a prefetch on intent. Both loads are shared.
 * R6058000: `EngineGate` asks for the screen's code the same way as it mounts (`engine` false: the
 * gate itself loads the module), so a screen with no account gate does not wait behind the module.
 */
export function startScreen(path: string, engine: boolean): void {
  const name = chunkAt(path);
  if (name !== null) void routeChunks[name]?.load().catch(() => undefined);
  if (engine) {
    // #4180: as above, the sound loader starts the module too.
    void loadSoundTables().catch(() => undefined);
    // #4222: as above, the scene tables start beside the module too.
    void loadSceneData().catch(() => undefined);
  }
}

const INTENT_EVENTS = ["pointerenter", "focus", "touchstart"] as const;

function routeOf(target: EventTarget | null): string | null {
  if (!(target instanceof Element)) return null;
  const control = target.closest("a[href], [data-route]");
  if (control === null) return null;
  if (control instanceof HTMLElement && control.dataset.route !== undefined) return control.dataset.route;
  if (!(control instanceof HTMLAnchorElement)) return null;
  const url = new URL(control.href);
  return url.origin === window.location.origin ? url.pathname : null;
}

/** Capture phase: `pointerenter` and `focus` do not bubble. Returns the stop. */
export function watchRouteIntent(root: Document): () => void {
  const onIntent = (event: Event): void => {
    const path = routeOf(event.target);
    if (path !== null) prefetchRoute(path);
  };
  for (const type of INTENT_EVENTS) root.addEventListener(type, onIntent, { capture: true, passive: true });
  return () => {
    for (const type of INTENT_EVENTS) root.removeEventListener(type, onIntent, { capture: true });
  };
}
