// Test IDs for public statistics screen (R654).

export const statsTestid = {
  screen: "stats-screen",
  tabCards: "stats-tab-cards",
  /** R7364000. */
  cardsFailed: "stats-cards-failed",
  setsFailed: "stats-sets-failed",
  playersFailed: "stats-players-failed",
  experimentalFailed: "stats-experimental-failed",
  clearFilters: "stats-clear-filters",
  clearPlayerSearch: "stats-clear-player-search",
  tabPlayers: "stats-tab-players",
  /** R1966000: the Sets tab. */
  tabSets: "stats-tab-sets",
  /** R4678000: the Experimental tab and R4678001 its Running view; R5035000 its Iteration. */
  tabExperimental: "stats-tab-experimental",
  experimentalLine: "stats-experimental-line",
  runningTable: "stats-running-table",
  runningGrid: "stats-running-grid",
  runningSince: "stats-running-since",
  runningIteration: "stats-running-iteration",
  /** R4680000: the tab's views (R5040000: Major patch running, Historical, Versions) and Versions'; R5035000 its Iteration. */
  experimentalRunning: "stats-experimental-running",
  experimentalHistorical: "stats-experimental-historical",
  experimentalVersions: "stats-experimental-versions",
  versionsTable: "stats-versions-table",
  versionsGrid: "stats-versions-grid",
  versionsSpan: "stats-versions-span",
  versionsIteration: "stats-versions-iteration",
  versionsPastOnly: "stats-versions-past-only",
  /** R4681001: the Experimental tab's Hall of Fame view: its four sections, each entry's faces and balance line. */
  experimentalHall: "stats-experimental-hall",
  hallSection: "stats-hall-section",
  hallEntry: "stats-hall-entry",
  hallBefore: "stats-hall-before",
  hallAfter: "stats-hall-after",
  hallBalance: "stats-hall-balance",
  /** R4680001: an old version's drill-down. */
  versionDrillDown: "stats-version-drilldown",
  versionFaces: "stats-version-faces",
  versionFigures: "stats-version-figures",
  versionBefore: "stats-version-before",
  versionAfter: "stats-version-after",
  versionOpen: "stats-version-open",
  versionFailed: "stats-version-failed",
  setsLeaders: "stats-sets-leaders",
  setsTable: "stats-sets-table",
  setsRetry: "stats-sets-retry",
  /** R1994000: the Games panel. */
  gamesPanel: "stats-games-panel",
  gamesFew: "stats-games-few",
  gamesRetry: "stats-games-retry",
  /** R1973002: the patch bar; R3324000: its patch tabs (a Segmented's options) and a collecting patch's message. */
  patchBar: "stats-patch-bar",
  patchTab: "stats-patch-tab",
  patchPrevious: "stats-patch-previous",
  patchNext: "stats-patch-next",
  patchCollecting: "stats-patch-collecting",
  patchCollectingBack: "stats-patch-collecting-back",
  /** R4677001: the patch bar's Find a patch button and its dialog. */
  patchSearch: "stats-patch-search",
  patchSearchDialog: "stats-patch-search-dialog",
  patchSearchInput: "stats-patch-search-input",
  patchSearchLine: "stats-patch-search-line",
  patchSearchOption: "stats-patch-search-option",
  patchSearchNone: "stats-patch-search-none",
  patchSearchDevs: "stats-patch-search-devs",
  /** R4677000: the line under the bar when the address named a patch the server refused. */
  patchRefused: "stats-patch-refused",
  /** R3324001: the header's current patch. */
  currentPatch: "stats-current-patch",
  /** R5481000: the header's last-updated chip. */
  lastUpdated: "stats-last-updated",
  /** R5274000: a dev account's Fetch live. */
  fetchLive: "stats-fetch-live",
  /** R7324000: the patch the figures were collected on, while another (R3447000). */
  collectedOn: "stats-collected-on",
  /** R7324000: a dev account's Advanced. */
  advancedToggle: "stats-advanced-toggle",
  advancedCount: "stats-advanced-count",
  advancedPanel: "stats-advanced-panel",
  advancedReset: "stats-advanced-reset",
  searchInput: "stats-search-input",
  cardsTable: "stats-cards-table",
  cardsGrid: "stats-cards-grid",
  /** #7840: the printed key under the Cards table to its Tier, Adjusted and Decisiveness headers. */
  cardsLegend: "stats-cards-legend",
  cardsLegendTier: "stats-cards-legend-tier",
  cardsLegendAdjusted: "stats-cards-legend-adjusted",
  cardsLegendDecisiveness: "stats-cards-legend-decisiveness",
  /** R10172000: the printed key under each Running and Versions table and grid, to its Iteration and Decisiveness headers. */
  runningLegend: "stats-running-legend",
  runningLegendIteration: "stats-running-legend-iteration",
  runningLegendDecisiveness: "stats-running-legend-decisiveness",
  /** R10172000: the picked Experimental view's explanation, printed under its switch. */
  experimentalViewExplanation: "stats-experimental-view-explanation",
  /** R8229000: Advanced's Tokens group and its Hide, Show and Only segments. */
  tokensHide: "stats-tokens-hide",
  tokensShow: "stats-tokens-show",
  tokensOnly: "stats-tokens-only",
  /** R4552001: a card row's and the card detail's decisiveness. */
  decisivenessCell: "stats-decisiveness-cell",
  cardStatsDecisiveness: "inspect-stats-decisiveness",
  /** R3324003: the Columns switches. */
  columnGames: "stats-column-games",
  columnDecisiveness: "stats-column-decisiveness",
  columnWinRate: "stats-column-win-rate",
  columnPlayRate: "stats-column-play-rate",
  /** R5694002: the Traits filter's row and each of its buttons (`data-trait` names which). */
  traitsRow: "stats-traits-row",
  traitToggle: "stats-trait-toggle",
  viewTable: "stats-view-table",
  viewGrid: "stats-view-grid",
  /** R4673001: the Cards tab's Face control. */
  faceAll: "stats-face-all",
  faceNormal: "stats-face-normal",
  faceRadiant: "stats-face-radiant",
  sortSelect: "stats-sort-select",
  sortDir: "stats-sort-dir",
  modeSelect: "stats-mode-select",
  /** R2777000: a card row's adjusted win rate. */
  adjustedCell: "stats-adjusted-cell",
  /** R5037000: a Running or Versions row's win rate and play rate. */
  winRateCell: "stats-win-rate-cell",
  playRateCell: "stats-play-rate-cell",
  /** R3185000: the card detail's Statistics panel's tier chip and adjusted win rate (beside `INSPECT_STATS`). */
  cardStatsTier: "inspect-stats-tier",
  cardStatsAdjusted: "inspect-stats-adjusted",
  /** R3447000: the card detail's Statistics panel's patch its figures were collected on. */
  cardStatsPatch: "inspect-stats-patch",
  /** R9151000 */
  fromBefore: "stats-from-before",
  /** R6823000: the card detail's Statistics panel's AI competence. */
  cardStatsAiCompetence: "inspect-stats-ai-competence",
  /** R7324001: a row's AI competence, the table's header, and the drill-down's. */
  aiCompetenceCell: "stats-ai-competence-cell",
  aiCompetenceHeader: "stats-ai-competence-header",
  drillDownCompetence: "stats-drill-down-competence",
  /** R3022000: a card's tier (a table row's or a grid item's). */
  tierCell: "stats-tier-cell",
  /** R3184001: under a tier, with the ranges shown, the share of the card's Adjusted range inside it. */
  tierFit: "stats-tier-fit",
  /** R2895000: the Cards tab's Show 95% ranges toggle and a row's two ranges. */
  rangesToggle: "stats-ranges-toggle",
  adjustedRange: "stats-adjusted-range",
  winRateRange: "stats-win-rate-range",
  playersTable: "stats-players-table",
  playersPager: "stats-players-pager",
  playersPrev: "stats-players-prev",
  playersNext: "stats-players-next",
  drillDownModal: "stats-drill-down-modal",
  drillDownClose: "stats-drill-down-close",
  drillDownRadiantToggle: "stats-drill-down-radiant-toggle",
  drillDownRadiantFace: "stats-drill-down-radiant-face",
  drillDownAlmanac: "stats-drill-down-almanac",
  drillDownTokens: "stats-drill-down-tokens",
  /** R4673001: the drill-down's Normal, Radiant and gap line, and the face its details read. */
  drillDownFaceLine: "stats-drill-down-face-line",
  drillDownFaceNormal: "stats-drill-down-face-normal",
  drillDownFaceRadiant: "stats-drill-down-face-radiant",
  drillDownFaceGap: "stats-drill-down-face-gap",
  drillDownFaceShown: "stats-drill-down-face-shown",
  // R4676001: the drill-down's Extended statistics toggle and panel.
  extendedToggle: "stats-extended-toggle",
  extendedPanel: "stats-extended-panel",
  extendedChoicesTab: "stats-extended-choices-tab",
  extendedFacesTab: "stats-extended-faces-tab",
  extendedChoices: "stats-extended-choices",
  /** R5695000: what a choice's tier is read against. */
  extendedChoicesNote: "stats-extended-choices-note",
  extendedKind: "stats-extended-kind",
  extendedRow: "stats-extended-row",
  extendedUses: "stats-extended-uses",
  extendedTier: "stats-extended-tier",
  // R4679001: the panel's Outputs: its segment, its table and each row, which opens that output.
  extendedOutputsTab: "stats-extended-outputs-tab",
  /** R5692000: the Outcomes segment. */
  extendedOutcomesTab: "stats-extended-outcomes-tab",
  extendedOutputs: "stats-extended-outputs",
  extendedOutputRow: "stats-extended-output-row",
  // R5697000: the Relevant only and All switch, its hidden rows' line and the message when it hid every row.
  extendedRelevantOnly: "stats-extended-relevant-only",
  extendedAllRows: "stats-extended-all-rows",
  extendedHiddenRows: "stats-extended-hidden-rows",
  extendedShowAll: "stats-extended-show-all",
  extendedNoneRelevant: "stats-extended-none-relevant",
  // R4707002: the Outputs segment's rolled outcomes: a table per kind (its `data-kind`) and each row.
  extendedRolled: "stats-extended-rolled",
  extendedRolledRow: "stats-extended-rolled-row",
  /** R8850003: Outcomes' line while no outcome came up, or none has enough games. */
  extendedOutcomesFew: "stats-extended-outcomes-few",
  /** R3887000: the Cards tab's Plain text button and the plain text it shows. */
  plainTextToggle: "stats-plain-text-toggle",
  plainCard: "stats-plain-card",
  drillDownPlain: "stats-drill-down-plain",
  drillDownRefs: "stats-drill-down-refs",
  drillDownRef: "stats-drill-down-ref",
} as const;
