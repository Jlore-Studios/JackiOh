// The client's one door onto `crates/server`'s REST surface.
//
// CLAUDE.md rule 7: nothing here decides a rule; no L1–L6 message is ever composed in the browser. A
// `LoadoutIssue.message` is the validator's own sentence (`crates/engine/src/validator.rs`, one module
// for client and server, SPEC §9.4) or the server's untouched relay of it: a second copy would be a
// second source of truth. Every shape below is what `crates/server/src/api/*.rs` returns; every error
// is `{ error: { code, message, details? } }` from `crates/server/src/api/http.rs`.

import type { ReplayRefusal, ReplayStep } from "@jackioh/engine";
import type { CardDefs, FormatPick, GameOverReason, LeanPick, PlayerId, PortraitId, PrintedRarity, SetName } from "@jackioh/shared";

import { API_REQUEST_TIMEOUT_SECONDS } from "@jackioh/server-config";

import type { CardTier } from "../wire/generated/CardTier.ts";
import type { CardTrait } from "../wire/generated/CardTrait.ts";
import type { FacePicks } from "../profile/face.ts";
import type { CosmeticRarity } from "../wire/generated/cosmetics.ts";
import type { FleetTrackView } from "../wire/generated/FleetTrackView.ts";
import type { ProfileFace } from "../wire/generated/ProfileFace.ts";
import type { RolledKind } from "../wire/generated/RolledKind.ts";
import type { StatsFace } from "../wire/generated/StatsFace.ts";
import type { VariantKind } from "../wire/generated/VariantKind.ts";
import { fetchWithTimeout } from "./fetchWithTimeout.ts";
import { isDeviceKey } from "./guest.ts";
import { stripTrailingSlashes } from "./navigate.ts";
import {
  expireRead,
  forgetRead,
  freshRead,
  keepRead,
  noteWrite,
  rememberRead,
  updateCachedRead,
  writeEpoch,
} from "./readCache.ts";
import { whileSpending } from "./spending.ts";

const DEFAULT_HTTP_URL = "http://localhost:8787";

/**
 * `VITE_SERVER_HTTP_URL` is public (`crates/server/src/env.rs` `PUBLIC_ENV_VARS`). The default is
 * the port `crates/server` listens on, which `e2e/support/config.ts` points at.
 */
export function apiBaseUrl(): string {
  const configured: unknown = import.meta.env.VITE_SERVER_HTTP_URL;
  const base = typeof configured === "string" && configured.length > 0 ? configured : DEFAULT_HTTP_URL;
  return stripTrailingSlashes(base);
}

const DEFAULT_WS_URL = "ws://localhost:8787/ws/match";

/** `WS_PATH` in `crates/server/src/actor/ws_server.rs` is `/ws/match`; the default mirrors it. */
export function matchSocketUrl(): string {
  const configured: unknown = import.meta.env.VITE_SERVER_WS_URL;
  return typeof configured === "string" && configured.length > 0 ? configured : DEFAULT_WS_URL;
}

const MATCH_SOCKET_PATH = /\/ws\/match\/?$/u;

/** A socket on the same server as `/ws/match` (#936: `/ws/duos`, `/ws/watch`), so one variable names the server. */
export function serverSocketUrl(path: string, base: string = matchSocketUrl()): string {
  try {
    const url = new URL(base);
    url.pathname = MATCH_SOCKET_PATH.test(url.pathname) ? url.pathname.replace(MATCH_SOCKET_PATH, path) : path;
    return url.toString();
  } catch {
    // A relative test address.
    return MATCH_SOCKET_PATH.test(base) ? base.replace(MATCH_SOCKET_PATH, path) : `${stripTrailingSlashes(base)}${path}`;
  }
}

/** `crates/server/src/api/http.rs` `ApiErrorCode`, as the client sees it: an opaque string. */
export type ApiErrorBody = { code: string; message: string; details?: unknown };

/** A refusal from the server, carrying its code and message verbatim. Never reworded here. */
export class ApiRequestError extends Error {
  readonly status: number;
  readonly code: string;
  readonly details: unknown;

  constructor(status: number, body: ApiErrorBody) {
    super(body.message);
    this.name = "ApiRequestError";
    this.status = status;
    this.code = body.code;
    this.details = body.details;
  }
}

/**
 * The transport failed: no response, or none within `API_REQUEST_TIMEOUT_SECONDS`. The browser's own
 * wording ("Failed to fetch", Safari's "Load failed") says nothing to a player and is kept aside.
 */
export const API_UNREACHABLE_MESSAGE = "Couldn't reach JackiOh. Check your connection, then try again.";

export class ApiUnreachableError extends Error {
  /** What the transport said, for a debugger; never shown. */
  readonly transportError: unknown;

  constructor(transportError: unknown) {
    super(API_UNREACHABLE_MESSAGE);
    this.name = "ApiUnreachableError";
    this.transportError = transportError;
  }
}

export type RequestOptions = {
  method?: "GET" | "POST" | "PUT" | "DELETE";
  /** The bearer token, or a guest's device key (`guest.ts`). Omitted for the `auth: "none"` routes. */
  token?: string | null;
  body?: unknown;
  signal?: AbortSignal;
  /** An `Idempotency-Key`: a spend's (R2124000, `spendRequest` below), a puzzle try's (R9529000) or a daily seek's (R9566000). */
  idempotencyKey?: string;
  /**
   * The request outlives the page (`fetch`'s `keepalive`): a held deletion sent as the page goes away
   * (R2119000), and every autosave (R9031000). A body over `KEEPALIVE_BODY_MAX_BYTES` goes without it.
   */
  keepalive?: boolean;
};

/** How a write goes; `keepalive` for one that must outlive the page (R2119000, R9031000). */
export type SendOptions = { keepalive?: boolean };

/**
 * R9031000: the largest body, in UTF-8 bytes, sent with `keepalive`. The browser refuses one once the
 * `keepalive` bodies in flight pass 64 KiB together, so half of that lets a deck save and a settings
 * save go at once.
 */
export const KEEPALIVE_BODY_MAX_BYTES = 32 * 1024;

function errorBodyOf(value: unknown, status: number): ApiErrorBody {
  if (typeof value === "object" && value !== null) {
    const error = (value as { error?: unknown }).error;
    if (typeof error === "object" && error !== null) {
      const code = (error as { code?: unknown }).code;
      const message = (error as { message?: unknown }).message;
      if (typeof code === "string" && typeof message === "string") {
        return { code, message, details: (error as { details?: unknown }).details };
      }
    }
  }
  return { code: "internal", message: bodylessMessage(status) };
}

/** A bodyless refusal's message, never shown by a failed read (R7364000). */
export function bodylessMessage(status: number): string {
  return `the server answered ${String(status)}`;
}

const signedInListeners = new Set<() => void>();

/**
 * R3210000: hears every request that carries a token as it goes out; the server counts each as presence
 * (`together/presence.ts`). Answers the function that stops hearing. A read that joins one already out
 * (R3206000) or is answered by a fresh kept answer sends nothing, so it is not heard: the server did not
 * see it either.
 */
export function onSignedInRequest(listener: () => void): () => void {
  signedInListeners.add(listener);
  return () => {
    signedInListeners.delete(listener);
  };
}

/** One request, as it goes out: the parsed body on 2xx, else `ApiRequestError`, so no caller checks `response.ok`. */
async function send<T>(path: string, options: RequestOptions): Promise<T> {
  const headers: Record<string, string> = {};
  if (options.token !== undefined && options.token !== null && options.token.length > 0) {
    // R10417000: a device's key goes by its own scheme, which reaches only what a guest may do.
    headers.authorization = `${isDeviceKey(options.token) ? "Device" : "Bearer"} ${options.token}`;
    for (const listener of signedInListeners) listener();
  }
  if (options.body !== undefined) headers["content-type"] = "application/json";
  if (options.idempotencyKey !== undefined) headers["idempotency-key"] = options.idempotencyKey;

  const body = options.body === undefined ? undefined : JSON.stringify(options.body);
  // R9031000: measured in bytes, as the browser counts them (a deck's name may be multi-byte).
  const keepalive =
    options.keepalive === true && (body === undefined || new TextEncoder().encode(body).length <= KEEPALIVE_BODY_MAX_BYTES);

  // A request that never answers must not leave a screen on "Redeeming…" for ever. Headers and body
  // share the helper's one wait (and the caller's abort), so a `fetch` that ignores its signal still
  // gives up, and a mid-body stall answers at the same overall deadline. Every transport failure
  // still reads as unreachable; only a parsed refusal is an `ApiRequestError`.
  let response: Response;
  let text: string;
  try {
    const fetched = await fetchWithTimeout(
      `${apiBaseUrl()}${path}`,
      {
        method: options.method ?? "GET",
        headers,
        ...(body === undefined ? {} : { body }),
        ...(keepalive ? { keepalive: true } : {}),
        ...(options.signal === undefined ? {} : { signal: options.signal }),
      },
      API_REQUEST_TIMEOUT_SECONDS * 1000,
      (answer) => answer.text(),
    );
    response = fetched.response;
    text = fetched.body;
  } catch (cause) {
    throw new ApiUnreachableError(cause);
  }

  let parsed: unknown = null;
  if (text.length > 0) {
    try {
      parsed = JSON.parse(text);
    } catch {
      parsed = null;
    }
  }
  if (!response.ok) throw new ApiRequestError(response.status, errorBodyOf(parsed, response.status));
  return parsed as T;
}

/** A `GET` of one account's path that is out, and how many callers still wait on it. */
type Flight = { controller: AbortController; waiting: number; answer: Promise<unknown> };

const flights = new Map<string, Flight>();

/**
 * R3206000: a `GET` while one of the same path and token is out waits on that one's answer instead of
 * sending another. The read runs on its own controller, which the last caller to leave aborts, so one
 * caller's abort never reaches the others'. The write count (`writeEpoch`) is in the key: a read asked
 * after a write never joins one sent before it.
 */
async function sharedGet<T>(path: string, token: string | null | undefined, outer: AbortSignal | undefined): Promise<T> {
  if (outer?.aborted === true) throw new ApiUnreachableError(outer.reason);
  const key = `${String(writeEpoch())}\n${token ?? ""}\n${path}`;
  let flight = flights.get(key);
  if (flight === undefined) {
    const controller = new AbortController();
    const made: Flight = { controller, waiting: 0, answer: send<unknown>(path, { token, signal: controller.signal }) };
    flights.set(key, made);
    const settled = (): void => {
      if (flights.get(key) === made) flights.delete(key);
    };
    void made.answer.then(settled, settled);
    flight = made;
  }
  const mine = flight;
  mine.waiting += 1;
  if (outer === undefined) return (await mine.answer) as T;

  let onAbort = (): void => undefined;
  const aborted = new Promise<never>((_resolve, reject) => {
    onAbort = () => {
      mine.waiting -= 1;
      if (mine.waiting === 0) {
        mine.controller.abort();
        if (flights.get(key) === mine) flights.delete(key);
      }
      reject(new ApiUnreachableError(outer.reason));
    };
  });
  outer.addEventListener("abort", onAbort, { once: true });
  try {
    return (await Promise.race([mine.answer, aborted])) as T;
  } finally {
    outer.removeEventListener("abort", onAbort);
  }
}

/**
 * One request: the parsed body on 2xx, else `ApiRequestError`, so no caller checks `response.ok`. A `GET`
 * shares a read of the same path and token that is already out (R3206000); anything else is sent as it
 * is and never shared. A request with an `Idempotency-Key` (a spend, R2124000, a puzzle try, R9529000, or a
 * daily seek, R9566000) counts as a write once it settles, answer or refusal: one that failed may still have run, so a read out
 * beside it is not kept. Any other write counts only when its caller folds, remembers or drops a kept read.
 */
export function apiRequest<T>(path: string, options: RequestOptions = {}): Promise<T> {
  const isRead =
    (options.method ?? "GET") === "GET" &&
    options.body === undefined &&
    options.keepalive !== true &&
    options.idempotencyKey === undefined;
  if (isRead) return sharedGet<T>(path, options.token, options.signal);
  const sent = send<T>(path, options);
  return options.idempotencyKey === undefined ? sent : sent.finally(noteWrite);
}

/**
 * R2125000: the menu reads whose last answer is kept (`net/readCache.ts`), by path; also `cardStatsPath`
 * and `FRIENDS_PATH` (`net/social.ts`). Nothing a match, a duos room, a watch or a replay reads is here.
 */
export const keptPaths = {
  collection: "/api/collection",
  cosmetics: "/api/cosmetics",
  favorites: "/api/cosmetics/favorites",
  quests: "/api/quests",
  packs: "/api/packs",
  wallet: "/api/wallet",
  tracks: "/api/tracks",
  tokens: "/api/tokens",
  cosmeticPacks: "/api/cosmetic-packs",
  decks: "/api/decks",
  leaderboard: "/api/leaderboard",
  puzzleBoards: "/api/puzzles/leaderboards",
} as const;

/**
 * R2125000: a `GET` whose answer is kept for the next visit. A refusal or a failed read keeps what was
 * there. R3206000: an answer younger than `READ_CACHE_FRESH_MS` is the answer, and no read is sent; and
 * one that finished after a write landed is not kept, since it may show what the write has changed.
 */
