// Play together's REST surface (#936, S7). Rule 7: who may befriend, challenge, chat with or watch whom
// is the server's (B43–B53); screens show its refusals as they are. Every route is `AuthLevel::Active`:
// each reads the tab's session, renewing once on a 401 (R194).

import { apiRequest, type QueueMode, type SendOptions } from "./api.ts";
import { sessionRequest, withSession } from "./gate.ts";
import { cachedRead, keepRead, updateCachedRead } from "./readCache.ts";
import { readSession } from "./session.ts";
import type { BotBadge } from "../wire/generated/BotBadge.ts";
import type { ProfileFace } from "../wire/generated/ProfileFace.ts";

/** R1436 */
export type PlayerRef = { profileId: string; username: string };

/** B47; `watchable`: B50; `duos`: watched on the co-op board (R2881000); `battlegrounds`: watched on that mode's screens (R9939001). */
export type Friend = PlayerRef & {
  status: "offline" | "online" | "inMatch";
  matchId: string | null;
  watchable: boolean;
  duos?: boolean;
  battlegrounds?: boolean;
  since: string;
  /** R3732001: ISO-8601. */
  lastSeenAt?: string;
  /** R3732001: while watchable. */
  turn?: number;
  /** R3732001, R3730000 */
  lobbyCode?: string;
  /** R10039002: left out for the default. */
  face?: ProfileFace;
};

/** R3732000 */
export type RecentOpponent = PlayerRef & { playedAt: string };

export type FriendRequest = { requestId: string; from: PlayerRef; to: PlayerRef; createdAt: string };

export type Challenge = {
  challengeId: string;
  from: PlayerRef;
  to: PlayerRef;
  roomCode: string;
  mode: QueueMode;
  expiresAt: string;
  /** R7862008: a challenge one of `from`'s bot tokens made: the token's name and its owner's username. */
  fromBot?: BotBadge;
};

export type ChatMessage = { id: string; from: string; to: string; body: string; createdAt: string; read: boolean };

/** Newest last; `nextCursor` null when nothing older is left (R1384000). */
export type ChatPage = { messages: ChatMessage[]; nextCursor: string | null };

export type SharedReplay = { matchId: string; sharer: PlayerRef; createdAt: string; endedAt: string | null };

const part = encodeURIComponent;

// Friends and requests (B43–B45)

/** R2125000 */
export const FRIENDS_PATH = "/api/friends";

export type FriendsList = {
  friends: Friend[];
  incoming: FriendRequest[];
  outgoing: FriendRequest[];
  blocked: PlayerRef[];
};

/** R2125000 */
export function cachedFriends(): FriendsList | undefined {
  const session = readSession();
  return session === null ? undefined : cachedRead<FriendsList>(session.accessToken, FRIENDS_PATH);
}

/** `keep` false for the watch and the replay share, which are no menus. */
export function getFriends({ keep = true }: { keep?: boolean } = {}): Promise<FriendsList> {
  return withSession(async (token) => {
    const answer = await apiRequest<FriendsList>(FRIENDS_PATH, { token });
    if (keep) keepRead(token, FRIENDS_PATH, answer);
    return answer;
  });
}

/** 404 `not_found` for an unknown name and a blocked pair alike (B43). */
export function sendFriendRequest(username: string): Promise<{ requestId: string }> {
  return sessionRequest<{ requestId: string }>("/api/friends/requests", { method: "POST", body: { username } });
}

export function acceptFriendRequest(requestId: string): Promise<{ friend: Friend }> {
  return withSession(async (token) => {
    const answer = await apiRequest<{ friend: Friend }>(`/api/friends/requests/${part(requestId)}/accept`, {
      method: "POST",
      token,
    });
    // R2125000
    updateCachedRead<FriendsList>(token, FRIENDS_PATH, (before) => ({
      ...before,
      friends: before.friends.some((friend) => friend.profileId === answer.friend.profileId)
        ? before.friends.map((friend) => (friend.profileId === answer.friend.profileId ? answer.friend : friend))
        : [...before.friends, answer.friend],
      incoming: before.incoming.filter((request) => request.requestId !== requestId),
    }));
    return answer;
  });
}

export async function declineFriendRequest(requestId: string): Promise<void> {
  await sessionRequest<null>(`/api/friends/requests/${part(requestId)}/decline`, { method: "POST" });
}

export async function cancelFriendRequest(requestId: string): Promise<void> {
  await sessionRequest<null>(`/api/friends/requests/${part(requestId)}`, { method: "DELETE" });
}

export async function removeFriend(profileId: string, options: SendOptions = {}): Promise<void> {
  await withSession(async (token) => {
    await apiRequest<null>(`/api/friends/${part(profileId)}`, { method: "DELETE", ...options, token });
    updateCachedRead<FriendsList>(token, FRIENDS_PATH, (before) => ({
      ...before,
      friends: before.friends.filter((friend) => friend.profileId !== profileId),
    }));
    dropSharesFrom(token, profileId);
  });
}

// Blocks (B46)

/** Also ends the friendship and any request either way. */
export async function blockPlayer(profileId: string): Promise<void> {
  await withSession(async (token) => {
    await apiRequest<null>("/api/blocks", { method: "POST", body: { profileId }, token });
    dropSharesFrom(token, profileId);
  });
}

export async function unblockPlayer(profileId: string): Promise<void> {
  await sessionRequest<null>(`/api/blocks/${part(profileId)}`, { method: "DELETE" });
}

// Presence (B47)

