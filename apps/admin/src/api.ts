// The dashboard's one door onto the server (CLAUDE.md rule 7): same-origin `/api/...` with the bearer
// token, sending what the dev typed. The server decides; a refusal's `message` is shown verbatim.

import type {
  AdminMe,
  AuditResponse,
  AwakeReport,
  Bar,
  ClearPart,
  DailyRow,
  DuosLiveGame,
  DuosReplayPage,
  DuosSeat,
  Ladder,
  LeaderboardResponse,
  LiveGame,
  LiveReport,
  NewsPost,
  NewsResponse,
  PipelineResponse,
  PlayerMatchesResponse,
  PlayersResponse,
  QuestView,
  QuestsResponse,
  RatingResponse,
  ReplayPage,
  Seat,
  StatsDailyResponse,
  TrafficDays,
  TrafficNotConfigured,
  TrafficReport,
  TrafficZoneTagUnconfirmed,
  WalletResponse,
} from "./types.ts";
import { fetchWithTimeout } from "./fetchWithTimeout.ts";
import { API_REQUEST_TIMEOUT_SECONDS, MS_PER_SECOND, type SetName } from "./wire.ts";

/** `{ "error": { "code", "message" } }`, both verbatim. */
export class ApiError extends Error {
  readonly status: number;
  readonly code: string;

  constructor(status: number, code: string, message: string) {
    super(message);
    this.name = "ApiError";
    this.status = status;
    this.code = code;
  }
}

/** No answer, or none within the server's `API_REQUEST_TIMEOUT_SECONDS`. */
export const UNREACHABLE_MESSAGE = "Couldn't reach the server. Check your connection, then try again.";

export class ApiUnreachableError extends Error {
  constructor() {
    super(UNREACHABLE_MESSAGE);
    this.name = "ApiUnreachableError";
  }
}

/** The server's own message, or the unreachable one. */
export function messageOf(cause: unknown): string {
  return cause instanceof Error && cause.message.length > 0 ? cause.message : UNREACHABLE_MESSAGE;
}

function refusalOf(status: number, parsed: unknown): ApiError {
  const error = typeof parsed === "object" && parsed !== null ? (parsed as { error?: unknown }).error : undefined;
  if (typeof error === "object" && error !== null) {
    const { code, message } = error as { code?: unknown; message?: unknown };
    if (typeof code === "string" && typeof message === "string") return new ApiError(status, code, message);
  }
  return new ApiError(status, "internal", `The server answered ${String(status)}.`);
}

export type Method = "GET" | "POST" | "PUT" | "DELETE";

/** Throws on non-2xx, so no caller reads a status. */
export async function apiRequest<T>(path: string, token: string, method: Method = "GET", body?: unknown): Promise<T> {
  const headers: Record<string, string> = { authorization: `Bearer ${token}` };
  if (body !== undefined) headers["content-type"] = "application/json";

  let status: number;
  let text: string;
  try {
    ({ status, text } = await fetchWithTimeout(
      path,
      {
        method,
        headers,
        ...(body === undefined ? {} : { body: JSON.stringify(body) }),
      },
      API_REQUEST_TIMEOUT_SECONDS * MS_PER_SECOND,
      () => new ApiUnreachableError(),
    ));
  } catch {
    throw new ApiUnreachableError();
  }

  const parsed = parsedOrNull(text);
  if (status < 200 || status >= 300) throw refusalOf(status, parsed);
  return parsed as T;
}

/** Empty or malformed is `null`. */
export function parsedOrNull(text: string): unknown {
  if (text.length === 0) return null;
  try {
    return JSON.parse(text) as unknown;
  } catch {
    return null;
  }
}

/** Renewed first when about to expire. */
export type TokenSource = () => Promise<string>;

