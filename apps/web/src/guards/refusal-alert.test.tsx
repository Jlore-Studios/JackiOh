// #6959: a dialog that shows a refused send drops the alert once the player changes what they sent.
//
// The same bug was fixed dialog by dialog (#6841, #6851, #6898, #6899, #6919, #6935, #6936, #6947), each fix with a test of
// its own and nothing holding the next dialog. This module lists every component that shows a send refusal or send error
// (`CASES`), drives each through the seam its own test uses (the stubbed server's `refusal()`, a rejecting prop), changes the
// input the refusal was about (or tries again) and asserts the alert is gone with no second send made: a case that only saw
// the retry replace the alert would pass for the wrong reason.
//
// A second scan reads the client's whole tree, as `i18n/locale-format.test.ts` does: a component that clears a refusal and
// draws an alert must be in `CASES` or in `EXEMPT` with its reason. A ninth dialog that shows a refusal therefore fails here,
// naming its file, until it has a case.

import { readFileSync, readdirSync, statSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { CATALOG } from "@jackioh/cards";
import { MAX_COPIES } from "@jackioh/engine/config";

import { assaultTestid } from "../assault/testids.ts";
import { CONSTANTS, CONTENT, DAY, RECORD, bindingFixtures } from "../assault/test/fixtures.ts";
import type { Assault } from "../assault/store.ts";
import CustomLobby from "../battlegrounds/CustomLobby.tsx";
import BattlegroundsDoor from "../battlegrounds/Door.tsx";
import { bgTestid } from "../battlegrounds/testids.ts";
import { dailyKindTestid, dailyModeTestid, dailyPerMoveTestid, dailyTestid } from "../daily/testids.ts";
import { DayScreen } from "../assault/day/DayScreen.tsx";
import DailyBoard from "../daily/DailyBoard.tsx";
import DailyRoute from "../daily/DailyRoute.tsx";
import { FullArtOwned } from "../cards/fullArt.ts";
import { ViewerFullArt, ownedCardCosmetics, resetOwnedFullArtForTests } from "../cards/ownedFullArt.ts";
import { resetCosmeticsForTests, type OwnedByCard } from "../cards/cosmetics.ts";
import { VERSION_SKETCH_FULL_ART_ID, VERSION_SKETCH_ID } from "../cards/versions.ts";
import { collectionTestid as C } from "../collection/collection.ts";
import { collectionOf, tokenBars } from "../shop/fixtures.ts";
import LooksScreen from "../collection/LooksScreen.tsx";
import { resetNewLevelsForTests } from "../collection/newLevels.ts";
import OwnedCards from "../collection/OwnedCards.tsx";
import { PackScene } from "../packs/PackOpening.tsx";
import { packTestid } from "../packs/packs.ts";
import { ChallengeDialog } from "../together/ChallengeDialog.tsx";
import { challengeKindTestid, challengeModeTestid, togetherTestid } from "../together/testids.ts";
import { ChatPanel } from "../together/ChatPanel.tsx";
import { PLAY_LEAN_SET_KEY } from "../game/LeanNewest.tsx";
import DeckHistory from "../game/deckbuilder/DeckHistory.tsx";
import { fixtureCatalog, fixtureCollection, legalDecks } from "../game/deckbuilder/fixtures.ts";
import TrioImportPanel from "../game/deckbuilder/TrioImportPanel.tsx";
import { DECK_HISTORY_BUTTON, DECK_HISTORY_PANEL, TRIO_IMPORT_ERROR, TRIO_IMPORT_INPUT, TRIO_IMPORT_SUBMIT, deckHistoryRestoreId } from "../game/deckbuilder/testids.ts";
import { encodeTrioCode } from "../game/deckbuilder/trioCode.ts";
import { resetLocaleForTests, t } from "../i18n/i18n.ts";
import { holdInviteRefusal } from "../lobby/inviteRefusal.ts";
import { LobbyPanel } from "../lobby/LobbyPanel.tsx";
import { LobbyScreen } from "../lobby/LobbyScreen.tsx";
import { lobbyTestid } from "../lobby/testids.ts";
import { clearReadCache } from "../net/readCache.ts";
import PlayRoute, { playTestid } from "../routes/play.tsx";
import RematchButtons, { rematchTestid } from "../routes/Rematch.tsx";
import SeriesRoute, { seriesTestid } from "../routes/series.tsx";
import { baseView } from "../test/fixtures.ts";
import { openMode } from "../test/playMode.ts";
import { at, must, refusal, signIn, stubServer, type Call, type Reply } from "../test/stubServer.ts";
import { dailyConstants } from "../wasm/index.ts";

vi.mock("../wasm/index.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  ...(await import("../assault/test/fixtures.ts")).bindingFixtures,
}));

const SLOW = { timeout: 5_000 } as const;
const SRC = join(dirname(fileURLToPath(import.meta.url)), "..");

// --- the registry ---------------------------------------------------------------------------------------------------------

/** One dialog family: the source it guards (relative to `src/`) and a case that refuses, changes an input and checks. */
type Case = { file: string; what: string; run: () => Promise<void> };

const ANN = { profileId: "f-ann", username: "Ann#2" };
const BEA = { profileId: "f-bea", username: "Bea#4" };

const DECKS = {
  catalogVersion: "v1",
  decks: [{ id: "d-aggro", name: "Aggro", cards: [], catalogVersion: "v1", portrait: null, createdAt: 0, updatedAt: 0 }],
  trios: [],
  limits: { decks: 20, trios: 10, nameLength: 40 },
};

/** Two saved decks, so a deck pick can change. */
const TWO_DECKS = { ...DECKS, decks: [...DECKS.decks, { ...must(DECKS.decks[0], "deck"), id: "d-midrange", name: "Midrange" }] };

const friend = (who: typeof ANN) => ({ ...who, status: "offline", matchId: null, watchable: false, since: "" });

/** The reads the daily screens make besides the ones a case watches. */
function dailyReads(call: Call, over: { decks?: unknown; list?: unknown } = {}): Reply | undefined {
  const { method, path } = call;
  if (method === "GET" && path === "/api/daily") return { status: 200, body: over.list };
  if (method === "GET" && path === "/api/daily/settings") {
    return { status: 200, body: { emailOn: true, hasEmail: true, vapidPublicKey: null, pushDevices: 0 } };
  }
  if (method === "GET" && path === "/api/social") return { status: 200, body: { incoming: [], outgoing: [], unread: {}, dailyWaiting: 0 } };
  if (method === "GET" && path === "/api/friends") {
    return { status: 200, body: { friends: [friend(ANN), friend(BEA)], incoming: [], outgoing: [], blocked: [] } };
  }
  if (method === "GET" && path === "/api/decks") return { status: 200, body: over.decks ?? TWO_DECKS };
  return undefined;
}

/** The daily list: no games, one incoming challenge when `incoming`. */
function dailyList(incoming: unknown[] = []): unknown {
  return { games: [], challenges: { incoming, outgoing: [] }, seeks: [], waiting: 0 };
}

