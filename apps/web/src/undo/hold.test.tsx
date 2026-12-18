// R2119000: the undo hold and its toast, on a manual clock. Each screen's tests check its own request and Undo.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ReactElement } from "react";
import { afterEach, describe, expect, it } from "vitest";

import { manualClock, type ManualClock } from "../game/deckbuilder/testkit.ts";
import { __resetSettingsForTests, writeSettings } from "../settings/store.ts";
import { resetVisibility, setReducedMotion, setVisibility } from "../test/setup.ts";
import { UNDO_REPEAT_MS, UNDO_WINDOW_MS, useUndoHold, type HeldDeletion, type UndoTimer } from "./hold.ts";
import { UNDO_TOAST, UNDO_TOAST_DISMISS, UNDO_TOAST_UNDO, UndoToast } from "./UndoToast.tsx";

/** Two deletions to hold and a "now" that sends the held one, each logging what it does. */
function Harness({ timer, log }: { timer: UndoTimer; log: string[] }): ReactElement {
  const { held, hold, undo, sendNow } = useUndoHold(timer);
  const deletion = (name: string): HeldDeletion => ({
    words: () => `${name} deleted`,
    send: (keepalive) => {
      log.push(`send ${name} ${String(keepalive)}`);
    },
    restore: () => {
      log.push(`restore ${name}`);
    },
  });
  const take = (name: string): void => {
    if (!hold(deletion(name))) log.push(`refused ${name}`);
  };
  return (
    <div>
      <button
        type="button"
        onClick={() => {
          take("first");
        }}
      >
        first
      </button>
      <button
        type="button"
        onClick={() => {
          take("second");
        }}
      >
        second
      </button>
      <button type="button" onClick={sendNow}>
        now
      </button>
      <UndoToast held={held} onUndo={undo} onSend={sendNow} />
    </div>
  );
}

function mount(): { log: string[]; clock: ManualClock; tick: (ms: number) => Promise<void>; unmount: () => void } {
  const log: string[] = [];
  const clock = manualClock();
  const { unmount } = render(<Harness timer={clock} log={log} />);
  return {
    log,
    clock,
    tick: async (ms) => {
      await act(async () => {
        await clock.advance(ms);
      });
    },
    unmount,
  };
}

afterEach(() => {
  cleanup();
  setReducedMotion(false);
  window.localStorage.clear();
  __resetSettingsForTests();
});

