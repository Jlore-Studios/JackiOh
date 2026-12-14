// R7325000: the one toast stack's test ids. Each toast keeps its own id on its card (a challenge's, an invite's,
// the feed's, Undo's, the deck editor's status) and on its answers; every card is a `.toast` with `data-toast`, its kind.

export const toastTestid = {
  /** The window's stack, or a dialog's own (`data-scope`: `window` or `dialog`). */
  host: "toast-host",
  /** A card's ✕ when its toast names no id of its own. */
  dismiss: "toast-dismiss",
  /** "N more": how many wait behind the shown cards. */
  more: "toast-more",
} as const;
