// Earning in practice (§14.8, R1303000): the server seeds the game and folds its log before it pays
// (R2560000). The page decides nothing (rule 7).

import type { Difficulty } from "@jackioh/engine/config";
import type { FormatPick, LeanPick, PlayerId } from "@jackioh/shared";

import type { QuestPaid, TrackGain } from "../economy/xp.ts";
import type { LastBoardCard, PracticeClaim } from "../practice/protocol.ts";
import { apiRequest, type SendOptions } from "./api.ts";

/** A random deck travels as its lean and Format pick (R6372000); the server deals it again. */
export type PracticeSeedRequest = {
  difficulty: Difficulty;
  humanSeat: PlayerId;
  deck: { kind: "cards"; cards: string[] } | { kind: "random"; lean: LeanPick | null; /** R6372000: absent is All sets. */ format?: FormatPick } | { kind: "jlards"; /** R10807001: absent is the whole mode. */ complexity?: number };
  /** `CATALOG_VERSION`. */
  catalog: string;
};

/** R1303001, R1303003 */
export type PracticeSeedIssued = { seed: string; lastBoard: LastBoardCard[]; expiresAt: number };

/** R1483000: `jloreCapped` when the day's cap held Jlore back. #1664: `tracks` and `quests` as the socket's `economy`. */
export type PracticeClaimAnswer =
  | { paid: true; jlore: number; xp: number; jloreCapped: boolean; tracks: TrackGain[]; quests: QuestPaid[] }
  | { paid: false; reason: string };

/** 201 with the seed; a 409 while the economy is off or for a catalog the server cannot fold. */
export function requestPracticeSeed(token: string, body: PracticeSeedRequest): Promise<PracticeSeedIssued> {
  return apiRequest<PracticeSeedIssued>("/api/practice/seeds", { method: "POST", token, body });
}

/** 200 either way; a refused claim says why. */
export function claimPracticeGame(token: string, claim: PracticeClaim): Promise<PracticeClaimAnswer> {
  return apiRequest<PracticeClaimAnswer>("/api/practice/claims", { method: "POST", token, body: claim });
}

export type PracticeSeedReleased = { released: true };

/** R2379000: the caller's unclaimed seed given back; a 404 when it is not the caller's open seed. */
export function releasePracticeSeed(token: string, seed: string, options: SendOptions = {}): Promise<PracticeSeedReleased> {
  return apiRequest<PracticeSeedReleased>(`/api/practice/seeds/${encodeURIComponent(seed)}`, { method: "DELETE", token, ...options });
}

/** Injectable for tests. */
export type PracticeEarningApi = {
  requestSeed(token: string, body: PracticeSeedRequest): Promise<PracticeSeedIssued>;
  claim(token: string, claim: PracticeClaim): Promise<PracticeClaimAnswer>;
  release(token: string, seed: string): Promise<PracticeSeedReleased>;
};

export const PRACTICE_EARNING_API: PracticeEarningApi = {
  requestSeed: requestPracticeSeed,
  claim: claimPracticeGame,
  // R2379000: sent as the game is given up, so it outlives the page.
  release: (token, seed) => releasePracticeSeed(token, seed, { keepalive: true }),
};