describe("R2119000 the undo hold", () => {
  it("R2119000 sends nothing until UNDO_WINDOW_MS has passed, then sends once", async () => {
    const { log, tick } = mount();
    fireEvent.click(screen.getByText("first"));
    expect(screen.getByTestId(UNDO_TOAST)).toHaveTextContent(/^first deleted\s*Undo$/);
    await tick(UNDO_WINDOW_MS - 1);
    expect(log).toEqual([]);
    await tick(1);
    expect(log).toEqual(["send first false"]);
    expect(screen.queryByTestId(UNDO_TOAST)).toBeNull();
    await tick(UNDO_WINDOW_MS * 2);
    expect(log).toEqual(["send first false"]);
  });

  it("R2119000 R7325000 the toast's dismiss sends the held deletion at once, and Undo goes with it", async () => {
    const { log, tick } = mount();
    fireEvent.click(screen.getByText("first"));
    fireEvent.click(screen.getByTestId(UNDO_TOAST_DISMISS));
    expect(log).toEqual(["send first false"]);
    expect(screen.queryByTestId(UNDO_TOAST)).toBeNull();
    await tick(UNDO_WINDOW_MS * 2);
    expect(log).toEqual(["send first false"]);
  });

  it("R2119000 Undo puts the item back and sends nothing, then or later", async () => {
    const { log, clock, tick } = mount();
    fireEvent.click(screen.getByText("first"));
    fireEvent.click(screen.getByTestId(UNDO_TOAST_UNDO));
    expect(log).toEqual(["restore first"]);
    expect(screen.queryByTestId(UNDO_TOAST)).toBeNull();
    expect(clock.pending(), "the window's timer is gone").toBe(0);
    await tick(UNDO_WINDOW_MS * 2);
    fireEvent.click(screen.getByText("now"));
    expect(log).toEqual(["restore first"]);
  });

  it("R2119000 a second deletion sends the first at once and takes the toast", async () => {
    const { log, tick } = mount();
    fireEvent.click(screen.getByText("first"));
    await tick(UNDO_WINDOW_MS / 2);
    fireEvent.click(screen.getByText("second"));
    expect(log).toEqual(["send first false"]);
    expect(screen.getAllByTestId(UNDO_TOAST)).toHaveLength(1);
    expect(screen.getByTestId(UNDO_TOAST)).toHaveTextContent(/^second deleted\s*Undo$/);
    await tick(UNDO_WINDOW_MS - 1);
    expect(log, "the second has a window of its own").toEqual(["send first false"]);
    await tick(1);
    expect(log).toEqual(["send first false", "send second false"]);
  });

  it("R2119000 pagehide, or the page going hidden, sends it at once with keepalive", async () => {
    const { log, tick } = mount();
    fireEvent.click(screen.getByText("first"));
    act(() => {
      window.dispatchEvent(new Event("pagehide"));
    });
    expect(log).toEqual(["send first true"]);
    expect(screen.queryByTestId(UNDO_TOAST)).toBeNull();

    fireEvent.click(screen.getByText("second"));
    const visibility = Object.getOwnPropertyDescriptor(document, "visibilityState");
    Object.defineProperty(document, "visibilityState", { configurable: true, get: () => "hidden" });
    try {
      act(() => {
        document.dispatchEvent(new Event("visibilitychange"));
      });
    } finally {
      if (visibility === undefined) Reflect.deleteProperty(document, "visibilityState");
      else Object.defineProperty(document, "visibilityState", visibility);
    }
    expect(log).toEqual(["send first true", "send second true"]);
    await tick(UNDO_WINDOW_MS * 2);
    expect(log, "nothing is sent twice").toEqual(["send first true", "send second true"]);
  });

  it("R2119000 leaving the screen sends it", () => {
    const { log, clock, unmount } = mount();
    fireEvent.click(screen.getByText("first"));
    unmount();
    expect(log).toEqual(["send first false"]);
    expect(clock.pending()).toBe(0);
  });

  // #4550, docs/implicit-states.md §15 U11.
  it("R2119000 the page going hidden and then pagehide, as a closing tab fires them, send it once", async () => {
    const { log, tick } = mount();
    fireEvent.click(screen.getByText("first"));
    try {
      act(() => {
        setVisibility("hidden");
      });
    } finally {
      resetVisibility();
    }
    act(() => {
      window.dispatchEvent(new Event("pagehide"));
    });
    await tick(UNDO_WINDOW_MS * 2);
    expect(log).toEqual(["send first true"]);
  });

  // #4550, docs/implicit-states.md §15 U13.
  it("R2119000 leaving the screen after Undo, or after the window's end, sends nothing more", async () => {
    const undone = mount();
    fireEvent.click(screen.getByText("first"));
    fireEvent.click(screen.getByTestId(UNDO_TOAST_UNDO));
    undone.unmount();
    expect(undone.log).toEqual(["restore first"]);

    const sent = mount();
    fireEvent.click(screen.getByText("first"));
    await sent.tick(UNDO_WINDOW_MS);
    sent.unmount();
    expect(sent.log).toEqual(["send first false"]);
    expect(sent.clock.pending()).toBe(0);
  });

  it("R2119000 the toast is a status that takes no focus, and its Undo is reached and pressed by keyboard", async () => {
    const { log } = mount();
    const user = userEvent.setup();
    const first = screen.getByText("first");
    first.focus();
    await user.click(first);
    const region = screen.getByRole("status");
    expect(region).toContainElement(screen.getByTestId(UNDO_TOAST));
    expect(first, "the toast leaves the focus where it was").toHaveFocus();

    screen.getByText("now").focus();
    await user.tab();
    expect(screen.getByTestId(UNDO_TOAST_UNDO)).toHaveFocus();
    await user.keyboard("{Enter}");
    expect(log).toEqual(["restore first"]);
  });

  it("R2119000 under Reduce motion the toast appears without sliding, inside the safe-area insets", () => {
    const first = mount();
    fireEvent.click(screen.getByText("first"));
    expect(screen.getByTestId(UNDO_TOAST)).toHaveAttribute("data-motion", "full");
    first.unmount();

    // The OS preference.
    setReducedMotion(true);
    const second = mount();
    fireEvent.click(screen.getByText("first"));
    expect(screen.getByTestId(UNDO_TOAST)).toHaveAttribute("data-motion", "reduced");
    second.unmount();

    // The settings panel's switch.
    setReducedMotion(false);
    __resetSettingsForTests();
    writeSettings({ reduceMotion: true });
    mount();
    fireEvent.click(screen.getByText("first"));
    expect(screen.getByTestId(UNDO_TOAST)).toHaveAttribute("data-motion", "reduced");

    // R7325000: the card is the one stack's, whose sheet cuts its entrance and keeps it inside the insets.
    const css = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "../toast/toast.css"), "utf8").replace(/\s+/g, " ");
    expect(css).toContain('.toast[data-motion="reduced"] { animation: none; }');
    expect(css).toContain("@media (prefers-reduced-motion: reduce) { .toast { animation: none; } }");
    for (const side of ["left", "right", "bottom"]) expect(css).toContain(`env(safe-area-inset-${side})`);
  });
});

