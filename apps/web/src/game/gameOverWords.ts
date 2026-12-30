// Why a game ended, in words (SPEC §2, "Ending the game"), written once for the screens that say it: the 1v1
// result panel (`Result.tsx`) and the practice result dialog (`practice/PracticeResult.tsx`). They differ only
// in who the other seat is and in two endings practice has no words for, so each screen passes its `GameOverFoe`.
// Presentation only (CLAUDE.md rule 7): the reason and the winner come from the view's `result`. The tutorial's
// own `notQuiteLine` stays apart: it frames an ending as lesson progress, not as a report.

import type { GameOverReason, PlayerId } from "@jackioh/shared";

import type { SeatOutcome } from "./outcome.ts";

/** How a screen names the other seat, and what it says of the endings that read differently there. */
export type GameOverFoe = {
  /** The other seat at the head of a sentence: "Your opponent". */
  readonly name: string;
  /** The same inside a sentence: "your opponent". */
  readonly inline: string;
  /** "{name}'s" with its own spelling: "Your opponent's". */
  readonly possessive: string;
  /** The win by their hero's death. */
  readonly heroFallen: string;
  /** The loss by their held alternative win. */
  readonly metCondition: string;
  /** `disconnect`: the sentence for this seat's win, and for any other outcome. */
  readonly disconnect: { readonly win: string; readonly otherwise: string };
  /** `match-ceiling`. */
  readonly matchCeiling: string;
};

/** The 1v1 match's words (`Result.tsx`). */
export const MATCH_FOE: GameOverFoe = {
  name: "Your opponent",
  inline: "your opponent",
  possessive: "Your opponent's",
  heroFallen: "The opposing hero has fallen.",
  metCondition: "Your opponent met their winning condition.",
  disconnect: { win: "Your opponent left the match.", otherwise: "You left the match." },
  matchCeiling: "The match reached its time limit.",
};

/** The practice game's words (`practice/PracticeResult.tsx`): there is no match to leave or to time out. */
export const PRACTICE_FOE: GameOverFoe = {
  name: "The AI",
  inline: "the AI",
  possessive: "The AI's",
  heroFallen: "The AI's hero has fallen.",
  metCondition: "The AI met its winning condition.",
  disconnect: { win: "The game has ended.", otherwise: "The game has ended." },
  matchCeiling: "The game has ended.",
};

/**
 * Why the game ended, as the viewer would say it. `winner` is the result's, which tells a draw by two
 * fleers from the other player's flight (R1843002); null reads as the other player's.
 */
export function resultReason(
  outcome: SeatOutcome,
  reason: GameOverReason,
  winner: PlayerId | "draw" | null,
  foe: GameOverFoe,
): string {
  switch (reason) {
    case "hero-death":
      return outcome === "win" ? foe.heroFallen : "Your hero has fallen.";
    case "both-heroes-dead":
      return "Both heroes fell together.";
    case "concede":
      return outcome === "win" ? `${foe.name} conceded.` : "You conceded.";
    case "draw-accepted":
      return "Game drawn by agreement.";
    case "turn-cap":
      return "The turn limit was reached.";
    case "disconnect":
      return outcome === "win" ? foe.disconnect.win : foe.disconnect.otherwise;
    case "match-ceiling":
      return foe.matchCeiling;
    case "voided":
      // R679: a Glitch voided the match; it counts for nobody.
      return "This match never happened.";
    case "alt-win":
      // R850: a held alternative win won.
      if (outcome === "draw") return "Both players met a winning condition.";
      return outcome === "win" ? "You met your winning condition." : foe.metCondition;
    case "won-by-effect":
      // R850: an effect won the game outright.
      return outcome === "win" ? "Your card won the game." : `${foe.possessive} card won the game.`;
    case "voted-out":
      // R1843000: a player's tally filled, and the cards that voted removed them.
      return outcome === "win" ? `${foe.name} was voted out of the game.` : "You were voted out of the game.";
    case "both-voted-out":
      // R1843001: both tallies filled at once.
      return "Both players were voted out together.";
    case "fled":
      // R1843002, R1843004: a win for the fleer and a draw for the other player; two fleers draw.
      if (outcome === "win") return `You escaped the universe. ${foe.name} draws.`;
      return winner === "draw" ? "Both players escaped the universe." : `${foe.name} escaped the universe. You draw.`;
    case "fled-decisive":
      // R1843002: the fleer chose a loss for the other player.
      return outcome === "win"
        ? `You escaped the universe and left ${foe.inline} behind.`
        : `${foe.name} escaped the universe and left you behind.`;
    case "valor":
      // §19.5: the most Valor at 100 or more, or at the turn limit.
      if (outcome === "draw") return "Both players have the same Valor.";
      return outcome === "win" ? "You have the most Valor." : `${foe.name} has the most Valor.`;
    case "puzzle-submitted":
      // R8352001: a puzzle's stop; its goal, not a winner, says how it went.
      return "The puzzle was submitted.";
  }
}