export async function keptGet<T>(path: string, token: string | null, signal?: AbortSignal): Promise<T> {
  const fresh = freshRead<T>(token, path);
  if (fresh !== undefined) return fresh;
  const epoch = writeEpoch();
  const answer = await apiRequest<T>(path, { token, signal });
  if (writeEpoch() === epoch) keepRead(token, path, answer);
  return answer;
}

/** R3206000: drops the kept answers a write changed and its own answer does not carry. */
function forgetReads(token: string, paths: readonly string[]): void {
  for (const path of paths) forgetRead(token, path);
}

// R2124000: a spend runs once. Every spend sends an `Idempotency-Key` minted at the press and resent by
// its retries, so a spend the server finished after we gave up spends nothing again. Any answer but a
// 429 (which ran nothing, R2378000) or a server error ends the press; a press is the spend's path and
// body. Each spend is out (`net/spending.ts`) until it settles.

const FIRST_SERVER_ERROR_STATUS = 500;

/** R2378000: ran nothing (a spend past the ones waiting their turn, or R109's limit). */
const RAN_NOTHING_STATUS = 429;

/** Whether a failed press was answered, so the next press mints a key: a timeout, a server error and a 429 are no answer. */
export function endsPress(cause: unknown): boolean {
  return cause instanceof ApiRequestError && cause.status < FIRST_SERVER_ERROR_STATUS && cause.status !== RAN_NOTHING_STATUS;
}

const unansweredKeys = new Map<string, string>();

function spendRequest<T>(path: string, token: string, body: unknown): Promise<T> {
  const press = `${path} ${JSON.stringify(body)}`;
  const idempotencyKey = unansweredKeys.get(press) ?? globalThis.crypto.randomUUID();
  unansweredKeys.set(press, idempotencyKey);
  return whileSpending(async () => {
    try {
      const answer = await apiRequest<T>(path, { method: "POST", token, body, idempotencyKey });
      unansweredKeys.delete(press);
      return answer;
    } catch (cause) {
      if (endsPress(cause)) unansweredKeys.delete(press);
      throw cause;
    }
  });
}

/** `GET /api/auth/me` (`auth: "user"`): the code screen's own read (§9.4). */
export type MeResponse = {
  // R612: the hidden rating is never sent, not even to its owner; the client shows `GET /api/ranked`'s rank.
  profile: { id: string; status: "pending" | "active" | "banned" };
  needsInviteCode: boolean;
  emailVerified: boolean;
  /** §9.5: the match this profile is in, or null. What `/play` waits on after it queues. */
  currentMatchId: string | null;
  /**
   * R330: the Conquest series this profile is in (not over), or null; set between games too, so `/play`
   * can send a paired player to pick. Optional because an older server (before R259) omits it.
   */
  currentSeriesId?: string | null;
  /** R1566000: the live co-op match this profile is seated in, or null (it sets no `currentMatchId`). Optional. */
  currentDuosMatchId?: string | null;
  /**
   * R8982000: the player's bot is in an online game, by its token's name; `currentMatchId` and `currentSeriesId`
   * are then null, since the player cannot join it. Missing when no bot of theirs plays.
   */
  botGame?: { name: string };
  /** So a player can see who they are signed in as. */
  email: string | null;
  /** R1435: the caller's username. Optional: an older server or a test stub omits it. */
  username?: OwnUsername;
  /** R757000: a pending account that has not answered the age screen. Missing means nothing is owed. */
  ageCheckOwed?: boolean;
  /** R757001: the account has not agreed to the terms in force (`TERMS_VERSION`). Missing: not owed. */
  termsOwed?: boolean;
  /** R897000: whether this profile holds an open queue ticket. Missing never ends a wait. */
  queued?: boolean;
  /** R1300000: the server's `DEV_PROFILE_IDS` lists this account (it checks again on every dev route). */
  isDev?: boolean;
  /**
   * R9249051: whether this server has Battlegrounds open. Missing (an older server) means closed. A signed-out
   * page asks `GET /api/battlegrounds/constants`, a 404 while closed.
   */
  battlegroundsOpen?: boolean;
  /**
   * R10375003: whether this server has Jlore Jlards open. Missing (an older server) means closed. A signed-out
   * page asks `GET /api/jlards/constants`, a 404 while closed.
   */
  jlardsOpen?: boolean;
  /** R10420004: whether Casual and guest play are open. Missing: closed. */
  guestPlay?: boolean;
  /** R9256005: the live Battlegrounds game this profile still plays in, or null. */
  currentBattlegroundsGameId?: string | null;
  /** R9257000: whether this profile waits in Battlegrounds' ranked queue. Missing never ends a wait. */
  battlegroundsQueued?: boolean;
};

/** The caller's own username, as `/api/auth/me` and every username route answer with it (R1435). */
export type OwnUsername = {
  /** `Max` or `Max#3`. */
  name: string;
  /** Epoch ms when the next change is allowed, or null when a change is allowed now. */
  nextChangeAt: number | null;
  /** True while the username prompt shown after activation is still owed. */
  promptOwed: boolean;
};

/** `GET /api/profile`: the account screen's read — identity plus the ladder record. */
export type ProfileResponse = {
  id: string;
  email: string | null;
  status: "pending" | "active" | "banned";
  // R612: no hidden rating here either.
  record: { wins: number; losses: number; draws: number };
  /** 0..1, or null when nothing has been played. Computed server-side so the two cannot differ. */
  winRate: number | null;
  /** R3733000: epoch ms the account was made; an older server omits it. */
  createdAt?: number;
  /** R10039001: the profile picture and frame picked, each null until one is; an older server omits it. */
  face?: FacePicks;
};

export function getProfile(token: string): Promise<ProfileResponse> {
  return apiRequest<ProfileResponse>("/api/profile", { token });
}

/** `PUT /api/profile/face` (`active`, R10039001): a key left out keeps its pick; 400 for an id of another kind or one not owned. */
export async function putProfileFace(token: string, change: { picture?: string; frame?: string }): Promise<FacePicks> {
  return (await apiRequest<{ face: FacePicks }>("/api/profile/face", { method: "PUT", token, body: change })).face;
}

/** `GET /api/device-accounts` (R10417002): a 404 while guest play is off, and a null key while no account can be made. */
export type DeviceAccountsResponse = { open: boolean; siteKey: string | null };

export function getDeviceAccounts(): Promise<DeviceAccountsResponse> {
  return apiRequest<DeviceAccountsResponse>("/api/device-accounts");
}

export type DeviceAccountRequest = { termsVersion: string; birthYear: number; birthMonth: number; turnstileToken: string };

/** R10417000: makes this device's account; the key is shown this once. */
export function createDeviceAccount(body: DeviceAccountRequest): Promise<{ key: string; username: string }> {
  return apiRequest<{ key: string; username: string }>("/api/device-accounts", { method: "POST", body });
}

export function getMe(token: string): Promise<MeResponse> {
  return apiRequest<MeResponse>("/api/auth/me", { token });
}

/** R10222003: has the server ask the Jlore Studios login whether this player has an address there by now. */
export function checkJloreAddress(token: string): Promise<{ emailVerified: boolean }> {
  return apiRequest<{ emailVerified: boolean }>("/api/jlore/address", { method: "POST", token, body: {} });
}

// Usernames (R1435, R1436). The server validates, normalizes and tags a name; the client saves exactly
// the username the server's preview named, so a player never gets a tag they were not shown.

/** Why the server refused a name. Its `message` is the sentence a player reads, shown as is. */
export type UsernameRefusal = "characters" | "mixed_scripts" | "too_short" | "too_long" | "not_allowed" | "unchanged";

/** `GET /api/username/preview`: what a save of `name` would give; `tagged`: the base is taken. */
export type UsernamePreview =
  | { ok: true; base: string; username: string; tagged: boolean }
  | { ok: false; reason: UsernameRefusal; message: string }
  | { ok: false; reason: "cooldown"; message: string; nextChangeAt: number };

export function previewUsername(token: string, name: string, signal?: AbortSignal): Promise<UsernamePreview> {
  return apiRequest<UsernamePreview>(`/api/username/preview?name=${encodeURIComponent(name)}`, { token, signal });
}

/**
 * `PUT /api/username` with a preview's `username`, exactly. Refusals: 400 `bad_request` with the
 * refusing preview in `details`, 409 `conflict` with a fresh one when the outcome changed since the
 * player looked. `usernamePreviewOf` reads either. Every 200 carries the caller's own `username`; saving the
 * name the caller already has writes nothing and also carries the verdict (`preview`, the cooldown or the
 * unchanged one), which this ignores.
 */
export async function saveUsername(token: string, username: string): Promise<OwnUsername> {
  return (
    await apiRequest<{ username: OwnUsername; preview?: UsernamePreview }>("/api/username", {
      method: "PUT",
      token,
      body: { username },
    })
  ).username;
}

/** `POST /api/username/skip`: answers the prompt after activation, keeping the default name. */
export async function skipUsernamePrompt(token: string): Promise<OwnUsername> {
  return (await apiRequest<{ username: OwnUsername }>("/api/username/skip", { method: "POST", token, body: {} }))
    .username;
}

/** The preview a username refusal carries in its `details`, or null for any other error. */
export function usernamePreviewOf(error: unknown): UsernamePreview | null {
  if (!(error instanceof ApiRequestError)) return null;
  const details = error.details;
  if (typeof details !== "object" || details === null) return null;
  const { ok } = details as { ok?: unknown };
  if (ok === true) {
    const { base, username, tagged } = details as { base?: unknown; username?: unknown; tagged?: unknown };
    return typeof base === "string" && typeof username === "string" && typeof tagged === "boolean"
      ? (details as UsernamePreview)
      : null;
  }
  if (ok !== false) return null;
  const { reason, message } = details as { reason?: unknown; message?: unknown };
  if (typeof reason !== "string" || typeof message !== "string") return null;
  if (reason === "cooldown" && typeof (details as { nextChangeAt?: unknown }).nextChangeAt !== "number") return null;
  return details as UsernamePreview;
}

/**
 * `POST /api/account/consent` (R757000, R757001): agreement to `termsVersion` and, while the age check
 * is owed, the month and year of birth, which the server does not keep. Refusals: 403 `under_age` (the
 * account is deleted), 409 `update_required` (the terms changed), 400 `bad_request`.
 */
export function postConsent(
  token: string,
  body: { termsVersion: string; birthYear?: number; birthMonth?: number },
): Promise<{ ageCheckOwed: boolean; termsOwed: boolean }> {
  return apiRequest<{ ageCheckOwed: boolean; termsOwed: boolean }>("/api/account/consent", {
    method: "POST",
    token,
    body,
  });
}

/** `DELETE /api/account` (204, no body). What it removes and what it keeps is the server's to decide. */
export async function deleteAccount(token: string): Promise<void> {
  await apiRequest<null>("/api/account", { method: "DELETE", token });
}

// The dev tools (SPEC §14.10, R1300000): each answers 403 `forbidden` to an account `DEV_PROFILE_IDS`
// does not list, and 400 to an amount that is not a positive whole number; the client sends what was typed.

/** What `POST /api/dev/clear/:part` clears: one holding, or all five. */
export type DevClearPart = "cards" | "cosmetics" | "jlore" | "counters" | "tracks" | "everything";

/** A set track as the server holds it (SPEC §14.7). */
export type DevSetTrack = { setId: string; xp: number; level: number; rewardsClaimed: number };

/** XP to a shipped set's track, through the level curve. */
export function devGiveXp(token: string, setId: SetName, xp: number): Promise<{ track: DevSetTrack }> {
  return apiRequest<{ track: DevSetTrack }>("/api/dev/xp", { method: "POST", token, body: { setId, xp } });
}

export function devGiveJlore(token: string, jlore: number): Promise<{ jlore: number }> {
  return apiRequest<{ jlore: number }>("/api/dev/jlore", { method: "POST", token, body: { jlore } });
}

/** Every card and cosmetic, answering the ledger rows written. */
export function devFill(token: string): Promise<{ cards: number; cosmetics: number }> {
  return apiRequest<{ cards: number; cosmetics: number }>("/api/dev/fill", { method: "POST", token, body: {} });
}

/** R3156001: every cosmetic the fill grants and nothing else, answering the ledger rows written. */
export function devUnlockCosmetics(token: string): Promise<{ cosmetics: number }> {
  return apiRequest<{ cosmetics: number }>("/api/dev/cosmetics", { method: "POST", token, body: {} });
}

export function devClear(token: string, part: DevClearPart): Promise<{ written: number }> {
  return apiRequest<{ written: number }>(`/api/dev/clear/${part}`, { method: "POST", token, body: {} });
}

export type DevBar = "card" | "cosmetic";

/** R1310003: `POST /api/dev/bar/:bar` (SPEC §14.5): fills that token bar so it pays its token at once. */
export function devFillBar(token: string, bar: DevBar): Promise<{ written: number }> {
  return apiRequest<{ written: number }>(`/api/dev/bar/${bar}`, { method: "POST", token, body: {} });
}

