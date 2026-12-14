// "Concede this game?" (ConfirmConcede.tsx), on its own and as Game.tsx mounts it for every mode:
// the board's Concede control only asks, and only the dialog's Concede sends `{ type: "concede" }`.
// Keep playing, Escape, Back (R2127000) and a click outside close it.

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { ActionBody, PlayerView } from "@jackioh/shared";

import ConfirmConcede, { CONCEDE_BODY, CONCEDE_TITLE } from "./ConfirmConcede.tsx";
import Game from "./Game.tsx";
import { baseView, card, emptySide, pendingFor } from "../test/fixtures.ts";
import { pressBack } from "../test/history.ts";
import { at } from "../test/stubServer.ts";
import { press } from "../test/ui.ts";

afterEach(cleanup);

const LEGAL: ActionBody[] = [{ type: "endTurn" }, { type: "offerDraw" }, { type: "concede" }];

function renderGame(view: PlayerView = baseView(), legal: readonly ActionBody[] = LEGAL) {
  const onAction = vi.fn<(body: ActionBody) => void>();
  const utils = render(<Game view={view} legal={legal} onAction={onAction} />);
  return { onAction, ...utils };
}

describe("ConfirmConcede on its own", () => {
  it("is a labeled, described, modal alertdialog that asks the question and says what follows", () => {
    render(<ConfirmConcede onConfirm={vi.fn()} onCancel={vi.fn()} />);
    const dialog = screen.getByTestId("concede-dialog");
    expect(dialog).toHaveAttribute("role", "alertdialog");
    expect(dialog).toHaveAttribute("aria-modal", "true");
    expect(dialog).toHaveAccessibleName(CONCEDE_TITLE);
    expect(dialog).toHaveAccessibleDescription(CONCEDE_BODY);
    expect(CONCEDE_TITLE).toBe("Concede this game?");
    expect(screen.getByTestId("concede-confirm")).toHaveTextContent("Concede");
    expect(screen.getByTestId("concede-cancel")).toHaveTextContent("Stay");
    // #3219: the act that cannot be taken back is the danger role, the safe choice the primary.
    expect(screen.getByTestId("concede-confirm")).toHaveClass("button-danger");
    expect(screen.getByTestId("concede-cancel")).toHaveClass("button-primary");
  });

  it("says its caller's body in place of the usual one", () => {
    render(<ConfirmConcede onConfirm={vi.fn()} onCancel={vi.fn()} body="Custom" />);
    const dialog = screen.getByTestId("concede-dialog");
    expect(dialog).toHaveAccessibleDescription("Custom");
    expect(dialog).not.toHaveTextContent(CONCEDE_BODY);
    expect(dialog).toHaveAccessibleName(CONCEDE_TITLE);
  });

  it("starts with the focus on Keep playing, the safe choice", () => {
    render(<ConfirmConcede onConfirm={vi.fn()} onCancel={vi.fn()} />);
    expect(screen.getByTestId("concede-cancel")).toHaveFocus();
  });

  it("keeps Tab and Shift+Tab between its two buttons", () => {
    render(<ConfirmConcede onConfirm={vi.fn()} onCancel={vi.fn()} />);
    const stay = screen.getByTestId("concede-cancel");
    const concede = screen.getByTestId("concede-confirm");
    press("Tab");
    expect(concede).toHaveFocus();
    press("Tab");
    expect(stay).toHaveFocus();
    press("Tab", { shiftKey: true });
    expect(concede).toHaveFocus();
    press("Tab", { shiftKey: true });
    expect(stay).toHaveFocus();
  });

  it("keeps Tab inside even once the focus has left the buttons (a click on the text or the page)", () => {
    render(
      <>
        <button type="button" data-testid="behind">
          behind
        </button>
        <ConfirmConcede onConfirm={vi.fn()} onCancel={vi.fn()} />
      </>,
    );
    // The panel itself can hold the focus, so a click on its text leaves it inside.
    expect(screen.getByTestId("concede-dialog")).toHaveAttribute("tabindex", "-1");
    for (const shiftKey of [false, true]) {
      (document.activeElement as HTMLElement | null)?.blur();
      fireEvent.keyDown(document.body, { key: "Tab", shiftKey });
      expect(screen.getByTestId("behind")).not.toHaveFocus();
      expect([screen.getByTestId("concede-cancel"), screen.getByTestId("concede-confirm")]).toContain(document.activeElement);
    }
  });

  it("Concede confirms; Keep playing, Escape and a click outside the panel cancel", () => {
    const onConfirm = vi.fn();
    const onCancel = vi.fn();
    const { container } = render(<ConfirmConcede onConfirm={onConfirm} onCancel={onCancel} />);

    fireEvent.click(screen.getByTestId("concede-cancel"));
    press("Escape");
    fireEvent.keyDown(window, { key: "Escape" });
    const scrim = container.querySelector(".dialog-scrim");
    if (scrim === null) throw new Error("no scrim");
    fireEvent.click(scrim);
    // A click inside the panel is not a click outside it.
    fireEvent.click(screen.getByTestId("concede-dialog"));
    expect(onCancel).toHaveBeenCalledTimes(4);
    expect(onConfirm).not.toHaveBeenCalled();

    fireEvent.click(screen.getByTestId("concede-confirm"));
    expect(onConfirm).toHaveBeenCalledTimes(1);
  });
});

