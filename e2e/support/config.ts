// A6: routes, endpoints, and fixtures are overridden through Cypress `expose`.

import {
  BACKROW_ZONES,
  DECK_SIZE,
  HAND_CAP,
  HERO_HEALTH,
  LIBRARY_CAP,
  LOADOUT_DECKS,
  MAX_COPIES,
  MAX_MANA,
  OPENING_DRAW,
  TURN_CAP_PLAYER_TURNS,
  UNIT_ZONES,
} from "../../apps/web/src/wire/engineConfig.ts";
import { ROOM_CODE_LENGTH } from "../../apps/web/src/wire/serverConfig.ts";

function env(key: string, fallback: string): string {
  const value: unknown = Cypress.expose(key);
  return typeof value === "string" && value.length > 0 ? value : fallback;
}

/** BUILD §4: override a spec seed for nightly `01` runs. */
export function seedFor(fallback: string): string {
  return env("seed", fallback);
}

/** BUILD M5-T3/M8 hotseat route. */
export function hotseatUrl(seed: string, a: string, b: string): string {
  const params = new URLSearchParams({ seed, a, b });
  return `/dev/hotseat?${params.toString()}`;
}

/** A6: routes for the specs M8 points at features rather than URLs. */
export const routes = {
  login: () => env("loginRoute", "/login"),
  invite: () => env("inviteRoute", "/invite"),
  deckbuilder: () => env("deckbuilderRoute", "/decks"),
  play: () => env("playRoute", "/play"),
  match: (matchId: string) => `${env("matchRoute", "/match")}/${matchId}`,
  /** R259: a Best-of-3 series. */
  series: (seriesId: string) => `${env("seriesRoute", "/series")}/${seriesId}`,
  /** SPEC §9.9. */
  practice: () => env("practiceRoute", "/practice"),
  /** R768000. */
  replays: () => env("replaysRoute", "/replays"),
  /** R3156000: the front screen, where spec 45 opens its Dev tools from the Dev button. */
  landing: () => env("landingRoute", "/"),
  /** #1307. */
  collection: () => env("collectionRoute", "/collection"),
  /** R1579000, R3734000: the Cards tab. */
  collectionCards: () => `${env("collectionRoute", "/collection")}?section=cards`,
  /** Issue #3734, R3734000: the Progress tab: the wallet, the set tracks, the Fleet track and the quests. */
  collectionProgress: () => `${env("collectionRoute", "/collection")}?section=progress`,
  /** Issue #3734, R3734000: a Collection tab by its name: cards, decks, cosmetics or progress. */
  collectionTab: (tab: "cards" | "decks" | "cosmetics" | "progress") => `${env("collectionRoute", "/collection")}?section=${tab}`,
  /** #1577, R1580000: where spec 45 buys, opens and redeems. */
  shop: () => env("shopRoute", "/shop"),
  /** #5818: the storefront at one category, by its `?c=`, as `collectionTab` names a Collection tab. */
  shopCategory: (category: "featured" | "packs" | "cosmetics" | "tokens") => `${env("shopRoute", "/shop")}?c=${category}`,
  /** #3727: the Daily screen, and one daily game's board. */
  daily: () => env("dailyRoute", "/daily"),
  dailyGame: (matchId: string) => `${env("dailyRoute", "/daily")}/${matchId}`,
};

/** A6: `WS_PATH` is `/ws/match`; support type-checks without `apps/*`. */
export const server = {
  http: () => env("apiUrl", "http://localhost:8787"),
  ws: () => env("wsUrl", "ws://localhost:8787/ws/match"),
};

/**
 * Spec 49 (R3074000): the dev dashboard's own client, `apps/admin`'s `vite preview` of its
 * `build:e2e`, which proxies `/api` to the server (apps/admin/README.md).
 */
export const adminClient = {
  url: () => env("adminUrl", "http://localhost:5174"),
};

export function apiUrl(path: string): string {
  return `${server.http()}${path}`;
}

export function bearerHeaders(token: string): Record<string, string> {
  return { authorization: `Bearer ${token}` };
}

/** R144: the `E2E=1` server's reseed (`POST`, no token): the fixture accounts and invite codes as a boot leaves them. */
export const E2E_RESEED_PATH = "/api/e2e/reseed";

/** A10: specs seed the session key before load; it must survive spec 05's mid-match reload. */
export const SESSION_STORAGE_KEY = "jackioh.e2e.session";

/** A17/R256: mirrors unsynced drafts, including the L3/L6 cases spec 09 restores. */
export function deckMirrorKey(profileId: string): string {
  return `jackioh.decks.v1.${profileId}`;
}

/** SPEC §9.10, R294: completed tutorial lessons, seeded and read by specs 22 and 23. */
export const TUTORIAL_PROGRESS_KEY = "jackioh.tutorial.v1";
export const TUTORIAL_PROGRESS_VERSION = 1;

/** R290, R2533000, R2533001: spec 23 compares the tutorial opponent handicap to the engine constant. */
export const TUTORIAL_HANDICAP = {
  deckSize: 12,
  manaBonus: 0,
  manaCap: 3,
  extraOpeningCards: 0,
  extraDrawsPerTurn: 0,
  heroHealth: 20,
  tutorialCardsOnly: true,
  deckCopies: 4,
} as const;

export type E2EAccount = { email: string; password: string; token: string };

/**
 * A6: `pending` waits at the spec-10 invite gate; `p1`/`p2` own every card, as do `p3`/`p4`, a 2v2 lobby's
 * other two people (spec 55, R3731000). R1310004: `econ` waits there too, for spec 45 to redeem (R1310000);
 * the E2E server counts it alone as a dev account.
 */
