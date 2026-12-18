// #8219: the log's mounted window rows keep their wrapper objects while neither the
// source line nor the resolved face changed, so `LogItem`'s memo skips them. Every
// `LogItem` draw calls `RulesText` with the line's text and nothing else in a faceless
// row does, so wrapping the real component in a `vi.fn` and attributing calls by
// `rich.full` counts row draws exactly. The windowing mock reports no layout (as the
// jsdom of every other suite has none), so every row mounts and `value` stays undefined
// for all of them: a focus/blur held-line change redraws no row at all.

import type { GameEvent } from "@jackioh/shared";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { RulesText } from "../cards/RulesText.tsx";
import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { baseView, withEvents } from "../test/fixtures.ts";
import Log from "./Log.tsx";
import { testid } from "./contract.ts";

/** #4614: what the page says of the log's layout; null where it has none, so every line draws. */
const layout = vi.hoisted(() => ({
  viewport: null as { scrollTop: number; clientHeight: number } | null,
}));

vi.mock("./logWindow.ts", async (importOriginal) => ({
  ...(await importOriginal<typeof import("./logWindow.ts")>()),
  readLogViewport: () => layout.viewport,
}));

vi.mock("../cards/RulesText.tsx", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../cards/RulesText.tsx")>();
  return { ...actual, RulesText: vi.fn(actual.RulesText) };
});

beforeEach(() => {
  layout.viewport = null;
});

afterEach(() => {
  cleanup();
  resetLocaleForTests();
  vi.mocked(RulesText).mockClear();
});

/** How many times the words `full` were drawn since the last clear. */
function drawsOf(full: string): number {
  return vi
    .mocked(RulesText)
    .mock.calls.filter(([props]) => (props as { rich?: { full?: string } }).rich?.full === full).length;
}

const lost = (n: number): GameEvent => ({ type: "healthLost", player: "p1", amount: n });
const said = (n: number): string => `You lost ${String(n)} health`;

describe("#8219 the log's mounted rows keep their identity", () => {
  it("#8219 focusing and blurring a log line redraws no unchanged row", () => {
    render(<Log view={withEvents(baseView(), [lost(1), lost(2), lost(3), lost(4)])} />);
    const rows = [...screen.getByTestId(testid.log).querySelectorAll("li[data-log-key]")];
    expect(rows).toHaveLength(4);
    vi.mocked(RulesText).mockClear();

    const second = rows[1];
    if (second === undefined) throw new Error("the log has a second row");
    fireEvent.focus(second);
    fireEvent.blur(second);

    // The held-line change redrew no row's words: each text drew zero additional times,
    // and the whole pass drew at most twice (the held row, once per commit).
    for (const n of [1, 2, 3, 4]) expect(drawsOf(said(n))).toBe(0);
    expect(vi.mocked(RulesText).mock.calls.length).toBeLessThanOrEqual(2);
  });

  it("#8219 a locale switch redraws the rows in the new language", async () => {
    const view = withEvents(baseView(), [lost(1), lost(2)]);
    const { rerender } = render(<Log view={view} />);
    expect(screen.getByTestId(testid.log).textContent).toContain("You lost 1 health");

    await act(async () => {
      await setLocale("zh-CN");
    });
    rerender(<Log view={view} />);

    const text = screen.getByTestId(testid.log).textContent ?? "";
    expect(text).toContain("你失去了1点生命值");
    expect(text).toContain("你失去了2点生命值");
    expect(text).not.toContain("You lost");
  });
});
