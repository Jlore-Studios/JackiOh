// R7325000: the one toast stack and its card.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { useState, type ReactElement } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { PHONE_SHEET_QUERY, over } from "../breakpoints.ts";
import { useMarkBoardShown } from "../game/boardShown.ts";
import { setLocaleForTests } from "../i18n/i18n.ts";
import { __resetSettingsForTests, writeSettings } from "../settings/store.ts";
import {
  TOAST_CLEAR_BOTTOM,
  TOAST_CLEAR_END,
  TOAST_INFO_MS,
  TOAST_STACK_MAX,
  TOAST_STACK_MAX_PHONE,
  keepToastsClear,
  windowToastStack,
} from "./stack.ts";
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

  it("R7325000 a language switch re-words the window stack's counter and label, opening and closing no toast", () => {
    const names = ["one", "two", "three", "four", "five"];
    expect(names).toHaveLength(TOAST_STACK_MAX + 2);
    render(
      <>
        {names.map((name) => (
          <Raise key={name} kind="invite" title={name} />
        ))}
      </>,
    );
    const more = screen.getByTestId(toastTestid.more);
    expect(more).toHaveTextContent("2 more");
    expect(screen.getByTestId(toastTestid.host)).toHaveAccessibleName("Notifications");
    const beforeTitles = titles();
    const beforeShown = cards().map((card) => card.dataset.shown);
    try {
      act(() => {
        setLocaleForTests("es", { "{count} more": "{count} más", Notifications: "Notificaciones" });
      });
      expect(more).toHaveTextContent("2 más");
      expect(screen.getByTestId(toastTestid.host)).toHaveAccessibleName("Notificaciones");
      expect(titles()).toEqual(beforeTitles);
      expect(cards().map((card) => card.dataset.shown)).toEqual(beforeShown);
    } finally {
      act(() => {
        setLocaleForTests("en", {});
      });
    }
  });

  it("R7325000 a phone shows TOAST_STACK_MAX_PHONE cards, so the stack keeps the screen's lower half", () => {
    const real = window.matchMedia;
    window.matchMedia = (query: string): MediaQueryList =>
      ({
        media: query,
        matches: query === PHONE_SHEET_QUERY,
        onchange: null,
        addListener: () => undefined,
        removeListener: () => undefined,
        addEventListener: () => undefined,
        removeEventListener: () => undefined,
        dispatchEvent: () => false,
      }) as unknown as MediaQueryList;
    try {
      render(
        <>
          {["one", "two", "three", "four"].map((name) => (
            <Raise key={name} kind="invite" title={name} />
          ))}
        </>,
      );
      const shown = cards().filter((card) => card.dataset.shown === "true");
      expect(shown).toHaveLength(TOAST_STACK_MAX_PHONE);
      expect(TOAST_STACK_MAX_PHONE).toBeLessThan(TOAST_STACK_MAX);
      expect(screen.getByTestId(toastTestid.more)).toHaveTextContent("2 more");
    } finally {
      cleanup();
      window.matchMedia = real;
    }
  });

  it("R7325000 a short landscape phone shows TOAST_STACK_MAX_PHONE cards and counts the rest", () => {
    // The landscape-short half of the shared phone query (`PHONE_SHEET_QUERY`): a phone on its
    // side matches the whole query, so the stack keeps the two-card cap where height is scarcest.
    const real = window.matchMedia;
    window.matchMedia = (query: string): MediaQueryList =>
      ({
        media: query,
        matches: query === PHONE_SHEET_QUERY,
        onchange: null,
        addListener: () => undefined,
        removeListener: () => undefined,
        addEventListener: () => undefined,
        removeEventListener: () => undefined,
        dispatchEvent: () => false,
      }) as unknown as MediaQueryList;
    try {
      render(
        <>
          {["one", "two", "three", "four"].map((name) => (
            <Raise key={name} kind="invite" title={name} />
          ))}
        </>,
      );
      const shown = cards().filter((card) => card.dataset.shown === "true");
      expect(shown).toHaveLength(TOAST_STACK_MAX_PHONE);
      expect(TOAST_STACK_MAX_PHONE).toBeLessThan(TOAST_STACK_MAX);
      expect(screen.getByTestId(toastTestid.more)).toHaveTextContent("2 more");
    } finally {
      cleanup();
      window.matchMedia = real;
    }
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

  it("R7325000 a screen's sticky answers lift the window's stack and an editor's end column sets it beside, where it would lie over them", () => {
    const host = windowToastStack().host;
    const width = vi.spyOn(document.documentElement, "clientWidth", "get").mockReturnValue(1280);
    const height = vi.spyOn(document.documentElement, "clientHeight", "get").mockReturnValue(800);
    // Where the stack rests: the bottom right corner, two cards tall.
    host.getBoundingClientRect = () => DOMRect.fromRect({ x: 896, y: 560, width: 360, height: 216 });
    const box = (x: number, y: number, w: number, h: number): HTMLElement => {
      const element = document.createElement("div");
      element.getBoundingClientRect = () => DOMRect.fromRect({ x, y, width: w, height: h });
      document.body.append(element);
      return element;
    };
    const bar = box(0, 736, 1280, 64);
    const column = box(968, 0, 312, 800);
    // A bar clear of the stack, and one not drawn, keep nothing clear.
    const above = box(0, 400, 1280, 60);
    const undrawn = box(0, 0, 0, 0);

    const lets = [keepToastsClear(above, "bottom"), keepToastsClear(undrawn, "bottom")];
    expect(host.style.getPropertyValue(TOAST_CLEAR_BOTTOM)).toBe("0px");
    lets.push(keepToastsClear(bar, "bottom"), keepToastsClear(column, "end"));
    // From the window's foot to the bar's top; from the window's end edge to the column's start.
    expect(host.style.getPropertyValue(TOAST_CLEAR_BOTTOM)).toBe("64px");
    expect(host.style.getPropertyValue(TOAST_CLEAR_END)).toBe("312px");

    for (const letGo of lets) letGo();
    expect(host.style.getPropertyValue(TOAST_CLEAR_BOTTOM)).toBe("0px");
    expect(host.style.getPropertyValue(TOAST_CLEAR_END)).toBe("0px");
    for (const element of [bar, column, above, undrawn]) element.remove();
    Reflect.deleteProperty(host, "getBoundingClientRect");
    width.mockRestore();
    height.mockRestore();

    // The sheet adds them to the stack's offsets.
    const css = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "toast.css"), "utf8");
    expect(css).toContain("bottom: max(var(--space-7), env(safe-area-inset-bottom), calc(var(--toast-clear-bottom, 0px) + var(--space-5)));");
    const desktop = css.slice(css.indexOf(`@media ${over("tablet")} {`));
    expect(desktop).toContain("right: max(var(--space-7), env(safe-area-inset-right), calc(var(--toast-clear-end, 0px) + var(--space-5)));");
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
