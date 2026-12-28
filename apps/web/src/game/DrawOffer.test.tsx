// The draw offer on the table (DrawOffer.tsx, §2.5, R36, R269), read off the view alone. All of it
// is the `draw-toast` element the animation table's `drawOffered` / `drawAnswered` rows play on.

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { ActionBody, GameEvent, PlayerView } from "@jackioh/shared";

import { BADGE_BUBBLE_TESTID } from "./badgeBubble.tsx";
import { DRAW_TEXT, drawNoticeFor } from "./DrawOffer.tsx";
import Game from "./Game.tsx";
import { baseView, withEvents } from "../test/fixtures.ts";

afterEach(cleanup);

const OFFER_BY_P1: GameEvent = { type: "drawOffered", player: "p1" };
const OFFER_BY_P2: GameEvent = { type: "drawOffered", player: "p2" };
const ANSWER: readonly ActionBody[] = [
  { type: "answerDraw", accept: true },
  { type: "answerDraw", accept: false },
  { type: "concede" },
];

/** p1's view; `by` stands an offer (R269), `events` is the window. */
function view(over: { by?: "p1" | "p2"; events?: GameEvent[]; viewer?: "p1" | "p2" } & Partial<PlayerView> = {}): PlayerView {
  const { by, events = [], ...rest } = over;
  return withEvents(baseView({ ...(by === undefined ? {} : { drawOffer: { by } }), ...rest }), events);
}

function renderGame(v: PlayerView, legal: readonly ActionBody[] = []) {
  const onAction = vi.fn<(body: ActionBody) => void>();
  render(<Game view={v} legal={legal} onAction={onAction} />);
  return onAction;
}

describe("drawNoticeFor", () => {
  it("R269 a standing offer: waiting for the offerer, a question for the other seat", () => {
    expect(drawNoticeFor(view({ by: "p1", events: [OFFER_BY_P1] }))).toEqual({ kind: "waiting" });
    expect(drawNoticeFor(view({ by: "p2", events: [OFFER_BY_P2], active: "p2" }))).toEqual({ kind: "offered" });
  });

  it("nothing when no offer was made in the window", () => {
    expect(drawNoticeFor(view())).toBeNull();
    expect(drawNoticeFor(view({ events: [{ type: "turnStarted", player: "p1", turn: 3 }] }))).toBeNull();
  });

  it("a decline, for the rest of that turn, from each side", () => {
    const declinedByP2: GameEvent = { type: "drawAnswered", player: "p2", accept: false };
    expect(drawNoticeFor(view({ events: [OFFER_BY_P1, declinedByP2] }))).toEqual({ kind: "declined", byYou: false });
    expect(drawNoticeFor(view({ viewer: "p2", events: [OFFER_BY_P1, declinedByP2] }))).toEqual({ kind: "declined", byYou: true });
    // The next turn has begun: the news is old.
    expect(
      drawNoticeFor(view({ events: [OFFER_BY_P1, declinedByP2, { type: "turnStarted", player: "p2", turn: 4 }] })),
    ).toBeNull();
  });

  it("an acceptance", () => {
    expect(drawNoticeFor(view({ events: [OFFER_BY_P1, { type: "drawAnswered", player: "p2", accept: true }] }))).toEqual({
      kind: "accepted",
    });
  });

  it("R269 an offer that lapsed unanswered reads as expired through the turn after it, then nothing", () => {
    const lapsed = [OFFER_BY_P1, { type: "turnEnded", player: "p1", turn: 3, unspentMana: 0 }, { type: "turnStarted", player: "p2", turn: 4 }] as GameEvent[];
    expect(drawNoticeFor(view({ events: lapsed }))).toEqual({ kind: "expired" });
    expect(drawNoticeFor(view({ viewer: "p2", events: lapsed }))).toEqual({ kind: "expired" });
    expect(drawNoticeFor(view({ events: [...lapsed, { type: "turnStarted", player: "p1", turn: 5 }] }))).toBeNull();
  });

  it("R269 only view.drawOffer says an offer stands: an unanswered offer without it is shown as nothing", () => {
    expect(drawNoticeFor(view({ events: [OFFER_BY_P2] }))).toBeNull();
    expect(drawNoticeFor(view({ events: [OFFER_BY_P1] }))).toBeNull();
  });

  it("R216 a finished game shows no standing offer and no decline, on either seat, however it ended", () => {
    const over = { winner: "p2", reason: "concede" } as const;
    const lists: GameEvent[][] = [
      [OFFER_BY_P1],
      [OFFER_BY_P2],
      [OFFER_BY_P1, { type: "drawAnswered", player: "p2", accept: false }],
      [OFFER_BY_P1, { type: "turnStarted", player: "p2", turn: 5 }],
    ];
    for (const events of lists) expect(drawNoticeFor({ ...view({ events }), result: over })).toBeNull();
    // An accepted offer is how that game ended, and it still says so.
    const accepted: PlayerView = {
      ...view({ events: [OFFER_BY_P1, { type: "drawAnswered", player: "p2", accept: true }] }),
      result: { winner: "draw", reason: "draw-accepted" },
    };
    expect(drawNoticeFor(accepted)).toEqual({ kind: "accepted" });
  });
});

