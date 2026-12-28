// The dungeon fight screen's `data-testid` vocabulary (DR14 part E, #2706), each id prefixed `dungeon-`.

/** The player's tray sits beside their hero, the enemy's beside its own. */
export type TraySide = "own" | "enemy";

export const fightTestid = {
  screen: "dungeon-fight",
  loading: "dungeon-fight-loading",
  /** The worker refused the game or failed; role="alert". */
  failed: "dungeon-fight-failed",
  /** A new worker: the fight dealt again from its seed, or resumed after one that never loaded (R9589000). */
  retry: "dungeon-fight-retry",
  /** R9589000: reloads the page, on the stopped screen. */
  reload: "dungeon-fight-reload",
  noSetup: "dungeon-fight-no-setup",
  /** B22 */
  enemy: "dungeon-fight-enemy",
  /** #3586: "Tier N" or "Elite, tier N". */
  tier: "dungeon-fight-tier",
  /** B24 */
  timer: "dungeon-fight-timer",
  /** B25: sends the `FightOver` once the worker reported it. */
  continue: "dungeon-fight-continue",
  /** B25 */
  actRefusal: "dungeon-fight-act-refusal",
  /** R3932000: mid-fight it opens `leaveDialog`; once the fight has its result it leaves at once. */
  menu: "dungeon-fight-menu",
  /** #4742, R4742000: after Continue in the result panel. */
  resultMenu: "dungeon-fight-result-menu",
  /** R2972000 */
  leaveDialog: "dungeon-fight-leave",
  leaveStay: "dungeon-fight-leave-stay",
  /** R2972000: leave the fight; the held move goes. */
  leaveConfirm: "dungeon-fight-leave-confirm",
  /** B25 */
  reportError: "dungeon-fight-report-error",
  reportRetry: "dungeon-fight-report-retry",
  /** R4852000: a Glitch voided the fight, in place of Continue. */
  voided: "dungeon-fight-voided",
  redeal: "dungeon-fight-redeal",
  /** B23: relics and blessings. */
  tray: (side: TraySide): string => `dungeon-tray-${side}`,
  trayOpen: (side: TraySide): string => `dungeon-tray-open-${side}`,
  trayList: (side: TraySide): string => `dungeon-tray-list-${side}`,
  /** `data-tier` is "none" for a blessing or an enemy's. */
  trayIcon: (side: TraySide, id: string): string => `dungeon-tray-icon-${side}-${id}`,
  trayItem: (side: TraySide, id: string): string => `dungeon-tray-item-${side}-${id}`,
} as const;
