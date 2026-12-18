// What the server's admin routes answer (#3074). The dashboard shows these numbers, never works one out.

/** In the server's order. */
export const LADDERS = ["constructed", "random"] as const;
export type Ladder = (typeof LADDERS)[number];

/** `GET /api/admin/me`. `strict`: production rules (aal2 required, a hand-set rating off the public ladder). */
export type AdminMe = { profileId: string; username: string; strict: boolean; secondFactor: boolean };

export type Glicko = { rating: number; deviation: number; volatility: number };

/** `earned` is kept while the rating is hand-set. */
export type AdminRating = Glicko & { ladder: Ladder; handSet: boolean; earned: Glicko | null };

/** `GET`, `PUT /api/admin/rating` and `POST /api/admin/rating/reset`. */
export type RatingResponse = { ladders: AdminRating[] };

export type RankTier = "raisin" | "rotten" | "normal" | "large" | "golden" | "mythic" | "jlorious";

export type VisibleRank = {
  tier: RankTier;
  division?: number;
  pips?: number;
  pipsPerDivision?: number;
  position?: number;
  placementsPlayed?: number;
  placementGames?: number;
};

export type AdminLeaderboardRow = {
  profileId: string;
  username: string;
  kind: "person" | "bot";
  rating: number;
  games: number;
  wins: number;
  losses: number;
  draws: number;
  rank: VisibleRank;
  handSet: boolean;
  you: boolean;
  bot: null | { strength: number; persona: string; retired: boolean };
};

/** `GET /api/admin/leaderboard?ladder=…`, highest rating first. */
export type LeaderboardResponse = { season: string; ladder: Ladder; rows: AdminLeaderboardRow[] };

/** `postedBy` is "" when the account is gone. Times are epoch ms. */
export type NewsPost = {
  id: string;
  title: string;
  summary: string;
  postedAt: number;
  postedBy: string;
  takenDownAt: number | null;
};

export type NewsResponse = { posts: NewsPost[] };

export type AuditAction = {
  id: number;
  profileId: string;
  username: string;
  route: string;
  request: unknown;
  before: unknown;
  after: unknown;
  at: number;
};

export type AuditResponse = { actions: AuditAction[]; nextBeforeId: number | null };

/** R6080000: an account `GET /api/admin/players` found. Times are epoch ms; never seen is `null`. */
export type AdminPlayer = {
  profileId: string;
  username: string;
  createdAt: number;
  lastSeenAt: number | null;
  rating: { constructed: Glicko; random: Glicko };
  banned: boolean;
};

/** `GET /api/admin/players?name=…`: `more` when the server found more than it answered. */
export type PlayersResponse = { players: AdminPlayer[]; more: boolean };

/** #7860: crates/shared/src/bot_conduct.rs `ConductSignal`, what tells a working bot from spam. */
export type ConductSignal =
  | "refused"
  | "tooFast"
  | "clockTurns"
  | "idleTurns"
  | "abandons"
  | "earlyConcedes"
  | "objections"
  | "gameRefused"
  | "gameTooFast"
  | "gameMalformed"
  | "hourRefusals"
  | "hourQueueChurn";

/** #7860: `ConductLevel`; `clear` whenever the signal is not judged yet. */
export type ConductLevel = "clear" | "watch" | "breach";

/**
 * #7860: `ConductReading`, one signal against its limits. A share has `of` (its denominator) and `watch` and
 * `limit` in per mille; a hard limit has both null and `limit` its most allowed.
 */
export type ConductReading = {
  signal: ConductSignal;
  value: number;
  of: number | null;
  watch: number | null;
  limit: number;
  judged: boolean;
  level: ConductLevel;
};

/** #7860: an account whose bot token was disabled for its conduct, for a moderator to review (epoch ms). */
export type ModerationAccount = {
  profileId: string;
  username: string;
  tokenId: string;
  tokenName: string;
  strikes: number;
  disabledAt: number;
  reasons: ConductReading[];
};

/** #7860: `GET /api/admin/moderation`, newest first. */
export type ModerationResponse = { accounts: ModerationAccount[] };

