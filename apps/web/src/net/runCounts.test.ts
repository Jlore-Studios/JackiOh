// R6027000: a finished run tells the server once, and only while the server is awake for this tab.

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { RUN_FINISHED_PATH, reportFinishedRun } from "./runCounts.ts";
import { clearSession, writeSession } from "./session.ts";

const live = vi.hoisted(() => ({ now: false }));

vi.mock("../together/socialPoll.ts", () => ({ socialSocketLive: () => live.now }));
vi.mock("../wasm/index.ts", () => ({ catalogVersion: () => "catalog-v1" }));

let fetchMock: ReturnType<typeof vi.fn>;

beforeEach(() => {
  fetchMock = vi.fn(() => Promise.resolve(new Response(null, { status: 204 })));
  vi.stubGlobal("fetch", fetchMock);
  live.now = false;
});

afterEach(() => {
  vi.unstubAllGlobals();
  clearSession();
});

describe("R6027000 a finished run is counted by the server only while it is awake for the tab", () => {
  it("R6027000 a finished run with the socket closed sends nothing", () => {
    writeSession({ accessToken: "token" });
    reportFinishedRun({ mode: "dungeon", floor: 7, won: false });
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it("R6027000 a signed-out player sends nothing, even with a live socket", () => {
    live.now = true;
    reportFinishedRun({ mode: "assault", floor: 3, won: false });
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it("R6027000 a signed-in tab with a live socket sends one request: the mode, floor, outcome and catalog alone", () => {
    writeSession({ accessToken: "token" });
    live.now = true;
    reportFinishedRun({ mode: "assault", floor: 20, won: true });
    expect(fetchMock).toHaveBeenCalledTimes(1);
    const [url, init] = fetchMock.mock.calls[0] as [string, { method: string; body: string }];
    expect(String(url)).toContain(RUN_FINISHED_PATH);
    expect(init.method).toBe("POST");
    expect(JSON.parse(init.body)).toEqual({ mode: "assault", floor: 20, won: true, catalog: "catalog-v1" });
  });

  it("R6027000 a refused or failed count never throws", async () => {
    writeSession({ accessToken: "token" });
    live.now = true;
    fetchMock.mockImplementation(() => Promise.reject(new Error("offline")));
    expect(() => {
      reportFinishedRun({ mode: "dungeon", floor: 0, won: false });
    }).not.toThrow();
    await Promise.resolve();
  });
});