/** A quest at once (§14.9); 409 while the most are held. */
export function devGiveQuest(token: string): Promise<{ quest: QuestView }> {
  return apiRequest<{ quest: QuestView }>("/api/dev/quests", { method: "POST", token, body: {} });
}

/** Completes a held quest, answering what it paid; 404 for one not held. */
export function devCompleteQuest(token: string, questId: string): Promise<{ completed: string; jlore: number; xp: number }> {
  return apiRequest<{ completed: string; jlore: number; xp: number }>(`/api/dev/quests/${encodeURIComponent(questId)}/complete`, {
    method: "POST",
    token,
    body: {},
  });
}

/** R9898000: `POST /api/dev/synthetic`: sets or clears the staff's hidden mark on the account of that username. */
export function devSynthetic(token: string, username: string, synthetic: boolean): Promise<{ username: string; synthetic: boolean }> {
  return apiRequest<{ username: string; synthetic: boolean }>("/api/dev/synthetic", {
    method: "POST",
    token,
    body: { username, synthetic },
  });
}

// Sign-in and sign-up are NOT here: SPEC §9.2 sends the browser straight to the auth provider, from
// `net/auth.ts`. The server's `/api/auth/signin` is BUILD M8's fixture-account path, which answers 503 in
// a normal deployment, so a helper for it would be a sign-in that silently fails. The one sign-in that
// reaches this server is a username's (R1443), via `net/auth.ts`'s `signInWithUsername`.

/**
 * `GET /api/codes/status`: whether redemption is paused, and how many redemptions are left in §9.4's
 * window. `attemptsRemaining` is optional (an older server omits it; the screen then invents no
 * number) and advisory: the per-IP limit can still refuse first (the 429 covers it).
 */
export type CodeStatusResponse = {
  redemptionEnabled: boolean;
  retryAfterMs: number;
  attemptsRemaining?: number;
  /** With no tries left, how long until one comes back; 0 otherwise (R192). Optional, as above. */
  attemptsRetryAfterMs?: number;
};

/**
 * R192: how long a `rate_limited` refusal says to wait (`details.retryAfterMs`), else null. Never read
 * from any other code: R145's `invalid_code` carries no details on purpose.
 */
export function retryAfterMsOf(error: unknown): number | null {
  if (!(error instanceof ApiRequestError) || error.code !== "rate_limited") return null;
  const details = error.details;
  if (typeof details !== "object" || details === null) return null;
  const retryAfterMs = (details as { retryAfterMs?: unknown }).retryAfterMs;
  if (typeof retryAfterMs !== "number" || !Number.isFinite(retryAfterMs) || retryAfterMs < 0) return null;
  return retryAfterMs;
}

export function getCodeStatus(token: string): Promise<CodeStatusResponse> {
  return apiRequest<CodeStatusResponse>("/api/codes/status", { token });
}

/** `POST /api/codes/redeem`: flips pending to active (§9.4). */
export type RedeemResponse = { status: "active"; needsInviteCode: false };

export function redeemCode(token: string, code: string): Promise<RedeemResponse> {
  return spendRequest<RedeemResponse>("/api/codes/redeem", token, { code });
}

export type CollectionEntry = { cardId: string; quantity: number };
export type CollectionResponse = { catalogVersion: string; entries: CollectionEntry[] };

export function getCollection(token: string): Promise<CollectionResponse> {
  return keptGet<CollectionResponse>(keptPaths.collection, token);
}

/** R1313000: `GET /api/cosmetics`, the caller's own cosmetics, per card and on the account. */
export type OwnedCosmeticsResponse = { cards: { cardId: string; cosmeticId: string }[]; account: string[] };

export function getOwnedCosmetics(token: string): Promise<OwnedCosmeticsResponse> {
  return keptGet<OwnedCosmeticsResponse>(keptPaths.cosmetics, token);
}

/** R10043000: the ids marked as favorites, by kind (`portrait`, `table`, `field`, `cardBack`); a kind with none is left out. */
export type FavoritesResponse = { favorites: Readonly<Record<string, readonly string[]>> };

export function getFavorites(token: string): Promise<FavoritesResponse> {
  return keptGet<FavoritesResponse>(keptPaths.favorites, token);
}

/** `PUT /api/cosmetics/favorites` (R10043000): replaces one kind's list, `[]` clearing it; 400 for an id of another kind or one not owned. */
export async function putFavorites(token: string, kind: string, ids: readonly string[]): Promise<void> {
  await apiRequest("/api/cosmetics/favorites", { method: "PUT", token, body: { kind, ids } });
  updateCachedRead<FavoritesResponse>(token, keptPaths.favorites, (before) => ({ favorites: { ...before.favorites, [kind]: ids } }));
}

// R1834000, R1834001: each card's picks on the account (R1655000). The device's copy is the one the
// faces read (`cards/cosmetics.ts`); `cards/cardPicksSync.ts` is the only caller of these three.

/**
 * One card's picks as the account keeps them: an id this client does not know is kept, and `fullArt`
 * may be false, true (the Epic) or a full art's id (R2655000) or a version's (R2725000), `augments` the
 * augment ids layered on it. R3015005: a pick written since #3015 is one level's id and no augments; an older
 * one is read by versions.ts's `levelOfPick`.
 */
export type CardPicksEntry = {
  cardId: string;
  foil?: string;
  finish?: string;
  border?: string;
  fullArt?: boolean | string;
  augments?: readonly string[];
};

export type CardPicksResponse = { cards: CardPicksEntry[] };

/** One card's change: a field absent keeps the account's pick, null clears it. */
export type CardPickPut = {
  cardId: string;
  foil?: string | null;
  finish?: string | null;
  border?: string | null;
  fullArt?: boolean | string | null;
  augments?: readonly string[] | null;
};

export function getCardPicks(token: string): Promise<CardPicksResponse> {
  return apiRequest<CardPicksResponse>("/api/card-picks", { token });
}

/**
 * `PUT /api/card-picks` (`active`): one card's change; 400 for an unknown card, or an id of the wrong kind, not owned,
 * or a version or augment the card is not offered (R2725001).
 */
export function putCardPick(token: string, change: CardPickPut): Promise<CardPicksResponse> {
  return apiRequest<CardPicksResponse>("/api/card-picks", { method: "PUT", token, body: change });
}

/** `POST /api/card-picks/upload` (`active`): the device's picks, once; it never overwrites a card the account holds. */
export function uploadCardPicks(token: string, cards: CardPicksEntry[]): Promise<CardPicksResponse> {
  return apiRequest<CardPicksResponse>("/api/card-picks/upload", { method: "POST", token, body: { cards } });
}

// R3013000, R3013001: each card's proficiency on the account (§14.14), which the server alone counts, and the
// stamp the card wears. `cards/proficiencySync.ts` is the only caller of these two.

/** One card the account has played in a game that counts: its plays, the level they reached and its stamp, null for none. */
export type ProficiencyEntry = { cardId: string; plays: number; level: number; stamp: number | null };

export type ProficiencyResponse = { cards: ProficiencyEntry[] };

/** One card's stamp pick: a stamp its level unlocked, or null for none. */
export type ProficiencyStampPut = { cardId: string; stamp: number | null };

export function getProficiency(token: string): Promise<ProficiencyResponse> {
  return apiRequest<ProficiencyResponse>("/api/proficiency", { token });
}

/** `PUT /api/proficiency/stamp` (`active`): 400 for an unknown card, a token, or a stamp the card's level has not unlocked (R3013001). */
export function putProficiencyStamp(token: string, change: ProficiencyStampPut): Promise<ProficiencyResponse> {
  return apiRequest<ProficiencyResponse>("/api/proficiency/stamp", { method: "PUT", token, body: change });
}

/** §14.9: one quest the caller holds, its progress toward `target`, and what it pays. */
export type QuestView = {
  questId: string;
  title: string;
  progress: number;
  target: number;
  jlore: number;
  xp: number;
  arrivedAt: number;
};

/**
 * R1304000: `GET /api/quests`, oldest first, and when the next arrives (epoch ms); `null` while the
 * most are held, or while the economy is off (R1304002).
 */
export type QuestsResponse = {
  quests: QuestView[];
  nextDueAt: number | null;
  /** R2210000: the replaces left today; an older server (before #2210) sends none, which reads as none left. */
  replacesLeft?: number;
};

export function getQuests(token: string): Promise<QuestsResponse> {
  return keptGet<QuestsResponse>(keptPaths.quests, token);
}

/** `POST /api/quests/:questId/replace`: a held quest swapped for another; answers as `GET /api/quests`. */
export async function replaceQuest(token: string, questId: string): Promise<QuestsResponse> {
  // R2124000: a spend, so a retry of this press sends its key again.
  const answer = await spendRequest<QuestsResponse>(
    `/api/quests/${encodeURIComponent(questId)}/replace`,
    token,
    {},
  );
  // R2125000: the next visit shows what this answer left.
  rememberRead(token, keptPaths.quests, answer);
  return answer;
}

// Card packs (SPEC §14.3, §14.4; #1301, #1308): the server holds the odds and counters and decides an
// opening slot by slot.

export type PackCounters = { epic: number; legendary: number; mythic: number };

/** One tiered roll's chance of each tier, fallback included (`TierOdds`, `crates/shared/src/economy/tiers.rs`, R1339000). */
export type TierOdds = Record<"common" | "rare" | "epic" | "legendary" | "mythic", number>;

export type PacksResponse = {
  price: number;
  slots: number;
  pity: PackCounters;
  thresholds: PackCounters;
  /** R1661001 `globalCosmetic`: the share of a duplicate's cosmetic rolls that drop an unowned account cosmetic, and its rarity. */
  odds: {
    slot: TierOdds;
    flooredSlot: TierOdds;
    duplicateCosmetic: TierOdds;
    globalCosmetic: { chance: number; tiers: TierOdds };
    /** R3015003: the chance, where a higher level of a variant is left, that a pull drops it and every level below it instead of the next. */
    levelSkip: number;
  };
  /** One entry per kind of pack held (a shipped set's name, or `global`), the global pack first. */
  unopened: { pack: string; count: number }[];
};

/** What a slot became (R1301002). A cosmetic's rarity is its own scale, never the slot's card's (R1333000). */
export type PackSlotGrant =
  | { kind: "card" }
  | {
      kind: "cosmetic";
      cosmeticId: string;
      cosmeticRarity: CosmeticRarity;
      /** R3015003: the levels granted with it, lowest first, by an out-of-order pull; absent when none. */
      below?: string[];
    }
  | { kind: "bars"; cosmeticRarity: CosmeticRarity };

export type PackSlot = { rarity: PrintedRarity; cardId: string; grant: PackSlotGrant };

/** One token bar across an opening (`after` keeps a pay's overflow). Every slot adds points to both bars (R1999000). */
export type BarSettle = { before: number; after: number; size: number; pays: number };

/**
 * What an opening did to both token bars (R1305000, R1305001): `cosmeticPaid` is the steps the cosmetic
 * bar paid, in order (`cosmetic.pays` long), `slotPoints` each slot's points, by its rolled rarity (R1953000).
 * The cosmetic bar's `size` is the step's it stands at after the opening (R2728000).
 */
export type OpeningBarsAnswer = {
  card: BarSettle;
  cosmetic: BarSettle;
  cosmeticPaid: CosmeticTokenStep[];
  /**
   * R2728000: the size of each step the cosmetic bar's sweep crosses: each step paid, then the step
   * it stands at after (`cosmetic.size`); `pays + 1` entries. Absent only from an answer kept before
   * #2728 (R2124000).
   */
  cosmeticSizes?: number[];
  slotPoints: number[];
};

export type OpenedPackResponse = {
  pack: string;
  slots: PackSlot[];
  pity: PackCounters;
  unopened: number;
  bars: OpeningBarsAnswer;
};

export function getPacks(token: string): Promise<PacksResponse> {
  return keptGet<PacksResponse>(keptPaths.packs, token);
}

/** `pack`'s count, set in place or appended; kinds with none left dropped. */
function withUnopened(unopened: PacksResponse["unopened"], pack: string, count: number): PacksResponse["unopened"] {
  const next = unopened.some((entry) => entry.pack === pack)
    ? unopened.map((entry) => (entry.pack === pack ? { pack, count } : entry))
    : [...unopened, { pack, count }];
  return next.filter((entry) => entry.count > 0);
}

function withItem<T extends { id: string }>(list: T[], item: T): T[] {
  return list.some((entry) => entry.id === item.id)
    ? list.map((entry) => (entry.id === item.id ? item : entry))
    : [...list, item];
}

export async function openPack(token: string, pack: string): Promise<OpenedPackResponse> {
  const answer = await spendRequest<OpenedPackResponse>("/api/packs/open", token, { pack });
  updateCachedRead<PacksResponse>(token, keptPaths.packs, (before) => ({
    ...before,
    pity: answer.pity,
    unopened: withUnopened(before.unopened, answer.pack, answer.unopened),
  }));
  // R3206000: the opening granted cards, cosmetics, token points and maybe a cosmetic pack.
  forgetReads(token, [keptPaths.collection, keptPaths.cosmetics, keptPaths.tokens, keptPaths.cosmeticPacks]);
  return answer;
}

