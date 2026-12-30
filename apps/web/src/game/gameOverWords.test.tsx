// The sentences that say why a game ended, for both screens that draw them (`gameOverWords.ts`): the 1v1 result
// panel and the practice result dialog. Written out in full, so a new ending has to be added here once and a
// change to one screen's words shows as a failure. Every sentence is also a key of zh-CN.json: the screens put
// them through `t()`, and a composed sentence whose key drifted would show in English only.

import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import type { GameOverReason, PlayerId } from "@jackioh/shared";

import zhCN from "../i18n/zh-CN.json";
import { PracticeResult } from "../practice/PracticeResult.tsx";
import { practiceTestid } from "../practice/testids.ts";
import { MATCH_FOE, PRACTICE_FOE, resultReason } from "./gameOverWords.ts";
import type { SeatOutcome } from "./outcome.ts";
import { GameResult } from "./Result.tsx";

afterEach(cleanup);

type Case = { outcome: SeatOutcome; winner: PlayerId | "draw" | null; match: string; practice: string };

const same = (outcome: SeatOutcome, winner: Case["winner"], text: string): Case => ({ outcome, winner, match: text, practice: text });

/** Every reason's sentences, by outcome (and by winner where it tells two fleers apart). A new reason fails to compile here. */
const CASES: Record<GameOverReason, readonly Case[]> = {
  "hero-death": [
    { outcome: "win", winner: "p1", match: "The opposing hero has fallen.", practice: "The AI's hero has fallen." },
    same("loss", "p2", "Your hero has fallen."),
  ],
  "both-heroes-dead": [same("draw", "draw", "Both heroes fell together.")],
  concede: [
    { outcome: "win", winner: "p1", match: "Your opponent conceded.", practice: "The AI conceded." },
    same("loss", "p2", "You conceded."),
  ],
  "draw-accepted": [same("draw", "draw", "Game drawn by agreement.")],
  "turn-cap": [same("draw", "draw", "The turn limit was reached.")],
  disconnect: [
    { outcome: "win", winner: "p1", match: "Your opponent left the match.", practice: "The game has ended." },
    { outcome: "loss", winner: "p2", match: "You left the match.", practice: "The game has ended." },
    { outcome: "draw", winner: "draw", match: "You left the match.", practice: "The game has ended." },
  ],
  "match-ceiling": [
    { outcome: "draw", winner: "draw", match: "The match reached its time limit.", practice: "The game has ended." },
    { outcome: "win", winner: "p1", match: "The match reached its time limit.", practice: "The game has ended." },
    { outcome: "loss", winner: "p2", match: "The match reached its time limit.", practice: "The game has ended." },
  ],
  voided: [same("draw", "draw", "This match never happened.")],
  "alt-win": [
    same("win", "p1", "You met your winning condition."),
    { outcome: "loss", winner: "p2", match: "Your opponent met their winning condition.", practice: "The AI met its winning condition." },
    same("draw", "draw", "Both players met a winning condition."),
  ],
  "won-by-effect": [
    same("win", "p1", "Your card won the game."),
    { outcome: "loss", winner: "p2", match: "Your opponent's card won the game.", practice: "The AI's card won the game." },
  ],
  "voted-out": [
    { outcome: "win", winner: "p1", match: "Your opponent was voted out of the game.", practice: "The AI was voted out of the game." },
    same("loss", "p2", "You were voted out of the game."),
  ],
  "both-voted-out": [same("draw", "draw", "Both players were voted out together.")],
  fled: [
    { outcome: "win", winner: "p1", match: "You escaped the universe. Your opponent draws.", practice: "You escaped the universe. The AI draws." },
    { outcome: "draw", winner: "p2", match: "Your opponent escaped the universe. You draw.", practice: "The AI escaped the universe. You draw." },
    same("draw", "draw", "Both players escaped the universe."),
  ],
  "fled-decisive": [
    {
      outcome: "win",
      winner: "p1",
      match: "You escaped the universe and left your opponent behind.",
      practice: "You escaped the universe and left the AI behind.",
    },
    {
      outcome: "loss",
      winner: "p2",
      match: "Your opponent escaped the universe and left you behind.",
      practice: "The AI escaped the universe and left you behind.",
    },
  ],
  valor: [
    same("win", "p1", "You have the most Valor."),
    { outcome: "loss", winner: "p2", match: "Your opponent has the most Valor.", practice: "The AI has the most Valor." },
    same("draw", "draw", "Both players have the same Valor."),
  ],
  "puzzle-submitted": [same("draw", "draw", "The puzzle was submitted.")],
};

const REASONS = Object.keys(CASES) as GameOverReason[];
const KEYS = new Set(Object.keys(zhCN));

describe("the words for why a game ended", () => {
  it.each(REASONS)("%s reads as pinned on the match screen and on the practice screen", (reason) => {
    for (const c of CASES[reason]) {
      const at = `${reason} ${c.outcome} (winner ${String(c.winner)})`;
      expect(resultReason(c.outcome, reason, c.winner, MATCH_FOE), `match ${at}`).toBe(c.match);
      expect(resultReason(c.outcome, reason, c.winner, PRACTICE_FOE), `practice ${at}`).toBe(c.practice);
    }
  });

  it("every sentence is a key of zh-CN.json, so the screens translate it", () => {
    for (const reason of REASONS) {
      for (const c of CASES[reason]) {
        expect(KEYS.has(c.match), `match: ${c.match}`).toBe(true);
        expect(KEYS.has(c.practice), `practice: ${c.practice}`).toBe(true);
      }
    }
  });

  it("the match panel and the practice dialog draw the helper's sentence", () => {
    const result = { winner: "p1", reason: "disconnect" } as const;
    const { unmount } = render(<GameResult result={result} viewer="p1" form="panel" />);
    expect(screen.getByTestId("result-overlay")).toHaveTextContent("Your opponent left the match.");
    unmount();
    render(
      <PracticeResult
        result={result}
        viewer="p1"
        difficulty="easy"
        onPlayAgain={() => undefined}
        onChangeSetup={() => undefined}
        onMenu={() => undefined}
        onViewBoard={() => undefined}
      />,
    );
    expect(screen.getByTestId(practiceTestid.result)).toHaveAccessibleDescription("The game has ended.");
  });

  it("R8360001 a submitted puzzle's board says Submitted, not Draw", () => {
    render(<GameResult result={{ winner: "draw", reason: "puzzle-submitted" }} viewer="p1" form="panel" />);
    expect(screen.getByTestId("result-overlay")).toHaveTextContent("Submitted");
    expect(screen.getByTestId("result-overlay")).not.toHaveTextContent("Draw");
  });
});
