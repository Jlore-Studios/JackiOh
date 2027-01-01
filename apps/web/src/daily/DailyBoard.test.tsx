// #3727: a daily game's board: one POST per action after the last read, a fresh nonce; a stale board reads
// again; Next game, Lost or Won on time, an older card version, Rematch. R3855000: the opponent's name, the
// modifiers, the forecast and Watch the replay. R3840000: an end with the waiting count unchanged shows on the
// slow read. R3934000: a purged game opens as its result. R5231000: a paid game tells the page once (R4977000).
// R9238000: the opponent's new moves play as a game opens, and Replay last turn shows their last turn again.
// #6480: the tab reads "Your move · JackiOh" while the move is the player's. R9144000: an opened game takes its toasts.

import { DECK_SIZE } from "@jackioh/engine/config";
import type { ActionBody, AttackForecast, CombatForecast, PlayerView } from "@jackioh/shared";
import type { ReactElement } from "react";
import { act, cleanup, fireEvent, render, renderHook, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";

import { setAudioEngineForTests } from "../audio/engine.ts";
import { resetAudioSettingsForTests } from "../audio/settings.ts";
import { fakeAudioEngine } from "../audio/test/fakeAudio.ts";
import type { AudioEngine } from "../audio/types.ts";
import { resetProficiencySyncForTests, useProficiencyAccountSync, type ProficiencyAccountApi } from "../cards/proficiencySync.ts";
import { modifierListTestid } from "../game/ModifierList.tsx";
import { formatDateTime, resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { NotificationToast } from "../inbox/NotificationToast.tsx";
import { inboxTestid } from "../inbox/testids.ts";
import type { Account } from "../net/gate.ts";
import type { DailyExpiredGame, DailyGame, DailyOpponentTurn } from "../net/daily.ts";
import type { FeedNotification } from "../net/notifications.ts";
import { App } from "../main.tsx";
import { navigate, paths } from "../net/navigate.ts";
import { clearReadCache } from "../net/readCache.ts";
import { REPLAY_PLAY_GAP_MS } from "../replay/config.ts";
import { replayTestid } from "../replay/ReplayPlayer.tsx";
import { resetSettings, writeSettings } from "../settings/store.ts";
import { dropPlayerStatsCache, readPlayerStats } from "../stats/store.ts";
import { baseView, card, emptySide, opponentModifiers, pendingFor, unit, yourModifiers } from "../test/fixtures.ts";
import { expectLoadFailed } from "../test/failed.ts";
import { fakeSockets, type FakeSocket } from "../test/fakeSocket.ts";
import { pressBack } from "../test/history.ts";
import { foldedReplaySteps } from "../test/replay.ts";
import { settle } from "../test/settle.ts";
import { resetVisibility, setVisibility } from "../test/setup.ts";
import { at, meBody, must, refusal, signIn, stubServer, type Call, type Reply } from "../test/stubServer.ts";
import { CHALLENGE_CHOICE_KEY, readChallengeChoice } from "../together/challengeChoice.ts";
import { reloadSocial, useSocialPoll } from "../together/socialPoll.ts";
import { setSocialSocketFactory } from "../together/socialSocket.ts";
import { catalogVersion, dailyConstants } from "../wasm/index.ts";
import { DAILY_PLAYBACK_WAIT_MS, DAILY_REREAD_MS } from "./config.ts";
import DailyBoard from "./DailyBoard.tsx";
import { startFirstRead } from "./firstRead.ts";
import { dailyTestid } from "./testids.ts";
import { flush } from "../test/flush.ts";

/** The board's first read and a move's answer can take longer than the 1 s default under a full suite. */
const SLOW = { timeout: 5_000 } as const;

const END_TURN: ActionBody = { type: "endTurn" };
const CONCEDE: ActionBody = { type: "concede" };

function dailyGame(over: Partial<DailyGame> = {}): DailyGame {
  const { MS_PER_DAY, MS_PER_HOUR } = dailyConstants();
  const now = Date.now();
  return {
    matchId: "g-1",
    seat: "p1",
    view: baseView(),
    legal: [END_TURN, CONCEDE],
    seq: 7,
    holds: [{ player: "p1", key: "turn:active", since: now, deadline: now + MS_PER_DAY + 4 * MS_PER_HOUR + MS_PER_HOUR / 2 }],
    hasMove: true,
    perMoveDays: 3,
    mode: "random",
    catalogVersion: "v1",
    olderCatalog: false,
    opponent: { profileId: "o-1", username: "Opp#7" },
    over: false,
    lostOnTime: false,
    nextGame: null,
    ...over,
  };
}

/** R3934000: a finished game whose moves are no longer kept. */
function expiredGame(over: Partial<DailyExpiredGame> = {}): DailyExpiredGame {
  return {
    expired: true,
    matchId: "g-1",
    mode: "random",
    perMoveDays: 3,
    seat: "p1",
    opponent: { profileId: "o-1", username: "Opp#7" },
    portraits: { me: "vanilla", them: "vanilla" },
    turn: 12,
    life: { me: 7, them: 0 },
    hasMove: false,
    theirMove: false,
    deadline: null,
    over: true,
    result: { outcome: "win", reason: "concede" },
    endedAt: Date.UTC(2026, 1, 20, 12),
    createdAt: Date.UTC(2026, 1, 1),
    ...over,
  };
}

function serve(read: () => DailyGame | DailyExpiredGame, answer?: (call: Call) => Reply | Promise<Reply> | undefined) {
  return stubServer((call) => {
    const special = answer?.(call);
    if (special !== undefined) return special;
    if (call.method === "GET" && call.path === "/api/daily/games/g-1") return { status: 200, body: read() };
    return undefined;
  });
}

beforeEach(() => {
  window.localStorage.clear();
  clearReadCache();
  signIn("tok-daily-board");
  at("/daily/g-1");
  document.title = "";
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  resetVisibility();
  resetSettings();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  window.localStorage.clear();
});

describe("#3727 a daily game's board", () => {
  it("#3727 End turn reads End turn and send, and an action is sent after the last seq under a fresh nonce", async () => {
    const after = dailyGame({ seq: 8, hasMove: false, legal: [CONCEDE], view: baseView({ active: "p2" }), holds: [] });
    const server = serve(dailyGame, (call) => (call.method === "POST" ? { status: 200, body: after } : undefined));
    render(<DailyBoard matchId="g-1" />);

    const endTurn = await screen.findByTestId("end-turn", undefined, SLOW);
    expect(endTurn).toHaveTextContent("End turn and send");
    expect(screen.getByTestId(dailyTestid.clock)).toHaveTextContent("Your move · 1 d 4 h left");
    expect(screen.getByTestId(dailyTestid.clock)).toHaveAttribute("data-holder", "you");
    fireEvent.click(endTurn);

    await waitFor(() => {
      expect(server.to("POST", "/api/daily/games/g-1/actions")).toHaveLength(1);
    }, SLOW);
    const body = server.to("POST", "/api/daily/games/g-1/actions")[0]?.body as { after: number; nonce: string; action: ActionBody };
    expect(body.after).toBe(7);
    expect(body.action).toEqual(END_TURN);
    expect(typeof body.nonce).toBe("string");
    expect(body.nonce.length).toBeGreaterThan(0);
    await waitFor(() => {
      expect(screen.getByTestId(dailyTestid.board)).toHaveAttribute("data-has-move", "false");
    }, SLOW);
  });

  it("#3727 each action goes under its own nonce", async () => {
    let seq = 7;
    const server = serve(
      () => dailyGame({ seq }),
      (call) => {
        if (call.method !== "POST") return undefined;
        seq += 1;
        return { status: 200, body: dailyGame({ seq, view: baseView({ turn: seq }) }) };
      },
    );
    render(<DailyBoard matchId="g-1" />);
    fireEvent.click(await screen.findByTestId("end-turn", undefined, SLOW));
    await waitFor(() => {
      expect(server.to("POST", "/api/daily/games/g-1/actions")).toHaveLength(1);
    }, SLOW);
    await waitFor(() => {
      expect(screen.getByTestId("end-turn")).toBeEnabled();
    }, SLOW);
    fireEvent.click(screen.getByTestId("end-turn"));
    await waitFor(() => {
      expect(server.to("POST", "/api/daily/games/g-1/actions")).toHaveLength(2);
    }, SLOW);
    const [first, second] = server.to("POST", "/api/daily/games/g-1/actions").map((call) => call.body as { after: number; nonce: string });
    expect(first?.after).toBe(7);
    expect(second?.after).toBe(8);
    expect(first?.nonce).not.toBe(second?.nonce);
  });

  describe("R8852001 an action taken while one is out", () => {
    const [FIRST, SECOND] = ["u1", "u2"] as const;
    const attack = (attacker: string): ActionBody => ({ type: "attack", attackerId: attacker, targetId: "e1" });
    const field = (seq: number, legal: ActionBody[]): DailyGame =>
      dailyGame({
        seq,
        legal: [...legal, END_TURN, CONCEDE],
        view: baseView({
          you: emptySide("p1", { units: [unit("p1", { instanceId: FIRST, defId: "core-066" }), unit("p1", { instanceId: SECOND, defId: "core-066" }), null, null, null] }),
          opponent: emptySide("p2", { hand: { count: 3 }, units: [unit("p2", { instanceId: "e1", defId: "core-055" }), null, null, null, null] }),
        }),
      });
    const sent = (server: ReturnType<typeof serve>): { after: number; action: ActionBody }[] =>
      server.to("POST", "/api/daily/games/g-1/actions").map((call) => call.body as { after: number; action: ActionBody });
    const strike = (attacker: string): void => {
      fireEvent.click(screen.getByTestId(`card-${attacker}`));
      fireEvent.click(screen.getByTestId("card-e1"));
    };

    async function board(answers: DailyGame[]): Promise<{ server: ReturnType<typeof serve>; answer: () => void }> {
      const held: ((reply: Reply) => void)[] = [];
      const server = serve(
        () => field(7, [attack(FIRST), attack(SECOND)]),
        (call) => (call.method === "POST" ? new Promise<Reply>((resolve) => held.push(resolve)) : undefined),
      );
      render(<DailyBoard matchId="g-1" />);
      await screen.findByTestId("end-turn", undefined, SLOW);
      return {
        server,
        answer: () => {
          held.shift()?.({ status: 200, body: answers.shift() });
        },
      };
    }

    it("R8852001 goes after the answer, on the answer's seq, in the order taken", async () => {
      const { server, answer } = await board([field(8, [attack(SECOND)]), field(9, [])]);
      strike(FIRST);
      await waitFor(() => { expect(sent(server)).toHaveLength(1); }, SLOW);
      strike(SECOND);
      fireEvent.click(screen.getByTestId("end-turn"));
      expect(sent(server)).toHaveLength(1);
      answer();
      await waitFor(() => { expect(sent(server)).toHaveLength(2); }, SLOW);
      answer();
      await waitFor(() => { expect(sent(server)).toHaveLength(3); }, SLOW);
      expect(sent(server).map(({ after, action }) => ({ after, action }))).toEqual([
        { after: 7, action: attack(FIRST) },
        { after: 8, action: attack(SECOND) },
        { after: 9, action: END_TURN },
      ]);
    });

    it("R8852001 is dropped, with all behind it, when the answer no longer lists it, and a second press of the same counts once", async () => {
      const { server, answer } = await board([field(8, [])]);
      strike(FIRST);
      await waitFor(() => { expect(sent(server)).toHaveLength(1); }, SLOW);
      strike(FIRST);
      strike(SECOND);
      fireEvent.click(screen.getByTestId("end-turn"));
      await act(async () => {
        answer();
        await flush();
      });
      await settle();
      expect(sent(server)).toHaveLength(1);
      strike(FIRST);
      expect(sent(server)).toHaveLength(1);
    });
  });

  it("#3727 End turn automatically waits for the player's move: none is sent while the opponent holds it", async () => {
    // Off here and on in the engine, so the board's Game wants to send it at once.
    writeSettings({ autoEndTurn: false });
    let mine = false;
    const server = serve(
      () => (mine ? dailyGame({ seq: 9 }) : dailyGame({ hasMove: false, legal: [CONCEDE], view: baseView({ active: "p2" }), holds: [] })),
      (call) => {
        if (call.method !== "POST" || (call.body as { action: ActionBody }).action.type !== "concede") return undefined;
        mine = true;
        return refusal(409, "stale", "The game moved on.");
      },
    );
    render(<DailyBoard matchId="g-1" />);
    fireEvent.click(await screen.findByTestId("concede", undefined, SLOW));
    expect(server.to("POST", "/api/daily/games/g-1/actions")).toHaveLength(0);
    fireEvent.click(await screen.findByTestId("concede-confirm", undefined, SLOW));

    await waitFor(() => {
      expect(screen.getByTestId(dailyTestid.board)).toHaveAttribute("data-has-move", "true");
    }, SLOW);
    await waitFor(() => {
      expect(server.to("POST", "/api/daily/games/g-1/actions")).toHaveLength(2);
    }, SLOW);
    const actions = server.to("POST", "/api/daily/games/g-1/actions").map((call) => call.body as { after: number; action: ActionBody });
    // Only the concede went out while the opponent held the move.
    expect(actions[0]?.action).toEqual(CONCEDE);
    expect(actions[1]).toMatchObject({ after: 9, action: { type: "setAutoEndTurn", enabled: false } });
  });

  it("#3841 End turn automatically waits for the mulligan to be over: none is sent during it, and it is sent once it is", async () => {
    writeSettings({ autoEndTurn: false });
    let over = false;
    const server = serve(
      () => (over ? dailyGame({ seq: 9 }) : dailyGame({ view: baseView({ phase: "mulligan" }) })),
      (call) => {
        if (call.method !== "POST" || (call.body as { action: ActionBody }).action.type !== "concede") return undefined;
        over = true;
        return refusal(409, "stale", "The game moved on.");
      },
    );
    render(<DailyBoard matchId="g-1" />);
    fireEvent.click(await screen.findByTestId("concede", undefined, SLOW));
    // Both seats hold the move in the mulligan, so the setting waits.
    expect(server.to("POST", "/api/daily/games/g-1/actions")).toHaveLength(0);
    fireEvent.click(await screen.findByTestId("concede-confirm", undefined, SLOW));

    await waitFor(() => {
      expect(server.to("POST", "/api/daily/games/g-1/actions")).toHaveLength(2);
    }, SLOW);
    const actions = server.to("POST", "/api/daily/games/g-1/actions").map((call) => call.body as { after: number; action: ActionBody });
    expect(actions[0]?.action).toEqual(CONCEDE);
    expect(actions[1]).toMatchObject({ after: 9, action: { type: "setAutoEndTurn", enabled: false } });
  });

  it("#3841 End turn automatically goes out just before the player's own mulligan answer, so it is in the game before the first turn", async () => {
    writeSettings({ autoEndTurn: false });
    const hand = [card({ instanceId: "h1", defId: "core-002" }), card({ instanceId: "h2", defId: "core-019" })];
    const mulliganView = baseView({
      turn: 0,
      phase: "mulligan",
      you: emptySide("p1", { hand }),
      opponent: emptySide("p2", { hand: { count: 4 } }),
      pending: pendingFor(
        "mulligan",
        hand.map((c) => ({ key: c.instanceId, label: c.defId, instanceId: c.instanceId })),
        { min: 0, max: hand.length, prompt: "Choose the cards to keep; the rest are returned and redrawn" },
      ),
      mulligan: { youReady: false, opponentReady: false },
    });
    let seq = 7;
    const server = serve(
      () => dailyGame({ seq, view: mulliganView }),
      (call) => {
        if (call.method !== "POST") return undefined;
        seq += 1;
        return { status: 200, body: dailyGame({ seq, view: mulliganView }) };
      },
    );
    render(<DailyBoard matchId="g-1" />);
    fireEvent.click(await screen.findByTestId("prompt-submit", undefined, SLOW));

    await waitFor(() => {
      expect(server.to("POST", "/api/daily/games/g-1/actions")).toHaveLength(2);
    }, SLOW);
    const actions = server.to("POST", "/api/daily/games/g-1/actions").map((call) => call.body as { after: number; action: ActionBody });
    expect(actions[0]).toMatchObject({ after: 7, action: { type: "setAutoEndTurn", enabled: false } });
    expect(actions[1]).toMatchObject({ after: 8, action: { type: "mulligan", keep: ["h1", "h2"] } });
  });

  it("#3727 Next game appears once the move has passed on and another game waits, and opens it", async () => {
    const after = dailyGame({ seq: 8, hasMove: false, legal: [CONCEDE], view: baseView({ active: "p2" }), nextGame: "g-2" });
    serve(dailyGame, (call) => (call.method === "POST" ? { status: 200, body: after } : undefined));
    render(<DailyBoard matchId="g-1" />);

    fireEvent.click(await screen.findByTestId("end-turn", undefined, SLOW));
    expect(screen.queryByTestId(dailyTestid.nextGame)).toBeNull();
    const next = await screen.findByTestId(dailyTestid.nextGame, undefined, SLOW);
    fireEvent.click(next);
    expect(window.location.pathname).toBe("/daily/g-2");
  });

  it("#3727 no Next game while the move is the player's, even with another game waiting", async () => {
    serve(() => dailyGame({ nextGame: "g-2" }));
    render(<DailyBoard matchId="g-1" />);
    await screen.findByTestId("end-turn", undefined, SLOW);
    expect(screen.queryByTestId(dailyTestid.nextGame)).toBeNull();
  });

  it("#3727 a stale board reads the game again and says nothing; another refusal says the server's words", async () => {
    let refuse: Reply = refusal(409, "stale", "The game moved on.");
    const server = serve(dailyGame, (call) => (call.method === "POST" ? refuse : undefined));
    render(<DailyBoard matchId="g-1" />);

    fireEvent.click(await screen.findByTestId("end-turn", undefined, SLOW));
    await waitFor(() => {
      expect(server.to("GET", "/api/daily/games/g-1")).toHaveLength(2);
    }, SLOW);
    expect(screen.queryByTestId("action-error")).toBeNull();

    refuse = refusal(409, "time_up", "This move's time ran out.");
    await waitFor(() => {
      expect(screen.getByTestId("end-turn")).toBeEnabled();
    }, SLOW);
    fireEvent.click(screen.getByTestId("end-turn"));
    expect(await screen.findByTestId("action-error", undefined, SLOW)).toHaveTextContent("This move's time ran out.");
    await waitFor(() => {
      expect(server.to("GET", "/api/daily/games/g-1")).toHaveLength(3);
    }, SLOW);
  });

  it("#3727 the clock says Their move while the opponent holds it", async () => {
    const { MS_PER_HOUR } = dailyConstants();
    const now = Date.now();
    serve(() =>
      dailyGame({
        hasMove: false,
        legal: [CONCEDE],
        view: baseView({ active: "p2" }),
        holds: [{ player: "p2", key: "turn:active", since: now, deadline: now + 2 * MS_PER_HOUR + MS_PER_HOUR / 2 }],
      }),
    );
    render(<DailyBoard matchId="g-1" />);
    const clock = await screen.findByTestId(dailyTestid.clock, undefined, SLOW);
    expect(clock).toHaveTextContent("Their move · 2 h left");
    expect(clock).toHaveAttribute("data-holder", "opponent");
    expect(clock).toHaveAttribute("data-urgent", "true");
  });

  it.each([
    ["p2", "Lost on time"],
    ["p1", "Won on time"],
  ] as const)("#3727 a game whose move ran out (won by %s) says %s", async (winner, words) => {
    const over: PlayerView = baseView({ result: { winner, reason: "disconnect" } });
    serve(() => dailyGame({ view: over, over: true, lostOnTime: true, hasMove: false, legal: [], holds: [] }));
    render(<DailyBoard matchId="g-1" />);
    const result = await screen.findByTestId("result-overlay", undefined, SLOW);
    expect(result).toHaveAttribute("data-reason", "disconnect");
    expect(result).toHaveTextContent(words);
    expect(result).not.toHaveTextContent("left the match");
    expect(screen.queryByTestId(dailyTestid.clock)).toBeNull();
  });

  it("R3727003 a KY's Competition question shows no 60-second countdown, only the move's daily clock", async () => {
    const options = [
      { key: "mode:A", label: "285" },
      { key: "mode:B", label: "295" },
      { key: "none", label: "Stop" },
    ];
    serve(() =>
      dailyGame({ view: baseView({ pending: pendingFor("answer", options, { prompt: "482 − 197 = ?", streak: 0 }) }), legal: [] }),
    );
    render(<DailyBoard matchId="g-1" />);
    await screen.findByTestId("prompt-streak", undefined, SLOW);
    expect(screen.queryByTestId("prompt-sequence-clock")).toBeNull();
    expect(screen.getByTestId(dailyTestid.clock)).toBeInTheDocument();
  });

  it("#3727 a finished game's Rematch sends its opponent a daily challenge at the same mode and time", async () => {
    const over: PlayerView = baseView({ result: { winner: "p1", reason: "concede" } });
    const server = serve(
      () => dailyGame({ view: over, over: true, hasMove: false, legal: [], holds: [], mode: "random", perMoveDays: 7 }),
      (call) => {
        if (call.method === "GET" && call.path === "/api/decks") return { status: 200, body: { decks: [] } };
        if (call.method === "POST" && call.path === "/api/daily/challenges") return { status: 201, body: { id: "ch-re" } };
        return undefined;
      },
    );
    render(<DailyBoard matchId="g-1" />);
    await screen.findByTestId("result-overlay", undefined, SLOW);
    fireEvent.click(screen.getByTestId(dailyTestid.rematch));
    const dialog = await screen.findByTestId(dailyTestid.dialog, undefined, SLOW);
    expect(dialog).toHaveTextContent("A new daily challenge to Opp#7, at the same mode and time per move.");
    expect(within(dialog).queryByTestId(dailyTestid.mode)).toBeNull();
    expect(within(dialog).queryByTestId(dailyTestid.perMove)).toBeNull();
    expect(within(dialog).queryByTestId(dailyTestid.friend)).toBeNull();
    await waitFor(() => {
      expect(within(dialog).getByTestId(dailyTestid.send)).toBeEnabled();
    }, SLOW);
    fireEvent.click(within(dialog).getByTestId(dailyTestid.send));
    await waitFor(() => {
      expect(server.to("POST", "/api/daily/challenges")).toHaveLength(1);
    }, SLOW);
    expect(server.to("POST", "/api/daily/challenges")[0]?.body).toEqual({ friendId: "o-1", mode: "random", perMoveDays: 7 });
    expect(server.to("GET", "/api/friends")).toHaveLength(0);
    await waitFor(() => {
      expect(window.location.pathname).toBe("/daily");
    }, SLOW);
  });

  it("R9176000 a Best of 1 rematch opens on the remembered deck, and keeps the deck it sends but not the mode", async () => {
    window.localStorage.setItem(CHALLENGE_CHOICE_KEY, JSON.stringify({ mode: "random", deckId: "d-two", trioId: null }));
    const decks = ["d-one", "d-two", "d-three"].map((id) => ({
      id,
      name: `Deck ${id}`,
      cards: Array.from({ length: DECK_SIZE }, (_, index) => `card-${String(index)}`),
      catalogVersion: "v1",
      portrait: null,
      createdAt: 0,
      updatedAt: 0,
    }));
    const over: PlayerView = baseView({ result: { winner: "p1", reason: "concede" } });
    const server = serve(
      () => dailyGame({ view: over, over: true, hasMove: false, legal: [], holds: [], mode: "bo1", perMoveDays: 7 }),
      (call) => {
        if (call.method === "GET" && call.path === "/api/decks") return { status: 200, body: { decks } };
        if (call.method === "POST" && call.path === "/api/daily/challenges") return { status: 201, body: { id: "ch-re" } };
        return undefined;
      },
    );
    render(<DailyBoard matchId="g-1" />);
    await screen.findByTestId("result-overlay", undefined, SLOW);
    fireEvent.click(screen.getByTestId(dailyTestid.rematch));
    const dialog = await screen.findByTestId(dailyTestid.dialog, undefined, SLOW);
    const deck = await within(dialog).findByTestId<HTMLSelectElement>(dailyTestid.deck, undefined, SLOW);
    expect(deck.value).toBe("d-two");
    fireEvent.change(deck, { target: { value: "d-three" } });
    await waitFor(() => {
      expect(within(dialog).getByTestId(dailyTestid.send)).toBeEnabled();
    }, SLOW);
    fireEvent.click(within(dialog).getByTestId(dailyTestid.send));
    await waitFor(() => {
      expect(window.location.pathname).toBe("/daily");
    }, SLOW);
    expect(server.to("POST", "/api/daily/challenges")[0]?.body).toEqual({ friendId: "o-1", mode: "bo1", deckId: "d-three", perMoveDays: 7 });
    expect(readChallengeChoice()).toEqual({ mode: "random", deckId: "d-three", trioId: null });
  });

  it("a refused rematch's alert goes when the lean changes, with no new challenge attempted", async () => {
    const over: PlayerView = baseView({ result: { winner: "p1", reason: "concede" } });
    const server = serve(
      () => dailyGame({ view: over, over: true, hasMove: false, legal: [], holds: [], mode: "random", perMoveDays: 7 }),
      (call) => {
        if (call.method === "GET" && call.path === "/api/decks") return { status: 200, body: { decks: [] } };
        if (call.method === "POST" && call.path === "/api/daily/challenges") return refusal(409, "not-friends", "You are not friends with them.");
        return undefined;
      },
    );
    render(<DailyBoard matchId="g-1" />);
    await screen.findByTestId("result-overlay", undefined, SLOW);
    fireEvent.click(screen.getByTestId(dailyTestid.rematch));
    const dialog = await screen.findByTestId(dailyTestid.dialog, undefined, SLOW);
    const refused = async (sent: number): Promise<void> => {
      await waitFor(() => {
        expect(within(dialog).getByTestId(dailyTestid.send)).toBeEnabled();
      }, SLOW);
      fireEvent.click(within(dialog).getByTestId(dailyTestid.send));
      expect(await within(dialog).findByTestId(dailyTestid.dialogError, undefined, SLOW)).toHaveTextContent("You are not friends with them.");
      expect(server.to("POST", "/api/daily/challenges")).toHaveLength(sent);
    };
    await refused(1);
    await refused(2);
    fireEvent.change(await within(dialog).findByTestId(dailyTestid.lean, undefined, SLOW), { target: { value: "newest" } });
    expect(within(dialog).queryByTestId(dailyTestid.dialogError)).toBeNull();
    expect(server.to("POST", "/api/daily/challenges")).toHaveLength(2);
  });

  it("R6542000 a rematch's Cancel is disabled while the challenge is out and nothing navigates", async () => {
    const over: PlayerView = baseView({ result: { winner: "p1", reason: "concede" } });
    let answer: (reply: Reply) => void = () => undefined;
    const held = new Promise<Reply>((resolve) => {
      answer = resolve;
    });
    const server = serve(
      () => dailyGame({ view: over, over: true, hasMove: false, legal: [], holds: [], mode: "random", perMoveDays: 7 }),
      (call) => {
        if (call.method === "GET" && call.path === "/api/decks") return { status: 200, body: { decks: [] } };
        if (call.method === "POST" && call.path === "/api/daily/challenges") return held;
        return undefined;
      },
    );
    render(<DailyBoard matchId="g-1" />);
    await screen.findByTestId("result-overlay", undefined, SLOW);
    fireEvent.click(screen.getByTestId(dailyTestid.rematch));
    const dialog = await screen.findByTestId(dailyTestid.dialog, undefined, SLOW);
    await waitFor(() => {
      expect(within(dialog).getByTestId(dailyTestid.send)).toBeEnabled();
    }, SLOW);
    fireEvent.click(within(dialog).getByTestId(dailyTestid.send));
    await waitFor(() => {
      expect(server.to("POST", "/api/daily/challenges")).toHaveLength(1);
    }, SLOW);
    expect(within(dialog).getByTestId(dailyTestid.close)).toBeDisabled();
    fireEvent.click(within(dialog).getByTestId(dailyTestid.close));
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.getByTestId(dailyTestid.dialog)).toBeInTheDocument();
    expect(window.location.pathname).toBe("/daily/g-1");

    await act(async () => {
      answer({ status: 201, body: { id: "ch-re" } });
      await held;
    });
    await waitFor(() => {
      expect(window.location.pathname).toBe("/daily");
    }, SLOW);
  });

  it("#3727 a game on an older card version says so", async () => {
    serve(() => dailyGame({ olderCatalog: true }));
    render(<DailyBoard matchId="g-1" />);
    expect(await screen.findByTestId(dailyTestid.olderCatalog, undefined, SLOW)).toHaveTextContent(
      "This game plays on the card version it started on, an older one than today's.",
    );
  });

  it("R7364000 a daily game that didn't load keeps Try again and Back to daily games", async () => {
    serve(dailyGame, (call) => (call.method === "GET" ? refusal(404, "not_found", "No such game.") : undefined));
    render(<DailyBoard matchId="g-1" />);
    const words = await screen.findByTestId(dailyTestid.boardError, undefined, SLOW);
    const root = expectLoadFailed(words, "This daily game didn't load.");
    expect(root).toHaveAttribute("role", "status");
    expect(root).not.toHaveClass("failed-state--compact");
    expect(within(root).getByTestId(dailyTestid.boardRetry)).toHaveTextContent("Try again");
    expect(within(root).getByTestId(dailyTestid.backToList)).toHaveTextContent("Back to daily games");
  });

  it("#3727 a failed read offers Try again, which reads the game", async () => {
    let fail = true;
    const server = serve(dailyGame, (call) => (call.method === "GET" && fail ? refusal(404, "not_found", "No such game.") : undefined));
    render(<DailyBoard matchId="g-1" />);
    expect(await screen.findByTestId(dailyTestid.boardError, undefined, SLOW)).toHaveTextContent("No such game.");
    fail = false;
    fireEvent.click(screen.getByTestId(dailyTestid.boardRetry));
    await screen.findByTestId("end-turn", undefined, SLOW);
    expect(server.to("GET", "/api/daily/games/g-1")).toHaveLength(2);
  });
});

describe("R8750001 a daily board draws the cards of the version its game is pinned to", () => {
  // Surge Alloy gained Disenchant in v0.8.9e, so a game pinned before it must not read today's text.
  it.each([
    { pinned: "v0.8.8e", older: true, disenchants: false },
    { pinned: catalogVersion(), older: false, disenchants: true },
  ])("R8750001 a game pinned to $pinned draws Surge Alloy as that version printed it", async ({ pinned, older, disenchants }) => {
    const view = baseView({ you: emptySide("p1", { hand: [card({ instanceId: "sa1", defId: "stinkyscapeplus-045", cost: 1 })] }) });
    serve(() => dailyGame({ catalogVersion: pinned, olderCatalog: older, view }));
    render(<DailyBoard matchId="g-1" />);

    const face = await screen.findByTestId("hand-card-sa1", undefined, SLOW);
    expect(face).toHaveTextContent("Give a Unit Windfury.");
    if (disenchants) expect(face).toHaveTextContent("Disenchant");
    else expect(face).not.toHaveTextContent("Disenchant");
  });
});

function forecastEntry(attackerId: string, targetId: string, fields: Partial<AttackForecast>): AttackForecast {
  return {
    attackerId,
    targetId,
    dealt: 0,
    taken: 0,
    kills: false,
    survives: true,
    pops: false,
    attackerSize: 0,
    targetSize: 0,
    ...fields,
  };
}

describe("R3855000 a daily board shows what every table shows", () => {
  const steps = foldedReplaySteps();

  it("R3855000 the opponent's hero reads the opponent's username", async () => {
    serve(dailyGame);
    render(<DailyBoard matchId="g-1" />);
    const opponent = await screen.findByTestId("hero-opponent", undefined, SLOW);
    expect(opponent.querySelector(".hero-seat")).toHaveTextContent("Opp#7");
    expect(screen.getByTestId("hero-you").querySelector(".hero-seat")).toHaveTextContent("You");
  });

  it("R3855000 the board rail lists the modifiers the view holds", async () => {
    const view = baseView();
    serve(() =>
      dailyGame({ view: { ...view, you: { ...view.you, modifiers: yourModifiers }, opponent: { ...view.opponent, modifiers: opponentModifiers } } }),
    );
    render(<DailyBoard matchId="g-1" />);
    const chip = await screen.findByTestId(modifierListTestid.chip, undefined, SLOW);
    expect(chip).toHaveAttribute("data-count", String(yourModifiers.length + opponentModifiers.length));
    fireEvent.click(chip);
    const panel = screen.getByTestId(modifierListTestid.panel);
    for (const modifier of [...yourModifiers, ...opponentModifiers]) expect(panel).toHaveTextContent(modifier.label);
    expect(Array.from(panel.querySelectorAll(".modifier-list__who"), (who) => who.textContent)).toEqual(["You", "Opponent"]);
  });

  describe("an aimed attack", () => {
    const POINTER_SPOT = { clientX: 10, clientY: 10 };
    let under: Element[] = [];

    /** null: bare board; the hovered-target reader runs on the move. */
    function hover(element: Element | null): void {
      under = element === null ? [] : [element];
      fireEvent.pointerMove(window, POINTER_SPOT);
    }

    beforeEach(() => {
      under = [];
      document.elementsFromPoint = (() => under) as Document["elementsFromPoint"];
      resetAudioSettingsForTests();
      setAudioEngineForTests(fakeAudioEngine({ contextsCreated: vi.fn<AudioEngine["contextsCreated"]>(() => 1) }));
    });

    afterEach(() => {
      setAudioEngineForTests(null);
      delete (document as Partial<Document>).elementsFromPoint;
      document.documentElement.removeAttribute("data-dragging");
      resetAudioSettingsForTests();
    });

    it("R3855000 selecting an attacker and hovering its target shows the forecast's damage", async () => {
      const view = baseView({
        you: emptySide("p1", { units: [unit("p1", { instanceId: "u1", defId: "core-066" }), null, null, null, null] }),
        opponent: emptySide("p2", { hand: { count: 3 }, units: [unit("p2", { instanceId: "e1", defId: "core-055" }), null, null, null, null] }),
      });
      const forecast: CombatForecast = {
        attacks: [
          forecastEntry("u1", "e1", { dealt: 2, taken: 3, kills: true, survives: false, pops: true }),
          forecastEntry("u1", "hero-p2", { dealt: 2 }),
        ],
        lethal: false,
      };
      serve(() =>
        dailyGame({
          view,
          legal: [{ type: "attack", attackerId: "u1", targetId: "e1" }, { type: "attack", attackerId: "u1", targetId: "hero-p2" }, END_TURN, CONCEDE],
          forecast,
        }),
      );
      render(<DailyBoard matchId="g-1" />);
      fireEvent.click(await screen.findByTestId("card-u1", undefined, SLOW));
      expect(screen.queryAllByTestId(/^outcome-/)).toEqual([]);

      hover(screen.getByTestId("card-e1"));
      const target = screen.getByTestId("outcome-card-e1");
      expect(target).toHaveAttribute("data-dealt", "2");
      expect(target.querySelector(".fx-splat")).toHaveAttribute("data-amount", "−2");
      expect(screen.getByTestId("outcome-taken-card-u1")).toHaveAttribute("data-taken", "3");

      hover(null);
      expect(screen.queryAllByTestId(/^outcome-/)).toEqual([]);
    });
  });

  describe("a finished game's result", () => {
    const finished = (): DailyGame =>
      dailyGame({ view: baseView({ result: { winner: "p1", reason: "concede" } }), over: true, hasMove: false, legal: [], holds: [] });

    it("R3855000 holds Watch the replay, which opens the game's replay and returns to the board", async () => {
      const server = serve(finished, (call) => {
        if (call.method !== "GET" || call.path !== "/api/replays/g-1") return undefined;
        const from = Number(call.query.get("from") ?? "0");
        const count = Number(call.query.get("count") ?? "1");
        return { status: 200, body: { matchId: "g-1", from, steps: steps.slice(from, from + count), total: steps.length } };
      });
      render(<DailyBoard matchId="g-1" />);
      await screen.findByTestId("result-overlay", undefined, SLOW);

      fireEvent.click(screen.getByTestId(dailyTestid.watchReplay));
      expect(await screen.findByTestId(replayTestid.player, undefined, SLOW)).toHaveAttribute("data-step", "0");
      const first = server.to("GET", "/api/replays/g-1")[0];
      expect(first?.query.get("from")).toBe("0");
      expect(first?.headers.authorization).toBe("Bearer tok-daily-board");
      expect(screen.getByTestId("hero-opponent").querySelector(".hero-seat")).toHaveTextContent("Opp#7");

      fireEvent.click(screen.getByTestId(replayTestid.back));
      expect(await screen.findByTestId(dailyTestid.watchReplay, undefined, SLOW)).toBeInTheDocument();
      expect(screen.queryByTestId(replayTestid.player)).toBeNull();
    });

    it("R4619000 one Back on a finished daily game's replay returns to its result on /daily/:id", async () => {
      at(paths.daily);
      window.history.pushState(null, "", paths.dailyGame("g-1"));
      serve(finished, (call) => {
        if (call.method !== "GET" || call.path !== "/api/replays/g-1") return undefined;
        const from = Number(call.query.get("from") ?? "0");
        const count = Number(call.query.get("count") ?? "1");
        return { status: 200, body: { matchId: "g-1", from, steps: steps.slice(from, from + count), total: steps.length } };
      });
      render(<DailyBoard matchId="g-1" />);
      await screen.findByTestId("result-overlay", undefined, SLOW);
      fireEvent.click(screen.getByTestId(dailyTestid.watchReplay));
      expect(await screen.findByTestId(replayTestid.player, undefined, SLOW)).toHaveAttribute("data-step", "0");

      await pressBack();
      expect(await screen.findByTestId(dailyTestid.watchReplay, undefined, SLOW)).toBeInTheDocument();
      expect(screen.queryByTestId(replayTestid.player)).toBeNull();
      expect(window.location.pathname).toBe(paths.dailyGame("g-1"));
    });

    it("R4742000 a finished game's result offers Main menu after Back to daily games, which goes to Play", async () => {
      serve(finished);
      render(<DailyBoard matchId="g-1" />);
      const overlay = await screen.findByTestId("result-overlay", undefined, SLOW);

      const back = within(overlay).getByTestId(dailyTestid.backToList);
      const menu = within(overlay).getByTestId(dailyTestid.mainMenu);
      expect(menu).toHaveTextContent("Main menu");
      expect(menu.parentElement).toBe(back.parentElement);
      expect(back.compareDocumentPosition(menu) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
      expect(back).toHaveTextContent("Back to daily games");

      fireEvent.click(menu);
      await waitFor(() => {
        expect(window.location.pathname).toBe("/play");
      });
    });

    it("R3855000 a voided game's result offers no replay", async () => {
      serve(() => dailyGame({ ...finished(), view: baseView({ result: { winner: "draw", reason: "voided" } }) }));
      render(<DailyBoard matchId="g-1" />);
      await screen.findByTestId("result-overlay", undefined, SLOW);
      expect(screen.getByTestId(dailyTestid.rematch)).toBeInTheDocument();
      expect(screen.queryByTestId(dailyTestid.watchReplay)).toBeNull();
    });
  });
});

describe("R3840000 the open daily board reads a game that ended", () => {
  const GAME = "/api/daily/games/g-1";

  it("R3840000 a game the opponent ends on their own move shows as ended on the slow read, and is read no more", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    let ended = false;
    const running = dailyGame({ hasMove: false, legal: [CONCEDE], view: baseView({ active: "p2" }), holds: [] });
    const over = dailyGame({
      seq: 8,
      over: true,
      hasMove: false,
      legal: [],
      holds: [],
      view: baseView({ active: "p2", result: { winner: "p1", reason: "concede" } }),
    });
    const server = serve(() => (ended ? over : running));
    render(<DailyBoard matchId="g-1" />);
    await screen.findByTestId("concede", undefined, SLOW);
    expect(screen.queryByTestId("result-overlay")).toBeNull();
    const reads = server.to("GET", GAME).length;

    ended = true;
    await act(async () => {
      await vi.advanceTimersByTimeAsync(DAILY_REREAD_MS);
    });
    await screen.findByTestId("result-overlay", undefined, SLOW);
    expect(server.to("GET", GAME)).toHaveLength(reads + 1);

    await act(async () => {
      await vi.advanceTimersByTimeAsync(DAILY_REREAD_MS);
    });
    await flush();
    expect(server.to("GET", GAME)).toHaveLength(reads + 1);
  });

  it("R3840000 a game the opponent concedes while the move is the player's shows as ended when the tab shows again, and a hidden tab reads nothing", async () => {
    let ended = false;
    const over = dailyGame({
      seq: 8,
      over: true,
      hasMove: false,
      legal: [],
      holds: [],
      view: baseView({ result: { winner: "p1", reason: "concede" } }),
    });
    const server = serve(() => (ended ? over : dailyGame()));
    render(<DailyBoard matchId="g-1" />);
    await screen.findByTestId("end-turn", undefined, SLOW);
    const reads = server.to("GET", GAME).length;

    ended = true;
    act(() => {
      setVisibility("hidden");
    });
    await flush();
    expect(server.to("GET", GAME)).toHaveLength(reads);

    act(() => {
      setVisibility("visible");
    });
    await screen.findByTestId("result-overlay", undefined, SLOW);
    expect(server.to("GET", GAME)).toHaveLength(reads + 1);
  });
});

describe("R6544000 the open daily board reads a game that ended while the move was the player's", () => {
  const GAME = "/api/daily/games/g-1";

  const SOCIAL = { incoming: [], outgoing: [], unread: {} };

  it("R6544000 a drop in dailyWaiting while the board holds the move reads the game again and shows it as over", async () => {
    let ended = false;
    let waiting = 1;
    const over = dailyGame({
      seq: 8,
      over: true,
      hasMove: false,
      legal: [],
      holds: [],
      view: baseView({ result: { winner: "p1", reason: "concede" } }),
    });
    const server = stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/social") {
        return { status: 200, body: { ...SOCIAL, dailyWaiting: waiting } };
      }
      if (call.method === "GET" && call.path === GAME) {
        return { status: 200, body: ended ? over : dailyGame() };
      }
      return undefined;
    });
    render(<BoardWithPoll />);
    await screen.findByTestId("end-turn", undefined, SLOW);
    await waitFor(() => {
      expect(server.to("GET", "/api/social").length).toBeGreaterThan(0);
    }, SLOW);
    const reads = server.to("GET", GAME).length;

    ended = true;
    waiting = 0;
    act(() => {
      reloadSocial();
    });
    await screen.findByTestId("result-overlay", undefined, SLOW);
    expect(server.to("GET", GAME)).toHaveLength(reads + 1);
  });

  it("R6544000 a rise in dailyWaiting while the board holds the move reads nothing", async () => {
    let waiting = 1;
    const server = stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/social") {
        return { status: 200, body: { ...SOCIAL, dailyWaiting: waiting } };
      }
      if (call.method === "GET" && call.path === GAME) return { status: 200, body: dailyGame() };
      return undefined;
    });
    render(<BoardWithPoll />);
    await screen.findByTestId("end-turn", undefined, SLOW);
    await waitFor(() => {
      expect(server.to("GET", "/api/social").length).toBeGreaterThan(0);
    }, SLOW);
    const reads = server.to("GET", GAME).length;
    const socialReads = server.to("GET", "/api/social").length;

    waiting = 2;
    act(() => {
      reloadSocial();
    });
    await waitFor(() => {
      expect(server.to("GET", "/api/social")).toHaveLength(socialReads + 1);
    }, SLOW);
    await flush();
    expect(server.to("GET", GAME)).toHaveLength(reads);
    expect(screen.queryByTestId("result-overlay")).toBeNull();
  });

  it("R6544000 a drop while the board's own action is in flight reads nothing until the action answers", async () => {
    let waiting = 1;
    let releaseAction: ((reply: Reply) => void) | null = null;
    const after = dailyGame({ seq: 8, hasMove: false, legal: [CONCEDE], view: baseView({ active: "p2" }), holds: [] });
    const server = stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/social") {
        return { status: 200, body: { ...SOCIAL, dailyWaiting: waiting } };
      }
      if (call.method === "GET" && call.path === GAME) return { status: 200, body: dailyGame() };
      if (call.method === "POST" && call.path === `${GAME}/actions`) {
        return new Promise<Reply>((resolve) => {
          releaseAction = resolve;
        });
      }
      return undefined;
    });
    render(<BoardWithPoll />);
    fireEvent.click(await screen.findByTestId("end-turn", undefined, SLOW));
    await waitFor(() => {
      expect(server.to("POST", `${GAME}/actions`)).toHaveLength(1);
    }, SLOW);
    await waitFor(() => {
      expect(server.to("GET", "/api/social").length).toBeGreaterThan(0);
    }, SLOW);
    const reads = server.to("GET", GAME).length;
    const socialReads = server.to("GET", "/api/social").length;

    waiting = 0;
    act(() => {
      reloadSocial();
    });
    await waitFor(() => {
      expect(server.to("GET", "/api/social")).toHaveLength(socialReads + 1);
    }, SLOW);
    await flush();
    expect(server.to("GET", GAME)).toHaveLength(reads);

    await act(async () => {
      releaseAction?.({ status: 200, body: after });
    });
    await waitFor(() => {
      expect(screen.getByTestId(dailyTestid.board)).toHaveAttribute("data-has-move", "false");
    }, SLOW);
    await flush();
    expect(server.to("GET", GAME)).toHaveLength(reads);
  });
});