/** `POST /api/packs/open-all` (R3212000): each opening as `POST /api/packs/open` answers it, in order. */
export type OpenedPacksResponse = { openings: OpenedPackResponse[] };

/**
 * R3212000: `count` packs of one kind (at most `PACKS_OPEN_ALL_BATCH`) in one spend, all or nothing.
 * Each opening's `unopened` is what it left, so the last one's counters are the account's. R7052000:
 * Open all sends one request per batch until every held pack of the kind is open.
 */
export async function openAllPacks(token: string, pack: string, count: number): Promise<OpenedPacksResponse> {
  const answer = await spendRequest<OpenedPacksResponse>("/api/packs/open-all", token, { pack, count });
  const last = answer.openings.at(-1);
  if (last !== undefined) {
    updateCachedRead<PacksResponse>(token, keptPaths.packs, (before) => ({
      ...before,
      pity: last.pity,
      unopened: withUnopened(before.unopened, last.pack, last.unopened),
    }));
  }
  // R3206000: as `openPack`'s.
  forgetReads(token, [keptPaths.collection, keptPaths.cosmetics, keptPaths.tokens, keptPaths.cosmeticPacks]);
  return answer;
}

// The Jlore shop and the token picker (SPEC §14.1, §14.5, §14.6; #1309). Every number shown comes from
// these answers, never a client constant (CLAUDE.md rule 7). A refusal changes nothing.

export type WalletResponse = { jlore: number };

export function getWallet(token: string): Promise<WalletResponse> {
  return keptGet<WalletResponse>(keptPaths.wallet, token);
}

/** What reaching a set-track level pays (`LevelReward`, `crates/shared/src/economy/track_rewards.rs`). */
export type TrackRewards = { jlore: number; setPacks: number; cardTokens: number };

/** One shipped set's track (§14.7): `xp` is its total; `levelXp`, `xpToNext` and `nextRewards` are null on the last level (R1302005). */
export type TrackView = {
  setId: SetName;
  level: number;
  xp: number;
  levelXp: number | null;
  xpToNext: number | null;
  nextRewards: TrackRewards | null;
  rewardsClaimed: number;
  unlocked: boolean;
};

/**
 * `GET /api/tracks`: one track per shipped set, in catalog order (R1302003 unlocks them). R3335001: and the Fleet
 * track's, which a server from before #3335 leaves out.
 */
export type TracksResponse = { tracks: TrackView[]; fleet?: FleetTrackView };

export function getTracks(token: string): Promise<TracksResponse> {
  return keptGet<TracksResponse>(keptPaths.tracks, token);
}

export type BoughtPackResponse = { pack: string; jlore: number; unopened: number };

export async function buyPack(token: string, pack: string, count = 1): Promise<BoughtPackResponse> {
  const answer = await spendRequest<BoughtPackResponse>("/api/packs/buy", token, { pack, count });
  rememberRead(token, keptPaths.wallet, { jlore: answer.jlore } satisfies WalletResponse);
  updateCachedRead<PacksResponse>(token, keptPaths.packs, (before) => ({
    ...before,
    unopened: withUnopened(before.unopened, answer.pack, answer.unopened),
  }));
  return answer;
}

export type TokenBarState = { points: number; size: number };

export type CosmeticTokenStep = "rare" | "epic" | "legendary" | "cosmeticPack";

/**
 * `GET /api/tokens` (R1305004); both redeem routes answer the same after they spend. The cosmetic bar's
 * size is its current step's (R2728000).
 */
export type TokenBarsResponse = {
  cardBar: TokenBarState;
  cosmeticBar: TokenBarState;
  nextStep: CosmeticTokenStep;
  tokens: { card: number; cosmeticRare: number; cosmeticEpic: number; cosmeticLegendary: number; cosmeticPack: number };
};

export function getTokens(token: string): Promise<TokenBarsResponse> {
  return keptGet<TokenBarsResponse>(keptPaths.tokens, token);
}

export async function redeemCardToken(token: string, cardId: string): Promise<TokenBarsResponse> {
  const answer = await spendRequest<TokenBarsResponse>("/api/tokens/redeem-card", token, { cardId });
  rememberRead(token, keptPaths.tokens, answer);
  // R3206000: the card is in the collection now.
  forgetReads(token, [keptPaths.collection]);
  return answer;
}

/** A cosmetic token's tier, as `POST /api/tokens/redeem-cosmetic` parses `token` (R1305003, R2728000). */
export type CosmeticTokenTier = "Rare" | "Epic" | "Legendary";

/** A per-card cosmetic names its card; an account one sends none. */
export async function redeemCosmeticToken(
  token: string,
  cosmeticToken: CosmeticTokenTier,
  cosmeticId: string,
  cardId?: string,
): Promise<TokenBarsResponse> {
  const answer = await spendRequest<TokenBarsResponse>(
    "/api/tokens/redeem-cosmetic",
    token,
    cardId === undefined ? { token: cosmeticToken, cosmeticId } : { token: cosmeticToken, cosmeticId, cardId },
  );
  rememberRead(token, keptPaths.tokens, answer);
  // R3206000: the cosmetic is owned now.
  forgetReads(token, [keptPaths.cosmetics]);
  return answer;
}

/** R10042000: one slot's chance of each kind an account wears or plays, for what the caller owns now (`KindOdds`, `crates/shared/src/economy/cosmetic_pack.rs`). */
export type KindOdds = Record<"hero" | "emote" | "picture" | "frame", number>;

/** `GET /api/cosmetic-packs`: a pack's price (R10042000), the Chase Shard bar, the packs unopened (R1306002) and the odds. */
export type CosmeticPacksResponse = {
  price: number;
  shardBar: TokenBarState;
  unopened: number;
  /** R3015003 `levelSkip`: as `PacksResponse`'s. */
  odds: { slot: TierOdds; flooredSlot: TierOdds; kinds: KindOdds; flooredKinds: KindOdds; levelSkip: number };
};

export function getCosmeticPacks(token: string): Promise<CosmeticPacksResponse> {
  return keptGet<CosmeticPacksResponse>(keptPaths.cosmeticPacks, token);
}

export type BoughtCosmeticPacksResponse = { jlore: number; unopened: number };

/** `POST /api/cosmetic-packs/buy` (R10042000): `count` packs in one spend, all or nothing. */
export async function buyCosmeticPacks(token: string, count = 1): Promise<BoughtCosmeticPacksResponse> {
  const answer = await spendRequest<BoughtCosmeticPacksResponse>("/api/cosmetic-packs/buy", token, { count });
  rememberRead(token, keptPaths.wallet, { jlore: answer.jlore } satisfies WalletResponse);
  updateCachedRead<CosmeticPacksResponse>(token, keptPaths.cosmeticPacks, (before) => ({ ...before, unopened: answer.unopened }));
  // The tokens' `cosmeticPack` is the same inventory item.
  forgetReads(token, [keptPaths.tokens]);
  return answer;
}

/** One featured cosmetic (R10042001): its price, and whether the caller owns it already. */
export type FeaturedItem = { cosmeticId: string; price: number; owned: boolean };

/** One hero bundle for the caller (R10042002): the hero first, `price` the unowned pieces' summed and `apart` what they cost by name. */
export type BundleQuote = {
  bundleId: string;
  pieces: { cosmeticId: string; price: number; owned: boolean }[];
  price: number;
  apart: number;
};

/** `GET /api/shop`: what the Shop sells by name (§14.6), as the caller stands. */
export type ShopResponse = {
  jlore: number;
  featured: FeaturedItem[];
  /** How long the featured items still stand: a length, so a wrong device clock counts it down right. */
  endsInMs: number;
  bundles: BundleQuote[];
  prices: { epic: number; legendary: number; mythic: number };
  bundlePercent: number;
  periodDays: number;
};

/** Never kept: every opening, token, chase and purchase changes what is owned, and the clock what is featured. */
export function getShop(token: string): Promise<ShopResponse> {
  return apiRequest<ShopResponse>("/api/shop", { token });
}

/** What a purchase by name answers: the balance after it and the cosmetics it granted. */
export type BoughtCosmeticsResponse = { jlore: number; granted: string[] };

async function buyCosmetics(token: string, path: string, body: unknown): Promise<BoughtCosmeticsResponse> {
  const answer = await spendRequest<BoughtCosmeticsResponse>(path, token, body);
  rememberRead(token, keptPaths.wallet, { jlore: answer.jlore } satisfies WalletResponse);
  // R3206000: they are owned now, and a cosmetic pack's odds follow what is owned (R10042000).
  forgetReads(token, [keptPaths.cosmetics, keptPaths.cosmeticPacks]);
  return answer;
}

/** `POST /api/shop/featured` (R10042001). */
export function buyFeatured(token: string, cosmeticId: string): Promise<BoughtCosmeticsResponse> {
  return buyCosmetics(token, "/api/shop/featured", { cosmeticId });
}

/** `POST /api/shop/bundle` (R10042002): the pieces the account lacks. */
export function buyBundle(token: string, bundleId: string): Promise<BoughtCosmeticsResponse> {
  return buyCosmetics(token, "/api/shop/bundle", { bundleId });
}

/** What one cosmetic pack slot granted (R1306000, R1306001). */
export type CosmeticSlotGrant =
  | {
      kind: "cosmetic";
      cosmeticId: string;
      cosmeticRarity: CosmeticRarity;
      /** The card a per-card cosmetic goes on, null for an account cosmetic. */
      cardId: string | null;
      /** Whether the account lacked that card, so the slot grants it too. */
      cardGranted: boolean;
      /** R3015003: the levels granted with it, lowest first, by an out-of-order pull; absent when none. */
      below?: string[];
    }
  | { kind: "bars" };

export type CosmeticSlot = { rarity: CosmeticRarity; grant: CosmeticSlotGrant };

export type OpenedCosmeticPackResponse = {
  slots: CosmeticSlot[];
  /** The Chase Shard bar's points the opening found, for the bar to fill from to `shardBar`. */
  shardBefore: number;
  shardBar: TokenBarState;
  unopened: number;
  bars: OpeningBarsAnswer;
};

export async function openCosmeticPack(token: string): Promise<OpenedCosmeticPackResponse> {
  const answer = await spendRequest<OpenedCosmeticPackResponse>("/api/cosmetic-packs/open", token, {});
  updateCachedRead<CosmeticPacksResponse>(token, keptPaths.cosmeticPacks, (before) => ({
    ...before,
    shardBar: answer.shardBar,
    unopened: answer.unopened,
  }));
  // R3206000: the opening granted cosmetics, maybe a card, and token points.
  forgetReads(token, [keptPaths.collection, keptPaths.cosmetics, keptPaths.tokens]);
  return answer;
}

/** `POST /api/cosmetic-packs/chase`: empties the full bar. `cardId` as in `redeemCosmeticToken`. */
export async function buyChase(token: string, cosmeticId: string, cardId?: string): Promise<CosmeticPacksResponse> {
  const answer = await spendRequest<CosmeticPacksResponse>(
    "/api/cosmetic-packs/chase",
    token,
    cardId === undefined ? { cosmeticId } : { cosmeticId, cardId },
  );
  rememberRead(token, keptPaths.cosmeticPacks, answer);
  // R3206000: the cosmetic is owned now, and its card with it when the account lacked it.
  forgetReads(token, [keptPaths.collection, keptPaths.cosmetics]);
  return answer;
}

// News (SPEC §14.13, #2875): the patches and alerts the server posts, each with a reward an account
// claims once. The server decides which entries are live (R2875001), what each pays (R2875003) and
// whether a claim lands; the client shows its answers.

/** R2875003: what a news entry pays; a card pack's `pack` is `GLOBAL_PACK_NAME` or a set's name. */
export type NewsReward =
  | { kind: "jlore"; amount: number }
  | { kind: "cardPack"; amount: number; pack: string }
  | { kind: "cardToken"; amount: number }
  | { kind: "cosmeticToken"; amount: number; tier: CosmeticTokenTier }
  | { kind: "cosmeticPack"; amount: number };

/**
 * One live news entry (R2875001); `postedAt` is epoch ms, `version` a patch's, null for an alert.
 * R3074003: a dev's post from the dev dashboard is an alert whose `reward` is null: its claim marks
 * it read and pays nothing.
 */
export type NewsEntry = {
  id: string;
  kind: "patch" | "alert";
  version: string | null;
  title: string;
  summary: string;
  postedAt: number;
  reward: NewsReward | null;
  claimed: boolean;
};

/** `GET /api/news`, newest first; a claim answers the same. */
export type NewsResponse = { news: NewsEntry[] };

/** Not kept (R2125000): a count the landing shows only once the server has answered it. */
export function getNews(token: string): Promise<NewsResponse> {
  return apiRequest<NewsResponse>("/api/news", { token });
}

/** The kept reads a claimed reward changes, which no answer of a claim carries: dropped once it lands. */
const NEWS_REWARD_READS: Readonly<Record<NewsReward["kind"], readonly string[]>> = {
  jlore: [keptPaths.wallet],
  cardPack: [keptPaths.packs],
  cardToken: [keptPaths.tokens],
  cosmeticToken: [keptPaths.tokens],
  // One inventory item: the tokens' `cosmeticPack` and the cosmetic packs' `unopened`.
  cosmeticPack: [keptPaths.tokens, keptPaths.cosmeticPacks],
};

