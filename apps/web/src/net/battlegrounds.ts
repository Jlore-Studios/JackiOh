// The client's door onto Battlegrounds' routes (`crates/server/README.md`, SPEC §18.12, §18.13), one wrapper a route.
// Every refusal is the server's (CLAUDE.md rule 7), an `ApiRequestError` whose `details.reason` tells a lobby's apart.
// The socket is `battlegrounds/online.ts`'s, and leaving the queue `api.ts`'s `dequeue`: the shell's banner does it, and
// nothing the first load holds imports this module (first-load.test.ts).

import type { BgLobbyView } from "../wire/generated/BgLobbyView.ts";
import type { BgMyStatsView } from "../wire/generated/BgMyStatsView.ts";
import type { BgPace } from "../wire/generated/BgPace.ts";
import type { BgPuzzle } from "../wire/generated/BgPuzzle.ts";
import type { BgStatsView } from "../wire/generated/BgStatsView.ts";
import { ApiRequestError, apiRequest, keptGet } from "./api.ts";
import { noteBattlegroundsOpen } from "./battlegroundsOpen.ts";
import { playerRequest, sessionRequest, withSession } from "./gate.ts";

export type { BgLobbySeatView } from "../wire/generated/BgLobbySeatView.ts";
export type { BgHistoryGame } from "../wire/generated/BgHistoryGame.ts";
export type { BgStatsRow } from "../wire/generated/BgStatsRow.ts";
export type { BgLobbyView, BgMyStatsView, BgPace, BgStatsView };

const NOT_FOUND = 404;

/** R9249051: asks the server, with no session, whether the mode is open. Any answer but a 404 rejects. */
export async function askBattlegroundsOpen(signal?: AbortSignal): Promise<void> {
  try {
    await apiRequest<{ open: true }>("/api/battlegrounds/constants", signal === undefined ? {} : { signal });
    noteBattlegroundsOpen(true);
  } catch (cause) {
    if (!(cause instanceof ApiRequestError) || cause.status !== NOT_FOUND) throw cause;
    noteBattlegroundsOpen(false);
  }
}

// The two queues (R9257000, R10421000), a guest's the unranked one, and the ranked leaderboard (R9257003)

export type BgQueued = { matched: boolean; gameId: string | null };

export function joinBattlegroundsQueue(ranked: boolean): Promise<BgQueued> {
  return playerRequest<BgQueued>("/api/battlegrounds/queue", { method: "POST", body: { ranked } });
}

/** The caller's own row of the leaderboard: `rank` is null, and `needed` the games to go, until it lists them. */
export type BgOwnRating = {
  rank: number | null;
  username: string;
  rating: number;
  games: number;
  top4Rate: number | null;
  needed: number;
};

export type BgBoardRow = {
  rank: number;
  profileId: string;
  username: string;
  rating: number;
  games: number;
  top4Rate: number | null;
  you: boolean;
};

/** A page of the leaderboard; `nextAfter` asks for the next, and is null on the last. */
export type BgBoard = { rows: BgBoardRow[]; nextAfter: string | null; you: BgOwnRating };

const LEADERBOARD = "/api/battlegrounds/leaderboard";

export async function getBattlegroundsRating(): Promise<BgOwnRating> {
  return (await sessionRequest<BgBoard>(LEADERBOARD)).you;
}

function asked(path: string, query: Record<string, string | null>): string {
  const given = Object.entries(query).filter((entry): entry is [string, string] => entry[1] !== null);
  return given.length === 0 ? path : `${path}?${new URLSearchParams(given).toString()}`;
}

/** R2125000: this and the two under it keep their last answer, so a page read lately is drawn at once. */
export function getBattlegroundsBoard(after: string | null): Promise<BgBoard> {
  return withSession((token) => keptGet<BgBoard>(asked(LEADERBOARD, { after }), token));
}

// Statistics (R9259003, R9259004)

/** One patch's, to anyone; `patch` null is the newest that shows anything. */
export function getBattlegroundsStats(patch: string | null): Promise<BgStatsView> {
  return keptGet<BgStatsView>(asked("/api/battlegrounds/stats", { patch }), null);
}

