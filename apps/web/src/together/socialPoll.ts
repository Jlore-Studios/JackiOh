// What a signed-in tab reads of the social layer on every screen, read once for all of them (#1831):
// the open challenges and the unread counts, both every `SOCIAL_POLL_MS`, in one `GET /api/social`
// (R3210000). The shell's toast and Play
// together poll (`useSocialPoll`); the Friends button's badge only reads what they published
// (`useSocialReads`). Nothing here is a rule (CLAUDE.md rule 7): a list is the server's answer, and a
// session it refuses outright is not asked again until the tab holds another one. R3205000: the poll
// sends nothing while the tab is hidden and reads once when it shows again, unless a challenge of the
// player's own is open or just sent: that room expires, and the follow that takes the challenger to
// the board rides this poll (`ChallengeToast.tsx`, `follow.ts`).
// R3214000: the poll also holds the tab's social socket (`socialSocket.ts`). While it is live (its first
// `social` frame came) the server pushes the same read whenever it changes, and the poll sends nothing
// but while a challenge of the player's own is open or just sent (R4984001: the follow rides the poll);
// it reads at once when the socket drops and goes on at its pace until another is live. The socket's
// `chat` and `friends` pushes go to their listeners (`onChatPush`, `onFriendsPush`): an open chat and an
// open friends list read again; its `lobby` and `lobbyInvite` pushes go to `onLobbyPush` and
// `onLobbyInvitePush` (R3730000, R3730005): an open lobby reads again, and an invite shows a toast.
// A `lobbyInviteGone` push (R5476000) drops a held invite whose lobby closed or started.
// R3576000: a tab hidden for `HIDDEN_QUIET_MS` closes its socket, so the server can sleep, and the poll
// takes over as for any drop (paused while hidden, R3205000); it opens again when the tab shows.
// R4039000: the read also counts the notification feed's unread rows (`notificationsUnread`), and the socket's
// `notification` push, a row the server just wrote, goes to `onNotificationPush`'s listeners (R4039001: the
// inbox's Recent section, the toast and the desktop notification). A `notificationGone` push (R5535000), a
// friend request or daily challenge its sender took back, goes to `onNotificationGonePush`'s listeners: the
// toast drops it.
// R5659000: `notificationAnswered` reaches the same listeners when the player answers one in this tab, and sends nothing.
// R6063304: `socialLive` and `onSocialLive` tell a send that must never wake the server (a dungeon run's upload)
// whether the socket is live now and when it turns live.

import { useEffect, useSyncExternalStore } from "react";

import { dailyWaitingOf } from "../daily/order.ts";
import { tabIdle } from "../game/idle.ts";
import { pollWhileVisible, quietWhileAway } from "../game/net.ts";
import { readSession } from "../net/session.ts";
import type { FeedNotification } from "../net/notifications.ts";
import { getSocial, type Challenge, type PlayerRef, type SocialRead } from "../net/social.ts";
import { HIDDEN_QUIET_MS, SOCIAL_POLL_MS } from "./config.ts";
import { followingChallenge } from "./follow.ts";
import { isRefusedSession, unreadCountsOf } from "./session.ts";
import {
  openSocialSocket,
  socialSocketFactory,
  type LobbyFormat,
  type NotificationGoneKind,
  type SocialPush,
  type SocialSocket,
} from "./socialSocket.ts";
import { isQueueMode } from "../net/api.ts";

export type SocialReads = {
  readonly incoming: readonly Challenge[];
  /** Challenges this account sent that are still open. */
  readonly outgoing: readonly Challenge[];
  /** How many reads of the challenges have been answered: the shell's follow acts once per read. */
  readonly challengeReads: number;
  readonly unread: Readonly<Record<string, number>>;
  /** Incoming friend requests, as the friends list was last read. */
  readonly requests: number;
  /** The server refused the session outright: no signed-in social layer to show. */
  readonly refused: boolean;
  /** R3214000: the tab's social socket is live, so the server pushes these reads and no poll is sent. */
  readonly live: boolean;
  /** #3727: how many daily games wait on the player (the Play screen's Daily games badge); 0 when unread. */
  readonly dailyWaiting: number;
  /** R4039000: how many rows of the notification feed are unread (the bell's dot); 0 until read. */
  readonly notificationsUnread: number;
};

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
});

