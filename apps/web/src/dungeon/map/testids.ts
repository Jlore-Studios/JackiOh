// A dungeon run's map, tiles and run-over screens' `data-testid` vocabulary (DR14 part F,
// #2707): every id is prefixed `dungeon-`, as each part of the dungeon run keeps its own in its
// directory. Indexed entries take the source array's own index, so an action's `index` is the
// test id's number.

export const dungeonMapTestid = {
  /** The run screen itself, in every phase but `fight`. */
  screen: "dungeon-run",
  /** The phase's body, under the HUD. */
  body: "dungeon-run-body",
  /** The HUD, on every screen. */
  hud: "dungeon-run-hud",
  /** B30: HP over the run's max. */
  hp: "dungeon-run-hp",
  /** B30: Coins. */
  coins: "dungeon-run-coins",
  /** B30: Tickets. */
  tickets: "dungeon-run-tickets",
  /** The deck's size. */
  deckSize: "dungeon-run-deck-size",
  /** The relics held. */
  artifacts: "dungeon-run-artifacts",
  /** One relic held, by its place in the run's list. */
  hudArtifact: (index: number): string => `dungeon-run-artifact-${String(index)}`,
  /** The score so far. */
  score: "dungeon-run-score",
  /** #3501: the HUD's Your run button, which opens the panel. */
  yourRun: "dungeon-run-your-run",
  /** #3501: the Your run panel. */
  panel: "dungeon-run-panel",
  /** #3501: the panel's ✕. */
  panelClose: "dungeon-run-panel-close",
  /** #3501: the run's seed, in the panel. */
  panelSeed: "dungeon-run-panel-seed",
  /** #3501: the panel's button that copies the seed. */
  panelSeedCopy: "dungeon-run-panel-seed-copy",
  /** #3501: the panel's deck grid. */
  panelDeck: "dungeon-run-panel-deck",
  /** #3501: one deck card in the panel, by its place in the deck. */
  panelCard: (index: number): string => `dungeon-run-panel-card-${String(index)}`,
  /** #3501: the relics the panel lists. */
  panelArtifacts: "dungeon-run-panel-artifacts",
  /** #3501: one relic in the panel, by its place in the run's list. */
  panelArtifact: (index: number): string => `dungeon-run-panel-artifact-${String(index)}`,
  /** #3501: the blessings the panel lists. */
  panelBlessings: "dungeon-run-panel-blessings",
  /** #3501: one blessing in the panel, by its place in the run's list. */
  panelBlessing: (index: number): string => `dungeon-run-panel-blessing-${String(index)}`,
  /** #3501: the curses the panel lists. */
  panelCurses: "dungeon-run-panel-curses",
  /** #3501: one curse in the panel, by its place in the run's list. */
  panelCurse: (index: number): string => `dungeon-run-panel-curse-${String(index)}`,
  /** The run's refusal of the last action; role="alert". */
  refusal: "dungeon-run-refusal",
  /** B27: the current act's map. */
  map: "dungeon-run-map",
  /** One map row, by its absolute row. */
  mapRow: (row: number): string => `dungeon-run-map-row-${String(row)}`,
  /** One map node, by its absolute row and column. */
  mapNode: (row: number, col: number): string => `dungeon-run-map-node-${String(row)}-${String(col)}`,
  /** B27: where the player stands, inside the current node. */
  mapCurrent: "dungeon-run-map-current",
  /** #3587: the climbing-path graph holding every line and badge. */
  mapGraph: "dungeon-run-map-graph",
  /** #3587: one line joining a node to one of the next row's it leads to, by row, column and next-row index. */
  mapEdge: (row: number, col: number, to: number): string => `dungeon-run-map-edge-${String(row)}-${String(col)}-${String(to)}`,
  /** #3587: a node's details tip, by its row and column. */
  mapTip: (row: number, col: number): string => `dungeon-run-map-tip-${String(row)}-${String(col)}`,
  /** #3587: the legend naming the node kinds. */
  mapLegend: "dungeon-run-map-legend",
  /** #3587: one legend entry, by node kind. */
  mapLegendItem: (kind: string): string => `dungeon-run-map-legend-${kind}`,
  /** B27: a boss's preseeded relic, by its node's absolute row and column. */
  mapArtifact: (row: number, col: number): string => `dungeon-run-map-artifact-${String(row)}-${String(col)}`,
  /** #3586: a fight node's enemy tier, by its node's absolute row and column. */
  mapTier: (row: number, col: number): string => `dungeon-run-map-tier-${String(row)}-${String(col)}`,
  /** B28: the reward screen. */
  reward: "dungeon-run-reward",
  /** B28: the artifact the fight dropped. */
  rewardArtifact: "dungeon-run-reward-artifact",
  /** B28: take the dropped relic. */
  artifactTake: "dungeon-run-artifact-take",
  /** B28: leave the dropped relic. */
  artifactLeave: "dungeon-run-artifact-leave",
  /** B28: the four packs. */
  packs: "dungeon-run-packs",
  /** B28: one pack, by its place in the reward's list. */
  pack: (index: number): string => `dungeon-run-pack-${String(index)}`,
  /** #3588: the pack object drawn on one pack's button, by its place in the reward's list. */
  packObject: (index: number): string => `dungeon-run-pack-object-${String(index)}`,
  /** #3588: the sealed pack tearing open before its keep. */
  packTear: "dungeon-run-pack-tear",
  /** #3588: the pack object the sealed tear wears: the chosen pack's look. */
  packTearObject: "dungeon-run-pack-tear-object",
  /** #3588: the kept count, like "2 of 3 kept". */
  packCounter: "dungeon-run-pack-counter",
  /** B28: the opened pack's cards. */
  packScreen: "dungeon-run-pack",
  /** B28: one of the pack's cards, by its catalog id. */
  packCard: (id: string): string => `dungeon-run-pack-card-${id}`,
  /** B28: keep the chosen cards. */
  packKeep: "dungeon-run-pack-keep",
  /** B28: keep none, with a Skip passive. */
  packSkip: "dungeon-run-pack-skip",
  /** B29: extraction after a mini-boss. */
  extractCard: "dungeon-run-extract-card",
  /** B29: one of the deck's cards, by its place in the deck. */
  extractCardChoice: (index: number): string => `dungeon-run-extract-card-${String(index)}`,
  /** B29: extraction after the final boss. */
  extractArtifact: "dungeon-run-extract-artifact",
  /** B29: one relic held, by its place in the run's list. */
  extractArtifactChoice: (index: number): string => `dungeon-run-extract-artifact-${String(index)}`,
  /** B29: extract nothing. */
  extractNone: "dungeon-run-extract-none",
  /** B30: the shop. */
  shop: "dungeon-run-shop",
  /** B30: one of the shop's stock, by its place in the stock. */
  shopStock: (index: number): string => `dungeon-run-shop-stock-${String(index)}`,
  /** B30: buy one of the stock. */
  shopBuy: (index: number): string => `dungeon-run-shop-buy-${String(index)}`,
  /** B30: remove one of the deck's cards for Coins, by its place in the deck. */
  shopRemove: (index: number): string => `dungeon-run-shop-remove-${String(index)}`,
  /** B30: make one of the deck's cards Radiant, by its place in the deck. */
  shopRadiant: (index: number): string => `dungeon-run-shop-radiant-${String(index)}`,
  /** B30: buff one of the deck's cards, by its place in the deck. */
  shopBuff: (index: number): string => `dungeon-run-shop-buff-${String(index)}`,
  /** B30: level one relic held, by its place in the run's list. */
  shopLevel: (index: number): string => `dungeon-run-shop-level-${String(index)}`,
  /** B30: the note a relic at its highest level shows where its Level up button would be. */
  shopLevelMax: (index: number): string => `dungeon-run-shop-level-max-${String(index)}`,
  /** B30: leave the shop. */
  shopLeave: "dungeon-run-shop-leave",
  /** B30: the campfire. */
  campfire: "dungeon-run-campfire",
  /** B30: gain max HP at the campfire. */
  campfireMaxHp: "dungeon-run-campfire-max-hp",
  /** B30: make one of the deck's cards Radiant, by its place in the deck. */
  campfireRadiant: (index: number): string => `dungeon-run-campfire-radiant-${String(index)}`,
  /** B30: buff one of the deck's cards, by its place in the deck. */
  campfireBuff: (index: number): string => `dungeon-run-campfire-buff-${String(index)}`,
  /** B30: toggle one of the deck's cards for removal, by its place in the deck. */
  campfireRemoveCard: (index: number): string => `dungeon-run-campfire-remove-card-${String(index)}`,
  /** B30: remove the toggled cards. */
  campfireRemove: "dungeon-run-campfire-remove",
  /** R6063506: a Sovereigns run's campfire, of its act's tier. */
  tieredCampfire: "dungeon-run-tiered-campfire",
  /** R6063506: toggle one of the deck's cards for Meditate, by its place in the deck. */
  meditateCard: (index: number): string => `dungeon-run-meditate-card-${String(index)}`,
  /** R6063506: Meditate on the toggled cards. */
  meditate: "dungeon-run-meditate",
  /** R6063506: Rest, making one of the deck's cards Radiant, by its place in the deck. */
  rest: (index: number): string => `dungeon-run-rest-${String(index)}`,
  /** R6063506: Smith one relic held, by its place in the run's list. */
  smith: (index: number): string => `dungeon-run-smith-${String(index)}`,
  /** R6063506: take one of Forage's offers, by its place. */
  forage: (index: number): string => `dungeon-run-forage-${String(index)}`,
  /** R6063506: take none of Forage's offers. */
  forageNone: "dungeon-run-forage-none",
  /** R6063506: Prepare for the next fight. */
  prepare: "dungeon-run-prepare",
  /** B30: the event. */
  event: "dungeon-run-event",
  /** B30: one of the event's options, by its place in the list. */
  eventOption: (index: number): string => `dungeon-run-event-option-${String(index)}`,
  /** B30: the shrine. */
  shrine: "dungeon-run-shrine",
  /** B30: take one of the shrine's blessings, by its place in the offers. */
  shrineOffer: (index: number): string => `dungeon-run-shrine-offer-${String(index)}`,
  /** B30: leave the shrine. */
  shrineLeave: "dungeon-run-shrine-leave",
  /** B31: the run-over screen. */
  runOver: "dungeon-run-over",
  /** B31: the run's score. */
  endScore: "dungeon-run-end-score",
  /** B31: the run's time, beside the score. */
  endTime: "dungeon-run-end-time",
  /** B31: the turns the run's fights took, beside the score. */
  endTurns: "dungeon-run-end-turns",
  /** B31: the Embers the score pays. */
  endEmbers: "dungeon-run-end-embers",
  /** #3501: the run's seed, on the run-over screen. */
  endSeed: "dungeon-run-end-seed",
  /** B31: the cards the run extracted. */
  extractedCards: "dungeon-run-extracted-cards",
  /** B31: the relics the run extracted. */
  extractedArtifacts: "dungeon-run-extracted-artifacts",
  /** B31: one of the run's stats, by its `RunStats` key. */
  stat: (key: string): string => `dungeon-run-stat-${key}`,
  /** B31: start over; part D clears the finished run. */
  newRun: "dungeon-run-new",
  /** B31: the run's statistics page. */
  statsLink: "dungeon-run-stats-link",
  /** #4742: out to the Play menu; the run stays saved. */
  mainMenu: "dungeon-run-main-menu",
} as const;