describe("the board's Concede control asks first, in every mode (Game.tsx)", () => {
  it("opens the dialog and sends nothing; the control keeps its concede testid", () => {
    const { onAction } = renderGame();
    const control = screen.getByTestId("concede");
    expect(control.tagName).toBe("BUTTON");
    fireEvent.click(control);
    expect(screen.getByTestId("concede-dialog")).toBeInTheDocument();
    expect(onAction).not.toHaveBeenCalled();
  });

  it("keeps the usual wording unless the route passes its own concedeBody", () => {
    const { onAction } = renderGame();
    fireEvent.click(screen.getByTestId("concede"));
    expect(screen.getByTestId("concede-dialog")).toHaveAccessibleDescription(CONCEDE_BODY);
    cleanup();

    render(<Game view={baseView()} legal={LEGAL} onAction={onAction} concedeBody="Custom" />);
    fireEvent.click(screen.getByTestId("concede"));
    expect(screen.getByTestId("concede-dialog")).toHaveAccessibleDescription("Custom");
    // Only the words change: Concede still sends the one concede.
    fireEvent.click(screen.getByTestId("concede-confirm"));
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith({ type: "concede" });
  });

  it("only the dialog's Concede sends { type: \"concede\" }, once, and the dialog closes", () => {
    const { onAction } = renderGame();
    fireEvent.click(screen.getByTestId("concede"));
    fireEvent.click(screen.getByTestId("concede-confirm"));
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith({ type: "concede" });
    expect(screen.queryByTestId("concede-dialog")).toBeNull();
  });

  // R7329000: Concede is a row of ⋯'s menu on every layout, and the menu closes as the row is pressed, so the
  // focus goes back to ⋯, the control that opened it (as on a phone, #2645).
  it("Keep playing closes it, sends nothing and puts the focus back on ⋯, whose menu holds Concede", () => {
    const { onAction } = renderGame();
    const menu = screen.getByTestId("match-menu");
    fireEvent.click(menu);
    fireEvent.click(screen.getByTestId("concede"));
    expect(screen.getByTestId("concede-cancel")).toHaveFocus();
    fireEvent.click(screen.getByTestId("concede-cancel"));
    expect(screen.queryByTestId("concede-dialog")).toBeNull();
    expect(onAction).not.toHaveBeenCalled();
    expect(menu).toHaveFocus();
  });

  it("Escape is Keep playing, and the focus goes back to ⋯", () => {
    const { onAction } = renderGame();
    const menu = screen.getByTestId("match-menu");
    fireEvent.click(menu);
    fireEvent.click(screen.getByTestId("concede"));
    act(() => {
      press("Escape");
    });
    expect(screen.queryByTestId("concede-dialog")).toBeNull();
    expect(onAction).not.toHaveBeenCalled();
    expect(menu).toHaveFocus();
  });

  it("a greyed-out Concede opens nothing (the engine did not list it)", () => {
    renderGame(baseView(), [{ type: "endTurn" }]);
    fireEvent.click(screen.getByTestId("concede"));
    expect(screen.queryByTestId("concede-dialog")).toBeNull();
  });

  it("the game ending while it is open closes it, and a hotseat hand-over drops the question for good", () => {
    const onAction = vi.fn();
    const { rerender } = render(<Game view={baseView()} legal={LEGAL} onAction={onAction} />);
    fireEvent.click(screen.getByTestId("concede"));
    expect(screen.getByTestId("concede-dialog")).toBeInTheDocument();

    rerender(<Game view={baseView({ viewer: "p2" })} legal={LEGAL} onAction={onAction} />);
    expect(screen.queryByTestId("concede-dialog")).toBeNull();
    rerender(<Game view={baseView()} legal={LEGAL} onAction={onAction} />);
    expect(screen.queryByTestId("concede-dialog"), "handing back does not reopen it").toBeNull();

    fireEvent.click(screen.getByTestId("concede"));
    expect(screen.getByTestId("concede-dialog")).toBeInTheDocument();
    rerender(<Game view={baseView({ result: { winner: "p2", reason: "hero-death" } })} legal={[]} onAction={onAction} />);
    expect(screen.queryByTestId("concede-dialog")).toBeNull();
    expect(onAction).not.toHaveBeenCalled();
  });

  it("works in the mulligan too, where concede is the only other move (R211)", () => {
    const view = baseView({ turn: 0, phase: "mulligan", pending: { forYou: false, pendingFor: "p2" } });
    const { onAction } = renderGame(view, [{ type: "concede" }]);
    fireEvent.click(screen.getByTestId("concede"));
    fireEvent.click(screen.getByTestId("concede-confirm"));
    expect(onAction).toHaveBeenCalledWith({ type: "concede" });
  });
});