describe("R3934000 a finished game whose moves are no longer kept", () => {
  const GAME = "/api/daily/games/g-1";

  it("R3934000 opens as its result with both heroes' life, when it ended and the moves-gone line, and no board", async () => {
    const game = expiredGame();
    const server = serve(() => game);
    render(<DailyBoard matchId="g-1" />);

    const panel = await screen.findByTestId(dailyTestid.expired, undefined, SLOW);
    const result = within(panel).getByTestId(dailyTestid.expiredResult);
    expect(result).toHaveTextContent("Win");
    expect(result).toHaveAttribute("data-outcome", "win");
    expect(panel).toHaveTextContent("You 7 – 0 Opponent");
    expect(panel).toHaveTextContent("vs Opp#7");
    expect(panel).toHaveTextContent("Turn 12");
    expect(panel).toHaveTextContent(`Ended ${formatDateTime(game.endedAt ?? 0, { dateStyle: "medium", timeStyle: "short" })}`);
    expect(panel, "no seconds").not.toHaveTextContent(/\d:\d\d:\d\d/u);
    expect(panel).toHaveTextContent("This game's moves are no longer kept, so it can't be shown or replayed.");
    for (const absent of ["result-overlay", "end-turn", dailyTestid.board, dailyTestid.clock, dailyTestid.watchReplay, dailyTestid.rematch]) {
      expect(screen.queryByTestId(absent)).toBeNull();
    }
    expect(server.to("GET", GAME)).toHaveLength(1);
    expect(server.to("POST", `${GAME}/actions`)).toHaveLength(0);
  });

  it.each([
    [{ outcome: "loss", reason: "disconnect" }, "Lost on time"],
    [{ outcome: "win", reason: "disconnect" }, "Won on time"],
  ] as const)("R3934000 a game %j says %s", async (result, words) => {
    serve(() => expiredGame({ result }));
    render(<DailyBoard matchId="g-1" />);

    const shown = await screen.findByTestId(dailyTestid.expiredResult, undefined, SLOW);
    expect(shown).toHaveTextContent(words);
    expect(shown).toHaveAttribute("data-outcome", result.outcome);
  });

  it("R3934000 Back to daily games returns to the list", async () => {
    serve(() => expiredGame());
    render(<DailyBoard matchId="g-1" />);

    fireEvent.click(await screen.findByTestId(dailyTestid.backToList, undefined, SLOW));

    await waitFor(() => {
      expect(window.location.pathname).toBe("/daily");
    });
  });

  it("R4742000 an expired game's result offers Main menu beside Back to daily games", async () => {
    serve(() => expiredGame());
    render(<DailyBoard matchId="g-1" />);

    const panel = await screen.findByTestId(dailyTestid.expired, undefined, SLOW);
    const menu = within(panel).getByTestId(dailyTestid.mainMenu);
    expect(menu).toHaveTextContent("Main menu");
    expect(menu.parentElement).toBe(within(panel).getByTestId(dailyTestid.backToList).parentElement);

    fireEvent.click(menu);
    await waitFor(() => {
      expect(window.location.pathname).toBe("/play");
    });
  });

  it("R3934000 a game that reads as expired after it showed a board is read no more", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    let purged = false;
    const running = dailyGame({ hasMove: false, legal: [CONCEDE], view: baseView({ active: "p2" }), holds: [] });
    const server = serve(() => (purged ? expiredGame() : running));
    render(<DailyBoard matchId="g-1" />);
    await screen.findByTestId("concede", undefined, SLOW);
    const reads = server.to("GET", GAME).length;

    purged = true;
    await act(async () => {
      await vi.advanceTimersByTimeAsync(DAILY_REREAD_MS);
    });
    await screen.findByTestId(dailyTestid.expired, undefined, SLOW);
    expect(screen.queryByTestId("concede")).toBeNull();
    expect(server.to("GET", GAME)).toHaveLength(reads + 1);

    await act(async () => {
      await vi.advanceTimersByTimeAsync(2 * DAILY_REREAD_MS);
    });
    await flush();
    expect(server.to("GET", GAME)).toHaveLength(reads + 1);
  });
});

