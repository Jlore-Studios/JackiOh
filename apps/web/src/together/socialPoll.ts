// The social layer a signed-in tab reads once for every screen (#1831): challenges and unread counts, every
// `SOCIAL_POLL_MS`, in one `GET /api/social` (R3210000). Nothing here is a rule (rule 7); a session the server
// refuses is not asked again until the tab holds another.
// R3205000: a hidden tab sends nothing and reads once when it shows, unless a challenge of the player's own
// is open or just sent: that room expires, and the follow to the board rides this poll (`follow.ts`).
// R3214000: the poll also holds the social socket (`socialSocket.ts`). While it is live the server pushes
// the same read and the poll sends nothing but for that own challenge (R4984001); a drop reads at once.
// Other pushes go to their listeners: `chat`, `friends`, `lobby` and `lobbyInvite` (R3730000, R3730005),
// `lobbyInviteGone` (R5476000). R3576000: a tab hidden for `HIDDEN_QUIET_MS` closes its socket so the server
// can sleep. R4039000: the read counts unread notifications; a `notification` push goes to
// `onNotificationPush` (R4039001); `notificationGone` (R5535000), a take-back, goes to `onNotificationGonePush`
// to drop its toast. R5659000: `notificationAnswered` reaches those same listeners when the player answers in this tab,
// R9144000: or opens the daily game or shared replay.

import { useEffect, useSyncExternalStore } from "react";

import { dailyWaitingOf } from "../daily/order.ts";
import { tabIdle } from "../game/idle.ts";
import { pollWhileVisible, quietWhileAway } from "../game/net.ts";
import { noteWrite } from "../net/readCache.ts";
import { readSession } from "../net/session.ts";
import type { FeedKind, FeedNotification } from "../net/notifications.ts";
import { getSocial, type Challenge, type PlayerRef, type RushChallenge, type SocialRead, type SocialRush } from "../net/social.ts";
import { HIDDEN_QUIET_MS, SOCIAL_POLL_MS } from "./config.ts";
import { followingChallenge } from "./follow.ts";
import { isRefusedSession, unreadCountsOf } from "./session.ts";
import {
  openSocialSocket,
  socialSocketFactory,
  type InviteFormat,
  type NotificationGoneKind,
  type SocialPush,
  type SocialSocket,
} from "./socialSocket.ts";
import { isQueueMode } from "../net/api.ts";

export type SocialReads = {
  readonly incoming: readonly Challenge[];
  readonly outgoing: readonly Challenge[];
  /** How many reads of the challenges have been answered: the shell's follow acts once per read. */
  readonly challengeReads: number;
  readonly unread: Readonly<Record<string, number>>;
  readonly requests: number;
  readonly refused: boolean;
  /** R3214000: the socket is live, so the server pushes these reads and no poll is sent. */
  readonly live: boolean;
  /** #3727: daily games waiting on the player; 0 when unread. */
  readonly dailyWaiting: number;
  /** R4039000: unread notification rows (the bell's dot); 0 until read. */
  readonly notificationsUnread: number;
  /** R8359002: open challenges to a Rush battle, and the battle the player is in. */
  readonly rush: SocialRush;
};

const NO_RUSH: SocialRush = Object.freeze({ incoming: [], outgoing: [], battle: null });
const NO_CHALLENGES: readonly Challenge[] = Object.freeze([]);
const NO_UNREAD: Readonly<Record<string, number>> = Object.freeze({});

const EMPTY: SocialReads = Object.freeze({
  incoming: NO_CHALLENGES,
  outgoing: NO_CHALLENGES,
  challengeReads: 0,
  unread: NO_UNREAD,
  requests: 0,
  refused: false,
  live: false,
  dailyWaiting: 0,
  notificationsUnread: 0,
  rush: NO_RUSH,
});

