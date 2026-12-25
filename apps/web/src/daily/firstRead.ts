// #8852: a daily board's first read, asked for as the board's gate mounts. The board itself draws only once the engine's
// module, the largest file the site sends, is in, so its read used to wait for that download; now both are out together.
// R9144000: a push about the game before the board takes the read drops it, since it may predate the move.

import { getDailyGame, type DailyExpiredGame, type DailyGame } from "../net/daily.ts";
import { sessionNearExpiry } from "../net/auth.ts";
import { isAboutDailyGame } from "../inbox/feed.ts";
import { dailyIdOf } from "../net/navigate.ts";
import { readSession } from "../net/session.ts";
import { onNotificationPush } from "../together/socialPoll.ts";
import { DAILY_REREAD_MS } from "./config.ts";

type Answer = Promise<DailyGame | DailyExpiredGame>;

let begun: { matchId: string; token: string; at: number; answer: Answer } | null = null;
let stopWatching: (() => void) | null = null;

/** Starts the read of the daily game `path` names, if it names one; the board takes it with `firstRead`. */
export function startFirstRead(path: string): void {
  const matchId = dailyIdOf(path);
  const session = readSession();
  // A session due a renewal is the account read's to renew (R194), so the board's read waits for it.
  if (matchId === null || session === null || sessionNearExpiry(session, Date.now())) return;
  const answer = getDailyGame(matchId);
  // A failure is the board's to show, once it asks for itself.
  answer.catch(() => undefined);
  dropFirstRead();
  begun = { matchId, token: session.accessToken, at: Date.now(), answer };
  stopWatching = onNotificationPush((row) => {
    if (isAboutDailyGame(row, matchId)) dropFirstRead();
  });
}

/**
 * The board's first read: the one its gate began, once, or a read of its own when there is none, it failed, the session
 * changed since, or it is older than the board ever lets a read stand (R3840000).
 */
export function firstRead(matchId: string): Answer {
  const held = begun;
  dropFirstRead();
  if (held === null || held.matchId !== matchId || held.token !== readSession()?.accessToken || Date.now() - held.at > DAILY_REREAD_MS) {
    return getDailyGame(matchId);
  }
  return held.answer.catch(() => getDailyGame(matchId));
}

/** The board has read for itself: a read its gate began after that is not handed to a later board. */
export function dropFirstRead(): void {
  begun = null;
  stopWatching?.();
  stopWatching = null;
}
