// #3727: the Daily screen: sections, time left (urgent under DAILY_URGENT_HOURS), "Your move (n)", the queue,
// a friend's challenge, the notification settings, a read again on dailyWaiting, and (R3840000) an end on the
// opponent's move shown on the slow read. R5659000: an accepted Decline or Accept tells the toast's listeners.

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";

import { DECK_SIZE } from "@jackioh/engine/config";

import { loadFailedTestid } from "../failed/LoadFailed.tsx";
import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { currentTitleFor } from "../net/head.ts";
import { paths } from "../net/navigate.ts";
import type { DailyGameSummary, DailyInvite, DailyList, DailySettings } from "../net/daily.ts";
import { clearReadCache } from "../net/readCache.ts";
import { expectLoadFailed } from "../test/failed.ts";
import { CHALLENGE_CHOICE_KEY, readChallengeChoice } from "../together/challengeChoice.ts";
import { resetVisibility, setVisibility } from "../test/setup.ts";
import { at, must, refusal, signIn, stubServer, type Call, type Reply } from "../test/stubServer.ts";
import { onNotificationGonePush, reloadSocial } from "../together/socialPoll.ts";
import { dailyConstants } from "../wasm/index.ts";
import { DAILY_REREAD_MS } from "./config.ts";
import DailyRoute from "./DailyRoute.tsx";
import { dailyKindTestid, dailyModeTestid, dailyPerMoveTestid, dailyTestid } from "./testids.ts";
import { flush } from "../test/flush.ts";

const SLOW = { timeout: 5_000 } as const;

const ME = { profileId: "me", username: "Me#1" };
const ANN = { profileId: "f-ann", username: "Ann#2" };
const BOB = { profileId: "f-bob", username: "Bob#3" };

function game(matchId: string, over: Partial<DailyGameSummary> = {}): DailyGameSummary {
  return {
    matchId,
    mode: "bo1",
    perMoveDays: 3,
    seat: "p1",
    opponent: ANN,
    portraits: { me: "vanilla", them: "gary" },
    turn: 4,
    life: { me: 30, them: 22 },
    hasMove: false,
    theirMove: true,
    deadline: null,
    over: false,
    result: null,
    endedAt: null,
    createdAt: Date.now() - 1000,
    ...over,
  };
}

function invite(id: string, over: Partial<DailyInvite> = {}): DailyInvite {
  const { MS_PER_DAY } = dailyConstants();
  return {
    id,
    kind: "challenge",
    from: BOB,
    to: ME,
    mode: "random",
    perMoveDays: 1,
    expiresAt: Date.now() + MS_PER_DAY,
    createdAt: Date.now() - 1000,
    ...over,
  };
}

/** One entry in each of four sections, the times left counted from now. */
function list(): DailyList {
  const { MS_PER_DAY, MS_PER_HOUR } = dailyConstants();
  const now = Date.now();
  return {
    games: [
      game("theirs", { deadline: now + 2 * MS_PER_DAY + MS_PER_HOUR / 2, opponent: BOB }),
      game("late", { hasMove: true, theirMove: false, deadline: now + MS_PER_DAY + 4 * MS_PER_HOUR + MS_PER_HOUR / 2 }),
      game("soon", { hasMove: true, theirMove: false, deadline: now + MS_PER_HOUR + MS_PER_HOUR / 2, opponent: BOB }),
      game("done", { over: true, result: { outcome: "loss", reason: "disconnect" }, endedAt: now - 1000 }),
    ],
    challenges: { incoming: [invite("ch-in")], outgoing: [] },
    seeks: [],
    waiting: 2,
  };
}

const SETTINGS: DailySettings = { emailOn: true, hasEmail: true, vapidPublicKey: null, pushDevices: 0 };

const DECKS = {
  catalogVersion: "v1",
  decks: [{ id: "d-aggro", name: "Aggro", cards: [], catalogVersion: "v1", portrait: null, createdAt: 0, updatedAt: 0 }],
  trios: [],
  limits: { decks: 20, trios: 10, nameLength: 40 },
};

type World = { list: DailyList; dailyWaiting: number };

function serve(world: World, special?: (call: Call) => Reply | undefined) {
  return stubServer((call) => {
    const answer = special?.(call);
    if (answer !== undefined) return answer;
    const { method, path } = call;
    if (method === "GET" && path === "/api/daily") return { status: 200, body: world.list };
    if (method === "GET" && path === "/api/daily/settings") return { status: 200, body: SETTINGS };
    if (method === "PUT" && path === "/api/daily/settings") {
      return { status: 200, body: { ...SETTINGS, emailOn: (call.body as { emailOn: boolean }).emailOn } };
    }
    if (method === "GET" && path === "/api/social") {
      return { status: 200, body: { incoming: [], outgoing: [], unread: {}, dailyWaiting: world.dailyWaiting } };
    }
    if (method === "GET" && path === "/api/friends") {
      return { status: 200, body: { friends: [{ ...ANN, status: "offline", matchId: null, watchable: false, since: "" }], incoming: [], outgoing: [], blocked: [] } };
    }
    if (method === "GET" && path === "/api/decks") return { status: 200, body: DECKS };
    return undefined;
  });
}

beforeEach(() => {
  window.localStorage.clear();
  clearReadCache();
  signIn("tok-daily");
  at("/daily");
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  resetVisibility();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  window.localStorage.clear();
});

function sectionNames(): (string | null)[] {
  return screen.getAllByTestId(dailyTestid.section).map((section) => section.getAttribute("data-section"));
}

function rowOf(matchId: string): HTMLElement {
  return must(
    screen.getAllByTestId(dailyTestid.gameRow).find((row) => row.getAttribute("data-match-id") === matchId),
    `the row of ${matchId}`,
  );
}

