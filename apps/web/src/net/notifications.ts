// The notification feed's routes (R4039000). The server writes the rows; the client only lists them and
// never decides which exist (rule 7).

import { apiRequest, type RequestOptions } from "./api.ts";
import { withSession } from "./gate.ts";
import type { PlayerRef } from "./social.ts";
import { isRecord } from "../wire/json.ts";

/** As `notifications_kind_check` names it. */
export type FeedKind =
  | "dailyMove"
  | "dailyEnded"
  | "dailyChallenge"
  | "dailyAnswered"
  | "friendRequest"
  | "friendAccepted"
  | "lobbyInvite"
  | "replayShared";

const FEED_KINDS: readonly FeedKind[] = [
  "dailyMove",
  "dailyEnded",
  "dailyChallenge",
  "dailyAnswered",
  "friendRequest",
  "friendAccepted",
  "lobbyInvite",
  "replayShared",
];

/**
 * `subject`: the game, challenge, request, lobby code or replay's match the kind is about. `payload`:
 * `dailyEnded` `{outcome, reason}`, `dailyAnswered` `{answer, matchId?}`, `dailyChallenge` `{mode, perMoveDays}`,
 * `lobbyInvite` `{format}`, else `{}`.
 */
export type FeedNotification = {
  id: number;
  kind: FeedKind;
  /** Who did it; null when the server no longer knows them. */
  actor: PlayerRef | null;
  subject: string | null;
  payload: Record<string, unknown>;
  /** Epoch ms the server wrote it. */
  createdAt: number;
  read: boolean;
};

/** `GET /api/notifications`, newest first; `nextBefore` null when none is left. */
export type NotificationsPage = { notifications: FeedNotification[]; nextBefore: number | null; unread: number };

function isFeedKind(value: unknown): value is FeedKind {
  return typeof value === "string" && (FEED_KINDS as readonly string[]).includes(value);
}

function isActor(value: unknown): value is PlayerRef | null {
  return value === null || (isRecord(value) && typeof value.profileId === "string" && typeof value.username === "string");
}

export function isFeedNotification(value: unknown): value is FeedNotification {
  if (!isRecord(value)) return false;
  const { id, kind, actor, subject, payload, createdAt, read } = value;
  return (
    typeof id === "number" &&
    Number.isInteger(id) &&
    isFeedKind(kind) &&
    isActor(actor) &&
    (subject === null || typeof subject === "string") &&
    isRecord(payload) &&
    typeof createdAt === "number" &&
    typeof read === "boolean"
  );
}

function feed<T>(path: string, options: Omit<RequestOptions, "token"> = {}): Promise<T> {
  return withSession((token) => apiRequest<T>(path, { ...options, token }));
}

/** Rows the client cannot read are left out. */
export async function getNotifications(before?: number): Promise<NotificationsPage> {
  const query = before === undefined ? "" : `?${new URLSearchParams({ before: String(before) }).toString()}`;
  const answer = await feed<Partial<NotificationsPage>>(`/api/notifications${query}`);
  return {
    notifications: Array.isArray(answer.notifications) ? answer.notifications.filter(isFeedNotification) : [],
    nextBefore: typeof answer.nextBefore === "number" ? answer.nextBefore : null,
    unread: typeof answer.unread === "number" ? answer.unread : 0,
  };
}

/** Up to `upTo` inclusive, or all; answers how many stay unread. */
export function markNotificationsRead(upTo?: number): Promise<{ unread: number }> {
  return feed<{ unread: number }>("/api/notifications/read", { method: "POST", body: upTo === undefined ? {} : { upTo } });
}