it.each([
  ["expired", () => serve(() => expiredGame()), "button-primary"],
  ["failed to load", () => serve(dailyGame, () => refusal(404, "not_found", "No such game.")), null],
  ["finished", () => serve(() => dailyGame({ view: baseView({ result: { winner: "p1", reason: "concede" } }), over: true, hasMove: false, legal: [], holds: [] })), null],
] as const)("#10772 Back to daily games on a board that is %s keeps its look and goes to the list", async (_state, open, look) => {
  open();
  render(<DailyBoard matchId="g-1" />);

  const back = await screen.findByTestId(dailyTestid.backToList, undefined, SLOW);
  expect(back.textContent).toBe("Back to daily games");
  expect(back).toHaveAttribute("data-route", "/daily");
  expect(back.getAttribute("class")).toBe(look);

  fireEvent.click(back);
  await waitFor(() => {
    expect(window.location.pathname).toBe("/daily");
  });
});

describe("R4621000 a finished game whose opponent deleted their account", () => {
  const steps = foldedReplaySteps();
  const GONE = { profileId: "", username: "" };
  const finished = (): DailyGame =>
    dailyGame({ view: baseView({ result: { winner: "p1", reason: "concede" } }), over: true, hasMove: false, legal: [], holds: [], opponent: GONE });

  it("R4621000 names them a deleted account on the board and offers no Rematch", async () => {
    serve(finished);
    render(<DailyBoard matchId="g-1" />);
    await screen.findByTestId("result-overlay", undefined, SLOW);

    expect(screen.getByTestId("hero-opponent").querySelector(".hero-seat")).toHaveTextContent("a deleted account");
    expect(screen.queryByTestId(dailyTestid.rematch)).toBeNull();
    expect(screen.getByTestId(dailyTestid.watchReplay)).toBeInTheDocument();
    expect(screen.getByTestId(dailyTestid.backToList)).toBeInTheDocument();
  });

  it("R4621000 its replay names them a deleted account", async () => {
    serve(finished, (call) => {
      if (call.method !== "GET" || call.path !== "/api/replays/g-1") return undefined;
      const from = Number(call.query.get("from") ?? "0");
      const count = Number(call.query.get("count") ?? "1");
      return { status: 200, body: { matchId: "g-1", from, steps: steps.slice(from, from + count), total: steps.length } };
    });
    render(<DailyBoard matchId="g-1" />);
    await screen.findByTestId("result-overlay", undefined, SLOW);

    fireEvent.click(screen.getByTestId(dailyTestid.watchReplay));
    expect(await screen.findByTestId(replayTestid.player, undefined, SLOW)).toHaveAttribute("data-step", "0");
    expect(screen.getByTestId("hero-opponent").querySelector(".hero-seat")).toHaveTextContent("a deleted account");
  });

  it("R4621000 a game whose moves are no longer kept reads vs a deleted account", async () => {
    serve(() => expiredGame({ opponent: GONE }));
    render(<DailyBoard matchId="g-1" />);

    const panel = await screen.findByTestId(dailyTestid.expired, undefined, SLOW);
    expect(panel).toHaveTextContent("vs a deleted account");
  });
});