/** A seat a deleted account left is the empty id and name, of no kind. */
export type MatchOpponent = { profileId: string; username: string; kind: "person" | "bot" | null };

/** R6080000: one of an account's finished matches; `logKept` says whether its replay can still exist. */
export type AdminPlayerMatch = {
  matchId: string;
  mode: string | null;
  opponent: MatchOpponent;
  result: "win" | "loss" | "draw";
  endedAt: number;
  turns: number;
  logKept: boolean;
};

/** `GET /api/admin/players/:profileId/matches?before=…`, newest first. */
export type PlayerMatchesResponse = { matches: AdminPlayerMatch[]; nextBefore: string | null };

/** `POST /api/dev/clear/:part`: one holding or all five, in SPEC §14.10's order. */
export const CLEAR_PARTS = ["cards", "cosmetics", "jlore", "counters", "tracks", "everything"] as const;
export type ClearPart = (typeof CLEAR_PARTS)[number];

/** `POST /api/dev/bar/:bar` (R1310003), in §14.5's order. */
export const BARS = ["card", "cosmetic"] as const;
export type Bar = (typeof BARS)[number];

/** One held quest (`GET /api/quests`, §14.9). */
export type QuestView = { questId: string; title: string; progress: number; target: number; jlore: number; xp: number };

export type QuestsResponse = { quests: QuestView[] };

export type WalletResponse = { jlore: number };

/** #6022: a start or stop (epoch ms). */
export type Wake = { kind: "start" | "stop"; at: number };

/** #6022: apps/edge/src/routing.ts `AwakeReport`. */
export type AwakeReport = {
  running: boolean;
  startedAt: number | null;
  lastRequestAt: number | null;
  sleepsAt: number | null;
  inFlight: number | null;
  deployedCommit: string | null;
  wakes: Wake[];
};

/** R6023000: crates/server/src/api/admin.rs `get_live`. */
export type LiveSeat = { name: string; kind: "person" | "bot" | "ai" };

export type LiveMatch = {
  matchId: string;
  mode: "ranked" | "casual" | "botVsBot" | "duos";
  seats: LiveSeat[];
  turn: number;
  startedAt: number;
  sinceLastActionMs: number;
  watchers: number;
  finished: boolean;
};

export const SOCKET_KINDS = ["social", "match", "watch"] as const;

export type SocketKind = (typeof SOCKET_KINDS)[number];

export type SocketCounts = Record<SocketKind, number>;

export type LiveQueue = { mode: "bo1" | "bo3" | "random"; depth: number; longestWaitMs: number | null };

export type LiveReport = {
  matches: LiveMatch[];
  sockets: SocketCounts;
  yourSockets: SocketCounts;
  online: number;
  queues: LiveQueue[];
};

/** R6024000: a 1v1 match's home seat (R677), the one a dev reads a game from. */
export const SEATS = ["p1", "p2"] as const;

export type Seat = (typeof SEATS)[number];

/** R7676000: a co-op game's person seats, the ones a dev reads from. */
export const DUOS_SEATS = ["a1", "a2", "b1", "b2"] as const;

export type DuosSeat = (typeof DUOS_SEATS)[number];

/** R7676000: either game's seat literal. */
export type AnySeat = Seat | DuosSeat;

/** R7676000: whether a seat literal reads the co-op pair. */
export function isDuosSeat(seat: AnySeat): seat is DuosSeat {
  return seat !== "p1" && seat !== "p2";
}

/** What the dashboard shows of the engine's `PlayerView`, as text; the rest is in `JSON.stringify`. */
export type SeatView = {
  viewer: Seat;
  turn: number;
  active: Seat;
  phase: string;
  events: unknown[];
  result: Record<string, unknown> | null;
};

/** `GET /api/admin/matches/:matchId?seat=`: `view` and `behindMs` are `null` until a view is old enough. */
export type LiveGame = {
  matchId: string;
  seat: Seat;
  finished: boolean;
  behindMs: number | null;
  view: SeatView | null;
};

export type ReplayStep = { step: number; turn: number; view: SeatView };

