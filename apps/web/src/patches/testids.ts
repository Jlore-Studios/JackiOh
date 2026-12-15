// Test ids of the Patch notes page and the History section (R388, R507, R724000). Every id starts with
// `patch-`, never `card-` or `hand-card-`, so no board selector can resolve to one of them.

export const patchTestid = {
  /** routes/patch-notes.tsx */
  screen: "patch-notes-screen",
  loading: "patch-notes-loading",
  error: "patch-notes-error",
  retry: "patch-notes-retry",
  empty: "patch-notes-empty",
  /** `data-set` its id (R724000). */
  set: "patch-set",
  setToggle: "patch-set-toggle",
  technical: "patch-technical",
  /** R1369000 */
  technicalLog: "patch-technical-log",
  /** `data-version` its version; its micro patches sit inside it (R3012000). */
  patch: "patch-entry",
  /** R3012000, R3944001: inside the entry that holds it (or in `pending`), `data-version` its version. */
  micro: "patch-micro",
  /** R3944001: above the release lines. */
  pending: "patch-pending",
  /** R3944001: how many snapshots it rolls up. */
  rollup: "patch-rollup",
  /** R3012000: a `<nav>`. */
  legend: "patch-legend",
  /** `data-set` its id. */
  legendLine: "patch-legend-line",
  /** `data-version` its version, `data-tier` its tier. */
  legendLink: "patch-legend-link",
  /** On a phone. */
  legendToggle: "patch-legend-toggle",
  /** `data-version` the patch. */
  legendMicros: "patch-legend-micros",
  /** #2681, R3012001: `data-version` its version, `data-major` "true" for a major's poster. */
  releaseArt: "patch-release-art",
  /** R724001 */
  note: "patch-note",
  /** `data-section` its key. */
  noteSection: "patch-note-section",
  toggle: "patch-toggle",
  cards: "patch-cards",
  cardsLoading: "patch-cards-loading",
  /** The page-wide card details read failed; the list stays up (R388). */
  defsError: "patch-defs-error",
  defsRetry: "patch-defs-retry",
  cardsError: "patch-cards-error",
  cardsRetry: "patch-cards-retry",
  filter: "patch-filter",
  noMatch: "patch-no-match",
  /** `data-card` its id. */
  changedCard: "patch-changed-card",
  /** Changes a face does not print, `data-card` its id. */
  dataOnly: "patch-data-only",
  /** `data-group` its label. */
  addedGroup: "patch-added-group",
  /** `data-card` its id. */
  removed: "patch-removed",
  /** `data-card` its id. */
  openCard: "patch-open-card",
  /** #2052: while a card opened from a patch loads, or after it failed. */
  opening: "patch-opening",
  openingLoading: "patch-opening-loading",
  openingError: "patch-opening-error",
  openingRetry: "patch-opening-retry",
  openingClose: "patch-opening-close",
  /** `data-field` the field. */
  change: "patch-change",
  /** In the card detail view. */
  history: "patch-history",
  historyToggle: "patch-history-toggle",
  historyLoading: "patch-history-loading",
  historyError: "patch-history-error",
  historyRetry: "patch-history-retry",
  historyEmpty: "patch-history-empty",
  historyUnchanged: "patch-history-unchanged",
  /** `data-version` and `data-kind`. */
  historyEntry: "patch-history-entry",
} as const;
