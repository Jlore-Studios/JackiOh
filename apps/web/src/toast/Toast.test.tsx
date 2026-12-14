// R7325000: the one toast stack and its card. Every toast, whichever screen raises it, is a card in the window's
// one stack (or a dialog's own, `ToastScope`): newest first, `TOAST_STACK_MAX` shown and the rest counted, an
// error an `alert` and the rest a `status`, news gone after its timeout while an answer waits, the stack held
// while a board is shown, and no slide under Reduce motion.

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { useState, type ReactElement } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { useMarkBoardShown } from "../game/boardShown.ts";
import { __resetSettingsForTests, writeSettings } from "../settings/store.ts";
import { TOAST_INFO_MS, TOAST_STACK_MAX, windowToastStack } from "./stack.ts";
import { Toast, ToastScope, type ToastKind } from "./Toast.tsx";
import { toastTestid } from "./testids.ts";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  __resetSettingsForTests();
});

/** The cards of the window's stack, top first. */
function cards(): HTMLElement[] {
  return [...screen.getByTestId(toastTestid.host).querySelectorAll<HTMLElement>(".toast")];
}

function titles(): string[] {
  return cards().map((card) => card.querySelector(".toast__title")?.textContent ?? "");
}

/** A screen that raises one toast while it is mounted, gone when its ✕ is pressed. */
function Raise({ kind, title, timeoutMs }: { kind: ToastKind; title: string; timeoutMs?: number }): ReactElement | null {
  const [open, setOpen] = useState(true);
  if (!open) return null;
  return (
    <Toast
      kind={kind}
      title={title}
      timeoutMs={timeoutMs}
      testid={`raise-${title}`}
      actions={kind === "status" ? undefined : <button type="button">Answer</button>}
      onDismiss={() => {
        setOpen(false);
      }}
    />
  );
}

function Board(): null {
  useMarkBoardShown();
  return null;
}

