// The Infinite Assault screen's testids; the fight's are in `fight/testids.ts`.

export const assaultTestid = {
  page: "assault-page",
  deckSaved: "assault-deck-saved",
  /** #7890: after the saved decks could not be read. */
  savedRetry: "assault-saved-retry",
  deckPreset: "assault-deck-preset",
  deckDay: "assault-deck-day",
  start: "assault-start",
  /** R4582001 */
  resume: "assault-resume",
  level: (level: number): string => `assault-level-${String(level)}`,
  briefing: "assault-briefing",
  fightStart: "assault-fight-start",
  result: "assault-result",
  record: "assault-record",
  option: (kind: "saved" | "preset" | "day", index: number): string =>
    `assault-option-${kind}-${String(index)}`,
  curve: "assault-curve",
  history: "assault-history",
  startLevel: (level: number): string => `assault-startLevel-${String(level)}`,
  /** Re-worded when drawn (R711000). */
  startRefusal: "assault-start-refusal",
  /** R7047000: an open attempt the device could not keep, on the day screen; role="status". */
  attemptUnkept: "assault-attempt-unkept",
  refusal: "assault-refusal",
  /** #8350, R8350000: The Tower's version picker, and one row of it. */
  picker: "tower-picker",
  version: (id: string): string => `tower-version-${id}`,
  /** #8350: the tower graphic, its height readout and its climber. */
  tower: "assault-tower",
  towerHeight: "assault-tower-height",
  climber: "assault-climber",
} as const;