/**
 * R3206000: what a game's payout (Jlore, XP, a level's or a quest's reward) and its ladder move change,
 * which no answer carries: the wallet, the quests, the tracks, the packs held, the tokens, the owned
 * cosmetics (a Fleet level pays one, R3335001; R4780000) and every ladder's board. Dropped when a paid
 * result arrives (`economy/wallet.ts` `announceWallet`).
 */
export function forgetPaidReads(token: string): void {
  forgetReads(token, [
    keptPaths.wallet,
    keptPaths.quests,
    keptPaths.tracks,
    keptPaths.packs,
    keptPaths.tokens,
    keptPaths.cosmetics,
    ladderPath(keptPaths.leaderboard, "constructed"),
    ladderPath(keptPaths.leaderboard, "random"),
    ladderPath(keptPaths.leaderboard, "jlards"),
  ]);
}

/** R3206000: the owned cosmetics, after a grant outside the shop and the games (R8366003). */
export function forgetOwnedCosmetics(token: string): void {
  forgetReads(token, [keptPaths.cosmetics]);
}

/** `POST /api/news/:id/claim` (R2875000): a spend, so it sends an `Idempotency-Key` (R2124000). */
export async function claimNews(token: string, id: string): Promise<NewsResponse> {
  const answer = await spendRequest<NewsResponse>(`/api/news/${encodeURIComponent(id)}/claim`, token, {});
  const reward = answer.news.find((entry) => entry.id === id)?.reward;
  // R3074003: a post pays nothing, so no kept read changes.
  for (const path of reward === undefined || reward === null ? [] : NEWS_REWARD_READS[reward.kind]) {
    forgetRead(token, path);
  }
  return answer;
}

/**
 * `POST /api/news/claim-all` (R3191000): Claim all, one spend for every entry the server finds unclaimed,
 * so it sends an `Idempotency-Key` (R2124000); answers as `getNews`. The kept reads of every reward kind
 * the answer shows claimed are dropped, as one claim drops its own.
 */
export async function claimAllNews(token: string): Promise<NewsResponse> {
  const answer = await spendRequest<NewsResponse>("/api/news/claim-all", token, {});
  const kinds = new Set(answer.news.flatMap((entry) => (entry.claimed && entry.reward !== null ? [entry.reward.kind] : [])));
  for (const path of new Set([...kinds].flatMap((kind) => NEWS_REWARD_READS[kind]))) forgetRead(token, path);
  return answer;
}

// Saved decks and trios (SPEC §9.4, R250–R256). Ids are minted by the client, so every save is an
// idempotent upsert that a retry after a dropped connection cannot turn into a second deck (R256): a
// `PUT`, or one item of `POST /api/decks/sync`, the autosave's (R3212001).

export type SavedDeck = {
  id: string;
  name: string;
  cards: string[];
  catalogVersion: string;
  /** R641: the deck's hero portrait, `null` meaning `vanilla` (D5). */
  portrait: string | null;
  /** R1297000: the deck's own playmat, backdrop and card back, absent where it has none. */
  tableCosmetic?: string | null;
  fieldCosmetic?: string | null;
  cardBackCosmetic?: string | null;
  createdAt: number;
  updatedAt: number;
};

export type TrioSlots = [string | null, string | null, string | null];

export type SavedTrio = {
  id: string;
  name: string;
  deckIds: TrioSlots;
  createdAt: number;
  updatedAt: number;
};

/** `GET /api/decks`: oldest first, and the caps they live under. */
export type DecksResponse = {
  catalogVersion: string;
  decks: SavedDeck[];
  trios: SavedTrio[];
  limits: { decks: number; trios: number; nameLength: number };
};

export function getDecks(token: string): Promise<DecksResponse> {
  return keptGet<DecksResponse>(keptPaths.decks, token);
}

export type DeckInput = {
  name: string;
  cards: readonly string[];
  catalogVersion: string;
  portrait?: string | null;
  /** Left out where the deck has none, which clears a stored pick. */
  tableCosmetic?: string | null;
  fieldCosmetic?: string | null;
  cardBackCosmetic?: string | null;
};

/** The kept decks without deck `id`: a trio slot naming it empties (R252). */
function withoutDeck(before: DecksResponse, id: string): DecksResponse {
  return {
    ...before,
    decks: before.decks.filter((deck) => deck.id !== id),
    trios: before.trios.map((trio) =>
      trio.deckIds.includes(id)
        ? { ...trio, deckIds: trio.deckIds.map((slot) => (slot === id ? null : slot)) as TrioSlots }
        : trio,
    ),
  };
}

/** R2100000: a version a save of the deck kept: its name and cards then, and when (ms). */
export type DeckVersion = { id: string; name: string; cards: string[]; savedAt: number };

/** `GET /api/decks/:id/versions`: newest first; 404 when the deck is not the caller's. */
export function getDeckVersions(token: string, deckId: string): Promise<{ versions: DeckVersion[] }> {
  return apiRequest<{ versions: DeckVersion[] }>(`/api/decks/${encodeURIComponent(deckId)}/versions`, { token });
}

/**
 * `POST /api/decks/:id/versions/:versionId/restore`: saves the version's name and cards as the deck's,
 * keeping its portrait and picks, as a new version, so the one it replaced stays listed. Refusals as
 * `PUT /api/decks/:id`'s.
 */
export async function restoreDeckVersion(
  token: string,
  deckId: string,
  versionId: string,
  catalogVersion: string,
): Promise<{ deck: SavedDeck; versions: DeckVersion[] }> {
  const answer = await apiRequest<{ deck: SavedDeck; versions: DeckVersion[] }>(
    `/api/decks/${encodeURIComponent(deckId)}/versions/${encodeURIComponent(versionId)}/restore`,
    { method: "POST", token, body: { catalogVersion } },
  );
  updateCachedRead<DecksResponse>(token, keptPaths.decks, (before) => ({
    ...before,
    decks: withItem(before.decks, answer.deck),
  }));
  return answer;
}

export type TrioInput = { name: string; deckIds: TrioSlots };

/** One deck of an imported trio; its id is minted here (R256). */
export type ImportedDeckInput = { id: string; name: string; cards: readonly string[] };

/** `POST /api/trios/import`'s body (R341): an empty slot is null. */
export type TrioImportInput = {
  catalogVersion: string;
  trio: { id: string; name: string };
  slots: [ImportedDeckInput | null, ImportedDeckInput | null, ImportedDeckInput | null];
};

/**
 * `POST /api/trios/import` (R340): the decks and the trio, all or nothing; the same ids again is safe.
 * Refusals: 400 for a draft rule, 409 `conflict` with `details.decksShort` / `details.triosShort` past
 * the caps, 409 `update_required` for a stale catalog.
 */
export async function importTrio(
  token: string,
  input: TrioImportInput,
): Promise<{ decks: SavedDeck[]; trio: SavedTrio }> {
  const answer = await apiRequest<{ decks: SavedDeck[]; trio: SavedTrio }>("/api/trios/import", {
    method: "POST",
    token,
    body: input,
  });
  updateCachedRead<DecksResponse>(token, keptPaths.decks, (before) => ({
    ...before,
    decks: answer.decks.reduce((decks, deck) => withItem(decks, deck), before.decks),
    trios: withItem(before.trios, answer.trio),
  }));
  return answer;
}

/**
 * `POST /api/decks/sync`'s body (R3212001): each item as its own `PUT` or `DELETE` takes it, with its id.
 * At most `DECK_SYNC_ITEMS_MAX` items in all.
 */
export type DeckSyncInput = {
  decks: (DeckInput & { id: string })[];
  trios: (TrioInput & { id: string })[];
  deletedTrios: string[];
  deletedDecks: string[];
};

/** R3212001: an item the server refused, alone: its own route's status and error body, verbatim. */
export type DeckSyncRefusal = { id: string; status: number; error: ApiErrorBody };

/** R3212001: one outcome per item, each list in its request list's order; a success is its own route's answer and the id. */
export type DeckSyncResponse = {
  decks: ({ id: string; deck: SavedDeck } | DeckSyncRefusal)[];
  trios: ({ id: string; trio: SavedTrio } | DeckSyncRefusal)[];
  deletedTrios: ({ id: string; deleted: boolean } | DeckSyncRefusal)[];
  deletedDecks: ({ id: string; deleted: boolean } | DeckSyncRefusal)[];
};

function landed<T extends { id: string }>(outcome: T | DeckSyncRefusal): outcome is T {
  return !("error" in outcome);
}

/**
 * `POST /api/decks/sync` (R3212001): the autosave's one request a pass. The server saves the decks, then
 * the trios, then deletes the trios, then the decks, each as its own route would; a refusal refuses its
 * item alone. Not a spend. Each item that landed folds into the kept decks as its own route's answer does.
 */
export async function syncDecks(token: string, input: DeckSyncInput, options: SendOptions = {}): Promise<DeckSyncResponse> {
  const answer = await apiRequest<DeckSyncResponse>("/api/decks/sync", {
    method: "POST",
    token,
    body: input,
    ...options,
  });
  updateCachedRead<DecksResponse>(token, keptPaths.decks, (before) => {
    let after = before;
    for (const outcome of answer.decks.filter(landed)) after = { ...after, decks: withItem(after.decks, outcome.deck) };
    for (const outcome of answer.trios.filter(landed)) after = { ...after, trios: withItem(after.trios, outcome.trio) };
    for (const outcome of answer.deletedTrios.filter(landed)) {
      after = { ...after, trios: after.trios.filter((trio) => trio.id !== outcome.id) };
    }
    for (const outcome of answer.deletedDecks.filter(landed)) after = withoutDeck(after, outcome.id);
    return after;
  });
  return answer;
}

// Tutorial progress on the account (SPEC §9.10, R320). The device's copy is the one the page
// renders (`tutorial/progress.ts`); `tutorial/accountSync.ts` is the only caller of these two.

/** `TutorialProgressView` in `crates/server/src/api/tutorial.rs`. */
export type TutorialAccountProgress = {
  /** Lesson ids, each once, in code-point order; an id this client does not know may be among them. */
  completed: string[];
  /** The newest Hide/Show choice the account has seen (epoch ms), or null. */
  hiddenChoice: { hidden: boolean; at: number } | null;
};

/** `GET /api/tutorial` (`active`): the account's copy, empty before its first write. */
export async function getTutorialProgress(token: string): Promise<TutorialAccountProgress> {
  return (await apiRequest<{ progress: TutorialAccountProgress }>("/api/tutorial", { token })).progress;
}

/** `PUT /api/tutorial` (`active`): merges (the union of lessons, the newer choice) and answers the result; never removes. */
export async function putTutorialProgress(
  token: string,
  progress: TutorialAccountProgress,
): Promise<TutorialAccountProgress> {
  return (
    await apiRequest<{ progress: TutorialAccountProgress }>("/api/tutorial", {
      method: "PUT",
      token,
      body: { completed: progress.completed, hiddenChoice: progress.hiddenChoice },
    })
  ).progress;
}

// Game settings on the account (SPEC §9.1, R633, R634). The device's copy is the one the game
// reads (`settings/`); `settings/accountSync.ts` is the only caller of these two.

export type PlayerSettingValue = boolean | number | string;

/** One group of settings (a store of the client) and when it last changed (epoch ms, the device's clock). */
export type PlayerSettingsGroup = { at: number; values: Record<string, PlayerSettingValue> };

/**
 * `PlayerSettingsView` in `crates/server/src/api/settings.rs`: group id to group, empty before the
 * first write. It carries no watching switch: friends may always watch (R2615000).
 */
export type PlayerSettingsAccountCopy = { groups: Record<string, PlayerSettingsGroup> };

/** `GET /api/settings` (`active`): the account's copy, empty before its first write. */
export async function getPlayerSettings(token: string): Promise<PlayerSettingsAccountCopy> {
  return (await apiRequest<{ settings: PlayerSettingsAccountCopy }>("/api/settings", { token })).settings;
}

/**
 * `PUT /api/settings` (`active`): merges and answers the result. A group replaces the stored one only
 * when its time is strictly later (R634), so a repeat or a stale one is harmless.
 */
export async function putPlayerSettings(
  token: string,
  groups: Record<string, PlayerSettingsGroup>,
  options: SendOptions = {},
): Promise<PlayerSettingsAccountCopy> {
  return (
    await apiRequest<{ settings: PlayerSettingsAccountCopy }>("/api/settings", {
      method: "PUT",
      token,
      body: { groups },
      ...options,
    })
  ).settings;
}

// Queue modes (SPEC §9.5, R257–R258, R264)

export type QueueMode = "bo1" | "bo3" | "random" | "jlards";

/** Whether an untrusted value (a stored pick, a link, a server answer) names a queue mode. */
export function isQueueMode(value: unknown): value is QueueMode {
  return value === "bo1" || value === "bo3" || value === "random" || value === "jlards";
}

/**
 * What a queue ticket or a room is made with. `leanSet` is the "More cards from" pick for the dealt
 * deck (R1372, R924000), sent only when there is one: the server resolves "newest" and deals.
 * `format` (R6371000) is the Format pick (R6368000), sent only when it is not "all" and only on an All
 * random choice: a format on Best of 1 or Conquest is a 400.
 */