describe("#4846 the board never goes backwards", () => {
  const GAME = "/api/daily/games/g-1";

  it("#4846 a read already out when End turn is sent lands after its answer and is dropped", async () => {
    let gets = 0;
    let releaseReread: ((reply: Reply) => void) | null = null;
    const server = stubServer((call) => {
      if (call.method === "GET" && call.path === GAME) {
        gets += 1;
        if (gets === 1) return { status: 200, body: dailyGame({ seq: 5 }) };
        return new Promise<Reply>((resolve) => {
          releaseReread = resolve;
        });
      }
      if (call.method === "POST" && call.path === `${GAME}/actions`) {
        return {
          status: 200,
          body: dailyGame({ seq: 6, hasMove: false, legal: [CONCEDE], view: baseView({ active: "p2" }), holds: [] }),
        };
      }
      return undefined;
    });
    render(<DailyBoard matchId="g-1" />);

    const endTurn = await screen.findByTestId("end-turn", undefined, SLOW);
    expect(endTurn).toBeEnabled();

    act(() => {
      setVisibility("hidden");
    });
    act(() => {
      setVisibility("visible");
    });
    await waitFor(() => {
      expect(server.to("GET", GAME)).toHaveLength(2);
    }, SLOW);

    fireEvent.click(screen.getByTestId("end-turn"));
    await waitFor(() => {
      expect(screen.getByTestId(dailyTestid.board)).toHaveAttribute("data-has-move", "false");
    }, SLOW);
    expect(screen.getByTestId("end-turn")).toBeDisabled();
    expect(screen.getByTestId("end-turn")).toHaveTextContent("Opponent's turn");
    const body = server.to("POST", `${GAME}/actions`)[0]?.body as { after: number; nonce: string; action: ActionBody };
    expect(body.after).toBe(5);
    expect(body.action).toEqual(END_TURN);
    expect(typeof body.nonce).toBe("string");
    expect(body.nonce.length).toBeGreaterThan(0);

    // The held read (seq 5) lands after the action's seq-6 answer: it is dropped.
    expect(releaseReread).not.toBeNull();
    await act(async () => {
      releaseReread?.({ status: 200, body: dailyGame({ seq: 5 }) });
    });
    await flush();

    expect(screen.getByTestId(dailyTestid.board)).toHaveAttribute("data-has-move", "false");
    expect(screen.getByTestId("end-turn")).toBeDisabled();
    expect(server.to("GET", GAME)).toHaveLength(2);
  });
  // `expired` always replaces a live board (the purge only moves forward). The reverse cannot happen: same-path
  // reads join per R3206000, and once the game is gone nothing reads.
});

