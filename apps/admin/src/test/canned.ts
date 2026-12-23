// The server's answers the dashboard's tests read: one dev account, its ratings, a leaderboard of people
// and bots, news posts (one taken down), an audit trail, a wallet and two held quests.

import type { Route } from "./fakes.ts";
import type {
  AdminMe,
  AuditResponse,
  AwakeReport,
  DuosLiveGame,
  DuosReplayPage,
  DuosSeat,
  DuosView,
  LeaderboardResponse,
  LiveGame,
  LiveReport,
  ModerationResponse,
  NewsResponse,
  PipelineResponse,
  QuestsResponse,
  RatingResponse,
  ReplayPage,
  Seat,
  SeatView,
  StatsDailyResponse,
  TrafficReport,
  TrafficZoneTagUnconfirmed,
  WalletResponse,
} from "../types.ts";

export const AT = Date.UTC(2026, 10, 1, 9, 30);

export const ME: AdminMe = { profileId: "p-dev", username: "devname", strict: true, secondFactor: true };

export const RATING: RatingResponse = {
  ladders: [
    {
      ladder: "constructed",
      rating: 1800,
      deviation: 50.123,
      volatility: 0.0599987,
      handSet: true,
      earned: { rating: 1523.456, deviation: 80, volatility: 0.06 },
    },
    { ladder: "random", rating: 1500, deviation: 350, volatility: 0.06, handSet: false, earned: null },
  ],
};

export const CONSTRUCTED: LeaderboardResponse = {
  season: "2026-11",
  ladder: "constructed",
  rows: [
    {
      profileId: "p-dev",
      username: "devname",
      kind: "person",
      rating: 1800,
      games: 0,
      wins: 0,
      losses: 0,
      draws: 0,
      rank: { tier: "golden", division: 2, pips: 3, pipsPerDivision: 5 },
      handSet: true,
      you: true,
      bot: null,
    },
    {
      profileId: "p-bot",
      username: "Gristle",
      kind: "bot",
      rating: 1650.5,
      games: 40,
      wins: 25,
      losses: 14,
      draws: 1,
      rank: { tier: "large", division: 1 },
      handSet: false,
      you: false,
      bot: { strength: 0.75, persona: "aggro", retired: false },
    },
    {
      profileId: "p-old",
      username: "Old Bot",
      kind: "bot",
      rating: 1400,
      games: 12,
      wins: 4,
      losses: 8,
      draws: 0,
      rank: { tier: "jlorious", position: 4 },
      handSet: false,
      you: false,
      bot: { strength: 0.2, persona: "control", retired: true },
    },
    {
      profileId: "p-new",
      username: "newbie",
      kind: "person",
      rating: 1500,
      games: 3,
      wins: 1,
      losses: 2,
      draws: 0,
      rank: { tier: "normal", placementsPlayed: 3, placementGames: 10 },
      handSet: false,
      you: false,
      bot: null,
    },
  ],
};

export const RANDOM: LeaderboardResponse = {
  season: "2026-11",
  ladder: "random",
  rows: [
    {
      profileId: "p-rand",
      username: "shuffler",
      kind: "person",
      rating: 1700,
      games: 9,
      wins: 6,
      losses: 3,
      draws: 0,
      rank: { tier: "raisin" },
      handSet: false,
      you: false,
      bot: null,
    },
  ],
};

export const NEWS: NewsResponse = {
  posts: [
    { id: "n-2", title: "Patch day", summary: "New cards are out.", postedAt: AT, postedBy: "devname", takenDownAt: null },
    {
      id: "n-1",
      title: "<b>Old news</b>",
      summary: "<img src=x onerror=alert(1)> Gone now.",
      postedAt: AT - 1,
      postedBy: "",
      takenDownAt: AT,
    },
  ],
};

/** #7860: one account whose bot token was disabled for a hard limit and a share. */
export const MODERATION: ModerationResponse = {
  accounts: [
    {
      profileId: "p-spam",
      username: "Spammer#9",
      tokenId: "tok-1",
      tokenName: "Hammer",
      strikes: 3,
      disabledAt: AT,
      reasons: [
        { signal: "gameRefused", value: 60, of: null, watch: null, limit: 50, judged: true, level: "breach" },
        { signal: "clockTurns", value: 9, of: 20, watch: 250, limit: 400, judged: true, level: "breach" },
      ],
    },
  ],
};

export const AUDIT: AuditResponse = {
  actions: [
    {
      id: 7,
      profileId: "p-dev",
      username: "devname",
      route: "PUT /api/admin/rating",
      request: { ladder: "constructed", rating: 1800 },
      before: { rating: 1523.456, handSet: false },
      after: { rating: 1800, handSet: true },
      at: AT,
    },
    { id: 6, profileId: "p-gone", username: "", route: "POST /api/admin/news", request: { title: "x" }, before: null, after: { id: "n-2" }, at: AT - 1 },
  ],
  nextBeforeId: 6,
};