describe("the offerer", () => {
  it("R269 sees 'Draw offered — waiting for reply' while its offer stands, and no answers", () => {
    renderGame(view({ by: "p1", events: [OFFER_BY_P1] }), [{ type: "endTurn" }, { type: "concede" }]);
    expect(screen.getByTestId("draw-offer-status")).toHaveTextContent("Draw offered — waiting for reply");
    expect(screen.getByTestId("draw-toast")).toHaveAttribute("data-draw", "waiting");
    expect(screen.queryByTestId("draw-accept")).toBeNull();
    expect(screen.queryByTestId("draw-decline")).toBeNull();
  });

  it("sees 'Your opponent declined the draw' after a decline", () => {
    renderGame(view({ events: [OFFER_BY_P1, { type: "drawAnswered", player: "p2", accept: false }] }));
    const outcome = screen.getByTestId("draw-outcome");
    expect(outcome).toHaveAttribute("data-outcome", "declined");
    expect(outcome).toHaveTextContent(DRAW_TEXT.declinedByOpponent);
    expect(DRAW_TEXT.declinedByOpponent).toBe("Your opponent declined the draw");
    expect(screen.queryByTestId("draw-offer-status")).toBeNull();
  });
});

describe("the seat that answers", () => {
  it("R36 sees 'Your opponent offers a draw' as a labeled region beside the board, not a modal", () => {
    renderGame(view({ by: "p2", active: "p2", events: [OFFER_BY_P2] }), ANSWER);
    const offer = screen.getByTestId("draw-offer");
    expect(offer).toHaveAttribute("role", "region");
    expect(offer).toHaveAccessibleName(DRAW_TEXT.offered);
    expect(offer).toHaveTextContent("Your opponent offers a draw");
    expect(offer.closest("[aria-live]"), "announced as it arrives").not.toBeNull();
    expect(document.querySelector("[aria-modal='true']"), "the board stays usable").toBeNull();
    expect(screen.getByTestId("board")).toBeInTheDocument();
  });

  it("R36 Accept and Decline send the engine's own answerDraw bodies", () => {
    const onAction = renderGame(view({ by: "p2", active: "p2", events: [OFFER_BY_P2] }), ANSWER);
    fireEvent.click(screen.getByTestId("draw-accept"));
    expect(onAction).toHaveBeenLastCalledWith({ type: "answerDraw", accept: true });
    fireEvent.click(screen.getByTestId("draw-decline"));
    expect(onAction).toHaveBeenLastCalledWith({ type: "answerDraw", accept: false });
    expect(onAction).toHaveBeenCalledTimes(2);
  });

  it("the answers are buttons, reachable from the keyboard, in the order Accept then Decline", () => {
    renderGame(view({ by: "p2", active: "p2", events: [OFFER_BY_P2] }), ANSWER);
    const accept = screen.getByTestId("draw-accept");
    const decline = screen.getByTestId("draw-decline");
    expect(accept.tagName).toBe("BUTTON");
    expect(decline.tagName).toBe("BUTTON");
    expect(accept.compareDocumentPosition(decline) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    accept.focus();
    expect(accept).toHaveFocus();
  });

  it("the answers are live only when legal lists them (a prompt is open, say), and never fire otherwise", () => {
    const onAction = renderGame(view({ by: "p2", active: "p2", events: [OFFER_BY_P2] }), [{ type: "concede" }]);
    expect(screen.getByTestId("draw-accept")).toBeDisabled();
    expect(screen.getByTestId("draw-decline")).toBeDisabled();
    fireEvent.click(screen.getByTestId("draw-accept"));
    expect(onAction).not.toHaveBeenCalled();
  });

  it("sees 'You declined the draw' after its own decline", () => {
    renderGame(view({ viewer: "p1", active: "p2", events: [OFFER_BY_P2, { type: "drawAnswered", player: "p1", accept: false }] }));
    expect(screen.getByTestId("draw-outcome")).toHaveTextContent("You declined the draw");
    expect(screen.queryByTestId("draw-offer")).toBeNull();
  });
});

describe("the answers while the board catches up", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("R36 an offered draw hides its answers while the board lags, then answers once caught up", () => {
    const start: GameEvent = { type: "turnStarted", player: "p1", turn: 3 };
    // A hit on the viewer's hero: an event the runner animates, so it holds the new view back.
    const hit: GameEvent = { type: "damage", sourceId: null, targetId: "hero-p1", amount: 3, combat: false };
    const before = view({ events: [start] });
    const after = view({ by: "p2", events: [start, hit, OFFER_BY_P2] });
    const onAction = vi.fn<(body: ActionBody) => void>();
    const { rerender } = render(<Game view={before} legal={[]} onAction={onAction} />);
    rerender(<Game view={after} legal={ANSWER} onAction={onAction} />);

    // The newest view offers a draw while the board still plays the hit: the line shows, with no dead answers.
    expect(screen.getByTestId("animation-queue")).toBeInTheDocument();
    expect(screen.getByTestId("draw-offer")).toHaveTextContent("Your opponent offers a draw");
    expect(screen.queryByTestId("draw-accept")).toBeNull();
    expect(screen.queryByTestId("draw-decline")).toBeNull();

    // The runner drains; the board shows the offered view, and both answers go live.
    act(() => {
      vi.advanceTimersByTime(10_000);
    });
    expect(screen.queryByTestId("animation-queue")).toBeNull();
    expect(screen.getByTestId("draw-accept")).not.toBeDisabled();
    expect(screen.getByTestId("draw-decline")).not.toBeDisabled();
    fireEvent.click(screen.getByTestId("draw-accept"));
    expect(onAction).toHaveBeenLastCalledWith({ type: "answerDraw", accept: true });
    fireEvent.click(screen.getByTestId("draw-decline"));
    expect(onAction).toHaveBeenLastCalledWith({ type: "answerDraw", accept: false });
    expect(onAction).toHaveBeenCalledTimes(2);
  });
});