export type ModeChoice =
  | { mode: "bo1"; deckId: string }
  | { mode: "bo3"; trioId: string }
  | { mode: "random"; leanSet?: LeanPick; format?: FormatPick }
  | { mode: "jlards" };

/** `POST /api/queue`. `matchId` for a paired Best-of-1 or All random game, `seriesId` for Conquest. */
export type EnqueueResponse = {
  ticketId: string;
  status: "open" | "matched" | "cancelled";
  matchId: string | null;
  seriesId: string | null;
  mode: QueueMode;
};

/** What a search brings: R10418000's Casual says `ranked: false`, where a ready-made deck may stand for a saved one. */
export type QueueChoice = ModeChoice | ((ModeChoice | { mode: "bo1"; readyDeck: string }) & { ranked: false });

export function enqueue(token: string, choice: QueueChoice): Promise<EnqueueResponse> {
  return apiRequest<EnqueueResponse>("/api/queue", { method: "POST", token, body: choice });
}

/** Leaves the card game's queue, or Battlegrounds' own (R9257000). */
export function dequeue(token: string, mode?: QueueMode | "battlegrounds"): Promise<{ cancelled: boolean; ticketId?: string }> {
  const path = mode === "battlegrounds" ? "/api/battlegrounds/queue" : "/api/queue";
  return apiRequest<{ cancelled: boolean; ticketId?: string }>(path, { method: "DELETE", token });
}

/**
 * `GET /api/queue/population` (R640002), over the last hour: the games ended, and per mode (R257) the
 * expected wait in seconds, `null` when too few tickets were claimed. An older server sends neither.
 */
export type PopulationResponse = {
  gamesLastHour?: number;
  expectedWaitSeconds?: Record<QueueMode, number | null>;
};

export function getPopulation(token: string): Promise<PopulationResponse> {
  return apiRequest<PopulationResponse>("/api/queue/population", { token });
}

/**
 * `POST /api/rooms/:code/join` (§9.5, R264). A join answers with the match or the series (Conquest) it
 * made. A choice in another mode than the room's is a 409 `conflict` with the room's `details.mode`, so
 * the lobby can ask for the right one.
 */
export type JoinRoomResponse = {
  matchId: string | null;
  seriesId: string | null;
  code: string;
  seat: "p1" | "p2";
  mode: QueueMode;
};

export function joinRoom(token: string, code: string, choice: ModeChoice): Promise<JoinRoomResponse> {
  return apiRequest<JoinRoomResponse>(`/api/rooms/${encodeURIComponent(code)}/join`, {
    method: "POST",
    token,
    body: choice,
  });
}

// The Conquest series (SPEC §9.5, R330–R336). The server's projection for the caller: the other
// side's pick is never in it before both have picked, and the other side's deck names never are.

export type SeriesEnd = "decided" | "exhausted" | "forfeit" | "abandoned";

export type SeriesView = {
  id: string;
  status: "picking" | "playing" | "over";
  /** The game being picked for or played, or the last one once the series is over. */
  gameNo: number;
  /** R330: game wins that take the series, one with each deck of the trio. */
  winsNeeded: number;
  /** R334: the most games the series plays, drawn games included. */
  maxGames: number;
  /** Epoch ms the pick clock runs out (R333), or null outside the pick phase. */
  pickDeadline: number | null;
  /** The server's clock when it answered, so a countdown does not depend on this device's. */
  now: number;
  currentMatchId: string | null;
  /** R604: the queue paired this series, so it is rated (a room's is not); known from the start, not only on `result`. */
  ranked: boolean;
  you: {
    seat: "p1" | "p2";
    wins: number;
    trioName: string;
    /** `won`: the deck has won a game in this series and is locked (R330); `games`: games it played. */
    decks: { slot: number; name: string; cards: string[]; won: boolean; games: number }[];
    /** Your sealed pick for the next game, or null (R331). */
    pick: number | null;
    /** R332: your pick was made for you, because one deck is left that has not won. */
    autoPick: boolean;
  };
  opponent: {
    wins: number;
    /** Only which slots have won: names, cards and picks stay hidden (R336). */
    decks: { slot: number; won: boolean }[];
    /** Whether their pick is in; never what (R331). */
    picked: boolean;
  };
  games: {
    gameNo: number;
    matchId: string;
    yourSlot: number;
    opponentSlot: number;
    youWentFirst: boolean;
    result: "win" | "loss" | "draw" | null;
    reason: GameOverReason | null;
  }[];
  /** Null until the series is over. `ranked`: it moved your rank; the rating is never sent. */
  result: {
    outcome: "win" | "loss" | "draw" | "abandoned";
    endReason: SeriesEnd;
    ranked: boolean;
  } | null;
};

export function getSeries(token: string, seriesId: string): Promise<SeriesView> {
  return apiRequest<SeriesView>(`/api/series/${encodeURIComponent(seriesId)}`, { token });
}

/** The series a match belongs to, for the board's series banner. */
export function getSeriesForMatch(token: string, matchId: string): Promise<{ series: SeriesView | null }> {
  return apiRequest<{ series: SeriesView | null }>(`/api/matches/${encodeURIComponent(matchId)}/series`, { token });
}

// The ranked ladder (SPEC §9.12, R612): `crates/server/src/api/ranked.rs`'s shapes, none with the hidden rating.

export type GrapeTier = "rotten" | "normal" | "large" | "golden" | "mythic";

/**
 * R2778000, R10375000: the ranked ladders: Constructed (the Best of 1 and Conquest queues), All random and
 * Jlore Jlards, each with its own rank, record, badges and leaderboard. A read that names none is Constructed's.
 */
export type Ladder = "constructed" | "random" | "jlards";

/** Whether a player brings a deck or a trio: All random (R258) and Jlore Jlards (R10375000) deal their own. */
export function bringsDeck(mode: QueueMode): boolean {
  return mode === "bo1" || mode === "bo3";
}

/** R2778000: the ladder a queue mode's ranked games move. */
export function ladderOfMode(mode: QueueMode): Ladder {
  return mode === "random" || mode === "jlards" ? mode : "constructed";
}

/** R2778000: a ranked read's path with its ladder: Constructed's is the bare path, as before. */
export function ladderPath(path: string, ladder: Ladder): string {
  return ladder === "constructed" ? path : `${path}?ladder=${ladder}`;
}

/** What a player is shown as (R605, R608, R612): never the rating. */
export type VisibleRank =
  | { tier: "raisin"; placementsPlayed: number; placementGames: number }
  | { tier: GrapeTier; division: number; pips: number; pipsPerDivision: number; floor: GrapeTier }
  | { tier: "jlorious"; position: number };

/** A season's best, as the profile's badge shows it (R607). */
export type PeakBadge =
  | { seasonId: string; tier: "jlorious"; position: number }
  | { seasonId: string; tier: GrapeTier; division: number };

/** `GET /api/ranked`. The profile id is for keys and requests; a player is only ever shown by `username` (R1436). */
export type OwnRankResponse = {
  season: string;
  /** R2778000: the ladder the answer reads. */
  ladder: Ladder;
  profileId: string;
  username: string;
  rank: VisibleRank;
  streak: number;
  record: { games: number; wins: number; losses: number; draws: number };
  badges: PeakBadge[];
};

/** R2778000: `GET /api/ranked` on `ladder`, Constructed unless asked. */
export function getOwnRank(token: string, ladder: Ladder = "constructed"): Promise<OwnRankResponse> {
  return apiRequest<OwnRankResponse>(ladderPath("/api/ranked", ladder), { token });
}

/** `GET /api/leaderboard` (R608, R612): Jlorious #1–#100, then every other tier, then the Raisins. */
export type LeaderboardResponse = {
  season: string;
  /** R2778000: the ladder the board shows. */
  ladder: Ladder;
  /** R7862005: a bot token's row is `automated`, its `username` the token's name beside its owner's. */
  jlorious: { position: number; profileId: string; username: string; you: boolean; automated?: boolean; ownerUsername?: string; face?: ProfileFace }[];
  tiers: {
    tier: GrapeTier;
    count: number;
    players: {
      profileId: string;
      username: string;
      division: number;
      pips: number;
      you: boolean;
      automated?: boolean;
      ownerUsername?: string;
      /** R10039002: left out for the default picture and frame, here and in every answer that has one. */
      face?: ProfileFace;
    }[];
  }[];
  raisins: number;
  you: VisibleRank;
};

/**
 * R2778000: `ladder`'s board, kept under its own path (`ladderPath`), so each ladder keeps its own.
 * R9581000: kept to draw, never fresh. The server's page is already up to its own window old, so holding it
 * for `READ_CACHE_FRESH_MS` as well would hide a player's own game far past that window.
 */
export async function getLeaderboard(token: string, ladder: Ladder = "constructed"): Promise<LeaderboardResponse> {
  const path = ladderPath(keptPaths.leaderboard, ladder);
  const board = await keptGet<LeaderboardResponse>(path, token);
  expireRead(token, path);
  return board;
}

/**
 * `GET /api/matches/:id/ranks` (R604, R2101000). R2388000: `rankBefore`/`rankAfter` once a ranked
 * match's rated record is written; absent until then, unranked, and on a series' earlier game.
 */
export type MatchRanksResponse = {
  ranked: boolean;
  /** R2778000: the ladder the seats' ranks are read on, the match's mode's. */
  ladder: Ladder;
  seats: Record<
    "p1" | "p2",
    { profileId: string; username: string; rank: VisibleRank; streak: number; you: boolean; rankBefore?: VisibleRank; rankAfter?: VisibleRank; face?: ProfileFace }
  >;
};

export function getMatchRanks(token: string, matchId: string): Promise<MatchRanksResponse> {
  return apiRequest<MatchRanksResponse>(`/api/matches/${encodeURIComponent(matchId)}/ranks`, { token });
}

// Online replays (SPEC §9.3, R768, #510): `crates/server/src/api/replays.rs`'s shapes. A step is the view
// the caller's seat held; no seed, log, state or deck crosses.

/** One finished match in `GET /api/replays`; `unavailable`: why this build cannot show it. */
export type OnlineReplayListing = {
  matchId: string;
  /** Null for a match nothing records the mode of. */
  mode: QueueMode | null;
  /** R6371000: the format the game was dealt in, left out for All sets (and by an older server). */
  format?: FormatPick;
  endedAt: number;
  /** The seat the caller began in, whose view is step 0. */
  seat: PlayerId;
  result: "win" | "loss" | "draw";
  /** R10378001: Valor decided the game; left out otherwise (and by an older server). */
  onValor?: boolean;
  turns: number;
  /** Step 0 and one per logged action. */
  steps: number;
  portraits: { p1: PortraitId; p2: PortraitId };
  /** Both empty for a seat a deleted account left. */
  opponent: { profileId: string; username: string; face?: ProfileFace };
  unavailable?: ReplayRefusal;
  /** R8984000: by the seat each account began in, which seats a bot token drove; absent when neither did. */
  automated?: unknown;
};

/** `GET /api/replays`: one page, newest first, and the cursor the next starts at (null on the last). */
export type OnlineReplayList = { replays: OnlineReplayListing[]; nextBefore: string | null };

/**
 * `GET /api/replays/:matchId`. R1834003: with both seats' frozen loadouts (all defaults before
 * R1834002) and this page's cards' picks, read as untrusted (`cards/loadouts.ts`). R3976000: with both
 * seats' portraits, read as untrusted (`replay/source.ts`'s `seatPortraitsOf`); an older server names none.
 */
export type OnlineReplaySteps = {
  matchId: string;
  from: number;
  steps: ReplayStep[];
  total: number;
  loadouts?: unknown;
  cardLoadouts?: unknown;
  portraits?: unknown;
  /** R7859002: by seat, which seats a bot token drove; absent when neither did. */
  automated?: unknown;
};

export function getReplays(token: string, before?: string | null): Promise<OnlineReplayList> {
  const query = before === undefined || before === null || before === "" ? "" : `?before=${encodeURIComponent(before)}`;
  return apiRequest<OnlineReplayList>(`/api/replays${query}`, { token });
}

/** A page of a replay: 410 `gone` once its log is purged, 422 `replay_unavailable` (with `details.reason`) when this build cannot show it. */
export function getReplaySteps(token: string, matchId: string, from: number, count: number): Promise<OnlineReplaySteps> {
  return apiRequest<OnlineReplaySteps>(
    `/api/replays/${encodeURIComponent(matchId)}?from=${String(from)}&count=${String(count)}`,
    { token },
  );
}

// Rematch offers after a finished non-series match (SPEC §9.5, R672): never decks, hands or ratings.

/** A rematch's stakes: 1 is a normal game, 2 is double-or-nothing (ranked only). */
export type RematchStakes = 1 | 2;

/** `POST /api/matches/:id/rematch`: the created game, or null while the seats disagree. */
export type RematchOfferResponse = { matchId: string | null };

/** `GET /api/matches/:id/rematch`. `mode`: what a rematch plays (R1372); an older server omits it. */
export type RematchStatusResponse = {
  youOffered: RematchStakes | null;
  opponentOffer: RematchStakes | null;
  opponentHere: boolean;
  matchId: string | null;
  mode?: QueueMode;
};

