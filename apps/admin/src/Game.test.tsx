// R6024000: an opened game, live and replayed.

import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { adminApi } from "./api.ts";
import { AuthLossProvider } from "./authLoss.ts";
import { GAME_POLL_MS, Game, LIVE_UNREAD, WAITING_TEXT, settleLive, type Opened } from "./Game.tsx";
import { DUOS_LIVE_GAME, DUOS_REPLAY_PAGE, LIVE_GAME, REPLAY_PAGE, duosView, seatView } from "./test/canned.ts";
import { fakeFetch, type Route } from "./test/fakes.ts";
import { testids } from "./testids.ts";
import type { DuosSeat } from "./types.ts";

const P1 = "/api/admin/matches/m-1?seat=p1";
const P2 = "/api/admin/matches/m-1?seat=p2";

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

async function show(opened: Opened, routes: Record<string, Route>) {
  const fake = fakeFetch(routes);
  const back = vi.fn();
  render(<Game api={adminApi(() => Promise.resolve("dev-token"))} opened={opened} back={back} />);
  await advance(0);
  return { fake, back };
}

const LIVE: Opened = { kind: "live", matchId: "m-1", names: ["Ada#3", "Bo#7"] };

describe("Game", () => {
  it("R6024000 switching seat reads ?seat=p2 at once", async () => {
    const { fake } = await show(LIVE, {
      [`GET ${P1}`]: { body: LIVE_GAME },
      [`GET ${P2}`]: { body: { ...LIVE_GAME, seat: "p2", view: seatView("p2", 4) } },
    });
    expect(screen.getByTestId(testids.gameSeat("p1"))).toHaveAttribute("aria-pressed", "true");
    fireEvent.click(screen.getByTestId(testids.gameSeat("p2")));
    await advance(0);
    expect(fake.sent("GET", P2)).toHaveLength(1);
    expect(screen.getByTestId(testids.gameSeat("p2"))).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByTestId(testids.gameView)).toHaveAttribute("data-viewer", "p2");
    await advance(GAME_POLL_MS);
    expect(fake.sent("GET", P1)).toHaveLength(1);
    expect(fake.sent("GET", P2)).toHaveLength(2);
  });

  it("R7676000 a duos seat switch reads the duos live route", async () => {
    const a1 = "/api/admin/duos/matches/m-2?seat=a1";
    const a2 = "/api/admin/duos/matches/m-2?seat=a2";
    const { fake } = await show(
      { kind: "live", matchId: "m-2", names: ["Bea#4", "", "AI"], seats: ["a1", "a2"] },
      {
        [`GET ${a1}`]: { body: DUOS_LIVE_GAME },
        [`GET ${a2}`]: { body: { ...DUOS_LIVE_GAME, seat: "a2", view: duosView("a2", 2) } },
      },
    );
    expect(screen.getByTestId(testids.gameSeat("a1"))).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByTestId(testids.gameSeat("a1"))).toHaveTextContent("A1: Bea#4");
    expect(screen.getByTestId(testids.gameSeat("a2"))).toHaveTextContent("A2");
    expect(screen.getByTestId(testids.gameView)).toHaveAttribute("data-viewer", "a1");
    fireEvent.click(screen.getByTestId(testids.gameSeat("a2")));
    await advance(0);
    expect(fake.sent("GET", a2)).toHaveLength(1);
    expect(screen.getByTestId(testids.gameSeat("a2"))).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByTestId(testids.gameView)).toHaveAttribute("data-viewer", "a2");
    expect(screen.getByTestId(testids.gameBehind)).toHaveTextContent("6 s behind");
    await advance(GAME_POLL_MS);
    expect(fake.sent("GET", a1)).toHaveLength(1);
    expect(fake.sent("GET", a2)).toHaveLength(2);
  });

  it("R7676001 a finished duos id falls back to the duos replay", async () => {
    const one = "/api/admin/replays/m-2?seat=p1&from=0";
    const two = "/api/admin/duos/replays/m-2?seat=a1&from=0";
    const { fake } = await show(
      { kind: "replay", matchId: "m-2", names: [] },
      {
        [`GET ${one}`]: { status: 404, body: { error: { code: "not_found", message: "no such replay" } } },
        [`GET ${two}`]: { body: DUOS_REPLAY_PAGE },
      },
    );
    await advance(0);
    expect(fake.sent("GET", one)).toHaveLength(1);
    expect(fake.sent("GET", two)).toHaveLength(2);
    expect(screen.queryByTestId(testids.gameSeat("p1"))).toBeNull();
    expect(screen.getByTestId(testids.gameSeat("a1"))).toHaveAttribute("aria-pressed", "true");
    expect(screen.getAllByTestId(testids.gameStep).map((step) => step.dataset["step"])).toEqual(["0", "1"]);
    expect(screen.getByText("Step 0, round 0")).toBeInTheDocument();
    const views = screen.getAllByTestId(testids.gameView);
    expect(views).toHaveLength(2);
    expect(views[0]).toHaveAttribute("data-viewer", "a1");
  });

  describe("R7676001 the seats a finished co-op id offers", () => {
    const one = "/api/admin/replays/m-2?seat=p1&from=0";
    const read = (seat: DuosSeat): string => `/api/admin/duos/replays/m-2?seat=${seat}&from=0`;
    const notFound: Route = { status: 404, body: { error: { code: "not_found", message: "no such replay" } } };
    const offered = (): string[] =>
      within(screen.getByRole("group", { name: "Seat" }))
        .getAllByRole("button")
        .map((button) => button.textContent);

    it("R7676001 a finished 2v2 offers all four seats, and B1 reads seat=b1", async () => {
      const seats = ["a1", "a2", "b1", "b2"] as const;
      const { fake } = await show(
        { kind: "replay", matchId: "m-2", names: [] },
        {
          [`GET ${one}`]: notFound,
          [`GET ${read("a1")}`]: { body: { ...DUOS_REPLAY_PAGE, seats } },
          [`GET ${read("b1")}`]: {
            body: { ...DUOS_REPLAY_PAGE, seat: "b1", seats, steps: [{ step: 0, turn: 0, view: duosView("b1", 0) }] },
          },
        },
      );
      await advance(0);
      expect(offered()).toEqual(["A1", "A2", "B1", "B2"]);
      expect(screen.getByTestId(testids.gameSeat("a1"))).toHaveAttribute("aria-pressed", "true");
      fireEvent.click(screen.getByTestId(testids.gameSeat("b1")));
      await advance(0);
      expect(fake.sent("GET", read("b1"))).toHaveLength(1);
      expect(screen.getByTestId(testids.gameSeat("b1"))).toHaveAttribute("aria-pressed", "true");
      expect(screen.getByTestId(testids.gameView)).toHaveAttribute("data-viewer", "b1");
      expect(offered()).toEqual(["A1", "A2", "B1", "B2"]);
    });

    it("R7676001 a finished game against the AI team offers two seats", async () => {
      await show(
        { kind: "replay", matchId: "m-2", names: [] },
        { [`GET ${one}`]: notFound, [`GET ${read("a1")}`]: { body: DUOS_REPLAY_PAGE } },
      );
      await advance(0);
      expect(offered()).toEqual(["A1", "A2"]);
    });

    it("R7676001 an answer without seats falls back to a1 and a2", async () => {
      const { seats: _seats, ...older } = DUOS_REPLAY_PAGE;
      await show(
        { kind: "replay", matchId: "m-2", names: [] },
        { [`GET ${one}`]: notFound, [`GET ${read("a1")}`]: { body: older } },
      );
      await advance(0);
      expect(offered()).toEqual(["A1", "A2"]);
    });
  });

  it("R7676001 a duos replay read that fails after the 1v1 404 shows its own message and keeps the 1v1 seats", async () => {
    const one = "/api/admin/replays/m-2?seat=p1&from=0";
    const two = "/api/admin/duos/replays/m-2?seat=a1&from=0";
    const { fake } = await show(
      { kind: "replay", matchId: "m-2", names: [] },
      {
        [`GET ${one}`]: { status: 404, body: { error: { code: "not_found", message: "no such replay" } } },
        [`GET ${two}`]: { status: 410, body: { error: { code: "gone", message: "this replay has expired" } } },
      },
    );
    await advance(0);
    expect(fake.sent("GET", two)).toHaveLength(1);
    expect(screen.getByTestId(testids.loadError)).toHaveTextContent("this replay has expired");
    expect(screen.getByTestId(testids.gameSeat("p1"))).toHaveAttribute("aria-pressed", "true");
    expect(screen.queryByTestId(testids.gameSeat("a1"))).toBeNull();
  });

  it("R7676001 a non-404 refusal from the 1v1 replay read surfaces without the duos read", async () => {
    const one = "/api/admin/replays/m-2?seat=p1&from=0";
    const two = "/api/admin/duos/replays/m-2?seat=a1&from=0";
    const { fake } = await show(
      { kind: "replay", matchId: "m-2", names: [] },
      {
        [`GET ${one}`]: { status: 409, body: { error: { code: "conflict", message: "this match has not finished" } } },
        [`GET ${two}`]: { body: DUOS_REPLAY_PAGE },
      },
    );
    await advance(0);
    expect(screen.getByTestId(testids.loadError)).toHaveTextContent("this match has not finished");
    expect(fake.sent("GET", two)).toHaveLength(0);
  });

  it("R6024000 the poll stops on a view with a result, and offers the replay", async () => {
    const { fake } = await show(LIVE, {
      [`GET ${P1}`]: { body: { ...LIVE_GAME, finished: true, view: seatView("p1", 9, { winner: "p1" }) } },
      "GET /api/admin/replays/m-1?seat=p1&from=0": { body: { ...REPLAY_PAGE, matchId: "m-1" } },
    });
    expect(screen.getByTestId(testids.gameView)).toHaveTextContent('{"winner":"p1"}');
    expect(screen.queryByTestId(testids.gameAgain)).toBeNull();
    await advance(GAME_POLL_MS * 5);
    expect(fake.sent("GET", P1)).toHaveLength(1);
    fireEvent.click(screen.getByTestId(testids.gameOpenReplay));
    await advance(0);
    expect(screen.getByTestId(testids.game)).toHaveAttribute("data-kind", "replay");
  });

  it("R6024000 a 404 shows the server's message, stops and offers the replay", async () => {
    const { fake } = await show(LIVE, {
      [`GET ${P1}`]: { status: 404, body: { error: { code: "not_found", message: "This game is no longer held." } } },
    });
    expect(screen.getByTestId(testids.gameMissing)).toHaveTextContent("This game is no longer held.");
    expect(screen.getByTestId(testids.gameAgain)).toBeInTheDocument();
    expect(screen.getByTestId(testids.gameOpenReplay)).toBeInTheDocument();
    await advance(GAME_POLL_MS * 5);
    expect(fake.sent("GET", P1)).toHaveLength(1);
  });

  it("R6024000 Check again re-reads after a 404, and a 200 shows the game and clears the notice", async () => {
    const { fake } = await show(LIVE, {
      [`GET ${P1}`]: { status: 404, body: { error: { code: "not_found", message: "This game is no longer held." } } },
    });
    expect(screen.getByTestId(testids.gameMissing)).toBeInTheDocument();
    fake.routes[`GET ${P1}`] = { body: LIVE_GAME };
    fireEvent.click(screen.getByTestId(testids.gameAgain));
    await advance(0);
    expect(screen.getByTestId(testids.gameView)).toBeInTheDocument();
    expect(screen.queryByTestId(testids.gameMissing)).toBeNull();
    expect(screen.queryByTestId(testids.gameAgain)).toBeNull();
    expect(fake.sent("GET", P1)).toHaveLength(2);
    await advance(GAME_POLL_MS);
    expect(fake.sent("GET", P1)).toHaveLength(3);
  });

  it("R6024000 a good read then a 404 shows the missing notice with no stale view", async () => {
    const { fake } = await show(LIVE, { [`GET ${P1}`]: { body: LIVE_GAME } });
    expect(screen.getByTestId(testids.gameView)).toBeInTheDocument();
    fake.routes[`GET ${P1}`] = {
      status: 404,
      body: { error: { code: "not_found", message: "This game is no longer held." } },
    };
    await advance(GAME_POLL_MS);
    expect(screen.getByTestId(testids.gameMissing)).toHaveTextContent("This game is no longer held.");
    expect(screen.getByTestId(testids.gameAgain)).toBeInTheDocument();
    expect(screen.queryByTestId(testids.gameView)).toBeNull();
    expect(screen.queryByTestId(testids.gameBehind)).toBeNull();
    expect(fake.sent("GET", P1)).toHaveLength(2);
    await advance(GAME_POLL_MS * 5);
    expect(fake.sent("GET", P1)).toHaveLength(2);
  });

  it("R6024000 a 404 then a good read leaves the view alone, with no missing notice", () => {
    const missing = settleLive(LIVE_UNREAD, { kind: "missing", message: "This game is no longer held." });
    expect(missing).toEqual({ answer: null, error: null, missing: "This game is no longer held." });
    expect(settleLive(missing, { kind: "game", game: LIVE_GAME })).toEqual({
      answer: LIVE_GAME,
      error: null,
      missing: null,
    });
  });

  it("R6024000 a failure keeps the last good view, and a 404 after an error clears the error", () => {
    const good = settleLive(LIVE_UNREAD, { kind: "game", game: LIVE_GAME });
    const failed = settleLive(good, { kind: "failed", message: "The database is away." });
    expect(failed).toEqual({ answer: LIVE_GAME, error: "The database is away.", missing: null });
    expect(settleLive(failed, { kind: "missing", message: "Gone." })).toEqual({
      answer: null,
      error: null,
      missing: "Gone.",
    });
  });

  it("R6024000 a 500 after a good read keeps the view and shows the error", async () => {
    const { fake } = await show(LIVE, { [`GET ${P1}`]: { body: LIVE_GAME } });
    fake.routes[`GET ${P1}`] = { status: 500, body: { error: { code: "internal", message: "The database is away." } } };
    await advance(GAME_POLL_MS);
    expect(screen.getByTestId(testids.loadError)).toHaveTextContent("The database is away.");
    expect(screen.getByTestId(testids.gameView)).toBeInTheDocument();
    expect(screen.queryByTestId(testids.gameMissing)).toBeNull();
  });

  it("R6024000 a second 404 after Check again shows the notice and the button again", async () => {
    const { fake } = await show(LIVE, {
      [`GET ${P1}`]: { status: 404, body: { error: { code: "not_found", message: "This game is no longer held." } } },
    });
    expect(screen.getByTestId(testids.gameAgain)).toBeInTheDocument();
    fireEvent.click(screen.getByTestId(testids.gameAgain));
    await advance(0);
    expect(screen.getByTestId(testids.gameMissing)).toHaveTextContent("This game is no longer held.");
    expect(screen.getByTestId(testids.gameAgain)).toBeInTheDocument();
    expect(fake.sent("GET", P1)).toHaveLength(2);
    await advance(GAME_POLL_MS * 5);
    expect(fake.sent("GET", P1)).toHaveLength(2);
  });

  it("R6024000 a null view shows the waiting text and keeps polling", async () => {
    const { fake } = await show(LIVE, { [`GET ${P1}`]: { body: { ...LIVE_GAME, behindMs: null, view: null } } });
    expect(screen.getByTestId(testids.gameWaiting)).toHaveTextContent(WAITING_TEXT);
    expect(WAITING_TEXT).toContain("5 s late");
    await advance(GAME_POLL_MS);
    expect(fake.sent("GET", P1)).toHaveLength(2);
  });

  it("R6024000 Next asks for the following from, Previous the one before, and a seat switch starts over", async () => {
    const first = "/api/admin/replays/m-3?seat=p1&from=0";
    const second = "/api/admin/replays/m-3?seat=p1&from=2";
    const { fake } = await show(
      { kind: "replay", matchId: "m-3", names: [] },
      {
        [`GET ${first}`]: { body: REPLAY_PAGE },
        [`GET ${second}`]: { body: { ...REPLAY_PAGE, from: 2, steps: [{ step: 2, turn: 2, view: seatView("p1", 2) }] } },
        "GET /api/admin/replays/m-3?seat=p2&from=0": { body: REPLAY_PAGE },
      },
    );
    expect(screen.getByTestId(testids.gameSeat("p1"))).toHaveTextContent("P1");
    expect(screen.getByTestId(testids.gamePrevious)).toBeDisabled();
    fireEvent.click(screen.getByTestId(testids.gameNext));
    await advance(0);
    expect(fake.sent("GET", second)).toHaveLength(1);
    expect(screen.getAllByTestId(testids.gameStep).map((step) => step.dataset["step"])).toEqual(["2"]);
    fireEvent.click(screen.getByTestId(testids.gamePrevious));
    await advance(0);
    expect(fake.sent("GET", first)).toHaveLength(2);
    fireEvent.click(screen.getByTestId(testids.gameSeat("p2")));
    await advance(0);
    expect(fake.sent("GET", "/api/admin/replays/m-3?seat=p2&from=0")).toHaveLength(1);
  });

  it("R6024000 Next is off while its page is out or failed, so a second press never stacks the same start and Previous takes one press", async () => {
    const first = "/api/admin/replays/m-3?seat=p1&from=0";
    const second = "/api/admin/replays/m-3?seat=p1&from=2";
    const { fake } = await show(
      { kind: "replay", matchId: "m-3", names: [] },
      {
        [`GET ${first}`]: { body: REPLAY_PAGE },
        [`GET ${second}`]: { status: 500, body: { error: { code: "internal", message: "The database is away." } } },
      },
    );
    fireEvent.click(screen.getByTestId(testids.gameNext));
    await advance(0);
    expect(fake.sent("GET", second)).toHaveLength(1);
    expect(screen.getByTestId(testids.loadError)).toHaveTextContent("The database is away.");
    // The first page stays on screen under the error; Check again, not Next, re-reads the failed start.
    expect(screen.getAllByTestId(testids.gameStep).map((step) => step.dataset["step"])).toEqual(["0", "1"]);
    expect(screen.getByTestId(testids.gameNext)).toBeDisabled();
    fireEvent.click(screen.getByTestId(testids.gameNext));
    await advance(0);
    expect(fake.sent("GET", second)).toHaveLength(1);

    fireEvent.click(screen.getByTestId(testids.gamePrevious));
    await advance(0);
    expect(fake.sent("GET", first), "one press of Previous reads the page before").toHaveLength(2);
    expect(screen.getByTestId(testids.gamePrevious)).toBeDisabled();
    expect(screen.getByTestId(testids.gameNext)).toBeEnabled();
  });

  it("R6024000 the last page offers no Next, and a page answering after a seat switch is not shown", async () => {
    let answer!: (reply: { body: unknown }) => void;
    const late = new Promise<{ body: unknown }>((resolve) => {
      answer = resolve;
    });
    await show(
      { kind: "replay", matchId: "m-3", names: [] },
      {
        "GET /api/admin/replays/m-3?seat=p1&from=0": () => late,
        "GET /api/admin/replays/m-3?seat=p2&from=0": { body: { ...REPLAY_PAGE, total: 2 } },
      },
    );
    fireEvent.click(screen.getByTestId(testids.gameSeat("p2")));
    await advance(0);
    expect(screen.getByTestId(testids.gameNext), "steps 0 and 1 of 2: nothing follows").toBeDisabled();
    answer({ body: { ...REPLAY_PAGE, steps: [{ step: 0, turn: 9, view: seatView("p1", 9) }] } });
    await advance(0);
    expect(screen.getAllByTestId(testids.gameStep).map((step) => step.dataset["step"])).toEqual(["0", "1"]);
    expect(screen.getByText("Steps 0 to 1 of 2")).toBeInTheDocument();
  });

  it("R6024000 a replay's refusal is shown word for word", async () => {
    await show(
      { kind: "replay", matchId: "m-1", names: [] },
      {
        "GET /api/admin/replays/m-1?seat=p1&from=0": {
          status: 409,
          body: { error: { code: "conflict", message: "this match has not finished" } },
        },
      },
    );
    expect(screen.getByTestId(testids.loadError)).toHaveTextContent("this match has not finished");
  });

  describe("replay Check again", () => {
    const FIRST = "/api/admin/replays/m-1?seat=p1&from=0";
    const REFUSAL = {
      status: 409,
      body: { error: { code: "conflict", message: "this match has not finished" } },
    };
    const REPLAY: Opened = { kind: "replay", matchId: "m-1", names: [] };

    it("R6024000 a failed first-page replay read shows the message with Previous and Next disabled plus the retry control", async () => {
      await show(REPLAY, { [`GET ${FIRST}`]: REFUSAL });
      expect(screen.getByTestId(testids.loadError)).toHaveTextContent("this match has not finished");
      expect(screen.getByTestId(testids.gamePrevious)).toBeDisabled();
      expect(screen.getByTestId(testids.gameNext)).toBeDisabled();
      expect(screen.getByTestId(testids.gameReplayAgain)).toBeEnabled();
    });

    it("R6024000 Check again re-issues the same replay read and a 200 renders the page and clears both", async () => {
      const { fake } = await show(REPLAY, { [`GET ${FIRST}`]: REFUSAL });
      fake.routes[`GET ${FIRST}`] = { body: { ...REPLAY_PAGE, matchId: "m-1" } };
      fireEvent.click(screen.getByTestId(testids.gameReplayAgain));
      await advance(0);
      expect(fake.sent("GET", FIRST)).toHaveLength(2);
      expect(screen.getAllByTestId(testids.gameStep).length).toBeGreaterThan(0);
      expect(screen.queryByTestId(testids.loadError)).toBeNull();
      expect(screen.queryByTestId(testids.gameReplayAgain)).toBeNull();
      expect(screen.getByTestId(testids.gamePrevious)).toBeDisabled();
    });

    it("R6024000 a second failed replay read keeps the message and the control", async () => {
      const { fake } = await show(REPLAY, { [`GET ${FIRST}`]: REFUSAL });
      fireEvent.click(screen.getByTestId(testids.gameReplayAgain));
      await advance(0);
      expect(fake.sent("GET", FIRST)).toHaveLength(2);
      expect(screen.getByTestId(testids.loadError)).toHaveTextContent("this match has not finished");
      expect(screen.getByTestId(testids.gameReplayAgain)).toBeEnabled();
      expect(screen.queryByTestId(testids.gameStep)).toBeNull();
    });
  });

  it("R6024000 Back calls back", async () => {
    const { back } = await show(LIVE, { [`GET ${P1}`]: { body: LIVE_GAME } });
    fireEvent.click(screen.getByTestId(testids.gameBack));
    expect(back).toHaveBeenCalledTimes(1);
  });
});