export const accounts: Record<"p1" | "p2" | "p3" | "p4" | "pending" | "econ", () => E2EAccount> = {
  p1: () => ({ email: env("p1Email", "e2e-p1@jackioh.test"), password: env("p1Password", "e2e-p1-password"), token: env("p1Token", "e2e-token-p1") }),
  p2: () => ({ email: env("p2Email", "e2e-p2@jackioh.test"), password: env("p2Password", "e2e-p2-password"), token: env("p2Token", "e2e-token-p2") }),
  p3: () => ({ email: env("p3Email", "e2e-p3@jackioh.test"), password: env("p3Password", "e2e-p3-password"), token: env("p3Token", "e2e-token-p3") }),
  p4: () => ({ email: env("p4Email", "e2e-p4@jackioh.test"), password: env("p4Password", "e2e-p4-password"), token: env("p4Token", "e2e-token-p4") }),
  pending: () => ({ email: env("pendingEmail", "e2e-pending@jackioh.test"), password: env("pendingPassword", "e2e-pending-password"), token: env("pendingToken", "e2e-token-pending") }),
  econ: () => ({ email: env("econEmail", "e2e-econ@jackioh.test"), password: env("econPassword", "e2e-econ-password"), token: env("econToken", "e2e-token-econ") }),
};

/** A6: seeded invite codes cover each §9.4 failure mode and success. */
export const inviteCodes = {
  good: () => env("goodCode", "ABCD-EFGH-JKMN-PQRS"),
  missing: () => env("missingCode", "ZZZZ-ZZZZ-ZZZZ-ZZZZ"),
  expired: () => env("expiredCode", "XPRD-XPRD-XPRD-XPRD"),
  exhausted: () => env("exhaustedCode", "XHST-XHST-XHST-XHST"),
};

/** `prefers-reduced-motion: reduce`: the board draws every view as it arrives (BUILD M5-T4). */
export function preferReducedMotion(win: Cypress.AUTWindow): void {
  const real = win.matchMedia.bind(win);
  win.matchMedia = (query: string): MediaQueryList => {
    if (query.replace(/\s+/g, "") !== "(prefers-reduced-motion:reduce)") return real(query);
    return {
      matches: true,
      media: query,
      onchange: null,
      addListener: () => undefined,
      removeListener: () => undefined,
      addEventListener: () => undefined,
      removeEventListener: () => undefined,
      dispatchEvent: () => false,
    } as unknown as MediaQueryList;
  };
}

/** BUILD M8: assertion timeouts; specs never sleep with `cy.wait(ms)`. */
export const timeouts = {
  /** BUILD M5-T4: R82 can make the longest burst; 4 s left too little CI slack, while 8 s still fails stalled assertions. */
  animation: 8_000,
  /** M6-T4: a server view push or seat handover. */
  view: 10_000,
  game: 180_000,
  task: 20_000,
  /** Spec 38: one axe-core run over a whole page, a board included. */
  axe: 30_000,
};

/** BUILD M5-T1's two sizes; spec 47 measures the board at the phone's. The menus run at `MENU_SIZES`. */
export const viewports = {
  desktop: { label: "desktop", width: 1280, height: 720 },
  phone: { label: "phone", width: 390, height: 844 },
} as const;
export type MenuViewport = (typeof viewports)[keyof typeof viewports];

/**
 * Issue #3728's device sizes (R3728000), the one list every menu layout spec runs: spec 46 holds each
 * menu to one screen at every one (R1581000), spec 47 measures its tap areas (R2122000), spec 51 follows
 * the menus' shell and spec 38 runs axe on it: two desktops, iPads held either way, an iPad mini upright
 * and BUILD M5-T1's phone.
 */
export const MENU_SIZES = [
  { label: "desktop-1440x900", width: 1440, height: 900 },
  { label: "desktop-1280x720", width: 1280, height: 720 },
  { label: "ipad-landscape-1180x820", width: 1180, height: 820 },
  { label: "ipad-landscape-1366x1024", width: 1366, height: 1024 },
  { label: "ipad-portrait-820x1180", width: 820, height: 1180 },
  { label: "ipad-mini-portrait-744x1133", width: 744, height: 1133 },
  { label: "phone-390x844", width: 390, height: 844 },
] as const;
export type MenuSize = (typeof MENU_SIZES)[number];

/** SPEC §2 / BUILD §2 constants so specs do not hard-code them. */
export const constants = {
  /** §2.6 L2, the engine's own (`crates/engine/src/config.rs`, via the web's wire layer). */
  DECK_SIZE,
  MAX_COPIES,
  MAX_MANA,
  HERO_HEALTH,
  TURN_CAP_PLAYER_TURNS,
  HAND_CAP,
  UNIT_ZONES,
  BACKROW_ZONES,
  OPENING_DRAW,
  ROOM_CODE_LENGTH,
  DECKS_PER_LOADOUT: LOADOUT_DECKS,
  /** R80: a library holds at most this many cards (`LIBRARY_CAP`), so no handicap deck is larger. */
  LIBRARY_CAP,
};

/** R201: spec 25 seeds effects settings so its screenshot catches a notice. */
export const FX_SETTINGS_KEY = "jackioh.fx.v1";

/** `CARD_SETTINGS_KEY` in apps/web/src/cards/settings.ts: a spec that reads a Mythic's words seeds `fullArt: false` (R3343001). */
export const CARD_SETTINGS_KEY = "jackioh.cards.settings.v1";

/**
 * R1310004: `E2E_FULL_ART_GATED_KEY` in apps/web/src/cards/fullArt.ts. A development build gates full
 * art on ownership (R1313000) only when this key holds "1" as the page loads; only spec 45 sets it.
 */
export const FULL_ART_GATED_KEY = "jackioh.e2e.fullArtGated";
