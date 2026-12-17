// A hand row on the board (Hand.tsx): R504, an empty hand keeps its place, and R434's board half,
// the opponent's hand turning face up at the game's end. jsdom lays nothing out, so R504's size is
// proved here by structure and by the stylesheet's rules, and in pixels by
// e2e/cypress/component/board-layout.cy.tsx.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import type { PlayerView } from "@jackioh/shared";
import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { __resetSettingsForTests } from "../settings/store.ts";
import { renderBoard } from "../test/board.tsx";
import { baseView, card, emptyHandView, emptySide, fullBoardView, hiddenCardsView } from "../test/fixtures.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import Board from "./Board.tsx";
import { BADGE_BUBBLE_TESTID } from "./badgeBubble.tsx";
import { BOARD_CARD_BUDGET, RIFFLE_LEAVES } from "./config.ts";
import Hand, { HAND_EMPTY_TEXT, handEmptyTestid } from "./Hand.tsx";
import { revealTestid } from "./reveal.ts";
import { rulePairs } from "../test/cssSheet.ts";

const HERE = dirname(fileURLToPath(import.meta.url));

/** board.css without its comments, as a list of `{ selectors, body }` rules (innermost blocks). */
function boardRules(): { selectors: string[]; body: string }[] {
  const css = readFileSync(join(HERE, "board.css"), "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
  return rulePairs(css).map(([selector, body]) => ({
    selectors: selector.split(",").map((part) => part.trim().replace(/\s+/g, " ")),
    body: body.replace(/\s+/g, " ").trim(),
  }));
}

afterEach(() => {
  cleanup();
  __resetSettingsForTests();
  try {
    window.localStorage.clear();
  } catch {
    // Storage is optional.
  }
});

describe("R504 an empty hand keeps its place", () => {
  it("R504 either seat's empty hand keeps its element, its count and one card-sized outline", () => {
    render(<Board view={emptyHandView()} />);
    for (const side of ["you", "opponent"] as const) {
      const hand = screen.getByTestId(`hand-${side}`);
      expect(hand, side).toHaveAttribute("data-empty", "true");
      expect(hand, side).toHaveAttribute("data-count", "0");
      expect(screen.getByTestId(`hand-count-${side}`)).toHaveTextContent("0");
      const row = hand.querySelector(".hand-cards");
      expect(row?.children, side).toHaveLength(1);
      const outline = within(hand).getByTestId(handEmptyTestid(side));
      expect(outline).toHaveClass("hand-empty");
      expect(outline).toHaveTextContent(HAND_EMPTY_TEXT);
      // An outline, not a card: nothing reads it as one (the effects layer's anchors, a drag, e2e).
      expect(hand.querySelector(".card"), side).toBeNull();
      expect(hand.querySelector(".hand-slot"), side).toBeNull();
    }
  });

  it("R504 the outline goes with the first card and comes back with the last", () => {
    const { rerender } = render(<Hand side="you" hand={[]} />);
    expect(screen.getByTestId(handEmptyTestid("you"))).toBeInTheDocument();
    rerender(<Hand side="you" hand={[card({ defId: "core-002" })]} />);
    expect(screen.queryByTestId(handEmptyTestid("you"))).toBeNull();
    expect(screen.getByTestId("hand-you")).not.toHaveAttribute("data-empty");
    rerender(<Hand side="you" hand={[]} />);
    expect(screen.getByTestId(handEmptyTestid("you"))).toBeInTheDocument();

    rerender(<Hand side="opponent" hand={{ count: 3 }} />);
    expect(screen.queryByTestId(handEmptyTestid("opponent"))).toBeNull();
    expect(screen.getByTestId("hand-opponent").querySelectorAll(".card-back")).toHaveLength(3);
  });

  it("R504 board.css sizes the outline as a card on every layout", () => {
    const rules = boardRules();
    const base = rules.find((rule) => rule.selectors.includes(".hand-empty"));
    expect(base?.body).toContain("flex: 0 0 var(--slot-w)");
    expect(base?.body).toContain("width: var(--slot-w)");
    // Positioned, so R439's heartbeat under the hand stays under it too.
    expect(base?.body).toContain("position: relative");
    const yours = rules.find((rule) => rule.selectors.includes(".hand-you .hand-empty"));
    expect(yours?.body).toBe("height: var(--hand-card-h);");
    const yourCards = rules.filter((rule) => rule.selectors.includes(".hand-you .card-hand") && /(^|; )height:/.test(rule.body));
    for (const rule of yourCards) expect(rule.body).toContain("height: var(--hand-card-h)");

    // Every rule that sizes the opponent's backs (the base and the desktop, tablet and phone-landscape
    // layouts) sizes the outline with them.
    const backs = rules.filter((rule) => rule.selectors.includes(".hand-opponent .card-hand") && /(^|; )height:/.test(rule.body));
    expect(backs.length).toBeGreaterThanOrEqual(4);
    for (const rule of backs) expect(rule.selectors, rule.body).toContain(".hand-opponent .hand-empty");
  });
});

describe("R434 the opponent's hand row turns face up at the game's end", () => {
  const REVEALED = ["core-002", "core-019", "core-055"];

  function finished(over: Partial<PlayerView["opponent"]> = {}): PlayerView {
    const view = fullBoardView();
    return {
      ...view,
      phase: "over",
      result: { winner: "p1", reason: "hero-death" },
      opponent: {
        ...view.opponent,
        hand: REVEALED.map((defId, index) => card({ instanceId: `r${String(index)}`, defId })),
        ...over,
      },
    };
  }

  it("R434 each back turns over to its face where it lay, and none of them can be played", () => {
    const onClick = vi.fn();
    renderBoard(finished(), { onClick });
    const hand = screen.getByTestId("hand-opponent");
    expect(hand).toHaveAttribute("data-revealed", "true");
    expect(hand).toHaveAttribute("data-count", String(REVEALED.length));
    const slots = hand.querySelectorAll(".hand-slot--revealed");
    expect(slots).toHaveLength(REVEALED.length);
    slots.forEach((slot, index) => {
      // Both sides are drawn, the back behind the face, so the flip has something to turn over.
      expect(slot.querySelector(".hand-flip-back .card-back")).not.toBeNull();
      const face = slot.querySelector(".hand-flip-face .card");
      expect(face).toHaveAttribute("data-testid", revealTestid.handCard(`r${String(index)}`));
      expect(face).toHaveAttribute("data-def-id", REVEALED[index]);
      expect((slot as HTMLElement).style.getPropertyValue("--i")).toBe(String(index));
    });
    // Read, never played: no hand-card testids for the opponent, no click reaches the board.
    expect(within(hand).queryAllByTestId(/^hand-card-/)).toHaveLength(0);
    fireEvent.click(screen.getByTestId(revealTestid.handCard("r1")));
    expect(onClick).not.toHaveBeenCalled();
    expect(screen.getByTestId(revealTestid.handCard("r1"))).not.toHaveAttribute("data-legal");
  });

  it("R434 while the game runs the opponent's hand stays backs", () => {
    renderBoard(fullBoardView(), { onClick: vi.fn() });
    const hand = screen.getByTestId("hand-opponent");
    expect(hand).not.toHaveAttribute("data-revealed");
    expect(hand.querySelectorAll(".hand-slot--revealed")).toHaveLength(0);
    expect(hand.querySelectorAll(".card-back")).toHaveLength(6);
    expect(hand.querySelector("[data-def-id]")).toBeNull();
  });

  it("R434 the revealed hand fans at face width, not squeezed to back width", () => {
    // jsdom lays nothing out (see the file's header), so the width is proved off the stylesheet:
    // a revealed row fans its slots at face width like the viewer's hand, and its faces stand at
    // full card height with them.
    const rules = boardRules();
    const fan = rules.find((rule) => rule.selectors.includes('.hand-opponent[data-revealed="true"] .hand-cards'));
    expect(fan?.body).toContain("--slot-w: var(--hand-card-w)");
    const face = rules.find((rule) => rule.selectors.includes('.hand-opponent[data-revealed="true"] .card-hand'));
    expect(face?.body).toContain("height: var(--hand-card-h)");
    expect(face?.body).toContain("max-width: var(--hand-card-w)");
    // And the row the board renders at the game's end is the one the rule selects.
    renderBoard(finished(), { onClick: vi.fn() });
    expect(screen.getByTestId("hand-opponent")).toHaveAttribute("data-revealed", "true");
  });

  it("R434 at tablet portrait an ended board's field rows give the revealed hand its height", () => {
    // #4079 (practice-table at 768x1024): the face-up hand is a hand card tall, so the four field rows shrink to
    // leave both hands their 1.3 rows each; the rule is the tablet-portrait block's alone.
    const rules = boardRules();
    const ended = rules.filter((rule) => rule.selectors.includes('.board:has(> .hand-opponent[data-revealed="true"])'));
    expect(ended).toHaveLength(1);
    const { minPx, fixedPx, rows, maxPx } = BOARD_CARD_BUDGET.tabletEnded;
    expect(ended[0]?.body).toContain(`--card-h: clamp(${minPx}px, calc((100cqh - ${fixedPx}px) / ${rows}), ${maxPx}px)`);
    // The upright tablet's rows and the face-up hand's 1.3 more.
    expect(rows).toBeCloseTo(BOARD_CARD_BUDGET.tablet.rows + 1.3);
  });

  it("R434 the flip is scaled by --anim-scale and stopped under reduced motion, which leaves the face up", () => {
    const rules = boardRules();
    const flip = rules.find((rule) => rule.selectors.includes(".hand-flip") && rule.body.includes("animation:"));
    expect(flip?.body).toContain("hand-reveal calc(var(--motion-slow) * var(--anim-scale))");
    expect(flip?.body).toContain("calc(var(--i, 0) * 90ms * var(--anim-scale))");
    // The keyframes end on the face (the back is turned away behind it).
    const css = readFileSync(join(HERE, "board.css"), "utf8").replace(/\s+/g, " ");
    expect(css).toContain("@keyframes hand-reveal { 0% { transform: rotateY(180deg); } 100% { transform: rotateY(0deg); } }");
    expect(css).toContain("@media (prefers-reduced-motion: reduce) { .hand-flip { animation: none; } }");
    expect(rules.some((rule) => rule.selectors.includes(".hand-flip-back") && rule.body.includes("transform: rotateY(180deg)"))).toBe(true);
  });
});

describe("R7599000 a card seen in the opponent's hand stays face up there", () => {
  it("R7599000 the opponent's hand draws each seen card face up where it sits and the rest as backs", () => {
    const onClick = vi.fn();
    renderBoard(
      baseView({
        opponent: emptySide("p2", {
          hand: { count: 4 },
          revealedHand: [
            { index: 1, card: card({ instanceId: "s1", defId: "core-019" }) },
            { index: 3, card: card({ instanceId: "s3", defId: "core-055" }) },
          ],
        }),
      }),
      { onClick },
    );
    const hand = screen.getByTestId("hand-opponent");
    expect(hand).toHaveAttribute("data-count", "4");
    // A partly seen hand keeps the backs' width: only the game's end widens the whole fan (R434).
    expect(hand).not.toHaveAttribute("data-revealed");
    const slots = Array.from(hand.querySelectorAll(".hand-cards > .hand-slot"));
    expect(slots).toHaveLength(4);
    expect(slots.map((slot) => slot.classList.contains("hand-slot--revealed"))).toEqual([false, true, false, true]);
    expect(slots.map((slot) => (slot as HTMLElement).style.getPropertyValue("--i"))).toEqual(["0", "1", "2", "3"]);
    expect(slots[1]?.querySelector(".hand-flip-face .card")).toHaveAttribute("data-def-id", "core-019");
    expect(slots[3]?.querySelector(".hand-flip-face .card")).toHaveAttribute("data-testid", revealTestid.handCard("s3"));
    for (const back of [slots[0], slots[2]]) {
      expect(back?.querySelector("[data-def-id]")).toBeNull();
      expect(back?.querySelector(".card-back")).not.toBeNull();
    }
    // Read, never played.
    expect(within(hand).queryAllByTestId(/^hand-card-/)).toHaveLength(0);
    fireEvent.click(screen.getByTestId(revealTestid.handCard("s1")));
    expect(onClick).not.toHaveBeenCalled();
  });
});

describe("R1143 and R1141 the hand pile shows its size and its marks", () => {
  it("R1143 a set hand size shows beside either seat's count", () => {
    renderBoard(
      baseView({
        you: emptySide("p1", { hand: [card({ defId: "core-002" })], handCap: 12 }),
        opponent: emptySide("p2", { hand: { count: 3 }, handCap: 12 }),
      }),
    );
    for (const side of ["you", "opponent"] as const) {
      expect(screen.getByTestId(`hand-cap-${side}`)).toHaveTextContent("/12");
    }
    cleanup();
    renderBoard(baseView());
    expect(screen.queryByTestId("hand-cap-you")).toBeNull();
    expect(screen.queryByTestId("hand-cap-opponent")).toBeNull();
  });

  it("§10.8 hidden cards render as backs with no identity, beside your own face-up card", () => {
    const view = hiddenCardsView();
    renderBoard(view);

    const hand = screen.getByTestId("hand-opponent");
    expect(hand.querySelectorAll(".card-back")).toHaveLength(5);
    expect(screen.getByTestId("hand-count-opponent")).toHaveTextContent("5");
    expect(hand.querySelector("[data-def-id]")).toBeNull();
    expect(hand.querySelectorAll('[data-testid^="hand-card-"]')).toHaveLength(0);

    const yours = screen.getByTestId("hand-you");
    expect(yours.querySelectorAll('[data-testid^="hand-card-"]')).toHaveLength(1);
  });

  it("#6894 the hand count, the cap and the marked count read in the reader's digits while data stays machine-raw", () => {
    const restore = writeArabicDigits();
    try {
      renderBoard(
        baseView({
          you: emptySide("p1", { hand: [card({ defId: "core-002" })], handCap: 12 }),
          opponent: emptySide("p2", { hand: { count: 3 }, handCap: 12, handMarked: 2 }),
        }),
      );
      expect(screen.getByTestId("hand-count-you")).toHaveTextContent(arabicDigits(1));
      expect(screen.getByTestId("hand-cap-you")).toHaveTextContent(`/${arabicDigits(12)}`);
      const hand = screen.getByTestId("hand-opponent");
      expect(hand).toHaveAttribute("data-count", "3");
      expect(hand).toHaveAttribute("data-marked", "2");
      expect(screen.getByTestId("hand-count-opponent")).toHaveTextContent(arabicDigits(3));
      expect(screen.getByTestId("hand-cap-opponent")).toHaveTextContent(`/${arabicDigits(12)}`);
      expect(screen.getByTestId("hand-marked-opponent")).toHaveTextContent(`${arabicDigits(2)} marked`);
    } finally {
      restore();
    }
  });

  it("R1141 the opponent's hand shows how many cards are marked, never which", () => {
    renderBoard(
      baseView({
        opponent: emptySide("p2", { hand: { count: 2 }, handMarked: 2 }),
      }),
    );
    const hand = screen.getByTestId("hand-opponent");
    expect(hand).toHaveAttribute("data-marked", "2");
    expect(screen.getByTestId("hand-marked-opponent")).toHaveTextContent("2 marked");
    // Never which: backs carry no instance id and no mark.
    expect(hand.querySelector("[data-def-id]")).toBeNull();
    expect(hand.querySelectorAll(".card-back")).toHaveLength(2);
    expect(screen.getByTestId("hand-you")).not.toHaveAttribute("data-marked");
    expect(screen.queryByTestId("hand-marked-you")).toBeNull();
  });

  it("#7519 tapping either seat's cap pill opens its hand-size bubble", () => {
    renderBoard(
      baseView({
        you: emptySide("p1", { hand: [card({ defId: "core-002" })], handCap: 12 }),
        opponent: emptySide("p2", { hand: { count: 3 }, handCap: 12 }),
      }),
    );
    for (const side of ["you", "opponent"] as const) {
      const pill = screen.getByTestId(`hand-cap-${side}`);
      // The pill keeps its text and its hover words; the bubble shows the same.
      expect(pill).toHaveTextContent("/12");
      expect(pill).toHaveAttribute("title", "Hand size 12 for the rest of the game");
      fireEvent.click(pill);
      const bubble = screen.getByTestId(BADGE_BUBBLE_TESTID);
      expect(bubble).toHaveTextContent("Hand size 12 for the rest of the game");
      expect(bubble).toHaveTextContent("Hand size");
      expect(bubble).toHaveTextContent("rest of the game");
      // A tap elsewhere dismisses it, as in badgeBubble.test.tsx.
      fireEvent.pointerDown(document.body);
      expect(screen.queryByTestId(BADGE_BUBBLE_TESTID)).toBeNull();
    }
  });

  it("#7519 tapping the opponent seat's marked pill opens its steal bubble and names no card", () => {
    renderBoard(
      baseView({
        opponent: emptySide("p2", { hand: { count: 2 }, handMarked: 2 }),
      }),
    );
    const pill = screen.getByTestId("hand-marked-opponent");
    expect(pill).toHaveTextContent("2 marked");
    fireEvent.click(pill);
    const bubble = screen.getByTestId(BADGE_BUBBLE_TESTID);
    expect(bubble).toHaveTextContent("2 marked");
    expect(bubble).toHaveTextContent("steal each marked card still in the hand");
    expect(bubble).toHaveTextContent("caster's next turn");
    // Only the count is public (R1141): the bubble names no card.
    expect(within(bubble).queryByTestId(/^hand-card-/)).toBeNull();
    expect(bubble.querySelector("[data-def-id]")).toBeNull();
    expect(screen.queryByTestId("hand-marked-you")).toBeNull();
    fireEvent.pointerDown(document.body);
    expect(screen.queryByTestId(BADGE_BUBBLE_TESTID)).toBeNull();
  });
});

describe("#3347 the hand springs", () => {
  it("#3347 a slot's translate has its own, slower transition than its transform", () => {
    const slot = boardRules().find((rule) => rule.selectors.includes(".hand-slot") && rule.body.includes("transition:"));
    expect(slot?.body).toContain("transform calc(var(--motion-fast) * var(--anim-scale)) var(--ease-standard)");
    expect(slot?.body).toContain("translate calc(var(--motion-base) * var(--anim-scale)) var(--ease-standard)");
  });

  it("#3347 at full card motion the translate settles on --ease-overshoot, the transform on --ease-standard", () => {
    const full = boardRules().find((rule) => rule.selectors.includes('.game[data-card-motion="full"] .hand-slot'));
    expect(full?.body).toBe("transition-timing-function: var(--ease-standard), var(--ease-overshoot);");
  });

  it("#3347 hovering a card parts its neighbours, at full card motion with hover previews on", () => {
    const rules = boardRules();
    const prefix = '.game[data-card-motion="full"] .hand-you[data-hover-preview="on"]';
    const after = rules.find((rule) => rule.selectors.includes(`${prefix} .hand-slot:hover ~ .hand-slot`));
    const before = rules.find((rule) => rule.selectors.includes(`${prefix} .hand-slot:has(~ .hand-slot:hover)`));
    expect(after?.body).toBe("translate: var(--hand-spread) 0;");
    expect(before?.body).toBe("translate: calc(var(--hand-spread) * -1) 0;");
    expect(rules.find((rule) => rule.selectors.includes(".hand-you .hand-cards") && rule.body.includes("--hand-spread:"))?.body).toContain(
      "--hand-spread: calc(var(--hand-card-w) * 0.18)",
    );
  });

  it("#3347 the deal flies each slot from its deck while the board is dealing, and nothing else does", () => {
    const rules = boardRules();
    const deal = rules.find((rule) => rule.selectors.includes('.game[data-dealing="true"] .hand-slot'));
    expect(deal?.body).toBe("animation: hand-deal var(--deal-ms) var(--ease-out) var(--deal-at, 0ms) both;");
    const css = readFileSync(join(HERE, "board.css"), "utf8").replace(/\s+/g, " ");
    expect(css).toContain("@keyframes hand-deal { from { translate: var(--deal-dx, 0) var(--deal-dy, 0);");
  });

  it("#3347 the Deck pile carries the riffle's leaves, and only the Deck pile", () => {
    renderBoard(baseView());
    for (const side of ["you", "opponent"] as const) {
      expect(screen.getByTestId(`library-${side}`).querySelectorAll(".pile-riffle > .pile-riffle-leaf")).toHaveLength(RIFFLE_LEAVES);
      expect(screen.getByTestId(`graveyard-${side}`).querySelector(".pile-riffle")).toBeNull();
    }
  });

  it("#3347 the leaves show only on a deck the game marks, at full card motion", () => {
    const rules = boardRules();
    const shown = rules.find((rule) => rule.selectors.includes('.game[data-card-motion="full"][data-riffle~="you"] [data-testid="library-you"] > .pile-riffle'));
    expect(shown?.body).toBe("display: block;");
    expect(shown?.selectors).toContain('.game[data-card-motion="full"][data-riffle~="opponent"] [data-testid="library-opponent"] > .pile-riffle');
    expect(rules.find((rule) => rule.selectors.includes(".pile-riffle"))?.body).toContain("display: none;");
  });
});
