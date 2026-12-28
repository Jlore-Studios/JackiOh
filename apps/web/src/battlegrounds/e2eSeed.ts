// The seed that `/dev/battlegrounds`' browser test plays (e2e/cypress/e2e/66-battlegrounds.cy.ts) and what it needs of
// it, which e2eSeed.test.ts checks in seconds. A change of the content deals every seed another game: that test then
// names a seed that will do.

export const E2E_SEED = "bg-100";

/** Its hero offer holds Zephrys, whose power gives a find on round 1. */
export const E2E_HERO = "bg-hero-zephrys";

/** An augment round, by when the bot that played the person's seat has filled its board. */
export const E2E_LATE_ROUND = 9;

/** The rounds the person buys a Unit in, one for each lane. */
export const E2E_BUYING_ROUNDS = 5;

/** The round whose fight is watched to its end, with Units on both sides of it. */
export const E2E_WATCHED_ROUND = 4;

/** The boards that fight shows at least: the test waits for `data-step="2"`, the third, and pictures what follows twice. */
export const E2E_WATCHED_STEPS = 6;
