// The `data-testid`s the e2e suite drives (README.md, Test ids).

import type { AnySeat, Bar, ClearPart, Ladder, SocketKind } from "./types.ts";

export const testids = {
  loading: "admin-loading",

  // Sign-in (SignIn.tsx).
  signIn: "admin-sign-in",
  signInMethodPassword: "admin-sign-in-method-password",
  signInMethodCode: "admin-sign-in-method-code",
  signInEmail: "admin-sign-in-email",
  signInPassword: "admin-sign-in-password",
  signInSubmit: "admin-sign-in-submit",
  signInSendCode: "admin-sign-in-send-code",
  signInCode: "admin-sign-in-code",
  signInVerifyCode: "admin-sign-in-verify-code",
  signInTotp: "admin-sign-in-totp",
  signInTotpSubmit: "admin-sign-in-totp-submit",
  signInCancel: "admin-sign-in-cancel",
  signInNotice: "admin-sign-in-notice",
  signInError: "admin-sign-in-error",

  // After sign-in, before the dashboard (App.tsx).
  forbidden: "admin-forbidden",
  forbiddenMessage: "admin-forbidden-message",
  bootError: "admin-boot-error",
  retry: "admin-retry",
  signOut: "admin-sign-out",
  /** R7089000: the sign-in the tab could not keep, and its Try again. */
  unkept: "admin-unkept",
  unkeptRetry: "admin-unkept-retry",

  // The dashboard (Dashboard.tsx) and its one status line.
  dashboard: "admin-dashboard",
  status: "admin-status",
  loadError: "admin-load-error",
  loadAgain: "admin-load-again",

  // Tabs.
  tabs: "admin-tabs",
  tab: (id: string) => `admin-tab-${id}`,

  // Overview.
  overview: "admin-overview",
  overviewTile: (id: string) => `admin-overview-tile-${id}`,

  // Polling.
  paused: "admin-paused",

  // Chart.
  chart: "admin-chart",
  chartValue: "admin-chart-value",

  // Account.
  account: "admin-account",
  accountUsername: "admin-account-username",
  accountProfileId: "admin-account-profile-id",
  accountStrict: "admin-account-strict",
  accountSecondFactor: "admin-account-second-factor",

  // #6022 Server: its wake rows carry `data-kind`.
  awake: "admin-awake",
  awakeState: "admin-awake-state",
  awakeLastRequest: "admin-awake-last-request",
  awakeSleepsAt: "admin-awake-sleeps-at",
  awakeInFlight: "admin-awake-in-flight",
  awakeCommit: "admin-awake-commit",
  awakeWake: "admin-awake-wake",

  // #6023 Live: each match row carries `data-match-id` and `data-finished`, each queue `data-mode`, and a
  // person seat's link to the Players tab (#6080) `data-name`.
  live: "admin-live",
  liveAsleep: "admin-live-asleep",
  liveNobody: "admin-live-nobody",
  liveAgain: "admin-live-again",
  liveMatch: "admin-live-match",
  liveOnline: "admin-live-online",
  liveSockets: (kind: SocketKind) => `admin-live-sockets-${kind}`,
  liveQueue: "admin-live-queue",
  liveSeats: "admin-live-seats",
  liveSeatPlayer: "admin-live-seat-player",
  liveOpen: "admin-live-open",
  replayId: "admin-replay-id",
  replayOpen: "admin-replay-open",

  // R6024000: seat buttons carry `aria-pressed`, replay steps `data-step`.
  game: "admin-game",
  gameBack: "admin-game-back",
  gameSeat: (seat: AnySeat) => `admin-game-seat-${seat}`,
  gameWaiting: "admin-game-waiting",
  gameBehind: "admin-game-behind",
  gameView: "admin-game-view",
  gameEvent: "admin-game-event",
  gameMissing: "admin-game-missing",
  gameAgain: "admin-game-again",
  gameReplayAgain: "admin-game-replay-again",
  gameOpenReplay: "admin-game-open-replay",
  gameStep: "admin-game-step",
  gamePrevious: "admin-game-previous",
  gameNext: "admin-game-next",

  // #6028 Pipeline: every branch row carries `data-branch` and `data-stale`, every super run `data-conclusion`.
  pipeline: "admin-pipeline",
  pipelineBranch: "admin-pipeline-branch",
  pipelineDeployed: "admin-pipeline-deployed",
  pipelineSuperRun: "admin-pipeline-super-run",
  pipelineFailedJob: "admin-pipeline-failed-job",
  pipelineAlert: "admin-pipeline-alert",
  pipelineUnavailable: "admin-pipeline-unavailable",
  pipelineToken: "admin-pipeline-token",
  pipelineSuperLine: "admin-pipeline-super-line",
  pipelineWaiting: "admin-pipeline-waiting",
  pipelineChart: (id: "database" | "awake" | "gather") => `admin-pipeline-chart-${id}`,

  // Holdings and Dev tools.
  holdings: "admin-holdings",
  walletJlore: "admin-wallet-jlore",
  questRow: "admin-quest-row",
  set: "admin-set",
  xpInput: "admin-xp-input",
  xpGive: "admin-xp-give",
  jloreInput: "admin-jlore-input",
  jloreGive: "admin-jlore-give",
  fill: "admin-fill",
  /** R3156001: every cosmetic, nothing else. */
  unlockCosmetics: "admin-unlock-cosmetics",
  bar: (bar: Bar) => `admin-bar-${bar}`,
  questGive: "admin-quest-give",
  questSelect: "admin-quest-select",
  questComplete: "admin-quest-complete",
  clear: (part: ClearPart) => `admin-clear-${part}`,

  // Rating, one block per ladder.
  rating: "admin-rating",
  ratingLadder: (ladder: Ladder) => `admin-rating-${ladder}`,
  ratingValue: (ladder: Ladder) => `admin-rating-value-${ladder}`,
  ratingDeviation: (ladder: Ladder) => `admin-rating-deviation-${ladder}`,
  ratingVolatility: (ladder: Ladder) => `admin-rating-volatility-${ladder}`,
  ratingHandSet: (ladder: Ladder) => `admin-rating-hand-set-${ladder}`,
  ratingEarned: (ladder: Ladder) => `admin-rating-earned-${ladder}`,
  ratingInput: (ladder: Ladder) => `admin-rating-input-${ladder}`,
  ratingSet: (ladder: Ladder) => `admin-rating-set-${ladder}`,
  ratingReset: (ladder: Ladder) => `admin-rating-reset-${ladder}`,

  // Leaderboard: every row carries `data-profile-id`, `data-kind`, `data-hand-set` and `data-you`.
  leaderboard: "admin-leaderboard",
  ladder: (ladder: Ladder) => `admin-ladder-${ladder}`,
  leaderboardSeason: "admin-leaderboard-season",
  leaderboardRow: "admin-leaderboard-row",

  // Players (R6080000): an account row carries `data-profile-id` and `data-banned`, a match row
  // `data-match-id` and `data-log-kept`.
  players: "admin-players",
  playersName: "admin-players-name",
  playersSearch: "admin-players-search",
  playersError: "admin-players-error",
  playersMore: "admin-players-more",
  playerRow: "admin-player-row",
  playerChoose: "admin-player-choose",
  playerMatches: "admin-player-matches",
  playerMatchRow: "admin-player-match-row",
  playerMatchOpen: "admin-player-match-open",
  playerMatchesOlder: "admin-player-matches-older",

  // #7860 Moderation: rows carry profile and token ids, reasons their signal and level.
  moderation: "admin-moderation",
  moderationRow: "admin-moderation-row",
  moderationReason: "admin-moderation-reason",
  moderationEmpty: "admin-moderation-empty",

  // News posts: every row carries `data-post-id` and `data-taken-down`.
  news: "admin-news",
  newsTitle: "admin-news-title",
  newsSummary: "admin-news-summary",
  newsPost: "admin-news-post",
  newsRow: "admin-news-row",
  newsTakeDown: "admin-news-take-down",

  // Audit: every row carries `data-action-id`.
  audit: "admin-audit",
  auditRow: "admin-audit-row",
  auditRefresh: "admin-audit-refresh",
  auditProfile: "admin-audit-profile",
  auditRoute: "admin-audit-route",
  auditSince: "admin-audit-since",
  auditUntil: "admin-audit-until",
  auditApply: "admin-audit-apply",
  auditClear: "admin-audit-clear",
  auditDateError: "admin-audit-date-error",
  auditOlder: "admin-audit-older",

  // Statistics (R6026000): every row carries `data-day` and `data-final`.
  stats: "admin-stats",
  statsRange: (days: number) => `admin-stats-range-${String(days)}`,
  statsGroup: (group: string) => `admin-stats-group-${group}`,
  statsRow: "admin-stats-row",
  statsEmpty: "admin-stats-empty",
  statsToday: "admin-stats-today",
  statsDay: "admin-stats-day",
  statsRebuild: "admin-stats-rebuild",

  // Traffic: one chart and table per hostname, under the window's buttons.
  traffic: "admin-traffic",
  trafficDays: "admin-traffic-days",
  trafficDay: (days: number) => `admin-traffic-day-${String(days)}`,
  trafficNote: "admin-traffic-note",
  trafficHost: (hostname: string) => `admin-traffic-host-${hostname}`,
  trafficWorkers: "admin-traffic-workers",
  trafficContainers: "admin-traffic-containers",
} as const;
