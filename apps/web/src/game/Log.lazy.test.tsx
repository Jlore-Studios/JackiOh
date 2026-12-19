// #8178: a long log builds faces only for its mounted rows. Every new view used to call
// the face model for every line of its window, while only the thirty or so mounted rows
// draw; now only the rows `useLogWindow` mounts (plus the held row it keeps) are faced.

import { CATALOG } from "@jackioh/cards";
import type { GameEvent } from "@jackioh/shared";
import { cleanup, fireEvent, render, screen, type RenderResult } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { INSPECT_SHEET, closeInspect } from "../cards/index.ts";
import { baseView, withEvents } from "../test/fixtures.ts";
import { namedFace } from "./faces.ts";
import { testid } from "./contract.ts";
import { lookupFromDefs } from "./catalog.ts";
import { CatalogContext } from "./catalog.ts";
import Log, { LOG_CARD_TESTID } from "./Log.tsx";

vi.mock("./faces.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("./faces.ts")>();
  return { ...actual, namedFace: vi.fn(actual.namedFace) };
});

/**
 * #4614: what the page says of the log's layout; the windowing suite drives it by hand.
 * The hook reads it on every measure, so flipping it plus a scroll moves the window.
 */
const layout = vi.hoisted(() => ({
  viewport: null as { scrollTop: number; clientHeight: number } | null,
}));

vi.mock("./logWindow.ts", async (importOriginal) => ({
  ...(await importOriginal<typeof import("./logWindow.ts")>()),
  readLogViewport: () => layout.viewport,
}));

const spy = vi.mocked(namedFace);

/** The window-path `namedFace` calls: the full card, with its instance id. */
function windowCalls(): string[] {
  return spy.mock.calls.flatMap((call) => {
    const named = call[2];
    return named.instanceId === undefined ? [] : [named.instanceId];
  });
}

const lookup = lookupFromDefs(CATALOG);
const nameOf = (defId: string): string => CATALOG[defId]?.name ?? defId;

/** The engine's `VIEW_EVENT_LIMIT`: how many of the newest events a view carries (R168). */
const WINDOW = 32;
/** More lines than the viewport mounts, fewer than the history keeps. */
const TOTAL = 150;

const play = (n: number, defId = "core-032"): GameEvent => ({
  type: "cardPlayed",
  player: "p2",
  instanceId: `lp-${String(n)}`,
  defId,
  costPaid: 2,
});

const game = (count: number): GameEvent[] => Array.from({ length: count }, (_, i) => play(i + 1));
const windowOf = (events: readonly GameEvent[], end: number): GameEvent[] => events.slice(Math.max(0, end - WINDOW), end);

const log = (): HTMLElement => screen.getByTestId(testid.log);
const mounted = (): Element[] => [...log().querySelectorAll(".log-line")];

/** A log of `TOTAL` kept lines, joined window by window as a long match joins them. */
function renderHistory(events: readonly GameEvent[]): RenderResult {
  let end = WINDOW;
  const first = render(
    <CatalogContext.Provider value={lookup}>
      <Log view={withEvents(baseView(), windowOf(events, end))} />
    </CatalogContext.Provider>,
  );
  while (end < events.length) {
    end = Math.min(end + WINDOW - 1, events.length);
    first.rerender(
      <CatalogContext.Provider value={lookup}>
        <Log view={withEvents(baseView(), windowOf(events, end))} />
      </CatalogContext.Provider>,
    );
  }
  return first;
}

beforeEach(() => {
  layout.viewport = { scrollTop: 0, clientHeight: 400 };
  spy.mockClear();
});

afterEach(() => {
  cleanup();
  closeInspect();
  layout.viewport = null;
});

describe("#8178 a long log faces only its mounted rows on a new view", () => {
  it("a new arrival faces at most the mounted rows, not every line of the window", () => {
    const events = game(TOTAL);
    const { rerender } = renderHistory(events);
    const rows = mounted().length;
    expect(rows).toBeGreaterThan(0);
    expect(rows).toBeLessThanOrEqual(60);

    // The mount faced everything once (the first render draws every line); the repeat
    // view is what the change touches.
    spy.mockClear();
    const next = [...events, play(TOTAL + 1)];
    rerender(
      <CatalogContext.Provider value={lookup}>
        <Log view={withEvents(baseView(), windowOf(next, next.length))} />
      </CatalogContext.Provider>,
    );

    // The window sits at the top: its rows are kept lines, so no window row mounts.
    expect(mounted().length).toBe(rows);
    expect(windowCalls().length).toBeLessThanOrEqual(mounted().length);
    expect(windowCalls().length).toBeLessThan(WINDOW);
  });

  it("a row scrolled into the window is faced, and its sheet opens", () => {
    const events = game(TOTAL);
    renderHistory(events);
    spy.mockClear();

    // The newest card is far below the top window: unmounted and unfaced.
    expect(windowCalls()).toHaveLength(0);
    layout.viewport = { scrollTop: 100_000, clientHeight: 400 };
    fireEvent.scroll(log());

    expect(windowCalls()).toContain(`lp-${String(TOTAL)}`);
    expect(windowCalls().length).toBeLessThanOrEqual(mounted().length);
    const line = log().querySelector<HTMLElement>(`[data-testid="${LOG_CARD_TESTID}"]`);
    expect(line).not.toBeNull();
    expect(line).toHaveTextContent(`Opponent played ${nameOf("core-032")} for 2`);
    line?.focus();
    if (line !== null) fireEvent.click(line);
    expect(screen.getByTestId(INSPECT_SHEET)).toHaveTextContent(nameOf("core-032"));
  });

  it("the held row stays mounted and faced while its focus lives", () => {
    const events = game(TOTAL);
    renderHistory(events);
    spy.mockClear();

    // Focus a row at the log's end: facing it mounts it, holding it keeps it.
    layout.viewport = { scrollTop: 100_000, clientHeight: 400 };
    fireEvent.scroll(log());
    const line = log().querySelector<HTMLElement>(`[data-testid="${LOG_CARD_TESTID}"]`);
    if (line === null) throw new Error("a card line mounts at the log's end");
    const row = line.closest("li[data-log-key]");
    const key = row?.getAttribute("data-log-key");
    expect(key).not.toBeNull();
    const faced = windowCalls().length;
    expect(faced).toBeGreaterThan(0);
    expect(faced).toBeLessThanOrEqual(mounted().length);
    line.focus();

    // Scrolled back to the top, the held row stays mounted with the face it was given.
    // Rows between the window and the held row mount too, each faced once at most.
    layout.viewport = { scrollTop: 0, clientHeight: 400 };
    fireEvent.scroll(log());
    const held = log().querySelector(`li[data-log-key="${key ?? ""}"]`);
    expect(held).not.toBeNull();
    expect(held?.querySelector(`[data-testid="${LOG_CARD_TESTID}"]`)).toHaveAttribute("data-def-id", "core-032");
    expect(windowCalls().length).toBeGreaterThanOrEqual(faced);
    expect(new Set(windowCalls()).size).toBe(windowCalls().length);
  });
});
