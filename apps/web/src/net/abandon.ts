// R5381000: the live-game banner's Abandon (`routes/GameBanner.tsx`). It sends intent and decides nothing
// (CLAUDE.md rule 7): a match is conceded over its own socket with the `{ type: "concede" }` the board's
// Concede sends, once the server's view lists it as legal; a series between games is forfeited with
// `POST /api/series/:id/forfeit` (R334). A co-op game has no Abandon: its team's concede needs the teammate (§13).

import { createMatchClient, defaultTimers, type SocketFactory, type Timers } from "../game/net.ts";
import { forfeitSeries } from "./api.ts";
import { withSession } from "./gate.ts";
import type { LiveGame } from "./liveGame.ts";

/** How long Abandon waits for the server to end a match before it says the game is still on. */
export const ABANDON_TIMEOUT_MS = 10_000;

/** The kinds of live game the banner offers Abandon for. */
export type AbandonableGame = LiveGame & { kind: "match" | "series" };

export function canAbandon(game: LiveGame): game is AbandonableGame {
  return game.kind === "match" || game.kind === "series";
}

/** Test seams for the match's socket. */
export type AbandonSeams = { socketFactory?: SocketFactory; timers?: Timers };

/**
 * R5381000: concede the match `matchId` as the seat `token` signs in, over a socket of its own. It resolves
 * once a view carries the result or the server closes the match, and rejects when the socket is refused or
 * taken, the server answers the concede with an error, or nothing ends the game within `ABANDON_TIMEOUT_MS`.
 */
export function concedeMatch(matchId: string, token: string, seams: AbandonSeams = {}): Promise<void> {
  const timers = seams.timers ?? defaultTimers;
  const client = createMatchClient({
    matchId,
    token,
    timers,
    ...(seams.socketFactory === undefined ? {} : { socketFactory: seams.socketFactory }),
  });
  return new Promise<void>((resolve, reject) => {
    let sent = false;
    let settled = false;
    let unsubscribe = (): void => undefined;
    const finish = (failure: string | null): void => {
      if (settled) return;
      settled = true;
      timers.clearTimeout(timer);
      unsubscribe();
      client.close();
      if (failure === null) resolve();
      else reject(new Error(failure));
    };
    const check = (): void => {
      const { connection, view, legal, legalSource, error, errorCode } = client.snapshot();
      // A voided or finished match closes its socket (R679, R3694000): there is nothing left to abandon.
      if ((view !== null && view.result !== null) || connection === "closed") {
        finish(null);
      } else if (connection === "refused" || connection === "elsewhere") {
        finish("The server did not let this tab into the match.");
      } else if (sent && error !== null && errorCode !== "transport") {
        // The server refused the concede. A dropped socket is not an answer: the client reconnects.
        finish(error);
      } else if (!sent && legalSource === "view" && legal.some((body) => body.type === "concede")) {
        sent = true;
        client.send({ type: "concede" });
      }
    };
    const timer = timers.setTimeout(() => {
      finish("The server did not end the match in time.");
    }, ABANDON_TIMEOUT_MS);
    unsubscribe = client.subscribe(check);
    client.connect();
    check();
  });
}

/** R5381000: give up the live game `game` for the signed-in player: concede the match, or forfeit the series. */
export async function abandonLiveGame(game: AbandonableGame, seams: AbandonSeams = {}): Promise<void> {
  if (game.kind === "series") {
    await withSession((token) => forfeitSeries(token, game.id));
    return;
  }
  await withSession((token) => concedeMatch(game.id, token, seams));
}
