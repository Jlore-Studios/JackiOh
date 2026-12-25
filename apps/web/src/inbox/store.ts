// What the inbox reads beside the social read (R3729002): the daily list, the friends list (its incoming
// requests) and the replays friends shared, read together by one `refreshInbox`, and the shared replays the
// player has seen listed. The live challenges are `together/socialPoll.ts`'s, the lobby invites `invites.ts`'s:
// this adds no server state and no route.
//
// A read that fails keeps the answer before it (an error never empties the inbox) and is marked failed until the
// next one answers (R5857000), so the panel can tell a list not read yet from one with nothing in it. A refresh
// within `INBOX_MIN_GAP_MS` of the last is skipped unless forced; the polls and a social read that lands ask
// unforced, the player's own changes force. R9213000: inside the gap, a `dailyWaiting` other than the one at the
// last send reads the daily list alone. The friends read goes through `noteFriends`, so the Friends badge
// counts the requests this read held, as a screen that read the list would (rule 7: the lists are the server's).

import { useEffect, useSyncExternalStore } from "react";

import { tokenClaim } from "../auth/claims.ts";
import { getDaily, type DailyList } from "../net/daily.ts";
import { attempt } from "../net/errors.ts";
import { readSession } from "../net/session.ts";
import { getFriends, getSharedReplays, type FriendsList, type SharedReplay } from "../net/social.ts";
import { readStoredJson, setStored } from "../net/storage.ts";
import { pollWhileVisible } from "../game/net.ts";
import { noteFriends, onFriendsPush, socialDailyWaiting } from "../together/socialPoll.ts";
import { INBOX_MIN_GAP_MS, INBOX_POLL_MS, INBOX_SEEN_KEY, INBOX_SEEN_MAX } from "./config.ts";
import { forgetInvites } from "./invites.ts";

export type InboxSource = "daily" | "friends" | "shared";

export const INBOX_SOURCES: readonly InboxSource[] = ["daily", "friends", "shared"];

export type InboxReads = {
  readonly daily: DailyList | null;
  readonly friends: FriendsList | null;
  readonly shared: readonly SharedReplay[] | null;
  /** R5857000: the lists whose last read failed; the next read that answers takes its list off. */
  readonly failed: ReadonlySet<InboxSource>;
  /** The keys of the shared replays the panel has listed (`markSeen`). */
  readonly seen: ReadonlySet<string>;
};

/** Anything but a list of text reads as none. */
function storedSeen(): string[] {
  return readStoredJson(
    INBOX_SEEN_KEY,
    (parsed) => {
      const list: unknown = parsed;
      return Array.isArray(list) ? list.filter((key): key is string => typeof key === "string") : [];
    },
    () => [],
  );
}

function freshReads(): InboxReads {
  return { daily: null, friends: null, shared: null, failed: new Set(), seen: new Set(storedSeen()) };
}

/**
 * R5857000: what the panel may say of the lists it has not got. `unchecked` are the lists never answered whose
 * read failed, in `INBOX_SOURCES`' order; `checking` is whether one never answered is still on its first read.
 * A list that answered once is neither, whatever its later reads do (R3729002 keeps it).
 */
export function inboxStatus(inbox: InboxReads): { checking: boolean; unchecked: InboxSource[] } {
  const unread = INBOX_SOURCES.filter((source) => inbox[source] === null);
  return {
    checking: unread.some((source) => !inbox.failed.has(source)),
    unchecked: unread.filter((source) => inbox.failed.has(source)),
  };
}

let reads: InboxReads = freshReads();
const listeners = new Set<() => void>();
let owner: string | null = null;
/** When the last refresh of all three started; unforced ones inside `INBOX_MIN_GAP_MS` of it are skipped. */
let lastAt = Number.NEGATIVE_INFINITY;
/** R9213000: the social read's `dailyWaiting` when the daily list was last asked for. */
let askedWaiting = 0;
/** Counts the refreshes started and the clearings made, so an answer to an older one is dropped. */
let generation = 0;
/** The same for the daily list, which is also read alone (R9213000). */
let dailyGeneration = 0;
/** Screens polling now: the interval and the push listener run while there is one. */
let pollers = 0;
let stopPolling: (() => void) | null = null;
let stopPushing: (() => void) | null = null;

function publish(next: InboxReads): void {
  if (next === reads) return;
  reads = next;
  for (const listener of listeners) listener();
}

export function clearInbox(): void {
  generation += 1;
  dailyGeneration += 1;
  owner = null;
  lastAt = Number.NEGATIVE_INFINITY;
  forgetInvites();
  if (reads.daily !== null || reads.friends !== null || reads.shared !== null || reads.failed.size > 0)
    publish({ ...reads, daily: null, friends: null, shared: null, failed: new Set() });
}

