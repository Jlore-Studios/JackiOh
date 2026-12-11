// The Live tab (#6023, R6023000): `awake` first, then `live` through `usePoll` until nobody else is on.

import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { adminApi } from "./api.ts";
import { ASLEEP_TEXT, LIVE_POLL_MS, Live, NOBODY_TEXT, nobodyElse } from "./Live.tsx";
import { ASLEEP, AWAKE, BUSY, QUIET } from "./test/canned.ts";
import { fakeFetch, type Route } from "./test/fakes.ts";
import { testids } from "./testids.ts";
import { IDLE_QUIET_MS } from "./wire.ts";

const AWAKE_URL = "/api/admin/awake";
const LIVE_URL = "/api/admin/live";

beforeEach(() => {
  vi.useFakeTimers();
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

async function open(routes: Record<string, Route>) {
  const fake = fakeFetch(routes);
  render(<Live api={adminApi(() => Promise.resolve("dev-token"))} />);
  await advance(0);
  return fake;
}

const urls = (fake: ReturnType<typeof fakeFetch>): string[] => fake.calls.map((call) => call.url);

describe("Live", () => {
  it("asleep, it issues only the awake read and says so", async () => {
    const fake = await open({ [`GET ${AWAKE_URL}`]: { body: ASLEEP }, [`GET ${LIVE_URL}`]: { body: BUSY } });
    expect(screen.getByTestId(testids.liveAsleep)).toHaveTextContent(ASLEEP_TEXT);
    await advance(LIVE_POLL_MS * 6);
    expect(urls(fake)).toEqual([AWAKE_URL]);
  });

  it("a failed awake read shows its message and reads nothing else", async () => {
    const fake = await open({
      [`GET ${AWAKE_URL}`]: { status: 403, body: { error: { code: "forbidden", message: "Access said no." } } },
      [`GET ${LIVE_URL}`]: { body: BUSY },
    });
    expect(screen.getByTestId(testids.loadError)).toHaveTextContent("Access said no.");
    await advance(LIVE_POLL_MS * 6);
    expect(urls(fake)).toEqual([AWAKE_URL]);
  });

  it("awake, it shows every game, the counts and the queues, and reads again every LIVE_POLL_MS", async () => {
    const fake = await open({ [`GET ${AWAKE_URL}`]: { body: AWAKE }, [`GET ${LIVE_URL}`]: { body: BUSY } });
    expect(urls(fake)).toEqual([AWAKE_URL, LIVE_URL]);
    const rows = screen.getAllByTestId(testids.liveMatch);
    expect(rows.map((row) => [row.dataset["matchId"], row.dataset["finished"]])).toEqual([
      ["m-1", "false"],
      ["m-2", "false"],
      ["m-3", "true"],
    ]);
    const [first, second] = rows;
    if (first === undefined || second === undefined) throw new Error("two rows");
    expect(first).toHaveTextContent("Ranked");
    expect(first).toHaveTextContent("Ada#3, Gristle (bot)");
    expect(first).toHaveTextContent("12 s ago");
    expect(within(second).getByTestId(testids.liveSeats).textContent).toBe("Bea#4, Deleted account, AI (AI)");
    expect(screen.getByTestId(testids.liveOnline)).toHaveTextContent("4");
    expect(screen.getByTestId(testids.liveSockets("social"))).toHaveTextContent("3 (1 yours)");
    expect(screen.getByTestId(testids.liveSockets("match"))).toHaveTextContent("2 (0 yours)");
    expect(screen.getByTestId(testids.liveSockets("watch"))).toHaveTextContent("1 (0 yours)");
    const queues = screen.getAllByTestId(testids.liveQueue);
    expect(queues.map((queue) => queue.textContent)).toEqual([
      "bo1: 2 waiting, the longest 9 s",
      "bo3: 0 waiting",
      "random: 1 waiting, the longest 2 s",
    ]);
    expect(screen.queryByTestId(testids.liveNobody)).toBeNull();
    await advance(LIVE_POLL_MS);
    expect(fake.sent("GET", LIVE_URL)).toHaveLength(2);
  });

  it("a person seat's name links to the Players tab with that name; a bot, the AI and a deleted seat do not", async () => {
    const fake = await open({ [`GET ${AWAKE_URL}`]: { body: AWAKE }, [`GET ${LIVE_URL}`]: { body: BUSY } });
    const links = screen.getAllByTestId(testids.liveSeatPlayer);
    expect(links.map((link) => [link.dataset["name"], link.getAttribute("href")])).toEqual([
      ["Ada#3", "#/players?name=Ada%233"],
      ["Bea#4", "#/players?name=Bea%234"],
      ["Cy#5", "#/players?name=Cy%235"],
      ["Dee#6", "#/players?name=Dee%236"],
    ]);
    const [first, second] = screen.getAllByTestId(testids.liveMatch);
    if (first === undefined || second === undefined) throw new Error("two rows");
    expect(within(first).getByTestId(testids.liveSeats).textContent).toBe("Ada#3, Gristle (bot)");
    expect(within(first).queryByRole("link", { name: /Gristle/u })).toBeNull();
    expect(within(second).getAllByRole("link").map((link) => link.textContent)).toEqual(["Bea#4"]);
    expect(urls(fake)).toEqual([AWAKE_URL, LIVE_URL]);
  });

  it("an answer with no live game and no socket but the dev's own stops the poll", async () => {
    expect(nobodyElse(QUIET)).toBe(true);
    expect(nobodyElse(BUSY)).toBe(false);
    expect(nobodyElse({ ...QUIET, sockets: { ...QUIET.sockets, watch: 1 } })).toBe(false);
    const fake = await open({ [`GET ${AWAKE_URL}`]: { body: AWAKE }, [`GET ${LIVE_URL}`]: { body: QUIET } });
    expect(screen.getByTestId(testids.liveNobody)).toHaveTextContent(NOBODY_TEXT);
    await advance(LIVE_POLL_MS * 6);
    expect(fake.sent("GET", LIVE_URL)).toHaveLength(1);
  });

  it("Nobody is on reads awake again when clicked", async () => {
    const fake = await open({ [`GET ${AWAKE_URL}`]: { body: AWAKE }, [`GET ${LIVE_URL}`]: { body: QUIET } });
    fake.routes[`GET ${AWAKE_URL}`] = { body: ASLEEP };
    fireEvent.click(screen.getByTestId(testids.liveNobody));
    await advance(0);
    expect(urls(fake)).toEqual([AWAKE_URL, LIVE_URL, AWAKE_URL]);
    expect(screen.getByTestId(testids.liveAsleep)).toHaveTextContent(ASLEEP_TEXT);
  });

  it("left open and untouched on a busy server, it sends no live read after the idle wait", async () => {
    const fake = await open({ [`GET ${AWAKE_URL}`]: { body: AWAKE }, [`GET ${LIVE_URL}`]: { body: BUSY } });
    await advance(IDLE_QUIET_MS);
    const sent = fake.sent("GET", LIVE_URL).length;
    expect(sent).toBeGreaterThan(1);
    expect(screen.getByTestId(testids.paused)).toBeInTheDocument();
    await advance(IDLE_QUIET_MS * 3);
    expect(fake.sent("GET", LIVE_URL)).toHaveLength(sent);
  });
});