/** `lobby/LobbyPanel.tsx`: a refused create's alert goes when the join code is typed. */
async function lobbyPanelCreate(): Promise<void> {
  const server = stubServer((call) => {
    if (call.method === "GET" && call.path === "/api/lobbies") return { status: 200, body: { lobbies: [] } };
    if (call.method === "GET" && call.path === "/api/duos/live") return { status: 200, body: { matchId: null } };
    if (call.method === "POST" && call.path === "/api/lobbies") return refusal(409, "full", "This lobby is full.");
    return undefined;
  });
  render(<LobbyPanel format="duel" mode="bo1" />);
  fireEvent.click(screen.getByTestId(lobbyTestid.create));
  expect(await screen.findByTestId(lobbyTestid.error, undefined, SLOW)).toHaveTextContent("This lobby is full.");
  fireEvent.change(screen.getByTestId(lobbyTestid.joinInput), { target: { value: "k" } });
  expect(screen.queryByTestId(lobbyTestid.error)).toBeNull();
  expect(server.to("POST", "/api/lobbies")).toHaveLength(1);
}

/** `lobby/LobbyPanel.tsx`: a bad-shape join's message goes as the code is edited. */
async function lobbyPanelJoin(): Promise<void> {
  stubServer((call) => {
    if (call.method === "GET" && call.path === "/api/lobbies") return { status: 200, body: { lobbies: [] } };
    return undefined;
  });
  render(<LobbyPanel format="duel" mode="bo1" />);
  fireEvent.change(screen.getByTestId(lobbyTestid.joinInput), { target: { value: "k7q" } });
  fireEvent.click(screen.getByTestId(lobbyTestid.joinSubmit));
  expect(await screen.findByTestId(lobbyTestid.error, undefined, SLOW)).toBeInTheDocument();
  fireEvent.change(screen.getByTestId(lobbyTestid.joinInput), { target: { value: "k7q2" } });
  expect(screen.queryByTestId(lobbyTestid.error)).toBeNull();
}

/** `battlegrounds/Door.tsx`: a refused create's message goes as a code is typed. */
async function battlegroundsDoorCreate(): Promise<void> {
  const server = stubServer((call) => {
    if (call.path !== "/api/battlegrounds/lobbies") return undefined;
    return call.method === "POST" ? refusal(409, "conflict", "You are in a game.") : { status: 200, body: { lobby: null } };
  });
  render(<BattlegroundsDoor />);
  fireEvent.click(screen.getByTestId(bgTestid.createLobby));
  expect(await screen.findByTestId(bgTestid.doorError, undefined, SLOW)).toHaveTextContent("You are in a game.");
  fireEvent.change(screen.getByTestId(lobbyTestid.joinInput), { target: { value: "k" } });
  expect(screen.queryByTestId(bgTestid.doorError)).toBeNull();
  expect(server.to("POST", "/api/battlegrounds/lobbies")).toHaveLength(1);
}

/** `battlegrounds/CustomLobby.tsx`: a refused Ready's message goes as another request is sent. */
async function battlegroundsLobbyAction(): Promise<void> {
  const base = "/api/battlegrounds/lobbies/K7Q2XM";
  const seat = { profileId: "p-ana", username: "Ana", ready: false };
  const view = {
    code: "K7Q2XM",
    link: "/battlegrounds/lobby/K7Q2XM",
    seats: [seat, { ready: false }],
    pace: "normal",
    host: 0,
    you: 0,
    started: false,
    gameId: null,
    expiresAt: Date.now() + 900_000,
  };
  const server = stubServer((call) => {
    if (call.method === "GET" && call.path === base) return { status: 200, body: view };
    if (call.method === "POST" && call.path === `${base}/ready`) return refusal(409, "conflict", "The lobby is busy.");
    return call.method === "POST" ? { status: 204 } : undefined;
  });
  render(<CustomLobby code="K7Q2XM" token="tok" />);
  fireEvent.click(await screen.findByTestId(bgTestid.lobbyReady, undefined, SLOW));
  expect(await screen.findByTestId(bgTestid.lobbyError, undefined, SLOW)).toHaveTextContent("The lobby is busy.");
  await waitFor(() => {
    expect(screen.getByTestId(bgTestid.lobbyFill)).toBeEnabled();
  }, SLOW);
  fireEvent.click(screen.getByTestId(bgTestid.lobbyFill));
  await waitFor(() => {
    expect(screen.queryByTestId(bgTestid.lobbyError)).toBeNull();
  }, SLOW);
  expect(server.to("POST", `${base}/ready`)).toHaveLength(1);
}

/** `lobby/LobbyScreen.tsx`: a refused join of a classic room drops when the deck, the trio or the lean changes. */
async function lobbyScreenJoin(only: "deck" | "trio" | "lean"): Promise<void> {
  const CODE = "K7Q2XM";
  const roomJoin = `/api/rooms/${CODE}/join`;
  const trios = ["t-a", "t-b"].map((id) => ({ id, name: `Trio ${id}`, deckIds: [null, null, null], createdAt: 0, updatedAt: 0 }));
  const FULL = "This room is full.";
  const family = {
    deck: { mode: "bo1", decks: TWO_DECKS, pick: lobbyTestid.deckSelect, value: "d-midrange" },
    trio: { mode: "bo3", decks: { ...DECKS, trios }, pick: lobbyTestid.trioSelect, value: "t-b" },
    lean: { mode: "random", decks: DECKS, pick: lobbyTestid.lean, value: "newest" },
  } as const;
  for (const { mode, decks, pick, value } of [family[only]]) {
    signIn("tok-guard");
    at(`/lobby/${CODE}`);
    const server = stubServer((call) => {
      if (call.method === "GET" && call.path === `/api/lobbies/${CODE}`) {
        return { status: 200, body: { kind: "room", code: CODE, mode, host: { profileId: "p-ana", username: "Ana#1" } } };
      }
      if (call.method === "GET" && call.path === "/api/decks") return { status: 200, body: decks };
      if (call.method === "GET" && call.path === "/api/social") return { status: 200, body: { incoming: [], outgoing: [], unread: {} } };
      if (call.method === "GET" && call.path === "/api/friends") {
        return { status: 200, body: { friends: [], incoming: [], outgoing: [], blocked: [] } };
      }
      if (call.method === "POST" && call.path === roomJoin) return refusal(409, "full", FULL);
      return undefined;
    });
    render(<LobbyScreen token="tok-guard" code={CODE} />);
    const card = await screen.findByTestId(lobbyTestid.joinCard, undefined, SLOW);
    await waitFor(() => {
      expect(within(card).queryAllByRole("option").length).toBeGreaterThan(0);
    }, SLOW);
    fireEvent.click(within(card).getByTestId(lobbyTestid.joinRoom));
    expect(await within(card).findByTestId(lobbyTestid.error, undefined, SLOW)).toHaveTextContent(FULL);
    fireEvent.change(within(card).getByTestId(pick), { target: { value } });
    expect(within(card).queryByTestId(lobbyTestid.error), `the ${mode} room's alert after its pick changed`).toBeNull();
    expect(server.to("POST", roomJoin)).toHaveLength(1);
    cleanup();
    vi.unstubAllGlobals();
  }
}