let reads: SocialReads = EMPTY;
const listeners = new Set<() => void>();
let pollers = 0;
let stopPolling: (() => void) | null = null;
/** Bumped when polling starts over, so an older read's answer is dropped. */
let generation = 0;
let refusedToken: string | null = null;
/** R3214000 */
let socket: SocialSocket | null = null;
let stopQuiet: (() => void) | null = null;
const chatListeners = new Set<(friendId: string) => void>();
const friendsListeners = new Set<() => void>();
const lobbyListeners = new Set<(code: string) => void>();
const battlegroundsLobbyListeners = new Set<(code: string) => void>();
const lobbyInviteListeners = new Set<(invite: LobbyInvite) => void>();
const lobbyInviteGoneListeners = new Set<(code: string) => void>();
const notificationListeners = new Set<(notification: FeedNotification) => void>();
const notificationGoneListeners = new Set<(kind: NotificationAnsweredKind, id: string) => void>();

/** What a sender takes back (R5535000), and the daily games' kinds, which only this tab deals with (R9144000). */
export type NotificationAnsweredKind = NotificationGoneKind | Extract<FeedKind, "dailyMove" | "dailyEnded" | "dailyAnswered">;

/** R3730005 */
export type LobbyInvite = { code: string; format: InviteFormat; from: PlayerRef };

function publish(next: SocialReads): void {
  if (next === reads) return;
  reads = next;
  for (const listener of listeners) listener();
}

/** A challenge as S7 shapes one, as far as the client reads it. */
function isChallenge(value: unknown): value is Challenge {
  if (typeof value !== "object" || value === null) return false;
  const { challengeId, roomCode, mode, from } = value as { challengeId?: unknown; roomCode?: unknown; mode?: unknown; from?: unknown };
  return (
    typeof challengeId === "string" &&
    typeof roomCode === "string" &&
    isQueueMode(mode) &&
    typeof from === "object" &&
    from !== null &&
    typeof (from as { username?: unknown }).username === "string"
  );
}

function isRushChallenge(value: unknown): value is RushChallenge {
  if (typeof value !== "object" || value === null) return false;
  const { challengeId, from, to } = value as { challengeId?: unknown; from?: unknown; to?: unknown };
  const named = (who: unknown): boolean => typeof who === "object" && who !== null && typeof (who as { username?: unknown }).username === "string";
  return typeof challengeId === "string" && named(from) && named(to);
}

function rushOf(value: unknown): SocialRush {
  if (typeof value !== "object" || value === null) return NO_RUSH;
  const { incoming, outgoing, battle } = value as { incoming?: unknown; outgoing?: unknown; battle?: unknown };
  return {
    incoming: Array.isArray(incoming) ? incoming.filter(isRushChallenge) : [],
    outgoing: Array.isArray(outgoing) ? outgoing.filter(isRushChallenge) : [],
    battle: typeof battle === "string" ? battle : null,
  };
}

function applySocial(answer: SocialRead): void {
  refusedToken = null;
  const dailyWaiting = dailyWaitingOf(answer.dailyWaiting);
  // R9213000: a changed count says the daily games changed, so a read already out may predate it (R6015000).
  if (reads.challengeReads > 0 && dailyWaiting !== reads.dailyWaiting) noteWrite();
  // Checked as lists whatever answered: the toast sits over every screen.
  publish({
    ...reads,
    incoming: Array.isArray(answer.incoming) ? answer.incoming.filter(isChallenge) : NO_CHALLENGES,
    outgoing: Array.isArray(answer.outgoing) ? answer.outgoing.filter(isChallenge) : NO_CHALLENGES,
    challengeReads: reads.challengeReads + 1,
    unread: unreadCountsOf(answer),
    refused: false,
    dailyWaiting,
    notificationsUnread: dailyWaitingOf(answer.notificationsUnread),
    rush: rushOf(answer.rush),
  });
}