/** The caller's own, with a page of their games. */
export function getMyBattlegroundsStats(after: string | null): Promise<BgMyStatsView> {
  return withSession((token) => keptGet<BgMyStatsView>(asked("/api/battlegrounds/me/stats", { after }), token));
}

/** R9262001: the caller's own part in a game. `rating` is there once a ranked one is over. */
export type BgOwnGame = {
  ranked: boolean;
  over: boolean;
  place: number | null;
  seats: number;
  rating: { before: number; after: number } | null;
};

export function getBattlegroundsGame(gameId: string): Promise<BgOwnGame> {
  return playerRequest<BgOwnGame>(`/api/battlegrounds/games/${encodeURIComponent(gameId)}`);
}

// Puzzles (§18.15): Infinite's, played as practice, so no attempt is sent (R10668000).

/** The tiers the server generates. */
export type BattlegroundsPuzzleTier = "easy" | "medium" | "hard";

/** `GET /api/battlegrounds/puzzles/next?tier=`: the puzzle, never its answer (R9973002); 503 when none is ready. */
export async function getBattlegroundsPuzzle(tier: BattlegroundsPuzzleTier): Promise<BgPuzzle> {
  const next = await sessionRequest<{ puzzle: { puzzle: BgPuzzle } }>(`/api/battlegrounds/puzzles/next?tier=${tier}`);
  return next.puzzle.puzzle;
}

// Custom lobbies (R9258000), a guest's too (R10421003) but for the invites

export type BgLobbySettings = { seats?: number; pace?: BgPace };

const LOBBIES = "/api/battlegrounds/lobbies";

function lobbyPath(code: string, verb?: string): string {
  const base = `${LOBBIES}/${encodeURIComponent(code)}`;
  return verb === undefined ? base : `${base}/${verb}`;
}

function change<T = unknown>(path: string, body: unknown = {}): Promise<T> {
  return playerRequest<T>(path, { method: "POST", body });
}

export function createBattlegroundsLobby(settings: BgLobbySettings = {}): Promise<{ code: string; link: string }> {
  return change<{ code: string; link: string }>(LOBBIES, settings);
}

/** The code of the lobby the caller sits in, or null. */
export async function getMyBattlegroundsLobby(): Promise<string | null> {
  return (await playerRequest<{ lobby: string | null }>(LOBBIES)).lobby;
}

/** 404 for a code nothing holds, an expired lobby's and a blocked player's. */
export function getBattlegroundsLobby(code: string): Promise<BgLobbyView> {
  return playerRequest<BgLobbyView>(lobbyPath(code));
}

export async function joinBattlegroundsLobby(code: string): Promise<void> {
  await change(lobbyPath(code, "join"));
}

export async function leaveBattlegroundsLobby(code: string): Promise<void> {
  await change(lobbyPath(code, "leave"));
}

export async function readyBattlegroundsLobby(code: string, ready: boolean): Promise<void> {
  await change(lobbyPath(code, "ready"), { ready });
}

export async function inviteToBattlegroundsLobby(code: string, profileId: string): Promise<void> {
  await change(lobbyPath(code, "invite"), { profileId });
}

/** The host's, as every call below. */
export async function removeFromBattlegroundsLobby(code: string, profileId: string): Promise<void> {
  await change(lobbyPath(code, "remove"), { profileId });
}

/** To `seat`, swapping with whoever sits there. */
export async function moveInBattlegroundsLobby(code: string, profileId: string, seat: number): Promise<void> {
  await change(lobbyPath(code, "move"), { profileId, seat });
}

export async function setBattlegroundsLobby(code: string, settings: BgLobbySettings): Promise<void> {
  await change(lobbyPath(code, "settings"), settings);
}

/** A bot in an empty seat or another strength for one there; null takes it out. */
export async function setBattlegroundsBot(code: string, seat: number, strength: number | null): Promise<void> {
  await change(lobbyPath(code, "bot"), { seat, strength });
}

export function startBattlegroundsLobby(code: string): Promise<{ gameId: string }> {
  return change<{ gameId: string }>(lobbyPath(code, "start"));
}