describe("R3059000 a double click", () => {
  it("R3059000 a second hold inside UNDO_REPEAT_MS is refused: it sends nothing and the first stays held", async () => {
    const { log, tick } = mount();
    fireEvent.click(screen.getByText("first"));
    await tick(UNDO_REPEAT_MS - 1);
    fireEvent.click(screen.getByText("second"));
    expect(log).toEqual(["refused second"]);
    expect(screen.getAllByTestId(UNDO_TOAST)).toHaveLength(1);
    expect(screen.getByTestId(UNDO_TOAST)).toHaveTextContent(/^first deleted\s*Undo$/);
    await tick(UNDO_WINDOW_MS - UNDO_REPEAT_MS);
    expect(log, "the window is the first's own").toEqual(["refused second"]);
    await tick(1);
    expect(log).toEqual(["refused second", "send first false"]);
  });

  it("R3059000 Undo after a refused second hold restores the one deletion held", () => {
    const { log } = mount();
    fireEvent.click(screen.getByText("first"));
    fireEvent.click(screen.getByText("second"));
    fireEvent.click(screen.getByTestId(UNDO_TOAST_UNDO));
    expect(log).toEqual(["refused second", "restore first"]);
    expect(screen.queryByTestId(UNDO_TOAST)).toBeNull();
  });

  it("R3059000 a hold at UNDO_REPEAT_MS sends the first and holds the second", async () => {
    const { log, tick } = mount();
    fireEvent.click(screen.getByText("first"));
    await tick(UNDO_REPEAT_MS);
    fireEvent.click(screen.getByText("second"));
    expect(log).toEqual(["send first false"]);
    expect(screen.getByTestId(UNDO_TOAST)).toHaveTextContent(/^second deleted\s*Undo$/);
  });

  it("R3059000 a refused hold does not extend the guard", async () => {
    const { log, tick } = mount();
    fireEvent.click(screen.getByText("first"));
    await tick(UNDO_REPEAT_MS - 100);
    fireEvent.click(screen.getByText("second"));
    await tick(100);
    fireEvent.click(screen.getByText("second"));
    expect(log).toEqual(["refused second", "send first false"]);
    expect(screen.getByTestId(UNDO_TOAST)).toHaveTextContent(/^second deleted\s*Undo$/);
  });

  it("R3059000 Undo ends the guard, so a deletion right after it is taken", () => {
    const { log, clock } = mount();
    fireEvent.click(screen.getByText("first"));
    fireEvent.click(screen.getByTestId(UNDO_TOAST_UNDO));
    expect(clock.pending(), "the guard's timer is gone with the hold's").toBe(0);
    fireEvent.click(screen.getByText("second"));
    expect(log).toEqual(["restore first"]);
    expect(screen.getByTestId(UNDO_TOAST)).toHaveTextContent(/^second deleted\s*Undo$/);
  });

  // #4550, docs/implicit-states.md §15 U9.
  it("R3059000 a send at once ends the guard, so a deletion right after it is taken", () => {
    const { log, clock } = mount();
    fireEvent.click(screen.getByText("first"));
    fireEvent.click(screen.getByText("now"));
    expect(log).toEqual(["send first false"]);
    expect(screen.queryByTestId(UNDO_TOAST)).toBeNull();
    expect(clock.pending(), "the guard's timer is gone with the hold's").toBe(0);
    fireEvent.click(screen.getByText("second"));
    expect(log).toEqual(["send first false"]);
    expect(screen.getByTestId(UNDO_TOAST)).toHaveTextContent(/^second deleted\s*Undo$/);
  });
});
