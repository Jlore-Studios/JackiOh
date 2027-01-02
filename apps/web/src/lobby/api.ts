// The client's door onto the private lobbies (§9.5, §13.9; R3730000 to R3730006, R3731000), one wrapper
// per route. Rule 7: the seats, teams, picks, Ready and the Start are the server's; a refusal is an
// `ApiRequestError`, its reason in `details.reason`. `sessionRequest` reads the tab's session at each call (R194);
// `playerRequest` is for what a guest may do too (R10419000).

import type { Difficulty } from "@jackioh/engine/config";
import { formatField, type FormatPick, type LeanPick } from "@jackioh/shared";

import type { ModeChoice, QueueMode } from "../net/api.ts";
import { playerRequest } from "../net/gate.ts";
import type { PlayerRef } from "../net/social.ts";

/**
 * R3730003: what the host sets, everyone sees: a 1v1 lobby's mode or a co-op lobby's difficulty. A 2v2
 * (R3731000) has nothing to set. R6371000: an All random 1v1 lobby's `cardFormat` is the host's Format pick
 * (`format` is the lobby's kind), left out for All sets. R10807001: a Jlore Jlards
 * one's `complexity` is the host's level, left out for the whole mode.
 */
export type LobbySettings =
  | { format: "duel"; mode: QueueMode; cardFormat?: FormatPick; complexity?: number }
  | { format: "coop"; difficulty: Difficulty } | { format: "2v2" };

/** In the server's seat order: two, or a 2v2's four (R3731000). */
export type LobbyRole = "host" | "guest" | "guest2" | "guest3";

/** R3731000: a seat the host's Move may put a member in, any but the host's own. */
export type LobbyMoveSeat = Exclude<LobbyRole, "host">;

/** A seat's deck state (R3730001). */
export type LobbyDeckState = "choosing" | "chosen" | "ready";

/** One seat; a 1v1 opponent's `deck` is null whatever they picked, as is the other team's in a 2v2 (rule 7). */
export type LobbySeat = {
  role: LobbyRole;
  player: (PlayerRef & { status: "offline" | "online" | "inMatch" }) | null;
  state: LobbyDeckState;
  deck: string | null;
  random: boolean;
};

/** A co-op or a 2v2 pick: a saved deck, a ready-made one (R10637001) or a random one, with its lean (R924000). */
export type CoopPick = { deckId: string } | { readyDeck: string } | { random: true; leanSet?: LeanPick };

/** A 1v1 pick is the queue's choice, or a ready-made deck (R10418000), which is what a guest brings to a Best of 1. */
export type LobbyPick = ModeChoice | { mode: "bo1"; readyDeck: string };

/** `GET /api/lobbies/:code` for a lobby (R3730000). */
export type LobbyView = {
  kind: "lobby";
  code: string;
  settings: LobbySettings;
  expiresAt: number;
  you: LobbyRole | null;
  yourPick: LobbyPick | null;
  /** The host's team (`host`, `guest`), then a 2v2's other team (`guest2`, `guest3`). */
  seats: LobbySeat[];
  startedAt: number | null;
  matchId: string | null;
  seriesId: string | null;
};

/** R3730006: with no lobby under the code, the classic 1v1 room still open there. */
/** R6371000, R10807001: with the host's Format pick, left out for All sets, or their Jlore Jlards level, for the whole mode. */
export type RoomView = { kind: "room"; code: string; mode: QueueMode; host: PlayerRef; format?: FormatPick; complexity?: number };

/** R3730006: or the unjoined co-op room. */
export type CoopRoomView = { kind: "coopRoom"; code: string; difficulty: Difficulty; host: PlayerRef };

export type LobbyRead = LobbyView | RoomView | CoopRoomView;

/** `GET /api/lobbies`: the caller's lobbies not started, newest first (R3730004). */
export type MyLobby = { code: string; settings: LobbySettings; you: LobbyRole; expiresAt: number };

/** R6371000: a lobby's `cardFormat`, left out for All sets as every request leaves its absent value out. */
export function cardFormatField(pick: FormatPick): { cardFormat?: FormatPick } {
  const { format } = formatField(pick);
  return format === undefined ? {} : { cardFormat: format };
}

function lobbyPath(code: string, verb?: string): string {
  const base = `/api/lobbies/${encodeURIComponent(code)}`;
  return verb === undefined ? base : `${base}/${verb}`;
}

function post<T>(path: string, body: unknown = {}): Promise<T> {
  return playerRequest<T>(path, { method: "POST", body });
}

/** `POST /api/lobbies`: `201 {code}`. */
export function createLobby(settings: LobbySettings): Promise<{ code: string }> {
  return post<{ code: string }>("/api/lobbies", settings);
}

export function getMyLobbies(): Promise<{ lobbies: MyLobby[] }> {
  return playerRequest<{ lobbies: MyLobby[] }>("/api/lobbies");
}

/** 404 for a lobby closed, full, started or blocked, and for a code nothing holds. */
export function getLobby(code: string): Promise<LobbyRead> {
  return playerRequest<LobbyRead>(lobbyPath(code));
}

export async function enterLobby(code: string): Promise<void> {
  await post<unknown>(lobbyPath(code, "enter"));
}

export async function leaveLobby(code: string): Promise<void> {
  await post<unknown>(lobbyPath(code, "leave"));
}

export async function removeFromLobby(code: string, profileId: string): Promise<void> {
  await post<unknown>(lobbyPath(code, "remove"), { profileId });
}

/** What the host changes (R6371000): the mode with its card format, which only All random takes, or the co-op difficulty. */
export type LobbySettingsChange = { mode: QueueMode; cardFormat?: FormatPick; complexity?: number } | { difficulty: Difficulty };

/** The host's: `{mode}` for a 1v1 lobby, `{difficulty}` for a co-op one (R3730003). */
export async function setLobbySettings(code: string, change: LobbySettingsChange): Promise<void> {
  await post<unknown>(lobbyPath(code, "settings"), change);
}

/** R3731000: to the other team's empty seat, keeping their pick (`409 team_full` when it has none). */
export async function switchLobbyTeam(code: string): Promise<void> {
  await post<unknown>(lobbyPath(code, "team"));
}

/** R3731000: the host's: a member to `seat`, swapping with whoever sits there. */
export async function moveInLobby(code: string, profileId: string, seat: LobbyMoveSeat): Promise<void> {
  await post<unknown>(lobbyPath(code, "move"), { profileId, seat });
}

/** R3730001: a 1v1 lobby takes the queue's choice, a co-op lobby or a 2v2 a co-op room's (R3731000). */
export async function pickLobby(code: string, pick: LobbyPick | CoopPick): Promise<void> {
  await post<unknown>(lobbyPath(code, "pick"), pick);
}

export async function readyLobby(code: string, ready: boolean): Promise<void> {
  await post<unknown>(lobbyPath(code, "ready"), { ready });
}

/** R3730005: a friend into the empty seat, a live toast. */
export async function inviteToLobby(code: string, profileId: string): Promise<void> {
  await post<unknown>(lobbyPath(code, "invite"), { profileId });
}

/** R3730002: the host's Start, once every seat is ready. */
export function startLobby(code: string): Promise<{ matchId: string | null; seriesId: string | null }> {
  return post<{ matchId: string | null; seriesId: string | null }>(lobbyPath(code, "start"));
}