describe("#3727 the Daily screen", () => {
  it("#3727 lists Your move first, least time left first, then Their move, the challenges and the finished, with each move's time left", async () => {
    serve({ list: list(), dailyWaiting: 2 });
    render(<DailyRoute />);
    await screen.findAllByTestId(dailyTestid.gameRow, undefined, SLOW);

    expect(sectionNames()).toEqual(["yourMove", "theirMove", "incoming", "finished"]);
    const yourMove = must(screen.getAllByTestId(dailyTestid.section)[0], "Your move");
    expect(within(yourMove).getByRole("heading")).toHaveTextContent("Your move");
    expect(within(yourMove).getAllByTestId(dailyTestid.gameRow).map((row) => row.getAttribute("data-match-id"))).toEqual(["soon", "late"]);

    const late = within(rowOf("late")).getByTestId(dailyTestid.timeLeft);
    expect(late).toHaveTextContent("Your move · 1 d 4 h left");
    expect(late).toHaveAttribute("data-urgent", "false");
    const soon = within(rowOf("soon")).getByTestId(dailyTestid.timeLeft);
    expect(soon).toHaveTextContent("Your move · 1 h left");
    expect(soon).toHaveAttribute("data-urgent", "true");
    expect(within(rowOf("theirs")).getByTestId(dailyTestid.timeLeft)).toHaveTextContent("Their move · 2 d 0 h left");
    expect(within(rowOf("done")).getByTestId(dailyTestid.timeLeft)).toHaveTextContent("Lost on time");

    const row = rowOf("late");
    expect(row).toHaveTextContent("Ann#2");
    expect(row).toHaveTextContent("Best of 1 · 3 days per move · Turn 4");
    expect(row).toHaveTextContent("You 30 – 22 Opponent");
    expect(within(row).getByRole("link")).toHaveAttribute("href", "/daily/late");

    const incoming = must(
      screen.getAllByTestId(dailyTestid.inviteRow).find((entry) => entry.getAttribute("data-invite-id") === "ch-in"),
      "the challenge",
    );
    expect(incoming).toHaveAttribute("data-direction", "incoming");
    expect(incoming).toHaveTextContent("Bob#3 challenged you");
    expect(incoming).toHaveTextContent("All random · 1 day per move");
  });

  it("#3727 the tab says how many games wait on the player", async () => {
    serve({ list: list(), dailyWaiting: 2 });
    render(<DailyRoute />);
    await waitFor(() => {
      expect(document.title).toBe("Your move (2) · JackiOh");
    }, SLOW);
  });

  it("#6913 keeps Your move (N) in the tab, in the new language, across a language switch", async () => {
    onTestFinished(() => {
      resetLocaleForTests();
    });
    serve({ list: list(), dailyWaiting: 2 });
    render(<DailyRoute />);
    await waitFor(() => {
      expect(document.title).toBe("Your move (2) · JackiOh");
    }, SLOW);

    // The shell's `useDocumentHead` writes `currentTitleFor(path)` after the screen's effects on a switch.
    await act(async () => {
      await setLocale("zh-CN");
    });
    act(() => {
      document.title = currentTitleFor(paths.daily);
    });
    expect(document.title).toBe("轮到你了（2） · JackiOh");
    await act(async () => {
      await setLocale("en");
    });
    act(() => {
      document.title = currentTitleFor(paths.daily);
    });
    expect(document.title).toBe("Your move (2) · JackiOh");
  });

  it("#6913 returns the tab to the plain page title when the waiting count reaches 0, and leaves no override behind", async () => {
    onTestFinished(() => {
      resetLocaleForTests();
    });
    const world: World = { list: list(), dailyWaiting: 2 };
    serve(world);
    render(<DailyRoute />);
    await waitFor(() => {
      expect(document.title).toBe("Your move (2) · JackiOh");
    }, SLOW);

    await act(async () => {
      await setLocale("zh-CN");
    });
    world.list = { ...list(), games: [], challenges: { incoming: [], outgoing: [] }, waiting: 0 };
    world.dailyWaiting = 0;
    act(() => {
      reloadSocial();
    });
    await waitFor(() => {
      expect(document.title).toBe("每日对局 · JackiOh");
    }, SLOW);
    // With the count at 0 nothing is registered: the shell's rewrite gives the page's own title.
    expect(currentTitleFor(paths.daily)).toBe("每日对局 · JackiOh");
    expect(currentTitleFor(paths.play)).not.toContain("轮到你了");
  });

  it("#10771 the tab follows a waiting-count change without a remount", async () => {
    const world: World = { list: list(), dailyWaiting: 2 };
    serve(world);
    render(<DailyRoute />);
    await waitFor(() => {
      expect(document.title).toBe("Your move (2) · JackiOh");
    }, SLOW);

    world.list = { ...list(), games: [game("soon", { hasMove: true, theirMove: false })], waiting: 1 };
    world.dailyWaiting = 1;
    act(() => {
      reloadSocial();
    });
    await waitFor(() => {
      expect(document.title).toBe("Your move (1) · JackiOh");
    }, SLOW);
  });

  it("#6913 leaving the screen with games waiting gives the next path its own title", async () => {
    serve({ list: list(), dailyWaiting: 2 });
    const { unmount } = render(<DailyRoute />);
    await waitFor(() => {
      expect(currentTitleFor(paths.play)).toBe("Your move (2) · JackiOh");
    }, SLOW);
    unmount();
    expect(currentTitleFor(paths.play)).toBe("Play · JackiOh");
    expect(currentTitleFor(paths.daily)).toBe("Daily games · JackiOh");
  });

  it("#3727 nothing at all shows the empty state, and the tab its name", async () => {
    serve({ list: { games: [], challenges: { incoming: [], outgoing: [] }, seeks: [], waiting: 0 }, dailyWaiting: 0 });
    render(<DailyRoute />);
    expect(await screen.findByTestId(dailyTestid.empty, undefined, SLOW)).toBeInTheDocument();
    expect(screen.queryAllByTestId(dailyTestid.section)).toHaveLength(0);
    expect(document.title).toBe("Daily games · JackiOh");
  });

  it("#3727 the list is read again when the social read's dailyWaiting changes", async () => {
    const world: World = { list: list(), dailyWaiting: 2 };
    const server = serve(world);
    render(<DailyRoute />);
    await screen.findAllByTestId(dailyTestid.gameRow, undefined, SLOW);
    await waitFor(() => {
      expect(server.to("GET", "/api/social").length).toBeGreaterThan(0);
    }, SLOW);
    const reads = server.to("GET", "/api/daily").length;

    world.dailyWaiting = 3;
    act(() => {
      reloadSocial();
    });
    await waitFor(() => {
      expect(server.to("GET", "/api/daily").length).toBe(reads + 1);
    }, SLOW);
  });

  it("#3727 Find an opponent sends a seek with the mode and the time per move, and a seek that waits reads the list again", async () => {
    const server = serve({ list: list(), dailyWaiting: 2 }, (call) =>
      call.method === "POST" && call.path === "/api/daily/seeks" ? { status: 201, body: { seekId: "sk-1" } } : undefined,
    );
    render(<DailyRoute />);
    await screen.findAllByTestId(dailyTestid.gameRow, undefined, SLOW);
    // The social read changes dailyWaiting from 0 to 2, which rereads the list: count from after that read
    // so it cannot satisfy or overshoot the seek's read.
    await waitFor(() => {
      expect(server.to("GET", "/api/daily")).toHaveLength(2);
    }, SLOW);
    const reads = server.to("GET", "/api/daily").length;

    fireEvent.click(screen.getByTestId(dailyTestid.newGame));
    const dialog = await screen.findByTestId(dailyTestid.dialog, undefined, SLOW);
    expect(dialog).toHaveAttribute("role", "alertdialog");
    fireEvent.click(within(dialog).getByTestId(dailyKindTestid("queue")));
    fireEvent.click(within(dialog).getByTestId(dailyModeTestid("random")));
    const { DAILY_TIME_PER_MOVE_DAYS } = dailyConstants();
    const days = must(DAILY_TIME_PER_MOVE_DAYS.at(-1), "the longest time per move");
    fireEvent.click(within(dialog).getByTestId(`daily-per-move-${String(days)}`));
    fireEvent.click(within(dialog).getByTestId(dailyTestid.send));

    await waitFor(() => {
      expect(screen.queryByTestId(dailyTestid.dialog)).toBeNull();
    }, SLOW);
    expect(server.to("POST", "/api/daily/seeks")[0]?.body).toEqual({ mode: "random", perMoveDays: days });
    await waitFor(() => {
      expect(server.to("GET", "/api/daily").length).toBe(reads + 1);
    }, SLOW);
  });

  it("R6371000 a daily All random game offers the Format pick: it filters More cards from, rides the seek and is kept", async () => {
    window.localStorage.setItem("jackioh.play.leanSet", "Stinkyscape");
    const server = serve({ list: list(), dailyWaiting: 2 }, (call) =>
      call.method === "POST" && call.path === "/api/daily/seeks" ? { status: 201, body: { seekId: "sk-1" } } : undefined,
    );
    render(<DailyRoute />);
    await screen.findAllByTestId(dailyTestid.gameRow, undefined, SLOW);
    fireEvent.click(screen.getByTestId(dailyTestid.newGame));
    const dialog = await screen.findByTestId(dailyTestid.dialog, undefined, SLOW);
    fireEvent.click(within(dialog).getByTestId(dailyKindTestid("queue")));
    expect(within(dialog).queryByTestId(dailyTestid.format)).toBeNull();
    fireEvent.click(within(dialog).getByTestId(dailyModeTestid("random")));
    const format = within(dialog).getByTestId<HTMLSelectElement>(dailyTestid.format);
    expect(format.value).toBe("all");
    fireEvent.change(format, { target: { value: "core" } });
    const lean = await within(dialog).findByTestId<HTMLSelectElement>(dailyTestid.lean, undefined, SLOW);
    expect([...lean.options].map((option) => option.value)).toEqual(["", "newest", "Core"]);
    expect(lean.value).toBe("");
    expect(window.localStorage.getItem("jackioh.play.format")).toBe("core");
    fireEvent.click(within(dialog).getByTestId(dailyTestid.send));
    await waitFor(() => {
      expect(screen.queryByTestId(dailyTestid.dialog)).toBeNull();
    }, SLOW);
    expect(server.to("POST", "/api/daily/seeks")[0]?.body).toMatchObject({ mode: "random", format: "core" });
    expect(server.to("POST", "/api/daily/seeks")[0]?.body).not.toHaveProperty("leanSet");
  });

  it("#3727 a seek paired at once opens its board", async () => {
    serve({ list: list(), dailyWaiting: 2 }, (call) =>
      call.method === "POST" && call.path === "/api/daily/seeks" ? { status: 201, body: { matchId: "m-new" } } : undefined,
    );
    render(<DailyRoute />);
    await screen.findAllByTestId(dailyTestid.gameRow, undefined, SLOW);
    fireEvent.click(screen.getByTestId(dailyTestid.newGame));
    const dialog = await screen.findByTestId(dailyTestid.dialog, undefined, SLOW);
    fireEvent.click(within(dialog).getByTestId(dailyKindTestid("queue")));
    fireEvent.click(within(dialog).getByTestId(dailyModeTestid("random")));
    fireEvent.click(within(dialog).getByTestId(dailyTestid.send));
    await waitFor(() => {
      expect(window.location.pathname).toBe("/daily/m-new");
    }, SLOW);
  });

  it("R9566000 a seek pressed again before an answer sends the same key; after an answer, or for another choice, a new one", async () => {
    const answers: (() => ReturnType<typeof refusal>)[] = [
      () => refusal(503, "unavailable", "No answer."),
      () => refusal(429, "rate_limited", "Slow down."),
      () => refusal(409, "already_seeking", "You're already looking."),
      () => refusal(503, "unavailable", "No answer."),
      () => refusal(503, "unavailable", "No answer."),
    ];
    const server = serve({ list: list(), dailyWaiting: 2 }, (call) =>
      call.method === "POST" && call.path === "/api/daily/seeks"
        ? (answers.shift()?.() ?? { status: 201, body: { matchId: "m-new" } })
        : undefined,
    );
    render(<DailyRoute />);
    await screen.findAllByTestId(dailyTestid.gameRow, undefined, SLOW);
    fireEvent.click(screen.getByTestId(dailyTestid.newGame));
    const dialog = await screen.findByTestId(dailyTestid.dialog, undefined, SLOW);
    fireEvent.click(within(dialog).getByTestId(dailyKindTestid("queue")));
    fireEvent.click(within(dialog).getByTestId(dailyModeTestid("random")));
    const press = async (): Promise<void> => {
      fireEvent.click(within(dialog).getByTestId(dailyTestid.send));
      await within(dialog).findByTestId(dailyTestid.dialogError, undefined, SLOW);
      await waitFor(() => {
        expect(within(dialog).getByTestId(dailyTestid.send)).toBeEnabled();
      }, SLOW);
    };
    for (let round = 0; round < 3; round += 1) await press();
    await press();
    const { DAILY_TIME_PER_MOVE_DAYS } = dailyConstants();
    const days = must(DAILY_TIME_PER_MOVE_DAYS.at(-1), "the longest time per move");
    fireEvent.click(within(dialog).getByTestId(`daily-per-move-${String(days)}`));
    await press();
    fireEvent.click(within(dialog).getByTestId(dailyTestid.send));
    await waitFor(() => {
      expect(window.location.pathname).toBe("/daily/m-new");
    }, SLOW);

    const keys = server.to("POST", "/api/daily/seeks").map((call) => call.headers["idempotency-key"]);
    expect(keys).toHaveLength(6);
    expect(keys[0]).toMatch(/^[0-9a-f-]{36}$/);
    expect(keys[1]).toBe(keys[0]);
    expect(keys[2]).toBe(keys[0]);
    expect(keys[3]).not.toBe(keys[0]);
    expect(keys[4]).not.toBe(keys[3]);
    expect(keys[5]).toBe(keys[4]);
    expect(new Set(keys).size).toBe(3);
  });

  it("#3727 a friend's challenge goes to any friend, offline included, with the deck picked", async () => {
    const server = serve({ list: list(), dailyWaiting: 2 }, (call) =>
      call.method === "POST" && call.path === "/api/daily/challenges" ? { status: 201, body: { id: "ch-new" } } : undefined,
    );
    render(<DailyRoute />);
    await screen.findAllByTestId(dailyTestid.gameRow, undefined, SLOW);
    fireEvent.click(screen.getByTestId(dailyTestid.newGame));
    const dialog = await screen.findByTestId(dailyTestid.dialog, undefined, SLOW);
    fireEvent.click(within(dialog).getByTestId(dailyModeTestid("bo1")));
    expect(await within(dialog).findByTestId(dailyTestid.friend, undefined, SLOW)).toHaveValue("f-ann");
    expect(await within(dialog).findByTestId(dailyTestid.deck, undefined, SLOW)).toHaveValue("d-aggro");
    await waitFor(() => {
      expect(within(dialog).getByTestId(dailyTestid.send)).toBeEnabled();
    }, SLOW);
    fireEvent.click(within(dialog).getByTestId(dailyTestid.send));
    await waitFor(() => {
      expect(server.to("POST", "/api/daily/challenges")).toHaveLength(1);
    }, SLOW);
    const { DAILY_TIME_PER_MOVE_DAYS } = dailyConstants();
    expect(server.to("POST", "/api/daily/challenges")[0]?.body).toEqual({
      friendId: "f-ann",
      mode: "bo1",
      deckId: "d-aggro",
      perMoveDays: DAILY_TIME_PER_MOVE_DAYS[0],
    });
  });

  it("a refused challenge's alert goes when the friend, the tab or a daily pick changes, with no new send attempted", async () => {
    const BEA = { profileId: "f-bea", username: "Bea#4" };
    const friend = (who: typeof ANN) => ({ ...who, status: "offline", matchId: null, watchable: false, since: "" });
    const server = serve({ list: list(), dailyWaiting: 2 }, (call) => {
      if (call.method === "POST" && call.path === "/api/daily/challenges") return refusal(409, "not-friends", "You are not friends with them.");
      if (call.method === "GET" && call.path === "/api/friends") {
        return { status: 200, body: { friends: [friend(ANN), friend(BEA)], incoming: [], outgoing: [], blocked: [] } };
      }
      if (call.method === "GET" && call.path === "/api/decks") {
        const aggro = must(DECKS.decks[0], "deck");
        return { status: 200, body: { ...DECKS, decks: [aggro, { ...aggro, id: "d-midrange", name: "Midrange" }] } };
      }
      return undefined;
    });
    render(<DailyRoute />);
    await screen.findAllByTestId(dailyTestid.gameRow, undefined, SLOW);
    fireEvent.click(screen.getByTestId(dailyTestid.newGame));
    const dialog = await screen.findByTestId(dailyTestid.dialog, undefined, SLOW);
    fireEvent.click(within(dialog).getByTestId(dailyModeTestid("bo1")));
    expect(await within(dialog).findByTestId(dailyTestid.friend, undefined, SLOW)).toHaveValue("f-ann");
    expect(await within(dialog).findByTestId(dailyTestid.deck, undefined, SLOW)).toHaveValue("d-aggro");
    await waitFor(() => {
      expect(within(dialog).getByTestId(dailyTestid.send)).toBeEnabled();
    }, SLOW);

    let sent = 0;
    const refused = async (): Promise<void> => {
      fireEvent.click(within(dialog).getByTestId(dailyTestid.send));
      sent += 1;
      expect(await within(dialog).findByTestId(dailyTestid.dialogError, undefined, SLOW)).toHaveTextContent("You are not friends with them.");
      expect(server.to("POST", "/api/daily/challenges")).toHaveLength(sent);
    };
    const gone = (): void => {
      expect(within(dialog).queryByTestId(dailyTestid.dialogError)).toBeNull();
      expect(server.to("POST", "/api/daily/challenges")).toHaveLength(sent);
    };

    await refused();
    await refused();
    fireEvent.change(within(dialog).getByTestId(dailyTestid.friend), { target: { value: "f-bea" } });
    gone();

    await refused();
    fireEvent.click(within(dialog).getByTestId(dailyPerMoveTestid(dailyConstants().DAILY_TIME_PER_MOVE_DAYS[1] ?? 0)));
    gone();

    await refused();
    fireEvent.click(within(dialog).getByTestId(dailyModeTestid("random")));
    gone();

    await refused();
    fireEvent.change(await within(dialog).findByTestId(dailyTestid.lean, undefined, SLOW), { target: { value: "newest" } });
    gone();

    await refused();
    fireEvent.change(within(dialog).getByTestId(dailyTestid.format), { target: { value: "core" } });
    gone();

    await refused();
    fireEvent.click(within(dialog).getByTestId(dailyModeTestid("bo1")));
    gone();

    await refused();
    fireEvent.change(await within(dialog).findByTestId(dailyTestid.deck, undefined, SLOW), { target: { value: "d-midrange" } });
    gone();

    await refused();

    fireEvent.click(within(dialog).getByTestId(dailyKindTestid("queue")));
    gone();
  });

  it("#3727 Accept takes a challenge in its own mode and opens the board; Decline sends the decline", async () => {
    const server = serve({ list: list(), dailyWaiting: 2 }, (call) => {
      if (call.method === "POST" && call.path === "/api/daily/challenges/ch-in/accept") return { status: 201, body: { matchId: "m-acc" } };
      if (call.method === "POST" && call.path === "/api/daily/challenges/ch-in/decline") return { status: 204 };
      return undefined;
    });
    render(<DailyRoute />);
    fireEvent.click(await screen.findByTestId(dailyTestid.decline, undefined, SLOW));
    await waitFor(() => {
      expect(server.to("POST", "/api/daily/challenges/ch-in/decline")).toHaveLength(1);
    }, SLOW);

    await waitFor(() => {
      expect(screen.getByTestId(dailyTestid.accept)).toBeEnabled();
    }, SLOW);
    fireEvent.click(screen.getByTestId(dailyTestid.accept));
    const dialog = await screen.findByTestId(dailyTestid.acceptDialog, undefined, SLOW);
    expect(within(dialog).queryByTestId(dailyTestid.mode)).toBeNull();
    fireEvent.click(within(dialog).getByTestId(dailyTestid.acceptSend));
    await waitFor(() => {
      expect(window.location.pathname).toBe("/daily/m-acc");
    }, SLOW);
    expect(server.to("POST", "/api/daily/challenges/ch-in/accept")[0]?.body).toEqual({ mode: "random" });
  });

  it("#3727 email turns off and on; with no push key, push on this device is said to be unavailable", async () => {
    const server = serve({ list: list(), dailyWaiting: 2 });
    render(<DailyRoute />);
    const email = await screen.findByTestId(dailyTestid.email, undefined, SLOW);
    expect(email).toBeChecked();
    fireEvent.click(email);
    await waitFor(() => {
      expect(server.to("PUT", "/api/daily/settings")[0]?.body).toEqual({ emailOn: false });
    }, SLOW);
    await waitFor(() => {
      expect(screen.getByTestId(dailyTestid.email)).not.toBeChecked();
    }, SLOW);
    expect(screen.queryByTestId(dailyTestid.push)).toBeNull();
    expect(screen.getByTestId(dailyTestid.pushNote)).toBeInTheDocument();
  });

  it("#3727 on an iPhone's browser outside the Home Screen, a note says push needs the Home Screen", async () => {
    vi.spyOn(window.navigator, "userAgent", "get").mockReturnValue(
      "Mozilla/5.0 (iPhone; CPU iPhone OS 17_4 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.4 Mobile/15E148 Safari/604.1",
    );
    serve({ list: list(), dailyWaiting: 2 });
    render(<DailyRoute />);
    expect(await screen.findByTestId(dailyTestid.homeScreenNote, undefined, SLOW)).toHaveTextContent("Add to Home Screen");
    expect(screen.queryByTestId(dailyTestid.push)).toBeNull();
  });
});

