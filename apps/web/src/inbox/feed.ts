// The inbox's Recent section (R4039001): the notification feed the server keeps for the player (R4039000), read
// a page at a time. Opening the panel reads the newest page and marks every row up to the newest shown as read
// (the rows keep their dots until the next read), which the bell's dot follows through the social read. A read
// that fails keeps the rows before it. The newest page's failure and an older page's are held apart, as each is
// retried by its own read, and an older page's wait is held while it is out. The rows are another account's once
// the session changes hands, so they go before that account's are read, as `store.ts`'s lists do.
//
// `feedLine` and `feedPath` say a row in words and where its Open goes; nothing here decides what happened
// (rule 7): a row is the server's, and the screen it opens reads its own state.

import { useSyncExternalStore } from "react";

import { tokenClaim } from "../auth/claims.ts";
import { alike, t } from "../i18n/i18n.ts";
import { attempt } from "../net/errors.ts";
import { readFailureOf, type ReadFailure } from "../net/gate.ts";
import { paths } from "../net/navigate.ts";
import { botApiLive } from "../bots/api.ts";
import { botStandingNews, getNotifications, markNotificationsRead, type FeedKind, type FeedNotification } from "../net/notifications.ts";
import { readSession } from "../net/session.ts";
import { friendsSectionPath, sharedWithMePath } from "../together/anchors.ts";
import { reloadSocial } from "../together/socialPoll.ts";

export type FeedReads = {
  readonly rows: readonly FeedNotification[];
  readonly nextBefore: number | null;
  /** Why the last read of the newest page failed. */
  readonly error: ReadFailure | null;
  readonly loaded: boolean;
  /** An older page is being read. */
  readonly olderBusy: boolean;
  /** Why the last read of an older page failed. */
  readonly olderError: ReadFailure | null;
};

const EMPTY: FeedReads = Object.freeze({ rows: Object.freeze([]), nextBefore: null, error: null, loaded: false, olderBusy: false, olderError: null });

let reads: FeedReads = EMPTY;
const listeners = new Set<() => void>();
let owner: string | null = null;
/** Counts the newest page's reads started and the clearings made, so an answer to an earlier one is dropped. */
let generation = 0;
/** Counts the older pages' reads started and the clearings made: only the latest may end the wait or join rows. */
let olderRead = 0;

function publish(next: FeedReads): void {
  if (next === reads) return;
  reads = next;
  for (const listener of [...listeners]) listener();
}

/** The session's account, after dropping another account's rows; null with no session. */
function account(): string | null {
  const token = readSession()?.accessToken ?? null;
  const who = token === null ? null : (tokenClaim(token, "sub") ?? token);
  if (who !== owner) {
    generation += 1;
    olderRead += 1;
    owner = who;
    publish(EMPTY);
  }
  return who;
}

/**
 * Reads the newest page. The rows older than it that a "Show older" read already holds stay under it, and an
 * older page's failure is cleared. When a row on it, or any row of the account's, is unread, every row up to its
 * newest is marked read, and the social read is asked again.
 */
export async function openFeed(): Promise<void> {
  if (account() === null) return;
  generation += 1;
  const started = generation;
  if (reads.olderError !== null) publish({ ...reads, olderError: null });
  const page = await attempt(() => getNotifications()).catch((cause: unknown) => {
    if (started === generation) publish({ ...reads, error: readFailureOf(cause) });
    return null;
  });
  if (page === null || started !== generation) return;
  const last = page.notifications.at(-1)?.id;
  // The held rows join the page only when the page reaches them: the newest held row overlaps the page.
  // Otherwise more than a page of news arrived while the panel was closed, and keeping the held rows
  // would leave a gap "Show older" skips and marks read unseen (R4039001).
  const newestHeld = reads.rows[0]?.id;
  const reaches = last !== undefined && newestHeld !== undefined && newestHeld >= last;
  const older = page.nextBefore === null || !reaches ? [] : reads.rows.filter((row) => row.id < last);
  const nextBefore = older.length > 0 ? reads.nextBefore : page.nextBefore;
  publish({
    ...reads,
    rows: [...page.notifications, ...older],
    nextBefore,
    error: null,
    loaded: true,
    // One that arrived while this read was out stays while the place it failed to read is still the next one.
    olderError: nextBefore === reads.nextBefore ? reads.olderError : null,
  });
  const newest = page.notifications[0];
  // R4039001: every row up to the newest is marked, an older unread one below a page the acts it is about
  // already read (R4233000) among them, so the page's own rows are not the only test.
  if (newest === undefined || (page.unread === 0 && page.notifications.every((row) => row.read))) return;
  // A mark that fails leaves them unread at the server, and the next opening marks them again.
  const marked = await attempt(() => markNotificationsRead(newest.id)).then(
    () => true,
    () => false,
  );
  if (marked) reloadSocial();
}

/** Reads the page before the rows held. An answer, or a failure, for a place the list has since left is dropped. */
export async function loadOlderFeed(): Promise<void> {
  if (account() === null) return;
  const before = reads.nextBefore;
  if (before === null || reads.olderBusy) return;
  olderRead += 1;
  const started = olderRead;
  publish({ ...reads, olderBusy: true, olderError: null });
  try {
    const page = await attempt(() => getNotifications(before));
    // Another account's: the wait ended when its rows went.
    if (started !== olderRead) return;
    // The rows it would go under were read again without it.
    if (reads.nextBefore !== before) {
      publish({ ...reads, olderBusy: false });
      return;
    }
    const oldest = reads.rows.at(-1)?.id ?? Number.POSITIVE_INFINITY;
    publish({ ...reads, rows: [...reads.rows, ...page.notifications.filter((row) => row.id < oldest)], nextBefore: page.nextBefore, olderBusy: false });
  } catch (cause) {
    if (started !== olderRead) return;
    publish({ ...reads, olderBusy: false, olderError: reads.nextBefore === before ? readFailureOf(cause) : null });
  }
}

