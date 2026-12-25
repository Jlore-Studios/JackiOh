// Daily games' chrome (#3727). `e2e/support/testids.ts` mirrors the strings its specs use.

export const dailyTestid = {
  root: "daily",
  newGame: "daily-new-game",
  error: "daily-error",
  listError: "daily-list-error",
  listRetry: "daily-list-retry",
  /** No game, challenge or seek at all. */
  empty: "daily-empty",
  /** One per section: `data-section` (`yourMove|theirMove|incoming|outgoing|seeks|finished`). */
  section: "daily-section",
  /** One per game: `data-match-id`, `data-has-move`, `data-over`. */
  gameRow: "daily-game-row",
  /** The row's time left: `data-urgent`. */
  timeLeft: "daily-time-left",
  /** One per challenge or seek: `data-invite-id`, `data-kind`, `data-direction` (`incoming|outgoing|seek`). */
  inviteRow: "daily-invite-row",
  /** R9175000: a challenge's or seek's format badge (none for All sets). */
  inviteFormat: "daily-invite-format",
  accept: "daily-accept",
  decline: "daily-decline",
  cancel: "daily-cancel",
  settings: "daily-settings",
  /** #5925: re-reads the notification settings after a failed load. */
  settingsRetry: "daily-settings-retry",
  email: "daily-email",
  noEmail: "daily-no-email",
  push: "daily-push",
  pushNote: "daily-push-note",
  /** iOS and iPadOS Safari, not from the Home Screen. */
  homeScreenNote: "daily-home-screen-note",
  /** R4039001: the server has no mailer, so no email toggle. */
  emailUnavailable: "daily-email-unavailable",
  /** R4039001: desktop notifications while JackiOh is open. */
  desktop: "daily-desktop",
  /** The browser refused its permission for them. */
  desktopRefused: "daily-desktop-refused",
  dialog: "daily-new-dialog",
  dialogKind: "daily-new-kind",
  friend: "daily-friend",
  noFriends: "daily-no-friends",
  friendsError: "daily-friends-error",
  friendsRetry: "daily-friends-retry",
  mode: "daily-mode",
  deck: "daily-deck",
  decksRetry: "daily-decks-retry",
  lean: "daily-lean",
  /** R6371000: a daily All random game's Format pick, a select. */
  format: "daily-format",
  /** R6371000: a daily game's format badge on its board's rail (none for All sets). */
  boardFormat: "daily-board-format",
  perMove: "daily-per-move",
  send: "daily-send",
  close: "daily-dialog-close",
  dialogError: "daily-dialog-error",
  acceptDialog: "daily-accept-dialog",
  acceptSend: "daily-accept-send",
  acceptClose: "daily-accept-close",
  board: "daily-board",
  boardError: "daily-board-error",
  boardRetry: "daily-board-retry",
  /** Whoever holds the move, and its time left: `data-holder` (`you|opponent|none`), `data-urgent`. */
  clock: "daily-clock",
  nextGame: "daily-next-game",
  /** R9238000: shows the opponent's last turn again; `skipTurn` in its place while their moves play. */
  replayTurn: "daily-replay-turn",
  skipTurn: "daily-skip-turn",
  rematch: "daily-rematch",
  watchReplay: "daily-watch-replay",
  olderCatalog: "daily-older-catalog",
  /** R3934000: a finished game whose moves are no longer kept. */
  expired: "daily-expired",
  /** Its result: `data-outcome` (`win|loss|draw|none`). */
  expiredResult: "daily-expired-result",
  backToList: "daily-back",
  /** #4742: out to the Play menu. */
  mainMenu: "daily-main-menu",
} as const;

export function dailyModeTestid(mode: "bo1" | "random"): string {
  return `daily-mode-${mode}`;
}

/** In days. */
export function dailyPerMoveTestid(days: number): string {
  return `daily-per-move-${String(days)}`;
}

export function dailyKindTestid(kind: "friend" | "queue"): string {
  return `daily-kind-${kind}`;
}
