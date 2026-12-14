// The Dungeon page's and start screen's `data-testid` vocabulary (DR14 part D, #2705), each prefixed `dungeon-`.

export const dungeonTestid = {
  /** Around whichever screen the run is on. */
  screen: "dungeon-screen",
  start: "dungeon-start",
  /** B14: the Sandbox is chosen, the Campaign disabled. */
  modeSandbox: "dungeon-mode-sandbox",
  modeCampaign: "dungeon-mode-campaign",
  /** B14 */
  campaignNote: "dungeon-campaign-note",
  /** B15 */
  seedDaily: "dungeon-seed-daily",
  seedRandom: "dungeon-seed-random",
  seedTyped: "dungeon-seed-typed",
  seedInput: "dungeon-seed-input",
  seedValue: "dungeon-seed-value",
  /** B15: not capital letters of the right length. */
  seedError: "dungeon-seed-error",
  /** B16 */
  slot: (name: string): string => `dungeon-slot-${name}`,
  card: (id: string): string => `dungeon-card-${id}`,
  chosenCount: "dungeon-chosen-count",
  presets: "dungeon-presets",
  preset: (id: string): string => `dungeon-preset-${id}`,
  deck: "dungeon-deck",
  /** One row per nonzero slot column, "{slot} {filled} of {count}". */
  slotsMeter: "dungeon-slots-meter",
  /** B16 */
  relic: (id: string): string => `dungeon-relic-${id}`,
  relicCount: "dungeon-relic-count",
  relicPoints: "dungeon-relic-points",
  /** B17 */
  curse: (id: string): string => `dungeon-curse-${id}`,
  cursePoints: "dungeon-curse-points",
  /** B16: word for word. */
  setupRefusal: "dungeon-setup-refusal",
  startRun: "dungeon-start-run",
  /** B18 */
  embers: "dungeon-embers",
  level: "dungeon-level",
  buyLevel: "dungeon-buy-level",
  buyRefusal: "dungeon-buy-refusal",
  /** B19 */
  saved: "dungeon-saved",
  continueRun: "dungeon-continue",
  abandonRun: "dungeon-abandon",
  /** R3496000: shown once. */
  notice: "dungeon-notice",
  /** R2972000: only Confirm gives the run up. */
  abandonAsk: "dungeon-abandon-ask",
  abandonConfirm: "dungeon-abandon-confirm",
  abandonCancel: "dungeon-abandon-cancel",
} as const;