export function resetFeedForTests(): void {
  generation += 1;
  olderRead += 1;
  owner = null;
  publish(EMPTY);
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

function snapshot(): FeedReads {
  return reads;
}

export function useFeed(): FeedReads {
  return useSyncExternalStore(subscribe, snapshot, snapshot);
}

/** R9144000: whether `row` is of `kind` and about `id`: its subject, but the game an accepted `dailyAnswered` names. */
export function feedIsAbout(row: FeedNotification, kind: FeedKind, id: string): boolean {
  return row.kind === kind && (kind === "dailyAnswered" ? row.payload.matchId : row.subject) === id;
}

/** R9144000: what a read of a daily game's board deals with, as the server marks them read (R4233000, R5638000). */
export const DAILY_BOARD_KINDS = ["dailyMove", "dailyEnded", "dailyAnswered"] as const;

export function isAboutDailyGame(row: FeedNotification, matchId: string): boolean {
  return DAILY_BOARD_KINDS.some((kind) => feedIsAbout(row, kind, matchId));
}

/** A row's sentence, `{name}` still in it, and the name to draw there; "Someone" reads in the sentence's language (R9596000). */
export function feedWords(row: FeedNotification): { text: string; name: string } {
  const text = feedSentence(row);
  if (row.actor !== null) return { text, name: row.actor.username };
  const [sentence = "", name = ""] = alike(text, t("Someone"));
  return { text: sentence, name };
}

/**
 * Whether a player did what the row says. A kind no player did (a bot token's standing, #7860, which the server
 * judged) has no `{name}` in its sentence, which reads as it is, never through `Named`.
 */
export function feedHasActor(row: FeedNotification): boolean {
  return row.kind !== "botStanding";
}

/** #7860: the token by the name its owner gave it, and its new standing; a payload it cannot read says less. */
function botStandingSentence(row: FeedNotification): string {
  const { tokenName, standing } = botStandingNews(row.payload);
  if (tokenName === null) return t("Your bot token's standing changed.");
  const token = { token: tokenName };
  switch (standing) {
    case "probation":
      return t("Your bot token “{token}” is now on probation.", token);
    case "good":
      return t("Your bot token “{token}” is now in good standing.", token);
    case "watch":
      return t("Your bot token “{token}” is now on watch.", token);
    case "throttled":
      return t("Your bot token “{token}” is now throttled.", token);
    case "suspended":
      return t("Your bot token “{token}” is now suspended.", token);
    case "disabled":
      return t("Your bot token “{token}” is now disabled.", token);
    case null:
      return t("Your bot token “{token}” changed standing.", token);
  }
}

/**
 * The row's sentence with `{name}` left in it, for `together/words.tsx`'s `Named` to draw the username (R1436);
 * a kind with no actor (`feedHasActor`) has its sentence complete.
 */
export function feedSentence(row: FeedNotification): string {
  const { payload } = row;
  switch (row.kind) {
    case "dailyMove":
      return t("Your move against {name}");
    case "dailyEnded": {
      const onTime = payload.reason === "disconnect";
      if (payload.outcome === "win") return onTime ? t("Your daily game with {name} ended: you won on time") : t("Your daily game with {name} ended: you won");
      if (payload.outcome === "loss") return onTime ? t("Your daily game with {name} ended: you lost on time") : t("Your daily game with {name} ended: you lost");
      if (payload.outcome === "draw") return t("Your daily game with {name} ended: it was a draw");
      return t("Your daily game with {name} ended");
    }
    case "dailyChallenge":
      return t("{name} challenged you to a daily game");
    case "dailyAnswered":
      return payload.answer === "accepted" ? t("{name} accepted your daily challenge") : t("{name} declined your daily challenge");
    case "friendRequest":
      return t("{name} sent you a friend request");
    case "friendAccepted":
      return t("{name} accepted your friend request");
    case "lobbyInvite":
      return t("{name} invited you to their lobby");
    case "replayShared":
      return t("{name} shared a replay with you");
    case "botStanding":
      return botStandingSentence(row);
  }
}

export function feedLine(row: FeedNotification): string {
  if (!feedHasActor(row)) return feedSentence(row);
  const { text, name } = feedWords(row);
  return text.split("{name}").join(name);
}

export function feedPath(row: FeedNotification): string | null {
  const { subject, payload } = row;
  switch (row.kind) {
    case "dailyMove":
    case "dailyEnded":
      return subject === null ? paths.daily : paths.dailyGame(subject);
    case "dailyAnswered":
      return payload.answer === "accepted" && typeof payload.matchId === "string" ? paths.dailyGame(payload.matchId) : paths.daily;
    case "dailyChallenge":
      return paths.daily;
    case "friendRequest":
      return friendsSectionPath("requests");
    case "friendAccepted":
      return friendsSectionPath("friends");
    case "lobbyInvite":
      return subject === null ? null : paths.lobby(subject);
    case "replayShared":
      return subject === null ? sharedWithMePath() : sharedWithMePath(subject);
    case "botStanding":
      // #7863: the bots page shows each token's standing, while the Bot API is live.
      return botApiLive ? paths.accountBots : null;
  }
}
