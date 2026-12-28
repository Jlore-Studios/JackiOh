// `e2e/support/testids.ts` carries the same strings in its PRACTICE block; keep the two files identical.

import type { Difficulty } from "@jackioh/engine/config";

export const practiceTestid = {
  setup: "practice-setup",
  difficulty: (d: Difficulty): string => `practice-difficulty-${d}`,
  /** A `<select>` of `deckChoiceValue`s. */
  deck: "practice-deck",
  /** Why no saved deck is offered; absent when some are. */
  deckHint: "practice-deck-hint",
  deckPreview: "practice-deck-preview",
  /** R1373: a checkbox beside the Random deck. */
  leanNewest: "practice-lean-newest",
  /** R6372000: beside the Random deck only: the Format picker, a `<select>`. */
  format: "practice-format",
  /** One bar per cost, `data-cost` and `data-count`. */
  deckCurve: "practice-deck-curve",
  deckCard: (defId: string): string => `practice-deck-card-${defId}`,
  /** #1691: after the saved decks could not be read. */
  savedRetry: "practice-saved-retry",
  /** #1691: after the card list could not be loaded. */
  defsRetry: "practice-defs-retry",
  start: "practice-start",
  /** R2882000: Play today's deal, beside Start. */
  dailyDeal: "practice-daily-deal",
  loading: "practice-loading",
  error: "practice-error",
  /** Carries data-difficulty, data-human-seat, data-ai-seat and data-thinking="true|false". */
  hud: "practice-hud",
  /** Only while the AI is thinking; role="status". */
  thinking: "practice-thinking",
  /** Mid-game it opens `leave`; once the game is over, or on the failure screen, it leaves at once. */
  newGame: "practice-new-game",
  /** #7620: Try again on the failure screen, which restarts the same game. */
  retry: "practice-retry",
  /** R9589000: Reload on the failure screen. */
  reload: "practice-reload",
  /** Mid-game it opens `leave` first. */
  menu: "practice-menu",
  leave: "practice-leave",
  /** "Leave without saving" for a free game (R765), "Leave" for a lesson. */
  leaveConfirm: "practice-leave-confirm",
  /** R765: "Save and leave", kept for the practice menu's banner. */
  leaveSave: "practice-leave-save",
  leaveStay: "practice-leave-stay",
  /** R765: after the banner's Resume found no game; role="status". */
  resumeLost: "practice-resume-lost",
  /** R8807000: after a pickup failed and kept the game; role="status". */
  resumeUnopened: "practice-resume-unopened",
  /** R6915000: after a Save and leave the device could not keep; role="status". */
  resumeUnkept: "practice-resume-unkept",
  /** R7047000: over the board, when the device could not remember the game's start; role="status". */
  startUnkept: "practice-start-unkept",
  /** data-outcome="win|loss|draw". */
  result: "practice-result",
  /** R1303000: data-earning="pending|paid|refused|unreachable|unearned", and data-reason when refused. role="status". */
  resultEarning: "practice-result-earning",
  /** R1303000: the Try again beside the unreachable earning line; it re-sends the claim. */
  resultEarningRetry: "practice-result-earning-retry",
  /** R2379000: a free game the server would not seed earns nothing, and why. role="status". */
  unearned: "practice-unearned",
  /** Same difficulty and deck, fresh seed and seat. */
  playAgain: "practice-play-again",
  changeSetup: "practice-change-setup",
  viewBoard: "practice-view-board",
  /** #4742: as `menu` does once the game is over. */
  mainMenu: "practice-main-menu",
  /** R768000: a kept game's replay from step 0. */
  watchReplay: "practice-watch-replay",
  /** R768000: a kept game's last turn's GIF. */
  shareLastTurn: "practice-share-last-turn",
  /** Once the game is over: the outcome, which reopens the result dialog. */
  outcome: "practice-outcome",
  /** R923000: a checkbox on the setup. */
  sandbox: "practice-sandbox",
  /** R923000: the dev tools panel, and the button that shows and hides it. */
  sandboxPanel: "practice-sandbox-panel",
  sandboxToggle: "practice-sandbox-toggle",
  /** Hold the AI's next step while the board is arranged. */
  sandboxHold: "practice-sandbox-hold",
  /** The card search's `<input>`, its Radiant checkbox, and one button per card found. */
  sandboxSearch: "practice-sandbox-search",
  sandboxRadiant: "practice-sandbox-radiant",
  sandboxResult: (defId: string): string => `practice-sandbox-result-${defId}`,
  /** Spawn: whose (`you` or `opponent`), where (`hand`, `units:<lane>`, `backrow:<lane>`, `graveyard`, `libraryTop`). */
  sandboxSpawnSeat: "practice-sandbox-spawn-seat",
  sandboxSpawnWhere: "practice-sandbox-spawn-where",
  sandboxSpawn: "practice-sandbox-spawn",
  sandboxHeroSeat: "practice-sandbox-hero-seat",
  sandboxHealth: "practice-sandbox-health",
  sandboxArmor: "practice-sandbox-armor",
  sandboxSetHero: "practice-sandbox-set-hero",
  sandboxManaSeat: "practice-sandbox-mana-seat",
  sandboxManaCurrent: "practice-sandbox-mana-current",
  sandboxManaMax: "practice-sandbox-mana-max",
  sandboxSetMana: "practice-sandbox-set-mana",
  sandboxDrawSeat: "practice-sandbox-draw-seat",
  sandboxDrawCount: "practice-sandbox-draw-count",
  sandboxDraw: "practice-sandbox-draw",
  /** A card the human can see, and the two tools that take it. */
  sandboxTarget: "practice-sandbox-target",
  sandboxDestroy: "practice-sandbox-destroy",
  sandboxRemove: "practice-sandbox-remove",
} as const;
