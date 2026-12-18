// Both board Stay confirms share one contract (StayConfirm.tsx): giving up the game and leaving a
// live match render the same `alertdialog` with Stay first (the primary default, holding the focus)
// and one danger act last, and Escape means Stay. Per-route testids ride through unchanged.

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import ConfirmConcede from "./ConfirmConcede.tsx";
import ConfirmLeaveMatch, { leaveMatchTestid } from "./ConfirmLeaveMatch.tsx";
import { press } from "../test/ui.ts";

afterEach(cleanup);

type Case = {
  /** What the run names the dialog. */
  name: string;
  dialog: string;
  stay: string;
  confirm: string;
  renderDialog: (onStay: () => void, onConfirm: () => void) => { container: HTMLElement };
};

const custom = { dialog: "custom-leave-dialog", stay: "custom-leave-stay", leave: "custom-leave-go" } as const;

const cases: readonly Case[] = [
  {
    name: "concede",
    dialog: "concede-dialog",
    stay: "concede-cancel",
    confirm: "concede-confirm",
    renderDialog: (onStay, onConfirm) =>
      render(<ConfirmConcede onCancel={onStay} onConfirm={onConfirm} />),
  },
  {
    name: "leave with its own testids",
    dialog: leaveMatchTestid.dialog,
    stay: leaveMatchTestid.stay,
    confirm: leaveMatchTestid.leave,
    renderDialog: (onStay, onConfirm) =>
      render(<ConfirmLeaveMatch onStay={onStay} onLeave={onConfirm} />),
  },
  {
    name: "leave with custom testids",
    dialog: custom.dialog,
    stay: custom.stay,
    confirm: custom.leave,
    renderDialog: (onStay, onConfirm) =>
      render(<ConfirmLeaveMatch onStay={onStay} onLeave={onConfirm} testids={{ ...custom }} />),
  },
];

function buttonsOf(dialog: HTMLElement): HTMLElement[] {
  return [...dialog.querySelectorAll<HTMLElement>("button")];
}

describe("both board confirms share the Stay-primary contract", () => {
  for (const current of cases) {
    it(`${current.name} is a Stay-first alertdialog with one danger act last`, () => {
      current.renderDialog(vi.fn(), vi.fn());
      const dialog = screen.getByTestId(current.dialog);
      expect(dialog).toHaveAttribute("role", "alertdialog");
      expect(dialog).toHaveAttribute("aria-modal", "true");
      const buttons = buttonsOf(dialog);
      expect(buttons).toHaveLength(2);
      expect(buttons[0]).toHaveTextContent("Stay");
      expect(buttons[0]).toHaveClass("button-primary");
      expect(buttons[0]).toHaveFocus();
      expect(buttons[1]).toHaveClass("button-danger");
      expect(screen.getByTestId(current.stay)).toBe(buttons[0]);
      expect(screen.getByTestId(current.confirm)).toBe(buttons[1]);
    });

    it(`${current.name} answers Stay by its button, Escape and a click outside, and the act by its own`, () => {
      const onStay = vi.fn();
      const onConfirm = vi.fn();
      const { container } = current.renderDialog(onStay, onConfirm);
      fireEvent.click(screen.getByTestId(current.stay));
      expect(onStay).toHaveBeenCalledTimes(1);
      press("Escape");
      expect(onStay).toHaveBeenCalledTimes(2);
      const scrim = container.querySelector(".dialog-scrim");
      if (scrim === null) throw new Error("no scrim");
      fireEvent.click(scrim);
      expect(onStay).toHaveBeenCalledTimes(3);
      expect(onConfirm).not.toHaveBeenCalled();
      fireEvent.click(screen.getByTestId(current.confirm));
      expect(onConfirm).toHaveBeenCalledTimes(1);
      expect(onStay).toHaveBeenCalledTimes(3);
    });
  }
});