describe("R7325000 the one toast stack", () => {
  it("R7325000 toasts from different screens share the window's one stack, newest on top", () => {
    const { rerender } = render(
      <>
        <section>
          <Raise kind="challenge" title="Ann challenges you" />
        </section>
        <aside>
          <Raise kind="invite" title="Bo invites you" />
        </aside>
      </>,
    );
    expect(screen.getAllByTestId(toastTestid.host)).toHaveLength(1);
    expect(screen.getByTestId(toastTestid.host)).toBe(windowToastStack().host);
    // The second to open is the newest: on top.
    expect(titles()).toEqual(["Bo invites you", "Ann challenges you"]);

    rerender(
      <>
        <section>
          <Raise kind="challenge" title="Ann challenges you" />
        </section>
        <aside>
          <Raise kind="invite" title="Bo invites you" />
        </aside>
        <Raise kind="undo" title="Deck deleted" />
      </>,
    );
    expect(titles()).toEqual(["Deck deleted", "Bo invites you", "Ann challenges you"]);
    // Each is the same card: a mark, a title, its answers, a ✕ named Dismiss.
    for (const card of cards()) {
      expect(card.querySelector(".toast__mark svg")).not.toBeNull();
      expect(within(card).getByTestId(toastTestid.dismiss)).toHaveAccessibleName("Dismiss");
    }
  });

  it("R7325000 the stack shows TOAST_STACK_MAX cards and counts the rest, which show as the shown go", () => {
    const names = ["one", "two", "three", "four", "five"];
    render(
      <>
        {names.map((name) => (
          <Raise key={name} kind="invite" title={name} />
        ))}
      </>,
    );
    const shown = (): string[] => cards().filter((card) => card.dataset.shown === "true").map((card) => card.querySelector(".toast__title")?.textContent ?? "");
    expect(shown()).toEqual(["five", "four", "three"]);
    expect(shown()).toHaveLength(TOAST_STACK_MAX);
    const more = screen.getByTestId(toastTestid.more);
    expect(more).toBeVisible();
    expect(more).toHaveTextContent("2 more");

    fireEvent.click(within(screen.getByTestId("raise-five")).getByTestId(toastTestid.dismiss));
    expect(shown()).toEqual(["four", "three", "two"]);
    expect(more).toHaveTextContent("1 more");
    fireEvent.click(within(screen.getByTestId("raise-four")).getByTestId(toastTestid.dismiss));
    expect(shown()).toEqual(["three", "two", "one"]);
    expect(more).not.toBeVisible();
  });

  it("R7325000 an error is an alert and every other kind a status in the stack's polite live region", () => {
    render(
      <>
        <Raise kind="error" title="That challenge could not be sent." />
        <Raise kind="notification" title="Your move against Ann" />
        <Raise kind="status" title="Card added" />
      </>,
    );
    expect(screen.getByRole("alert")).toHaveTextContent("That challenge could not be sent.");
    expect(screen.getAllByRole("status")).toHaveLength(2);
    for (const card of cards()) expect(card.closest("[aria-live]")).toHaveAttribute("aria-live", "polite");
    expect(screen.getByTestId(toastTestid.host)).toHaveAccessibleName("Notifications");
  });

  it("R7325000 news goes by itself after its timeout, paused under the pointer; an actionable toast waits", () => {
    vi.useFakeTimers();
    render(
      <>
        <Raise kind="challenge" title="Ann challenges you" />
        <Raise kind="notification" title="Your move against Ann" timeoutMs={TOAST_INFO_MS} />
      </>,
    );
    const news = screen.getByTestId("raise-Your move against Ann");
    fireEvent.pointerEnter(news);
    act(() => {
      vi.advanceTimersByTime(TOAST_INFO_MS * 2);
    });
    expect(screen.getByTestId("raise-Your move against Ann")).toBeInTheDocument();
    fireEvent.pointerLeave(news);
    act(() => {
      vi.advanceTimersByTime(TOAST_INFO_MS - 1);
    });
    expect(screen.getByTestId("raise-Your move against Ann")).toBeInTheDocument();
    act(() => {
      vi.advanceTimersByTime(1);
    });
    expect(screen.queryByTestId("raise-Your move against Ann")).toBeNull();
    act(() => {
      vi.advanceTimersByTime(TOAST_INFO_MS * 10);
    });
    expect(screen.getByTestId("raise-Ann challenges you")).toBeInTheDocument();
  });

  it("R7325000 R4039001 while a board is shown the window's stack waits whole, its clocks stopped, and shows once the board goes", () => {
    vi.useFakeTimers();
    const { rerender } = render(
      <>
        <Board />
        <Raise kind="notification" title="Your move against Ann" timeoutMs={TOAST_INFO_MS} />
        <Raise kind="challenge" title="Ann challenges you" />
      </>,
    );
    expect(screen.getByTestId("raise-Ann challenges you")).not.toBeVisible();
    expect(screen.getByTestId("raise-Your move against Ann")).toHaveAttribute("data-shown", "false");
    act(() => {
      vi.advanceTimersByTime(TOAST_INFO_MS * 2);
    });
    expect(screen.getByTestId("raise-Your move against Ann")).toBeInTheDocument();

    rerender(
      <>
        <Raise kind="notification" title="Your move against Ann" timeoutMs={TOAST_INFO_MS} />
        <Raise kind="challenge" title="Ann challenges you" />
      </>,
    );
    expect(screen.getByTestId("raise-Ann challenges you")).toBeVisible();
    expect(screen.getByTestId("raise-Your move against Ann")).toHaveAttribute("data-shown", "true");
    act(() => {
      vi.advanceTimersByTime(TOAST_INFO_MS);
    });
    expect(screen.queryByTestId("raise-Your move against Ann")).toBeNull();
  });

  it("R7325000 a toast raised inside a dialog's ToastScope is in that dialog's stack, not the window's", () => {
    render(
      <>
        <Raise kind="invite" title="Bo invites you" />
        <div role="dialog" aria-label="Friends">
          <ToastScope>
            <p>Friends</p>
            <Raise kind="undo" title="Friend removed" />
          </ToastScope>
        </div>
      </>,
    );
    const dialog = screen.getByRole("dialog");
    const inside = within(dialog).getByTestId("raise-Friend removed");
    expect(inside.closest("[data-scope]")).toHaveAttribute("data-scope", "dialog");
    expect(within(windowToastStack().host).queryByTestId("raise-Friend removed")).toBeNull();
    expect(within(windowToastStack().host).getByTestId("raise-Bo invites you")).toBeInTheDocument();
  });

  it("R7325000 the echo of the player's own act has no ✕ and is marked passive, so it takes no pointer", () => {
    render(<Toast kind="status" title="Card added · 2/30" testid="echo" />);
    const echo = screen.getByTestId("echo");
    expect(echo).toHaveAttribute("data-passive");
    expect(within(echo).queryByRole("button")).toBeNull();
  });

  it("R7325000 under Reduce motion a card appears without sliding in", () => {
    const { rerender } = render(<Raise kind="invite" title="Bo invites you" />);
    expect(screen.getByTestId("raise-Bo invites you")).toHaveAttribute("data-motion", "full");
    act(() => {
      writeSettings({ reduceMotion: true });
    });
    rerender(<Raise kind="invite" title="Bo invites you" />);
    expect(screen.getByTestId("raise-Bo invites you")).toHaveAttribute("data-motion", "reduced");
  });
});
