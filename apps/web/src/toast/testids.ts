// R7325000: the toast stack's own test ids; each toast keeps its own on its card, a `.toast` with `data-toast`.

export const toastTestid = {
  /** The window's stack, or a dialog's own (`data-scope`: `window` or `dialog`). */
  host: "toast-host",
  /** A card's ✕ when its toast names no id of its own. */
  dismiss: "toast-dismiss",
  /** "N more": how many wait behind the shown cards. */
  more: "toast-more",
} as const;
