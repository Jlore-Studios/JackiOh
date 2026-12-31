// Play together's chrome (#936, S8). The SPEC fixes the first ids of each group; the rest are this slice's.
// `e2e/support/testids.ts` mirrors the strings.

export const togetherTestid = {
  root: "together",
  addInput: "together-add-input",
  addSubmit: "together-add-submit",
  /** B55: the server's refusal. */
  addError: "together-add-error",
  addSent: "together-add-sent",
  error: "together-error",
  /** One per friend: `data-profile-id`, `data-status` (`offline|online|inMatch`), `data-watchable`. */
  friendRow: "together-friend-row",
  noFriends: "together-no-friends",
  /** A Challenge or Daily row's primary: `data-action` (`challenge|daily`), `data-live`. */
  challenge: "together-challenge",
  /** R3732002: a watchable row's primary Watch: `data-route`. */
  watch: "together-watch",
  /** R3732002: Join an online friend's open lobby: `data-route`. */
  join: "together-join",
  /** R3732002: the ⋯ menu's Daily challenge, Watch and the menu's own button, with the unread count on it. */
  daily: "together-daily",
  watchItem: "together-watch-item",
  menu: "together-menu",
  menuUnread: "together-menu-unread",
  /** R3732002: the search, a group (`data-group`: `requests|inGame|online|offline`) and Offline's toggle. */
  search: "together-search",
  group: "together-group",
  offlineToggle: "together-offline-toggle",
  /** R2615000: the Watching panel's note that friends may always watch, and how to stop one. */
  watchingNote: "together-watching-note",
  chatOpen: "together-chat-open",
  /** R3730005: a 1v1 lobby with the friend invited. */
  lobby: "together-lobby",
  unread: "together-unread",
  remove: "together-remove",
  block: "together-block",
  /** Block's inline question; Remove asks nothing (R2119000). */
  confirm: "together-confirm",
  keep: "together-keep",
  /** `data-direction` (`incoming|outgoing`), `data-request-id`. */
  requestRow: "together-request-row",
  requestAccept: "together-request-accept",
  requestDecline: "together-request-decline",
  requestCancel: "together-request-cancel",
  requestBlock: "together-request-block",
  blockedRow: "together-blocked-row",
  unblock: "together-unblock",
  challengeForm: "together-challenge-form",
  /** #3727: Live or Daily; the form carries `data-kind`. */
  challengeKind: "together-challenge-kind",
  challengeLiveRefusal: "together-challenge-live-refusal",
  challengeDeck: "together-challenge-deck",
  challengeTrio: "together-challenge-trio",
  challengeLean: "together-challenge-lean",
  /** R6371000: a live All random challenge's Format pick, a select. */
  challengeFormat: "together-challenge-format",
  challengeSend: "together-challenge-send",
  challengeClose: "together-challenge-close",
  challengeError: "together-challenge-error",
  challengeDecksRetry: "together-challenge-decks-retry",
  /** Open challenges sent: `data-challenge-id`, `data-room-code`. */
  outgoingChallenge: "together-outgoing-challenge",
  /** R8361002: a Rush battle challenge the player sent, with its Cancel. */
  outgoingRush: "together-outgoing-rush",
  cancelRush: "together-cancel-rush",
  /** R8361002: the ⋯ menu's Rush battle. */
  rush: "together-rush",
  cancelChallenge: "together-cancel-challenge",
  sharedRow: "together-shared-row",
  sharedOpen: "together-shared-open",
  noShared: "together-no-shared",
  /** #1568: a failed shared list offers Try again. */
  sharedError: "together-shared-error",
  sharedRetry: "together-shared-retry",
  friendsError: "together-friends-error",
  friendsRetry: "together-friends-retry",
  /** R3732000: Recently played: a row per opponent (`data-profile-id`), its Add friend, empty and failed reads. */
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

export function challengeKindTestid(kind: "live" | "daily" | "rush"): string {
  return `together-challenge-kind-${kind}`;
}

export function challengeModeTestid(mode: "bo1" | "bo3" | "random" | "jlards"): string {
  return `together-challenge-mode-${mode}`;
}

export const chatTestid = {
  panel: "chat-panel",
  input: "chat-input",
  send: "chat-send",
  /** One per message: `data-message-id`, `data-from` (`you|friend`). */
  message: "chat-message",
  close: "chat-close",
  error: "chat-error",
  join: "chat-join",
  /** #1898: a failed read. */
  readError: "chat-read-error",
  retry: "chat-retry",
  earlier: "chat-earlier",
  report: "chat-report",
  reportReason: "chat-report-reason",
  reportSend: "chat-report-send",
  reported: "chat-reported",
  /** R2120000: `data-state` (`sending|failed`), `data-from="you"`. */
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
  /** #9582: the panel's code did not load: the words, Try again, and on an outdated build Reload (R9582000). */
  loadFailed: "friends-load-failed",
  loadRetry: "friends-load-retry",
  reload: "friends-reload",
  copy: "friends-copy",
  error: "friends-error",
  listError: "friends-list-error",
  listRetry: "friends-list-retry",
  all: "friends-all",
} as const;

export const challengeToastTestid = {
  /** One per incoming challenge: `data-challenge-id`, `data-room-code`, `data-mode`. */
  toast: "challenge-toast",
  accept: "challenge-toast-accept",
  decline: "challenge-decline",
  deck: "challenge-toast-deck",
  /** R2031000: "More cards from" (R924000), a select. */
  lean: "challenge-toast-lean",
  /** R6371000: the challenger's Format pick, a read-only select, `data-pick`. */
  format: "challenge-toast-format",
  /** R767: `/play` with the room's code filled in, after a refused join. */
  lobby: "challenge-toast-lobby",
  error: "challenge-toast-error",
  /** R1831000: the decks would not read: the notice, and its Try again. */
  decksFailed: "challenge-toast-decks-failed",
  decksRetry: "challenge-toast-decks-retry",
  /** R3729002: sends the toast away; the challenge stays in the inbox until it is answered or lapses. */
  later: "challenge-toast-later",
} as const;

export const watchTestid = {
  /** `data-connection` (`connecting|open|closed|refused|elsewhere`, R7241000). */
  screen: "watch-screen",
  waiting: "watch-waiting",
  refused: "watch-refused",
  /** R7241000: the notice that the game is being watched in another tab or on another device. */
  elsewhere: "watch-elsewhere",
  /** #1599: the sentence that stands in for the wait once the reopens ran out before any view. */
  gone: "watch-gone",
  status: "watch-status",
  back: "watch-back",
  /** #1570: "Reconnect now", once the reopens ran out on a game still running. */
  reconnect: "watch-reconnect",
  /** #2974: counted down from the newest frame's clockMs. */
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

/** R8361002: a friend's challenge to a Rush battle, and the way to the battle the player is in. */
export const rushToastTestid = {
  toast: "rush-toast",
  accept: "rush-toast-accept",
  decline: "rush-toast-decline",
  later: "rush-toast-later",
  error: "rush-toast-error",
  battle: "rush-toast-battle",
  go: "rush-toast-go",
} as const;
