// R6027000: a finished Dungeon run or Infinite Assault attempt tells the server it finished, so the dev
// dashboard can count them (#6027). One request, `POST /api/runs/finished`: the mode, the floor reached,
// won or lost and the catalog version. No deck, no seed, no time, and the server keeps no account with it.
//
// Sent only by a signed-in tab whose social socket is live (`socialSocketLive`): then the server is awake
// for this tab already, so the count never wakes a sleeping container. A run finished signed out, offline,
// or while the socket is down sends nothing and is never counted later; the dashboard reads the counts as a
// floor. Nothing waits on the answer and nothing shows a failure: the count is the server's, not the
// player's (CLAUDE.md rule 7).

import { socialSocketLive } from "../together/socialPoll.ts";
import { catalogVersion } from "../wasm/index.ts";
import { apiRequest } from "./api.ts";
import { readSession } from "./session.ts";

/** Must match `crates/server/src/runs.rs`'s route. */
export const RUN_FINISHED_PATH = "/api/runs/finished";

/** The two modes the server counts (`RunMode` in `crates/server/src/runs.rs`). */
export type RunCountMode = "dungeon" | "assault";

export type FinishedRun = {
  mode: RunCountMode;
  /** The Dungeon's map row from 1 (0 before the first step), or the Assault's level. */
  floor: number;
  won: boolean;
};

/** Sends the one count, or nothing; never throws and never rejects. */
export function reportFinishedRun(run: FinishedRun): void {
  try {
    const token = readSession()?.accessToken ?? null;
    if (token === null || !socialSocketLive()) return;
    const body = { mode: run.mode, floor: run.floor, won: run.won, catalog: catalogVersion() };
    apiRequest<null>(RUN_FINISHED_PATH, { method: "POST", token, body }).catch(() => undefined);
  } catch {
    // The count is best effort: a run that cannot be counted is a run the floor leaves out.
  }
}