describe("R5231000 a finished daily game's board announces its paid result", () => {
  const GAME = "/api/daily/games/g-1";

  /** The pill reads the wallet again for each. */
  function watchWallet(): () => number {
    let count = 0;
    const onChanged = (): void => {
      count += 1;
    };
    window.addEventListener("jackioh:wallet-changed", onChanged);
    onTestFinished(() => {
      window.removeEventListener("jackioh:wallet-changed", onChanged);
    });
    return () => count;
  }

  /** Loaded once; the count is the loads after that. */
  async function watchProficiency(): Promise<() => number> {
    onTestFinished(() => {
      resetProficiencySyncForTests();
    });
    const load = vi.fn(() => Promise.resolve({ cards: [] }));
    const api: ProficiencyAccountApi = { load, put: vi.fn(() => Promise.resolve({ cards: [] })) };
    const account: Account = {
      kind: "ready",
      token: "tok-daily-board",
      me: { profile: { id: "p1", status: "active" }, emailVerified: true, currentMatchId: null, email: "p1@example.com" },
    };
    renderHook(() => {
      useProficiencyAccountSync(account, api);
    });
    await settle();
    expect(load).toHaveBeenCalledTimes(1);
    return () => load.mock.calls.length - 1;
  }

  function finished(over: Partial<DailyGame> = {}): DailyGame {
    return dailyGame({
      seq: 8,
      view: baseView({ result: { winner: "p1", reason: "concede" } }),
      over: true,
      hasMove: false,
      legal: [],
      holds: [],
      ...over,
    });
  }

  it("R5231000 the player's own action that ends the game announces the wallet and loads the proficiency once", async () => {
    const wallet = watchWallet();
    const reloads = await watchProficiency();
    serve(dailyGame, (call) => (call.method === "POST" ? { status: 200, body: finished() } : undefined));
    render(<DailyBoard matchId="g-1" />);
    const endTurn = await screen.findByTestId("end-turn", undefined, SLOW);
    expect(wallet()).toBe(0);
    expect(reloads()).toBe(0);

    fireEvent.click(endTurn);
    await screen.findByTestId("result-overlay", undefined, SLOW);
    await settle();
    expect(wallet()).toBe(1);
    expect(reloads()).toBe(1);
  });

  it.each([
    ["on the opponent's move", baseView({ active: "p2", result: { winner: "p1", reason: "concede" } }), false],
    ["on time", baseView({ active: "p2", result: { winner: "p2", reason: "disconnect" } }), true],
  ] as const)("R5231000 a reread that finds the game ended %s announces once", async (_when, view, lostOnTime) => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    const wallet = watchWallet();
    const reloads = await watchProficiency();
    let ended = false;
    const running = dailyGame({ hasMove: false, legal: [CONCEDE], view: baseView({ active: "p2" }), holds: [] });
    serve(() => (ended ? finished({ view, lostOnTime }) : running));
    render(<DailyBoard matchId="g-1" />);
    await screen.findByTestId("concede", undefined, SLOW);
    expect(wallet()).toBe(0);
    expect(reloads()).toBe(0);

    ended = true;
    await act(async () => {
      await vi.advanceTimersByTimeAsync(DAILY_REREAD_MS);
    });
    await screen.findByTestId("result-overlay", undefined, SLOW);
    await settle();
    expect(wallet()).toBe(1);
    expect(reloads()).toBe(1);

    await act(async () => {
      await vi.advanceTimersByTimeAsync(DAILY_REREAD_MS);
    });
    await settle();
    expect(wallet()).toBe(1);
    expect(reloads()).toBe(1);
  });

  it("R5231000 a board opened on a game already over announces once, and rerenders and the auto-end-turn resend announce nothing more", async () => {
    writeSettings({ autoEndTurn: false });
    const wallet = watchWallet();
    const reloads = await watchProficiency();
    const server = serve(() => finished());
    const { rerender } = render(<DailyBoard matchId="g-1" />);
    await screen.findByTestId("result-overlay", undefined, SLOW);
    await settle();
    expect(wallet()).toBe(1);
    expect(reloads()).toBe(1);

    rerender(<DailyBoard matchId="g-1" />);
    act(() => {
      writeSettings({ autoEndTurn: true });
    });
    await settle();
    expect(wallet()).toBe(1);
    expect(reloads()).toBe(1);
    expect(server.to("GET", GAME).length).toBeGreaterThan(0);
  });

  it("R5231000 a voided game announces nothing", async () => {
    const wallet = watchWallet();
    const reloads = await watchProficiency();
    serve(() => finished({ view: baseView({ result: { winner: "draw", reason: "voided" } }) }));
    render(<DailyBoard matchId="g-1" />);
    await screen.findByTestId("result-overlay", undefined, SLOW);
    await settle();
    expect(wallet()).toBe(0);
    expect(reloads()).toBe(0);
  });

  it("R5231000 an expired game and a running game announce nothing", async () => {
    const wallet = watchWallet();
    const reloads = await watchProficiency();
    serve(() => expiredGame());
    render(<DailyBoard matchId="g-1" />);
    await screen.findByTestId(dailyTestid.expired, undefined, SLOW);
    await settle();
    expect(wallet()).toBe(0);
    expect(reloads()).toBe(0);
    cleanup();

    serve(dailyGame);
    render(<DailyBoard matchId="g-1" />);
    await screen.findByTestId("concede", undefined, SLOW);
    await settle();
    expect(wallet()).toBe(0);
    expect(reloads()).toBe(0);
  });
});

