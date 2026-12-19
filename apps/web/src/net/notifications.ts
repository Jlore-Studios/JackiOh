// The notification feed's routes (R4039000). The server writes the rows; the client only lists them and
// never decides which exist (rule 7).

import { sessionRequest } from "./gate.ts";
import type { PlayerRef } from "./social.ts";
import type { BotStanding } from "../wire/generated/BotStanding.ts";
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
  | "replayShared"
  | "botStanding";

const FEED_KINDS: readonly FeedKind[] = [
  "dailyMove",
  "dailyEnded",
  "dailyChallenge",
  "dailyAnswered",
  "friendRequest",
  "friendAccepted",
  "lobbyInvite",
  "replayShared",
  "botStanding",
];

/**
 * `subject`: the game, challenge, request, lobby code, replay's match or bot token the kind is about. `payload`:
 * `dailyEnded` `{outcome, reason}`, `dailyAnswered` `{answer, matchId?}`, `dailyChallenge` `{mode, perMoveDays}`,
 * `lobbyInvite` `{format}`, `botStanding` `{tokenId, tokenName, standing, reasons}` (no actor: the server judged it,
 * #7860), else `{}`.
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

/** Every standing a token may hold (#7860), the generated `BotStanding`'s values. */
const BOT_STANDINGS: readonly BotStanding[] = ["probation", "good", "watch", "throttled", "suspended", "disabled"];

/** What a `botStanding` row's payload says the client can show; a field it cannot read is null. */
export type BotStandingNews = { tokenName: string | null; standing: BotStanding | null };

export function botStandingNews(payload: Record<string, unknown>): BotStandingNews {
  const { tokenName, standing } = payload;
  return {
    tokenName: typeof tokenName === "string" && tokenName.trim() !== "" ? tokenName : null,
    standing: typeof standing === "string" ? (BOT_STANDINGS.find((each) => each === standing) ?? null) : null,
  };
}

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

/** Rows the client cannot read are left out. */
export async function getNotifications(before?: number): Promise<NotificationsPage> {
  const query = before === undefined ? "" : `?${new URLSearchParams({ before: String(before) }).toString()}`;
  const answer = await sessionRequest<Partial<NotificationsPage>>(`/api/notifications${query}`);
  return {
    notifications: Array.isArray(answer.notifications) ? answer.notifications.filter(isFeedNotification) : [],
    nextBefore: typeof answer.nextBefore === "number" ? answer.nextBefore : null,
    unread: typeof answer.unread === "number" ? answer.unread : 0,
  };
}

/** Up to `upTo` inclusive, or all; answers how many stay unread. */
export function markNotificationsRead(upTo?: number): Promise<{ unread: number }> {
  return sessionRequest<{ unread: number }>("/api/notifications/read", { method: "POST", body: upTo === undefined ? {} : { upTo } });
}
