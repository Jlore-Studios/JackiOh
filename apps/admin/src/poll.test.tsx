// usePoll: reads at once and at its pace, never two at once, nothing while the tab is hidden or idle, and
// the next input (or Paused's click) brings it back with one read. Its times are the site's.

import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";

import { Paused, usePoll } from "./poll.tsx";
import { testids } from "./testids.ts";
import { HIDDEN_QUIET_MS, IDLE_QUIET_MS } from "./wire.ts";

/** The test's own pace; both quiet times are whole multiples of it. */
const EVERY_MS = 10_000;

function Probe({ read }: { read: () => Promise<number> }) {
  const poll = usePoll(read, EVERY_MS);
  return (
    <>
      <p data-testid="value">{poll.value === null ? "" : String(poll.value)}</p>
      <Paused poll={poll} />
    </>
  );
}

/** A read that answers at once with how many reads it has made. */
function mount(read = vi.fn(() => Promise.resolve(read.mock.calls.length))) {
  vi.useFakeTimers();
  render(<Probe read={read} />);
  return read;
}

const advance = async (ms: number): Promise<void> => {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
};

function setVisibility(state: DocumentVisibilityState): void {
  vi.spyOn(document, "visibilityState", "get").mockReturnValue(state);
  act(() => {
    document.dispatchEvent(new Event("visibilitychange"));
  });
}

const paused = (): HTMLElement | null => screen.queryByTestId(testids.pollPaused);

describe("usePoll", () => {
  it("the quiet times are the site's own, and the test's pace divides them", () => {
    expect(HIDDEN_QUIET_MS % EVERY_MS).toBe(0);
    expect(IDLE_QUIET_MS % EVERY_MS).toBe(0);
    expect(HIDDEN_QUIET_MS).toBeLessThan(IDLE_QUIET_MS);
  });

  it("reads at once, then once every period, and shows the answer", async () => {
    const read = mount();
    expect(read).toHaveBeenCalledTimes(1);
    await advance(3 * EVERY_MS);
    expect(read).toHaveBeenCalledTimes(4);
    expect(screen.getByTestId("value")).toHaveTextContent("4");
    expect(paused()).toBeNull();
  });

  it("never runs two reads at once: a tick while one is out is skipped", async () => {
    let answer: (value: number) => void = () => undefined;
    const read = mount(vi.fn(() => new Promise<number>((resolve) => (answer = resolve))));
    await advance(3 * EVERY_MS);
    expect(read).toHaveBeenCalledTimes(1);
    await act(async () => {
      answer(7);
      await Promise.resolve();
    });
    expect(screen.getByTestId("value")).toHaveTextContent("7");
    await advance(EVERY_MS);
    expect(read).toHaveBeenCalledTimes(2);
  });

  it("stops on visibilitychange to hidden, and a short absence reads once on showing and goes on", async () => {
    const read = mount();
    setVisibility("hidden");
    await advance(HIDDEN_QUIET_MS - EVERY_MS);
    expect(read).toHaveBeenCalledTimes(1);
    setVisibility("visible");
    expect(read).toHaveBeenCalledTimes(2);
    expect(paused()).toBeNull();
    await advance(EVERY_MS);
    expect(read).toHaveBeenCalledTimes(3);
  });

  it("hidden for HIDDEN_QUIET_MS, it comes back paused, and input resumes it with one read", async () => {
    const read = mount();
    setVisibility("hidden");
    await advance(HIDDEN_QUIET_MS);
    setVisibility("visible");
    expect(read).toHaveBeenCalledTimes(1);
    expect(paused()).toHaveTextContent("Paused. Click to refresh");
    await advance(3 * EVERY_MS);
    expect(read).toHaveBeenCalledTimes(1);
    act(() => {
      fireEvent.keyDown(window);
    });
    expect(read).toHaveBeenCalledTimes(2);
    expect(paused()).toBeNull();
  });

  it("pauses after IDLE_QUIET_MS with no input, reads nothing more, and resumes on input", async () => {
    const read = mount();
    await advance(IDLE_QUIET_MS - EVERY_MS);
    expect(paused()).toBeNull();
    await advance(EVERY_MS);
    expect(paused()).toHaveTextContent("Paused. Click to refresh");
    const before = read.mock.calls.length;
    expect(before).toBe(IDLE_QUIET_MS / EVERY_MS);
    await advance(10 * EVERY_MS);
    expect(read).toHaveBeenCalledTimes(before);
    act(() => {
      fireEvent.pointerMove(window);
    });
    expect(read).toHaveBeenCalledTimes(before + 1);
    expect(paused()).toBeNull();
    await advance(EVERY_MS);
    expect(read).toHaveBeenCalledTimes(before + 2);
  });

  it("input keeps it going past the idle time", async () => {
    const read = mount();
    for (let step = 0; step < 2 * (IDLE_QUIET_MS / EVERY_MS); step += 1) {
      act(() => {
        fireEvent.pointerDown(window);
      });
      await advance(EVERY_MS);
    }
    expect(paused()).toBeNull();
    expect(read).toHaveBeenCalledTimes(1 + 2 * (IDLE_QUIET_MS / EVERY_MS));
  });

  it("Paused's click refreshes", async () => {
    const read = mount();
    await advance(IDLE_QUIET_MS);
    const button = paused();
    expect(button).not.toBeNull();
    const before = read.mock.calls.length;
    act(() => {
      button?.click();
    });
    expect(read).toHaveBeenCalledTimes(before + 1);
    expect(paused()).toBeNull();
  });

  it("stops reading once unmounted", async () => {
    vi.useFakeTimers();
    const read = vi.fn(() => Promise.resolve(1));
    const { unmount } = render(<Probe read={read} />);
    unmount();
    await advance(3 * EVERY_MS);
    expect(read).toHaveBeenCalledTimes(1);
  });
});