/** The app shell starts the social poll; alone, the board starts it here. */
function BoardWithPoll(): ReactElement {
  useSocialPoll();
  return <DailyBoard matchId="g-1" />;
}

describe("#6480 the tab says Your move while the move is the player's", () => {
  const MINE = "Your move · JackiOh";
  const PAGE = "Daily game · JackiOh";
  const theirs = (over: Partial<DailyGame> = {}): DailyGame =>
    dailyGame({ hasMove: false, legal: [CONCEDE], view: baseView({ active: "p2" }), holds: [], ...over });

  it("#6480 the title says Your move while the move is the player's", async () => {
    serve(dailyGame);
    render(<DailyBoard matchId="g-1" />);
    await screen.findByTestId("end-turn", undefined, SLOW);
    expect(document.title).toBe(MINE);
  });

  it("#6480 the title stays the page's own when the move is the opponent's, the game is over or it has expired", async () => {
    serve(() => theirs());
    render(<DailyBoard matchId="g-1" />);
    await screen.findByTestId("concede", undefined, SLOW);
    expect(document.title).toBe(PAGE);
    cleanup();

    serve(() => dailyGame({ over: true, hasMove: true, legal: [], view: baseView({ result: { winner: "p1", reason: "concede" } }) }));
    render(<DailyBoard matchId="g-1" />);
    await screen.findByTestId("result-overlay", undefined, SLOW);
    expect(document.title).toBe(PAGE);
    cleanup();

    serve(() => expiredGame());
    render(<DailyBoard matchId="g-1" />);
    await screen.findByTestId(dailyTestid.expired, undefined, SLOW);
    expect(document.title).toBe(PAGE);
  });

  it("#6480 a reread that hands over the move turns the title without a remount, and a sent move turns it back", async () => {
    let mine = false;
    let waiting = 0;
    const after = theirs({ seq: 9 });
    const server = stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/social") {
        return { status: 200, body: { incoming: [], outgoing: [], unread: {}, dailyWaiting: waiting } };
      }
      if (call.method === "GET" && call.path === "/api/daily/games/g-1") {
        return { status: 200, body: mine ? dailyGame({ seq: 8 }) : theirs() };
      }
      if (call.method === "POST") return { status: 200, body: after };
      return undefined;
    });
    render(<BoardWithPoll />);
    await screen.findByTestId("concede", undefined, SLOW);
    expect(document.title).toBe(PAGE);
    await waitFor(() => {
      expect(server.to("GET", "/api/social").length).toBeGreaterThan(0);
    }, SLOW);

    mine = true;
    waiting = 1;
    act(() => {
      reloadSocial();
    });
    await waitFor(() => {
      expect(document.title).toBe(MINE);
    }, SLOW);

    fireEvent.click(await screen.findByTestId("end-turn", undefined, SLOW));
    await waitFor(() => {
      expect(document.title).toBe(PAGE);
    }, SLOW);
  });

  it("#6480 the title is worded in Chinese, and follows a switch of language in the app shell", async () => {
    onTestFinished(() => {
      resetLocaleForTests();
    });
    await setLocale("zh-CN");
    stubServer((call) => {
      if (call.path === "/api/auth/me") return { status: 200, body: meBody() };
      if (call.method === "GET" && call.path === "/api/daily/games/g-1") return { status: 200, body: dailyGame() };
      return undefined;
    });
    render(<App />);
    await waitFor(() => {
      expect(document.title).toBe("轮到你了 · JackiOh");
    }, SLOW);

    // The shell rewrites the title on a switch in the same commit; the board's words must survive it.
    await act(async () => {
      await setLocale("en");
    });
    expect(document.title).toBe(MINE);
    await act(async () => {
      await setLocale("zh-CN");
    });
    expect(document.title).toBe("轮到你了 · JackiOh");
  });

  it("#6480 leaving the board gives the next screen its own title", async () => {
    stubServer((call) => {
      if (call.path === "/api/auth/me") return { status: 200, body: meBody() };
      if (call.method === "GET" && call.path === "/api/daily/games/g-1") return { status: 200, body: dailyGame() };
      return undefined;
    });
    render(<App />);
    await waitFor(() => {
      expect(document.title).toBe(MINE);
    }, SLOW);

    act(() => {
      navigate(paths.play);
    });
    await waitFor(() => {
      expect(document.title).not.toBe(MINE);
    }, SLOW);
    expect(document.title).toBe("Play · JackiOh");
  });
});

describe("R8940000 a daily game's record", () => {
  it("R8940000 a daily game lost while the board was closed counts when it is reopened", async () => {
    dropPlayerStatsCache();
    let game = dailyGame();
    serve(() => game);
    const first = render(<DailyBoard matchId="g-1" />);
    await screen.findByTestId("end-turn", undefined, SLOW);
    first.unmount();
    expect(readPlayerStats().games).toBe(0);

    game = dailyGame({
      seq: 9,
      over: true,
      hasMove: false,
      legal: [],
      holds: [],
      view: baseView({ result: { winner: "p2", reason: "hero-death" } }),
    });
    render(<DailyBoard matchId="g-1" />);
    await waitFor(() => {
      expect(readPlayerStats()).toMatchObject({ games: 1, losses: 1 });
    }, SLOW);
  });
});