export function adminApi(token: TokenSource) {
  const call = async <T>(path: string, method: Method = "GET", body?: unknown): Promise<T> =>
    apiRequest<T>(path, await token(), method, body);
  return {
    me: () => call<AdminMe>("/api/admin/me"),
    // #6022: asking does not wake the server.
    awake: () => call<AwakeReport>("/api/admin/awake"),
    // #6028: the Worker's own answer, which wakes no container and is held ten minutes.
    pipeline: () => call<PipelineResponse>("/api/admin/pipeline"),
    // #6025: answered by this dashboard's own Worker, from Cloudflare's analytics; wakes no container.
    traffic: (days: TrafficDays) =>
      call<TrafficReport | TrafficNotConfigured | TrafficZoneTagUnconfirmed>(`/api/admin/traffic?days=${String(days)}`),
    rating: () => call<RatingResponse>("/api/admin/rating"),
    setRating: (ladder: Ladder, rating: number) => call<RatingResponse>("/api/admin/rating", "PUT", { ladder, rating }),
    resetRating: (ladder: Ladder) => call<RatingResponse>("/api/admin/rating/reset", "POST", { ladder }),
    leaderboard: (ladder: Ladder) =>
      call<LeaderboardResponse>(`/api/admin/leaderboard?ladder=${encodeURIComponent(ladder)}`),
    news: () => call<NewsResponse>("/api/admin/news"),
    postNews: (title: string, summary: string) => call<{ post: NewsPost }>("/api/admin/news", "POST", { title, summary }),
    takeDownNews: (id: string) => call<{ post: NewsPost }>(`/api/admin/news/${encodeURIComponent(id)}`, "DELETE"),
    audit: (query?: { beforeId?: number; profileId?: string; route?: string; since?: number; until?: number }) => {
      const params = new URLSearchParams();
      if (query?.beforeId !== undefined) params.set("before_id", String(query.beforeId));
      if (query?.profileId !== undefined && query.profileId !== "") params.set("profile_id", query.profileId);
      if (query?.route !== undefined && query.route !== "") params.set("route", query.route);
      if (query?.since !== undefined) params.set("since", String(query.since));
      if (query?.until !== undefined) params.set("until", String(query.until));
      const text = params.toString();
      return call<AuditResponse>(text === "" ? "/api/admin/audit" : `/api/admin/audit?${text}`);
    },
    // R6080000: each answered lookup writes an audit row, so only a dev's own click sends one.
    players: (name: string) => call<PlayersResponse>(`/api/admin/players?${new URLSearchParams({ name }).toString()}`),
    playerMatches: (profileId: string, before?: string) => {
      const path = `/api/admin/players/${encodeURIComponent(profileId)}/matches`;
      return call<PlayerMatchesResponse>(
        before === undefined ? path : `${path}?${new URLSearchParams({ before }).toString()}`,
      );
    },
    // R6023000: wakes the server, so the Live tab asks `awake` first.
    live: () => call<LiveReport>("/api/admin/live"),
    // R6024000: a live seat's view, a replay page; R7676000, R7676001: the co-op pair.
    liveMatch: (matchId: string, seat: Seat) =>
      call<LiveGame>(`/api/admin/matches/${encodeURIComponent(matchId)}?seat=${seat}`),
    replay: (matchId: string, seat: Seat, from: number) =>
      call<ReplayPage>(`/api/admin/replays/${encodeURIComponent(matchId)}?seat=${seat}&from=${String(from)}`),
    liveDuosMatch: (matchId: string, seat: DuosSeat) =>
      call<DuosLiveGame>(`/api/admin/duos/matches/${encodeURIComponent(matchId)}?seat=${seat}`),
    duosReplay: (matchId: string, seat: DuosSeat, from: number) =>
      call<DuosReplayPage>(
        `/api/admin/duos/replays/${encodeURIComponent(matchId)}?seat=${seat}&from=${String(from)}`,
      ),
    // R6026000.
    statsDaily: (days?: number) =>
      call<StatsDailyResponse>(
        days === undefined ? "/api/admin/stats/daily" : `/api/admin/stats/daily?days=${String(days)}`,
      ),
    rebuildDay: (day: string) => call<{ row: DailyRow }>("/api/admin/stats/daily/rebuild", "POST", { day }),

    // SPEC §14.10, R1300000: apps/web/src/net/api.ts's bodies exactly.
    wallet: () => call<WalletResponse>("/api/wallet"),
    quests: () => call<QuestsResponse>("/api/quests"),
    giveXp: (setId: SetName, xp: number) => call<{ track: unknown }>("/api/dev/xp", "POST", { setId, xp }),
    giveJlore: (jlore: number) => call<{ jlore: number }>("/api/dev/jlore", "POST", { jlore }),
    fill: () => call<{ cards: number; cosmetics: number }>("/api/dev/fill", "POST", {}),
    unlockCosmetics: () => call<{ cosmetics: number }>("/api/dev/cosmetics", "POST", {}),
    clear: (part: ClearPart) => call<{ written: number }>(`/api/dev/clear/${part}`, "POST", {}),
    fillBar: (bar: Bar) => call<{ written: number }>(`/api/dev/bar/${bar}`, "POST", {}),
    giveQuest: () => call<{ quest: QuestView }>("/api/dev/quests", "POST", {}),
    completeQuest: (questId: string) =>
      call<{ completed: string; jlore: number; xp: number }>(
        `/api/dev/quests/${encodeURIComponent(questId)}/complete`,
        "POST",
        {},
      ),
  };
}

export type AdminApi = ReturnType<typeof adminApi>;
