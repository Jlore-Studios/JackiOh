// R5381000: the banner's Abandon sends intent only (rule 7): a concede once the view lists it as legal,
// or a series forfeit (R334). No co-op Abandon: its concede needs the teammate (§13).

import { createMatchClient, defaultTimers, type SocketFactory, type Timers } from "../game/net.ts";
import { forfeitSeries } from "./api.ts";
import { withSession } from "./gate.ts";
import type { LiveGame } from "./liveGame.ts";

/** Before it says the game is still on. */
export const ABANDON_TIMEOUT_MS = 10_000;

/** R5381000: the two reasons this module composes itself; the banner names them, in the player's language. */
export const ABANDON_REFUSED_REASON = "The server did not let this tab into the match.";
export const ABANDON_TIMEOUT_REASON = "The server did not end the match in time.";

export type AbandonableGame = LiveGame & { kind: "match" | "series" };

export function canAbandon(game: LiveGame): game is AbandonableGame {
  return game.kind === "match" || game.kind === "series";
}

/** Test seams for the match's socket. */
export type AbandonSeams = { socketFactory?: SocketFactory; timers?: Timers };

/** `"voided"`: the game never counted (R679), and a Conquest series starts it again under the same id. */
export type AbandonOutcome = "voided" | void;

/** R5381000: over a socket of its own; rejects on refusal, an error, or no end within `ABANDON_TIMEOUT_MS`. */
export function concedeMatch(matchId: string, token: string, seams: AbandonSeams = {}): Promise<AbandonOutcome> {
  const timers = seams.timers ?? defaultTimers;
  const client = createMatchClient({
    matchId,
    token,
    timers,
    ...(seams.socketFactory === undefined ? {} : { socketFactory: seams.socketFactory }),
  });
  return new Promise<AbandonOutcome>((resolve, reject) => {
    let sent = false;
    let settled = false;
    let unsubscribe = (): void => undefined;
    const finish = (failure: string | null): void => {
      if (settled) return;
      settled = true;
      timers.clearTimeout(timer);
      unsubscribe();
      const voided = client.snapshot().view?.result?.reason === "voided";
      client.close();
      if (failure === null) resolve(voided ? "voided" : undefined);
      else reject(new Error(failure));
    };
    const check = (): void => {
      const { connection, view, legal, legalSource, error, errorCode } = client.snapshot();
      // A voided or finished match closes its socket (R679, R3694000): there is nothing left to abandon.
      if ((view !== null && view.result !== null) || connection === "closed") {
        finish(null);
      } else if (connection === "refused" || connection === "elsewhere") {
        finish(ABANDON_REFUSED_REASON);
      } else if (sent && error !== null && errorCode !== "transport") {
        // The server refused the concede. A dropped socket is not an answer: the client reconnects.
        finish(error);
      } else if (!sent && legalSource === "view" && legal.some((body) => body.type === "concede")) {
        sent = true;
        client.send({ type: "concede" });
      }
    };
    const timer = timers.setTimeout(() => {
      finish(ABANDON_TIMEOUT_REASON);
    }, ABANDON_TIMEOUT_MS);
    unsubscribe = client.subscribe(check);
    client.connect();
    check();
  });
}

/** R5381000 */
export async function abandonLiveGame(game: AbandonableGame, seams: AbandonSeams = {}): Promise<AbandonOutcome> {
  if (game.kind === "series") {
    await withSession((token) => forfeitSeries(token, game.id));
    return undefined;
  }
  return withSession((token) => concedeMatch(game.id, token, seams));
}