describe("R9144000 an opened daily game takes its toasts", () => {
  const GAME = "/api/daily/games/g-1";
  const theirs = (): DailyGame => dailyGame({ seq: 8, hasMove: false, legal: [CONCEDE], view: baseView({ active: "p2" }), holds: [] });

  let sockets = fakeSockets();
  beforeEach(() => {
    sockets = fakeSockets();
    setSocialSocketFactory(sockets.factory);
  });
  afterEach(() => {
    cleanup();
    setSocialSocketFactory(null);
  });

  function Page({ board }: { board: boolean }): ReactElement {
    useSocialPoll();
    return (
      <>
        {board ? <DailyBoard matchId="g-1" /> : null}
        <NotificationToast />
      </>
    );
  }

  /** `read` and `post` answer the game's requests, as a promise to hold one. */
  function server(read: () => Reply | Promise<Reply> = () => ({ status: 200, body: dailyGame() }), post?: () => Promise<Reply>) {
    return stubServer((call) => {
      if (call.method === "GET" && call.path === "/api/social") return { status: 200, body: { incoming: [], outgoing: [], unread: {} } };
      if (call.method === "GET" && call.path === GAME) return read();
      if (call.method === "POST" && call.path === `${GAME}/actions`) return post?.();
      return undefined;
    });
  }

  /** Replies the test sends when it chooses, in the order asked. */
  function holding(): { ask: () => Promise<Reply>; asked: () => number; send: (reply: Reply) => Promise<void> } {
    const held: ((reply: Reply) => void)[] = [];
    let asked = 0;
    return {
      ask: () =>
        new Promise<Reply>((resolve) => {
          asked += 1;
          held.push(resolve);
        }),
      asked: () => asked,
      send: async (reply) => {
        await act(async () => {
          held.shift()?.(reply);
          await flush();
        });
      },
    };
  }

  async function liveSocket(): Promise<FakeSocket> {
    await waitFor(() => {
      expect(sockets.sockets.length).toBeGreaterThan(0);
    }, SLOW);
    const socket = must(sockets.sockets.at(-1), "the tab's social socket");
    act(() => {
      socket.open();
    });
    return socket;
  }

  let rows = 0;
  function notify(socket: FakeSocket, kind: FeedNotification["kind"], subject: string, payload: Record<string, unknown> = {}): void {
    const notification: FeedNotification = {
      id: (rows += 1),
      kind,
      actor: { profileId: "o-1", username: "Opp#7" },
      subject,
      payload,
      createdAt: Date.now(),
      read: false,
    };
    act(() => {
      socket.deliver({ type: "notification", notification });
    });
  }

  const toast = (): HTMLElement | null => screen.queryByTestId(inboxTestid.toast);

  async function boardUp(): Promise<{ socket: FakeSocket; leave: () => void }> {
    const { rerender } = render(<Page board />);
    await screen.findByTestId("end-turn", undefined, SLOW);
    const socket = await liveSocket();
    return {
      socket,
      leave: () => {
        rerender(<Page board={false} />);
      },
    };
  }

  it("R9144000 a dailyMove pushed before the board's read leaves no toast after the board closes", async () => {
    const reads = holding();
    server(reads.ask);
    const { rerender } = render(<Page board />);
    const socket = await liveSocket();
    await waitFor(() => {
      expect(reads.asked()).toBe(1);
    }, SLOW);
    notify(socket, "dailyMove", "g-1");
    await waitFor(() => {
      expect(reads.asked()).toBe(2);
    }, SLOW);
    // The first read may predate the move, so it takes nothing.
    await reads.send({ status: 200, body: dailyGame() });
    expect(toast()).not.toBeNull();
    await reads.send({ status: 200, body: dailyGame({ seq: 8 }) });
    rerender(<Page board={false} />);
    expect(toast()).toBeNull();
  });

  it("R9144000 a dailyMove pushed after the read that showed its move asks one more read and leaves no toast", async () => {
    const stub = server();
    const { socket, leave } = await boardUp();
    const before = stub.to("GET", GAME).length;
    notify(socket, "dailyMove", "g-1");
    await waitFor(() => {
      expect(toast()).toBeNull();
    }, SLOW);
    expect(stub.to("GET", GAME)).toHaveLength(before + 1);
    leave();
    expect(toast()).toBeNull();
  });

  it("R9144000 a dailyEnded, and the accepted dailyAnswered that names the game, go the same way", async () => {
    const stub = server();
    const { socket, leave } = await boardUp();
    const before = stub.to("GET", GAME).length;
    notify(socket, "dailyEnded", "g-1", { outcome: "win", reason: "concede" });
    await waitFor(() => {
      expect(toast()).toBeNull();
    }, SLOW);
    notify(socket, "dailyAnswered", "ch-1", { answer: "accepted", matchId: "g-1" });
    await waitFor(() => {
      expect(toast()).toBeNull();
    }, SLOW);
    expect(stub.to("GET", GAME)).toHaveLength(before + 2);
    leave();
    expect(toast()).toBeNull();
  });

  it("R9144000 another game's dailyMove held before this game's still shows after the board closes", async () => {
    const stub = server();
    const { socket, leave } = await boardUp();
    const before = stub.to("GET", GAME).length;
    notify(socket, "dailyMove", "g-2");
    await flush();
    expect(stub.to("GET", GAME)).toHaveLength(before);
    notify(socket, "dailyMove", "g-1");
    await waitFor(() => {
      expect(stub.to("GET", GAME)).toHaveLength(before + 1);
    }, SLOW);
    await flush();
    leave();
    expect(toast()).toBeVisible();
    fireEvent.click(screen.getByTestId(inboxTestid.toastOpen));
    expect(window.location.pathname).toBe("/daily/g-2");
  });

  it("R9144000 a toast already up goes for good when its game is opened", async () => {
    server();
    const { rerender } = render(<Page board={false} />);
    const socket = await liveSocket();
    notify(socket, "dailyMove", "g-1");
    expect(toast()).toBeVisible();
    rerender(<Page board />);
    await screen.findByTestId("end-turn", undefined, SLOW);
    await waitFor(() => {
      expect(toast()).toBeNull();
    }, SLOW);
    rerender(<Page board={false} />);
    expect(toast()).toBeNull();
  });

  it("R9144000 a push before the board takes its gate's early read makes it read for itself", async () => {
    const stub = server();
    const { rerender } = render(<Page board={false} />);
    const socket = await liveSocket();
    startFirstRead("/daily/g-1");
    notify(socket, "dailyMove", "g-1");
    rerender(<Page board />);
    await screen.findByTestId("end-turn", undefined, SLOW);
    await waitFor(() => {
      expect(toast()).toBeNull();
    }, SLOW);
    expect(stub.to("GET", GAME)).toHaveLength(2);
  });

  it("R9144000 a failed board read takes nothing away", async () => {
    server(() => refusal(500, "internal", "The game is out of reach."));
    const { rerender } = render(<Page board={false} />);
    const socket = await liveSocket();
    notify(socket, "dailyMove", "g-1");
    rerender(<Page board />);
    await screen.findByTestId(dailyTestid.boardError, undefined, SLOW);
    notify(socket, "dailyMove", "g-1");
    await flush();
    rerender(<Page board={false} />);
    expect(toast()).toBeVisible();
  });

  it("R9144000 a push during an action in flight waits for the read after it, not that action's answer", async () => {
    const reads = holding();
    const posts = holding();
    server(reads.ask, posts.ask);
    const { rerender } = render(<Page board />);
    await waitFor(() => {
      expect(reads.asked()).toBe(1);
    }, SLOW);
    await reads.send({ status: 200, body: dailyGame() });
    const socket = await liveSocket();
    fireEvent.click(await screen.findByTestId("end-turn", undefined, SLOW));
    await waitFor(() => {
      expect(posts.asked()).toBe(1);
    }, SLOW);
    notify(socket, "dailyMove", "g-1");
    await flush();
    expect(reads.asked()).toBe(1);
    await posts.send({ status: 200, body: theirs() });
    await waitFor(() => {
      expect(reads.asked()).toBe(2);
    }, SLOW);
    expect(toast()).not.toBeNull();
    await reads.send({ status: 200, body: theirs() });
    rerender(<Page board={false} />);
    expect(toast()).toBeNull();
  });

  it("R9144000 a move pushed after the player left still shows, though an action's answer lands later", async () => {
    const posts = holding();
    server(undefined, posts.ask);
    const { socket, leave } = await boardUp();
    fireEvent.click(screen.getByTestId("end-turn"));
    await waitFor(() => {
      expect(posts.asked()).toBe(1);
    }, SLOW);
    leave();
    notify(socket, "dailyMove", "g-1");
    await posts.send({ status: 200, body: theirs() });
    expect(toast()).toBeVisible();
  });
});