describe("outcomes on both seats", () => {
  it("R36 an accepted offer: 'Game drawn by agreement' in the result on both seats", () => {
    for (const viewer of ["p1", "p2"] as const) {
      renderGame(
        view({
          viewer,
          events: [OFFER_BY_P1, { type: "drawAnswered", player: "p2", accept: true }, { type: "gameOver", winner: "draw", reason: "draw-accepted" }],
          result: { winner: "draw", reason: "draw-accepted" },
        }),
      );
      const result = screen.getByTestId("result-overlay");
      expect(result).toHaveAttribute("data-outcome", "draw");
      expect(result).toHaveTextContent("Draw");
      expect(result).toHaveTextContent("Game drawn by agreement");
      expect(screen.getByTestId("draw-outcome")).toHaveAttribute("data-outcome", "accepted");
      cleanup();
    }
  });

  it("R269 a lapsed offer reads 'The draw offer expired' on both seats", () => {
    const events = [OFFER_BY_P1, { type: "turnStarted", player: "p2", turn: 4 }] as GameEvent[];
    for (const viewer of ["p1", "p2"] as const) {
      renderGame(view({ viewer, active: "p2", events }));
      expect(screen.getByTestId("draw-outcome")).toHaveTextContent("The draw offer expired");
      expect(screen.getByTestId("draw-outcome")).toHaveAttribute("data-outcome", "expired");
      cleanup();
    }
  });

  it("with no offer, no draw-toast at all (the live region is there, empty)", () => {
    renderGame(view());
    expect(screen.queryByTestId("draw-toast")).toBeNull();
    const region = document.querySelector(".draw-notices");
    expect(region).not.toBeNull();
    expect(region).toHaveAttribute("aria-live", "assertive");
    expect(region?.textContent).toBe("");
  });
});

