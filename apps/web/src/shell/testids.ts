// The menus' shell's chrome (#3728, R3728000–R3728002, R3729001): no imports, so e2e's support code reads it.

export const menuShellTestid = {
  /** Around every menu screen; `data-board` while a board is on screen. */
  root: "menu-shell",
  /** The rail, or a phone's tab bar. */
  nav: "menu-shell-nav",
  home: "menu-shell-home",
  play: "menu-shell-play",
  collection: "menu-shell-collection",
  shop: "menu-shell-shop",
  /** Friends as a link to Play together (signed out). */
  friends: "menu-shell-friends",
  /** R3728002: this tab's queue search (`data-mode`, R3729001). */
  queue: "menu-shell-queue",
  /** In the queue banner: Cancel. */
  queueLeave: "menu-shell-queue-leave",
  /** R3729001: the time waited as m:ss. */
  queueClock: "menu-shell-queue-clock",
  /** R3729001: the expected wait, once the server has counted one. */
  queueWait: "menu-shell-queue-wait",
  /** R6371000: in the queue banner, the format badge of an All random search (none for All sets). */
  queueFormat: "menu-shell-queue-format",
  /** In the queue banner: why Cancel did not leave the search, while the refusal is on screen. */
  queueFailed: "menu-shell-queue-failed",
  /** R3792000: in the queue banner, that the wait's reads cannot reach the server. */
  queueUnreachable: "menu-shell-queue-unreachable",
} as const;