export const WALLET: WalletResponse = { jlore: 1234 };

export const QUESTS: QuestsResponse = {
  quests: [
    { questId: "q-1", title: "Win 3 games", progress: 1, target: 3, jlore: 50, xp: 100 },
    { questId: "q-2", title: "Play a trap", progress: 0, target: 1, jlore: 20, xp: 40 },
  ],
};

/** Every read the dashboard makes, answered. */
/** #6022: asleep since its last stop, after two wakes. */
export const ASLEEP: AwakeReport = {
  running: false,
  startedAt: null,
  lastRequestAt: null,
  sleepsAt: null,
  inFlight: null,
  deployedCommit: "abc1234",
  wakes: [
    { kind: "stop", at: AT + 4000 },
    { kind: "start", at: AT + 3000 },
    { kind: "stop", at: AT + 2000 },
    { kind: "start", at: AT + 1000 },
  ],
};

const spread = (count: number, median: number | null, high: number | null) => ({ count, median, high });

/** R6026000: a final day with every group, and an open day built before runs were counted. */
export const DAILY: StatsDailyResponse = {
  rows: [
    {
      day: "2026-10-31",
      builtAt: AT,
      final: true,
      figures: {
        games: {
          total: 12,
          ranked: 5,
          byMode: { bo1: 6, bo3: 2, random: 3, daily: 1, other: 0 },
          bySeats: { personVsPerson: 7, personVsAi: 4, botVsBot: 1 },
          abandoned: 2,
          lostOnTime: 1,
        },
        players: {
          active: 9,
          new: 3,
          cohorts: [
            { days: 1, created: 4, played: 2 },
            { days: 7, created: 5, played: 1 },
          ],
        },
        times: {
          percents: { median: 50, high: 90 },
          gameSeconds: spread(11, 420, 900),
          gameTurns: spread(11, 14, 22),
          queueWaitSeconds: spread(8, 12, 40),
          turnSeconds: spread(130, 18, 61),
        },
        practice: { claims: 6, byOutcome: { paid: 5, expired: 1 } },
        runs: { dungeon: { finished: 4, won: 1 }, assault: { finished: 2, won: 0 } },
        economy: {
          jloreGranted: 1200,
          jloreSpent: 300,
          jloreGrantedByReason: { game: 1000, quest: 200 },
          packsOpened: 3,
          cosmeticsGranted: 2,
        },
      },
    },
    {
      day: "2026-11-01",
      builtAt: AT,
      final: false,
      figures: {
        games: {
          total: 3,
          ranked: 1,
          byMode: { bo1: 3, bo3: 0, random: 0, daily: 0, other: 0 },
          bySeats: { personVsPerson: 3, personVsAi: 0, botVsBot: 0 },
          abandoned: 0,
          lostOnTime: 0,
        },
        peaks: {
          sampledMinutes: 540,
          online: { value: 7, at: Date.UTC(2026, 10, 1, 14, 5) },
          liveMatches: { value: 3, at: Date.UTC(2026, 10, 1, 13, 0) },
          sockets: { value: 12, at: Date.UTC(2026, 10, 1, 14, 5) },
          queues: {
            bo1: {
              depth: { value: 2, at: Date.UTC(2026, 10, 1, 13, 30) },
              longestWaitMs: { value: 45_400, at: Date.UTC(2026, 10, 1, 13, 30) },
            },
          },
        },
      },
    },
  ],
};

/** #6025: two hostnames, two workers, one container; the 404 panel missing, so the tab says so. */
export const TRAFFIC: TrafficReport = {
  days: 7,
  start: new Date(AT - 7 * 86_400_000).toISOString(),
  end: new Date(AT).toISOString(),
  hosts: [
    {
      hostname: "jackioh.com",
      buckets: [
        { start: new Date(AT - 7 * 86_400_000).toISOString(), requests: 100, visits: 40, bytes: 50_000 },
        { start: new Date(AT - 6 * 86_400_000).toISOString(), requests: 50, visits: 25, bytes: 20_000 },
      ],
      statusByClass: [
        { class: "2xx", requests: 120 },
        { class: "4xx", requests: 5 },
      ],
      topPaths: [
        { path: "/", requests: 80 },
        { path: "/api/catalog", requests: 20 },
      ],
      topCountries: [{ country: "United States", visits: 30 }],
    },
    {
      hostname: "staging.jackioh.com",
      buckets: [{ start: new Date(AT - 7 * 86_400_000).toISOString(), requests: 10, visits: 5, bytes: 1000 }],
      statusByClass: [{ class: "2xx", requests: 9 }],
      topPaths: [{ path: "/", requests: 9 }],
      topCountries: [{ country: "United States", visits: 4 }],
    },
  ],
  workers: [
    { worker: "jackioh", invocations: 1053, errors: 3, api404s: 4 },
    { worker: "jackioh-staging", invocations: 200, errors: 0, api404s: null },
  ],
  containers: [{ container: "production", days: [{ day: "2026-10-31", hours: 9.1, dollars: 0.34 }] }],
  unavailable: ["api404s"],
};

