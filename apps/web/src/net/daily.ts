// Daily games' REST surface (#3727, §9.13): each action is one request answered with the seat's whole
// read, so no socket and no engine in the browser. Rule 7: turn, clock, legality and refusals are the
// server's. Every route is `AuthLevel::Active`: each reads the tab's session, renewing once on a 401 (R194).

import type { ReplayStep } from "@jackioh/engine";
import type { ActionBody, CombatForecast, FormatPick, GameOverReason, LeanPick, PlayerId, PlayerView, PortraitId } from "@jackioh/shared";

import type { DailyHold } from "../wire/generated/DailyHold.ts";
import { apiRequest } from "./api.ts";
import { sessionRequest } from "./gate.ts";
import type { PlayerRef } from "./social.ts";

/** §9.13 */
export type DailyMode = "bo1" | "random";

export const DAILY_MODES: readonly DailyMode[] = ["bo1", "random"];

/** From the caller's side. */
export type DailyGameSummary = {
  matchId: string;
  mode: DailyMode;
  perMoveDays: number;
  /** The caller's seat now (R677). */
  seat: PlayerId;
  /** Empty `profileId` and `username` once that account is deleted (R4621000). */
  opponent: PlayerRef;
  portraits: { me: PortraitId; them: PortraitId };
  turn: number;
  life: { me: number; them: number };
  hasMove: boolean;
  theirMove: boolean;
  /** Epoch ms the held move runs out; null once over. */
  deadline: number | null;
  over: boolean;
  result: { outcome: "win" | "loss" | "draw"; reason: GameOverReason } | null;
  endedAt: number | null;
  createdAt: number;
};

/** A daily challenge (to a friend) or a seek (in the daily queue, `to` null). */
export type DailyInvite = {
  id: string;
  kind: "challenge" | "seek";
  from: PlayerRef;
  to: PlayerRef | null;
  mode: DailyMode;
  perMoveDays: number;
  expiresAt: number;
  createdAt: number;
  /** R9175000: its stored Format pick; absent for All sets, Best of 1 and from an older server. */
  format?: FormatPick;
};

/** `GET /api/daily`. */
export type DailyList = {
  games: DailyGameSummary[];
  challenges: { incoming: DailyInvite[]; outgoing: DailyInvite[] };
  seeks: DailyInvite[];
  waiting: number;
};

/** `GET /api/daily/games/:matchId`, and every action's answer. */
export type DailyGame = {
  matchId: string;
  seat: PlayerId;
  view: PlayerView;
  legal: ActionBody[];
  /** R3855000: the engine's forecast of the caller's attacks (R3477000); absent from an older server. */
  forecast?: CombatForecast;
  /** The next action is sent `after` it. */
  seq: number;
  /** R9238000: whether the opponent has acted since the caller did (`new`) or only before (`seen`); absent from an older server. */
  opponentTurn?: "none" | "seen" | "new";
  holds: DailyHold[];
  hasMove: boolean;
  perMoveDays: number;
  mode: DailyMode;
  /** R6371000: the format the game was dealt in, left out for All sets. */
  format?: FormatPick;
  catalogVersion: string;
  /** R3727005: the game plays on the card version it started on, an older one than today's. */
  olderCatalog: boolean;
  /** Empty `profileId` and `username` once that account is deleted (R4621000). */
  opponent: PlayerRef;
  over: boolean;
  /** R3727000 */
  lostOnTime: boolean;
  /** Least time left first. */
  nextGame: string | null;
};

/** Steps, both ends included: the board before the first action, and after the last. */
export type StepSpan = { from: number; to: number };

/** R9238000: `GET /api/daily/games/:matchId/opponent-turn`. Both spans null when their moves can't be shown. */
export type DailyOpponentTurn = {
  matchId: string;
  /** The log's last action, the last step's number. */
  seq: number;
  /** The opponent's last whole turn. */
  turn: StepSpan | null;
  /** From the caller's last action to now, when the opponent has acted since. */
  unseen: StepSpan | null;
  /** From `from`, else from `unseen`'s start or `turn`'s; a page may stop short. */
  steps: ReplayStep[];
};

/** R3934000: a finished game whose moves the retention purge took: no view, actions or forecast. */
export type DailyExpiredGame = DailyGameSummary & { expired: true };