function tick(): void {
  const token = readSession()?.accessToken ?? null;
  if (token === null) {
    // R3214000: the signed-out session's socket goes; with no token none opens.
    socket?.retry();
    refusedToken = null;
    publish(EMPTY);
    return;
  }
  if (token === refusedToken) {
    if (!reads.refused) publish({ ...reads, incoming: NO_CHALLENGES, outgoing: NO_CHALLENGES, unread: NO_UNREAD, refused: true, dailyWaiting: 0, notificationsUnread: 0, rush: NO_RUSH });
    return;
  }
  // R3214000: a down socket opens again with this token; one for an older token is replaced.
  socket?.retry();
  // R4984001: a live socket pushes this read, but the poll goes on while the player's own challenge is
  // open or just sent: the friend's join is one pushed read, and the follow asks for the game once a read.
  if (reads.live && !keepPolling()) return;
  const started = generation;
  getSocial().then(
    (answer) => {
      if (started !== generation || (reads.live && !keepPolling())) return;
      applySocial(answer);
    },
    (cause: unknown) => {
      if (started !== generation || !isRefusedSession(cause)) return;
      refusedToken = token;
      publish({ ...reads, incoming: NO_CHALLENGES, outgoing: NO_CHALLENGES, unread: NO_UNREAD, refused: true, dailyWaiting: 0, notificationsUnread: 0, rush: NO_RUSH });
    },
  );
}

/** The poll's exception to R3205000: a challenge of the player's own is open or just sent. */
function keepPolling(): boolean {
  return reads.outgoing.length > 0 || reads.rush.outgoing.length > 0 || followingChallenge();
}

/**
 * R3214000: the socket turned live or down; down, the poll reads at once. R3205000: a hidden tab's drop
 * reads nothing (unless the poll would run hidden), since the poll reads when it shows; R4691001: nor does
 * an idle tab's, since the poll reads at its next input.
 */
function onLive(live: boolean): void {
  publish({ ...reads, live });
  if (!live && ((document.visibilityState !== "hidden" && !tabIdle()) || keepPolling())) tick();
}

function onPush(push: SocialPush): void {
  if (readSession() === null) return;
  // R6015000: every frame but `social` says the server changed something, so its listeners read. A read
  // already out may predate the change, and a new one must not wait on it (R3206000), so move the write
  // count first. A `social` frame is the whole answer it stands for, and one comes as every socket opens,
  // beside the page's first reads, which it would keep from being kept.
  if (push.kind !== "social") noteWrite();
  switch (push.kind) {
    case "social":
      applySocial(push.read);
      return;
    case "chat":
      for (const listener of [...chatListeners]) listener(push.friendId);
      return;
    case "friends":
      for (const listener of [...friendsListeners]) listener();
      return;
    case "lobby":
      for (const listener of [...lobbyListeners]) listener(push.code);
      return;
    case "battlegroundsLobby":
      for (const listener of [...battlegroundsLobbyListeners]) listener(push.code);
      return;
    case "lobbyInvite":
      for (const listener of [...lobbyInviteListeners]) listener({ code: push.code, format: push.format, from: push.from });
      return;
    case "lobbyInviteGone":
      for (const listener of [...lobbyInviteGoneListeners]) listener(push.code);
      return;
    case "notification":
      for (const listener of [...notificationListeners]) listener(push.notification);
      return;
    case "notificationGone":
      for (const listener of [...notificationGoneListeners]) listener(push.notificationKind, push.subject);
      return;
  }
}

function openSocket(): void {
  const factory = socialSocketFactory();
  if (factory === null || socket !== null) return;
  socket = openSocialSocket({ token: () => readSession()?.accessToken ?? null, socketFactory: factory, onLive, onPush });
}

/** R3576000: a tab hidden for `HIDDEN_QUIET_MS`, R4691001: or idle for `IDLE_QUIET_MS`, drops its socket to the poll. */
function onQuiet(quiet: boolean): void {
  if (!quiet) {
    openSocket();
    return;
  }
  const current = socket;
  socket = null;
  current?.close();
  if (reads.live) onLive(false);
}

function start(): void {
  openSocket();
  tick();
  stopPolling = pollWhileVisible(tick, SOCIAL_POLL_MS, keepPolling);
  stopQuiet = quietWhileAway(onQuiet, HIDDEN_QUIET_MS);
}

