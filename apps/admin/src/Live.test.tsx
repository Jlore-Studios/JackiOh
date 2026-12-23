// The Live tab (#6023, R6023000): `awake` first, then `live` through `usePoll` until nobody else is on.

import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { adminApi } from "./api.ts";
import { AuthLossProvider } from "./authLoss.ts";
import { ASLEEP_TEXT, LIVE_POLL_MS, Live, NOBODY_TEXT, nobodyElse } from "./Live.tsx";
import { GAME_POLL_MS } from "./Game.tsx";
import { ASLEEP, AWAKE, BUSY, DUOS_LIVE_GAME, LIVE_GAME, QUIET, REPLAY_PAGE } from "./test/canned.ts";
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
    expect(second).toHaveTextContent("just now");
    expect(second).not.toHaveTextContent("0 s ago");
    expect(second).not.toHaveTextContent("1 s ago");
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

  it("a last action under a second ago reads just now, at a second it reads 1 s ago", async () => {
    const [fresh, exact] = BUSY.matches;
    if (fresh === undefined || exact === undefined) throw new Error("two matches");
    const body = {
      ...BUSY,
      matches: [
        { ...fresh, matchId: "n-1", sinceLastActionMs: 999 },
        { ...exact, matchId: "n-2", sinceLastActionMs: 1000 },
      ],
    };
    await open({ [`GET ${AWAKE_URL}`]: { body: AWAKE }, [`GET ${LIVE_URL}`]: { body } });
    const rows = screen.getAllByTestId(testids.liveMatch);
    expect(rows).toHaveLength(2);
    const [sub, second] = rows;
    if (sub === undefined || second === undefined) throw new Error("two rows");
    expect(sub).toHaveTextContent("just now");
    expect(sub).not.toHaveTextContent("s ago");
    expect(second).toHaveTextContent("1 s ago");
    expect(second).not.toHaveTextContent("just now");
  });

  it("a long idle time reads in minutes under an hour and in hours after, and so does the longest wait", async () => {
    const [match] = BUSY.matches;
    if (match === undefined) throw new Error("a match");
    const ages = [59_000, 125_000, 3_599_000, 3 * 3_600_000 + 5_000];
    const body = {
      ...BUSY,
      matches: ages.map((sinceLastActionMs, index) => ({ ...match, matchId: `a-${String(index)}`, sinceLastActionMs })),
      queues: [{ mode: "bo1" as const, depth: 1, longestWaitMs: 2 * 3_600_000 }],
    };
    await open({ [`GET ${AWAKE_URL}`]: { body: AWAKE }, [`GET ${LIVE_URL}`]: { body } });
    const rows = screen.getAllByTestId(testids.liveMatch);
    expect(rows).toHaveLength(ages.length);
    expect(rows.map((row) => row.textContent)).toEqual(
      ["59 s ago", "2 min ago", "59 min ago", "3 h ago"].map((text) => expect.stringContaining(text)),
    );
    expect(rows[1]).not.toHaveTextContent("125 s");
    expect(screen.getAllByTestId(testids.liveQueue).map((queue) => queue.textContent)).toEqual([
      "bo1: 1 waiting, the longest 2 h",
    ]);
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

  it("R6024000 clicking a match on the Live tab opens it and polls", async () => {
    const game = "/api/admin/matches/m-1?seat=p1";
    const fake = await open({
      [`GET ${AWAKE_URL}`]: { body: AWAKE },
      [`GET ${LIVE_URL}`]: { body: BUSY },
      [`GET ${game}`]: { body: LIVE_GAME },
    });
    const [first] = screen.getAllByTestId(testids.liveMatch);
    if (first === undefined) throw new Error("a row");
    fireEvent.click(within(first).getByTestId(testids.liveOpen));
    await advance(0);
    expect(screen.getByTestId(testids.game)).toHaveAttribute("data-match-id", "m-1");
    expect(screen.getByTestId(testids.gameSeat("p1"))).toHaveTextContent("P1: Ada#3");
    expect(screen.getByTestId(testids.gameSeat("p2"))).toHaveTextContent("P2: Gristle (bot)");
    expect(screen.getByTestId(testids.gameView)).toHaveAttribute("data-viewer", "p1");
    expect(screen.getByTestId(testids.gameBehind)).toHaveTextContent("5 s behind");
    expect(fake.sent("GET", game)).toHaveLength(1);
    // Only the game is polled.
    const lists = fake.sent("GET", LIVE_URL).length;
    await advance(GAME_POLL_MS);
    expect(fake.sent("GET", game)).toHaveLength(2);
    await advance(LIVE_POLL_MS);
    expect(fake.sent("GET", LIVE_URL)).toHaveLength(lists);
    fireEvent.click(screen.getByTestId(testids.gameBack));
    await advance(0);
    expect(screen.queryByTestId(testids.game)).toBeNull();
    expect(urls(fake).slice(-2)).toEqual([AWAKE_URL, LIVE_URL]);
  });

  it("R4691001 idle on the list, a pointer down on a row's Open reads the list once before the game replaces it", async () => {
    const game = "/api/admin/matches/m-1?seat=p1";
    const fake = await open({
      [`GET ${AWAKE_URL}`]: { body: AWAKE },
      [`GET ${LIVE_URL}`]: { body: BUSY },
      [`GET ${game}`]: { body: LIVE_GAME },
    });
    await advance(IDLE_QUIET_MS);
    expect(screen.getByTestId(testids.paused)).toBeInTheDocument();
    const lists = fake.sent("GET", LIVE_URL).length;
    const [first] = screen.getAllByTestId(testids.liveMatch);
    if (first === undefined) throw new Error("a row");
    const button = within(first).getByTestId(testids.liveOpen);
    // The pointer goes down before the click: input after the idle wait reads once.
    fireEvent.pointerDown(button);
    fireEvent.click(button);
    await advance(0);
    expect(fake.sent("GET", LIVE_URL)).toHaveLength(lists + 1);
    expect(screen.getByTestId(testids.game)).toHaveAttribute("data-match-id", "m-1");
    expect(fake.sent("GET", game)).toHaveLength(1);
    // The list is gone, so that read's answer starts nothing.
    await advance(LIVE_POLL_MS * 3);
    expect(fake.sent("GET", LIVE_URL)).toHaveLength(lists + 1);
  });

  it("R6024000 a finished match's id opens its replay", async () => {
    const page = "/api/admin/replays/m-3?seat=p1&from=0";
    const fake = await open({ [`GET ${AWAKE_URL}`]: { body: ASLEEP }, [`GET ${page}`]: { body: REPLAY_PAGE } });
    // Asleep too: a deliberate wake.
    fireEvent.change(screen.getByTestId(testids.replayId), { target: { value: " m-3 " } });
    fireEvent.click(screen.getByTestId(testids.replayOpen));
    await advance(0);
    expect(screen.getByTestId(testids.game)).toHaveAttribute("data-kind", "replay");
    expect(fake.sent("GET", page)).toHaveLength(1);
    expect(screen.getAllByTestId(testids.gameStep).map((step) => step.dataset["step"])).toEqual(["0", "1"]);
  });

  it("R6024000 submitting an empty or whitespace-only replay id opens nothing", async () => {
    const fake = await open({ [`GET ${AWAKE_URL}`]: { body: ASLEEP } });
    const input = screen.getByTestId(testids.replayId);
    // Enter in the field submits the form even while the Open button is disabled.
    fireEvent.submit(input);
    fireEvent.change(input, { target: { value: "   " } });
    fireEvent.submit(input);
    await advance(0);
    expect(screen.queryByTestId(testids.game)).toBeNull();
    expect(urls(fake)).toEqual([AWAKE_URL]);
    expect(screen.getByTestId(testids.replayId)).toBeInTheDocument();
  });

  it("R7676000 a co-op row opens the delayed seat view", async () => {
    const live = "/api/admin/duos/matches/m-2?seat=a1";
    const fake = await open({
      [`GET ${AWAKE_URL}`]: { body: AWAKE },
      [`GET ${LIVE_URL}`]: { body: BUSY },
      [`GET ${live}`]: { body: DUOS_LIVE_GAME },
    });
    const rows = screen.getAllByTestId(testids.liveMatch);
    expect(rows.map((row) => within(row).queryByTestId(testids.liveOpen) !== null)).toEqual([true, true, true]);
    const [, second] = rows;
    if (second === undefined) throw new Error("a co-op row");
    fireEvent.click(within(second).getByTestId(testids.liveOpen));
    await advance(0);
    expect(screen.getByTestId(testids.game)).toHaveAttribute("data-match-id", "m-2");
    expect(screen.getByTestId(testids.gameSeat("a1"))).toHaveTextContent("A1: Bea#4");
    expect(screen.getByTestId(testids.gameSeat("a2"))).toHaveTextContent("A2");
    expect(screen.getByTestId(testids.gameView)).toHaveAttribute("data-viewer", "a1");
    expect(screen.getByTestId(testids.gameBehind)).toHaveTextContent("6 s behind");
    expect(fake.sent("GET", live)).toHaveLength(1);
  });

  it("R7676001 the replay-id form names no one mode", async () => {
    await open({ [`GET ${AWAKE_URL}`]: { body: ASLEEP } });
    expect(screen.getByLabelText("A finished match's id")).toHaveAttribute("data-testid", testids.replayId);
  });
});

