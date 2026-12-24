// R4039001: the one notification toast. Each row the social socket pushes replaces the toast before it; a lobby
// invite has its own toast and shows none here; a board shown holds the toast until it goes. The socket is
// `together/socialPoll.ts`'s `onNotificationPush`, mocked as `lobby/LobbyInviteToast.test.tsx` mocks its push.
// R5535000: a `notificationGone` push (`onNotificationGonePush`, mocked beside it) drops the toast of its kind and subject.
// R9144000: an opened game takes its rows the same way, and behind a board a replaced row is kept.

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { useMarkBoardShown } from "../game/boardShown.ts";
import type { FeedNotification } from "../net/notifications.ts";
import { at } from "../test/stubServer.ts";
import { NotificationToast } from "./NotificationToast.tsx";
import { inboxTestid } from "./testids.ts";

const listeners: ((notification: FeedNotification) => void)[] = [];
const goneListeners: ((kind: FeedNotification["kind"], subject: string) => void)[] = [];

vi.mock("../together/socialPoll.ts", () => ({
  onNotificationPush: (listener: (notification: FeedNotification) => void) => {
    listeners.push(listener);
    return () => {
      listeners.splice(listeners.indexOf(listener), 1);
    };
  },
  onNotificationGonePush: (listener: (kind: FeedNotification["kind"], subject: string) => void) => {
    goneListeners.push(listener);
    return () => {
      goneListeners.splice(goneListeners.indexOf(listener), 1);
    };
  },
  reloadSocial: () => undefined,
}));

const ANN = { profileId: "f-ann", username: "Ann#2" };

function push(id: number, kind: FeedNotification["kind"], over: Partial<FeedNotification> = {}): void {
  const row: FeedNotification = { id, kind, actor: ANN, subject: `m-${String(id)}`, payload: {}, createdAt: Date.now(), read: false, ...over };
  act(() => {
    for (const listener of [...listeners]) listener(row);
  });
}

/** The socket says the friend request, daily challenge or replay share `subject` was taken back by its sender (R5535000, R5604000). */
function gone(kind: "friendRequest" | "dailyChallenge" | "replayShared" | "dailyMove" | "dailyAnswered", subject: string): void {
  act(() => {
    for (const listener of [...goneListeners]) listener(kind, subject);
  });
}

function Board(): null {
  useMarkBoardShown();
  return null;
}

function Page({ board = false }: { board?: boolean }): ReactElement {
  return (
    <>
      {board ? <Board /> : null}
      <NotificationToast />
    </>
  );
}

beforeEach(() => {
  at("/collection");
});

afterEach(() => {
  cleanup();
  listeners.length = 0;
  goneListeners.length = 0;
});

describe("R4039001 the notification toast", () => {
  it("R4039001 a pushed row shows one toast, the newest replacing it, none for a lobby invite; Dismiss sends it away and Open goes there", () => {
    render(<Page />);
    expect(screen.queryByTestId(inboxTestid.toast)).toBeNull();

    push(1, "friendRequest");
    expect(screen.getByTestId(inboxTestid.toast)).toHaveTextContent("Ann#2 sent you a friend request");
    push(2, "dailyMove");
    expect(screen.getAllByTestId(inboxTestid.toast)).toHaveLength(1);
    expect(screen.getByTestId(inboxTestid.toast)).toHaveAttribute("data-kind", "dailyMove");
    expect(screen.getByTestId(inboxTestid.toast)).toHaveTextContent("Your move against Ann#2");

    push(3, "lobbyInvite", { subject: "K7Q2XM", payload: { format: "duel" } });
    expect(screen.getByTestId(inboxTestid.toast)).toHaveAttribute("data-kind", "dailyMove");

    fireEvent.click(screen.getByTestId(inboxTestid.toastDismiss));
    expect(screen.queryByTestId(inboxTestid.toast)).toBeNull();

    push(4, "dailyMove", { subject: "m-44" });
    fireEvent.click(screen.getByTestId(inboxTestid.toastOpen));
    expect(window.location.pathname).toBe("/daily/m-44");
    expect(screen.queryByTestId(inboxTestid.toast)).toBeNull();
  });

  it("R4039001 R7325000 while a board is shown the toast is held, and it shows once the board goes", () => {
    const { rerender } = render(<Page board />);
    push(5, "dailyChallenge", { payload: { mode: "random", perMoveDays: 3 } });
    // R7325000: the one stack holds every toast while a board is up; the newest row still replaces the one before.
    expect(screen.getByTestId(inboxTestid.toast)).not.toBeVisible();
    push(6, "friendAccepted");
    expect(screen.getAllByTestId(inboxTestid.toast)).toHaveLength(1);
    expect(screen.getByTestId(inboxTestid.toast)).not.toBeVisible();
    rerender(<Page />);
    expect(screen.getByTestId(inboxTestid.toast)).toBeVisible();
    expect(screen.getByTestId(inboxTestid.toast)).toHaveTextContent("Ann#2 accepted your friend request");
  });
});