/** After `PRESENCE_HEARTBEAT_MS` with no signed-in request (R3210000). */
export async function heartbeat(): Promise<void> {
  await sessionRequest<null>("/api/presence", { method: "POST" });
}

// The social poll (R3210000)

/** Challenges and unread counts in one read. #3727 `dailyWaiting`, R4039000 `notificationsUnread`: absent from an older server. */
export type SocialRead = {
  incoming: Challenge[];
  outgoing: Challenge[];
  unread: Record<string, number>;
  dailyWaiting?: number;
  notificationsUnread?: number;
  rush?: SocialRush;
};

/** A friend's challenge to a Rush battle (R8359002). */
export type RushChallenge = { challengeId: string; from: PlayerRef; to: PlayerRef; expiresAt: string };

/** `battle`: the id of the Rush battle the player is in. Absent from an older server. */
export type SocialRush = { incoming: RushChallenge[]; outgoing: RushChallenge[]; battle: string | null };

export function getSocial(): Promise<SocialRead> {
  return sessionRequest<SocialRead>("/api/social");
}

// Challenges (B48, B49)

/** `POST /api/rooms`'s body plus the friend. */
export function createChallenge(
  body: Record<string, unknown> & { friendId: string },
): Promise<{ challengeId: string; roomCode: string }> {
  return sessionRequest<{ challengeId: string; roomCode: string }>("/api/challenges", { method: "POST", body });
}

export async function declineChallenge(challengeId: string): Promise<void> {
  await sessionRequest<null>(`/api/challenges/${part(challengeId)}/decline`, { method: "POST" });
}

/** The server frees the room. */
export async function cancelChallenge(challengeId: string): Promise<void> {
  await sessionRequest<null>(`/api/challenges/${part(challengeId)}`, { method: "DELETE" });
}

// Challenges to a Rush battle (R8359002): no room and no deck, so accepting answers the battle.

export function createRushChallenge(friendId: string): Promise<{ challengeId: string; expiresAt: string }> {
  return sessionRequest<{ challengeId: string; expiresAt: string }>("/api/puzzles/battles/challenges", { method: "POST", body: { friendId } });
}

export function acceptRushChallenge(challengeId: string): Promise<{ battleId: string }> {
  return sessionRequest<{ battleId: string }>(`/api/puzzles/battles/challenges/${part(challengeId)}/accept`, { method: "POST" });
}

export async function declineRushChallenge(challengeId: string): Promise<void> {
  await sessionRequest<null>(`/api/puzzles/battles/challenges/${part(challengeId)}/decline`, { method: "POST" });
}

export async function cancelRushChallenge(challengeId: string): Promise<void> {
  await sessionRequest<null>(`/api/puzzles/battles/challenges/${part(challengeId)}`, { method: "DELETE" });
}

// Chat (B53)

/** `cursor` as answered, never built here; marks the page read. */
export function getChat(friendId: string, cursor?: string): Promise<ChatPage> {
  const query = cursor === undefined ? "" : `?${new URLSearchParams({ before: cursor }).toString()}`;
  return sessionRequest<ChatPage>(`/api/chat/${part(friendId)}${query}`);
}

/** `id` is the message's own UUID, the same on every try, so one the server stored is answered and not sent twice (R9566000). */
export function sendChat(friendId: string, body: string, id: string): Promise<{ message: ChatMessage }> {
  return sessionRequest<{ message: ChatMessage }>(`/api/chat/${part(friendId)}`, { method: "POST", body: { body, id } });
}

export async function reportMessage(messageId: string, reason: string): Promise<void> {
  await sessionRequest<null>(`/api/chat/messages/${part(messageId)}/report`, { method: "POST", body: { reason } });
}

// Shared replays (B52)

export async function shareReplay(matchId: string, friendId: string): Promise<void> {
  await sessionRequest<null>(`/api/replays/${part(matchId)}/shares`, { method: "POST", body: { friendId } });
}

export async function unshareReplay(matchId: string, friendId: string): Promise<void> {
  await sessionRequest<null>(`/api/replays/${part(matchId)}/shares/${part(friendId)}`, { method: "DELETE" });
}

/** R1435000 */
export function getReplayShares(matchId: string): Promise<{ friendIds: string[] }> {
  return sessionRequest<{ friendIds: string[] }>(`/api/replays/${part(matchId)}/shares`);
}

/** R3732000, R8805000: never a ranked queue opponent, nor anyone for a bot's game. */
export function getRecentOpponents(): Promise<{ recent: RecentOpponent[] }> {
  return sessionRequest<{ recent: RecentOpponent[] }>("/api/friends/recent");
}

/** R2125000 */
export const SHARED_REPLAYS_PATH = "/api/replays/shared";

type SharedList = { shared: SharedReplay[] };

/** R2125000 */
export function cachedSharedReplays(): SharedList | undefined {
  const session = readSession();
  return session === null ? undefined : cachedRead<SharedList>(session.accessToken, SHARED_REPLAYS_PATH);
}

export function getSharedReplays(): Promise<SharedList> {
  return withSession(async (token) => {
    const answer = await apiRequest<SharedList>(SHARED_REPLAYS_PATH, { token });
    keepRead(token, SHARED_REPLAYS_PATH, answer);
    return answer;
  });
}

/** A friendship's end deletes its shares on the server, so the kept list loses them too. */
function dropSharesFrom(token: string, profileId: string): void {
  updateCachedRead<SharedList>(token, SHARED_REPLAYS_PATH, (before) => ({
    shared: before.shared.filter((replay) => replay.sharer.profileId !== profileId),
  }));
}
