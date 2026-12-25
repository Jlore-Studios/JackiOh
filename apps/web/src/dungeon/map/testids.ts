// The run's map, tiles and run-over screens' `data-testid`s (DR14 part F, #2707), each prefixed `dungeon-`. An indexed
// id's number is the source array's own index, so an action's `index` is the test id's number.

export const dungeonMapTestid = {
  screen: "dungeon-run",
  body: "dungeon-run-body",
  /** The HUD, on every screen. */
  hud: "dungeon-run-hud",
  /** B30: HP over the run's max. */
  hp: "dungeon-run-hp",
  coins: "dungeon-run-coins",
  tickets: "dungeon-run-tickets",
  deckSize: "dungeon-run-deck-size",
  artifacts: "dungeon-run-artifacts",
  hudArtifact: (index: number): string => `dungeon-run-artifact-${String(index)}`,
  score: "dungeon-run-score",
  /** #3501: the HUD's Your run button, which opens the panel; the panel's ids follow. */
  yourRun: "dungeon-run-your-run",
  panel: "dungeon-run-panel",
  panelClose: "dungeon-run-panel-close",
  panelSeed: "dungeon-run-panel-seed",
  panelSeedCopy: "dungeon-run-panel-seed-copy",
  panelDeck: "dungeon-run-panel-deck",
  panelCard: (index: number): string => `dungeon-run-panel-card-${String(index)}`,
  panelArtifacts: "dungeon-run-panel-artifacts",
  panelArtifact: (index: number): string => `dungeon-run-panel-artifact-${String(index)}`,
  panelBlessings: "dungeon-run-panel-blessings",
  panelBlessing: (index: number): string => `dungeon-run-panel-blessing-${String(index)}`,
  panelCurses: "dungeon-run-panel-curses",
  panelCurse: (index: number): string => `dungeon-run-panel-curse-${String(index)}`,
  refusal: "dungeon-run-refusal",
  /** B27: the current act's map. */
  map: "dungeon-run-map",
  mapRow: (row: number): string => `dungeon-run-map-row-${String(row)}`,
  mapNode: (row: number, col: number): string => `dungeon-run-map-node-${String(row)}-${String(col)}`,
  /** B27: where the player stands, inside the current node. */
  mapCurrent: "dungeon-run-map-current",
  /** #3587: the climbing-path graph holding every line and badge. */
  mapGraph: "dungeon-run-map-graph",
  /** By row, column and next-row index. */
  mapEdge: (row: number, col: number, to: number): string => `dungeon-run-map-edge-${String(row)}-${String(col)}-${String(to)}`,
  mapTip: (row: number, col: number): string => `dungeon-run-map-tip-${String(row)}-${String(col)}`,
  mapLegend: "dungeon-run-map-legend",
  mapLegendItem: (kind: string): string => `dungeon-run-map-legend-${kind}`,
  /** B27: a boss's preseeded relic. */
  mapArtifact: (row: number, col: number): string => `dungeon-run-map-artifact-${String(row)}-${String(col)}`,
  /** #3586: a fight node's enemy tier. */
  mapTier: (row: number, col: number): string => `dungeon-run-map-tier-${String(row)}-${String(col)}`,
  /** B28: the reward screen, its dropped relic and the four packs. */
  reward: "dungeon-run-reward",
  rewardArtifact: "dungeon-run-reward-artifact",
  artifactTake: "dungeon-run-artifact-take",
  artifactLeave: "dungeon-run-artifact-leave",
  packs: "dungeon-run-packs",
  pack: (index: number): string => `dungeon-run-pack-${String(index)}`,
  /** #3588: the pack object drawn on one pack's button, by its place in the reward's list. */
  packObject: (index: number): string => `dungeon-run-pack-object-${String(index)}`,
  /** #3588: the sealed pack tearing open before its keep. */
  packTear: "dungeon-run-pack-tear",
  /** #3588: the pack object the sealed tear wears: the chosen pack's look. */
  packTearObject: "dungeon-run-pack-tear-object",
  /** #3588: the kept count, like "2 of 3 kept". */
  packCounter: "dungeon-run-pack-counter",
  packScreen: "dungeon-run-pack",
  packCard: (id: string): string => `dungeon-run-pack-card-${id}`,
  packKeep: "dungeon-run-pack-keep",
  /** B28: keep none, with a Skip passive. */
  packSkip: "dungeon-run-pack-skip",
  /** B29: extraction after a mini-boss. */
  extractCard: "dungeon-run-extract-card",
  extractCardChoice: (index: number): string => `dungeon-run-extract-card-${String(index)}`,
  /** B29: extraction after the final boss. */
  extractArtifact: "dungeon-run-extract-artifact",
  extractArtifactChoice: (index: number): string => `dungeon-run-extract-artifact-${String(index)}`,
  extractNone: "dungeon-run-extract-none",
  /** B30: the shop. */
  shop: "dungeon-run-shop",
  shopStock: (index: number): string => `dungeon-run-shop-stock-${String(index)}`,
  shopBuy: (index: number): string => `dungeon-run-shop-buy-${String(index)}`,
  /** #9338: the control that picks what a tap on the deck does; only the picked action's card ids are drawn. */
  shopActions: "dungeon-run-shop-actions",
  shopAction: (action: "remove" | "radiant" | "buff"): string => `dungeon-run-shop-action-${action}`,
  shopRemove: (index: number): string => `dungeon-run-shop-remove-${String(index)}`,
  shopRadiant: (index: number): string => `dungeon-run-shop-radiant-${String(index)}`,
  shopBuff: (index: number): string => `dungeon-run-shop-buff-${String(index)}`,
  shopLevel: (index: number): string => `dungeon-run-shop-level-${String(index)}`,
  /** B30: a relic at its highest level shows this note in place of its Level up button. */
  shopLevelMax: (index: number): string => `dungeon-run-shop-level-max-${String(index)}`,
  shopLeave: "dungeon-run-shop-leave",
  /** B30: the campfire. */
  campfire: "dungeon-run-campfire",
  campfireMaxHp: "dungeon-run-campfire-max-hp",
  campfireActions: "dungeon-run-campfire-actions",
  campfireAction: (action: "remove" | "radiant" | "buff"): string => `dungeon-run-campfire-action-${action}`,
  campfireRadiant: (index: number): string => `dungeon-run-campfire-radiant-${String(index)}`,
  campfireBuff: (index: number): string => `dungeon-run-campfire-buff-${String(index)}`,
  /** B30: toggle a deck card for removal. */
  campfireRemoveCard: (index: number): string => `dungeon-run-campfire-remove-card-${String(index)}`,
  campfireRemove: "dungeon-run-campfire-remove",
  /** B30: the event. */
  event: "dungeon-run-event",
  eventOption: (index: number): string => `dungeon-run-event-option-${String(index)}`,
  /** B30: the shrine. */
  shrine: "dungeon-run-shrine",
  shrineOffer: (index: number): string => `dungeon-run-shrine-offer-${String(index)}`,
  shrineLeave: "dungeon-run-shrine-leave",
  /** B31: the run-over screen. */
  runOver: "dungeon-run-over",
  endScore: "dungeon-run-end-score",
  endTime: "dungeon-run-end-time",
  endTurns: "dungeon-run-end-turns",
  endEmbers: "dungeon-run-end-embers",
  /** #3501: the run's seed. */
  endSeed: "dungeon-run-end-seed",
  extractedCards: "dungeon-run-extracted-cards",
  extractedArtifacts: "dungeon-run-extracted-artifacts",
  /** B31: by its `RunStats` key. */
  stat: (key: string): string => `dungeon-run-stat-${key}`,
  /** B31: start over; part D clears the finished run. */
  newRun: "dungeon-run-new",
  statsLink: "dungeon-run-stats-link",
  /** #4742: out to the Play menu; the run stays saved. */
  mainMenu: "dungeon-run-main-menu",
} as const;
