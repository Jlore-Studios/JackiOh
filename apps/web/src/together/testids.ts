// Play together's chrome (#936, SPEC S8): the friends page, the chat panel and the Friends button's
// panel, the challenge toast, the watch screen and the replay share. The SPEC fixes the
// first ids of each group; the rest are this slice's. `e2e/support/testids.ts` mirrors the strings.

export const togetherTestid = {
  root: "together",
  addInput: "together-add-input",
  addSubmit: "together-add-submit",
  /** B55: the server's refusal of an add. */
  addError: "together-add-error",
  addSent: "together-add-sent",
  error: "together-error",
  /** One per friend: `data-profile-id`, `data-status` (`offline|online|inMatch`), `data-watchable`. */
  friendRow: "together-friend-row",
  noFriends: "together-no-friends",
  /** The primary button of a Challenge or a Daily row: `data-action` (`challenge|daily`), `data-live`. */
  challenge: "together-challenge",
  /** R3732002: the primary Watch of a row in a game the player may watch: `data-route`. */
  watch: "together-watch",
  /** R3732002: the primary Join of an online friend's open lobby: `data-route`. */
  join: "together-join",
  /** R3732002: the ⋯ menu's Daily challenge, Watch and the menu's own button, with the unread count on it. */
  daily: "together-daily",
  watchItem: "together-watch-item",
  menu: "together-menu",
  menuUnread: "together-menu-unread",
  /** R3732002: the search over the list, a group (`data-group`: `requests|inGame|online|offline`) and Offline's toggle. */
  search: "together-search",
  group: "together-group",
  offlineToggle: "together-offline-toggle",
  /** R2615000: the Watching panel's note that friends may always watch, and how to stop one. */
  watchingNote: "together-watching-note",
  chatOpen: "together-chat-open",
  /** R3730005: a 1v1 lobby made with the friend invited into it. */
  lobby: "together-lobby",
  unread: "together-unread",
  remove: "together-remove",
  block: "together-block",
  /** Block's inline question; Remove asks nothing (R2119000). */
  confirm: "together-confirm",
  keep: "together-keep",
  /** One per request: `data-direction` (`incoming|outgoing`), `data-request-id`. */
  requestRow: "together-request-row",
  requestAccept: "together-request-accept",
  requestDecline: "together-request-decline",
  requestCancel: "together-request-cancel",
  requestBlock: "together-request-block",
  blockedRow: "together-blocked-row",
  unblock: "together-unblock",
  challengeForm: "together-challenge-form",
  /** #3727: Live or Daily, a segmented control; the form carries `data-kind`. */
  challengeKind: "together-challenge-kind",
  /** Why Live can't be played now. */
  challengeLiveRefusal: "together-challenge-live-refusal",
  challengeDeck: "together-challenge-deck",
  challengeTrio: "together-challenge-trio",
  challengeLean: "together-challenge-lean",
  challengeSend: "together-challenge-send",
  challengeClose: "together-challenge-close",
  challengeError: "together-challenge-error",
  challengeDecksRetry: "together-challenge-decks-retry",
  /** One per open challenge this account sent: `data-challenge-id`, `data-room-code`. */
  outgoingChallenge: "together-outgoing-challenge",
  cancelChallenge: "together-cancel-challenge",
  /** One per replay shared with this account: `data-match-id`. */
  sharedRow: "together-shared-row",
  sharedOpen: "together-shared-open",
  noShared: "together-no-shared",
  /** #1568: a failed shared list offers Try again beside the alert. */
  sharedRetry: "together-shared-retry",
  friendsError: "together-friends-error",
  friendsRetry: "together-friends-retry",
  /** R3732000: Recently played: one row per opponent (`data-profile-id`), its Add friend, and the empty and failed reads. */
  recentRow: "together-recent-row",
  recentAdd: "together-recent-add",
  noRecent: "together-no-recent",
  recentError: "together-recent-error",
  recentRetry: "together-recent-retry",
  noBlocked: "together-no-blocked",
  noRequests: "together-no-requests",
} as const;