describe("the Offer draw control", () => {
  it("R36 while a declined offer blocks the viewer, it names their turns left and sends nothing", () => {
    const onAction = renderGame(view({ drawOfferBlockedTurns: 2 }), [{ type: "endTurn" }, { type: "concede" }]);
    const control = screen.getByTestId("offer-draw");
    expect(control).toHaveTextContent("Draw blocked (2)");
    expect(control).toHaveAttribute("title", "Offer draw blocked (2 of your turns left)");
    expect(control).toBeDisabled();
    fireEvent.click(control);
    expect(onAction).not.toHaveBeenCalled();
  });

  it("R36 a tap on the blocked control opens its turns-left words in a bubble and sends nothing", () => {
    const onAction = renderGame(view({ drawOfferBlockedTurns: 2 }), [{ type: "endTurn" }, { type: "concede" }]);
    const control = screen.getByTestId("offer-draw");
    const tap = screen.getByTestId("offer-draw-tap");
    expect(tap).toContainElement(control);
    expect(screen.queryByTestId(BADGE_BUBBLE_TESTID)).toBeNull();

    // The dead button fires nothing; the wrapper takes the tap, and the bubble holds the hover's own words.
    fireEvent.click(tap);
    const bubble = screen.getByTestId(BADGE_BUBBLE_TESTID);
    expect(bubble).toHaveTextContent("Offer draw blocked (2 of your turns left)");
    expect(bubble.textContent).toBe(control.getAttribute("title"));
    expect(control).toHaveTextContent("Draw blocked (2)");
    expect(control).toBeDisabled();
    fireEvent.click(control);
    expect(onAction).not.toHaveBeenCalled();

    // A tap elsewhere closes it, as every bubble does.
    fireEvent.pointerDown(document.body);
    expect(screen.queryByTestId(BADGE_BUBBLE_TESTID)).toBeNull();
    expect(onAction).not.toHaveBeenCalled();
  });

  it("R36 with no block there is no tap wrapper and no bubble", () => {
    renderGame(view(), [{ type: "endTurn" }, { type: "offerDraw" }, { type: "concede" }]);
    expect(screen.queryByTestId("offer-draw-tap")).toBeNull();
    expect(screen.queryByTestId(BADGE_BUBBLE_TESTID)).toBeNull();
  });

  it("R36 with no block it reads Offer draw, has no tooltip and sends the listed offerDraw", () => {
    const onAction = renderGame(view(), [{ type: "endTurn" }, { type: "offerDraw" }, { type: "concede" }]);
    const control = screen.getByTestId("offer-draw");
    expect(control).toHaveTextContent("Offer draw");
    expect(control).not.toHaveAttribute("title");
    fireEvent.click(control);
    expect(onAction).toHaveBeenCalledWith({ type: "offerDraw" });
  });

  it("#2883 a board with showOfferDraw off (practice's) draws no Offer draw, even while offerDraw is listed, and keeps Concede", () => {
    const onAction = vi.fn<(body: ActionBody) => void>();
    render(
      <Game
        view={view()}
        legal={[{ type: "endTurn" }, { type: "offerDraw" }, { type: "concede" }]}
        onAction={onAction}
        showOfferDraw={false}
      />,
    );
    expect(screen.queryByTestId("offer-draw")).toBeNull();
    expect(screen.getByTestId("concede")).toBeEnabled();
    expect(onAction).not.toHaveBeenCalled();
  });
});
