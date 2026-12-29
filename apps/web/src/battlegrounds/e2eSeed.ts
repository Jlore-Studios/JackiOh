// What `/dev/battlegrounds`' browser test needs of its games (e2e/cypress/e2e/66-battlegrounds.cy.ts). It asks the page for
// one by name, `?fits=opening`, and the page looks for a seed that deals it (e2eGame.ts): a change of the content deals
// every seed another game, so no seed is written down. Its phases wait for the test, however slow the machine.

export type E2eGame = "opening" | "late" | "whole";

/** Its hero offer holds Zephrys, whose power gives a find on round 2: round 1's gold buys a Unit and nothing else. */
export const E2E_HERO = "bg-hero-zephrys";

/** An augment round, by when the bot that played the person's seat has filled its board. */
export const E2E_LATE_ROUND = 9;

/** The rounds the person buys a Unit in, one for each lane. */
export const E2E_BUYING_ROUNDS = 5;

/** The round whose fight is watched to its end, with Units on both sides of it. */
export const E2E_WATCHED_ROUND = 4;

/** The boards that fight shows at least: the test waits for `data-step="2"`, the third, and pictures what follows twice. */
export const E2E_WATCHED_STEPS = 6;