/** `lean`: as `ModeChoice`'s `leanSet`, for an All random rematch; a Best-of-1 one replays its decks. */
export function rematchOffer(
  token: string,
  matchId: string,
  stakes: RematchStakes,
  lean: LeanPick | null = null,
): Promise<RematchOfferResponse> {
  return apiRequest<RematchOfferResponse>(`/api/matches/${encodeURIComponent(matchId)}/rematch`, {
    method: "POST",
    token,
    body: lean === null ? { stakes } : { stakes, leanSet: lean },
  });
}

export function rematchStatus(token: string, matchId: string): Promise<RematchStatusResponse> {
  return apiRequest<RematchStatusResponse>(`/api/matches/${encodeURIComponent(matchId)}/rematch`, { token });
}

/**
 * `POST /api/series/:id/pick`, a 0-based trio slot. A pick is sealed (R331): another slot is a 409, the
 * same one again succeeds, and a pick for a game already begun is never applied to the next.
 */
export function pickSeriesDeck(token: string, seriesId: string, slot: number, gameNo: number): Promise<SeriesView> {
  return apiRequest<SeriesView>(`/api/series/${encodeURIComponent(seriesId)}/pick`, {
    method: "POST",
    token,
    body: { slot, gameNo },
  });
}

/** `POST /api/series/:id/forfeit`: between games only (R334). */
export function forfeitSeries(token: string, seriesId: string): Promise<SeriesView> {
  return apiRequest<SeriesView>(`/api/series/${encodeURIComponent(seriesId)}/forfeit`, {
    method: "POST",
    token,
  });
}

// Public card and player statistics (SPEC §9.11, R654)

/**
 * R3185000: the figures a card's row carries, the ones the client reads. The drawn, played, face and never-drawn
 * breakdowns and the played and drawn deltas are no longer sent; the adjusted rate and the tier are read off them.
 */
export type PublicCardStat = {
  id: string;
  name: string;
  cost: number;
  rarity: string;
  set: string;
  games: number;
  winRate: number | null;
  /**
   * R2777000: the drawn delta kept as far as the card's games back it, read from an even game: the page's
   * headline rate. Null when it was never seen or never unseen; absent from a server deployed before it.
   */
  adjustedWinRate?: number | null;
  /**
   * R2895000: the 95% ranges of `winRate` (Wilson, over the games it counts) and of `adjustedWinRate` (its
   * posterior), as fractions; null where the rate is, absent from a server deployed before them.
   */
  winRateLow?: number | null;
  winRateHigh?: number | null;
  adjustedLow?: number | null;
  adjustedHigh?: number | null;
  /** R4552001: how far playing the card typically moves its player's chance of winning, a fraction; null with no data. */
  decisiveness?: number | null;
  /**
   * R3022000: the card's balance tier from its adjusted rate and range: S above the band and sure of it (a nerf
   * candidate), F below it and sure of it (a buff candidate), A to D the band's quarters. Null below the sample
   * floor; absent from a server deployed before it.
   */
  tier?: CardTier | null;
  playRate: number;
  hasEnoughGames: boolean;
  window?: PublicCardWindow;
  /**
   * R5694001: the traits the card's row matches on the Traits filter, its text's and its Extended statistics' (the
   * server reads both); absent from a server deployed before them. R5694000: `xCost` makes the badge read X.
   */
  traits?: CardTrait[];
};

/** R1367000: a card's window, and the versions its figures count. */
export type PublicCardWindow = {
  from: string;
  liveGames: number;
  source: PublicStatsSource;
  counted: string[];
};

/**
 * R2089000: a Created card's figures, over the seats that made a copy of it during a game. R4083000: the used
 * and unused figures are no longer sent.
 */
export type PublicCreatedStat = {
  id: string;
  name: string;
  cost: number;
  rarity: string;
  set: string;
  /** The seats counted: every one that made a copy, used or not. */
  games: number;
  /**
   * R4082000: the made games' win rate read against the Created cards (`tiers.created`), an average one reading
   * 50%, and its 95% range; absent from a server deployed before it.
   */
  adjustedWinRate?: number | null;
  adjustedLow?: number | null;
  adjustedHigh?: number | null;
  /** R4552001: how far playing the card typically moves its player's chance of winning, a fraction; null with no data. */
  decisiveness?: number | null;
  /** R4082000: the card's balance tier from its adjusted rate and range (R3022000); null below the floor. */
  tier?: CardTier | null;
  hasEnoughGames: boolean;
  window: PublicCardWindow;
  /**
   * R5694001: the traits the card's row matches on the Traits filter, its text's and its Extended statistics' (the
   * server reads both); absent from a server deployed before them. R5694000: `xCost` makes the badge read X.
   */
  traits?: CardTrait[];
};

/** R4082000: what a Created card a card's text makes is read against, as fractions. */
type PublicCreatedTiers = {
  /** How much more the seats that make an average Created card win than the average deck; 0 when too few were read. */
  center: number;
  /** The spread (one standard deviation) of real Created cards' lifts; the deck cards' when too few were read. */
  spread: number;
  /** The Created cards the field was read from; 0 when too few, and each is read against the average deck. */
  cards: number;
  /** The win rate of the seats that make an average Created card, which reads 50%. */
  baseline: number;
  /** R4552001: the typical Created card's decisiveness, a fraction. */
  decisiveness?: number;
};

/** R3022000: what the tiers are read against: the field of every card in the report, and the band, as fractions. */
export type PublicStatsTiers = {
  /** The field's mean drawn delta, read as an even game. */
  center: number;
  /** The spread (one standard deviation) of real card lifts. */
  spread: number;
  /** The cards the field was read from; 0 when too few, and R2777000's prior is kept. */
  cards: number;
  /** R3070000: the average deck's win rate, which a card always in hand and the Dormant Starship are read against. */
  baseline?: number;
  bandLow: number;
  bandHigh: number;
  /** R4082000: the field the Created cards are read against; absent from a server deployed before it. */
  created?: PublicCreatedTiers;
  /** R4552001: the typical deck card's decisiveness, a fraction. */
  decisiveness?: number;
};

/**
 * R654, R1367000: which records a window's figures count. R9151000: `previousProvisional` is a card's alone: it is
 * short of games in its own window, so its figures are an earlier window's.
 */
export type PublicStatsSource = "provisional" | "live" | "previous" | "previousProvisional" | "dev";

export type PublicStatsCardsResponse = {
  patch: string;
  previousPatch: string | null;
  gate: {
    cleared: boolean;
    liveGames: number;
    minLiveGames: number;
  };
  source: PublicStatsSource;
  sourceLabel: string;
  pilot: "merged" | "human" | "ai";
  pilotLabel: string;
  mode: "all" | "bo1" | "bo3" | "random" | "constructed";
  modeLabel: string;
  minSample: number;
  totalGames: number;
  cards: PublicCardStat[];
  /** The Created cards under `cards`' filters: enough games first, then most games, then name. Absent from an older cache. */
  created?: PublicCreatedStat[];
  /**
   * R1973002: every patch the page can show, newest first, each window's versions oldest first (its
   * figures are asked for at the last). An older server omits it.
   */
  patches?: { versions: string[]; games: number; liveGames: number }[];
  /**
   * R4677000: the caller is no dev account, so `patches` lists the newest patches alone and the older ones are
   * for dev accounts. An older server omits it.
   */
  olderPatchesForDevs?: boolean;
  /** R3022000: the field and band the cards' tiers are read against; absent from a server deployed before it. */
  tiers?: PublicStatsTiers;
  summary: {
    totalGames: number;
    liveGames: number;
    activePatch: string;
    source: PublicStatsSource;
    pilot: "merged" | "human" | "ai";
    mode: "all" | "bo1" | "bo3" | "random" | "constructed";
    bestCard: { id: string; name: string; winRate: number; games: number } | null;
    worstCard: { id: string; name: string; winRate: number; games: number } | null;
  };
};

export type CardDrillDownResponse = {
  card: {
    id: string;
    name: string;
    cost: number;
    rarity: string;
  };
  /** R4673001: these three read the face's games alone on Normal or Radiant, none over totals kept before the drills were split by face. */
  patches: { patch: string; games: number; winRate: number | null }[];
  byTurn: { turn: number; games: number; winRate: number | null }[];
  coPlayed: { id: string; name: string; games: number; winRate: number | null }[];
  /** R4673001: the face the details answered, `all` when none was asked; absent from a server deployed before it. */
  face?: StatsFace;
  /** R4673001: the card's Normal and Radiant figures and the gap between them, on every face; absent from an older server. */
  faces?: CardFaces;
  /** R4676000: the card's choices at the page's patch and face, one group per kind it has; absent from an older server. */
  variants?: PublicVariantGroup[];
  /** R4679000: each card it made or offered at the page's patch and face, best adjusted first; absent from an older server. */
  outputs?: PublicOutputRow[];
  /**
   * R4707001: the card's rolled outcomes at the page's patch and face, one group per kind it has (its table of
   * effects, coin flips, dice) in that order; `[]` for a card with none, absent from an older server.
   */
  rolled?: PublicRolledGroup[];
  /** R8850003: whether the card's definition says it rolls outcomes; absent from an older server. */
  rollsOutcomes?: boolean;
};

/** R4676000: one choice of a card, read against the field of every card's choices. */
export type PublicVariantRow = {
  key: string;
  label: string;
  /** A `mode` or `activate` row's options as recorded, for the page to name in the card's own words; absent for the other kinds. */
  options?: string[];
  games: number;
  /** R9123001: how many times an `activate` row's ability was used in each game that used it; absent for the other rows. */
  uses?: number;
  /** Its games over the card's played games on the face, 0..1. */
  share: number;
  adjustedWinRate: number | null;
  adjustedLow: number | null;
  adjustedHigh: number | null;
  tier: CardTier | null;
  hasEnoughGames: boolean;
};

/** R4676000: one kind of a card's choices, its rows by share, most chosen first. */
export type PublicVariantGroup = {
  kind: VariantKind;
  rows: PublicVariantRow[];
};

/** R4679000: one card a card made or offered, read against the card's other outputs. */
export type PublicOutputRow = {
  /** The output's catalog id, which its drill-down opens. */
  key: string;
  label: string;
  cost: number;
  rarity: string;
  games: number;
  /** Its games over every output's on the face, 0..1. */
  share: number;
  adjustedWinRate: number | null;
  adjustedLow: number | null;
  adjustedHigh: number | null;
  tier: CardTier | null;
  hasEnoughGames: boolean;
  /** A Discover-like card's: the seat-games the output was offered in; absent for a card that offers none. */
  offered?: number;
  /** Picked over offered, 0..1; absent when it was never offered. */
  pickRate?: number;
  /**
   * R5697000: whether Relevant only shows it: it has enough games, or the card offered it in as many seat-games;
   * absent from an older server.
   */
  relevant?: boolean;
};

/** R4707001: one outcome a card rolled, read against its expected share and the card's other outcomes of its kind. */
export type PublicRolledRow = {
  /** Unique within the response, e.g. `core-004:2/6`. */
  key: string;
  /** The server's words for the outcome ("3 of 6 heads", "Lands on 67"), shown as they are. */
  label: string;
  /** The share the odds give it, 0..1. */
  expected: number;
  /** The share it was rolled in, 0..1. */
  share: number;
  games: number;
  adjustedWinRate: number | null;
  adjustedLow: number | null;
  adjustedHigh: number | null;
  tier: CardTier | null;
  hasEnoughGames: boolean;
  /**
   * R5698000: whether Relevant only shows it: the card's own table's, coins', dice's or crits', not an edition's
   * its Recursion cast nor a rare number of coins' (R8850001); absent from an older server.
   */
  relevant?: boolean;
  /** R5698000: a Call to Chaos entry's group in its edition's table; absent for any other outcome. */
  group?: ChaosGroup;
  /** R5698000: a Unique entry's number among its table's, 1 first. */
  unique?: number;
};

/** R5698000: what a Call to Chaos entry is, so every edition's rows line up. */
export type ChaosGroup = "golem" | "more" | "other" | "unique";

/** R4707001: one kind of a card's rolled outcomes, its rows best adjusted first and those below the floor last. */
export type PublicRolledGroup = {
  kind: RolledKind;
  rows: PublicRolledRow[];
};

/** R4673000: one face's figures in the drill-down, read against that face's own field and band. */
export type PublicFaceFigures = {
  games: number;
  adjustedWinRate: number | null;
  adjustedLow: number | null;
  adjustedHigh: number | null;
  tier: CardTier | null;
  hasEnoughGames: boolean;
};

/** R4673000, R4673001: a card's Normal and Radiant figures, and Radiant's adjusted rate minus Normal's with its 95% range. */
export type CardFaces = {
  normal: PublicFaceFigures;
  radiant: PublicFaceFigures;
  /** Null when either face is short of games. */
  gap: { gap: number; low: number; high: number } | null;
};

