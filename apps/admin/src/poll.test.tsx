// `usePoll`: the dashboard's only self-refresh. It runs while the tab is shown
// and used, pauses hidden or idle with a Paused control, never overlaps two
// reads, and stops when its view says so.

import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { useState, type ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { Paused, usePoll } from "./poll.tsx";
import { testids } from "./testids.ts";
import { HIDDEN_QUIET_MS, IDLE_QUIET_MS } from "./wire.ts";

const EVERY_MS = 1000;

let visibility: "visible" | "hidden" = "visible";

function Harness({ read, everyMs = EVERY_MS }: { read: () => Promise<unknown>; everyMs?: number }): ReactElement {
  const { paused, refresh, stop } = usePoll(read, everyMs);
  return (
    <div>
      {paused ? <Paused refresh={refresh} /> : null}
      <button type="button" data-testid="harness-stop" onClick={stop}>
        stop
      </button>
    </div>
  );
}

// A view that stops its poll, for the Live tab's path (#6023).
function StoppingHarness({ read }: { read: () => Promise<unknown> }): ReactElement {
  const { stop } = usePoll(read, EVERY_MS);
  const [on, setOn] = useState(true);
  return (
    <div>
      <button
        type="button"
        data-testid="harness-unmount"
        onClick={() => {
          stop();
          setOn(false);
        }}
      >
        {on ? "on" : "off"}
      </button>
    </div>
  );
}

beforeEach(() => {
  visibility = "visible";
  vi.useFakeTimers();
  Object.defineProperty(document, "visibilityState", { configurable: true, get: () => visibility });
});

afterEach(() => {
  vi.useRealTimers();
  vi.restoreAllMocks();
});

async function advance(ms: number): Promise<void> {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
}

async function hide(): Promise<void> {
  act(() => {
    visibility = "hidden";
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await advance(HIDDEN_QUIET_MS);
}

async function show(): Promise<void> {
  act(() => {
    visibility = "visible";
    document.dispatchEvent(new Event("visibilitychange"));
  });
  await advance(0);
}

describe("usePoll", () => {
  it("stops on hidden and shows Paused, and reads once when shown again", async () => {
    const read = vi.fn(async () => undefined);
    render(<Harness read={read} />);
    await advance(2 * EVERY_MS);
    const before = read.mock.calls.length;
    expect(before).toBeGreaterThan(0);
    await hide();
    expect(screen.getByTestId(testids.paused)).toHaveTextContent("Paused. Click to refresh");
    await advance(5 * EVERY_MS);
    expect(read.mock.calls.length).toBe(before);
    await show();
    expect(read.mock.calls.length).toBe(before + 1);
    expect(screen.queryByTestId(testids.paused)).toBeNull();
  });

  it("stops after the idle wait with no input and resumes on input", async () => {
    const read = vi.fn(async () => undefined);
    render(<Harness read={read} />);
    await advance(2 * EVERY_MS);
    await advance(IDLE_QUIET_MS);
    expect(screen.getByTestId(testids.paused)).toHaveTextContent("Paused. Click to refresh");
    const idle = read.mock.calls.length;
    await advance(5 * EVERY_MS);
    expect(read.mock.calls.length).toBe(idle);
    act(() => {
      window.dispatchEvent(new Event("pointerdown"));
    });
    await advance(0);
    expect(read.mock.calls.length).toBe(idle + 1);
    expect(screen.queryByTestId(testids.paused)).toBeNull();
  });

  it("reads again from the Paused control", async () => {
    const read = vi.fn(async () => undefined);
    render(<Harness read={read} />);
    await advance(IDLE_QUIET_MS + EVERY_MS);
    expect(screen.getByTestId(testids.paused)).toBeInTheDocument();
    const before = read.mock.calls.length;
    fireEvent.click(screen.getByTestId(testids.paused));
    await advance(0);
    expect(read.mock.calls.length).toBe(before + 1);
    expect(screen.queryByTestId(testids.paused)).toBeNull();
  });

  it("never runs two reads of one route at once", async () => {
    let release!: () => void;
    const gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    const read = vi.fn(() => gate);
    render(<Harness read={read} />);
    await advance(EVERY_MS);
    expect(read).toHaveBeenCalledTimes(1);
    await advance(5 * EVERY_MS);
    expect(read).toHaveBeenCalledTimes(1);
    release();
    await advance(0);
    await advance(EVERY_MS);
    expect(read).toHaveBeenCalledTimes(2);
  });

  it("stops when its view says so", async () => {
    const read = vi.fn(async () => undefined);
    render(
      <div>
        <Harness read={read} />
      </div>,
    );
    await advance(2 * EVERY_MS);
    expect(read.mock.calls.length).toBeGreaterThan(0);
    fireEvent.click(screen.getByTestId("harness-stop"));
    read.mockClear();
    await advance(10 * EVERY_MS);
    expect(read).not.toHaveBeenCalled();
    expect(screen.queryByTestId(testids.paused)).toBeNull();
  });

  it("reads nothing more once unmounted", async () => {
    const read = vi.fn(async () => undefined);
    const view = render(<StoppingHarness read={read} />);
    await advance(2 * EVERY_MS);
    expect(read.mock.calls.length).toBeGreaterThan(0);
    fireEvent.click(screen.getByTestId("harness-unmount"));
    view.unmount();
    read.mockClear();
    await advance(10 * EVERY_MS);
    expect(read).not.toHaveBeenCalled();
  });

  it("counts looking at the tab as using it for the idle clock", async () => {
    const read = vi.fn(async () => undefined);
    render(<Harness read={read} />);
    await advance(2 * EVERY_MS);
    // Almost idle, then a quick glance away and back (never hidden long enough to go quiet).
    await advance(IDLE_QUIET_MS - 10_000);
    expect(screen.queryByTestId(testids.paused)).toBeNull();
    act(() => {
      visibility = "hidden";
      document.dispatchEvent(new Event("visibilitychange"));
    });
    await advance(EVERY_MS);
    await show();
    // The stale mount-time deadline would pause here; the re-armed clock keeps reading.
    await advance(20_000);
    expect(screen.queryByTestId(testids.paused)).toBeNull();
    const before = read.mock.calls.length;
    await advance(5 * EVERY_MS);
    expect(read.mock.calls.length).toBeGreaterThan(before);
    // But the full idle wait after looking still pauses.
    await advance(IDLE_QUIET_MS);
    expect(screen.getByTestId(testids.paused)).toBeInTheDocument();
  });

  it("keeps the socket across a glance away inside the idle wait", async () => {
    const read = vi.fn(async () => undefined);
    render(<Harness read={read} />);
    await advance(2 * EVERY_MS);
    act(() => {
      window.dispatchEvent(new Event("pointermove"));
    });
    await advance(IDLE_QUIET_MS - 1);
    expect(screen.queryByTestId(testids.paused)).toBeNull();
    expect(within(document.body).queryAllByTestId(testids.paused)).toHaveLength(0);
  });
});
