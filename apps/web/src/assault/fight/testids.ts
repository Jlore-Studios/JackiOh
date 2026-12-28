// An Infinite Assault fight screen's `data-testid`s (#4582), prefixed `assault-fight-`; the screen
// itself is the frozen `assault-fight`.

import type { AssaultUpgradeKind } from "@jackioh/run";

export const assaultFightTestid = {
  screen: "assault-fight",
  /** role="status". */
  loading: "assault-fight-loading",
  /** The worker refused or failed the game; role="alert". */
  failed: "assault-fight-failed",
  retry: "assault-fight-retry",
  /** R9589000: reloads the page, on the stopped screen. */
  reload: "assault-fight-reload",
  /** No fight the Assault can set up; role="alert". */
  noSetup: "assault-fight-no-setup",
  /** R4582002: on the board's rail. */
  enemy: "assault-fight-enemy",
  level: "assault-fight-level",
  /** R4582000: sends `fightOver` to the attempt once the worker reported it. */
  continue: "assault-fight-continue",
  /** R4733000: the attempt's refusal of the sent report; role="alert". */
  actRefusal: "assault-fight-act-refusal",
  /** R4582001: mid-fight opens `leaveDialog`; once over, leaves at once. */
  menu: "assault-fight-menu",
  /** #4742, R4742000: after Continue; sends the report first and leaves. */
  resultMenu: "assault-fight-result-menu",
  /** R5125000: after Main menu, once the fight is kept. */
  watchReplay: "assault-fight-watch-replay",
  leaveDialog: "assault-fight-leave",
  leaveStay: "assault-fight-leave-stay",
  /** R4582001: leave the fight; the held move goes. */
  leaveConfirm: "assault-fight-leave-confirm",
  /** R4582000: the worker could not report the fight; role="alert". */
  reportError: "assault-fight-report-error",
  reportRetry: "assault-fight-report-retry",
  /** R5474000: a voided fight's panel, in place of Continue; role="status". */
  voided: "assault-fight-voided",
  redeal: "assault-fight-redeal",
  upgrades: "assault-fight-upgrades",
  upgradesOpen: "assault-fight-upgrades-open",
  upgradesList: "assault-fight-upgrades-list",
  upgrade: (kind: AssaultUpgradeKind): string => `assault-fight-upgrade-${kind}`,
} as const;