export type CardStatsOptions = {
  source?: string;
  pilot?: string;
  patch?: string;
  set?: string;
  rarity?: string;
  /** R5694000: a cost, or `x` for the X-cost cards. */
  cost?: number | "x";
  card?: string;
  mode?: string;
  /** R4673001: one face's figures; left out on All, so All's path and its kept read stay as before. */
  face?: StatsFace;
  /** R4677000: the signed-in token, when there is one: a dev account reads every patch. */
  token?: string | null;
  signal?: AbortSignal;
};

/** The path of one filter's table, query included; its kept answer is kept under the token's account. */
export function cardStatsPath(options: CardStatsOptions = {}): string {
  const params = new URLSearchParams();
  if (options.source) params.set("source", options.source);
  if (options.pilot) params.set("pilot", options.pilot);
  if (options.patch) params.set("patch", options.patch);
  if (options.set) params.set("set", options.set);
  if (options.rarity) params.set("rarity", options.rarity);
  if (options.cost !== undefined) params.set("cost", String(options.cost));
  if (options.card) params.set("card", options.card);
  if (options.mode) params.set("mode", options.mode);
  if (options.face) params.set("face", options.face);
  const query = params.toString();
  return `/api/stats/cards${query ? `?${query}` : ""}`;
}

export function getCardStats(options: CardStatsOptions = {}): Promise<PublicStatsCardsResponse> {
  return keptGet<PublicStatsCardsResponse>(cardStatsPath(options), options.token ?? null, options.signal);
}

/** R4673001: a card's details on a match type, a face and a patch, each asked only when given (none is the newest patch's All). */
export type CardDrillDownOptions = {
  mode?: string;
  face?: StatsFace;
  patch?: string;
  /** R4677000: the signed-in token, when there is one, lists a dev account every patch's win rate. */
  token?: string | null;
  signal?: AbortSignal;
};

export function getCardDrillDown(cardId: string, options: CardDrillDownOptions = {}): Promise<CardDrillDownResponse> {
  const params = new URLSearchParams();
  if (options.mode) params.set("mode", options.mode);
  if (options.face) params.set("face", options.face);
  if (options.patch) params.set("patch", options.patch);
  const query = params.toString();
  return apiRequest<CardDrillDownResponse>(`/api/stats/cards/${encodeURIComponent(cardId)}${query ? `?${query}` : ""}`, {
    token: options.token,
    signal: options.signal,
  });
}

/** R5479000: a play iteration's sortable number, spreadsheet-letter count and lowercase ASCII letters. */
export type PublicIterationSortKey = readonly [number: number, letterCount: number, letters: string];

/**
 * R4675001: one play version's figures (R4675000), the runs of shipped versions over which its card plays the
 * same, read against a field of every play version's.
 */
export type PublicPlayVersion = {
  /** `<card>~<first>`. */
  id: string;
  card: string;
  /** Its card's name at its last version. */
  name: string;
  first: string;
  last: string;
  /** Whether it is its card's version in the newest shipped catalog. */
  live: boolean;
  /** R4678001: the patches its versions reach (the patch bar's windows); absent from a server deployed before it. */
  patches?: number;
  /** R5033000: the position of its first version in the shipped history; absent from a server deployed before it. */
  firstShipped?: number | null;
  /** R5035000: its iteration's label, "v1", "v1b", "v2", the server's count over its card's history; absent from a server deployed before it. */
  iteration?: string;
  /** R5479000: the server-built key for sorting `iteration`; absent from a server deployed before it. */
  iterationSort?: PublicIterationSortKey;
  games: number;
  adjustedWinRate: number | null;
  adjustedLow: number | null;
  adjustedHigh: number | null;
  /** R5036000: its Decisiveness over its span, null below the floor or with no turns; absent from an older server. */
  decisiveness?: number | null;
  tier: CardTier | null;
  hasEnoughGames: boolean;
  /**
   * R5037000: its win rate over the games it counts, as the Cards tab's reads a card's (R3185000); null with no
   * games; absent from a server deployed before it. The client shows it from R654's floor (`hasEnoughGames`).
   */
  winRate?: number | null;
  /**
   * R5037000: its played games over its seen games (R3950000); null when it was never seen, which is no 0%; absent
   * from a server deployed before it.
   */
  playRate?: number | null;
  /**
   * R8230000: a token's play version, read from its Created tallies against the Created field (`games` the seats
   * that made one, `playRate` those that used one); absent from an older server, which sent deck cards alone.
   */
  token?: boolean;
};

/** R4675001: `GET /api/stats/versions`: every deck card's play versions in catalog order, then every token's (R8230000), and the band their tiers read. */
export type PublicStatsVersionsResponse = {
  pilot: "merged" | "human" | "ai";
  mode: "all" | "bo1" | "bo3" | "random" | "constructed";
  bandLow: number;
  bandHigh: number;
  /** R5036000: the typical play version's Decisiveness, a fraction; absent from an older server. */
  decisiveness?: number;
  /** R8230000: the typical token play version's Decisiveness, read as a Created card's; absent from an older server. */
  createdDecisiveness?: number;
  minSample: number;
  versions: PublicPlayVersion[];
};

/** R4675001, R4678001: every play version's figures on a match type, every one when none is asked; open to everyone. R5040000: `scope: "major"` asks for the live ones alone, the server cutting each to the newest major's line. */
export function getStatsVersions(
  options: { mode?: string; scope?: "major"; signal?: AbortSignal } = {},
): Promise<PublicStatsVersionsResponse> {
  const params = new URLSearchParams();
  if (options.mode) params.set("mode", options.mode);
  if (options.scope) params.set("scope", options.scope);
  const text = params.toString();
  const query = text ? `?${text}` : "";
  return apiRequest<PublicStatsVersionsResponse>(`/api/stats/versions${query}`, { signal: options.signal });
}

/** R4681001: one Hall of Fame entry: its before and after play-version rows with figures, their ship dates, the balance line, and, on the changed list alone, how many changes lie between. */
export type PublicHallEntry = {
  before: PublicPlayVersion;
  after: PublicPlayVersion;
  beforeDate: string | null;
  afterDate: string | null;
  balance: string | null;
  changesBetween: number | null;
};

/** R4681001: `GET /api/stats/hall-of-fame`: the four lists over a match type, every one when none is asked; open to everyone. */
export type PublicHallOfFameResponse = {
  pilot: "merged" | "human" | "ai";
  mode: "all" | "bo1" | "bo3" | "random" | "constructed";
  minSample: number;
  bandLow: number;
  bandHigh: number;
  broken: PublicHallEntry[];
  nerfed: PublicHallEntry[];
  buffed: PublicHallEntry[];
  changed: PublicHallEntry[];
};

/** R4681001: the Hall of Fame's four lists (R4681000) on a match type, every one when none is asked; open to everyone. */
export function getHallOfFame(options: { mode?: string; signal?: AbortSignal } = {}): Promise<PublicHallOfFameResponse> {
  const query = options.mode ? `?${new URLSearchParams({ mode: options.mode }).toString()}` : "";
  return apiRequest<PublicHallOfFameResponse>(`/api/stats/hall-of-fame${query}`, { signal: options.signal });
}

/**
 * R388, R4680000: `GET /api/catalog/:version`, the catalog a shipped patch left, open to everyone and kept by the
 * Worker's edge cache (R4691002); 404 for a version the server has none of.
 */
export function getCatalogAt(version: string): Promise<{ version: string; defs: CardDefs }> {
  return apiRequest<{ version: string; defs: CardDefs }>(`/api/catalog/${encodeURIComponent(version)}`);
}

/**
 * R1994000: how a patch's games went. Shares are 0..1; `firstShare` is the first seat's share of the
 * decided games, null when every game was drawn (R2567000), and `firstLow` and `firstHigh` bound it at
 * 95% (Wilson). The fatigue, trap, position and Radiant figures count only the `counted` games.
 */
export type PublicGameFigures = {
  games: number;
  draws: number;
  firstWins: number;
  firstShare: number | null;
  firstLow: number;
  firstHigh: number;
  reasons: Record<string, number>;
  /** The turn counter at the end: Q1, median, Q3. */
  turnQuartiles: [number, number, number];
  counted: number;
  fatigueGames: number | null;
  fatigueShare: number | null;
  fatigueDamageMean: number | null;
  trapsSet: number | null;
  trapsFired: number | null;
  trapsFiredPerSet: number | null;
  positionSwitches: number | null;
  positionSwitchesMean: number | null;
  radiantUpgrades: number | null;
  radiantUpgradesMean: number | null;
};

/** R1994000: `GET /api/stats/games`. The client shows neither `source` nor `sourceLabel` (R661). */
export type PublicStatsGamesResponse = {
  patch: string;
  source: PublicStatsSource;
  sourceLabel: string;
  mode: "all" | "bo1" | "bo3" | "random" | "constructed";
  modeLabel: string;
  minSample: number;
  /** Every game the patch's window counted, those recorded before these figures were kept among them. */
  totalGames: number;
  /** Null when no game on the patch carries the figures. */
  figures: PublicGameFigures | null;
  pairs: { pilots: ["human" | "ai", "human" | "ai"]; figures: PublicGameFigures }[];
};

export type GameStatsOptions = {
  patch?: string;
  mode?: string;
  /** R4677000: the signed-in token, when there is one: a dev account reads every patch. */
  token?: string | null;
  signal?: AbortSignal;
};

export function getGameStats(options: GameStatsOptions = {}): Promise<PublicStatsGamesResponse> {
  const params = new URLSearchParams();
  if (options.patch) params.set("patch", options.patch);
  if (options.mode) params.set("mode", options.mode);
  const query = params.toString();
  return apiRequest<PublicStatsGamesResponse>(`/api/stats/games${query ? `?${query}` : ""}`, {
    token: options.token,
    signal: options.signal,
  });
}

/** R1583000: `GET /api/stats/play-rates`: each listed card's share of the human live seats that played it. */
export type PlayRatesResponse = {
  decks: number;
  cards: { id: string; rate: number }[];
};

export function getPlayRates(signal?: AbortSignal): Promise<PlayRatesResponse> {
  return apiRequest<PlayRatesResponse>("/api/stats/play-rates", { signal });
}

/** R5186000: `GET /api/stats/loading`, what the server's load of the card statistics is doing. */
export type StatsLoading = {
  /** Whether the server is loading the card statistics. */
  loading: boolean;
  /** The step it is on, from 1, or 0 when it is not loading. */
  step: number;
  /** How many steps a load takes. */
  steps: number;
  /** How long the load has run, in ms; 0 when it is not loading. */
  elapsedMs: number;
  /** How long the last load took, in ms; null before one has finished since the server started. */
  expectedMs: number | null;
  /** R5481000: how long ago the server finished loading the statistics it keeps, in ms; null before a load has finished since it started. */
  loadedAgoMs: number | null;
};

/** R5186000: what the server's load of the card statistics is doing; it never waits on the load. */
export function getStatsLoading(signal?: AbortSignal): Promise<StatsLoading> {
  return apiRequest<StatsLoading>("/api/stats/loading", { signal });
}

/**
 * R5274000: `POST /api/dev/stats-refresh`, `/stats`' Fetch live: the server lets go of the card statistics it
 * keeps, so the next reads wait for figures loaded now. A dev account's alone; anyone else is refused.
 */
export function devStatsRefresh(token: string): Promise<StatsLoading> {
  return apiRequest<StatsLoading>("/api/dev/stats-refresh", { method: "POST", token, body: {} });
}

export type PlayerStatsAccountResponse = {
  stats: Record<string, unknown>;
  isPrivate: boolean;
  updatedAt: number | null;
};

export function putPlayerStats(
  token: string,
  data: { stats?: Record<string, unknown>; isPrivate?: boolean },
): Promise<PlayerStatsAccountResponse> {
  return apiRequest<PlayerStatsAccountResponse>("/api/stats/player", {
    method: "PUT",
    token,
    body: data,
  });
}

export type PublicPlayerSummary = {
  /** For keys only: a player is shown by `username`, never by anything made from this (R1436). */
  profileId: string;
  username: string;
  games: number;
  wins: number;
  losses: number;
  draws: number;
  winRate: number | null;
  favouriteCards: readonly { id: string; count: number }[];
  funStats: {
    nemesisCardId: string | null;
    totalDestroyed: number;
    totalDefeated: number;
  };
  updatedAt: number;
};

export type PublicPlayersResponse = {
  players: PublicPlayerSummary[];
  page: number;
  limit: number;
  /** R6388000: the edge of a full page, to pass as `before` for the page after it; null on the last page. */
  nextBefore?: string | null;
};

/**
 * `GET /api/stats/players`. `search` matches usernames, folded and compared by the server, not here.
 * R6388000: `before` is a page's `nextBefore` and continues strictly after its last row, so a stats write
 * between two reads skips or repeats none; it wins over `page`, which counts rows from the top.
 */
export function getPublicPlayers(
  options: { search?: string; page?: number; before?: string; signal?: AbortSignal } = {},
): Promise<PublicPlayersResponse> {
  const params = new URLSearchParams();
  if (options.search) params.set("search", options.search);
  if (options.page !== undefined) params.set("page", String(options.page));
  if (options.before) params.set("before", options.before);
  const query = params.toString();
  return apiRequest<PublicPlayersResponse>(`/api/stats/players${query ? `?${query}` : ""}`, {
    signal: options.signal,
  });
}

