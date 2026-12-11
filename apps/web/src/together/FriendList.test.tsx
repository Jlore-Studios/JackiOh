// R6516000: the friends list's "Last seen" counts on from a clock that only shows a time, so a hidden tab
// draws nothing and showing the tab draws the caught-up words at once, not up to a minute late.

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { Friend } from "../net/social.ts";
import { resetVisibility, setVisibility } from "../test/setup.ts";
import { FriendList } from "./FriendList.tsx";
import { MINUTE_MS } from "./friendGroups.ts";
import { togetherTestid } from "./testids.ts";
import type { FriendActions } from "./useFriendActions.ts";

const T0 = Date.UTC(2026, 10, 1, 20, 0, 0);

const ACTIONS: FriendActions = {
  shown: null,
  busy: false,
  error: null,
  act: () => undefined,
  remove: () => undefined,
  block: () => undefined,
  inviteToLobby: () => undefined,
  held: null,
  undo: () => undefined,
  sendNow: () => undefined,
};

afterEach(() => {
  cleanup();
  resetVisibility();
  vi.useRealTimers();
});

describe("the friends list's Last seen clock (R6516000)", () => {
  it("R6516000 Last seen is caught up at once when the tab shows", () => {
    vi.useFakeTimers({ now: T0 });
    const gil: Friend = {
      profileId: "f-gil",
      username: "Gil#3",
      status: "offline",
      matchId: null,
      watchable: false,
      since: new Date(T0).toISOString(),
      lastSeenAt: new Date(T0 - 59 * MINUTE_MS - 30_000).toISOString(),
    };
    render(<FriendList friends={[gil]} requests={[]} unread={{}} actions={ACTIONS} challengeRefusal={null} onChat={() => undefined} onChallenge={() => undefined} />);
    fireEvent.click(screen.getByTestId(togetherTestid.offlineToggle));
    expect(screen.getByText(/Last seen/)).toHaveTextContent("Last seen 59 min ago");
    act(() => {
      setVisibility("hidden");
      vi.advanceTimersByTime(2 * MINUTE_MS);
    });
    expect(screen.getByText(/Last seen/)).toHaveTextContent("Last seen 59 min ago");
    act(() => {
      setVisibility("visible");
    });
    expect(screen.getByText(/Last seen/)).toHaveTextContent("Last seen 1 h ago");
  });
});
