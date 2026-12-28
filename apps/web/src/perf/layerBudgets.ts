// How many CSS animations one looping effect may run, however many pieces it draws (#5391, R5391000). Each animated element (opacity or transform) is its own
// compositor layer and every frame commits the whole layer tree, so a busy board's cost grows with the layers, not the pieces.
// `layerBudgets.test.tsx` counts them from the sheets, and `e2e/cypress/component/layer-budgets.cy.tsx` counts the real `getAnimations()`.
// The numbers are literals on purpose: raising a phase count must come with a deliberate change here.

/** The breath plus one drift per group of motes (`PORTRAIT_MOTE_PHASES`). */
export const PORTRAIT_ANIMATIONS_MAX = 4;
/** R10040002: a Legendary or Mythic hero adds its own movement, and a Mythic one its dressing. */
export const HERO_ANIMATIONS_MAX = 6;

export const KEYWORD_ANIMATIONS_MAX = 1;

/** `Animated`'s two cogs turn at two rates in opposite ways, so no one animation drives both. */
export const KEYWORD_COGS_ANIMATIONS_MAX = 2;

/** The vignette, the edge and one drift per group of motes (`MARK_MOTE_PHASES`). */
export const MARKS_AURA_ANIMATIONS_MAX = 5;

export const MARKS_BADGE_ANIMATIONS_MAX = 1;
