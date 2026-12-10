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

/** What a site's deploy last put live; `at` is epoch ms. */
export type SiteDeploy = { commit: string; at: number };

export type FailedJob = { name: string; url: string };

/** A super run (`super.yml`); `failedJobs` only for a run that failed. */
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

/** The gather ledger's day for one version: games played, and games the filing folded into a database. */
export type GatherDay = { day: string; version: string; played: number; filed: number };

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
};
