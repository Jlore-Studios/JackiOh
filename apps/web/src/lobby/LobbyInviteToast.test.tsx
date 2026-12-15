// A friend's lobby invite as a toast (R3730005). R3729002: the tab keeps the invite for the bell's inbox,
// so neither answer forgets it (`inbox/invites.ts`).

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { dropInvite, forgetInvites, useInvites } from "../inbox/invites.ts";
import { at } from "../test/stubServer.ts";
import { LobbyInviteToast } from "./LobbyInviteToast.tsx";
import { lobbyTestid } from "./testids.ts";

const listeners: ((invite: { code: string; format: "duel" | "coop" | "2v2"; from: { profileId: string; username: string } }) => void)[] = [];
const goneListeners: ((code: string) => void)[] = [];

vi.mock("../together/socialPoll.ts", () => ({
  onLobbyInvitePush: (listener: (typeof listeners)[number]) => {
    listeners.push(listener);
    return () => {
      listeners.splice(listeners.indexOf(listener), 1);
    };
  },
  onLobbyInviteGonePush: (listener: (code: string) => void) => {
    goneListeners.push(listener);
    return () => {
      goneListeners.splice(goneListeners.indexOf(listener), 1);
    };
  },
}));

/** What the tab holds for the inbox, as the bell reads it. */
function Held(): ReactElement {
  return (
    <ul>
      {useInvites().map((held) => (
        <li key={held.code} data-testid="held-invite" data-code={held.code} data-toast-hidden={String(held.toastHidden)} />
      ))}
    </ul>
  );
}

function invite(code: string, format: "duel" | "coop" | "2v2"): void {
  act(() => {
    for (const listener of [...listeners]) listener({ code, format, from: { profileId: "p-ana", username: "Ana#1" } });
  });
}

beforeEach(() => {
  at("/collection");
});

afterEach(() => {
  cleanup();
  forgetInvites();
});

describe("the lobby invite toast", () => {
  it("R3730005 an invite shows who invites to which kind of lobby; Open goes there and Dismiss sends the toast away", () => {
    render(<LobbyInviteToast />);
    expect(screen.queryByTestId(lobbyTestid.inviteToast)).toBeNull();
    invite("K7Q2XM", "duel");
    invite("COOPCD", "coop");
    // R7325000: the newest first, in the one stack.
    const toasts = screen.getAllByTestId(lobbyTestid.inviteToast);
    expect(toasts.map((toast) => toast.textContent)).toEqual([
      expect.stringContaining("Ana#1 invites you to a co-op lobby"),
      expect.stringContaining("Ana#1 invites you to a 1v1 lobby"),
    ]);
    fireEvent.click(screen.getAllByTestId(lobbyTestid.inviteDismiss)[0] as HTMLElement);
    expect(screen.getAllByTestId(lobbyTestid.inviteToast)).toHaveLength(1);
    fireEvent.click(screen.getByTestId(lobbyTestid.inviteOpen));
    expect(window.location.pathname).toBe("/lobby/K7Q2XM");
    expect(screen.queryByTestId(lobbyTestid.inviteToast)).toBeNull();
  });

  it("R3729002 Dismiss hides the toast and the store keeps the invite for the inbox; Open joins and drops it", () => {
    render(
      <>
        <LobbyInviteToast />
        <Held />
      </>,
    );
    invite("K7Q2XM", "duel");
    invite("COOPCD", "coop");
    expect(screen.getAllByTestId("held-invite").map((held) => held.getAttribute("data-toast-hidden"))).toEqual(["false", "false"]);

    // R7325000: the newest first, so the older invite's card is the second.
    fireEvent.click(screen.getAllByTestId(lobbyTestid.inviteDismiss)[1] as HTMLElement);
    expect(screen.getAllByTestId(lobbyTestid.inviteToast)).toHaveLength(1);
    expect(screen.getAllByTestId("held-invite").map((held) => [held.getAttribute("data-code"), held.getAttribute("data-toast-hidden")])).toEqual([
      ["K7Q2XM", "true"],
      ["COOPCD", "false"],
    ]);

    fireEvent.click(screen.getByTestId(lobbyTestid.inviteOpen));
    expect(window.location.pathname).toBe("/lobby/COOPCD");
    expect(screen.queryByTestId(lobbyTestid.inviteToast)).toBeNull();
    // Open is a join: the invite leaves the inbox as it does after the inbox's own Join. Dismiss kept the other.
    expect(screen.getAllByTestId("held-invite").map((held) => held.getAttribute("data-code"))).toEqual(["K7Q2XM"]);

    // The inbox's own answers drop an invite for good; a second frame for the same lobby shows its toast again.
    act(() => {
      dropInvite("K7Q2XM");
    });
    expect(screen.queryAllByTestId("held-invite")).toHaveLength(0);
    invite("COOPCD", "coop");
    expect(screen.getAllByTestId(lobbyTestid.inviteToast)).toHaveLength(1);
  });

  it("#3731 an invite to a 2v2 lobby says so", () => {
    render(<LobbyInviteToast />);
    invite("TWOVTW", "2v2");
    expect(screen.getByTestId(lobbyTestid.inviteToast)).toHaveTextContent("Ana#1 invites you to a 2v2 lobby");
  });

  it("R5476000 a lobbyInviteGone for a held invite removes its toast and its inbox row, and one for an unknown code changes nothing", () => {
    render(
      <>
        <LobbyInviteToast />
        <Held />
      </>,
    );
    invite("K7Q2XM", "duel");
    invite("COOPCD", "coop");
    expect(screen.getAllByTestId("held-invite")).toHaveLength(2);

    act(() => {
      for (const listener of [...goneListeners]) listener("K7Q2XM");
    });
    expect(screen.getAllByTestId(lobbyTestid.inviteToast)).toHaveLength(1);
    expect(screen.getAllByTestId("held-invite").map((held) => held.getAttribute("data-code"))).toEqual(["COOPCD"]);

    act(() => {
      for (const listener of [...goneListeners]) listener("NOPE00");
    });
    expect(screen.getAllByTestId(lobbyTestid.inviteToast)).toHaveLength(1);
    expect(screen.getAllByTestId("held-invite").map((held) => held.getAttribute("data-code"))).toEqual(["COOPCD"]);
  });
});