function stop(): void {
  socket?.close();
  socket = null;
  stopPolling?.();
  stopPolling = null;
  stopQuiet?.();
  stopQuiet = null;
  generation += 1;
  refusedToken = null;
  publish(EMPTY);
}

function subscribe(listener: () => void): () => void {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}

function snapshot(): SocialReads {
  return reads;
}

/** R6027000: whether the social socket is live, so the server is awake for this tab. */
export function socialSocketLive(): boolean {
  return reads.live;
}

/** R9213000 */
export function socialDailyWaiting(): number {
  return reads.dailyWaiting;
}

/** What the tab last read, with no reading of its own. */
export function useSocialReads(): SocialReads {
  return useSyncExternalStore(subscribe, snapshot, snapshot);
}

export function useSocialPoll(): SocialReads {
  useEffect(() => {
    pollers += 1;
    if (pollers === 1) start();
    return () => {
      pollers -= 1;
      if (pollers === 0) stop();
    };
  }, []);
  return useSocialReads();
}

/** The player's own change: read again at once, while polling. */
export function reloadSocial(): void {
  if (pollers > 0) tick();
}

/** R3214000: the friend of each pushed chat message. */
export function onChatPush(listener: (friendId: string) => void): () => void {
  chatListeners.add(listener);
  return () => {
    chatListeners.delete(listener);
  };
}

/** R3214000 */
export function onFriendsPush(listener: () => void): () => void {
  friendsListeners.add(listener);
  return () => {
    friendsListeners.delete(listener);
  };
}

/** R3730000 */
export function onLobbyPush(listener: (code: string) => void): () => void {
  lobbyListeners.add(listener);
  return () => {
    lobbyListeners.delete(listener);
  };
}

/** R9258000 */
export function onBattlegroundsLobbyPush(listener: (code: string) => void): () => void {
  battlegroundsLobbyListeners.add(listener);
  return () => {
    battlegroundsLobbyListeners.delete(listener);
  };
}

/** R3730005 */
export function onLobbyInvitePush(listener: (invite: LobbyInvite) => void): () => void {
  lobbyInviteListeners.add(listener);
  return () => {
    lobbyInviteListeners.delete(listener);
  };
}

/** R5476000 */
export function onLobbyInviteGonePush(listener: (code: string) => void): () => void {
  lobbyInviteGoneListeners.add(listener);
  return () => {
    lobbyInviteGoneListeners.delete(listener);
  };
}

/** R4039000 */
export function onNotificationPush(listener: (notification: FeedNotification) => void): () => void {
  notificationListeners.add(listener);
  return () => {
    notificationListeners.delete(listener);
  };
}

/** R5535000: each friend request or daily challenge its sender took back. */
export function onNotificationGonePush(listener: (kind: NotificationAnsweredKind, id: string) => void): () => void {
  notificationGoneListeners.add(listener);
  return () => {
    notificationGoneListeners.delete(listener);
  };
}

/**
 * R5659000, R9144000: the player answered or opened what `id` names in this tab; `onNotificationGonePush` hears it as a
 * take-back. `id` is the row's subject, but the game's for `dailyAnswered`. Sends nothing.
 */
export function notificationAnswered(kind: NotificationAnsweredKind, id: string): void {
  for (const listener of [...notificationGoneListeners]) listener(kind, id);
}

export function noteFriends(answer: { incoming?: unknown }): void {
  const requests = Array.isArray(answer.incoming) ? answer.incoming.length : 0;
  if (requests !== reads.requests) publish({ ...reads, requests });
}

/**
 * R8361002: a battle screen read that the player's part in `battleId` is done, so the notice goes at once. The
 * server pushes its own read then (R8359002); this also serves a tab that polls.
 */
export function noteRushOver(battleId: string): void {
  if (reads.rush.battle === battleId) publish({ ...reads, rush: { ...reads.rush, battle: null } });
}

export function friendsBadgeCount(shown: SocialReads): number {
  let count = shown.requests + shown.incoming.length + shown.rush.incoming.length;
  for (const unread of Object.values(shown.unread)) count += unread;
  return count;
}
