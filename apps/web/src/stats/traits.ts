// R5694000, R5694001, R5694002: the Cards and Tokens tabs' Traits filter and the cost dropdown's X. The server says
// which traits a card has (`traits` on its row, `jackioh_engine::wire::stats::card_traits` and the stats panel's
// sections), so the client names a trait and decides none (CLAUDE.md rules 7 and 9).
import type { CardTrait } from "../wire/generated/CardTrait.ts";

/**
 * R5694001: the Traits filter's buttons in their order, each the trait's name; the server says which a card has
 * (`traits` on its row), so the client names a trait and decides none.
 */
export const TRAIT_LABELS: Record<CardTrait, string> = {
  xCost: "X cost",
  embiggen: "Embiggen",
  chooseOne: "Choose one",
  callToChaos: "Call to Chaos",
  diceAndCoins: "Dice and coins",
  multipleOutcomes: "Multiple outcomes",
  oneOutcome: "One outcome",
  choices: "Choices",
  outputs: "Outputs",
  outcomes: "Outcomes",
};
export const TRAITS = Object.keys(TRAIT_LABELS) as CardTrait[];

/** R5694002: the traits an address turns on (`traits=xCost,embiggen`); one the page does not offer is left out. */
export function traitsOf(params: URLSearchParams): CardTrait[] {
  const asked = (params.get("traits") ?? "").split(",");
  return TRAITS.filter((trait) => asked.includes(trait));
}

/** R5694002: a card the Traits filter keeps: every card with none on, else one with any trait that is on. */
export function matchesTraits(card: { traits?: readonly CardTrait[] }, on: readonly CardTrait[]): boolean {
  return on.length === 0 || on.some((trait) => card.traits?.includes(trait) === true);
}

/** R5694000: the cost dropdown's X, sent and kept in the address as `cost=x`. */
export const COST_X = "x";

/** R5694000: a row's cost badge: X for an X-cost card, whose sort cost is 0, else its cost. */
export function costBadge(card: { cost: number; traits?: readonly CardTrait[] }): string | number {
  return card.traits?.includes("xCost") === true ? "X" : card.cost;
}