describe("R9238000 the opponent's moves on a daily board", () => {
  const TURN = "/api/daily/games/g-1/opponent-turn";
  /** The board after action `step`: the opponent's hero tells the steps apart. */
  const viewAt = (step: number): PlayerView => baseView({ opponent: emptySide("p2", { hero: { health: 100 + step, armor: 0, powers: [], power: null } }) });
  const newGame = (over: Partial<DailyGame> = {}): DailyGame => dailyGame({ seq: 7, view: viewAt(7), opponentTurn: "new", ...over });

  /** The route's answer: pages of `size` steps inside the two spans. */
  function turnPage(call: Call, spans: Pick<DailyOpponentTurn, "turn" | "unseen">, size = 16, seq = 7): Reply {
    const from = Number(call.query.get("from") ?? String((spans.unseen ?? spans.turn)?.from ?? 0));
    const to = Math.max(spans.unseen?.to ?? 0, spans.turn?.to ?? 0);
    const steps = [];
    for (let step = from; step <= to && steps.length < size; step += 1) steps.push({ step, turn: 4, view: viewAt(step) });
    return { status: 200, body: { matchId: "g-1", seq, ...spans, steps } satisfies DailyOpponentTurn };
  }

  const isTurn = (call: Call): boolean => call.method === "GET" && call.path === TURN;
  const shownStep = (): number => {
    const hero = screen.getByTestId("hero-opponent").textContent;
    const found = /10\d/u.exec(hero);
    if (found === null) throw new Error(`no step on the opponent's hero: ${hero}`);
    return Number(found[0]) - 100;
  };
  /** Each step the board showed until its playback ended, in order. */
  async function watchPlayback(): Promise<number[]> {
    const seen: number[] = [];
    await waitFor(
      () => {
        const step = shownStep();
        if (seen.at(-1) !== step) seen.push(step);
        expect(screen.queryByTestId(dailyTestid.skipTurn)).toBeNull();
      },
      { timeout: 10_000, interval: 20 },
    );
    return seen;
  }

  it("R9238000 a game opened on the opponent's new moves plays them in order, then hands the board over", async () => {
    const server = serve(newGame, (call) => (isTurn(call) ? turnPage(call, { turn: { from: 4, to: 7 }, unseen: { from: 4, to: 7 } }, 2) : undefined));
    render(<DailyBoard matchId="g-1" />);

    expect(await screen.findByTestId(dailyTestid.skipTurn, undefined, SLOW)).toHaveTextContent("Skip");
    expect(shownStep()).toBe(4);
    expect(screen.getByTestId("end-turn")).toBeDisabled();
    fireEvent.click(screen.getByTestId("end-turn"));
    expect(await watchPlayback()).toEqual([4, 5, 6, 7]);

    expect(screen.getByTestId("end-turn")).toBeEnabled();
    expect(screen.getByTestId(dailyTestid.replayTurn)).toHaveTextContent("Replay last turn");
    expect(server.to("GET", TURN).map((call) => call.query.get("from"))).toEqual([null, "6"]);
    expect(server.to("POST", "/api/daily/games/g-1/actions")).toHaveLength(0);
  }, 20_000);

  it("R9238000 Skip shows the board as it stands at once", async () => {
    serve(newGame, (call) => (isTurn(call) ? turnPage(call, { turn: { from: 4, to: 7 }, unseen: { from: 4, to: 7 } }) : undefined));
    render(<DailyBoard matchId="g-1" />);
    fireEvent.click(await screen.findByTestId(dailyTestid.skipTurn, undefined, SLOW));
    expect(shownStep()).toBe(7);
    expect(screen.getByTestId("end-turn")).toBeEnabled();
    expect(screen.getByTestId(dailyTestid.replayTurn)).toHaveFocus();
  });

  it("R9238000 a game the player acted in last plays nothing, and Replay last turn shows the whole turn, then the board now", async () => {
    const server = serve(
      () => newGame({ opponentTurn: "seen" }),
      (call) => (isTurn(call) ? turnPage(call, { turn: { from: 2, to: 4 }, unseen: null }) : undefined),
    );
    render(<DailyBoard matchId="g-1" />);
    const button = await screen.findByTestId(dailyTestid.replayTurn, undefined, SLOW);
    expect(shownStep()).toBe(7);
    expect(server.to("GET", TURN)).toHaveLength(0);

    fireEvent.click(button);
    expect(await screen.findByTestId(dailyTestid.skipTurn, undefined, SLOW)).toBeInTheDocument();
    expect(await watchPlayback()).toEqual([2, 3, 4, 7]);
    expect(screen.getByTestId("end-turn")).toBeEnabled();
  }, 20_000);

  it("R9238000 no button before the opponent has taken a turn, nor from an older server", async () => {
    let game = newGame({ opponentTurn: "none" });
    serve(() => game);
    render(<DailyBoard matchId="g-1" />);
    await screen.findByTestId("end-turn", undefined, SLOW);
    expect(screen.queryByTestId(dailyTestid.replayTurn)).toBeNull();
    cleanup();

    game = dailyGame();
    render(<DailyBoard matchId="g-1" />);
    await screen.findByTestId("end-turn", undefined, SLOW);
    expect(screen.queryByTestId(dailyTestid.replayTurn)).toBeNull();
  });

  it("R9238000 a playback that fails opens the board as it stands; asked for, it says why", async () => {
    serve(newGame, (call) => (isTurn(call) ? refusal(429, "rate_limited", "other replays are opening right now; try again in a moment") : undefined));
    render(<DailyBoard matchId="g-1" />);
    const button = await screen.findByTestId(dailyTestid.replayTurn, undefined, SLOW);
    expect(shownStep()).toBe(7);
    expect(screen.queryByTestId("action-error")).toBeNull();
    fireEvent.click(button);
    expect(await screen.findByTestId("action-error", undefined, SLOW)).toHaveTextContent("other replays are opening right now");
    expect(shownStep()).toBe(7);
  });

  it("R9238000 moves that can no longer be shown take the button away", async () => {
    serve(
      () => newGame({ opponentTurn: "seen" }),
      (call) => (isTurn(call) ? { status: 200, body: { matchId: "g-1", seq: 7, turn: null, unseen: null, steps: [] } } : undefined),
    );
    render(<DailyBoard matchId="g-1" />);
    fireEvent.click(await screen.findByTestId(dailyTestid.replayTurn, undefined, SLOW));
    await waitFor(() => {
      expect(screen.queryByTestId(dailyTestid.replayTurn)).toBeNull();
    }, SLOW);
    expect(shownStep()).toBe(7);
  });

  it("R9238000 steps slower than the wait never hold the board, and are dropped when they land", async () => {
    let answer: (reply: Reply) => void = () => undefined;
    let asked = null as Call | null;
    serve(newGame, (call) => {
      if (!isTurn(call)) return undefined;
      asked = call;
      return new Promise<Reply>((resolve) => {
        answer = resolve;
      });
    });
    render(<DailyBoard matchId="g-1" />);
    await waitFor(() => {
      expect(asked).not.toBeNull();
    }, SLOW);
    expect(screen.queryByTestId("game")).toBeNull();
    await screen.findByTestId("game", undefined, { timeout: DAILY_PLAYBACK_WAIT_MS + 3_000 });
    expect(shownStep()).toBe(7);
    answer(turnPage(must(asked, "the turn's request"), { turn: { from: 4, to: 7 }, unseen: { from: 4, to: 7 } }));
    await flush();
    expect(screen.queryByTestId(dailyTestid.skipTurn)).toBeNull();
    expect(shownStep()).toBe(7);
  }, 15_000);

  describe("what waited to be sent when a playback began", () => {
    const ACTIONS = "/api/daily/games/g-1/actions";
    const [FIRST, SECOND] = ["u1", "u2"] as const;
    const attack = (attacker: string): ActionBody => ({ type: "attack", attackerId: attacker, targetId: "e1" });
    /** The player's board at `seq`, on which only `legal` and ending the turn may be done. */
    const field = (seq: number, legal: ActionBody[], over: Partial<DailyGame> = {}): DailyGame =>
      dailyGame({
        seq,
        legal: [...legal, END_TURN, CONCEDE],
        view: baseView({
          you: emptySide("p1", { units: [unit("p1", { instanceId: FIRST, defId: "core-066" }), unit("p1", { instanceId: SECOND, defId: "core-066" }), null, null, null] }),
          opponent: emptySide("p2", {
            hero: { health: 100 + seq, armor: 0, powers: [], power: null },
            hand: { count: 3 },
            units: [unit("p2", { instanceId: "e1", defId: "core-055" }), null, null, null, null],
          }),
        }),
        opponentTurn: "seen",
        ...over,
      });
    const strike = (attacker: string): void => {
      fireEvent.click(screen.getByTestId(`card-${attacker}`));
      fireEvent.click(screen.getByTestId("card-e1"));
    };
    const sent = (server: ReturnType<typeof serve>): { after: number; action: ActionBody }[] =>
      server.to("POST", ACTIONS).map((call) => call.body as { after: number; action: ActionBody });

    /** A board whose first action is out and whose opponent's last turn is playing; `answer` lands that action's answer. */
    async function playing(first: () => void, read: () => DailyGame, between?: () => void) {
      const held: ((reply: Reply) => void)[] = [];
      const server = serve(read, (call) => {
        if (call.method === "POST") return new Promise<Reply>((resolve) => held.push(resolve));
        return isTurn(call) ? turnPage(call, { turn: { from: 2, to: 4 }, unseen: null }) : undefined;
      });
      render(<DailyBoard matchId="g-1" />);
      await screen.findByTestId("end-turn", undefined, SLOW);
      first();
      await waitFor(() => { expect(sent(server)).toHaveLength(1); }, SLOW);
      between?.();
      fireEvent.click(screen.getByTestId(dailyTestid.replayTurn));
      await screen.findByTestId(dailyTestid.skipTurn, undefined, SLOW);
      const answer = async (reply: Reply): Promise<void> => {
        await act(async () => {
          held.shift()?.(reply);
          await flush();
        });
        await settle();
      };
      return { server, answer };
    }

    it("R9238000 an action taken before Replay last turn is not sent while the playback shows, and goes after it", async () => {
      const { server, answer } = await playing(
        () => { strike(FIRST); },
        () => field(7, [attack(FIRST), attack(SECOND)]),
        () => { strike(SECOND); },
      );
      await answer({ status: 200, body: field(8, [attack(SECOND)]) });
      expect(screen.getByTestId(dailyTestid.skipTurn)).toBeInTheDocument();
      expect(sent(server)).toEqual([expect.objectContaining({ after: 7, action: attack(FIRST) })]);
      fireEvent.click(screen.getByTestId(dailyTestid.skipTurn));
      await waitFor(() => { expect(sent(server)).toHaveLength(2); }, SLOW);
      expect(sent(server)[1]).toMatchObject({ after: 8, action: attack(SECOND) });
    });

    it("an action the board no longer lists once the playback ends is dropped", async () => {
      const { server, answer } = await playing(
        () => { strike(FIRST); },
        () => field(7, [attack(FIRST), attack(SECOND)]),
        () => { strike(SECOND); },
      );
      await answer({ status: 200, body: field(8, []) });
      fireEvent.click(screen.getByTestId(dailyTestid.skipTurn));
      await settle();
      expect(sent(server)).toHaveLength(1);
    });

    it("R9238000 a held End turn automatically is not sent while a playback shows", async () => {
      writeSettings({ autoEndTurn: false });
      let seq = 7;
      const theirs = { hasMove: false, legal: [CONCEDE], holds: [] };
      const { server, answer } = await playing(
        () => {
          // The setting waits, as the opponent holds the move; the concede is what may go.
          fireEvent.click(screen.getByTestId("concede"));
          fireEvent.click(screen.getByTestId("concede-confirm"));
        },
        () => (seq === 7 ? field(7, [], theirs) : field(seq, [])),
      );
      seq = 9;
      await answer(refusal(409, "stale", "The game moved on."));
      await waitFor(() => {
        expect(screen.getByTestId(dailyTestid.board)).toHaveAttribute("data-has-move", "true");
      }, SLOW);
      await settle();
      expect(screen.getByTestId(dailyTestid.skipTurn)).toBeInTheDocument();
      expect(sent(server).map(({ action }) => action)).toEqual([CONCEDE]);
      fireEvent.click(screen.getByTestId(dailyTestid.skipTurn));
      await waitFor(() => { expect(sent(server)).toHaveLength(2); }, SLOW);
      expect(sent(server)[1]).toMatchObject({ after: 9, action: { type: "setAutoEndTurn", enabled: false } });
    });
  });

  it("R9238000 a hidden tab holds the playback until it shows", async () => {
    serve(newGame, (call) => (isTurn(call) ? turnPage(call, { turn: { from: 6, to: 7 }, unseen: { from: 6, to: 7 } }) : undefined));
    setVisibility("hidden");
    render(<DailyBoard matchId="g-1" />);
    await screen.findByTestId(dailyTestid.skipTurn, undefined, SLOW);
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    const gap = async (): Promise<void> => {
      await act(async () => {
        await vi.advanceTimersByTimeAsync(2 * REPLAY_PLAY_GAP_MS);
      });
    };
    await gap();
    expect(shownStep()).toBe(6);
    act(() => {
      setVisibility("visible");
    });
    await gap();
    expect(shownStep()).toBe(7);
    expect(screen.queryByTestId(dailyTestid.skipTurn)).toBeNull();
  });
});