let reads: SocialReads = EMPTY;
const listeners = new Set<() => void>();
/** Screens polling now: the interval runs while there is one. */
let pollers = 0;
let stopPolling: (() => void) | null = null;
/** Counts the times polling started over, so an answer to a read made before is dropped. */
let generation = 0;
let refusedToken: string | null = null;
/** R3214000: the tab's social socket, while a screen polls and the socket is on. */
let socket: SocialSocket | null = null;
/** R3576000: stops watching for the tab going quiet, while a screen polls. */
let stopQuiet: (() => void) | null = null;
const chatListeners = new Set<(friendId: string) => void>();
const friendsListeners = new Set<() => void>();
const lobbyListeners = new Set<(code: string) => void>();
const lobbyInviteListeners = new Set<(invite: LobbyInvite) => void>();
const lobbyInviteGoneListeners = new Set<(code: string) => void>();
const notificationListeners = new Set<(notification: FeedNotification) => void>();
const notificationGoneListeners = new Set<(kind: NotificationGoneKind, subject: string) => void>();
/** R6063304: called each time the socket turns live, for a send that waits for an awake server. */
const liveListeners = new Set<() => void>();

/** R3730005: a friend's invite into their private lobby, as the `lobbyInvite` frame carries it. */
export type LobbyInvite = { code: string; format: LobbyFormat; from: PlayerRef };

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

/** A read of the challenges and the unread counts, the poll's or the socket's: published as checked lists. */
function applySocial(answer: SocialRead): void {
  refusedToken = null;
  // Read as lists of challenges and counts whatever answered: the toast sits over every screen.
  publish({
    ...reads,
    incoming: Array.isArray(answer.incoming) ? answer.incoming.filter(isChallenge) : NO_CHALLENGES,
    outgoing: Array.isArray(answer.outgoing) ? answer.outgoing.filter(isChallenge) : NO_CHALLENGES,
    challengeReads: reads.challengeReads + 1,
    unread: unreadCountsOf(answer),
    refused: false,
    dailyWaiting: dailyWaitingOf(answer.dailyWaiting),
    notificationsUnread: dailyWaitingOf(answer.notificationsUnread),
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
    if (!reads.refused) publish({ ...reads, incoming: NO_CHALLENGES, outgoing: NO_CHALLENGES, unread: NO_UNREAD, refused: true, dailyWaiting: 0, notificationsUnread: 0 });
    return;
  }
  // R3214000: a socket that is down (never opened, refused for an older token) opens again with this
  // one, and one opened for a token the session no longer holds is replaced.
  socket?.retry();
  // The live socket pushes what this would read. R4984001: but while a challenge of the tab's own is
  // open or just sent, the poll reads at its pace all the same: the friend's join is one pushed read,
  // and the follow (`ChallengeToast.tsx`) asks for the game once a read.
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
      publish({ ...reads, incoming: NO_CHALLENGES, outgoing: NO_CHALLENGES, unread: NO_UNREAD, refused: true, dailyWaiting: 0, notificationsUnread: 0 });
    },
  );
}

/** The poll's own exception to R3205000: a challenge of the player's own is open or just sent. */
function keepPolling(): boolean {
  return reads.outgoing.length > 0 || followingChallenge();
}

/**
 * R3214000: the socket turned live or stopped being; down, the poll reads at once and goes on. R3205000:
 * a hidden tab's drop reads nothing (unless the poll would run hidden), since the poll reads when it shows;
 * R4691001: nor does an idle tab's, since the poll reads at its next input.
 */
function onLive(live: boolean): void {
  publish({ ...reads, live });
  if (live) for (const listener of [...liveListeners]) listener();
  if (!live && ((document.visibilityState !== "hidden" && !tabIdle()) || keepPolling())) tick();
}

