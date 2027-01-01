// Duos co-op routes (#936 S6) and the `/ws/duos` ping vocabulary (S8). Rule 7: no rule decided here;
// refusals are the server's. No token (S8): `sessionRequest` reads the session at each call (R194), and
// `playerRequest` a guest's key too, for what one reaches (R10637002).

import type { LeanPick } from "@jackioh/shared";

import type { DuosSeat } from "../wire/generated/DuosSeat.ts";
import type { DuosView } from "../wire/generated/DuosView.ts";
import { playerRequest, sessionRequest } from "./gate.ts";

// Rooms and matches (S6)

/** S6: exactly one of `deckId` and `random: true`; a random deal may carry `leanSet` (R924000, R2031000). */
export type DuosDeckChoice = { deckId?: string; random?: boolean; leanSet?: LeanPick };

/** `POST /api/duos/rooms/:code/join`: the match it starts, or 404, or 409 `full` / `own_room`. */
export function joinDuosRoom(code: string, body: DuosDeckChoice): Promise<{ matchId: string }> {
  return sessionRequest<{ matchId: string }>(`/api/duos/rooms/${encodeURIComponent(code)}/join`, { method: "POST", body });
}

/** `GET /api/duos/live` (B42): the caller's live co-op match, or null. */
export function getDuosLive(): Promise<{ matchId: string | null }> {
  return playerRequest<{ matchId: string | null }>("/api/duos/live");
}

/** `GET /api/duos/matches/:matchId/replay` (B41): the caller's seat's views; 404 to anyone else. */
export function getDuosReplay(matchId: string): Promise<{ seat: DuosSeat; steps: DuosView[] }> {
  return sessionRequest<{ seat: DuosSeat; steps: DuosView[] }>(`/api/duos/matches/${encodeURIComponent(matchId)}/replay`);
}

/** `POST /api/duos/matches/:matchId/again` (R2092000): the new match's id once both seats offered, else null. */
export type DuosAgainOffer = { matchId: string | null };

/** `GET /api/duos/matches/:matchId/again` (R2092000); `unavailable` for a 2v2, which offers no Play again (R3731003). */
export type DuosAgainStatus = {
  youOffered: boolean;
  teammateOffered: boolean;
  teammateHere: boolean;
  matchId: string | null;
  unavailable?: boolean;
};

/** R2092000, with `leanSet` for a dealt seat (R924000, R2031000). */
export function offerDuosAgain(matchId: string, lean: LeanPick | null): Promise<DuosAgainOffer> {
  return playerRequest<DuosAgainOffer>(`/api/duos/matches/${encodeURIComponent(matchId)}/again`, {
    method: "POST",
    body: lean === null ? {} : { leanSet: lean },
  });
}

export function getDuosAgain(matchId: string): Promise<DuosAgainStatus> {
  return playerRequest<DuosAgainStatus>(`/api/duos/matches/${encodeURIComponent(matchId)}/again`);
}

// Pings (S6's socket frames, B39, B64): cosmetic, team-only, never in a view or the log

export type PingKind = "thumbsUp" | "thumbsDown" | "portal" | "careful" | "killThis";

/** Every ping, in the order the wheel offers them. */
export const PING_KINDS: readonly PingKind[] = ["thumbsUp", "thumbsDown", "portal", "careful", "killThis"];

/**
 * A hero, a zone (`lane` 0-based; testids count 1..5) or a hand card by index. A hand target is the
 * sender's own team's side, whose hands it can see.
 */
export type PingTarget =
  | { duel: 0 | 1; at: "hero"; side: "p1" | "p2" }
  | { duel: 0 | 1; at: "unit" | "backrow"; side: "p1" | "p2"; lane: number }
  | { duel: 0 | 1; at: "hand"; side: "p1" | "p2"; index: number };

/** `at`: epoch ms it landed. */
export type ReceivedPing = { from: DuosSeat; ping: PingKind; target: PingTarget; at: number };