describe("R3840000 the open Daily list reads a game that ended", () => {
  /** The opponent has conceded the game "theirs", on their own move. */
  function ended(): DailyList {
    const open = list();
    return {
      ...open,
      games: open.games.map((g) =>
        g.matchId === "theirs"
          ? { ...g, over: true, hasMove: false, theirMove: false, deadline: null, result: { outcome: "win", reason: "concede" }, endedAt: Date.now() }
          : g,
      ),
    };
  }

  async function shown(world: World) {
    const server = serve(world);
    render(<DailyRoute />);
    await screen.findAllByTestId(dailyTestid.gameRow, undefined, SLOW);
    // The social read's dailyWaiting lands and reads the list again once (#3727): wait for it so it never
    // lands late. `vi.waitFor` keeps real timers when a test fakes setInterval.
    await vi.waitFor(() => {
      expect(server.to("GET", "/api/daily")).toHaveLength(world.dailyWaiting === 0 ? 1 : 2);
    }, SLOW);
    await flush();
    expect(rowOf("theirs")).toHaveAttribute("data-over", "false");
    return server;
  }

  it("R3840000 a game that ended on the opponent's move shows as finished on the slow read, with dailyWaiting unchanged", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    const world: World = { list: list(), dailyWaiting: 2 };
    const server = await shown(world);
    const reads = server.to("GET", "/api/daily").length;

    world.list = ended();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(DAILY_REREAD_MS);
    });
    await flush();

    expect(world.dailyWaiting).toBe(2);
    expect(server.to("GET", "/api/daily")).toHaveLength(reads + 1);
    expect(rowOf("theirs")).toHaveAttribute("data-over", "true");
  });

  it("R3840000 a hidden tab's Daily list reads nothing and reads once when the tab shows again", async () => {
    const world: World = { list: list(), dailyWaiting: 2 };
    const server = await shown(world);
    const reads = server.to("GET", "/api/daily").length;

    world.list = ended();
    act(() => {
      setVisibility("hidden");
    });
    await flush();
    expect(server.to("GET", "/api/daily")).toHaveLength(reads);

    act(() => {
      setVisibility("visible");
    });
    await flush();
    expect(server.to("GET", "/api/daily")).toHaveLength(reads + 1);
    expect(rowOf("theirs")).toHaveAttribute("data-over", "true");
  });
});