describe("R5535000 a request or challenge taken back leaves the toast", () => {
  it("R5535000 a notificationGone drops the held toast of its kind and subject, and only that one", () => {
    render(<Page />);
    push(7, "friendRequest", { subject: "req-1" });
    gone("friendRequest", "req-2");
    expect(screen.getByTestId(inboxTestid.toast)).toHaveAttribute("data-kind", "friendRequest");
    gone("dailyChallenge", "req-1");
    expect(screen.getByTestId(inboxTestid.toast)).toHaveAttribute("data-kind", "friendRequest");
    gone("friendRequest", "req-1");
    expect(screen.queryByTestId(inboxTestid.toast)).toBeNull();

    push(8, "dailyChallenge", { subject: "ch-1", payload: { mode: "random", perMoveDays: 3 } });
    gone("friendRequest", "ch-1");
    expect(screen.getByTestId(inboxTestid.toast)).toHaveAttribute("data-kind", "dailyChallenge");
    gone("dailyChallenge", "ch-1");
    expect(screen.queryByTestId(inboxTestid.toast)).toBeNull();
  });

  it("R5535000 a toast held behind a board and taken back never shows", () => {
    const { rerender } = render(<Page board />);
    push(9, "friendRequest", { subject: "req-3" });
    gone("friendRequest", "req-3");
    rerender(<Page />);
    expect(screen.queryByTestId(inboxTestid.toast)).toBeNull();
  });
});

describe("R5604000 a replay share taken back leaves the toast", () => {
  it("R5604000 a replay share taken back drops the held toast of its match", () => {
    render(<Page />);
    push(10, "replayShared", { subject: "m-10" });
    gone("replayShared", "m-11");
    expect(screen.getByTestId(inboxTestid.toast)).toHaveAttribute("data-kind", "replayShared");
    gone("friendRequest", "m-10");
    expect(screen.getByTestId(inboxTestid.toast)).toHaveAttribute("data-kind", "replayShared");
    gone("replayShared", "m-10");
    expect(screen.queryByTestId(inboxTestid.toast)).toBeNull();

    push(11, "replayShared", { subject: "m-11" });
    gone("replayShared", "m-12");
    expect(screen.getByTestId(inboxTestid.toast)).toHaveAttribute("data-kind", "replayShared");
    gone("replayShared", "m-11");
    expect(screen.queryByTestId(inboxTestid.toast)).toBeNull();
  });
});

describe("R9144000 the toast of an opened game", () => {
  it("R9144000 a dailyAnswered goes by its payload's game, never by its challenge's id, and a declined one stays", () => {
    render(<Page />);
    push(12, "dailyAnswered", { subject: "ch-1", payload: { answer: "accepted", matchId: "g-1" } });
    gone("dailyAnswered", "ch-1");
    expect(screen.getByTestId(inboxTestid.toast)).toHaveAttribute("data-kind", "dailyAnswered");
    gone("dailyAnswered", "g-1");
    expect(screen.queryByTestId(inboxTestid.toast)).toBeNull();

    push(13, "dailyAnswered", { subject: "g-1", payload: { answer: "declined" } });
    gone("dailyAnswered", "g-1");
    expect(screen.getByTestId(inboxTestid.toast)).toHaveAttribute("data-kind", "dailyAnswered");
  });

  it("R9144000 a row replaced behind a board stands again when the newer one is dropped; off a board it does not", () => {
    const { rerender } = render(<Page board />);
    push(14, "dailyMove", { subject: "g-2" });
    push(15, "dailyMove", { subject: "g-1" });
    expect(screen.getAllByTestId(inboxTestid.toast)).toHaveLength(1);
    gone("dailyMove", "g-1");
    rerender(<Page />);
    fireEvent.click(screen.getByTestId(inboxTestid.toastOpen));
    expect(window.location.pathname).toBe("/daily/g-2");

    push(16, "dailyMove", { subject: "g-2" });
    push(17, "dailyMove", { subject: "g-1" });
    gone("dailyMove", "g-1");
    expect(screen.queryByTestId(inboxTestid.toast)).toBeNull();
  });

  it("R9144000 Dismiss clears the kept rows too", () => {
    const { rerender } = render(<Page board />);
    push(18, "dailyMove", { subject: "g-2" });
    push(19, "dailyMove", { subject: "g-1" });
    rerender(<Page />);
    fireEvent.click(screen.getByTestId(inboxTestid.toastDismiss));
    expect(screen.queryByTestId(inboxTestid.toast)).toBeNull();
  });
});