/** `lobby/LobbyScreen.tsx`'s `Lobby`: a refused invite (R3874000) and a refused action drop their alert when the next request is sent. */
async function lobbyScreenAction(): Promise<void> {
  const CODE = "K7Q2XM";
  const settings = `/api/lobbies/${CODE}/settings`;
  const MESSAGE = "too many invites; try again later";
  const BUSY = "the lobby is busy";
  const view = {
    kind: "lobby",
    code: CODE,
    settings: { format: "duel", mode: "random" },
    expiresAt: Date.now() + 900_000,
    you: "host",
    yourPick: null,
    seats: [
      { role: "host", player: { profileId: "p-ana", username: "Ana#1", status: "online" }, state: "choosing", deck: null, random: false },
      { role: "guest", player: { profileId: "p-bo", username: "Bo#2", status: "online" }, state: "choosing", deck: null, random: false },
    ],
    startedAt: null,
    matchId: null,
    seriesId: null,
  };
  const serve = (refuseFirstSettings: boolean) => {
    let posted = 0;
    return stubServer((call) => {
      if (call.method === "GET" && call.path === `/api/lobbies/${CODE}`) return { status: 200, body: view };
      if (call.method === "POST" && call.path === settings) {
        posted += 1;
        return refuseFirstSettings && posted === 1 ? refusal(409, "busy", BUSY) : { status: 204 };
      }
      if (call.method === "GET" && call.path === "/api/decks") return { status: 200, body: DECKS };
      if (call.method === "GET" && call.path === "/api/social") return { status: 200, body: { incoming: [], outgoing: [], unread: {} } };
      if (call.method === "GET" && call.path === "/api/friends") {
        return { status: 200, body: { friends: [], incoming: [], outgoing: [], blocked: [] } };
      }
      return undefined;
    });
  };
  signIn("tok-guard");
  at(`/lobby/${CODE}`);

  // An invite refused on Play together is said once; the next request clears it.
  holdInviteRefusal(CODE, MESSAGE);
  let server = serve(false);
  render(<LobbyScreen token="tok-guard" code={CODE} />);
  expect(await screen.findByTestId(lobbyTestid.error, undefined, SLOW)).toHaveTextContent(MESSAGE);
  fireEvent.change(screen.getByTestId(lobbyTestid.settings), { target: { value: "bo1" } });
  expect(screen.queryByTestId(lobbyTestid.error), "the held invite refusal after the next request was sent").toBeNull();
  await waitFor(() => {
    expect(server.to("POST", settings)).toHaveLength(1);
  }, SLOW);
  cleanup();
  vi.unstubAllGlobals();

  // An action the server refuses is said until the next request.
  server = serve(true);
  render(<LobbyScreen token="tok-guard" code={CODE} />);
  fireEvent.change(await screen.findByTestId(lobbyTestid.settings, undefined, SLOW), { target: { value: "bo1" } });
  expect(await screen.findByTestId(lobbyTestid.error, undefined, SLOW)).toHaveTextContent(BUSY);
  await waitFor(() => {
    expect(screen.getByTestId(lobbyTestid.settings)).toBeEnabled();
  }, SLOW);
  fireEvent.change(screen.getByTestId(lobbyTestid.settings), { target: { value: "bo3" } });
  expect(screen.queryByTestId(lobbyTestid.error), "the refused action's alert after the next request was sent").toBeNull();
  await waitFor(() => {
    expect(server.to("POST", settings)).toHaveLength(2);
  }, SLOW);
}

/** The daily dialog opened on `DailyRoute`, a send to `/api/daily/challenges` refused, its alert watched across every input. */
async function dailyNewDialog(): Promise<void> {
  const server = stubServer((call) => {
    if (call.method === "POST" && call.path === "/api/daily/challenges") return refusal(409, "not-friends", "You are not friends with them.");
    return dailyReads(call, { list: dailyList([]) });
  });
  render(<DailyRoute />);
  fireEvent.click(await screen.findByTestId(dailyTestid.newGame, undefined, SLOW));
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
  const changes: [string, () => unknown][] = [
    ["friend", () => fireEvent.change(within(dialog).getByTestId(dailyTestid.friend), { target: { value: "f-bea" } })],
    [
      "time per move",
      () => fireEvent.click(within(dialog).getByTestId(dailyPerMoveTestid(dailyConstants().DAILY_TIME_PER_MOVE_DAYS[1] ?? 0))),
    ],
    ["mode", () => fireEvent.click(within(dialog).getByTestId(dailyModeTestid("random")))],
    [
      "lean",
      async () => fireEvent.change(await within(dialog).findByTestId(dailyTestid.lean, undefined, SLOW), { target: { value: "newest" } }),
    ],
    ["format", () => fireEvent.change(within(dialog).getByTestId(dailyTestid.format), { target: { value: "core" } })],
    ["mode back", () => fireEvent.click(within(dialog).getByTestId(dailyModeTestid("bo1")))],
    [
      "deck",
      async () => fireEvent.change(await within(dialog).findByTestId(dailyTestid.deck, undefined, SLOW), { target: { value: "d-midrange" } }),
    ],
    ["tab", () => fireEvent.click(within(dialog).getByTestId(dailyKindTestid("queue")))],
  ];
  for (const [input, change] of changes) {
    await refused();
    await change();
    expect(within(dialog).queryByTestId(dailyTestid.dialogError), `the alert after the ${input} changed`).toBeNull();
    expect(server.to("POST", "/api/daily/challenges")).toHaveLength(sent);
  }
}

/** `daily/DailyRoute.tsx`'s accept dialog: a refused accept drops on a deck or lean change. */
async function dailyAcceptDialog(): Promise<void> {
  const { MS_PER_DAY } = dailyConstants();
  const REFUSED = "That challenge is no longer open.";
  for (const [mode, input] of [
    ["random", dailyTestid.lean],
    ["bo1", dailyTestid.deck],
  ] as const) {
    const incoming = {
      id: "ch-in",
      kind: "challenge",
      from: { profileId: "f-bob", username: "Bob#3" },
      to: { profileId: "me", username: "Me#1" },
      mode,
      perMoveDays: 1,
      expiresAt: Date.now() + MS_PER_DAY,
      createdAt: Date.now() - 1000,
    };
    const server = stubServer((call) => {
      if (call.method === "POST" && call.path === "/api/daily/challenges/ch-in/accept") return refusal(409, "gone", REFUSED);
      return dailyReads(call, { list: dailyList([incoming]) });
    });
    window.localStorage.clear();
    clearReadCache();
    signIn("tok-guard");
    at("/daily");
    render(<DailyRoute />);
    await waitFor(() => {
      expect(screen.getByTestId(dailyTestid.accept)).toBeEnabled();
    }, SLOW);
    fireEvent.click(screen.getByTestId(dailyTestid.accept));
    const dialog = await screen.findByTestId(dailyTestid.acceptDialog, undefined, SLOW);
    const picker = await within(dialog).findByTestId(input, undefined, SLOW);
    await waitFor(() => {
      expect(within(dialog).getByTestId(dailyTestid.acceptSend)).toBeEnabled();
    }, SLOW);
    fireEvent.click(within(dialog).getByTestId(dailyTestid.acceptSend));
    expect(await within(dialog).findByTestId(dailyTestid.dialogError, undefined, SLOW)).toHaveTextContent(REFUSED);
    fireEvent.change(picker, { target: { value: input === dailyTestid.lean ? "newest" : "d-midrange" } });
    expect(within(dialog).queryByTestId(dailyTestid.dialogError), `the ${mode} accept's alert after its pick changed`).toBeNull();
    expect(server.to("POST", "/api/daily/challenges/ch-in/accept")).toHaveLength(1);
    cleanup();
    vi.unstubAllGlobals();
  }
}