describe("R4621000 a finished game whose opponent deleted their account", () => {
  it("R4621000 lists the opponent as a deleted account", async () => {
    const gone = game("gone", {
      over: true,
      theirMove: false,
      result: { outcome: "win", reason: "concede" },
      endedAt: Date.now() - 1000,
      opponent: { profileId: "", username: "" },
    });
    serve({ list: { ...list(), games: [gone] }, dailyWaiting: 0 });
    render(<DailyRoute />);
    await screen.findAllByTestId(dailyTestid.gameRow, undefined, SLOW);

    expect(rowOf("gone")).toHaveAttribute("data-over", "true");
    expect(rowOf("gone")).toHaveTextContent("a deleted account");
  });
});

describe("R5659000 an answer on the Daily screen takes its toast away", () => {
  let heard: [string, string][] = [];
  let stopHearing: () => void = () => undefined;
  beforeEach(() => {
    heard = [];
    stopHearing = onNotificationGonePush((kind, subject) => {
      heard.push([kind, subject]);
    });
  });
  afterEach(() => {
    stopHearing();
  });

  it("R5659000 Decline and Accept each say the challenge was answered, and Accept opens the board", async () => {
    serve({ list: list(), dailyWaiting: 2 }, (call) => {
      if (call.method === "POST" && call.path === "/api/daily/challenges/ch-in/accept") return { status: 201, body: { matchId: "m-acc" } };
      if (call.method === "POST" && call.path === "/api/daily/challenges/ch-in/decline") return { status: 204 };
      return undefined;
    });
    render(<DailyRoute />);
    fireEvent.click(await screen.findByTestId(dailyTestid.decline, undefined, SLOW));
    await waitFor(() => {
      expect(heard).toEqual([["dailyChallenge", "ch-in"]]);
    }, SLOW);

    await waitFor(() => {
      expect(screen.getByTestId(dailyTestid.accept)).toBeEnabled();
    }, SLOW);
    fireEvent.click(screen.getByTestId(dailyTestid.accept));
    const dialog = await screen.findByTestId(dailyTestid.acceptDialog, undefined, SLOW);
    fireEvent.click(within(dialog).getByTestId(dailyTestid.acceptSend));
    await waitFor(() => {
      expect(window.location.pathname).toBe("/daily/m-acc");
    }, SLOW);
    expect(heard).toEqual([
      ["dailyChallenge", "ch-in"],
      ["dailyChallenge", "ch-in"],
    ]);
  });

  it("R5659000 a refused Decline or Accept says nothing was answered", async () => {
    serve({ list: list(), dailyWaiting: 2 }, (call) =>
      call.method === "POST" && /^\/api\/daily\/challenges\/ch-in\/(accept|decline)$/.test(call.path) ? refusal(409, "gone", "That challenge is no longer open.") : undefined,
    );
    render(<DailyRoute />);
    fireEvent.click(await screen.findByTestId(dailyTestid.decline, undefined, SLOW));
    expect(await screen.findByTestId(dailyTestid.error, undefined, SLOW)).toHaveTextContent("That challenge is no longer open.");

    await waitFor(() => {
      expect(screen.getByTestId(dailyTestid.accept)).toBeEnabled();
    }, SLOW);
    fireEvent.click(screen.getByTestId(dailyTestid.accept));
    const dialog = await screen.findByTestId(dailyTestid.acceptDialog, undefined, SLOW);
    fireEvent.click(within(dialog).getByTestId(dailyTestid.acceptSend));
    expect(await screen.findByTestId(dailyTestid.dialogError, undefined, SLOW)).toHaveTextContent("That challenge is no longer open.");
    expect(window.location.pathname).toBe("/daily");
    expect(heard).toEqual([]);
  });
});

