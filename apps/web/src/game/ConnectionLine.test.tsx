// The shared connection line (#6968): the words, the raw state and the two buttons, for both routes' test ids.

import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { duosTestid } from "../duos/testids.ts";
import { matchTestid } from "../routes/match.tsx";
import ConnectionLine, { type ConnectionLineTestids } from "./ConnectionLine.tsx";
import { connectionWords, fullWords } from "./connectionWords.ts";
import type { ConnectionState } from "./net.ts";

const STATES: ConnectionState[] = ["connecting", "open", "reconnecting", "refused", "closed", "elsewhere"];

const MATCH_IDS: ConnectionLineTestids = {
  status: matchTestid.status,
  reconnect: matchTestid.reconnect,
  playHere: matchTestid.playHere,
};
const DUOS_IDS: ConnectionLineTestids = {
  status: duosTestid.connection,
  reconnect: duosTestid.reconnect,
  playHere: duosTestid.playHere,
};

afterEach(cleanup);

describe.each([
  ["the match ids", MATCH_IDS],
  ["the Duos ids", DUOS_IDS],
])("ConnectionLine with %s", (_name, ids) => {
  it.each(STATES)("%s: the words and the raw state under the status id", (state) => {
    render(<ConnectionLine state={state} onReconnect={() => {}} testids={ids} />);
    const status = screen.getByTestId(ids.status);
    expect(status.getAttribute("data-connection")).toBe(state);
    expect(status.textContent).toBe(connectionWords(state));
  });

  it.each(STATES)("%s: only reconnecting and elsewhere carry a button", (state) => {
    render(<ConnectionLine state={state} onReconnect={() => {}} testids={ids} />);
    expect(screen.queryAllByRole("button")).toHaveLength(state === "reconnecting" || state === "elsewhere" ? 1 : 0);
  });

  it("R9577001 a full account or address says so in place of Reconnecting, and still offers Reconnect now", () => {
    const words = { account: /tabs or devices.*account.*Close one/u, address: /players.*your network.*another network/u };
    for (const full of ["account", "address"] as const) {
      render(<ConnectionLine state="reconnecting" full={full} onReconnect={() => {}} testids={ids} />);
      const status = screen.getByTestId(ids.status);
      expect(status.textContent).toBe(fullWords(full));
      expect(status.textContent).toMatch(words[full]);
      expect(status.textContent).not.toContain(connectionWords("reconnecting"));
      expect(screen.getByTestId(ids.reconnect)).toBeInTheDocument();
      cleanup();
    }
  });

  it("reconnecting: Reconnect now calls onReconnect once", () => {
    const onReconnect = vi.fn();
    render(<ConnectionLine state="reconnecting" onReconnect={onReconnect} testids={ids} />);
    const button = screen.getByTestId(ids.reconnect);
    expect(button.textContent).toBe("Reconnect now");
    expect(screen.queryByTestId(ids.playHere)).toBeNull();
    fireEvent.click(button);
    expect(onReconnect).toHaveBeenCalledTimes(1);
  });

  it("elsewhere: Play here calls onReconnect once", () => {
    const onReconnect = vi.fn();
    render(<ConnectionLine state="elsewhere" onReconnect={onReconnect} testids={ids} />);
    const button = screen.getByTestId(ids.playHere);
    expect(button.textContent).toBe("Play here");
    expect(screen.queryByTestId(ids.reconnect)).toBeNull();
    fireEvent.click(button);
    expect(onReconnect).toHaveBeenCalledTimes(1);
  });
});