describe("#7014 a refused read under the dashboard", () => {
  const answer = (status: number, message: string): Route => ({
    status,
    body: { error: { code: status === 401 ? "unauthorized" : status === 403 ? "forbidden" : "not_found", message } },
  });

  const SEATED = "You hold a seat in this match: open it from your own seat, not the dashboard.";

  async function showUnder(opened: Opened, routes: Record<string, Route>) {
    const fake = fakeFetch(routes);
    const onRefused = vi.fn();
    render(
      <AuthLossProvider value={onRefused}>
        <Game api={adminApi(() => Promise.resolve("dev-token"))} opened={opened} back={vi.fn()} />
      </AuthLossProvider>,
    );
    await advance(0);
    return { fake, onRefused };
  }

  it("a 401 from the live game's poll goes to the dashboard once, and the poll stops", async () => {
    const { fake, onRefused } = await showUnder(LIVE, { [`GET ${P1}`]: answer(401, "Refused.") });
    expect(onRefused).toHaveBeenCalledTimes(1);
    expect(screen.queryByTestId(testids.loadError)).toBeNull();
    expect(screen.queryByTestId(testids.gameMissing)).toBeNull();
    await advance(GAME_POLL_MS * 5);
    expect(fake.sent("GET", P1)).toHaveLength(1);
    expect(onRefused).toHaveBeenCalledTimes(1);
  });

  it("a 404 stays the missing-game offer, not a refusal", async () => {
    const { onRefused } = await showUnder(LIVE, { [`GET ${P1}`]: answer(404, "No such game.") });
    expect(screen.getByTestId(testids.gameMissing)).toHaveTextContent("No such game.");
    expect(onRefused).not.toHaveBeenCalled();
  });

  it("a 401 from a replay page goes to the dashboard, not into error text", async () => {
    const { onRefused } = await showUnder(
      { kind: "replay", matchId: "m-1", names: [] },
      { "GET /api/admin/replays/m-1?seat=p1&from=0": answer(401, "Refused.") },
    );
    expect(onRefused).toHaveBeenCalledTimes(1);
    expect(screen.queryByTestId(testids.loadError)).toBeNull();
  });

  it("the seated 403 from the live game's poll stays error text and the poll continues", async () => {
    const { fake, onRefused } = await showUnder(LIVE, { [`GET ${P1}`]: answer(403, SEATED) });
    expect(screen.getByTestId(testids.loadError)).toHaveTextContent(SEATED);
    await advance(GAME_POLL_MS);
    expect(fake.sent("GET", P1)).toHaveLength(2);
    expect(onRefused).not.toHaveBeenCalled();
  });

  it("the seated 403 from a replay page stays error text", async () => {
    const { onRefused } = await showUnder(
      { kind: "replay", matchId: "m-1", names: [] },
      { "GET /api/admin/replays/m-1?seat=p1&from=0": answer(403, SEATED) },
    );
    expect(screen.getByTestId(testids.loadError)).toHaveTextContent(SEATED);
    expect(onRefused).not.toHaveBeenCalled();
  });

  it("a 500 from the live game's poll shows its text and keeps polling", async () => {
    const { fake, onRefused } = await showUnder(LIVE, { [`GET ${P1}`]: answer(500, "The database is away.") });
    expect(screen.getByTestId(testids.loadError)).toHaveTextContent("The database is away.");
    await advance(GAME_POLL_MS);
    expect(fake.sent("GET", P1)).toHaveLength(2);
    expect(onRefused).not.toHaveBeenCalled();
  });
});