/** `GET`/`PUT /api/daily/settings`. */
export type DailySettings = {
  emailOn: boolean;
  hasEmail: boolean;
  /** Null when the server sends no push. */
  vapidPublicKey: string | null;
  pushDevices: number;
  /** R4039000: false with no mailer; absent from an older server. */
  emailAvailable?: boolean;
};

export type DailyChoice = { mode: "bo1"; deckId: string; perMoveDays: number } | { mode: "random"; leanSet?: LeanPick; format?: FormatPick; perMoveDays: number };

const part = encodeURIComponent;

export function getDaily(): Promise<DailyList> {
  return sessionRequest<DailyList>("/api/daily");
}

/** 404 not a friend, 409 `already_challenged` or `daily_full`. */
export function createDailyChallenge(friendId: string, choice: DailyChoice): Promise<{ id: string }> {
  return sessionRequest<{ id: string }>("/api/daily/challenges", { method: "POST", body: { friendId, ...choice } });
}

/** Accept with the friend's own pick; the mode is the challenge's. */
export function acceptDailyChallenge(id: string, pick: { mode: DailyMode; deckId?: string; leanSet?: LeanPick }): Promise<{ matchId: string }> {
  return sessionRequest<{ matchId: string }>(`/api/daily/challenges/${part(id)}/accept`, { method: "POST", body: pick });
}

export async function declineDailyChallenge(id: string): Promise<void> {
  await sessionRequest<null>(`/api/daily/challenges/${part(id)}/decline`, { method: "POST" });
}

export async function cancelDailyChallenge(id: string): Promise<void> {
  await sessionRequest<null>(`/api/daily/challenges/${part(id)}`, { method: "DELETE" });
}

/** A game at once on a matching seek, else a seek that waits. `key`: the press's `Idempotency-Key` (R9566000). */
export function createDailySeek(choice: DailyChoice, key: string): Promise<{ matchId?: string; seekId?: string }> {
  return sessionRequest<{ matchId?: string; seekId?: string }>("/api/daily/seeks", { method: "POST", body: choice, idempotencyKey: key });
}

export async function cancelDailySeek(id: string): Promise<void> {
  await sessionRequest<null>(`/api/daily/seeks/${part(id)}`, { method: "DELETE" });
}

/** `expired`: a finished game whose moves are no longer kept (R3934000). */
export function getDailyGame(matchId: string): Promise<DailyGame | DailyExpiredGame> {
  return sessionRequest<DailyGame | DailyExpiredGame>(`/api/daily/games/${part(matchId)}`);
}

/** 404 not the caller's game, 410 its moves are no longer kept, 429 too many replays opening. */
export function getOpponentTurn(matchId: string, from?: number): Promise<DailyOpponentTurn> {
  const query = from === undefined ? "" : `?from=${String(from)}`;
  return sessionRequest<DailyOpponentTurn>(`/api/daily/games/${part(matchId)}/opponent-turn${query}`);
}

/** A resent nonce applies once. 409 `stale`, `time_up`, `over`; 422 `not_your_move`, `illegal`. */
export function sendDailyAction(matchId: string, body: { after: number; nonce: string; action: ActionBody }): Promise<DailyGame> {
  return sessionRequest<DailyGame>(`/api/daily/games/${part(matchId)}/actions`, { method: "POST", body });
}

export function getDailySettings(): Promise<DailySettings> {
  return sessionRequest<DailySettings>("/api/daily/settings");
}

export function putDailySettings(emailOn: boolean): Promise<DailySettings> {
  return sessionRequest<DailySettings>("/api/daily/settings", { method: "PUT", body: { emailOn } });
}

/** As `PushSubscription.toJSON()` gives it. */
export type PushSubscriptionBody = { endpoint: string; keys: { p256dh: string; auth: string } };

export async function addPushSubscription(body: PushSubscriptionBody): Promise<void> {
  await sessionRequest<null>("/api/daily/push", { method: "POST", body });
}

export async function deletePushSubscription(endpoint: string): Promise<void> {
  await sessionRequest<null>("/api/daily/push", { method: "DELETE", body: { endpoint } });
}

/** At sign-out, with the session's own token; outlives the page. */
export async function deletePushSubscriptionAs(token: string, endpoint: string): Promise<void> {
  await apiRequest<null>("/api/daily/push", { method: "DELETE", token, body: { endpoint }, keepalive: true });
}