describe("a refused accept's alert follows its pick", () => {
  const REFUSED = "That challenge is no longer open.";

  async function openAccept(mode: "bo1" | "random") {
    const base = list();
    const server = serve({ list: { ...base, challenges: { incoming: [invite("ch-in", { mode })], outgoing: [] } }, dailyWaiting: 2 }, (call) => {
      if (call.method === "GET" && call.path === "/api/decks") {
        const aggro = must(DECKS.decks[0], "deck");
        return { status: 200, body: { ...DECKS, decks: [aggro, { ...aggro, id: "d-midrange", name: "Midrange" }] } };
      }
      return call.method === "POST" && call.path === "/api/daily/challenges/ch-in/accept" ? refusal(409, "gone", REFUSED) : undefined;
    });
    render(<DailyRoute />);
    await waitFor(() => {
      expect(screen.getByTestId(dailyTestid.accept)).toBeEnabled();
    }, SLOW);
    fireEvent.click(screen.getByTestId(dailyTestid.accept));
    const dialog = await screen.findByTestId(dailyTestid.acceptDialog, undefined, SLOW);
    return { server, dialog };
  }

  async function refused(server: Awaited<ReturnType<typeof openAccept>>["server"], dialog: HTMLElement, sent: number): Promise<void> {
    await waitFor(() => {
      expect(within(dialog).getByTestId(dailyTestid.acceptSend)).toBeEnabled();
    }, SLOW);
    fireEvent.click(within(dialog).getByTestId(dailyTestid.acceptSend));
    expect(await within(dialog).findByTestId(dailyTestid.dialogError, undefined, SLOW)).toHaveTextContent(REFUSED);
    expect(server.to("POST", "/api/daily/challenges/ch-in/accept")).toHaveLength(sent);
  }

  it("a refused accept's alert goes when the lean changes, with no new accept attempted", async () => {
    const { server, dialog } = await openAccept("random");
    await refused(server, dialog, 1);
    await refused(server, dialog, 2);
    fireEvent.change(await within(dialog).findByTestId(dailyTestid.lean, undefined, SLOW), { target: { value: "newest" } });
    expect(within(dialog).queryByTestId(dailyTestid.dialogError)).toBeNull();
    expect(server.to("POST", "/api/daily/challenges/ch-in/accept")).toHaveLength(2);
  });

  it("a refused accept's alert goes when the deck changes, with no new accept attempted", async () => {
    const { server, dialog } = await openAccept("bo1");
    expect(await within(dialog).findByTestId(dailyTestid.deck, undefined, SLOW)).toHaveValue("d-aggro");
    await refused(server, dialog, 1);
    fireEvent.change(within(dialog).getByTestId(dailyTestid.deck), { target: { value: "d-midrange" } });
    expect(within(dialog).queryByTestId(dailyTestid.dialogError)).toBeNull();
    expect(server.to("POST", "/api/daily/challenges/ch-in/accept")).toHaveLength(1);
  });
});

