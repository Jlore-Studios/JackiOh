// R6080000: the Players section sends a search on submit alone, lists what the server found, and lists
// the chosen account's matches; every request comes from a dev's own submit or click.

import { render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { adminApi } from "./api.ts";
import { AuthLossProvider } from "./authLoss.ts";
import { Players } from "./Players.tsx";
import { REPLAY_PAGE } from "./test/canned.ts";
import { fakeFetch, type Route } from "./test/fakes.ts";
import { testids } from "./testids.ts";
import { USERNAME_MIN_LENGTH } from "./wire.ts";
import type { AdminPlayer, AdminPlayerMatch } from "./types.ts";

const AT = 1_760_000_000_000;
const GLICKO = { rating: 1234.5, deviation: 80, volatility: 0.06 };

function player(profileId: string, username: string, banned = false): AdminPlayer {
  return {
    profileId,
    username,
    createdAt: AT,
    lastSeenAt: null,
    rating: { constructed: GLICKO, random: { ...GLICKO, rating: 1000 } },
    banned,
  };
}

function match(matchId: string, logKept = true): AdminPlayerMatch {
  return {
    matchId,
    mode: "bo1",
    opponent: { profileId: "p-bot", username: "Botty", kind: "bot" },
    result: "win",
    endedAt: AT,
    turns: 9,
    logKept,
  };
}

const MAX = player("p-max", "Max");
const MAXINE = player("p-maxine", "Maxine", true);
const CURSOR = `${String(AT)}_m-2`;

function open(routes: Record<string, Route>, initialName?: string) {
  const fake = fakeFetch(routes);
  const user = userEvent.setup();
  render(<Players api={adminApi(() => Promise.resolve("dev-token"))} initialName={initialName} />);
  return { fake, user };
}

async function search(user: ReturnType<typeof userEvent.setup>, text: string): Promise<void> {
  const input = screen.getByTestId(testids.playersName);
  await user.clear(input);
  await user.type(input, text);
  await user.click(screen.getByTestId(testids.playersSearch));
}

describe("Players", () => {
  it("a submitted name lists the accounts and choosing one lists its matches", async () => {
    const { fake, user } = open({
      "GET /api/admin/players?name=max": { body: { players: [MAX, MAXINE], more: true } },
      "GET /api/admin/players/p-maxine/matches": {
        body: { matches: [match("m-1"), match("m-2", false)], nextBefore: null },
      },
    });
    await search(user, "max");
    const rows = await screen.findAllByTestId(testids.playerRow);
    expect(rows.map((row) => row.getAttribute("data-profile-id"))).toEqual(["p-max", "p-maxine"]);
    expect(rows.map((row) => row.getAttribute("data-banned"))).toEqual(["false", "true"]);
    expect(rows[0]).toHaveTextContent("1234.5");
    expect(rows[0]).toHaveTextContent("Never");
    expect(screen.getByTestId(testids.playersMore)).toBeInTheDocument();
    expect(screen.queryByTestId(testids.playerMatches)).toBeNull();

    const maxine = rows[1];
    if (maxine === undefined) throw new Error("Maxine's row");
    await user.click(within(maxine).getByTestId(testids.playerChoose));
    const matches = await screen.findAllByTestId(testids.playerMatchRow);
    expect(matches.map((row) => row.getAttribute("data-match-id"))).toEqual(["m-1", "m-2"]);
    expect(matches.map((row) => row.getAttribute("data-log-kept"))).toEqual(["true", "false"]);
    expect(matches[0]).toHaveTextContent("m-1");
    expect(matches[0]).toHaveTextContent("Botty (bot)");
    expect(matches[1]).toHaveTextContent("Purged");
    expect(screen.queryByTestId(testids.playerMatchesOlder)).toBeNull();
    expect(fake.calls.map((call) => call.url)).toEqual([
      "/api/admin/players?name=max",
      "/api/admin/players/p-maxine/matches",
    ]);
    for (const call of fake.calls) expect(call.headers["authorization"]).toBe("Bearer dev-token");
  });

  it("typing alone sends nothing", async () => {
    const { fake, user } = open({});
    await user.type(screen.getByTestId(testids.playersName), "maxine");
    expect(fake.calls).toEqual([]);
    expect(screen.queryByTestId(testids.playerRow)).toBeNull();
  });

  it("a name handed in (a Live seat's link) fills the box and sends nothing until submitted", async () => {
    const { fake, user } = open({ "GET /api/admin/players?name=Ada%233": { body: { players: [MAX], more: false } } }, "Ada#3");
    expect(screen.getByTestId(testids.playersName)).toHaveValue("Ada#3");
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(fake.calls).toEqual([]);
    await user.click(screen.getByTestId(testids.playersSearch));
    await screen.findAllByTestId(testids.playerRow);
    expect(fake.calls.map((call) => call.url)).toEqual(["/api/admin/players?name=Ada%233"]);
  });

  it("Enter in the box submits the search", async () => {
    const { fake, user } = open({ "GET /api/admin/players?name=Max%232": { body: { players: [MAX], more: false } } });
    await user.type(screen.getByTestId(testids.playersName), "Max#2{Enter}");
    await screen.findAllByTestId(testids.playerRow);
    expect(fake.calls).toHaveLength(1);
    expect(screen.queryByTestId(testids.playersMore)).toBeNull();
  });

  it("Search stays disabled for an empty or one-character base and sends nothing", async () => {
    const hint = `Type at least ${USERNAME_MIN_LENGTH} characters of the username.`;
    const { fake, user } = open({});
    expect(screen.getByTestId(testids.playersSearch)).toBeDisabled();
    expect(screen.getByText(hint)).toBeInTheDocument();
    await user.click(screen.getByTestId(testids.playersSearch));
    await user.type(screen.getByTestId(testids.playersName), "m{Enter}");
    expect(screen.getByTestId(testids.playersSearch)).toBeDisabled();
    expect(screen.getByText(hint)).toBeInTheDocument();
    expect(fake.calls).toEqual([]);
    expect(screen.queryByTestId(testids.playerRow)).toBeNull();
  });

  it("a two-character base enables Search and sends one lookup", async () => {
    const { fake, user } = open({
      "GET /api/admin/players?name=ma": { body: { players: [], more: false } },
    });
    await search(user, "ma");
    expect(screen.getByTestId(testids.playersSearch)).toBeEnabled();
    expect(screen.queryByText(`Type at least ${USERNAME_MIN_LENGTH} characters of the username.`)).toBeNull();
    expect(fake.sent("GET", "/api/admin/players?name=ma")).toHaveLength(1);
  });

  it("shows the server's refusal word for word", async () => {
    const message = "After # comes the tag, a whole number from 1: Max#2.";
    const { user } = open({
      "GET /api/admin/players?name=Max%23": { status: 400, body: { error: { code: "bad_request", message } } },
    });
    await search(user, "Max#");
    expect(await screen.findByTestId(testids.playersError)).toHaveTextContent(message);
    expect(screen.getByTestId(testids.playersError).textContent).toBe(message);
    expect(screen.queryByTestId(testids.playerRow)).toBeNull();
  });

  it.each([404, 429, 500])("#8777 a %i stays error text on the tab", async (status) => {
    const refused = { status, body: { error: { code: "refused", message: "Not now." } } };
    const searched = { body: { players: [MAX], more: false } };
    const listed = { body: { matches: [match("m-1")], nextBefore: CURSOR } };
    const fake = fakeFetch({ "GET /api/admin/players?name=max": refused });
    const onRefused = vi.fn();
    const user = userEvent.setup();
    render(
      <AuthLossProvider value={onRefused}>
        <Players api={adminApi(() => Promise.resolve("dev-token"))} />
      </AuthLossProvider>,
    );
    await search(user, "max");
    expect(await screen.findByTestId(testids.playersError)).toHaveTextContent("Not now.");

    fake.routes["GET /api/admin/players?name=max"] = searched;
    fake.routes["GET /api/admin/players/p-max/matches"] = refused;
    await search(user, "max");
    await user.click(await screen.findByTestId(testids.playerChoose));
    expect(await screen.findByTestId(testids.playersError)).toHaveTextContent("Not now.");

    fake.routes["GET /api/admin/players/p-max/matches"] = listed;
    fake.routes[`GET /api/admin/players/p-max/matches?before=${CURSOR}`] = refused;
    await user.click(screen.getByTestId(testids.playerChoose));
    await waitFor(() => {
      expect(screen.queryByTestId(testids.playersError)).toBeNull();
    });
    await user.click(screen.getByTestId(testids.playerMatchesOlder));
    expect(await screen.findByTestId(testids.playersError)).toHaveTextContent("Not now.");
    expect(onRefused).not.toHaveBeenCalled();
  });

  it("Older appends the next page, then hides", async () => {
    const { fake, user } = open({
      "GET /api/admin/players?name=max": { body: { players: [MAX], more: false } },
      "GET /api/admin/players/p-max/matches": { body: { matches: [match("m-1"), match("m-2")], nextBefore: CURSOR } },
      [`GET /api/admin/players/p-max/matches?before=${CURSOR}`]: {
        body: { matches: [match("m-3")], nextBefore: null },
      },
    });
    await search(user, "max");
    await user.click(await screen.findByTestId(testids.playerChoose));
    await screen.findAllByTestId(testids.playerMatchRow);
    await user.click(screen.getByTestId(testids.playerMatchesOlder));
    await waitFor(() => {
      expect(screen.getAllByTestId(testids.playerMatchRow)).toHaveLength(3);
    });
    expect(screen.getAllByTestId(testids.playerMatchRow).map((row) => row.getAttribute("data-match-id"))).toEqual([
      "m-1",
      "m-2",
      "m-3",
    ]);
    expect(screen.queryByTestId(testids.playerMatchesOlder)).toBeNull();
    expect(fake.sent("GET", `/api/admin/players/p-max/matches?before=${CURSOR}`)).toHaveLength(1);
  });

  it("a newer search drops an older answer", async () => {
    let answerFirst: (() => void) | undefined;
    const { user } = open({
      "GET /api/admin/players?name=max": () =>
        new Promise((resolve) => {
          answerFirst = () => {
            resolve({ body: { players: [MAX], more: false } });
          };
        }),
      "GET /api/admin/players?name=maxi": { body: { players: [MAXINE], more: false } },
    });
    await search(user, "max");
    await search(user, "maxi");
    await waitFor(() => {
      expect(screen.getAllByTestId(testids.playerRow).map((row) => row.getAttribute("data-profile-id"))).toEqual([
        "p-maxine",
      ]);
    });
    if (answerFirst === undefined) throw new Error("the first search was sent");
    answerFirst();
    // Give the late answer its turn, then the newer one still stands.
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(screen.getAllByTestId(testids.playerRow).map((row) => row.getAttribute("data-profile-id"))).toEqual([
      "p-maxine",
    ]);
  });

  it("R6080000 a kept match shows Open and a purged one none", async () => {
    const { fake, user } = open({
      "GET /api/admin/players?name=max": { body: { players: [MAX], more: false } },
      "GET /api/admin/players/p-max/matches": { body: { matches: [match("m-1"), match("m-2", false)], nextBefore: null } },
    });
    await search(user, "max");
    await user.click(await screen.findByTestId(testids.playerChoose));
    const rows = await screen.findAllByTestId(testids.playerMatchRow);
    const [kept, purged] = rows;
    if (kept === undefined || purged === undefined) throw new Error("both rows");
    expect(within(kept).getByTestId(testids.playerMatchOpen)).toBeInTheDocument();
    expect(within(purged).queryByTestId(testids.playerMatchOpen)).toBeNull();
    expect(screen.getAllByTestId(testids.playerMatchOpen)).toHaveLength(1);
    expect(fake.calls.filter((call) => call.url.includes("/replays/"))).toHaveLength(0);
  });

  it("R6024000 Open shows the match's replay in place of the list", async () => {
    const replay = "/api/admin/replays/m-1?seat=p1&from=0";
    const { fake, user } = open({
      "GET /api/admin/players?name=max": { body: { players: [MAX], more: false } },
      "GET /api/admin/players/p-max/matches": { body: { matches: [match("m-1")], nextBefore: null } },
      [`GET ${replay}`]: { body: REPLAY_PAGE },
    });
    await search(user, "max");
    await user.click(await screen.findByTestId(testids.playerChoose));
    await user.click(await screen.findByTestId(testids.playerMatchOpen));
    const game = await screen.findByTestId(testids.game);
    expect(game).toHaveAttribute("data-kind", "replay");
    expect(game).toHaveAttribute("data-match-id", "m-1");
    expect(fake.sent("GET", replay)).toHaveLength(1);
    expect(screen.queryByTestId(testids.playerMatches)).toBeNull();
    expect(screen.queryByTestId(testids.playerMatchRow)).toBeNull();
  });

  it("R6080000 Back returns to the list with its pages and cursor and reads nothing", async () => {
    const { fake, user } = open({
      "GET /api/admin/players?name=max": { body: { players: [MAX], more: false } },
      "GET /api/admin/players/p-max/matches": { body: { matches: [match("m-1"), match("m-2")], nextBefore: CURSOR } },
      [`GET /api/admin/players/p-max/matches?before=${CURSOR}`]: {
        body: { matches: [match("m-3")], nextBefore: CURSOR },
      },
      "GET /api/admin/replays/m-3?seat=p1&from=0": { body: REPLAY_PAGE },
    });
    await search(user, "max");
    await user.click(await screen.findByTestId(testids.playerChoose));
    await screen.findAllByTestId(testids.playerMatchRow);
    await user.click(screen.getByTestId(testids.playerMatchesOlder));
    await waitFor(() => {
      expect(screen.getAllByTestId(testids.playerMatchRow)).toHaveLength(3);
    });
    const third = screen.getAllByTestId(testids.playerMatchRow)[2];
    if (third === undefined) throw new Error("the third row");
    await user.click(within(third).getByTestId(testids.playerMatchOpen));
    expect(await screen.findByTestId(testids.game)).toHaveAttribute("data-match-id", "m-3");
    const players = fake.calls.filter((call) => call.url.includes("/api/admin/players")).length;
    await user.click(screen.getByTestId(testids.gameBack));
    expect(screen.queryByTestId(testids.game)).toBeNull();
    expect(screen.getAllByTestId(testids.playerMatchRow).map((row) => row.getAttribute("data-match-id"))).toEqual([
      "m-1",
      "m-2",
      "m-3",
    ]);
    expect(screen.getByTestId(testids.playerMatchesOlder)).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Max's matches" })).toBeInTheDocument();
    expect(fake.calls.filter((call) => call.url.includes("/api/admin/players"))).toHaveLength(players);
    expect(fake.sent("GET", "/api/admin/players/p-max/matches")).toHaveLength(1);
    expect(fake.sent("GET", `/api/admin/players/p-max/matches?before=${CURSOR}`)).toHaveLength(1);
  });
});