describe("R2127000 the browser's Back over the question", () => {
  /** The game's screen, one Back after `/decks`. */
  function arrive(): void {
    at("/decks");
    window.history.pushState(null, "", "/practice");
  }

  const discover = baseView({
    pending: pendingFor("discover", [
      { key: "mode:core-043", label: "Flood", defId: "core-043" },
      { key: "mode:core-055", label: "Archivist", defId: "core-055" },
      { key: "mode:core-066", label: "Lava Golem", defId: "core-066" },
    ]),
  });
  const mulligan = baseView({
    you: emptySide("p1", {
      hand: [card({ instanceId: "h1", defId: "core-002" }), card({ instanceId: "h2", defId: "core-019" })],
    }),
    pending: pendingFor(
      "mulligan",
      [
        { key: "h1", label: "One", instanceId: "h1" },
        { key: "h2", label: "Two", instanceId: "h2" },
      ],
      { min: 0, max: 2 },
    ),
  });

  it("R2127000 Back means Keep playing: the question closes, nothing is sent, and the game and its address stay", async () => {
    arrive();
    const { onAction } = renderGame();
    // R7329000: Concede is a row of ⋯'s menu, so the focus goes back to ⋯.
    const menu = screen.getByTestId("match-menu");
    fireEvent.click(menu);
    fireEvent.click(screen.getByTestId("concede"));
    expect(screen.getByTestId("concede-dialog")).toBeInTheDocument();

    await pressBack();
    expect(screen.queryByTestId("concede-dialog")).toBeNull();
    expect(onAction).not.toHaveBeenCalled();
    expect(menu).toHaveFocus();
    expect(window.location.pathname).toBe("/practice");
  });

  it("R2127000 with a Prompt or the mulligan on top Back works as before, and a concede asked over the mulligan closes first", async () => {
    for (const view of [discover, mulligan]) {
      arrive();
      const { onAction } = renderGame(view, [{ type: "concede" }]);
      expect(screen.getByTestId("prompt-modal")).toBeInTheDocument();
      await pressBack();
      expect(window.location.pathname, "Back is the browser's, as before").toBe("/decks");
      expect(screen.getByTestId("prompt-modal")).toBeInTheDocument();
      expect(onAction).not.toHaveBeenCalled();
      cleanup();
    }

    arrive();
    const { onAction } = renderGame(mulligan, [{ type: "concede" }]);
    fireEvent.click(screen.getByTestId("concede"));
    await pressBack();
    expect(screen.queryByTestId("concede-dialog")).toBeNull();
    expect(screen.getByTestId("prompt-modal")).toHaveAttribute("data-prompt-kind", "mulligan");
    expect(window.location.pathname).toBe("/practice");
    await pressBack();
    expect(window.location.pathname).toBe("/decks");
    expect(onAction).not.toHaveBeenCalled();
  });
});