export const TRAFFIC_UNCONFIGURED = {
  error: { code: "not_configured", message: "CF_ANALYTICS_TOKEN is not set on this Worker." },
};

export const TRAFFIC_ZONE_TAG_UNCONFIRMED: TrafficZoneTagUnconfirmed = {
  error: { code: "zone_tag_unconfirmed", message: "The zone tag is not confirmed yet, so the Traffic tab sends no query." },
};

const HOUR = 3_600_000;
const DAY = 24 * HOUR;
const RUN_URL = "https://github.com/Jlore-Studios/JackiOh/actions/runs";

/** #6028: production eight days behind, a red dispatched run on staging, two alerts and a few days of figures. */
export const PIPELINE: PipelineResponse = {
  generatedAt: AT,
  branches: {
    available: true,
    value: [
      { branch: "main", commit: "a".repeat(40), committedAt: AT - HOUR, behind: null, hoursBehind: null },
      { branch: "_staging", commit: "b".repeat(40), committedAt: AT - 3 * HOUR, behind: 2, hoursBehind: 2 },
      { branch: "_production", commit: "c".repeat(40), committedAt: AT - 8 * DAY, behind: 167, hoursBehind: 192 },
    ],
  },
  stagingDeploy: { available: true, value: { commit: "d".repeat(40), at: AT - 5 * HOUR } },
  productionDeploy: { available: true, value: null },
  mainSuperRuns: {
    available: true,
    value: [{ id: 3, status: "completed", conclusion: "success", sha: "a".repeat(40), createdAt: AT - 12 * HOUR, url: `${RUN_URL}/3`, failedJobs: [] }],
  },
  stagingSuperRuns: {
    available: true,
    value: [
      {
        id: 7,
        status: "completed",
        conclusion: "failure",
        sha: "b".repeat(40),
        createdAt: AT - 12 * HOUR,
        url: `${RUN_URL}/7`,
        failedJobs: [{ name: "e2e (full)", url: "https://github.com/jobs/2" }],
      },
    ],
  },
  alerts: {
    available: true,
    value: [{ number: 40, title: "CI: daily super run failed", url: "https://github.com/Jlore-Studios/JackiOh/issues/40", createdAt: AT - HOUR }],
  },
  usage: {
    available: true,
    value: [
      { day: "2026-10-30", site: "production", databaseMb: 2857, awakeHours: 3.5, diskIoPercent: null, egressGb: null, usageDollars: null },
      { day: "2026-10-30", site: "staging", databaseMb: 2544, awakeHours: 1, diskIoPercent: null, egressGb: null, usageDollars: null },
      { day: "2026-10-31", site: "production", databaseMb: 2860, awakeHours: 4, diskIoPercent: null, egressGb: null, usageDollars: null },
    ],
  },
  gather: { available: true, value: [{ day: "2026-10-31", version: "0.3.8", played: 150, filed: 140 }] },
  botToken: {
    available: true,
    value: {
      latest: { accepted: true, at: AT - 2 * HOUR, url: `${RUN_URL}/50` },
      lastAccepted: { accepted: true, at: AT - 2 * HOUR, url: `${RUN_URL}/50` },
    },
  },
  superLines: {
    available: true,
    value: [
      { date: "2026-10-31", run: 8, url: `${RUN_URL}/8`, commit: "b".repeat(40), halves: "report-only", gating: "not run", findings: 2, oldestDays: 4 },
      { date: "2026-10-31", run: 7, url: `${RUN_URL}/7`, commit: "b".repeat(40), halves: "gating", gating: "failed", findings: null, oldestDays: null },
    ],
  },
  waiting: {
    available: true,
    value: {
      at: AT - 3 * HOUR,
      issues: [
        { number: 31, title: "CI: production promotion failed", url: "https://github.com/Jlore-Studios/JackiOh/issues/31", days: 6, assignees: ["ann", "bo"] },
        { number: 35, title: "Gather: a gather run failed", url: "https://github.com/Jlore-Studios/JackiOh/issues/35", days: 0, assignees: [] },
      ],
    },
  },
};

