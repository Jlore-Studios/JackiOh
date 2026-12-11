// `usePoll` behavior.

import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { useEffect, useState, type ReactElement } from "react";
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
    await advance(IDLE_QUIET_MS - 10_000);
    expect(screen.queryByTestId(testids.paused)).toBeNull();
    act(() => {
      visibility = "hidden";
      document.dispatchEvent(new Event("visibilitychange"));
    });
    await advance(EVERY_MS);
    await show();
    await advance(20_000);
    expect(screen.queryByTestId(testids.paused)).toBeNull();
    const before = read.mock.calls.length;
    await advance(5 * EVERY_MS);
    expect(read.mock.calls.length).toBeGreaterThan(before);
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

// #6533's map of the poll's implicit state (`docs/implicit-states.md`, rows DP1..DPn).
describe("poll states 6533", () => {
  // As `Live.tsx` does: reads at its mount through `refresh`.
  function MountReadHarness({ read }: { read: () => Promise<unknown> }): ReactElement {
    const { paused, refresh } = usePoll(read, EVERY_MS);
    useEffect(() => {
      refresh();
    }, [refresh]);
    return <div>{paused ? <Paused refresh={refresh} /> : null}</div>;
  }

  function hideNow(): void {
    act(() => {
      visibility = "hidden";
      document.dispatchEvent(new Event("visibilitychange"));
    });
  }

  function gated(): { read: ReturnType<typeof vi.fn<() => Promise<void>>>; release: () => void } {
    let releaseOne: (() => void) | null = null;
    const read = vi.fn(
      () =>
        new Promise<void>((resolve) => {
          releaseOne = resolve;
        }),
    );
    return {
      read,
      release: () => {
        releaseOne?.();
      },
    };
  }

  it("R3576000 hidden less than HIDDEN_QUIET_MS: no read, no Paused; shown, it reads once at once and the count starts over", async () => {
    const read = vi.fn(async () => undefined);
    render(<Harness read={read} />);
    await advance(2 * EVERY_MS);
    const before = read.mock.calls.length;
    hideNow();
    await advance(HIDDEN_QUIET_MS - EVERY_MS);
    expect(read.mock.calls.length).toBe(before);
    expect(screen.queryByTestId(testids.paused)).toBeNull();
    await show();
    expect(read.mock.calls.length).toBe(before + 1);
    hideNow();
    await advance(HIDDEN_QUIET_MS - EVERY_MS);
    expect(screen.queryByTestId(testids.paused)).toBeNull();
    await advance(EVERY_MS);
    expect(screen.getByTestId(testids.paused)).toBeInTheDocument();
  });

  it("R4691001 idle, then hidden past HIDDEN_QUIET_MS, then shown: it reads once and the Paused control goes", async () => {
    const read = vi.fn(async () => undefined);
    render(<Harness read={read} />);
    await advance(IDLE_QUIET_MS);
    expect(screen.getByTestId(testids.paused)).toBeInTheDocument();
    await hide();
    const before = read.mock.calls.length;
    await show();
    expect(read.mock.calls.length).toBe(before + 1);
    expect(screen.queryByTestId(testids.paused)).toBeNull();
    await advance(2 * EVERY_MS);
    expect(read.mock.calls.length).toBe(before + 3);
  });

  it("R4691001 idle, then a glance away shorter than HIDDEN_QUIET_MS: turning visible counts as input", async () => {
    const read = vi.fn(async () => undefined);
    render(<Harness read={read} />);
    await advance(IDLE_QUIET_MS);
    expect(screen.getByTestId(testids.paused)).toBeInTheDocument();
    hideNow();
    await advance(EVERY_MS);
    const before = read.mock.calls.length;
    await show();
    expect(read.mock.calls.length).toBe(before + 1);
    expect(screen.queryByTestId(testids.paused)).toBeNull();
  });

  it("R4691001 hidden, then idle while still hidden, then quiet, then shown: one read, as a tab only hidden", async () => {
    const read = vi.fn(async () => undefined);
    render(<Harness read={read} />);
    await advance(IDLE_QUIET_MS - HIDDEN_QUIET_MS / 2);
    hideNow();
    await advance(HIDDEN_QUIET_MS / 2);
    expect(screen.getByTestId(testids.paused)).toBeInTheDocument();
    await advance(HIDDEN_QUIET_MS);
    const before = read.mock.calls.length;
    await show();
    expect(read.mock.calls.length).toBe(before + 1);
    expect(screen.queryByTestId(testids.paused)).toBeNull();
  });

  it("R4691001 a click on Paused while the last read is still out runs no second read, yet resumes the pace", async () => {
    const { read, release } = gated();
    render(<Harness read={read} />);
    await advance(EVERY_MS);
    expect(read).toHaveBeenCalledTimes(1);
    await advance(IDLE_QUIET_MS);
    expect(screen.getByTestId(testids.paused)).toBeInTheDocument();
    fireEvent.click(screen.getByTestId(testids.paused));
    await advance(0);
    expect(read).toHaveBeenCalledTimes(1);
    expect(screen.queryByTestId(testids.paused)).toBeNull();
    release();
    await advance(EVERY_MS);
    expect(read).toHaveBeenCalledTimes(2);
  });

  it("R4691001 input after the idle wait while the last read is still out runs no second read, yet resumes the pace", async () => {
    const { read, release } = gated();
    render(<Harness read={read} />);
    await advance(EVERY_MS);
    await advance(IDLE_QUIET_MS);
    expect(screen.getByTestId(testids.paused)).toBeInTheDocument();
    act(() => {
      window.dispatchEvent(new Event("keydown"));
    });
    await advance(0);
    expect(read).toHaveBeenCalledTimes(1);
    expect(screen.queryByTestId(testids.paused)).toBeNull();
    release();
    await advance(EVERY_MS);
    expect(read).toHaveBeenCalledTimes(2);
  });

  it("stopped while Paused shows: Paused goes, and no input, showing, hiding or time reads again", async () => {
    const read = vi.fn(async () => undefined);
    render(<Harness read={read} />);
    await advance(IDLE_QUIET_MS);
    expect(screen.getByTestId(testids.paused)).toBeInTheDocument();
    fireEvent.click(screen.getByTestId("harness-stop"));
    expect(screen.queryByTestId(testids.paused)).toBeNull();
    read.mockClear();
    act(() => {
      window.dispatchEvent(new Event("pointerdown"));
    });
    await hide();
    await show();
    await advance(IDLE_QUIET_MS + HIDDEN_QUIET_MS);
    expect(read).not.toHaveBeenCalled();
    expect(screen.queryByTestId(testids.paused)).toBeNull();
  });

  it("stopped while a read is out: its answer starts nothing", async () => {
    const { read, release } = gated();
    render(<Harness read={read} />);
    await advance(EVERY_MS);
    expect(read).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByTestId("harness-stop"));
    release();
    await advance(10 * EVERY_MS);
    expect(read).toHaveBeenCalledTimes(1);
  });

  it("a read that throws or rejects is not left in flight: the next tick reads again", async () => {
    for (const fails of [
      () => {
        throw new Error("thrown");
      },
      () => Promise.reject(new Error("refused")),
    ]) {
      const read = vi.fn(fails);
      const { unmount } = render(<Harness read={read} />);
      await advance(EVERY_MS);
      expect(read).toHaveBeenCalledTimes(1);
      await advance(EVERY_MS);
      expect(read).toHaveBeenCalledTimes(2);
      unmount();
    }
  });

  it("R3576000 mounted hidden: one read at its mount, then nothing, Paused HIDDEN_QUIET_MS after the mount, and one read when shown", async () => {
    visibility = "hidden";
    const read = vi.fn(async () => undefined);
    render(<MountReadHarness read={read} />);
    await advance(0);
    expect(read).toHaveBeenCalledTimes(1);
    await advance(HIDDEN_QUIET_MS - EVERY_MS);
    expect(read).toHaveBeenCalledTimes(1);
    expect(screen.queryByTestId(testids.paused)).toBeNull();
    await advance(EVERY_MS);
    expect(screen.getByTestId(testids.paused)).toBeInTheDocument();
    await show();
    expect(read).toHaveBeenCalledTimes(2);
    expect(screen.queryByTestId(testids.paused)).toBeNull();
  });
});