describe("#7014 a refused read under the dashboard", () => {
  const answer = (status: number, message: string): Route => ({
    status,
    body: { error: { code: status === 401 ? "unauthorized" : status === 403 ? "forbidden" : "internal", message } },
  });

  async function openUnder(routes: Record<string, Route>, onRefused = vi.fn()) {
    const fake = fakeFetch(routes);
    render(
      <AuthLossProvider value={onRefused}>
        <Live api={adminApi(() => Promise.resolve("dev-token"))} />
      </AuthLossProvider>,
    );
    await advance(0);
    return { fake, onRefused };
  }

  it.each([401, 403])("a %i from the awake read goes to the dashboard, not into error text", async (status) => {
    const { fake, onRefused } = await openUnder({ [`GET ${AWAKE_URL}`]: answer(status, "Refused.") });
    expect(onRefused).toHaveBeenCalledTimes(1);
    expect(onRefused.mock.calls[0]?.[0]).toMatchObject({ status, message: "Refused." });
    expect(screen.queryByTestId(testids.loadError)).toBeNull();
    await advance(LIVE_POLL_MS * 6);
    expect(urls(fake)).toEqual([AWAKE_URL]);
  });

  it.each([401, 403])("a %i from a live poll goes to the dashboard once, and the poll stops", async (status) => {
    const { fake, onRefused } = await openUnder({
      [`GET ${AWAKE_URL}`]: { body: AWAKE },
      [`GET ${LIVE_URL}`]: answer(status, "Refused."),
    });
    expect(urls(fake)).toEqual([AWAKE_URL, LIVE_URL]);
    expect(onRefused).toHaveBeenCalledTimes(1);
    expect(screen.queryByTestId(testids.loadError)).toBeNull();
    await advance(LIVE_POLL_MS * 6);
    expect(urls(fake)).toEqual([AWAKE_URL, LIVE_URL]);
    expect(onRefused).toHaveBeenCalledTimes(1);
  });

  it.each([429, 500])("a %i from a live poll shows its text, keeps the old value and keeps polling", async (status) => {
    const { fake, onRefused } = await openUnder({
      [`GET ${AWAKE_URL}`]: { body: AWAKE },
      [`GET ${LIVE_URL}`]: { body: BUSY },
    });
    expect(screen.getAllByTestId(testids.liveMatch)).toHaveLength(3);
    fake.routes[`GET ${LIVE_URL}`] = answer(status, "Try later.");
    await advance(LIVE_POLL_MS);
    expect(screen.getByTestId(testids.loadError)).toHaveTextContent("Try later.");
    expect(screen.getAllByTestId(testids.liveMatch)).toHaveLength(3);
    await advance(LIVE_POLL_MS);
    expect(fake.sent("GET", LIVE_URL)).toHaveLength(3);
    expect(onRefused).not.toHaveBeenCalled();
  });
});