export function dashboardRoutes(): Record<string, Route> {
  return {
    "GET /api/admin/me": { body: ME },
    "GET /api/admin/awake": { body: ASLEEP },
    "GET /api/admin/pipeline": { body: PIPELINE },
    "GET /api/wallet": { body: WALLET },
    "GET /api/quests": { body: QUESTS },
    "GET /api/admin/rating": { body: RATING },
    "GET /api/admin/leaderboard?ladder=constructed": { body: CONSTRUCTED },
    "GET /api/admin/leaderboard?ladder=random": { body: RANDOM },
    "GET /api/admin/news": { body: NEWS },
    "GET /api/admin/moderation": { body: MODERATION },
    "GET /api/admin/audit": { body: AUDIT },
    "GET /api/admin/stats/daily?days=7": { body: DAILY },
    "GET /api/admin/live": { body: BUSY },
    "GET /api/admin/traffic?days=1": { body: { ...TRAFFIC, days: 1 } },
    "GET /api/admin/traffic?days=7": { body: TRAFFIC },
    "GET /api/admin/traffic?days=30": { body: { ...TRAFFIC, days: 30 } },
  };
}

/** #6022: awake and serving. */
export const AWAKE: AwakeReport = {
  running: true,
  startedAt: AT + 3000,
  lastRequestAt: AT + 5000,
  sleepsAt: AT + 9000,
  inFlight: 0,
  deployedCommit: "abc1234",
  wakes: [{ kind: "start", at: AT + 3000 }],
};

/** R6023000: two games in play (one person against a bot), one finished, a watcher and an open queue. */
export const BUSY: LiveReport = {
  matches: [
    {
      matchId: "m-1",
      mode: "ranked",
      seats: [
        { name: "Ada#3", kind: "person" },
        { name: "Gristle", kind: "bot" },
      ],
      turn: 4,
      startedAt: AT,
      sinceLastActionMs: 12_400,
      watchers: 1,
      finished: false,
    },
    {
      matchId: "m-2",
      mode: "duos",
      seats: [
        { name: "Bea#4", kind: "person" },
        { name: "", kind: "person" },
        { name: "AI", kind: "ai" },
      ],
      turn: 2,
      startedAt: AT + 1000,
      sinceLastActionMs: 800,
      watchers: 0,
      finished: false,
    },
    {
      matchId: "m-3",
      mode: "casual",
      seats: [
        { name: "Cy#5", kind: "person" },
        { name: "Dee#6", kind: "person" },
      ],
      turn: 9,
      startedAt: AT - 60_000,
      sinceLastActionMs: 30_000,
      watchers: 0,
      finished: true,
    },
  ],
  sockets: { social: 3, match: 2, watch: 1 },
  yourSockets: { social: 1, match: 0, watch: 0 },
  online: 4,
  queues: [
    { mode: "bo1", depth: 2, longestWaitMs: 9_000 },
    { mode: "bo3", depth: 0, longestWaitMs: null },
    { mode: "random", depth: 1, longestWaitMs: 2_000 },
  ],
};

/** R6023000: only a finished game, and no socket but the dev's own social one. */
export const QUIET: LiveReport = {
  ...BUSY,
  matches: BUSY.matches.filter((entry) => entry.finished),
  sockets: { social: 1, match: 0, watch: 0 },
  yourSockets: { social: 1, match: 0, watch: 0 },
  online: 1,
  queues: BUSY.queues.map((queue) => ({ ...queue, depth: 0, longestWaitMs: null })),
};

/** R6024000: a seat's view. */
export function seatView(viewer: Seat, turn: number, result: SeatView["result"] = null): SeatView {
  return {
    viewer,
    turn,
    active: "p1",
    phase: "main",
    events: [{ type: "turnStarted", player: "p1" }],
    result,
  };
}

/** m-1 from P1's seat. */
export const LIVE_GAME: LiveGame = { matchId: "m-1", seat: "p1", finished: false, behindMs: 5_400, view: seatView("p1", 4) };

/** m-3's first replay page from P1's seat. */
export const REPLAY_PAGE: ReplayPage = {
  matchId: "m-3",
  from: 0,
  steps: [
    { step: 0, turn: 1, view: seatView("p1", 1) },
    { step: 1, turn: 1, view: seatView("p1", 1) },
  ],
  total: 5,
};

export function duosView(seat: DuosSeat, round: number, result: DuosView["result"] = null): DuosView {
  return { seat, round, result, own: { turn: round }, teammate: { turn: round } };
}

export const DUOS_LIVE_GAME: DuosLiveGame = {
  matchId: "m-2",
  seat: "a1",
  finished: false,
  behindMs: 6_200,
  view: duosView("a1", 2),
};

export const DUOS_REPLAY_PAGE: DuosReplayPage = {
  matchId: "m-2",
  seat: "a1",
  seats: ["a1", "a2"],
  from: 0,
  steps: [
    { step: 0, turn: 0, view: duosView("a1", 0) },
    { step: 1, turn: 1, view: duosView("a1", 1) },
  ],
  total: 4,
};