describe("R9175000 a daily challenge's format", () => {
  async function openAccept(over: Partial<DailyInvite>): Promise<{ server: ReturnType<typeof serve>; dialog: HTMLElement }> {
    const base = list();
    const server = serve({ list: { ...base, challenges: { incoming: [invite("ch-in", over)], outgoing: [] } }, dailyWaiting: 2 }, (call) =>
      call.method === "POST" && call.path === "/api/daily/challenges/ch-in/accept" ? { status: 201, body: { matchId: "m-acc" } } : undefined,
    );
    render(<DailyRoute />);
    await waitFor(() => {
      expect(screen.getByTestId(dailyTestid.accept)).toBeEnabled();
    }, SLOW);
    fireEvent.click(screen.getByTestId(dailyTestid.accept));
    const dialog = await screen.findByTestId(dailyTestid.acceptDialog, undefined, SLOW);
    return { server, dialog };
  }

  async function accepted(server: ReturnType<typeof serve>, dialog: HTMLElement): Promise<unknown> {
    fireEvent.click(within(dialog).getByTestId(dailyTestid.acceptSend));
    await waitFor(() => {
      expect(window.location.pathname).toBe("/daily/m-acc");
    }, SLOW);
    return server.to("POST", "/api/daily/challenges/ch-in/accept")[0]?.body;
  }

  it("R9175000 a daily challenge or seek names its format on its row, and All sets names none", async () => {
    const base = list();
    serve({
      list: {
        ...base,
        challenges: {
          incoming: [invite("ch-core", { format: "core" }), invite("ch-all")],
          outgoing: [invite("ch-out", { from: ME, to: ANN, format: "random" })],
        },
        seeks: [invite("sk", { kind: "seek", from: ME, to: null, format: "core" })],
      },
      dailyWaiting: 2,
    });
    render(<DailyRoute />);
    await screen.findAllByTestId(dailyTestid.inviteRow, undefined, SLOW);
    const row = (id: string): HTMLElement =>
      must(
        screen.getAllByTestId(dailyTestid.inviteRow).find((entry) => entry.getAttribute("data-invite-id") === id),
        `the row of ${id}`,
      );
    expect(within(row("ch-core")).getByTestId(dailyTestid.inviteFormat)).toHaveTextContent("Core");
    expect(within(row("ch-out")).getByTestId(dailyTestid.inviteFormat)).toHaveTextContent("Random format");
    expect(within(row("sk")).getByTestId(dailyTestid.inviteFormat)).toHaveTextContent("Core");
    expect(within(row("ch-all")).queryByTestId(dailyTestid.inviteFormat)).toBeNull();
    expect(row("ch-core")).toHaveTextContent("All random · 1 day per move");
  });

  it("R9175000 accepting a Core challenge shows the format read-only and offers only its sets", async () => {
    window.localStorage.setItem("jackioh.play.leanSet", "Stinkyscape");
    const { server, dialog } = await openAccept({ format: "core" });
    const format = within(dialog).getByTestId<HTMLSelectElement>(dailyTestid.format);
    expect(format.value).toBe("core");
    expect(format).toBeDisabled();
    const lean = await within(dialog).findByTestId<HTMLSelectElement>(dailyTestid.lean, undefined, SLOW);
    expect([...lean.options].map((option) => option.value)).toEqual(["", "newest", "Core"]);
    expect(lean.value).toBe("");
    expect(await accepted(server, dialog)).toEqual({ mode: "random" });
    expect(window.localStorage.getItem("jackioh.play.leanSet")).toBe("Stinkyscape");
  });

  it("R9175000 a challenge that names no format offers every set, whatever Format this device last picked", async () => {
    window.localStorage.setItem("jackioh.play.format", "core");
    window.localStorage.setItem("jackioh.play.leanSet", "Stinkyscape");
    const { server, dialog } = await openAccept({});
    expect(within(dialog).queryByTestId(dailyTestid.format)).toBeNull();
    const lean = await within(dialog).findByTestId<HTMLSelectElement>(dailyTestid.lean, undefined, SLOW);
    expect(lean.value).toBe("Stinkyscape");
    expect(await accepted(server, dialog)).toEqual({ mode: "random", leanSet: "Stinkyscape" });
  });

  it("R9175000 a Random format challenge filters nothing", async () => {
    window.localStorage.setItem("jackioh.play.leanSet", "Stinkyscape");
    const { server, dialog } = await openAccept({ format: "random" });
    const format = within(dialog).getByTestId<HTMLSelectElement>(dailyTestid.format);
    expect(format.value).toBe("random");
    expect(format).toBeDisabled();
    expect(await accepted(server, dialog)).toEqual({ mode: "random", leanSet: "Stinkyscape" });
  });
});