/** The one move the board's tests send: `daily/DailyBoard.tsx`. */
function dailyGame(over: Record<string, unknown> = {}): unknown {
  return {
    matchId: "g-1",
    seat: "p1",
    view: baseView(),
    legal: [{ type: "endTurn" }, { type: "concede" }],
    seq: 7,
    holds: [],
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

/** `daily/DailyBoard.tsx`: a finished game's refused rematch drops on a lean change. */
async function dailyBoardRematch(): Promise<void> {
  signIn("tok-guard");
  at("/daily/g-1");
  const server = stubServer((call) => {
    if (call.method === "GET" && call.path === "/api/daily/games/g-1") {
      return {
        status: 200,
        body: dailyGame({ view: baseView({ result: { winner: "p1", reason: "concede" } }), over: true, hasMove: false, legal: [] }),
      };
    }
    if (call.method === "GET" && call.path === "/api/decks") return { status: 200, body: { decks: [] } };
    if (call.method === "POST" && call.path === "/api/daily/challenges") return refusal(409, "not-friends", "You are not friends with them.");
    return undefined;
  });
  render(<DailyBoard matchId="g-1" />);
  await screen.findByTestId("result-overlay", undefined, SLOW);
  fireEvent.click(screen.getByTestId(dailyTestid.rematch));
  const dialog = await screen.findByTestId(dailyTestid.dialog, undefined, SLOW);
  await waitFor(() => {
    expect(within(dialog).getByTestId(dailyTestid.send)).toBeEnabled();
  }, SLOW);
  fireEvent.click(within(dialog).getByTestId(dailyTestid.send));
  expect(await within(dialog).findByTestId(dailyTestid.dialogError, undefined, SLOW)).toHaveTextContent("You are not friends with them.");
  fireEvent.change(await within(dialog).findByTestId(dailyTestid.lean, undefined, SLOW), { target: { value: "newest" } });
  expect(within(dialog).queryByTestId(dailyTestid.dialogError)).toBeNull();
  expect(server.to("POST", "/api/daily/challenges")).toHaveLength(1);
}

/** `daily/DailyBoard.tsx`: a refused move's alert goes when the next move is sent. */
async function dailyBoardMove(): Promise<void> {
  signIn("tok-guard");
  at("/daily/g-1");
  let sends = 0;
  const server = stubServer((call) => {
    if (call.method === "GET" && call.path === "/api/daily/games/g-1") return { status: 200, body: dailyGame() };
    if (call.method === "POST" && call.path === "/api/daily/games/g-1/actions") {
      sends += 1;
      return sends === 1 ? refusal(422, "illegal", "That move is not allowed.") : new Promise<Reply>(() => undefined);
    }
    return undefined;
  });
  render(<DailyBoard matchId="g-1" />);
  fireEvent.click(await screen.findByTestId("end-turn", undefined, SLOW));
  expect(await screen.findByTestId("action-error", undefined, SLOW)).toHaveTextContent("That move is not allowed.");
  await waitFor(() => {
    expect(screen.getByTestId("end-turn")).toBeEnabled();
  }, SLOW);
  fireEvent.click(screen.getByTestId("end-turn"));
  await waitFor(() => {
    expect(server.to("POST", "/api/daily/games/g-1/actions")).toHaveLength(2);
  }, SLOW);
  expect(screen.queryByTestId("action-error")).toBeNull();
}

/** `routes/Rematch.tsx`: a refused offer drops on a lean change, and when the offer is pressed again. */
async function rematchOffer(): Promise<void> {
  window.localStorage.setItem(PLAY_LEAN_SET_KEY, "Classic");
  try {
    let offers = 0;
    const server = stubServer((call) => {
      if (call.path !== "/api/matches/m-1/rematch") return undefined;
      if (call.method === "GET") {
        return { status: 200, body: { youOffered: null, opponentOffer: null, opponentHere: true, matchId: null, mode: "random" } };
      }
      offers += 1;
      return offers === 1 ? refusal(409, "busy", "finish your current match first") : new Promise<Reply>(() => undefined);
    });
    render(<RematchButtons token="tok-guard" matchId="m-1" connection="open" ranked />);
    fireEvent.click(await screen.findByTestId(rematchTestid.offer, undefined, SLOW));
    expect(await screen.findByRole("alert", undefined, SLOW)).toHaveTextContent("finish your current match first");
    fireEvent.change(screen.getByTestId(rematchTestid.leanNewest), { target: { value: "" } });
    expect(screen.queryByRole("alert"), "the alert after the lean changed").toBeNull();
    expect(server.to("POST", "/api/matches/m-1/rematch")).toHaveLength(1);

    // A second refusal, then the offer pressed again while its retry is out.
    offers = 0;
    fireEvent.click(screen.getByTestId(rematchTestid.offer));
    await screen.findByRole("alert", undefined, SLOW);
    fireEvent.click(screen.getByTestId(rematchTestid.offer));
    expect(screen.queryByRole("alert"), "the alert while the retry is out").toBeNull();
    expect(server.to("POST", "/api/matches/m-1/rematch")).toHaveLength(3);
  } finally {
    window.localStorage.removeItem(PLAY_LEAN_SET_KEY);
  }
}

/** `assault/day/DayScreen.tsx`: a refused start drops when the deck choice or the start level changes. */
function assaultDayStart(): Promise<void> {
  const assault = (start: Assault["start"]): Assault => ({
    constants: CONSTANTS,
    content: CONTENT,
    day: DAY,
    state: null,
    record: RECORD,
    records: { [DAY.date]: RECORD },
    looks: null,
    unkept: false,
    start,
    act: vi.fn(() => null),
    hold: vi.fn(),
    tryAgain: vi.fn(() => null),
    dismiss: vi.fn(),
  });
  for (const pick of [assaultTestid.option("preset", 0), assaultTestid.startLevel(1)]) {
    const start = vi.fn(() => ({ say: () => t("A new week's Assault has begun. Look it over and start again.") }));
    render(<DayScreen assault={assault(start)} saved={{ kind: "none" }} />);
    fireEvent.click(screen.getByTestId(assaultTestid.start));
    expect(screen.getByTestId(assaultTestid.startRefusal)).toBeInTheDocument();
    fireEvent.click(screen.getByTestId(pick));
    expect(screen.queryByTestId(assaultTestid.startRefusal), `the start alert after ${pick}`).toBeNull();
    expect(start).toHaveBeenCalledTimes(1);
    cleanup();
  }
  return Promise.resolve();
}

/** `game/deckbuilder/TrioImportPanel.tsx`: a refused import's reason drops when the code is edited. */
async function trioImport(): Promise<void> {
  const catalog = fixtureCatalog();
  const [one = []] = legalDecks();
  const code = encodeTrioCode("Refused", [{ name: "A", cards: one.slice(0, 2) }, null, null], catalog);
  const onImport = vi.fn(() => Promise.resolve({ ok: false as const, message: "Your decks changed while this import was on its way." }));
  render(
    <TrioImportPanel
      catalog={catalog}
      collection={fixtureCollection()}
      saved={{ decks: 0, trios: 0 }}
      limits={{ decks: 20, trios: 10, nameLength: 40 }}
      onImport={onImport}
      onImported={vi.fn()}
      onCancel={vi.fn()}
    />,
  );
  fireEvent.change(screen.getByTestId(TRIO_IMPORT_INPUT), { target: { value: code } });
  fireEvent.click(screen.getByTestId(TRIO_IMPORT_SUBMIT));
  expect(await screen.findByTestId(TRIO_IMPORT_ERROR)).toHaveTextContent("Your decks changed while this import was on its way.");
  fireEvent.change(screen.getByTestId(TRIO_IMPORT_INPUT), { target: { value: `${code} ` } });
  expect(screen.queryByTestId(TRIO_IMPORT_ERROR)).toBeNull();
  expect(onImport).toHaveBeenCalledTimes(1);
}

/** `game/deckbuilder/DeckHistory.tsx`: a refused restore drops when the panel is read again or Restore is tried again. */
async function deckHistoryRestore(): Promise<void> {
  const versions = [
    { id: "v2", name: "Aggro", cards: [], savedAt: Date.UTC(2026, 9, 27, 12) },
    { id: "v1", name: "Opener", cards: [], savedAt: Date.UTC(2026, 9, 26, 9, 30) },
  ];
  const restoreDeckVersion = vi
    .fn()
    .mockResolvedValueOnce({ ok: false, message: "That version is gone." })
    .mockResolvedValueOnce({ ok: false, message: "That version is gone." })
    .mockReturnValue(new Promise(() => undefined));
  const store = { deckVersions: vi.fn(() => Promise.resolve({ ok: true as const, versions })), restoreDeckVersion };
  render(<DeckHistory deckId="a" store={store} catalog={fixtureCatalog()} onRestored={vi.fn()} />);
  const refused = async (sent: number): Promise<void> => {
    fireEvent.click(await screen.findByTestId(deckHistoryRestoreId("v1"), undefined, SLOW));
    expect(await screen.findByRole("alert", undefined, SLOW)).toHaveTextContent("That version is gone.");
    expect(restoreDeckVersion).toHaveBeenCalledTimes(sent);
  };
  fireEvent.click(screen.getByTestId(DECK_HISTORY_BUTTON));
  await refused(1);
  fireEvent.keyDown(document, { key: "Escape" });
  fireEvent.click(screen.getByTestId(DECK_HISTORY_BUTTON));
  await within(await screen.findByTestId(DECK_HISTORY_PANEL)).findByTestId(deckHistoryRestoreId("v1"), undefined, SLOW);
  expect(screen.queryByRole("alert"), "the alert after the panel was opened again").toBeNull();
  await refused(2);
  // Restore pressed again clears the alert while the retry is out.
  fireEvent.click(screen.getByTestId(deckHistoryRestoreId("v1")));
  expect(screen.queryByRole("alert"), "the alert while the retry is out").toBeNull();
  expect(restoreDeckVersion).toHaveBeenCalledTimes(3);
}

const heldTokens = (over: object = {}) => ({ card: 0, cosmeticRare: 0, cosmeticEpic: 0, cosmeticLegendary: 0, cosmeticPack: 0, ...over });

/** `collection/LooksScreen.tsx`: a refused buy's error goes when a Buy is asked for again, and stays gone once cancelled. */
async function looksRedeem(): Promise<void> {
  const id = VERSION_SKETCH_FULL_ART_ID;
  const server = stubServer((call) => {
    if (call.method === "GET" && call.path === "/api/tokens") return { status: 200, body: { ...tokenBars(), tokens: heldTokens({ cosmeticEpic: 1 }) } };
    if (call.method === "POST" && call.path === "/api/tokens/redeem-cosmetic") {
      return refusal(400, "bad_request", "that level needs every level below it owned first");
    }
    return undefined;
  });
  const def = must(CATALOG["core-001"], "core-001");
  render(
    <FullArtOwned owned={ownedCardCosmetics({ cards: [{ cardId: "core-001", cosmeticId: VERSION_SKETCH_ID }], account: [] })}>
      <LooksScreen def={def} copies={MAX_COPIES} token="tok-guard" onClose={() => undefined} />
    </FullArtOwned>,
  );
  fireEvent.click(await screen.findByTestId(C.looksBuy(id), undefined, SLOW));
  fireEvent.click(screen.getByTestId(C.looksConfirm(id)));
  expect(await screen.findByTestId(C.looksError(id), undefined, SLOW)).toBeInTheDocument();
  await waitFor(() => {
    expect(screen.getByTestId(C.looksBuy(id))).toBeEnabled();
  }, SLOW);
  fireEvent.click(screen.getByTestId(C.looksBuy(id)));
  expect(screen.queryByTestId(C.looksError(id)), "the error once Buy asks again").toBeNull();
  fireEvent.click(screen.getByTestId(C.looksCancel(id)));
  expect(screen.queryByTestId(C.looksError(id)), "the error after Cancel").toBeNull();
  expect(server.to("POST", "/api/tokens/redeem-cosmetic")).toHaveLength(1);
}

/** `collection/TokenOffer.tsx`: a failed redeem's error goes when the offer is pressed again, and stays gone once cancelled. */
async function tokenOfferRedeem(): Promise<void> {
  const server = stubServer((call) => {
    if (call.method === "GET" && call.path === "/api/tokens") return { status: 200, body: { ...tokenBars(), tokens: heldTokens({ cosmeticEpic: 1 }) } };
    if (call.method === "POST" && call.path === "/api/tokens/redeem-cosmetic") return refusal(409, "conflict", "that cosmetic is already owned there");
    return undefined;
  });
  const read = vi.fn<(token: string) => Promise<OwnedByCard>>().mockResolvedValue(new Map());
  render(
    <ViewerFullArt token="tok-guard" gated read={read}>
      <OwnedCards collection={collectionOf()} defs={[must(CATALOG["core-001"], "core-001")]} token="tok-guard" />
    </ViewerFullArt>,
  );
  fireEvent.click(screen.getByTestId(C.card("core-001")));
  fireEvent.keyDown(screen.getByTestId(C.stripItem("foil-galaxy")), { key: "i" });
  const preview = screen.getByTestId(C.preview);
  fireEvent.click(await within(preview).findByTestId(C.tokenOffer("foil-galaxy"), undefined, SLOW));
  fireEvent.click(screen.getByTestId(C.tokenOfferConfirm("foil-galaxy")));
  expect(await within(preview).findByTestId(C.tokenOfferError("foil-galaxy"), undefined, SLOW)).toBeInTheDocument();
  fireEvent.click(within(preview).getByTestId(C.tokenOffer("foil-galaxy")));
  expect(within(preview).queryByTestId(C.tokenOfferError("foil-galaxy")), "the error once the offer asks again").toBeNull();
  fireEvent.click(screen.getByTestId(C.tokenOfferCancel("foil-galaxy")));
  expect(within(preview).queryByTestId(C.tokenOfferError("foil-galaxy")), "the error after Cancel").toBeNull();
  expect(server.to("POST", "/api/tokens/redeem-cosmetic")).toHaveLength(1);
}

/** `together/ChatPanel.tsx`: a failed earlier-messages load's error goes when loading earlier is tried again. */
async function chatEarlier(): Promise<void> {
  const ANN_ID = "f-ann";
  const FIRST = "cursor-1";
  const page = [
    { id: "msg-1", from: ANN_ID, to: "profile-1", body: "good luck", createdAt: "2026-10-14T09:01:00.000Z", read: true },
  ];
  let earlierCalls = 0;
  stubServer((call) => {
    if (call.path === "/api/auth/me") {
      return {
        status: 200,
        body: { profile: { id: "profile-1", status: "active" }, needsInviteCode: false, emailVerified: true, currentMatchId: null, email: null },
      };
    }
    if (call.method !== "GET" || call.path !== `/api/chat/${ANN_ID}`) return undefined;
    if (call.query.get("before") === null) return { status: 200, body: { messages: page, nextCursor: FIRST } };
    earlierCalls += 1;
    return earlierCalls === 1 ? refusal(503, "unavailable", "Try again later.") : new Promise<Reply>(() => undefined);
  });
  render(<ChatPanel friend={{ profileId: ANN_ID, username: "Ann#2" }} onClose={vi.fn()} />);
  fireEvent.click(await screen.findByTestId("chat-earlier", undefined, SLOW));
  await screen.findByTestId("chat-error", undefined, SLOW);
  await waitFor(() => {
    expect(screen.getByTestId("chat-earlier")).toBeEnabled();
  }, SLOW);
  fireEvent.click(screen.getByTestId("chat-earlier"));
  await waitFor(() => {
    expect(screen.queryByTestId("chat-error")).toBeNull();
  }, SLOW);
  expect(earlierCalls).toBe(2);
}

/** `routes/series.tsx`: a refused lock-in's alert goes when the deck choice changes, with no new send (#6919). */
async function seriesLockIn(): Promise<void> {
  const decks = [0, 1, 2].map((slot) => ({ slot, name: `Deck ${String(slot)}`, cards: [], won: false, games: 0 }));
  const SERVER_NOW = 1_000_000;
  const seriesView = {
    id: "series-1",
    status: "picking",
    gameNo: 1,
    winsNeeded: 3,
    maxGames: 5,
    pickDeadline: SERVER_NOW + 60_000,
    now: SERVER_NOW,
    currentMatchId: null,
    ranked: true,
    you: { seat: "p1", wins: 0, trioName: "Main trio", decks, pick: null, autoPick: false },
    opponent: { wins: 0, decks: decks.map(({ slot }) => ({ slot, won: false })), picked: false },
    games: [],
    result: null,
  };
  const server = stubServer((call) => {
    if (call.method === "GET" && call.path === "/api/series/series-1") return { status: 200, body: seriesView };
    if (call.method === "POST" && call.path === "/api/series/series-1/pick") {
      return refusal(409, "conflict", "The pick clock has run out for this game.");
    }
    return undefined;
  });
  render(<SeriesRoute seriesId="series-1" token="tok-guard" />);
  fireEvent.click(await screen.findByTestId(seriesTestid.pick(0), undefined, SLOW));
  fireEvent.click(screen.getByTestId(seriesTestid.lockIn));
  expect(await screen.findByTestId(seriesTestid.error, undefined, SLOW)).toHaveTextContent("The pick clock has run out");
  expect(server.to("POST", "/api/series/series-1/pick")).toHaveLength(1);
  fireEvent.click(screen.getByTestId(seriesTestid.pick(1)));
  expect(screen.queryByTestId(seriesTestid.error), "the alert after the deck choice changed").toBeNull();
  expect(server.to("POST", "/api/series/series-1/pick")).toHaveLength(1);
}

/** `packs/PackOpening.tsx`: the refusal under a sealed pack is hidden by a press until the next answer. */
function packRefusal(): Promise<void> {
  const NO_PACK = "no unopened pack of that kind";
  const onTear = vi.fn();
  render(<PackScene pack="Core" opened={null} busy={false} error={NO_PACK} left={0} batch={[]} onTear={onTear} onNext={vi.fn()} onClose={vi.fn()} />);
  expect(screen.getByTestId(packTestid.error)).toHaveTextContent(NO_PACK);
  const width = 100;
  screen.getByTestId(packTestid.object).getBoundingClientRect = () => ({ left: 0, top: 0, width, height: width * 1.4 }) as DOMRect;
  fireEvent.pointerDown(screen.getByTestId(packTestid.tear), { clientX: 0, pointerId: 1 });
  fireEvent.pointerMove(screen.getByTestId(packTestid.pack), { clientX: width / 2, pointerId: 1 });
  expect(screen.queryByTestId(packTestid.error), "the refusal once a retry drag starts").toBeNull();
  expect(onTear).not.toHaveBeenCalled();
  return Promise.resolve();
}

/** `together/ChallengeDialog.tsx`: a refused challenge drops when the deck, mode, lean, tab or a daily pick changes. */
async function challengeDialog(kind: "live" | "daily"): Promise<void> {
  const decks = { ...DECKS, decks: [...DECKS.decks, { ...must(DECKS.decks[0], "deck"), id: "d-control", name: "Control" }] };
  const sendPath = kind === "live" ? "/api/challenges" : "/api/daily/challenges";
  const server = stubServer((call) => {
    if (call.method === "GET" && call.path === "/api/decks") return { status: 200, body: decks };
    if (call.method === "POST" && call.path === sendPath) return refusal(409, "busy", "They are already in a game.");
    return undefined;
  });
  const onSent = vi.fn();
  render(<ChallengeDialog friend={ANN} onClose={vi.fn()} onSent={onSent} initialKind={kind} />);
  await screen.findByTestId(kind === "live" ? togetherTestid.challengeDeck : dailyTestid.deck, undefined, SLOW);
  await waitFor(() => {
    expect(screen.getByTestId(togetherTestid.challengeSend)).toBeEnabled();
  }, SLOW);
  let sent = 0;
  const refused = async (): Promise<void> => {
    fireEvent.click(screen.getByTestId(togetherTestid.challengeSend));
    sent += 1;
    expect(await screen.findByTestId(togetherTestid.challengeError, undefined, SLOW)).toHaveTextContent("They are already in a game.");
    expect(server.to("POST", sendPath)).toHaveLength(sent);
  };
  const perMove = dailyConstants().DAILY_TIME_PER_MOVE_DAYS;
  const changes: [string, () => unknown][] =
    kind === "live"
      ? [
          ["deck", () => fireEvent.change(screen.getByTestId(togetherTestid.challengeDeck), { target: { value: "d-control" } })],
          ["mode", () => fireEvent.click(screen.getByTestId(challengeModeTestid("random")))],
          [
            "lean",
            async () => fireEvent.change(await screen.findByTestId(togetherTestid.challengeLean, undefined, SLOW), { target: { value: "newest" } }),
          ],
          ["tab", () => fireEvent.click(screen.getByTestId(challengeKindTestid("daily")))],
        ]
      : [
          ["daily deck", () => fireEvent.change(screen.getByTestId(dailyTestid.deck), { target: { value: "d-control" } })],
          ["daily mode", () => fireEvent.click(screen.getByTestId(dailyModeTestid("random")))],
          ["daily time per move", () => fireEvent.click(screen.getByTestId(dailyPerMoveTestid(perMove[1] ?? perMove[0] ?? 0)))],
        ];
  for (const [input, change] of changes) {
    await refused();
    await change();
    expect(screen.queryByTestId(togetherTestid.challengeError), `the alert after the ${input} changed`).toBeNull();
    expect(server.to("POST", sendPath)).toHaveLength(sent);
  }
  expect(onSent).not.toHaveBeenCalled();
}

/** `routes/play.tsx`: a refused enqueue drops when the deck, trio, lean or format it was sent with changes. */
async function playQueueRefusal(pick: "deck" | "trio" | "lean" | "format"): Promise<void> {
  const REFUSED = "Finish your current match first.";
  const mode = pick === "deck" ? "bo1" : pick === "trio" ? "bo3" : "random";
  const trios = ["t-a", "t-b"].map((id) => ({ id, name: `Trio ${id}`, deckIds: [null, null, null], createdAt: 0, updatedAt: 0 }));
  const server = stubServer((call) => {
    if (call.method === "GET" && call.path === "/api/decks") return { status: 200, body: { ...TWO_DECKS, trios } };
    if (call.method === "POST" && call.path === "/api/queue") return refusal(409, "busy", REFUSED);
    return undefined;
  });
  render(<PlayRoute token="tok-guard" />);
  await screen.findByTestId(playTestid.hub, undefined, SLOW);
  openMode(mode);
  const panel = await screen.findByTestId(playTestid.queuePanel, undefined, SLOW);
  if (pick === "deck") await within(panel).findByTestId(playTestid.deckSelect, undefined, SLOW);
  if (pick === "trio") await within(panel).findByTestId(playTestid.trioSelect, undefined, SLOW);
  if (pick === "lean" || pick === "format") await within(panel).findByTestId(playTestid.leanNewest, undefined, SLOW);
  if (pick === "format") await within(panel).findByTestId(playTestid.format, undefined, SLOW);
  fireEvent.click(within(panel).getByTestId(playTestid.queue));
  expect(await screen.findByTestId(playTestid.error, undefined, SLOW)).toHaveTextContent(REFUSED);
  if (pick === "deck") fireEvent.change(within(panel).getByTestId(playTestid.deckSelect), { target: { value: "d-midrange" } });
  if (pick === "trio") fireEvent.change(within(panel).getByTestId(playTestid.trioSelect), { target: { value: "t-b" } });
  if (pick === "lean") fireEvent.change(within(panel).getByTestId(playTestid.leanNewest), { target: { value: "newest" } });
  if (pick === "format") fireEvent.change(within(panel).getByTestId(playTestid.format), { target: { value: "core" } });
  expect(screen.queryByTestId(playTestid.error), `the alert after the ${pick} changed`).toBeNull();
  expect(server.to("POST", "/api/queue")).toHaveLength(1);
}

const CASES: Case[] = [
  { file: "lobby/LobbyPanel.tsx", what: "a refused create drops when the join code is typed", run: lobbyPanelCreate },
  { file: "lobby/LobbyPanel.tsx", what: "a bad-shape join message drops as the code is edited", run: lobbyPanelJoin },
  { file: "lobby/LobbyScreen.tsx", what: "a refused room join drops when the deck changes", run: () => lobbyScreenJoin("deck") },
  { file: "lobby/LobbyScreen.tsx", what: "a refused room join drops when the trio changes", run: () => lobbyScreenJoin("trio") },
  { file: "lobby/LobbyScreen.tsx", what: "a refused room join drops when the lean changes", run: () => lobbyScreenJoin("lean") },
  { file: "lobby/LobbyScreen.tsx", what: "a refused invite or action drops when the next request is sent", run: lobbyScreenAction },
  { file: "battlegrounds/Door.tsx", what: "a refused create drops when the join code is typed", run: battlegroundsDoorCreate },
  { file: "battlegrounds/CustomLobby.tsx", what: "a refused action drops when the next request is sent", run: battlegroundsLobbyAction },
  { file: "daily/NewDailyDialog.tsx", what: "a refused send drops when any of its inputs changes", run: dailyNewDialog },
  { file: "daily/DailyRoute.tsx", what: "a refused accept drops when the deck or lean changes", run: dailyAcceptDialog },
  { file: "daily/DailyBoard.tsx", what: "a refused rematch drops when the lean changes", run: dailyBoardRematch },
  { file: "daily/DailyBoard.tsx", what: "a refused move's error drops when the next move is sent", run: dailyBoardMove },
  { file: "routes/Rematch.tsx", what: "a refused offer drops on a lean change and when pressed again", run: rematchOffer },
  { file: "assault/day/DayScreen.tsx", what: "a refused start drops when the deck or start level changes", run: assaultDayStart },
  { file: "game/deckbuilder/TrioImportPanel.tsx", what: "a refused import drops when the code is edited", run: trioImport },
  { file: "game/deckbuilder/DeckHistory.tsx", what: "a refused restore drops on a new open or a retry", run: deckHistoryRestore },
  { file: "collection/LooksScreen.tsx", what: "a refused buy's error drops when Buy asks again", run: looksRedeem },
  { file: "collection/TokenOffer.tsx", what: "a failed redeem's error drops when the offer asks again", run: tokenOfferRedeem },
  { file: "together/ChallengeDialog.tsx", what: "a refused live challenge drops when the deck, mode, lean or tab changes", run: () => challengeDialog("live") },
  { file: "together/ChallengeDialog.tsx", what: "a refused daily challenge drops when a daily pick changes", run: () => challengeDialog("daily") },
  { file: "together/ChatPanel.tsx", what: "a failed earlier-messages load clears when tried again", run: chatEarlier },
  { file: "routes/series.tsx", what: "a refused lock-in drops when the deck choice changes", run: seriesLockIn },
  { file: "packs/PackOpening.tsx", what: "a refused open is hidden by a retry drag", run: packRefusal },
  { file: "routes/play.tsx", what: "a refused enqueue drops when the deck changes", run: () => playQueueRefusal("deck") },
  { file: "routes/play.tsx", what: "a refused enqueue drops when the trio changes", run: () => playQueueRefusal("trio") },
  { file: "routes/play.tsx", what: "a refused enqueue drops when the lean changes", run: () => playQueueRefusal("lean") },
  { file: "routes/play.tsx", what: "a refused enqueue drops when the format changes", run: () => playQueueRefusal("format") },
];

beforeEach(() => {
  window.localStorage.clear();
  clearReadCache();
  signIn("tok-guard");
  at("/play");
});

afterEach(() => {
  cleanup();
  resetLocaleForTests();
  resetCosmeticsForTests();
  resetOwnedFullArtForTests();
  resetNewLevelsForTests();
  vi.useRealTimers();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  bindingFixtures.assaultDayDeck.mockClear();
  window.localStorage.clear();
});

describe("#6959 a refused send's alert drops once its inputs change", () => {
  it.each(CASES.map((c) => [`${c.file}: ${c.what}`, c] as const))("%s", async (_name, c) => {
    await c.run();
  });
});

// --- the whole-tree scan ----------------------------------------------------------------------------------------------------

/** The client's own sources: no tests, fixtures, generated wire types or the WebAssembly package. */
function sources(dir: string = SRC): string[] {
  return readdirSync(dir).flatMap((name) => {
    const path = join(dir, name);
    if (statSync(path).isDirectory()) return ["test", "pkg", "wasm", "generated"].includes(name) ? [] : sources(path);
    return /\.tsx$/u.test(name) && !/\.test\.tsx$/u.test(name) ? [path] : [];
  });
}

/** The text with block comments and whole-line `//` comments blanked, so a comment's example is not code. */
function code(text: string): string {
  return text.replace(/\/\*[\s\S]*?\*\//gu, "").replace(/^[ \t]*\/\/.*$/gmu, "");
}

/** A component that drops a refusal (`setError(null)`, `setRefusal(null)`, …) and draws an alert holds the pattern. */
const CLEARS_A_REFUSAL = /\bset\w*(?:Error|Refus\w*|Fail\w*)\(null\)/u;
const DRAWS_AN_ALERT = /role="alert"/u;
/** A case's file may also hand its refusal to the board, which draws the alert (`daily/DailyBoard.tsx`, `<Game error={…}>`). */
const HANDS_ON_A_REFUSAL = /\berror=\{/u;

const FORM = "an account or sign-in form: its messages answer the field typed, not a pick of a send";
const READ = "a read's failure (Try again), not a send's refusal about picks";
const ACTION = "a one-press action with no pick beside it: pressing it again clears the last answer";

/**
 * Sources that match the scan and are not send dialogs a player edits the inputs of. Each reason is one line; a file
 * that gains a pick beside its refusal leaves this list and joins `CASES`.
 */
const EXEMPT: Record<string, string> = {
  "auth/ConsentPrompt.tsx": FORM,
  "auth/GuestScreen.tsx":
    "a visitor's age and terms form: each message drops as its field changes, and a failed check is no field's, so Try again clears it (auth/GuestGate.test.tsx)",
  "bots/BotsPage.tsx":
    "the mint form's refusal drops as its name, scopes or life change (bots/bots.test.tsx), and Revoke is a one-press action: pressing it again clears the last answer",
  "auth/LinkedAccounts.tsx": FORM,
  "auth/MoveToExisting.tsx": FORM,
  "auth/TwoStepSettings.tsx": FORM,
  "auth/UsernameField.tsx": FORM,
  "auth/UsernamePrompt.tsx": FORM,
  "routes/account.tsx": FORM,
  "routes/invite.tsx": FORM,
  "routes/login.tsx": FORM,
  "routes/reset-password.tsx": FORM,
  "routes/shared-login.tsx": FORM,
  "duos/DuosRoute.tsx": "the co-op rematch offer reads the device's lean and has no picker of its own: Rematch pressed again clears it",
  "daily/NotificationSettings.tsx": "a read's failure (`setLoadError`) and the toggles' `useAct` answer, which each press replaces: no picks beside it",
  "routes/replays.tsx": "the download and open buttons each clear their last failure when pressed, and no pick sits beside them",
  "dungeon/start/StartScreen.tsx": "the refusal is keyed to the Embers and level it was about (R6707000) and goes when either changes, with its own test",
  "game/deckbuilder/DeckEditor.tsx": "a card the deck refused (`refusedCardId`): marks a card, not a send's alert",
  "inbox/InboxPanel.tsx": ACTION,
  "jlards/Door.tsx": `Find a match is ${ACTION}`,
  "collection/FaceTiles.tsx": ACTION,
  "puzzles/BattleScreen.tsx": `Rematch is ${ACTION}; the rest is ${READ}`,
  "puzzles/RushScreen.tsx": READ,
  "replay/OpenedReplay.tsx": READ,
  "replay/ReplayPlayer.tsx": READ,
  "routes/GameBanner.tsx": "the live banner's Abandon is a one-press action with no pick beside it: pressing it again clears the last failure (R5381000)",
  "routes/NewsPanel.tsx": READ,
  "routes/QuestsPanel.tsx": ACTION,
  "shell/QueueBanner.tsx": "the queue banner's Cancel is a one-press action with no pick beside it: pressing it again clears the last failure (R3729001)",
  "shop/CosmeticOffers.tsx": "Buy is a one-press action with no pick beside it: pressing it again, or another offer, clears the last refusal",
  "shop/CosmeticPacks.tsx": ACTION,
  "shop/PackDetail.tsx": ACTION,
  "together/ChallengeToast.tsx": "answers an incoming challenge (Accept, Decline): no picks; each press clears the last answer",
  "together/FriendRows.tsx": ACTION,
  "together/ShareReplay.tsx": ACTION,
  "together/TogetherPanels.tsx": ACTION,
  "together/RushChallenges.tsx": ACTION,
};

const rel = (path: string): string => relative(SRC, path).split("\\").join("/");

describe("#6959 every component that shows a refusal is held by a case or exempted with its reason", () => {
  const listed = new Set(CASES.map((c) => c.file));
  const candidates = sources().filter((path) => {
    const text = code(readFileSync(path, "utf8"));
    return CLEARS_A_REFUSAL.test(text) && DRAWS_AN_ALERT.test(text);
  });

  it("names every case's file, and the file still draws an alert", () => {
    for (const file of listed) {
      const text = code(readFileSync(join(SRC, file), "utf8"));
      expect(DRAWS_AN_ALERT.test(text) || HANDS_ON_A_REFUSAL.test(text), `${file} no longer draws an alert: drop its case`).toBe(true);
    }
  });

  it("finds each refusal-clearing component in CASES or in EXEMPT", () => {
    const missing = candidates.map(rel).filter((file) => !listed.has(file) && !(file in EXEMPT));
    expect(
      missing,
      `${missing.join(", ")} clear a refusal and draw an alert, and are in neither CASES nor EXEMPT in apps/web/src/guards/refusal-alert.test.tsx: add a case or exempt it, with a reason`,
    ).toEqual([]);
  });

  it("keeps EXEMPT free of files that moved, were deleted, or got a case", () => {
    const found = new Set(candidates.map(rel));
    const stale = Object.keys(EXEMPT).filter((file) => !found.has(file) || listed.has(file));
    expect(stale, `${stale.join(", ")} no longer match the scan or have a case: remove them from EXEMPT`).toEqual([]);
  });
});
