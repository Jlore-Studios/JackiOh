// The Bot API's person-side reads and writes (SPEC §9.14, #7863): a person's own tokens on `/account/bots`,
// the public arena leaderboard on `/arena`, and Report bot after a game. The server decides everything; these
// only carry its answers (CLAUDE.md rule 7). A token is never sent from here: the page shows it once, when it
// is minted, and keeps no copy.

import { BOT_API_LIVE } from "@jackioh/server-config";

import { apiRequest } from "../net/api.ts";
import type { ArenaLeaderboard } from "../wire/generated/ArenaLeaderboard.ts";
import type { BotScope } from "../wire/generated/BotScope.ts";
import type { BotStanding } from "../wire/generated/BotStanding.ts";
import type { BotTokenHealth } from "../wire/generated/BotTokenHealth.ts";

/** The server's switch, `BOT_API_LIVE`: every bot screen and control is absent while it is false. */
export const botApiLive: boolean = BOT_API_LIVE;

/** `BotTokenView` in `crates/server/src/bot_api/store.rs`: a token as its owner's list shows it, never a hash. */
export type BotToken = {
  id: string;
  name: string;
  scopes: BotScope[];
  standing: BotStanding;
  createdAt: number;
  expiresAt: number;
  revokedAt: number | null;
  lastUsedAt: number | null;
};

/** `POST /api/account/bots`'s body. */
export type MintRequest = { name: string; scopes: BotScope[]; expiresInDays: number };

/** `POST /api/account/bots`'s answer: the token, its only showing, and its row. */
export type Minted = { token: string; bot: BotToken };

export const BOTS_PATH = "/api/account/bots";

/** `GET /api/account/bots`: every token of the account, newest first. */
export async function getBots(token: string): Promise<BotToken[]> {
  return (await apiRequest<{ bots: BotToken[] }>(BOTS_PATH, { token })).bots;
}

/** `POST /api/account/bots`: mints one token. */
export function mintBot(token: string, body: MintRequest): Promise<Minted> {
  return apiRequest<Minted>(BOTS_PATH, { method: "POST", token, body });
}

/** `DELETE /api/account/bots/:id`: revokes one, harmlessly again. */
export async function revokeBot(token: string, id: string): Promise<void> {
  await apiRequest<{ revoked: string }>(`${BOTS_PATH}/${encodeURIComponent(id)}`, { method: "DELETE", token });
}

/** R7863000: `GET /api/account/bots/:id/standing`, one token's standing, qualifier progress and arena rating. */
export function getBotHealth(token: string, id: string): Promise<BotTokenHealth> {
  return apiRequest<BotTokenHealth>(`${BOTS_PATH}/${encodeURIComponent(id)}/standing`, { token });
}

export const ARENA_LEADERBOARD_PATH = "/api/arena/leaderboard";

/** R7861009: `GET /api/arena/leaderboard`, public: each bot's name, its owner's username and its rating. */
export function getArenaLeaderboard(): Promise<ArenaLeaderboard> {
  return apiRequest<ArenaLeaderboard>(ARENA_LEADERBOARD_PATH);
}

/** R7862007: `POST /api/matches/:matchId/report-bot`, the 204 of a report the server took. */
export async function reportBot(token: string, matchId: string): Promise<void> {
  await apiRequest<unknown>(`/api/matches/${encodeURIComponent(matchId)}/report-bot`, { method: "POST", token, body: {} });
}