describe("R192 the daily decks read waits out a rate limit", () => {
  async function openBo1(decks: Reply): Promise<{ reads: () => number; dialog: HTMLElement }> {
    const server = serve({ list: list(), dailyWaiting: 2 }, (call) =>
      call.method === "GET" && call.path === "/api/decks" ? decks : undefined,
    );
    render(<DailyRoute />);
    await screen.findAllByTestId(dailyTestid.gameRow, undefined, SLOW);
    fireEvent.click(screen.getByTestId(dailyTestid.newGame));
    const dialog = await screen.findByTestId(dailyTestid.dialog, undefined, SLOW);
    fireEvent.click(within(dialog).getByTestId(dailyModeTestid("bo1")));
    return { reads: () => server.to("GET", "/api/decks").length, dialog };
  }

  it("R192 a rate-limited read holds Try again through the wait, and reads nothing while it counts", async () => {
    const { reads, dialog } = await openBo1({
      status: 429,
      body: { error: { code: "rate_limited", message: "Too many requests.", details: { retryAfterMs: 60_000 } } },
    });
    const retry = await within(dialog).findByTestId(dailyTestid.decksRetry, undefined, SLOW);
    expect(retry).toBeDisabled();
    expect(retry).toHaveTextContent(/Try again in \d+ s/);
    const before = reads();
    fireEvent.click(retry);
    expect(reads()).toBe(before);
  });

  it("R192 any other failed read keeps Try again at once", async () => {
    const { reads, dialog } = await openBo1(refusal(500, "internal", "The decks are out of reach."));
    const retry = await within(dialog).findByTestId(dailyTestid.decksRetry, undefined, SLOW);
    expect(retry).toBeEnabled();
    expect(retry).toHaveTextContent("Try again");
    const before = reads();
    fireEvent.click(retry);
    await waitFor(() => {
      expect(reads()).toBe(before + 1);
    }, SLOW);
  });
});

describe("R7364000 New daily game's failed reads", () => {
  async function openNew(override: Parameters<typeof serve>[1]): Promise<{ server: ReturnType<typeof serve>; dialog: HTMLElement }> {
    const server = serve({ list: list(), dailyWaiting: 2 }, override);
    render(<DailyRoute />);
    await screen.findAllByTestId(dailyTestid.gameRow, undefined, SLOW);
    fireEvent.click(screen.getByTestId(dailyTestid.newGame));
    return { server, dialog: await screen.findByTestId(dailyTestid.dialog, undefined, SLOW) };
  }

  it("R7364000 a failed friends read in New daily game offers Try again, which reads again and shows the list", async () => {
    let fail = true;
    const { server, dialog } = await openNew((call) =>
      call.method === "GET" && call.path === "/api/friends" && fail ? refusal(500, "internal", "The friends are out of reach.") : undefined,
    );
    const words = await within(dialog).findByTestId(dailyTestid.friendsError, undefined, SLOW);
    const root = expectLoadFailed(words, "Your friends didn't load.");
    expect(root).toHaveAttribute("role", "alert");
    expect(root).toHaveClass("failed-state--compact");
    expect(within(root).getByTestId(loadFailedTestid.detail)).toHaveTextContent("The friends are out of reach.");
    expect(within(dialog).queryByTestId(dailyTestid.friend)).toBeNull();
    const reads = server.to("GET", "/api/friends").length;

    fail = false;
    fireEvent.click(within(dialog).getByTestId(dailyTestid.friendsRetry));
    const picker = await within(dialog).findByTestId(dailyTestid.friend, undefined, SLOW);
    expect(within(picker).getAllByRole("option").length).toBeGreaterThan(0);
    expect(within(dialog).queryByTestId(dailyTestid.friendsError)).toBeNull();
    expect(within(dialog).queryByTestId(dailyTestid.friendsRetry)).toBeNull();
    expect(server.to("GET", "/api/friends")).toHaveLength(reads + 1);
  });

  it("R7364000 a rate-limited friends read counts its wait down on Try again", async () => {
    const { server, dialog } = await openNew((call) =>
      call.method === "GET" && call.path === "/api/friends"
        ? { status: 429, body: { error: { code: "rate_limited", message: "Too many requests.", details: { retryAfterMs: 60_000 } } } }
        : undefined,
    );
    const retry = await within(dialog).findByTestId(dailyTestid.friendsRetry, undefined, SLOW);
    expect(retry).toBeDisabled();
    expect(retry).toHaveTextContent(/Try again in \d+ s/);
    const before = server.to("GET", "/api/friends").length;
    fireEvent.click(retry);
    expect(server.to("GET", "/api/friends")).toHaveLength(before);
  });

  it("R7364000 a daily game's decks that didn't load draw the failed state", async () => {
    const { dialog } = await openNew((call) =>
      call.method === "GET" && call.path === "/api/decks" ? refusal(500, "internal", "The decks are out of reach.") : undefined,
    );
    fireEvent.click(within(dialog).getByTestId(dailyModeTestid("bo1")));
    const retry = await within(dialog).findByTestId(dailyTestid.decksRetry, undefined, SLOW);
    const root = expectLoadFailed(retry, "Your decks didn't load.");
    expect(root).toHaveAttribute("role", "alert");
    expect(root).toHaveClass("failed-state--compact");
    expect(within(root).getByTestId(loadFailedTestid.detail)).toHaveTextContent("The decks are out of reach.");
  });
});