/** `GET /api/admin/replays/:matchId?seat=&from=`: the players' page; the loadouts and portraits are unread. */
export type ReplayPage = { matchId: string; from: number; steps: ReplayStep[]; total: number };

/** R7676000: a co-op seat's view (B23). */
export type DuosView = {
  seat: DuosSeat;
  round: number;
  result: { outcome: string; winner?: string | null; reason: string } | null;
  [key: string]: unknown;
};

/** R7676000: a co-op seat's delayed view, nulls until one is old enough. */
export type DuosLiveGame = {
  matchId: string;
  seat: DuosSeat;
  finished: boolean;
  behindMs: number | null;
  view: DuosView | null;
};

export type DuosReplayStep = { step: number; turn: number; view: DuosView };

/** R7676001: the co-op replay page, shaped like the 1v1 one. */
export type DuosReplayPage = { matchId: string; seat: DuosSeat; from: number; steps: DuosReplayStep[]; total: number };
/** R6026000: a time figure, `null` for none. */
export type Spread = { count: number; median: number | null; high: number | null };

/** R6026000: a day's figures as stored; a group a build did not write when the row was built is absent. */
export type DailyFigures = {
  games?: {
    total: number;
    ranked: number;
    byMode: Record<string, number>;
    bySeats: { personVsPerson: number; personVsAi: number; botVsBot: number };
    abandoned: number;
    lostOnTime: number;
  };
  players?: { active: number; new: number; cohorts: { days: number; created: number; played: number }[] };
  times?: {
    percents: { median: number; high: number };
    gameSeconds: Spread;
    gameTurns: Spread;
    queueWaitSeconds: Spread;
    turnSeconds: Spread;
  };
  practice?: { claims: number; byOutcome: Record<string, number> };
  runs?: Record<string, { finished: number; won: number }>;
  economy?: {
    jloreGranted: number;
    jloreSpent: number;
    jloreGrantedByReason: Record<string, number>;
    packsOpened: number;
    cosmeticsGranted: number;
  };
  peaks?: DailyPeaks;
};

/** R6081000: a figure's highest value on the day, first reached `at`. */
export type Peak = { value: number; at: number };

export type DailyPeaks = {
  sampledMinutes: number;
  online?: Peak;
  liveMatches?: Peak;
  sockets?: Peak;
  queues?: Record<string, { depth?: Peak; longestWaitMs?: Peak }>;
};

export type DailyRow = { day: string; figures: DailyFigures; builtAt: number; final: boolean };

export type StatsDailyResponse = { rows: DailyRow[] };

/** #6025: the window `GET /api/admin/traffic` covers. */
export type TrafficDays = 1 | 7 | 30;

/** One hour (`days=1`) or one day (`7`, `30`): counts the zone answered, zero when it sent none. */
export type TrafficBucket = { start: string; requests: number; visits: number; bytes: number };

export type TrafficStatusClass = { class: string; requests: number };

export type TrafficPath = { path: string; requests: number };

export type TrafficCountry = { country: string; visits: number };

/** One hostname of the zone (the site, staging, either dashboard): its own series and tables. */
export type TrafficHost = {
  hostname: string;
  buckets: TrafficBucket[];
  statusByClass: TrafficStatusClass[];
  topPaths: TrafficPath[];
  topCountries: TrafficCountry[];
};

/** One site Worker: its invocations and errors, and the 404s it answered under `/api/` (#6003). */
export type TrafficWorker = { worker: string; invocations: number; errors: number; api404s: number | null };

/** One container: its awake hours a day, and what that day cost. */
export type TrafficContainerDay = { day: string; hours: number; dollars: number };

export type TrafficContainer = { container: string; days: TrafficContainerDay[] };

/** A panel the plan's dimensions did not give: the tab says so instead of showing numbers. */
export type TrafficPanel = "status" | "paths" | "countries" | "workers" | "api404s" | "containers";

/**
 * #6025: `GET /api/admin/traffic`'s answer. Mirrors `worker/traffic.ts` `TrafficReport`.
 * The numbers are Cloudflare's, shown verbatim (CLAUDE.md rule 7).
 */
