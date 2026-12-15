// R3220000: the practice result draws through Dialog.tsx (amends R2127000): its ✕, Escape, Back and a click
// outside mean View the board.

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";

import { dialogTestid } from "../game/Dialog.tsx";
import { pressBack } from "../test/history.ts";
import { at } from "../test/stubServer.ts";
import type { PracticeEarning } from "./earning.ts";
import { PracticeResult } from "./PracticeResult.tsx";
import { practiceTestid } from "./testids.ts";

afterEach(() => {
  cleanup();
  resetLocaleForTests();
});

function renderResult() {
  const handlers = { onPlayAgain: vi.fn(), onChangeSetup: vi.fn(), onMenu: vi.fn(), onViewBoard: vi.fn() };
  render(<PracticeResult result={{ winner: "p2", reason: "concede" }} viewer="p1" difficulty="easy" {...handlers} />);
  return handlers;
}

describe("R3220000 the practice result is a dialog", () => {
  it("R3220000 the practice result draws through Dialog, and its ✕, Escape, a click outside and View the board view the board", () => {
    const { onPlayAgain, onChangeSetup, onViewBoard } = renderResult();
    const dialog = screen.getByTestId(practiceTestid.result);
    expect(dialog).toHaveAttribute("role", "dialog");
    expect(dialog).toHaveAttribute("data-outcome", "loss");
    expect(dialog).toHaveClass("dialog", "practice-result");
    expect(dialog).toHaveAccessibleName("Defeat");
    expect(dialog).toHaveAccessibleDescription("You conceded.");
    expect(screen.getByTestId(practiceTestid.playAgain)).toHaveFocus();
    expect(screen.getByTestId(practiceTestid.playAgain)).toHaveClass("button-primary");
    expect(screen.getByTestId(practiceTestid.changeSetup)).toHaveClass("button-secondary");

    fireEvent.click(screen.getByTestId(dialogTestid.close));
    fireEvent.keyDown(window, { key: "Escape" });
    const scrim = dialog.parentElement;
    if (scrim === null) throw new Error("no scrim");
    fireEvent.click(scrim);
    fireEvent.click(dialog);
    fireEvent.click(screen.getByTestId(practiceTestid.viewBoard));
    expect(onViewBoard).toHaveBeenCalledTimes(4);
    expect(onPlayAgain).not.toHaveBeenCalled();
    expect(onChangeSetup).not.toHaveBeenCalled();
  });

  it("R3220000 Back views the board and keeps the address (amends R2127000)", async () => {
    at("/decks");
    window.history.pushState(null, "", "/practice");
    const { onPlayAgain, onViewBoard } = renderResult();
    await pressBack();
    expect(onViewBoard).toHaveBeenCalledTimes(1);
    expect(onPlayAgain).not.toHaveBeenCalled();
    expect(window.location.pathname).toBe("/practice");
  });
});

describe("R4742000 the practice result offers Main menu", () => {
  it("R4742000 the practice result offers Main menu last, after Play again and Change setup", () => {
    const { onPlayAgain, onChangeSetup, onMenu, onViewBoard } = renderResult();
    const row = screen.getByTestId(practiceTestid.result).querySelector(".dialog__actions");
    if (row === null) throw new Error("no answers");
    expect(Array.from(row.querySelectorAll("button"), (button) => button.dataset.testid)).toEqual([
      practiceTestid.playAgain,
      practiceTestid.changeSetup,
      practiceTestid.mainMenu,
    ]);
    const menu = screen.getByTestId(practiceTestid.mainMenu);
    expect(menu).toHaveClass("button-secondary");
    expect(menu).toHaveTextContent("Main menu");
    // Play again still takes the focus and the primary look.
    expect(screen.getByTestId(practiceTestid.playAgain)).toHaveFocus();
    expect(screen.getByTestId(practiceTestid.playAgain)).toHaveClass("button-primary");

    fireEvent.click(menu);
    expect(onMenu).toHaveBeenCalledTimes(1);
    expect(onPlayAgain).not.toHaveBeenCalled();
    expect(onChangeSetup).not.toHaveBeenCalled();
    expect(onViewBoard).not.toHaveBeenCalled();
  });
});

describe("R1303000 the practice result offers Try again beside a claim that never reached the server", () => {
  function renderEarning(earning: PracticeEarning, onRetryEarning?: () => void): void {
    render(
      <PracticeResult
        result={{ winner: "p2", reason: "concede" }}
        viewer="p1"
        difficulty="easy"
        onPlayAgain={vi.fn()}
        onChangeSetup={vi.fn()}
        onMenu={vi.fn()}
        onViewBoard={vi.fn()}
        earning={earning}
        {...(onRetryEarning === undefined ? {} : { onRetryEarning })}
      />,
    );
  }

  it("R1303000 the unreachable line has a Try again that calls the handler", () => {
    const onRetry = vi.fn();
    renderEarning({ kind: "unreachable" }, onRetry);
    expect(screen.getByTestId(practiceTestid.resultEarning)).toHaveTextContent(/^The server could not check this game\.$/);
    const button = screen.getByTestId(practiceTestid.resultEarningRetry);
    expect(button).toHaveTextContent("Try again");
    fireEvent.click(button);
    expect(onRetry).toHaveBeenCalledTimes(1);
  });

  it("R1303000 no other earning kind, and no handler, shows it", () => {
    const onRetry = vi.fn();
    const others: PracticeEarning[] = [
      { kind: "pending" },
      { kind: "paid", jlore: 1, xp: 2, jloreCapped: false },
      { kind: "refused", reason: "expired" },
      { kind: "unearned", reason: null },
    ];
    for (const earning of others) {
      renderEarning(earning, onRetry);
      expect(screen.queryByTestId(practiceTestid.resultEarningRetry), earning.kind).toBeNull();
      cleanup();
    }
    renderEarning({ kind: "unreachable" });
    expect(screen.queryByTestId(practiceTestid.resultEarningRetry)).toBeNull();
  });

  it("R1303000 the already-counted sentence and the button render in Chinese", async () => {
    await setLocale("zh-CN");
    renderEarning({ kind: "refused", reason: "already_claimed", retried: true });
    expect(screen.getByTestId(practiceTestid.resultEarning)).toHaveTextContent("本局已计入。");
    cleanup();
    renderEarning({ kind: "unreachable" }, vi.fn());
    expect(screen.getByTestId(practiceTestid.resultEarningRetry)).toHaveTextContent("重试");
  });
});
