// The replay player's two sources (#511): a practice game via the worker (#509) and an online match via
// `GET /api/replays/:id` (#510). Only steps cross: no log, seed or state (rule 7). Each online page is asked
// through `withSession` (R194): a replay outlives its token, so no source holds one.

import type { PracticeHost } from "../practice/host.ts";
import type { PracticeReplaySummary } from "../practice/protocol.ts";
import { REPLAY_PAGE_STEPS } from "@jackioh/engine/config";

import { createLoadoutsHolder, type LoadoutsHolder } from "../cards/loadouts.ts";
import type { SeatPortraits } from "../game/contract.ts";
import { ApiRequestError, getReplaySteps } from "../net/api.ts";
import { withSession } from "../net/gate.ts";
import { parseAutomated, type AutomatedSeats } from "../bots/automated.ts";
import type { OnlineReplayListing } from "../net/api.ts";
import { REPLAY_OPEN_ATTEMPTS, REPLAY_OPEN_RETRY_MAX_MS, REPLAY_OPEN_RETRY_MS } from "./config.ts";
import { ReplayFailure, replayFailureOf, seatPortraitsOf } from "./source.ts";
import type { ReplaySource } from "./source.ts";

/** A practice worker's refusal (`replayAnswer` in `practice/driver.ts`): "… cannot be replayed: <reason>" is
 * unavailable, "no finished practice game N is kept on this device" expired, any other an `error`. */
export function practiceFailure(message: string): ReplayFailure {
  const refused = /cannot be replayed: (earlier_patch|rules_changed)$/u.exec(message);
  if (refused !== null) return new ReplayFailure(refused[1] === "earlier_patch" ? "earlier_patch" : "rules_changed", message);
  if (/^no finished practice game \d+ is kept on this device$/u.test(message)) return new ReplayFailure("expired", message);
  return new ReplayFailure("error", message);
}

export type PracticeReplayKept = Pick<PracticeReplaySummary, "game" | "steps"> & { portraits?: SeatPortraits | null };

/** A kept practice game; R3976000: it answers the portraits `listing` holds, untrusted, or null. */
export function practiceReplaySource(host: Pick<PracticeHost, "request">, listing: PracticeReplayKept): ReplaySource {
  const portraits = seatPortraitsOf(listing.portraits);
  return {
    total: listing.steps,
    async page(from, count) {
      const response = await host.request({ type: "replay", game: listing.game, from, count });
      if (response.type === "replay") return response.steps;
      if (response.type === "failed") throw practiceFailure(response.message);
      throw new ReplayFailure("error", `the practice worker answered ${response.type} to a replay request`);
    },
    portraits: () => portraits,
  };
}

/** A server's refusal: 410 `gone` is expired, 422 `replay_unavailable` carries part 1's reason in
 * `details.reason`, anything else is an `error`. */
export function onlineFailure(cause: unknown): ReplayFailure {
  if (cause instanceof ApiRequestError) {
    if (cause.code === "gone") return new ReplayFailure("expired", cause.message);
    if (cause.code === "replay_unavailable") {
      const reason = (cause.details as { reason?: unknown } | null | undefined)?.reason;
      if (reason === "earlier_patch" || reason === "rules_changed") return new ReplayFailure(reason, cause.message);
    }
  }
  return replayFailureOf(cause);
}

/** An online match by its listing, each page fetched as the account signed in at the time. */
export function onlineReplaySource(listing: Pick<OnlineReplayListing, "matchId" | "steps">): ReplaySource {
  return onlinePages(listing, createLoadoutsHolder(), { current: null }, { current: null });
}

/**
 * `onlineReplaySource`, merging each page's loadouts into `held` (R1834003) and keeping the first portraits
 * (R3976000): every page carries the same pair, and R7859002's `automated` mark the same way.
 */
function onlinePages(
  listing: Pick<OnlineReplayListing, "matchId" | "steps">,
  held: LoadoutsHolder,
  portraits: { current: SeatPortraits | null },
  marks: { current: AutomatedSeats | null },
): ReplaySource {
  return {
    total: listing.steps,
    async page(from, count) {
      let answer: Awaited<ReturnType<typeof getReplaySteps>>;
      try {
        answer = await withSession((token) => getReplaySteps(token, listing.matchId, from, count));
      } catch (cause) {
        throw onlineFailure(cause);
      }
      held.page(answer);
      portraits.current ??= seatPortraitsOf(answer.portraits);
      marks.current ??= parseAutomated(answer.automated);
      return answer.steps;
    },
    loadouts: held.current,
    portraits: () => portraits.current,
    automated: () => marks.current,
  };
}

/**
 * R768000: asks for a just-finished match's replay. A 409 (its result is still being written) is asked again,
 * `REPLAY_OPEN_ATTEMPTS` times in all, backing off (`replay/config.ts`). The last 409, and at once any other
 * failure, rejects as `onlineFailure`.
 */
export async function askUntilWritten<T>(
  ask: () => Promise<T>,
  wait: (ms: number) => Promise<void> = (ms) => new Promise((resolve) => setTimeout(resolve, ms)),
): Promise<T> {
  let pause = REPLAY_OPEN_RETRY_MS;
  for (let attempt = 1; ; attempt += 1) {
    try {
      return await ask();
    } catch (cause) {
      const finishing = cause instanceof ApiRequestError && cause.status === 409;
      if (!finishing || attempt >= REPLAY_OPEN_ATTEMPTS) throw onlineFailure(cause);
      await wait(pause);
      pause = Math.min(pause * 2, REPLAY_OPEN_RETRY_MAX_MS);
    }
  }
}

/**
 * R768000: a just-played match's replay, its first page fetched for its length and kept as step 0's page, asked
 * as `askUntilWritten`; it rejects with the first page's failure.
 */
export async function openOnlineMatchReplay(
  matchId: string,
  wait?: (ms: number) => Promise<void>,
): Promise<ReplaySource> {
  // The session is read inside each ask (R194): a token can be renewed while this waits.
  const first = await askUntilWritten(() => withSession((token) => getReplaySteps(token, matchId, 0, REPLAY_PAGE_STEPS)), wait);
  const held = createLoadoutsHolder();
  held.page(first);
  // R3976000: the first page's portraits, so the board draws them from step 0.
  const portraits = { current: seatPortraitsOf(first.portraits) };
  const marks = { current: parseAutomated(first.automated) };
  const later = onlinePages({ matchId, steps: first.total }, held, portraits, marks);
  return {
    total: first.total,
    page: (from, count) => (from === 0 ? Promise.resolve(first.steps.slice(0, count)) : later.page(from, count)),
    loadouts: held.current,
    portraits: () => portraits.current,
    automated: () => marks.current,
  };
}