export type TrafficReport = {
  days: TrafficDays;
  start: string;
  end: string;
  hosts: TrafficHost[];
  workers: TrafficWorker[];
  containers: TrafficContainer[];
  unavailable: TrafficPanel[];
};

/** The answer while `CF_ANALYTICS_TOKEN` is unset: 200, nothing fails. */
export type TrafficNotConfigured = { error: { code: "not_configured"; message: string } };

/** #6955: the answer while `ZONE_TAG` is still the placeholder: 200, and no query is sent. */
export type TrafficZoneTagUnconfirmed = { error: { code: "zone_tag_unconfirmed"; message: string } };

/** #6028: one part of `GET /api/admin/pipeline`; a part that could not be read says why, and the rest still answer. */
export type Part<T> = { available: true; value: T } | { available: false; reason: string };

/** `main`, then the branches that trail it. */
export const PIPELINE_BRANCHES = ["main", "_staging", "_production"] as const;
export type PipelineBranch = (typeof PIPELINE_BRANCHES)[number];

/**
 * A branch's head. `behind` is how many commits the branch before it (`main` for `_staging`, `_staging` for
 * `_production`) holds that this one does not, and `hoursBehind` how long before that one's head the newest commit
 * they share was made; both are null for `main` and when GitHub's comparison could not be read.
 */
export type BranchHead = {
  branch: PipelineBranch;
  commit: string;
  committedAt: number;
  behind: number | null;
  hoursBehind: number | null;
};

export type SiteDeploy = { commit: string; at: number };

export type FailedJob = { name: string; url: string };

export type SuperRun = {
  id: number;
  status: string;
  conclusion: string | null;
  sha: string;
  createdAt: number;
  url: string;
  failedJobs: FailedJob[];
};

export type PipelineAlert = { number: number; title: string; url: string; createdAt: number };

/** One row of the data branch's `hosts/usage.json`: a day's figures for `production`, `staging`, `organization` or `account`. */
export type UsageRow = {
  day: string;
  site: string;
  databaseMb: number | null;
  awakeHours: number | null;
  diskIoPercent: number | null;
  egressGb: number | null;
  usageDollars: number | null;
};

export type GatherDay = { day: string; version: string; played: number; filed: number };

/** #6012: one daily check of `BOT_GITHUB_TOKEN` (spec-fold.yml); `at` is when it ended, `url` the run. */
export type TokenCheck = { accepted: boolean; at: number; url: string };

/** The newest check that answered, and the newest that passed; null when no run looked at has one. */
export type BotTokenChecks = { latest: TokenCheck | null; lastAccepted: TokenCheck | null };

/** #6077: one super run's line on `_staging`, from the data branch's `super/<YYYY-MM>.jsonl`. */
export type SuperLine = {
  date: string;
  run: number;
  url: string;
  commit: string;
  halves: string;
  gating: string;
  findings: number | null;
  oldestDays: number | null;
};

/** #6078: an open issue a workflow opened that waits on a person, from the data branch's `waiting.json`. */
export type WaitingIssue = { number: number; title: string; url: string; days: number; assignees: string[] };

export type WaitingList = { at: number; issues: WaitingIssue[] };

/** `GET /api/admin/pipeline` (apps/admin/worker/pipeline.ts): answered by the Worker, which wakes no container. */
export type PipelineResponse = {
  generatedAt: number;
  branches: Part<BranchHead[]>;
  stagingDeploy: Part<SiteDeploy | null>;
  productionDeploy: Part<SiteDeploy | null>;
  /** The scheduled runs on `main`. */
  mainSuperRuns: Part<SuperRun[]>;
  /** The dispatched runs on `_staging`. */
  stagingSuperRuns: Part<SuperRun[]>;
  alerts: Part<PipelineAlert[]>;
  usage: Part<UsageRow[]>;
  gather: Part<GatherDay[]>;
  /** #6012: whether the bot's token was accepted at its last daily check. */
  botToken: Part<BotTokenChecks>;
  /** #6077: the newest super runs' lines on `_staging`, newest first. */
  superLines: Part<SuperLine[]>;
  /** #6078: the issues that wait on a person, oldest first. */
  waiting: Part<WaitingList>;
};