function onPush(push: SocialPush): void {
  if (readSession() === null) return;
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

/**
 * R3576000: a tab hidden for `HIDDEN_QUIET_MS` lets its socket go, which is a drop to the poll (it runs
 * hidden only for a challenge of the player's own), and opens one again when it shows. R4691001: so does
 * a tab idle for `IDLE_QUIET_MS`, which opens one again at its next input.
 */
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

/** What the tab last read, with no reading of its own. */
export function useSocialReads(): SocialReads {
  return useSyncExternalStore(subscribe, snapshot, snapshot);
}

/** Any number of screens may call it; there is one poll, started by the first and stopped by the last. */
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

/**
 * R6063304: the tab's social socket is live now, so the server is awake: a send that must never wake it
 * (a dungeon run's upload) goes only while this holds.
 */
export function socialLive(): boolean {
  return reads.live;
}

/** R6063304: calls `listener` each time the tab's social socket turns live; returns its unsubscribe. */
export function onSocialLive(listener: () => void): () => void {
  liveListeners.add(listener);
  return () => {
    liveListeners.delete(listener);
  };
}

/** One of the player's own changes (a challenge answered, a chat read): the reads again at once, while polling. */
export function reloadSocial(): void {
  if (pollers > 0) tick();
}

/** R3214000: calls `listener` with the friend a pushed chat message came from or went to; returns its unsubscribe. */
export function onChatPush(listener: (friendId: string) => void): () => void {
  chatListeners.add(listener);
  return () => {
    chatListeners.delete(listener);
  };
}

/** R3214000: calls `listener` when the server says the friends list changed; returns its unsubscribe. */
export function onFriendsPush(listener: () => void): () => void {
  friendsListeners.add(listener);
  return () => {
    friendsListeners.delete(listener);
  };
}

/** R3730000: calls `listener` with the code of a private lobby the server says changed; returns its unsubscribe. */
export function onLobbyPush(listener: (code: string) => void): () => void {
  lobbyListeners.add(listener);
  return () => {
    lobbyListeners.delete(listener);
  };
}

/** R3730005: calls `listener` with each friend's lobby invite the socket carries; returns its unsubscribe. */
export function onLobbyInvitePush(listener: (invite: LobbyInvite) => void): () => void {
  lobbyInviteListeners.add(listener);
  return () => {
    lobbyInviteListeners.delete(listener);
  };
}

/** R5476000: calls `listener` with the code of each held lobby invite the socket says is gone; returns its unsubscribe. */
export function onLobbyInviteGonePush(listener: (code: string) => void): () => void {
  lobbyInviteGoneListeners.add(listener);
  return () => {
    lobbyInviteGoneListeners.delete(listener);
  };
}

/** R4039000: calls `listener` with each row the server writes to the account's notification feed; returns its unsubscribe. */
export function onNotificationPush(listener: (notification: FeedNotification) => void): () => void {
  notificationListeners.add(listener);
  return () => {
    notificationListeners.delete(listener);
  };
}

/** R5535000: calls `listener` with the kind and subject of each friend request or daily challenge its sender took back; returns its unsubscribe. */
export function onNotificationGonePush(listener: (kind: NotificationGoneKind, subject: string) => void): () => void {
  notificationGoneListeners.add(listener);
  return () => {
    notificationGoneListeners.delete(listener);
  };
}

/** R5659000: the player answered the friend request or daily challenge `subject` in this tab (accepted or declined): `onNotificationGonePush`'s listeners hear it as a take-back, so its toast goes. It sends nothing. */
export function notificationAnswered(kind: Extract<NotificationGoneKind, "friendRequest" | "dailyChallenge">, subject: string): void {
  for (const listener of [...notificationGoneListeners]) listener(kind, subject);
}

/** The friends list as a screen last read it: how many requests wait for the player. */
export function noteFriends(answer: { incoming?: unknown }): void {
  const requests = Array.isArray(answer.incoming) ? answer.incoming.length : 0;
  if (requests !== reads.requests) publish({ ...reads, requests });
}

export function friendsBadgeCount(shown: SocialReads): number {
  let count = shown.requests + shown.incoming.length;
  for (const unread of Object.values(shown.unread)) count += unread;
  return count;
}