describe("R9176000 daily games open on the deck used last", () => {
  const complete = (id: string) => ({
    id,
    name: `Deck ${id}`,
    cards: Array.from({ length: DECK_SIZE }, (_, index) => `card-${String(index)}`),
    catalogVersion: "v1",
    portrait: null,
    createdAt: 0,
    updatedAt: 0,
  });
  const THREE = { ...DECKS, decks: [complete("d-one"), complete("d-two"), complete("d-three")] };
  const CHALLENGES = "/api/daily/challenges";
  const SEEKS = "/api/daily/seeks";
  const ACCEPT = "/api/daily/challenges/ch-in/accept";

  function serveThree(answer: (call: Call) => Reply | undefined) {
    const incoming = { ...list(), challenges: { incoming: [invite("ch-in", { mode: "bo1" })], outgoing: [] } };
    return serve({ list: incoming, dailyWaiting: 2 }, (call) =>
      call.method === "GET" && call.path === "/api/decks" ? { status: 200, body: THREE } : answer(call),
    );
  }

  /** Opens `opener`'s dialog, once its decks are read and its send is ready. */
  async function open(opener: string, dialogId: string, sendId: string): Promise<HTMLElement> {
    await waitFor(() => {
      expect(screen.getByTestId(opener)).toBeEnabled();
    }, SLOW);
    fireEvent.click(screen.getByTestId(opener));
    const dialog = await screen.findByTestId(dialogId, undefined, SLOW);
    await within(dialog).findByTestId(dailyTestid.deck, undefined, SLOW);
    await waitFor(() => {
      expect(within(dialog).getByTestId(sendId)).toBeEnabled();
    }, SLOW);
    return dialog;
  }

  const openNew = () => open(dailyTestid.newGame, dailyTestid.dialog, dailyTestid.send);
  const openAccept = () => open(dailyTestid.accept, dailyTestid.acceptDialog, dailyTestid.acceptSend);
  const deckOf = (dialog: HTMLElement): HTMLSelectElement => within(dialog).getByTestId<HTMLSelectElement>(dailyTestid.deck);

  for (const [name, kind, path] of [
    ["challenge", "friend", CHALLENGES],
    ["seek", "queue", SEEKS],
  ] as const) {
    it(`R9176000 a daily game started with the third deck makes the next New daily game and Accept open on it (a ${name})`, async () => {
      const server = serveThree((call) => (call.method === "POST" && call.path === path ? { status: 201, body: { id: "x-1" } } : undefined));
      render(<DailyRoute />);
      await screen.findAllByTestId(dailyTestid.gameRow, undefined, SLOW);
      const first = await openNew();
      fireEvent.click(within(first).getByTestId(dailyKindTestid(kind)));
      expect(deckOf(first).value).toBe("d-one");
      fireEvent.change(deckOf(first), { target: { value: "d-three" } });
      fireEvent.click(within(first).getByTestId(dailyTestid.send));
      await waitFor(() => {
        expect(screen.queryByTestId(dailyTestid.dialog)).toBeNull();
      }, SLOW);
      expect(server.to("POST", path)).toHaveLength(1);
      expect(readChallengeChoice()).toEqual({ mode: "bo1", deckId: "d-three", trioId: null });

      const next = await openNew();
      expect(deckOf(next).value).toBe("d-three");
      fireEvent.click(within(next).getByTestId(dailyTestid.close));
      const accept = await openAccept();
      expect(deckOf(accept).value).toBe("d-three");
    });
  }

  it("R9176000 accepting a daily challenge keeps its deck and leaves the remembered mode", async () => {
    window.localStorage.setItem(CHALLENGE_CHOICE_KEY, JSON.stringify({ mode: "bo3", deckId: "d-one", trioId: "t-two" }));
    serveThree((call) => (call.method === "POST" && call.path === ACCEPT ? { status: 201, body: { matchId: "m-acc" } } : undefined));
    render(<DailyRoute />);
    const dialog = await openAccept();
    fireEvent.change(deckOf(dialog), { target: { value: "d-three" } });
    fireEvent.click(within(dialog).getByTestId(dailyTestid.acceptSend));
    await waitFor(() => {
      expect(window.location.pathname).toBe("/daily/m-acc");
    }, SLOW);
    expect(readChallengeChoice()).toEqual({ mode: "bo3", deckId: "d-three", trioId: "t-two" });
  });

  it("R9176000 a refused daily start or accept remembers nothing new", async () => {
    const before = JSON.stringify({ mode: "bo1", deckId: "d-one", trioId: "t-two" });
    window.localStorage.setItem(CHALLENGE_CHOICE_KEY, before);
    const server = serveThree((call) => (call.method === "POST" ? refusal(409, "no", "Not now.") : undefined));
    render(<DailyRoute />);
    await screen.findAllByTestId(dailyTestid.gameRow, undefined, SLOW);

    const made = await openNew();
    fireEvent.change(deckOf(made), { target: { value: "d-three" } });
    for (const [kind, path] of [
      ["friend", CHALLENGES],
      ["queue", SEEKS],
    ] as const) {
      fireEvent.click(within(made).getByTestId(dailyKindTestid(kind)));
      fireEvent.click(within(made).getByTestId(dailyTestid.send));
      expect(await within(made).findByTestId(dailyTestid.dialogError, undefined, SLOW)).toHaveTextContent("Not now.");
      expect(server.to("POST", path)).toHaveLength(1);
      expect(window.localStorage.getItem(CHALLENGE_CHOICE_KEY)).toBe(before);
    }
    fireEvent.click(within(made).getByTestId(dailyTestid.close));

    const accept = await openAccept();
    fireEvent.change(deckOf(accept), { target: { value: "d-three" } });
    fireEvent.click(within(accept).getByTestId(dailyTestid.acceptSend));
    expect(await within(accept).findByTestId(dailyTestid.dialogError, undefined, SLOW)).toHaveTextContent("Not now.");
    expect(server.to("POST", ACCEPT)).toHaveLength(1);
    expect(window.localStorage.getItem(CHALLENGE_CHOICE_KEY)).toBe(before);
  });
});
