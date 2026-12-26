// The inbox's browser-test contract (R3729002). It imports nothing, so `e2e/support/testids.ts` can mirror the
// strings. A row carries `data-kind` (`challenge|invite|dailyMove|dailyChallenge|request|replay`) and
// `data-key`; Accept, Decline and Open stand on more than one kind of row, told apart by `data-kind`.
// R4039001: the Recent section's rows (`recentRow`) carry `data-kind` (the feed's kind: `dailyMove|dailyEnded|
// dailyChallenge|dailyAnswered|friendRequest|friendAccepted|lobbyInvite|replayShared`) and `data-unread`.

export const inboxTestid = {
  bell: "inbox-bell",
  badge: "inbox-badge",
  panel: "inbox-panel",
  close: "inbox-close",
  item: "inbox-item",
  empty: "inbox-empty",
  /** R5857000: a list never answered is still on its first read. */
  checking: "inbox-checking",
  /** R5857000: the lists never answered whose read failed, named, with `retry`. */
  unchecked: "inbox-unchecked",
  retry: "inbox-retry",
  left: "inbox-left",
  /** R9175000: a daily challenge row's format badge (none for All sets). */
  format: "inbox-format",
  accept: "inbox-accept",
  lobby: "inbox-lobby",
  decline: "inbox-decline",
  join: "inbox-join",
  dismiss: "inbox-dismiss",
  play: "inbox-play",
  open: "inbox-open",
  watch: "inbox-watch",
  error: "inbox-error",
  /** R3729002: a challenge row's decks would not read: the notice, and its Try again. */
  decksFailed: "inbox-decks-failed",
  decksRetry: "inbox-decks-retry",
  /** R4039001: the bell's dot, when the feed holds unread rows and nothing is counted on the badge. */
  dot: "inbox-dot",
  recent: "inbox-recent",
  recentRow: "inbox-recent-row",
  recentDot: "inbox-recent-dot",
  recentOpen: "inbox-recent-open",
  recentEmpty: "inbox-recent-empty",
  recentError: "inbox-recent-error",
  recentRetry: "inbox-recent-retry",
  older: "inbox-older",
  /** R4039001: an older page that would not read: the notice in Show older's place, and its Try again. */
  olderError: "inbox-older-error",
  olderRetry: "inbox-older-retry",
  toast: "notification-toast",
  toastOpen: "notification-toast-open",
  toastDismiss: "notification-toast-dismiss",
} as const;