/** R3732002: one tab of the Friends page. */
export function togetherTabTestid(section: string): string {
  return `together-tab-${section}`;
}

export function challengeKindTestid(kind: "live" | "daily"): string {
  return `together-challenge-kind-${kind}`;
}

export function challengeModeTestid(mode: "bo1" | "bo3" | "random"): string {
  return `together-challenge-mode-${mode}`;
}

export const chatTestid = {
  /** `data-friend-id`. */
  panel: "chat-panel",
  input: "chat-input",
  send: "chat-send",
  /** One per message: `data-message-id`, `data-from` (`you|friend`). */
  message: "chat-message",
  close: "chat-close",
  error: "chat-error",
  join: "chat-join",
  /** #1898: a failed read of the conversation. */
  readError: "chat-read-error",
  retry: "chat-retry",
  earlier: "chat-earlier",
  report: "chat-report",
  reportReason: "chat-report-reason",
  reportSend: "chat-report-send",
  reported: "chat-reported",
  /** R2120000: a send no answer has replaced yet: `data-state` (`sending|failed`), `data-from="you"`. */
  pending: "chat-pending",
  pendingRetry: "chat-pending-retry",
  pendingDiscard: "chat-pending-discard",
} as const;

/** #1831: the Friends button and its panel. */
export const friendsTestid = {
  button: "friends-button",
  badge: "friends-badge",
  panel: "friends-panel",
  close: "friends-close",
  copy: "friends-copy",
  /** A refusal of a request answered from the panel. */
  error: "friends-error",
  listError: "friends-list-error",
  listRetry: "friends-list-retry",
  /** The link to all of Play together. */
  all: "friends-all",
} as const;

export const challengeToastTestid = {
  /** One per incoming challenge: `data-challenge-id`, `data-room-code`, `data-mode`. */
  toast: "challenge-toast",
  accept: "challenge-toast-accept",
  decline: "challenge-decline",
  /** The deck or trio the toast joins with. */
  deck: "challenge-toast-deck",
  /** R2031000: an All random challenge's "More cards from" (R924000), a select. */
  lean: "challenge-toast-lean",
  /** R767: `/play` with the room's code filled in, after a refused join. */
  lobby: "challenge-toast-lobby",
  error: "challenge-toast-error",
  /** R3729002: sends the toast away; the challenge stays in the inbox until it is answered or lapses. */
  later: "challenge-toast-later",
} as const;

export const watchTestid = {
  /** `data-connection` (`connecting|open|closed|refused`). */
  screen: "watch-screen",
  waiting: "watch-waiting",
  refused: "watch-refused",
  /** #1599: the sentence that stands in for the wait once the reopens ran out before any view. */
  gone: "watch-gone",
  status: "watch-status",
  back: "watch-back",
  /** #1570: "Reconnect now", once the reopens ran out on a game still running. */
  reconnect: "watch-reconnect",
  /** The friend's turn clock, counted down from the newest frame's clockMs (#2974). */
  clock: "watch-clock",
} as const;

export const shareTestid = {
  open: "share-friend-open",
  /** One per friend: `data-profile-id`, `data-shared`. */
  option: "share-friend-option",
  unshare: "share-friend-unshare",
  none: "share-friend-none",
  error: "share-friend-error",
  /** #1691: after the first read of the friends failed, Try again reads them again. */
  retry: "share-friend-retry",
} as const;

/** R6063305: the Runs tab, a friend's run opened from it, and its "Play this seed" (R6063306). */
export const runsTestid = {
  /** One per kept run: `data-run-id`, `data-owner`. */
  row: "runs-row",
  open: "runs-open",
  none: "runs-none",
  retry: "runs-retry",
  view: "runs-view",
  back: "runs-back",
  playSeed: "runs-play-seed",
  /** The run's file does not fold on this build (an earlier patch, or a log it refuses). */
  unavailable: "runs-unavailable",
  /** The fights' results, one `fight` row each with `data-won`. */
  fights: "runs-fights",
  fight: "runs-fight",
  score: "runs-score",
} as const;