/** R9213000: reads the daily list alone, leaving `lastAt` to the reads of all three. */
async function refreshDaily(waiting: number): Promise<void> {
  askedWaiting = waiting;
  dailyGeneration += 1;
  const started = dailyGeneration;
  const [daily] = await Promise.allSettled([attempt(getDaily)]);
  if (started !== dailyGeneration) return;
  const failed = new Set(reads.failed);
  if (daily.status === "fulfilled") failed.delete("daily");
  else failed.add("daily");
  publish({ ...reads, daily: daily.status === "fulfilled" ? daily.value : reads.daily, failed });
}

/**
 * Reads the daily list, the friends list and the shared replays, each on its own: one that fails keeps what
 * it held. Resolves once all three have answered or failed. With no session it clears instead.
 */
export async function refreshInbox(force = false): Promise<void> {
  const token = readSession()?.accessToken ?? null;
  if (token === null) {
    clearInbox();
    return;
  }
  const account = tokenClaim(token, "sub") ?? token;
  if (owner !== null && owner !== account) clearInbox();
  owner = account;
  const now = Date.now();
  const waiting = socialDailyWaiting();
  if (!force && now - lastAt < INBOX_MIN_GAP_MS) {
    // Recorded as it is sent, so a list that fails is not asked for again until the count moves again.
    if (waiting !== askedWaiting) await refreshDaily(waiting);
    return;
  }
  lastAt = now;
  askedWaiting = waiting;
  generation += 1;
  dailyGeneration += 1;
  const started = generation;
  const dailyStarted = dailyGeneration;
  const [daily, friends, shared] = await Promise.allSettled([attempt(getDaily), attempt(getFriends), attempt(getSharedReplays)]);
  if (started !== generation) return;
  if (friends.status === "fulfilled") noteFriends(friends.value);
  const sharedList = shared.status === "fulfilled" && Array.isArray(shared.value.shared) ? shared.value.shared : null;
  // R9213000: a later read of the daily list alone owns its answer and its mark.
  const dailyLatest = dailyStarted === dailyGeneration;
  const answered: Record<InboxSource, boolean> = {
    daily: daily.status === "fulfilled",
    friends: friends.status === "fulfilled",
    shared: sharedList !== null,
  };
  publish({
    ...reads,
    daily: dailyLatest && daily.status === "fulfilled" ? daily.value : reads.daily,
    friends: friends.status === "fulfilled" ? friends.value : reads.friends,
    shared: sharedList ?? reads.shared,
    failed: new Set(INBOX_SOURCES.filter((source) => (source === "daily" && !dailyLatest ? reads.failed.has(source) : !answered[source]))),
  });
}

export function markSeen(keys: readonly string[]): void {
  const fresh = keys.filter((key) => !reads.seen.has(key));
  if (fresh.length === 0) return;
  const kept = [...storedSeen().filter((key) => !fresh.includes(key)), ...fresh].slice(-INBOX_SEEN_MAX);
  // Remembering what was seen is a convenience: a browser that refuses the write counts them again next time.
  setStored(INBOX_SEEN_KEY, JSON.stringify(kept));
  publish({ ...reads, seen: new Set(kept) });
}

export function resetInboxForTests(): void {
  generation += 1;
  dailyGeneration += 1;
  owner = null;
  lastAt = Number.NEGATIVE_INFINITY;
  forgetInvites();
  publish(freshReads());
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

function snapshot(): InboxReads {
  return reads;
}

export function useInboxReads(): InboxReads {
  return useSyncExternalStore(subscribe, snapshot, snapshot);
}

function startPolling(): void {
  stopPolling = pollWhileVisible(() => {
    void refreshInbox();
  }, INBOX_POLL_MS);
  // R3214000: the server says the friends list changed (a request came or went).
  stopPushing = onFriendsPush(() => {
    void refreshInbox(true);
  });
}

function stopPollingNow(): void {
  stopPolling?.();
  stopPolling = null;
  stopPushing?.();
  stopPushing = null;
}

/**
 * Keeps the inbox's lists read while `active` (the bell shown): on start, every `INBOX_POLL_MS` while the tab is
 * visible, when the friends list changes, and whenever a social read lands (`socialReads`, its count), which is
 * how a daily game passed to the player shows. Any number of bells may call it: one interval, started by the
 * first and stopped by the last. Turning inactive clears the inbox.
 */
export function useInboxPoll(active: boolean, socialReads: number): void {
  useEffect(() => {
    if (!active) {
      clearInbox();
      return undefined;
    }
    pollers += 1;
    if (pollers === 1) startPolling();
    return () => {
      pollers -= 1;
      if (pollers === 0) stopPollingNow();
    };
  }, [active]);

  useEffect(() => {
    if (active) void refreshInbox();
  }, [active, socialReads]);
}
