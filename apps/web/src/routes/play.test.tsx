// `/play`: the lobby's modes, choices and refusals (R257), and its watch. The watch: only one side's HTTP
// response carries the match (or series) id, so the other side reads its own `currentMatchId` /
// `currentSeriesId` on every mount: a reload after pairing loses `waiting`. The modes: the lobby sends intent
// (`ModeChoice`) and relays what the server said; its verdict is the shared validator's, as UX.

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";

import { DECK_SIZE, FORMAT_TABLE } from "@jackioh/engine/config";
import { LEAN_NEWEST, newestShippedSet, type CardDef, type CardDefs } from "@jackioh/shared";
import { validateDeck, validateTrio, type LoadoutResult } from "@jackioh/validator";

import {
  DECK_NAME_MAX_LENGTH,
  MAX_SAVED_DECKS,
  MAX_SAVED_TRIOS,
  QUEUE_ENDED_AFTER_READS,
  QUEUE_POPULATION_POLL_SECONDS,
  SERIES_POLL_SECONDS,
} from "@jackioh/server-config";
import { QUEUE_FORMAT_KEY, forgetQueued, readQueued, rememberQueued } from "../net/liveGame.ts";
import { MenuShellContext } from "../shell/context.ts";
import { QueueBanner } from "../shell/QueueBanner.tsx";
import { menuShellTestid } from "../shell/testids.ts";
import { expireRead, keepRead } from "../net/readCache.ts";
import { clearSession, writeSession } from "../net/session.ts";
import {
  ApiRequestError,
  ApiUnreachableError,
  dequeue,
  enqueue,
  getCollection,
  getDecks,
  getMatchRanks,
  getMe,
  getOwnRank,
  getPopulation,
  type DecksResponse,
  type EnqueueResponse,
  type OwnRankResponse,
  type QueueMode,
  type SavedDeck,
  type SavedTrio,
} from "../net/api.ts";
import { navigate, paths, playSoloPath, wardrobePath } from "../net/navigate.ts";
import { createLobby, getMyLobbies } from "../lobby/api.ts";
import { getDuosLive } from "../net/duos.ts";
import { getFriends, type FriendsList } from "../net/social.ts";
import { upTo } from "../breakpoints.ts";
import { lobbyTestid } from "../lobby/testids.ts";
import { openMode } from "../test/playMode.ts";
import { settle } from "../test/settle.ts";
import { at, must } from "../test/stubServer.ts";
import { dialogTestid } from "../game/Dialog.tsx";
import { PLAY_GROUPS, playCards } from "./playModes.ts";
import { expectSkeleton } from "../test/skeleton.ts";
import { announceWallet } from "../economy/wallet.ts";
import { deferSceneDataForTests } from "../cards/art/sceneLoader.ts";
import { currentCatalog } from "../game/currentCatalog.ts";
import { PLAY_LEAN_NEWEST_KEY, PLAY_LEAN_SET_KEY, leanLabel } from "../game/LeanNewest.tsx";
import { PLAY_FORMAT_KEY } from "../game/playFormat.ts";
import PlayRoute, {
  LOBBY_UNREACHABLE_AFTER_READS,
  MATCH_FOUND_STATUS,
  MODE_LABEL,
  PLAY_CHOICE_KEY,
  pairTargetOf,
  playModeTestid,
  playTestid,
  playWaitTestid,
  recentGamesWords,
} from "./play.tsx";
import { formatNumber, resetLocaleForTests, setLocale, t } from "../i18n/i18n.ts";
import { loadFailedTestid } from "../failed/LoadFailed.tsx";
import { expectLoadFailed } from "../test/failed.ts";
import { playCardRankTestid, playGroupTestid } from "./playTestids.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { resetVisibility, setVisibility } from "../test/setup.ts";
import { restoreWakeLock, stubWakeLock } from "../test/wakeLock.ts";
import { expectOnePageTitle } from "../test/pageTitle.ts";

vi.mock("../net/api.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../net/api.ts")>();
  return {
    ...actual,
    getMe: vi.fn(),
    enqueue: vi.fn(),
    dequeue: vi.fn(),
    getDecks: vi.fn(),
    getCollection: vi.fn(),
    getPopulation: vi.fn(),
    getOwnRank: vi.fn(),
    getMatchRanks: vi.fn(),
  };
});
vi.mock("../lobby/api.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../lobby/api.ts")>();
  return { ...actual, createLobby: vi.fn(), getMyLobbies: vi.fn() };
});
vi.mock("../net/duos.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../net/duos.ts")>();
  return { ...actual, getDuosLive: vi.fn() };
});
vi.mock("../net/social.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../net/social.ts")>();
  return { ...actual, getFriends: vi.fn(), cachedFriends: vi.fn() };
});
vi.mock("../game/currentCatalog.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../game/currentCatalog.ts")>();
  return { ...actual, currentCatalog: vi.fn() };
});
vi.mock("../net/navigate.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../net/navigate.ts")>();
  return { ...actual, navigate: vi.fn() };
});

const TOKEN = "token-1";
/** R10049001: the one sentence of the wait. */
const QUEUED = "We'll take you to your game from any screen.";

function me(currentMatchId: string | null, currentSeriesId: string | null = null) {
  return {
    profile: { id: "p1", status: "active" as const },
    emailVerified: true,
    currentMatchId,
    currentSeriesId,
    email: "player1@example.com",
  };
}

// fixtures: a catalog, a collection that owns one of everything, four decks and two trios

function cardId(n: number): string {
  return `core-${String(n).padStart(3, "0")}`;
}

function run(from: number): string[] {
  return Array.from({ length: DECK_SIZE }, (_, i) => cardId(from + i));
}

const ALL_IDS = Array.from({ length: DECK_SIZE * 3 }, (_, i) => cardId(i + 1));

const DEFS: CardDefs = Object.fromEntries(
  ALL_IDS.map((id) => [id, { id, name: `Card ${id}`, token: false, tags: [] } as unknown as CardDef]),
);

function deck(id: string, name: string, cards: string[]): SavedDeck {
  return { id, name, cards, catalogVersion: "v1", portrait: null, createdAt: 0, updatedAt: 0 };
}

const AGGRO = deck("d-aggro", "Aggro", run(1));
const HALF = deck("d-half", "Half Built", run(1).slice(0, 5));
const CONTROL = deck("d-control", "Control", run(1 + DECK_SIZE));
const RAMP = deck("d-ramp", "Ramp", run(1 + 2 * DECK_SIZE));

function trio(id: string, name: string, deckIds: SavedTrio["deckIds"]): SavedTrio {
  return { id, name, deckIds, createdAt: 0, updatedAt: 0 };
}

const MAIN = trio("t-main", "Main trio", [AGGRO.id, CONTROL.id, RAMP.id]);
const LOOSE = trio("t-loose", "Loose trio", [AGGRO.id, HALF.id, null]);

function decksAnswer(decks: SavedDeck[], trios: SavedTrio[]): DecksResponse {
  return {
    catalogVersion: "v1",
    decks,
    trios,
    limits: { decks: MAX_SAVED_DECKS, trios: MAX_SAVED_TRIOS, nameLength: DECK_NAME_MAX_LENGTH },
  };
}

/** Everyone owns one of every card here, as the collection answer below says. */
const OWNED: Record<string, number> = Object.fromEntries(ALL_IDS.map((id) => [id, 1]));

/** The validator's sentences, computed: `messages.test.ts` fails any client file that copies them. */
function messagesOf(result: LoadoutResult): string[] {
  return result.ok ? [] : result.errors.map((error) => error.message);
}

function openTicket(mode: QueueMode): EnqueueResponse {
  return { ticketId: "tk-1", status: "open", matchId: null, seriesId: null, mode };
}

/** `GET /api/ranked`'s answer: a Normal Grape III with one pip, unless a test overrides it. */
function rankBody(over: Partial<OwnRankResponse> = {}): OwnRankResponse {
  return {
    season: "v0.2",
    ladder: "constructed",
    profileId: "5d0c7a1e-0b9f-4c55-9a3e-6f2d8b1c4e70",
    username: "Max#3",
    rank: { tier: "normal", division: 3, pips: 1, pipsPerDivision: 3, floor: "rotten" },
    streak: 2,
    record: { games: 10, wins: 7, losses: 2, draws: 1 },
    badges: [],
    ...over,
  };
}

/** A friends list of one friend a status. */
function friendsList(statuses: readonly FriendsList["friends"][number]["status"][]): FriendsList {
  return {
    friends: statuses.map((status, k) => ({
      profileId: `friend-${String(k)}`,
      username: `friend${String(k)}`,
      status,
      matchId: null,
      watchable: false,
      since: "2026-12-01T00:00:00Z",
    })),
    incoming: [],
    outgoing: [],
    blocked: [],
  };
}

beforeEach(() => {
  try {
    window.localStorage.clear();
  } catch {
    // nothing to clear
  }
  vi.mocked(getMe).mockResolvedValue(me(null));
  vi.mocked(getDecks).mockResolvedValue(decksAnswer([AGGRO, HALF, CONTROL, RAMP], [MAIN, LOOSE]));
  vi.mocked(currentCatalog).mockReturnValue({ version: "v1", cards: DEFS });
  vi.mocked(getCollection).mockResolvedValue({
    catalogVersion: "v1",
    entries: ALL_IDS.map((id) => ({ cardId: id, quantity: 1 })),
  });
  vi.mocked(getPopulation).mockResolvedValue({ gamesLastHour: 12, expectedWaitSeconds: { bo1: 30, bo3: null, random: 90, jlards: null } });
  vi.mocked(getOwnRank).mockResolvedValue(rankBody());
  vi.mocked(getMyLobbies).mockResolvedValue({ lobbies: [] });
  // R3732002: the co-op lobby panel under the duel's asks whether a co-op game is live.
  vi.mocked(getDuosLive).mockResolvedValue({ matchId: null });
  // R9987000: Challenge a friend's details say how many are online.
  vi.mocked(getFriends).mockResolvedValue(friendsList([]));
  // R9565000: Leave reads the answer; an open ticket is the usual one.
  vi.mocked(dequeue).mockResolvedValue({ cancelled: true });
});

afterEach(() => {
  cleanup();
  vi.resetAllMocks();
  try {
    window.localStorage.clear();
  } catch {
    // nothing to clear
  }
});

/** R9987000: picks a card the hub shows beside it, and yields the details panel. */
function pickCard(testid: string): HTMLElement {
  const card = screen.getByTestId(testid);
  if (card.getAttribute("aria-current") !== "true") fireEvent.click(card);
  return screen.getByTestId(playTestid.detail);
}

/** R9987000: the window is as narrow as a phone's, so a card's details open over the hub. */
function narrowWindow(): void {
  const original = window.matchMedia;
  window.matchMedia = ((query: string) => ({ ...original(query), matches: query === upTo("medium"), media: query })) as typeof window.matchMedia;
  onTestFinished(() => {
    window.matchMedia = original;
  });
}

/** Open `mode`'s panel again, after a wait ended: the cards were locked while it lasted. */
async function reopen(mode: QueueMode): Promise<void> {
  await waitFor(() => {
    expect(screen.getByTestId(playModeTestid(mode))).not.toBeDisabled();
  });
  openMode(mode);
  await screen.findByTestId(playTestid.queuePanel);
}

/** Render the hub, wait for its decks to load, and open `open`'s panel (`null`: the hub alone). */
async function renderLobby(open: QueueMode | null = "bo1"): Promise<void> {
  render(<PlayRoute token={TOKEN} />);
  await waitFor(() => {
    expect(vi.mocked(getDecks)).toHaveBeenCalled();
  });
  await screen.findByTestId(playTestid.hub);
  if (open === null) return;
  openMode(open);
  await screen.findByTestId(playTestid.queuePanel);
  if (open === "bo1") await screen.findByTestId(playTestid.deckSelect);
  if (open === "bo3") await screen.findByTestId(playTestid.trioSelect);
}

// the watch

describe("the lobby's match watch", () => {
  /** The reload case: `waiting` is component state, so a refresh clears it. */
  it("sends an already-paired player to the board on mount, without queueing again", async () => {
    vi.mocked(getMe).mockResolvedValue(me("match-42"));
    render(<PlayRoute token={TOKEN} />);

    // The pairing announces itself for one beat (`MATCH_FOUND_NAV_DELAY_MS`) before the
    // navigation lands it, so every navigation below waits past that beat.
    await waitFor(
      () => {
        expect(vi.mocked(navigate)).toHaveBeenCalledWith("/match/match-42");
      },
      { timeout: 5000 },
    );
  });

  it("R259 sends a player between the games of a series to the series screen on mount", async () => {
    vi.mocked(getMe).mockResolvedValue(me(null, "series-7"));
    render(<PlayRoute token={TOKEN} />);

    await waitFor(
      () => {
        expect(vi.mocked(navigate)).toHaveBeenCalledWith("/series/series-7");
      },
      { timeout: 5000 },
    );
  });

  it("R10043002 leads to the wardrobe", async () => {
    await renderLobby(null);
    expect(screen.getByTestId(playTestid.wardrobe)).toHaveAttribute("href", wardrobePath("portrait"));
  });

  it("leaves a player who is in no match exactly where they are", async () => {
    render(<PlayRoute token={TOKEN} />);

    await waitFor(() => {
      expect(vi.mocked(getMe)).toHaveBeenCalled();
    });
    expect(vi.mocked(navigate)).not.toHaveBeenCalled();
  });

  it("a woken page reads the wait again at once, and a hidden tab reads nothing", async () => {
    const visibility = Object.getOwnPropertyDescriptor(document, "visibilityState");
    /** Lets a read that has been answered reach its handler and clear its in-flight mark. */
    const settled = async (): Promise<void> => {
      await act(async () => {
        await new Promise<void>((resolve) => setTimeout(resolve, 0));
      });
    };
    try {
      rememberQueued("bo1");
      render(<PlayRoute token={TOKEN} />);
      await waitFor(() => {
        expect(vi.mocked(getMe)).toHaveBeenCalledTimes(1);
      });
      await settled();

      setVisibility("hidden");
      await settled();
      expect(vi.mocked(getMe)).toHaveBeenCalledTimes(1);

      setVisibility("visible");
      await waitFor(() => {
        expect(vi.mocked(getMe)).toHaveBeenCalledTimes(2);
      });
      await settled();
      expect(vi.mocked(navigate)).not.toHaveBeenCalled();

      // Paired while the tab slept: the wake finds the match and takes the player there.
      vi.mocked(getMe).mockResolvedValue(me("match-42"));
      setVisibility("visible");
      expect(await screen.findByTestId(playTestid.status)).toHaveTextContent(MATCH_FOUND_STATUS);
      await waitFor(
        () => {
          expect(vi.mocked(navigate)).toHaveBeenCalledWith("/match/match-42");
        },
        { timeout: 5000 },
      );
    } finally {
      if (visibility === undefined) Reflect.deleteProperty(document, "visibilityState");
      else Object.defineProperty(document, "visibilityState", visibility);
    }
  });

  it("R3205000 the queue wait on /play keeps reading the account while the tab is hidden", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    const period = SERIES_POLL_SECONDS * 1000;
    try {
      rememberQueued("bo1");
      render(<PlayRoute token={TOKEN} />);
      await settle({ advance: 0 });
      expect(vi.mocked(getMe)).toHaveBeenCalledTimes(1);

      // Its reads keep the queue ticket alive (R897000): a hidden tab sends them as a visible one does.
      setVisibility("hidden");
      await settle({ advance: period });
      expect(vi.mocked(getMe)).toHaveBeenCalledTimes(2);
      await settle({ advance: period });
      expect(vi.mocked(getMe)).toHaveBeenCalledTimes(3);
    } finally {
      resetVisibility();
      vi.useRealTimers();
    }
  });

  /** A lobby that cannot reach the server is still a lobby, not an error screen. */
  it("ignores a failed read rather than surfacing it as a lobby error", async () => {
    vi.mocked(getMe).mockRejectedValue(new Error("network down"));
    render(<PlayRoute token={TOKEN} />);

    await waitFor(() => {
      expect(vi.mocked(getMe)).toHaveBeenCalled();
    });
    expect(vi.mocked(navigate)).not.toHaveBeenCalled();
    expect(screen.queryByTestId(playTestid.error)).toBeNull();
  });
});

function precedes(first: HTMLElement, second: HTMLElement): boolean {
  return (first.compareDocumentPosition(second) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;
}

describe("R1578000 R3729000 R8375000 the Play hub", () => {
  const LINKS: readonly (readonly [string, string])[] = [
    // #3727: daily games.
    [playTestid.daily, paths.daily],
    [playTestid.challenge, paths.together],
    [playTestid.practice, paths.practice],
    // B13: the Play hub links the Dungeon run.
    [playTestid.dungeon, paths.dungeon],
    [playTestid.tutorial, paths.tutorial],
  ];

  it("R3223000 the hub has one visible h1, the PageTitle, signed in and signed out", async () => {
    await renderLobby(null);
    expectOnePageTitle("Play");
    expect(screen.queryByRole("heading", { name: "JackiOh" })).toBeNull();

    cleanup();
    render(<PlayRoute token={null} />);
    expectOnePageTitle("Play");
  });

  it("R3729000 R9987000 R10049000 the hub shows three groups of cards in order, each card its name alone, and the picked one's words in the panel", async () => {
    await renderLobby(null);

    const hub = screen.getByTestId(playTestid.hub);
    const groups = within(hub).getAllByRole("heading", { level: 2 }).map((heading) => heading.textContent);
    expect(groups.slice(0, PLAY_GROUPS.length)).toEqual(["Online", "With friends", "Solo"]);
    for (const group of PLAY_GROUPS) expect(within(hub).getByTestId(playGroupTestid(group))).toBeInTheDocument();
    const cards = playCards({ signedIn: true, dailyWaiting: 0 });
    expect(cards.map((card) => card.id)).toEqual([
      "bo1",
      "random",
      "bo3",
      "daily",
      "lobby",
      "challenge",
      "practice",
      "dungeon",
      "assault",
      "puzzles",
      "tutorial",
    ]);
    for (const card of cards) {
      expect(within(hub).getByTestId(card.testid)).toHaveAccessibleName(card.resets === null ? card.name : new RegExp(`^${card.name} ?Resets in `, "u"));
      const detail = pickCard(card.testid);
      expect(within(hub).getAllByRole("button", { current: true })).toEqual([within(hub).getByTestId(card.testid)]);
      expect(within(detail).getByRole("heading", { level: 2 })).toHaveTextContent(card.name);
      if (card.line !== null) expect(detail).toHaveTextContent(card.line);
      for (const [field, words] of [["time", card.time], ["needs", card.needs]] as const) {
        const row = detail.querySelector(`[data-field="${field}"] dd`);
        if (words === null) expect(row, `${card.id} ${field}`).toBeNull();
        else expect(row, `${card.id} ${field}`).toHaveTextContent(words);
      }
      expect(detail.querySelector("[data-mode-art]"), card.id).toHaveAttribute("data-mode-art", card.id);
      expect(detail, card.id).toHaveTextContent(card.tag);
      expect(within(detail).getByTestId(playTestid.detailGo)).toHaveTextContent(card.go);
    }
    expect(within(hub).getByTestId(playGroupTestid("online"))).toContainElement(screen.getByTestId(playModeTestid("bo1")));
    expect(within(hub).getByTestId(playGroupTestid("online"))).toContainElement(screen.getByTestId(playTestid.daily));
    expect(within(hub).getByTestId(playGroupTestid("friends"))).toContainElement(screen.getByTestId(playTestid.lobby));
    expect(within(hub).getByTestId(playGroupTestid("solo"))).toContainElement(screen.getByTestId(playTestid.tutorial));
  });

  it("R3729000 an Online card opens one panel, which holds the picker and Find a match as the screen's one primary action", async () => {
    await renderLobby(null);

    expect(screen.queryByTestId(playTestid.queuePanel)).toBeNull();
    expect(screen.queryByTestId(playTestid.queue)).toBeNull();
    openMode("bo1");
    const panel = await screen.findByTestId(playTestid.queuePanel);
    expect(panel).toHaveAttribute("role", "dialog");
    expect(within(panel).getByRole("heading", { name: "Best of 1" })).toBeInTheDocument();
    expect(await within(panel).findByTestId(playTestid.deckSelect)).toBeInTheDocument();
    expect(await within(panel).findByTestId(playTestid.rank)).toBeInTheDocument();
    const find = within(panel).getByTestId(playTestid.queue);
    expect(find).toHaveClass("button-primary");
    expect(find).toHaveTextContent("Find a match");
    // R9987000: the hub's one primary button is the picked card's, in its panel.
    const hub = screen.getByTestId(playTestid.hub);
    expect([...hub.querySelectorAll(".button-primary")]).toEqual([screen.getByTestId(playTestid.detailGo)]);
    // The panel closes by its ✕ and leaves the hub as it was.
    fireEvent.click(within(panel).getByTestId(dialogTestid.close));
    expect(screen.queryByTestId(playTestid.queuePanel)).toBeNull();
  });

  it("#6844 the deck summary writes the card count and the deck size in the reader's digits", async () => {
    const restore = writeArabicDigits();
    try {
      await renderLobby("bo1");
      const panel = await screen.findByTestId(playTestid.queuePanel);
      await within(panel).findByTestId(playTestid.deckSelect);
      expect(panel.querySelector(".play-pick-summary")).toHaveTextContent(`${arabicDigits(DECK_SIZE)}/${arabicDigits(DECK_SIZE)} cards`);
    } finally {
      restore();
    }
  });

  it("R1578000 a link card opens its screen inside the app, and Replays and Friends sit under the groups", async () => {
    await renderLobby(null);

    for (const [testid, href] of LINKS) {
      const go = within(pickCard(testid)).getByTestId(playTestid.detailGo);
      expect(go.tagName).toBe("A");
      expect(go).toHaveAttribute("href", href);
      expect(vi.mocked(navigate)).not.toHaveBeenCalled();
      fireEvent.click(screen.getByTestId(testid));
      expect(vi.mocked(navigate)).toHaveBeenCalledExactlyOnceWith(href);
      vi.mocked(navigate).mockClear();
    }
    const more = screen.getByTestId(playTestid.more);
    expect(within(more).getByTestId(playTestid.replays)).toHaveAttribute("href", paths.replays);
    expect(within(more).getByTestId(playTestid.together)).toHaveAttribute("href", paths.together);
    expect(screen.getAllByTestId(playTestid.replays)).toHaveLength(1);
    fireEvent.click(screen.getByTestId(playTestid.together));
    expect(vi.mocked(navigate)).toHaveBeenCalledWith(paths.together);
  });

  it("R3729000 the Daily card names no waiting game while none waits on the player", async () => {
    await renderLobby(null);
    expect(pickCard(playTestid.daily)).toHaveTextContent("1 to 14 days a move");
    expect(screen.queryByTestId(playTestid.dailyBadge)).toBeNull();
  });

  // #10196: a visitor's hub stands outside EngineGate, so its art must need none of the scene tables a card's art is drawn from.
  it("R1578000 R9987000 R10049000 a visitor's hub shows the picked card's scene with no scene table loaded", () => {
    const tables = deferSceneDataForTests();
    onTestFinished(() => tables.resolve());
    render(<PlayRoute token={null} />);
    expect(screen.getByTestId(playTestid.signIn)).toBeInTheDocument();
    const detail = screen.getByTestId(playTestid.detail);
    expect(within(detail).getByTestId(playTestid.detailGo)).toBeInTheDocument();
    expect(detail.querySelector(".play-detail__art .mode-art__image")).toHaveAttribute("src");
    expect(detail.querySelector(".cf-art")).toBeNull();
  });

  it("R1578000 R3729000 signed out reads nothing, offers sign-in and shows the solo cards alone", async () => {
    render(<PlayRoute token={null} />);
    await act(async () => {
      await new Promise<void>((resolve) => setTimeout(resolve, 0));
    });

    expect(screen.getByTestId(playTestid.screen)).toBeInTheDocument();
    const online = screen.getByTestId(playTestid.online);
    // R10420004: said once the read of whether guests may play has failed.
    await waitFor(() => {
      expect(online).toHaveTextContent("Sign in or create an account to play online.");
    });
    expect(within(online).getByTestId(playTestid.signIn)).toHaveAttribute("href", paths.login);
    expect(paths.login).toBe("/login");
    expect(screen.queryByTestId(playTestid.queue)).toBeNull();
    expect(screen.queryByTestId(lobbyTestid.panel)).toBeNull();
    const hub = screen.getByTestId(playTestid.hub);
    expect(precedes(online, hub)).toBe(true);
    expect(screen.getByTestId(playGroupTestid("solo"))).toBeInTheDocument();
    for (const group of ["online", "friends"] as const) expect(screen.queryByTestId(playGroupTestid(group))).toBeNull();
    const soloIds: readonly string[] = [playTestid.practice, playTestid.dungeon, playTestid.tutorial];
    for (const [testid, href] of LINKS.filter(([id]) => soloIds.includes(id))) {
      expect(within(pickCard(testid)).getByTestId(playTestid.detailGo)).toHaveAttribute("href", href);
    }
    expect(within(hub).getByTestId(playTestid.replays)).toHaveAttribute("href", paths.replays);
    expect(within(hub).getByTestId(playTestid.together)).toHaveAttribute("href", paths.together);
    // Nothing leaves the page: no decks, rank, population, lobbies, collection or me.
    for (const read of [getDecks, getMe, getOwnRank, getPopulation, getMyLobbies, getCollection]) {
      expect(vi.mocked(read)).not.toHaveBeenCalled();
    }
    fireEvent.click(screen.getByTestId(playTestid.signIn));
    expect(vi.mocked(navigate)).toHaveBeenCalledWith(paths.login);
  });

  it("R9987000 a press picks a card and opens nothing; the picked one's press, or its panel's button, opens it", async () => {
    await renderLobby(null);
    // Nothing was played on this device, so the first card is the one picked.
    expect(screen.getByTestId(playModeTestid("bo1"))).toHaveAttribute("aria-current", "true");
    const random = screen.getByTestId(playModeTestid("random"));
    fireEvent.click(random);
    expect(random).toHaveAttribute("aria-current", "true");
    expect(screen.getByTestId(playModeTestid("bo1"))).not.toHaveAttribute("aria-current");
    expect(random).toHaveAttribute("aria-controls", screen.getByTestId(playTestid.detail).id);
    expect(screen.queryByTestId(playTestid.queuePanel)).toBeNull();
    fireEvent.click(random);
    expect(await screen.findByTestId(playTestid.queuePanel)).toHaveAttribute("data-mode", "random");
    fireEvent.click(screen.getByTestId(dialogTestid.close));

    fireEvent.click(within(pickCard(playModeTestid("bo3"))).getByTestId(playTestid.detailGo));
    expect(await screen.findByTestId(playTestid.queuePanel)).toHaveAttribute("data-mode", "bo3");
    // The panel beside the cards says what the mode is, so the dialog does not say it again.
    expect(screen.getByTestId(playTestid.queuePanel).querySelector(".play-detail__line")).toBeNull();
    fireEvent.click(screen.getByTestId(dialogTestid.close));

    fireEvent.click(within(pickCard(playTestid.lobby)).getByTestId(playTestid.detailGo));
    expect(await screen.findByTestId(playTestid.lobbyDialog)).toBeInTheDocument();
  });

  it("R9987000 on a narrow window no card is picked: an Online card opens its panel at once, and a link card its details first", async () => {
    narrowWindow();
    await renderLobby(null);
    expect(screen.queryByTestId(playTestid.detail)).toBeNull();
    const hub = screen.getByTestId(playTestid.hub);
    expect(within(hub).queryByRole("button", { current: true })).toBeNull();

    const random = screen.getByTestId(playModeTestid("random"));
    expect(random).toHaveAttribute("aria-haspopup", "dialog");
    fireEvent.click(random);
    const panel = await screen.findByTestId(playTestid.queuePanel);
    expect(panel).toHaveTextContent("Both players get a random deck");
    fireEvent.click(within(panel).getByTestId(dialogTestid.close));

    fireEvent.click(screen.getByTestId(playTestid.practice));
    const sheet = screen.getByTestId(playTestid.detail);
    expect(sheet).toHaveAttribute("role", "dialog");
    expect(sheet).toHaveTextContent("Against the AI");
    expect(sheet.querySelector("[data-mode-art]")).toHaveAttribute("data-mode-art", "practice");
    // Beside the hub's scrolling region, never in it, where the shell's bar would cover its button.
    expect(document.querySelector(".play-body")).not.toContainElement(sheet);
    expect(vi.mocked(navigate)).not.toHaveBeenCalled();
    fireEvent.click(within(sheet).getByTestId(playTestid.detailGo));
    expect(vi.mocked(navigate)).toHaveBeenCalledWith(paths.practice);
  });

  it("R9987000 Challenge a friend says how many friends are online, read when it is picked and not before", async () => {
    vi.mocked(getFriends).mockResolvedValue(friendsList(["online", "inMatch", "online", "offline"]));
    await renderLobby(null);
    expect(vi.mocked(getFriends)).not.toHaveBeenCalled();
    const detail = pickCard(playTestid.challenge);
    expect(detail).toHaveTextContent("Play someone on your friends list");
    await waitFor(() => {
      expect(detail).toHaveTextContent("2 friends online");
    });
    expect(vi.mocked(getFriends)).toHaveBeenCalledTimes(1);

    cleanup();
    vi.mocked(getFriends).mockResolvedValue(friendsList(["offline"]));
    await renderLobby(null);
    const again = pickCard(playTestid.challenge);
    await waitFor(() => {
      expect(again).toHaveTextContent("No friends online");
    });
  });

  describe("R4742000 /play#solo", () => {
    /** Records the elements a scroll was asked for, as jsdom has no `scrollIntoView`. */
    function recordScrolls(): string[] {
      const targets: string[] = [];
      Object.defineProperty(Element.prototype, "scrollIntoView", {
        configurable: true,
        writable: true,
        value(this: Element) {
          targets.push(this.id);
        },
      });
      onTestFinished(() => {
        Reflect.deleteProperty(Element.prototype, "scrollIntoView");
        at(paths.play);
      });
      return targets;
    }

    it("R4742000 arriving at /play#solo puts the Solo group in view and the Practice card in focus, signed in or out", async () => {
      const scrolls = recordScrolls();
      at(playSoloPath());
      await renderLobby(null);
      expect(scrolls).toEqual(["solo"]);
      expect(screen.getByTestId(playGroupTestid("solo"))).toHaveAttribute("id", "solo");
      expect(screen.getByTestId(playTestid.practice)).toHaveFocus();
      // R9987000: and it is the card picked.
      expect(screen.getByTestId(playTestid.practice)).toHaveAttribute("aria-current", "true");

      cleanup();
      scrolls.length = 0;
      render(<PlayRoute token={null} />);
      await screen.findByTestId(playTestid.hub);
      expect(scrolls).toEqual(["solo"]);
      expect(screen.getByTestId(playTestid.practice)).toHaveFocus();
    });

    it("R4742000 a plain /play scrolls nothing and focuses no card, and another fragment is no Solo anchor", async () => {
      const scrolls = recordScrolls();
      at(paths.play);
      await renderLobby(null);
      expect(scrolls).toEqual([]);
      expect(screen.getByTestId(playTestid.practice)).not.toHaveFocus();

      cleanup();
      at(`${paths.play}#elsewhere`);
      await renderLobby(null);
      expect(scrolls).toEqual([]);
      expect(screen.getByTestId(playTestid.practice)).not.toHaveFocus();
    });
  });
});

describe("R3729000 the private lobby card", () => {
  it("R3729000 R3730000 the Private lobby card opens the lobby's panels, a 1v1 in the chosen mode and a co-op", async () => {
    vi.mocked(createLobby).mockResolvedValue({ code: "ABC234" });
    vi.mocked(getDuosLive).mockResolvedValue({ matchId: null });
    await renderLobby();
    // Best of 1 is the card's panel; pick Conquest, close its panel, and open the lobby with it chosen.
    openMode("bo3");
    await screen.findByTestId(playTestid.trioSelect);
    fireEvent.click(screen.getByTestId(dialogTestid.close));
    expect(screen.queryByTestId(lobbyTestid.panel)).toBeNull();

    fireEvent.click(within(pickCard(playTestid.lobby)).getByTestId(playTestid.detailGo));
    const dialog = await screen.findByTestId(playTestid.lobbyDialog);
    expect(within(dialog).getByRole("heading", { name: "Private lobby" })).toBeInTheDocument();
    const panels = within(dialog).getAllByTestId(lobbyTestid.panel);
    expect(panels.map((panel) => panel.getAttribute("data-format"))).toEqual(["duel", "coop"]);
    const duel = must(panels[0], "the 1v1 panel");
    expect(within(duel).getByRole("heading", { name: "Play a friend" })).toBeInTheDocument();
    // The classic room's controls are gone from /play: a friend game starts in a lobby.
    expect(screen.queryByTestId("play-create-room")).toBeNull();
    expect(screen.queryByTestId("play-join-form")).toBeNull();

    fireEvent.click(within(duel).getByTestId(lobbyTestid.create));
    await waitFor(() => {
      expect(vi.mocked(navigate)).toHaveBeenCalledWith(paths.lobby("ABC234"));
    });
    expect(vi.mocked(createLobby)).toHaveBeenCalledWith({ format: "duel", mode: "bo3" });
  });
});

describe("R661 the lobby's rank", () => {
  it("R661 shows the player's own rank in R612's words with the season, and links the leaderboard", async () => {
    await renderLobby();

    const rank = await screen.findByTestId(playTestid.rank);
    expect(rank).toHaveTextContent("Normal Grape III · Season v0.2");
    expect(within(rank).getByRole("img", { name: "Normal Grape III · 1/3 pips" })).toHaveAttribute("data-size", "large");
    const link = screen.getByTestId(playTestid.leaderboard);
    expect(link).toHaveAttribute("href", paths.leaderboard);
    // R3729000: the rank is the panel's own, above the picks, and the mode's card shows it too.
    expect(screen.getByTestId(playTestid.queuePanel)).toContainElement(rank);
    expect(screen.getByTestId(playCardRankTestid("bo1"))).toHaveTextContent("Normal Grape III");
  });

  it("R2778000 shows the rank of the picked mode's ladder and links that ladder's board", async () => {
    vi.mocked(getOwnRank).mockImplementation(async (_token, ladder = "constructed") =>
      ladder === "random"
        ? rankBody({ ladder: "random", rank: { tier: "golden", division: 2, pips: 0, pipsPerDivision: 3, floor: "golden" } })
        : rankBody(),
    );
    await renderLobby();

    const constructed = await screen.findByTestId(playTestid.rank);
    expect(constructed).toHaveAttribute("data-ladder", "constructed");
    expect(constructed).toHaveTextContent("Constructed · Normal Grape III");
    expect(screen.getByTestId(playTestid.leaderboard)).toHaveAttribute("href", paths.leaderboard);
    // R3729000, R9987000: both ladders are read at mount, and each Online card's details show its own ladder's rank.
    for (const mode of ["bo1", "bo3"] as const) {
      pickCard(playModeTestid(mode));
      expect(screen.getByTestId(playCardRankTestid(mode))).toHaveTextContent("Normal Grape III");
    }
    pickCard(playModeTestid("random"));
    await waitFor(() => expect(screen.getByTestId(playCardRankTestid("random"))).toHaveTextContent("Golden Grape II"));

    openMode("random");
    await waitFor(() => expect(screen.getByTestId(playTestid.rank)).toHaveAttribute("data-ladder", "random"));
    expect(screen.getByTestId(playTestid.rank)).toHaveTextContent("All random · Golden Grape II");
    expect(screen.getByTestId(playTestid.leaderboard)).toHaveAttribute("href", `${paths.leaderboard}?ladder=random`);

    // Moving between the modes reads nothing again: one read per ladder, at mount.
    openMode("bo3");
    await waitFor(() => expect(screen.getByTestId(playTestid.rank)).toHaveAttribute("data-ladder", "constructed"));
    openMode("bo1");
    expect(vi.mocked(getOwnRank).mock.calls).toEqual([
      [TOKEN, "constructed"],
      [TOKEN, "random"],
    ]);
  });

  it("R661 puts R612's words on placements and a Jlorious position too, and never a rating", async () => {
    vi.mocked(getOwnRank).mockResolvedValue(
      rankBody({ rank: { tier: "raisin", placementsPlayed: 4, placementGames: 10 } }),
    );
    await renderLobby();
    const placing = await screen.findByTestId(playTestid.rank);
    expect(placing).toHaveTextContent("Raisin · Season v0.2");
    expect(within(placing).getByRole("img", { name: "Raisin · 4/10 placements" })).toBeInTheDocument();
    cleanup();

    vi.mocked(getOwnRank).mockResolvedValue(rankBody({ rank: { tier: "jlorious", position: 42 } }));
    await renderLobby();
    const rank = await screen.findByTestId(playTestid.rank);
    expect(rank).toHaveTextContent("Jlorious · Season v0.2");
    expect(rank).toHaveTextContent("#42");
    expect(within(rank).getByRole("img", { name: "Jlorious #42" })).toBeInTheDocument();
    expect(rank.textContent).not.toMatch(/rating|elo/i);
  });

  it("R661 a rank that cannot be read shows nothing there, and the link stays", async () => {
    vi.mocked(getOwnRank).mockRejectedValue(new Error("network down"));
    await renderLobby();

    expect(screen.queryByTestId(playTestid.rank)).toBeNull();
    expect(screen.getByTestId(playTestid.leaderboard)).toHaveAttribute("href", paths.leaderboard);
  });

  it("R5489000 reads both ladders' ranks again after the wallet announcement", async () => {
    await renderLobby();
    await waitFor(() => {
      expect(vi.mocked(getOwnRank)).toHaveBeenCalledTimes(2);
    });

    act(() => {
      announceWallet();
    });
    await waitFor(() => {
      expect(vi.mocked(getOwnRank)).toHaveBeenCalledTimes(4);
    });
    const ladders = vi.mocked(getOwnRank).mock.calls.map((call) => call[1] ?? "constructed");
    expect(ladders.filter((ladder) => ladder === "constructed")).toHaveLength(2);
    expect(ladders.filter((ladder) => ladder === "random")).toHaveLength(2);
  });
});

// modes and choices (R257)

describe("the lobby's modes", () => {
  it("R257 R3729000 the Online cards offer Best of 1, Conquest and All random, each opening its own choice", async () => {
    await renderLobby();

    for (const mode of ["bo1", "bo3", "random"] as const) {
      expect(within(pickCard(playModeTestid(mode))).getByTestId(playTestid.detailGo)).toHaveAttribute("aria-haspopup", "dialog");
    }
    expect(screen.getByTestId(playTestid.queuePanel)).toHaveAttribute("data-mode", "bo1");
    const deckSelect = screen.getByTestId(playTestid.deckSelect) as HTMLSelectElement;
    expect(Array.from(deckSelect.options).map((option) => option.textContent)).toEqual([
      "Aggro",
      "Half Built",
      "Control",
      "Ramp",
    ]);
    expect(deckSelect.value).toBe(AGGRO.id);
    expect(screen.queryByTestId(playTestid.trioSelect)).toBeNull();

    openMode("bo3");
    expect(screen.getByTestId(playTestid.queuePanel)).toHaveAttribute("data-mode", "bo3");
    expect(screen.queryByTestId(playTestid.deckSelect)).toBeNull();
    const trioSelect = screen.getByTestId(playTestid.trioSelect) as HTMLSelectElement;
    expect(Array.from(trioSelect.options).map((option) => option.textContent)).toEqual(["Main trio", "Loose trio"]);

    openMode("random");
    expect(screen.getByTestId(playTestid.queuePanel)).toHaveAttribute("data-mode", "random");
    expect(screen.queryByTestId(playTestid.deckSelect)).toBeNull();
    expect(screen.queryByTestId(playTestid.trioSelect)).toBeNull();
    expect(screen.getByText(/No deck needed/)).toBeInTheDocument();
  });

  it("R257 Find a match sends each mode's choice: a deck, a trio, or nothing at all", async () => {
    vi.mocked(enqueue).mockImplementation((_token, choice) => Promise.resolve(openTicket(choice.mode)));
    await renderLobby();

    fireEvent.change(screen.getByTestId(playTestid.deckSelect), { target: { value: CONTROL.id } });
    fireEvent.click(screen.getByTestId(playTestid.queue));
    await waitFor(() => {
      expect(vi.mocked(enqueue)).toHaveBeenLastCalledWith(TOKEN, { mode: "bo1", deckId: CONTROL.id });
    });
    await screen.findByText(QUEUED);
    // R3729000: the panel closes once the server took the ticket.
    expect(screen.queryByTestId(playTestid.queuePanel)).toBeNull();

    // The cards lock while queued, so the next mode is picked after leaving it.
    fireEvent.click(screen.getByTestId(playTestid.leaveQueue));
    await waitFor(() => {
      expect(screen.getByTestId(playModeTestid("bo3"))).not.toBeDisabled();
    });
    openMode("bo3");
    fireEvent.change(screen.getByTestId(playTestid.trioSelect), { target: { value: LOOSE.id } });
    fireEvent.click(screen.getByTestId(playTestid.queue));
    await waitFor(() => {
      expect(vi.mocked(enqueue)).toHaveBeenLastCalledWith(TOKEN, { mode: "bo3", trioId: LOOSE.id });
    });
    await screen.findByText(QUEUED);

    fireEvent.click(screen.getByTestId(playTestid.leaveQueue));
    await waitFor(() => {
      expect(screen.getByTestId(playModeTestid("random"))).not.toBeDisabled();
    });
    openMode("random");
    fireEvent.click(screen.getByTestId(playTestid.queue));
    await waitFor(() => {
      expect(vi.mocked(enqueue)).toHaveBeenLastCalledWith(TOKEN, { mode: "random" });
    });
    await screen.findByText(QUEUED);
  });

  it("R3729000 remembers the last mode, deck and trio on this device, and marks the card of the last mode", async () => {
    window.localStorage.setItem(PLAY_CHOICE_KEY, JSON.stringify({ mode: "bo3", deckId: RAMP.id, trioId: LOOSE.id }));
    await renderLobby(null);

    expect(screen.getByTestId(playModeTestid("bo3"))).toHaveAttribute("data-last", "true");
    expect(within(screen.getByTestId(playModeTestid("bo3"))).getByTestId(playTestid.lastUsed)).toHaveTextContent("Last used");
    expect(screen.getAllByTestId(playTestid.lastUsed)).toHaveLength(1);
    openMode("bo3");
    const trioSelect = (await screen.findByTestId(playTestid.trioSelect)) as HTMLSelectElement;
    expect(trioSelect.value).toBe(LOOSE.id);
    openMode("bo1");
    expect((screen.getByTestId(playTestid.deckSelect) as HTMLSelectElement).value).toBe(RAMP.id);

    await waitFor(() => {
      expect(JSON.parse(window.localStorage.getItem(PLAY_CHOICE_KEY) ?? "{}")).toMatchObject({ mode: "bo1" });
    });
  });

  it("R253 the verdict is the shared validator's, as UX: Ready, or its messages, and the buttons stay live", async () => {
    await renderLobby();
    await waitFor(() => {
      expect(screen.getByTestId(playTestid.verdict)).toHaveAttribute("data-ready", "true");
    });
    expect(screen.getByTestId(playTestid.verdict)).toHaveTextContent("Ready");

    fireEvent.change(screen.getByTestId(playTestid.deckSelect), { target: { value: HALF.id } });
    const verdict = screen.getByTestId(playTestid.verdict);
    expect(verdict).toHaveAttribute("data-ready", "false");
    const halfIssues = messagesOf(
      validateDeck({ deck: { name: HALF.name, cards: HALF.cards }, catalog: { version: "v1", cards: DEFS }, collection: OWNED }),
    );
    expect(halfIssues.length).toBeGreaterThan(0);
    for (const message of halfIssues) expect(verdict).toHaveTextContent(message);
    // UX only: the server decides.
    expect(screen.getByTestId(playTestid.queue)).not.toBeDisabled();

    openMode("bo3");
    fireEvent.change(screen.getByTestId(playTestid.trioSelect), { target: { value: LOOSE.id } });
    const looseIssues = messagesOf(
      validateTrio({
        decks: [AGGRO, HALF].map((saved) => ({ name: saved.name, cards: saved.cards })),
        catalog: { version: "v1", cards: DEFS },
        collection: OWNED,
      }),
    );
    expect(looseIssues.length).toBeGreaterThan(0);
    expect(screen.getByTestId(playTestid.verdict)).toHaveTextContent(looseIssues[0] ?? "");
  });

  it("#1378 judges the deck by the catalog the client ships while the queue readout and the rank cannot be read", async () => {
    vi.mocked(getPopulation).mockRejectedValue(new TypeError("Failed to fetch"));
    vi.mocked(getOwnRank).mockRejectedValue(new TypeError("Failed to fetch"));
    await renderLobby();
    await waitFor(() => {
      expect(screen.getByTestId(playTestid.verdict)).toHaveAttribute("data-ready", "true");
    });
    expect(currentCatalog).toHaveBeenCalled();
  });

  it("a player with no decks is sent to /decks, and has nothing to queue a Best of 1 with", async () => {
    vi.mocked(getDecks).mockResolvedValue(decksAnswer([], []));
    await renderLobby(null);
    openMode("bo1");

    const link = await screen.findByTestId(playTestid.decksLink);
    expect(link).toHaveAttribute("href", "/decks");
    expect(link).toHaveTextContent("Build one in Decks");
    expect(screen.getByTestId(playTestid.queue)).toBeDisabled();

    // All random needs no deck at all.
    openMode("random");
    expect(screen.getByTestId(playTestid.queue)).not.toBeDisabled();
  });

  it("R640002 shows each mode's expected wait in its details and the last hour's games once", async () => {
    await renderLobby();
    expect(await screen.findByTestId(playWaitTestid("bo1"))).toHaveTextContent("Usually under 30 s");
    expect(screen.getByTestId(playTestid.detail)).toContainElement(screen.getByTestId(playWaitTestid("bo1")));
    // Too few Conquest games were counted to say, so its details say nothing.
    expect(pickCard(playModeTestid("bo3"))).not.toHaveTextContent(/usually/i);
    expect(screen.queryByTestId(playWaitTestid("bo3"))).toBeNull();
    pickCard(playModeTestid("random"));
    expect(screen.getByTestId(playWaitTestid("random"))).toHaveTextContent("Usually under 2 min");
    expect(screen.getAllByTestId(playTestid.recentGames)).toHaveLength(1);
    expect(screen.getByTestId(playTestid.recentGames)).toHaveTextContent("12 games played in the last hour");
  });

  it("R640002 shows no wait and no games line when the server counted none", async () => {
    vi.mocked(getPopulation).mockResolvedValue({ gamesLastHour: 0, expectedWaitSeconds: { bo1: null, bo3: null, random: null, jlards: null } });
    await renderLobby();
    await waitFor(() => {
      expect(vi.mocked(getPopulation)).toHaveBeenCalled();
    });
    for (const mode of ["bo1", "bo3", "random"] as const) expect(screen.queryByTestId(playWaitTestid(mode))).toBeNull();
    expect(screen.queryByTestId(playTestid.recentGames)).toBeNull();
    expect(screen.getByTestId(playTestid.hub)).not.toHaveTextContent(/usually|played in the last hour/i);
  });

  it("R640002 a server from before the readout sends neither field, and the lobby shows nothing for it", async () => {
    vi.mocked(getPopulation).mockResolvedValue({});
    await renderLobby();
    await waitFor(() => {
      expect(vi.mocked(getPopulation)).toHaveBeenCalled();
    });
    for (const mode of ["bo1", "bo3", "random"] as const) expect(screen.queryByTestId(playWaitTestid(mode))).toBeNull();
    expect(screen.queryByTestId(playTestid.recentGames)).toBeNull();
  });

  it("R433 All random names no card of the deck it will deal: that deck is dealt when the game starts", async () => {
    await renderLobby();
    openMode("random");
    const setup = screen.getByTestId(playTestid.queuePanel);
    expect(setup).toHaveTextContent("No deck needed: the server deals both of you one when the game starts.");
    expect(within(setup).queryByTestId(playTestid.deckSelect)).toBeNull();
    expect(within(setup).queryByTestId(playTestid.trioSelect)).toBeNull();
    // No card, no card count and no curve: nothing of a dealt deck is known before its game.
    for (const def of Object.values(DEFS)) expect(setup).not.toHaveTextContent(def.name);
    expect(setup.querySelector(".play-pick-summary")).toBeNull();
  });

  it("R505 R640002 R10049001 the queue's readout is in the modes' details and the games line alone: the queue panel and the queued notice repeat none of it", async () => {
    vi.mocked(enqueue).mockImplementation((_token, choice) => Promise.resolve(openTicket(choice.mode)));
    await renderLobby();
    await waitFor(() => {
      expect(screen.getByTestId(playTestid.detail)).toHaveTextContent("Usually under 30 s");
    });
    expect(screen.getByTestId(playTestid.hub).parentElement).toContainElement(screen.getByTestId(playTestid.recentGames));
    expect(screen.getByTestId(playTestid.recentGames)).toHaveTextContent("12 games played in the last hour");

    const READOUT = /usually|played in the last hour|\b(12|30|90)\b/i;
    const panel = screen.getByTestId(playTestid.queuePanel);
    expect(panel).not.toHaveTextContent(READOUT);
    expect(within(panel).queryByTestId(playTestid.recentGames)).toBeNull();

    // Queued: the search says what it is doing and the notice where you are, and neither repeats it.
    fireEvent.click(screen.getByTestId(playTestid.queue));
    const status = await screen.findByTestId(playTestid.status);
    const box = screen.getByRole("region", { name: "Find a match" });
    expect(status.textContent).toBe(QUEUED);
    expect(status).not.toHaveTextContent(READOUT);
    expect(within(box).getByTestId(playTestid.searching)).toHaveTextContent(`Looking for a ${MODE_LABEL.bo1} opponent`);
    expect(box).not.toHaveTextContent(READOUT);
    // The mode's details still say it.
    expect(screen.getByTestId(playTestid.detail)).toHaveTextContent("Usually under 30 s");
  });

  it("recentGamesWords leaves the singular alone and groups four-figure hourly counts per the active locale", async () => {
    expect(recentGamesWords(1)).toBe("1 game played in the last hour");
    expect(recentGamesWords(1234)).toBe(`${formatNumber(1234)} games played in the last hour`);
    try {
      await setLocale("zh-CN");
      // The zh-CN template groups too: the issue's case pins the digits, not the words.
      expect(recentGamesWords(1234)).toBe("过去一小时内进行了1,234场对局");
    } finally {
      resetLocaleForTests();
    }
  });

  it("#1568 decks that could not be loaded offer Try again, which reads them again and makes the queue live", async () => {
    vi.mocked(getDecks).mockRejectedValueOnce(new Error("decks unavailable"));
    render(<PlayRoute token={TOKEN} />);
    await screen.findByTestId(playTestid.hub);
    openMode("bo1");

    const what = await screen.findByText("Your decks didn't load.");
    expectLoadFailed(what, "Your decks didn't load.");
    expect(screen.getByRole("alert")).toHaveTextContent("decks unavailable");
    expect(screen.getByTestId(playTestid.queue)).toBeDisabled();
    expect(screen.getByTestId(playTestid.decksRetry)).toBeInTheDocument();

    fireEvent.click(screen.getByTestId(playTestid.decksRetry));
    expect(screen.getByText("Loading your decks…")).toBeInTheDocument();
    expectSkeleton(screen.getByText("Loading your decks…"), "panel");
    expect(screen.queryByTestId(playTestid.decksRetry)).toBeNull();

    await screen.findByTestId(playTestid.deckSelect);
    expect(screen.queryByText("Loading your decks…")).toBeNull();
    expect(screen.getByTestId(playTestid.queue)).not.toBeDisabled();
    expect(screen.queryByRole("alert")).toBeNull();
    expect(getDecks).toHaveBeenCalledTimes(2);
  });

  it("R192 a rate-limited decks read holds Try again through the wait, and any other failure retries at once", async () => {
    vi.mocked(getDecks).mockRejectedValueOnce(
      new ApiRequestError(429, { code: "rate_limited", message: "slow down", details: { retryAfterMs: 60_000 } }),
    );
    render(<PlayRoute token={TOKEN} />);
    await screen.findByTestId(playTestid.hub);
    openMode("bo1");
    expect(await screen.findByText("Your decks didn't load.")).toBeInTheDocument();
    expect(screen.getByTestId(loadFailedTestid.reason)).toHaveTextContent("Too many requests at once. You can try again in 60 s.");
    const held = screen.getByTestId(playTestid.decksRetry);
    expect(held).toBeDisabled();
    expect(held).toHaveTextContent(/Try again in \d+ s/);
    fireEvent.click(held);
    expect(getDecks).toHaveBeenCalledTimes(1);
    cleanup();

    vi.mocked(getDecks).mockClear();
    vi.mocked(getDecks).mockRejectedValueOnce(new ApiRequestError(503, { code: "internal", message: "down" }));
    render(<PlayRoute token={TOKEN} />);
    await screen.findByTestId(playTestid.hub);
    openMode("bo1");
    // R7364000: a 5xx says something went wrong on our side, with its status and words.
    expect(await screen.findByText("Your decks didn't load.")).toBeInTheDocument();
    expect(screen.getByTestId(loadFailedTestid.reason)).toHaveTextContent("Something went wrong on our side. Try again in a moment.");
    const open = screen.getByTestId(playTestid.decksRetry);
    expect(open).toBeEnabled();
    expect(open).toHaveTextContent("Try again");
    fireEvent.click(open);
    await waitFor(() => {
      expect(getDecks).toHaveBeenCalledTimes(2);
    });
  });

  describe("R7364000 a queue panel's decks that didn't load say why by the failure's kind", () => {
    const OURS = "Something went wrong on our side. Try again in a moment.";
    const OFFLINE = "Couldn't reach JackiOh. Check your connection, then try again.";
    it.each([
      { read: "a transport failure", cause: new ApiUnreachableError(new TypeError("Failed to fetch")), why: OFFLINE, detail: null },
      { read: "a timeout", cause: new ApiUnreachableError(new Error("no answer within 30 s")), why: OFFLINE, detail: null },
      { read: "a 5xx", cause: new ApiRequestError(503, { code: "internal", message: "down" }), why: OURS, detail: "Error 503 · down" },
      {
        read: "a refusal",
        cause: new ApiRequestError(422, { code: "loadout_invalid", message: "Server says no." }),
        why: OURS,
        detail: "Error 422 · Server says no.",
      },
      {
        read: "a 404",
        cause: new ApiRequestError(404, { code: "not_found", message: "No such deck." }),
        why: OURS,
        detail: "Error 404 · No such deck.",
      },
    ])("$read", async ({ cause, why, detail }) => {
      vi.mocked(getDecks).mockRejectedValueOnce(cause);
      render(<PlayRoute token={TOKEN} />);
      await screen.findByTestId(playTestid.hub);
      openMode("bo1");

      const root = expectLoadFailed(await screen.findByText("Your decks didn't load."), "Your decks didn't load.");
      expect(root).toHaveAttribute("role", "alert");
      expect(root).toHaveClass("failed-state--compact");
      expect(within(root).getByTestId(loadFailedTestid.reason)).toHaveTextContent(why);
      if (detail === null) expect(within(root).queryByTestId(loadFailedTestid.detail)).toBeNull();
      else expect(within(root).getByTestId(loadFailedTestid.detail)).toHaveTextContent(detail);
      expect(within(root).getByTestId(playTestid.decksRetry)).toBeEnabled();
    });
  });

  it("#7497 a decks read that never reached the server is worded unreachable, and Try again reads them again", async () => {
    vi.mocked(getDecks).mockRejectedValueOnce(new ApiUnreachableError(new TypeError("Failed to fetch")));
    render(<PlayRoute token={TOKEN} />);
    await screen.findByTestId(playTestid.hub);
    openMode("bo1");

    expect(await screen.findByText("Couldn't reach JackiOh. Check your connection, then try again.")).toBeInTheDocument();
    expect(screen.getByTestId(playTestid.queue)).toBeDisabled();
    const retry = screen.getByTestId(playTestid.decksRetry);
    expect(retry).toBeEnabled();
    expect(retry).toHaveTextContent("Try again");

    fireEvent.click(retry);
    await screen.findByTestId(playTestid.deckSelect);
    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.getByTestId(playTestid.queue)).not.toBeDisabled();
    expect(getDecks).toHaveBeenCalledTimes(2);
  });

  it("#7497 the unreachable decks notice reads in Chinese on a zh-CN client", async () => {
    vi.mocked(getDecks).mockRejectedValueOnce(new ApiUnreachableError(new TypeError("Failed to fetch")));
    try {
      await setLocale("zh-CN");
      render(<PlayRoute token={TOKEN} />);
      await screen.findByTestId(playTestid.hub);
      openMode("bo1");

      expect(await screen.findByText("你的卡组未能加载。")).toBeInTheDocument();
      expect(screen.getByTestId(loadFailedTestid.reason)).toHaveTextContent(t("Couldn't reach JackiOh. Check your connection, then try again."));
      expect(screen.getByTestId(playTestid.decksRetry)).toBeInTheDocument();
    } finally {
      resetLocaleForTests();
    }
  });
});

// answers and refusals

describe("the lobby's answers", () => {
  it("R253 a 422 loadout_invalid shows the server's messages verbatim", async () => {
    // Whatever the server says is shown as it said it, so these need not be the validator's words.
    const issues = [
      { rule: "L2", message: "Server sentence one about Half Built.", deck: 1 },
      { rule: "L5", message: "Server sentence two about Half Built.", deck: 1 },
    ];
    vi.mocked(enqueue).mockRejectedValue(
      new ApiRequestError(422, { code: "loadout_invalid", message: issues[0]?.message ?? "", details: issues }),
    );
    await renderLobby();
    fireEvent.click(screen.getByTestId(playTestid.queue));

    const error = await screen.findByTestId(playTestid.error);
    for (const issue of issues) expect(error).toHaveTextContent(issue.message);
  });

  it("any other refusal is the server's message, and a series still running is linked", async () => {
    vi.mocked(enqueue).mockRejectedValue(
      new ApiRequestError(409, {
        code: "already_in_match",
        message: "Finish your Conquest series first.",
        details: { seriesId: "series-9" },
      }),
    );
    await renderLobby();
    fireEvent.click(screen.getByTestId(playTestid.queue));

    const error = await screen.findByTestId(playTestid.error);
    expect(error).toHaveTextContent("Finish your Conquest series first.");
    expect(screen.getByTestId(playTestid.seriesLink)).toHaveAttribute("href", "/series/series-9");
  });

  it("R1566000 a player in a live co-op game stays on the hub, and a refusal naming it links the game", async () => {
    vi.mocked(getMe).mockResolvedValue({ ...me(null), currentDuosMatchId: "duos-4" });
    vi.mocked(enqueue).mockRejectedValue(
      new ApiRequestError(409, {
        code: "already_in_match",
        message: "Finish your co-op match first.",
        details: { duosMatchId: "duos-4" },
      }),
    );
    await renderLobby();
    await waitFor(() => {
      expect(vi.mocked(getMe)).toHaveBeenCalled();
    });
    expect(screen.queryByTestId(playTestid.status)).toBeNull();
    expect(vi.mocked(navigate)).not.toHaveBeenCalled();

    fireEvent.click(screen.getByTestId(playTestid.queue));

    const error = await screen.findByTestId(playTestid.error);
    expect(error).toHaveTextContent("Finish your co-op match first.");
    const link = within(error).getByTestId(playTestid.duosLink);
    expect(link).toHaveAttribute("href", "/duos/duos-4");
    expect(link).toHaveTextContent("Go to your co-op game");
    expect(within(error).queryByTestId(playTestid.seriesLink)).toBeNull();
    fireEvent.click(link);
    expect(vi.mocked(navigate)).toHaveBeenCalledWith("/duos/duos-4");
  });

  it("R259 an enqueue that pairs into a series goes to the series screen", async () => {
    vi.mocked(enqueue).mockResolvedValue({
      ...openTicket("bo3"),
      status: "matched",
      seriesId: "series-1",
    });
    await renderLobby();
    openMode("bo3");
    fireEvent.click(screen.getByTestId(playTestid.queue));

    await waitFor(
      () => {
        expect(vi.mocked(navigate)).toHaveBeenCalledWith("/series/series-1");
      },
      { timeout: 5000 },
    );
  });
});

// R1372, R924000: All random's "More cards from"
describe("R1372 R924000 All random's more cards from", () => {
  it("R1372 R924000 the picker is All random's alone, names the newest set and starts at none", async () => {
    await renderLobby();
    expect(screen.queryByTestId(playTestid.leanNewest)).toBeNull();
    openMode("random");
    const picker = screen.getByTestId(playTestid.leanNewest) as HTMLSelectElement;
    expect(picker.value).toBe("");
    expect(picker.closest("label")).toHaveTextContent(leanLabel());
    expect(within(picker).getByText(`The newest set (${newestShippedSet()})`)).toBeInTheDocument();
    openMode("bo3");
    expect(screen.queryByTestId(playTestid.leanNewest)).toBeNull();
  });

  /** The lobby in All random, whichever mode this device remembered, once the picker is on screen. */
  async function renderRandomLobby(): Promise<HTMLSelectElement> {
    render(<PlayRoute token={TOKEN} />);
    await waitFor(() => {
      expect(vi.mocked(getDecks)).toHaveBeenCalled();
    });
    await screen.findByTestId(playTestid.hub);
    openMode("random");
    return (await screen.findByTestId(playTestid.leanNewest)) as HTMLSelectElement;
  }

  function pickLean(picker: HTMLElement, value: string): void {
    fireEvent.change(picker, { target: { value } });
  }

  it("R924000 with a pick, Find a match sends leanSet; with none, it sends none", async () => {
    vi.mocked(enqueue).mockImplementation((_token, choice) => Promise.resolve(openTicket(choice.mode)));
    pickLean(await renderRandomLobby(), "Classic");
    expect((screen.getByTestId(playTestid.leanNewest) as HTMLSelectElement).value).toBe("Classic");

    fireEvent.click(screen.getByTestId(playTestid.queue));
    await waitFor(() => {
      expect(vi.mocked(enqueue)).toHaveBeenLastCalledWith(TOKEN, { mode: "random", leanSet: "Classic" });
    });
    // Locked while queued, like the rest of the setup: its panel is closed and no card opens it.
    expect(screen.queryByTestId(playTestid.leanNewest)).toBeNull();
    expect(screen.getByTestId(playModeTestid("random"))).toBeDisabled();
    fireEvent.click(screen.getByTestId(playTestid.leaveQueue));
    await reopen("random");

    pickLean(screen.getByTestId(playTestid.leanNewest), "");
    fireEvent.click(screen.getByTestId(playTestid.queue));
    await waitFor(() => {
      expect(vi.mocked(enqueue)).toHaveBeenLastCalledWith(TOKEN, { mode: "random" });
    });
    fireEvent.click(screen.getByTestId(playTestid.leaveQueue));
    await reopen("random");

    // "Newest" is sent as the pick: the server resolves the set when it deals.
    pickLean(screen.getByTestId(playTestid.leanNewest), LEAN_NEWEST);
    fireEvent.click(screen.getByTestId(playTestid.queue));
    await waitFor(() => {
      expect(vi.mocked(enqueue)).toHaveBeenLastCalledWith(TOKEN, { mode: "random", leanSet: LEAN_NEWEST });
    });
  });

  it("R924000 the pick is kept on this device, R1372's switch reads as newest, and a refused storage only starts it at none", async () => {
    pickLean(await renderRandomLobby(), "Meditative");
    expect(window.localStorage.getItem(PLAY_LEAN_SET_KEY)).toBe("Meditative");
    cleanup();

    expect((await renderRandomLobby()).value).toBe("Meditative");
    cleanup();

    window.localStorage.removeItem(PLAY_LEAN_SET_KEY);
    window.localStorage.setItem(PLAY_LEAN_NEWEST_KEY, "true");
    expect((await renderRandomLobby()).value).toBe(LEAN_NEWEST);
    cleanup();

    const getItem = vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    const setItem = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    try {
      const picker = await renderRandomLobby();
      expect(picker.value).toBe("");
      pickLean(picker, "Core");
      expect((screen.getByTestId(playTestid.leanNewest) as HTMLSelectElement).value).toBe("Core");
    } finally {
      getItem.mockRestore();
      setItem.mockRestore();
    }
  });
});

// R6371000: the Format picker under All random
describe("R6371000 the Format picker at the Play hub", () => {
  async function randomPanel(): Promise<void> {
    render(<PlayRoute token={TOKEN} />);
    await waitFor(() => {
      expect(vi.mocked(getDecks)).toHaveBeenCalled();
    });
    await screen.findByTestId(playTestid.hub);
    openMode("random");
    await screen.findByTestId(playTestid.format);
  }

  it("R6371000 starts at All sets, lists each format with its sets, and sends no format for All sets", async () => {
    vi.mocked(enqueue).mockImplementation((_token, choice) => Promise.resolve(openTicket(choice.mode)));
    await randomPanel();
    const picker = screen.getByTestId(playTestid.format) as HTMLSelectElement;
    expect(picker.value).toBe("all");
    expect([...picker.options].map((option) => option.value)).toEqual(["all", "random", ...FORMAT_TABLE.map((row) => row.format)]);
    fireEvent.click(screen.getByTestId(playTestid.queue));
    await waitFor(() => {
      expect(vi.mocked(enqueue)).toHaveBeenLastCalledWith(TOKEN, { mode: "random" });
    });
  });

  it("R6371000 a format is sent on the request, filters More cards from, and is kept for the next game", async () => {
    vi.mocked(enqueue).mockImplementation((_token, choice) => Promise.resolve(openTicket(choice.mode)));
    await randomPanel();
    fireEvent.change(screen.getByTestId(playTestid.format), { target: { value: "classic" } });
    const lean = screen.getByTestId(playTestid.leanNewest) as HTMLSelectElement;
    expect([...lean.options].map((option) => option.value)).toEqual(["", LEAN_NEWEST, "Core", "Classic", "Classic+"]);
    expect(within(lean).getByText("The newest set (Classic+)")).toBeInTheDocument();
    expect(window.localStorage.getItem(PLAY_FORMAT_KEY)).toBe("classic");
    fireEvent.change(lean, { target: { value: "Classic" } });
    fireEvent.click(screen.getByTestId(playTestid.queue));
    await waitFor(() => {
      expect(vi.mocked(enqueue)).toHaveBeenLastCalledWith(TOKEN, { mode: "random", leanSet: "Classic", format: "classic" });
    });
    cleanup();
    // The ticket is gone (another tab or session); the pick stays on the device.
    forgetQueued();
    await randomPanel();
    expect((screen.getByTestId(playTestid.format) as HTMLSelectElement).value).toBe("classic");
  });

  it("R6371000 a remembered lean outside the format reads as none, is not sent, and returns with All sets", async () => {
    window.localStorage.setItem(PLAY_LEAN_SET_KEY, "Stinkyscape");
    vi.mocked(enqueue).mockImplementation((_token, choice) => Promise.resolve(openTicket(choice.mode)));
    await randomPanel();
    expect((screen.getByTestId(playTestid.leanNewest) as HTMLSelectElement).value).toBe("Stinkyscape");
    fireEvent.change(screen.getByTestId(playTestid.format), { target: { value: "core" } });
    expect((screen.getByTestId(playTestid.leanNewest) as HTMLSelectElement).value).toBe("");
    fireEvent.click(screen.getByTestId(playTestid.queue));
    await waitFor(() => {
      expect(vi.mocked(enqueue)).toHaveBeenLastCalledWith(TOKEN, { mode: "random", format: "core" });
    });
    expect(window.localStorage.getItem(PLAY_LEAN_SET_KEY)).toBe("Stinkyscape");
  });

  it("R6371000 Random format is sent as random and names itself in the queue", async () => {
    vi.mocked(enqueue).mockImplementation((_token, choice) => Promise.resolve(openTicket(choice.mode)));
    await randomPanel();
    fireEvent.change(screen.getByTestId(playTestid.format), { target: { value: "random" } });
    fireEvent.click(screen.getByTestId(playTestid.queue));
    await waitFor(() => {
      expect(vi.mocked(enqueue)).toHaveBeenLastCalledWith(TOKEN, { mode: "random", format: "random" });
    });
    expect(window.sessionStorage.getItem(QUEUE_FORMAT_KEY)).toBe("random");
  });
});

// queue state: locked while queued, announced when paired

describe("the lobby's queue state", () => {
  it("pairTargetOf reads the board, the series screen, or nowhere", () => {
    expect(pairTargetOf({ currentMatchId: "match-42", currentSeriesId: null })).toBe("/match/match-42");
    expect(pairTargetOf({ currentMatchId: null, currentSeriesId: "series-7" })).toBe("/series/series-7");
    expect(pairTargetOf({ currentMatchId: null, currentSeriesId: null })).toBeNull();
    // The board wins when both are somehow set.
    expect(pairTargetOf({ currentMatchId: "match-1", currentSeriesId: "series-1" })).toBe("/match/match-1");
  });

  it("locks the setup while queued, with Leave as the way out", async () => {
    vi.mocked(enqueue).mockResolvedValue(openTicket("bo1"));
    await renderLobby();
    fireEvent.click(screen.getByTestId(playTestid.queue));

    await waitFor(() => {
      expect(screen.getByTestId(playTestid.searching)).toBeInTheDocument();
    });
    // R3729000: the panel closed with the ticket, and no card opens another while the wait lasts.
    expect(screen.queryByTestId(playTestid.queuePanel)).toBeNull();
    expect(screen.queryByTestId(playTestid.queue)).toBeNull();
    for (const mode of ["bo1", "bo3", "random"] as const) {
      expect(screen.getByTestId(playModeTestid(mode))).toBeDisabled();
    }
    // ...but never traps the player: Leave stays lit.
    expect(screen.getByTestId(playTestid.leaveQueue)).not.toBeDisabled();
  });

  it("R3729001 the found notice reads the status, a space, then the opponent", async () => {
    writeSession({ accessToken: TOKEN });
    onTestFinished(() => {
      clearSession();
    });
    vi.mocked(getMe).mockResolvedValue(me("match-42"));
    vi.mocked(getMatchRanks).mockResolvedValue({
      ranked: false,
      ladder: "constructed",
      seats: {
        p1: { profileId: "1", username: "Ana", rank: null, streak: 0, you: true },
        p2: { profileId: "2", username: "Max", rank: null, streak: 0, you: false },
      },
    } as never);
    render(<PlayRoute token={TOKEN} />);
    await waitFor(() => {
      expect(screen.getByTestId(playTestid.status).textContent).toBe(`${MATCH_FOUND_STATUS} You face Max.`);
    });
  });

  it("announces the pairing before navigating to it", async () => {
    vi.mocked(getMe).mockResolvedValue(me("match-42"));
    render(<PlayRoute token={TOKEN} />);

    // The status paints first and the navigation follows a beat later: a `navigate` in the
    // same breath would unmount this screen before the status commits, which a mocked
    // `navigate` cannot tell — so this asserts the order, not just both happening.
    expect(await screen.findByTestId(playTestid.status)).toHaveTextContent(MATCH_FOUND_STATUS);
    expect(vi.mocked(navigate)).not.toHaveBeenCalled();
    // The cards stay locked while the found beat plays, and a found match is no search to leave.
    expect(screen.queryByTestId(playTestid.leaveQueue)).toBeNull();
    for (const mode of ["bo1", "bo3", "random"] as const) {
      expect(screen.getByTestId(playModeTestid(mode))).toBeDisabled();
    }
    await waitFor(
      () => {
        expect(vi.mocked(navigate)).toHaveBeenCalledWith("/match/match-42");
      },
      { timeout: 5000 },
    );
  });

  it("an enqueue that pairs at once announces before navigating", async () => {
    vi.mocked(enqueue).mockResolvedValue({ ...openTicket("bo1"), status: "matched", matchId: "match-7" });
    await renderLobby();
    fireEvent.click(screen.getByTestId(playTestid.queue));

    expect(await screen.findByTestId(playTestid.status)).toHaveTextContent(MATCH_FOUND_STATUS);
    expect(vi.mocked(navigate)).not.toHaveBeenCalled();
    await waitFor(
      () => {
        expect(vi.mocked(navigate)).toHaveBeenCalledWith("/match/match-7");
      },
      { timeout: 5000 },
    );
  });

  it("R765 Find a match remembers the queue for the rest of the client, and Leave forgets it", async () => {
    vi.mocked(enqueue).mockResolvedValue(openTicket("random"));
    vi.mocked(dequeue).mockResolvedValue({ cancelled: true, ticketId: "tk-1" });
    await renderLobby();
    openMode("random");
    fireEvent.click(screen.getByTestId(playTestid.queue));
    await screen.findByTestId(playTestid.searching);
    expect(readQueued()).toBe("random");
    expect(screen.getByTestId(playTestid.status)).toHaveTextContent(QUEUED);

    fireEvent.click(screen.getByTestId(playTestid.leaveQueue));
    await screen.findByText("Left the queue.");
    expect(readQueued()).toBeNull();
  });

  it("R9562000 with storage blocked, a wait on /play holds the lock until Leave the queue", async () => {
    const lock = stubWakeLock();
    onTestFinished(restoreWakeLock);
    vi.mocked(enqueue).mockResolvedValue(openTicket("bo1"));
    vi.mocked(dequeue).mockResolvedValue({ cancelled: true, ticketId: "tk-1" });

    // A wait the tab remembers is the app's to hold (`main.tsx`): this screen alone asks for nothing.
    await renderLobby();
    fireEvent.click(screen.getByTestId(playTestid.queue));
    await screen.findByTestId(playTestid.searching);
    await settle();
    expect(lock.requests()).toBe(0);
    fireEvent.click(screen.getByTestId(playTestid.leaveQueue));
    await screen.findByText("Left the queue.");
    cleanup();

    const setItem = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    onTestFinished(() => {
      setItem.mockRestore();
    });
    await renderLobby();
    expect(lock.requests()).toBe(0);
    fireEvent.click(screen.getByTestId(playTestid.queue));
    await screen.findByTestId(playTestid.searching);
    expect(readQueued()).toBeNull();
    // The lock is taken and let go in a passive effect, which can run after the words it follows paint.
    await waitFor(() => {
      expect(lock.live()).toBe(1);
    });
    expect(lock.requests()).toBe(1);

    fireEvent.click(screen.getByTestId(playTestid.leaveQueue));
    await screen.findByText("Left the queue.");
    await waitFor(() => {
      expect(lock.live()).toBe(0);
    });
    expect(lock.requests()).toBe(1);
  });

  it("R765 back on /play, the lobby picks up the wait it left: the mode, the queued notice, Leave and the watch", async () => {
    rememberQueued("bo3");
    vi.mocked(dequeue).mockResolvedValue({ cancelled: true, ticketId: "tk-1" });
    render(<PlayRoute token={TOKEN} />);
    await screen.findByTestId(playTestid.searching);

    expect(screen.getByTestId(playTestid.searching)).toHaveAttribute("data-mode", "bo3");
    expect(screen.getByTestId(playModeTestid("bo3"))).toHaveAttribute("data-last", "true");
    expect(screen.getByTestId(playTestid.status)).toHaveTextContent(QUEUED);
    expect(screen.getByTestId(playTestid.wait).querySelector("[data-mode-art]")).toHaveAttribute("data-mode-art", "bo3");
    expect(screen.getByTestId(playModeTestid("bo3"))).toBeDisabled();
    expect(screen.getByTestId(playTestid.leaveQueue)).not.toBeDisabled();
    expect(enqueue).not.toHaveBeenCalled();

    fireEvent.click(screen.getByTestId(playTestid.leaveQueue));
    await screen.findByText("Left the queue.");
    expect(dequeue).toHaveBeenCalledWith(TOKEN);
    expect(readQueued()).toBeNull();
  });

  it("R765 a pairing the lobby finds forgets the queue, so nothing else follows it", async () => {
    rememberQueued("bo1");
    vi.mocked(getMe).mockResolvedValue(me("match-5"));
    render(<PlayRoute token={TOKEN} />);
    expect(await screen.findByTestId(playTestid.status)).toHaveTextContent(MATCH_FOUND_STATUS);
    expect(readQueued()).toBeNull();
  });

  it("R897000 a queue the server no longer holds ends the wait with the rejoin message", async () => {
    vi.mocked(enqueue).mockResolvedValue(openTicket("bo1"));
    vi.mocked(getMe).mockResolvedValue({ ...me(null), queued: false });
    await renderLobby();
    fireEvent.click(screen.getByTestId(playTestid.queue));
    await screen.findByTestId(playTestid.searching);

    // Two reads in a row name no ticket: the wait ends, and Find a match is the way back in.
    await screen.findByText("Your queue expired. Find a match to queue again.", undefined, { timeout: 8000 });
    expect(screen.queryByTestId(playTestid.searching)).toBeNull();
    expect(screen.getByTestId(playModeTestid("bo1"))).not.toBeDisabled();
    expect(readQueued()).toBeNull();
  });

  it("R897000 queued true keeps searching", async () => {
    vi.mocked(enqueue).mockResolvedValue(openTicket("bo1"));
    vi.mocked(getMe).mockResolvedValue({ ...me(null), queued: true });
    await renderLobby();
    fireEvent.click(screen.getByTestId(playTestid.queue));
    await screen.findByTestId(playTestid.searching);

    // Reads keep naming the ticket: still waiting, no expiry.
    await waitFor(
      () => {
        expect(vi.mocked(getMe).mock.calls.length).toBeGreaterThanOrEqual(2);
      },
      { timeout: 8000 },
    );
    expect(screen.getByTestId(playTestid.searching)).toBeInTheDocument();
    expect(screen.queryByText("Your queue expired. Find a match to queue again.")).toBeNull();
    expect(screen.getByTestId(playModeTestid("bo1"))).toBeDisabled();
    expect(readQueued()).toBe("bo1");
  });

  it("R3729001 inside the menus' shell the banner shows the search, and Cancel there ends the wait here", async () => {
    vi.mocked(enqueue).mockResolvedValue(openTicket("bo1"));
    render(
      <MenuShellContext.Provider value={{ status: null }}>
        <PlayRoute token={TOKEN} />
      </MenuShellContext.Provider>,
    );
    await waitFor(() => {
      expect(vi.mocked(getDecks)).toHaveBeenCalled();
    });
    await screen.findByTestId(playTestid.hub);
    openMode("bo1");
    await screen.findByTestId(playTestid.deckSelect);
    fireEvent.click(screen.getByTestId(playTestid.queue));
    await screen.findByText(QUEUED);
    // The banner is the one search display: this screen draws none of its own.
    expect(screen.queryByTestId(playTestid.searching)).toBeNull();
    expect(screen.queryByTestId(playTestid.leaveQueue)).toBeNull();
    expect(readQueued()).toBe("bo1");

    // Cancel on the banner forgets the queue from outside this screen.
    act(() => {
      forgetQueued();
    });
    await screen.findByText("Left the queue.");
    expect(screen.getByTestId(playModeTestid("bo1"))).not.toBeDisabled();
  });

  it("R3729001 inside the shell with storage blocked, no banner can show, so this screen keeps its own Leave the queue", async () => {
    vi.mocked(enqueue).mockResolvedValue(openTicket("bo1"));
    vi.mocked(dequeue).mockResolvedValue({ cancelled: true, ticketId: "tk-1" });
    const getItem = vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    const setItem = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    try {
      render(
        <MenuShellContext.Provider value={{ status: null }}>
          <PlayRoute token={TOKEN} />
        </MenuShellContext.Provider>,
      );
      await screen.findByTestId(playTestid.hub);
      openMode("bo1");
      await screen.findByTestId(playTestid.deckSelect);
      fireEvent.click(screen.getByTestId(playTestid.queue));
      await screen.findByTestId(playTestid.searching);
      // The tab remembers no queue, so the shell shows no banner: Leave is this screen's.
      expect(readQueued()).toBeNull();
      fireEvent.click(screen.getByTestId(playTestid.leaveQueue));
      await screen.findByText("Left the queue.");
      expect(vi.mocked(dequeue)).toHaveBeenCalledTimes(1);
    } finally {
      getItem.mockRestore();
      setItem.mockRestore();
    }
  });

  it("R3729001 Leave on this screen ends its own wait once, and the banner's Cancel path adds no second line", async () => {
    vi.mocked(enqueue).mockResolvedValue(openTicket("bo1"));
    vi.mocked(dequeue).mockResolvedValue({ cancelled: true, ticketId: "tk-1" });
    await renderLobby();
    fireEvent.click(screen.getByTestId(playTestid.queue));
    await screen.findByTestId(playTestid.searching);
    fireEvent.click(screen.getByTestId(playTestid.leaveQueue));
    // Leave is this screen's own end: one line, "Left the queue.", never a second one for the queue it forgot.
    await screen.findByText("Left the queue.");
    expect(screen.getAllByTestId(playTestid.status)).toHaveLength(1);
  });
});

describe("R9565000 Leave that canceled nothing", () => {
  const ACCOUNT_MS = SERIES_POLL_SECONDS * 1000;
  const LEFT = "Left the queue.";
  const EXPIRED = "Your queue expired. Find a match to queue again.";

  afterEach(() => {
    vi.useRealTimers();
    forgetQueued();
  });

  /** `/play` back on a wait it remembers, its first read saying the ticket is open, on a faked poll clock. */
  async function waitingLobby(mode: QueueMode): Promise<void> {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    vi.mocked(getMe).mockResolvedValue({ ...me(null), queued: true });
    vi.mocked(dequeue).mockResolvedValue({ cancelled: false });
    rememberQueued(mode);
    render(<PlayRoute token={TOKEN} />);
    await settle({ advance: 0 });
  }

  async function leave(testid: string = playTestid.leaveQueue): Promise<void> {
    fireEvent.click(screen.getByTestId(testid));
    await settle({ advance: 0 });
  }

  /** One account poll, then what it set off. */
  async function poll(): Promise<void> {
    await settle({ advance: ACCOUNT_MS });
  }

  async function goesTo(mode: QueueMode, answer: ReturnType<typeof me>, path: string): Promise<void> {
    await waitingLobby(mode);
    vi.mocked(getMe).mockResolvedValue({ ...answer, queued: false });
    await leave();
    // Nothing canceled: the wait is still on, and no line says it was left.
    expect(screen.queryByText(LEFT)).toBeNull();
    expect(screen.getByTestId(playTestid.leaveQueue)).toBeDisabled();
    expect(readQueued()).toBe(mode);

    await poll();
    expect(screen.getByTestId(playTestid.status)).toHaveTextContent(MATCH_FOUND_STATUS);
    // `waitFor` polls on `setInterval`, and a mocked `navigate` draws nothing to wake it.
    vi.useRealTimers();
    await waitFor(
      () => {
        expect(vi.mocked(navigate)).toHaveBeenCalledWith(path);
      },
      { timeout: 5000 },
    );
  }

  it("R9565000 Leave answered cancelled: false goes to the match the next read names", async () => {
    await goesTo("bo1", me("match-9"), "/match/match-9");
  });

  it("R9565000 Leave answered cancelled: false goes to the Conquest series the next read names", async () => {
    await goesTo("bo3", me(null, "series-9"), "/series/series-9");
  });

  it("R9565000 Leave answered cancelled: false with no game ends in Left the queue, its button disabled until then", async () => {
    await waitingLobby("bo1");
    vi.mocked(getMe).mockResolvedValue({ ...me(null), queued: false });
    await leave();

    for (let read = 1; read < QUEUE_ENDED_AFTER_READS; read += 1) {
      await poll();
      expect(screen.getByTestId(playTestid.leaveQueue)).toBeDisabled();
    }
    await poll();

    expect(screen.getByTestId(playTestid.status)).toHaveTextContent(LEFT);
    expect(screen.queryByText(EXPIRED)).toBeNull();
    expect(screen.queryByTestId(playTestid.searching)).toBeNull();
    expect(screen.getByTestId(playModeTestid("bo1"))).not.toBeDisabled();
    expect(readQueued()).toBeNull();
  });

  it("R9565000 the same with storage blocked still ends", async () => {
    const setItem = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("blocked");
    });
    onTestFinished(() => {
      setItem.mockRestore();
    });
    vi.mocked(enqueue).mockResolvedValue(openTicket("bo1"));
    vi.mocked(dequeue).mockResolvedValue({ cancelled: false });
    vi.mocked(getMe).mockResolvedValue({ ...me(null), queued: true });
    await renderLobby();
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    fireEvent.click(screen.getByTestId(playTestid.queue));
    await settle({ advance: 0 });
    expect(readQueued()).toBeNull();

    vi.mocked(getMe).mockResolvedValue({ ...me(null), queued: false });
    await leave();
    for (let read = 0; read < QUEUE_ENDED_AFTER_READS; read += 1) await poll();

    expect(screen.getByTestId(playTestid.status)).toHaveTextContent(LEFT);
    expect(screen.queryByTestId(playTestid.searching)).toBeNull();
  });

  it("R9565000 a read that names an open ticket after it gives Leave back", async () => {
    await waitingLobby("bo1");
    await leave();
    expect(screen.getByTestId(playTestid.leaveQueue)).toBeDisabled();

    await poll();

    expect(screen.getByTestId(playTestid.leaveQueue)).not.toBeDisabled();
    expect(screen.getByTestId(playTestid.searching)).toBeInTheDocument();
  });

  it("R9565000 the shell banner's Cancel answered cancelled: false ends in Left the queue on /play", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    vi.mocked(getMe).mockResolvedValue({ ...me(null), queued: true });
    vi.mocked(dequeue).mockResolvedValue({ cancelled: false });
    rememberQueued("bo1");
    render(
      <MenuShellContext.Provider value={{ status: null }}>
        <QueueBanner mode="bo1" token={TOKEN} />
        <PlayRoute token={TOKEN} />
      </MenuShellContext.Provider>,
    );
    await settle({ advance: 0 });

    vi.mocked(getMe).mockResolvedValue({ ...me(null), queued: false });
    await leave(menuShellTestid.queueLeave);
    expect(screen.getByTestId(menuShellTestid.queueLeave)).toBeDisabled();
    for (let read = 0; read < QUEUE_ENDED_AFTER_READS; read += 1) await poll();

    expect(screen.getByTestId(playTestid.status)).toHaveTextContent(LEFT);
    expect(screen.queryByText(EXPIRED)).toBeNull();
    expect(readQueued()).toBeNull();
  });
});

describe("R3207000 the queue readout's pace", () => {
  const POPULATION_MS = QUEUE_POPULATION_POLL_SECONDS * 1000;
  const ACCOUNT_MS = SERIES_POLL_SECONDS * 1000;

  afterEach(() => {
    vi.useRealTimers();
  });

  it("R3207000 the queue wait reads the population on mount, then every QUEUE_POPULATION_POLL_SECONDS, while its account read keeps SERIES_POLL_SECONDS", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    rememberQueued("bo1");
    render(<PlayRoute token={TOKEN} />);
    await settle({ advance: 0 });
    expect(vi.mocked(getMe)).toHaveBeenCalledTimes(1);
    expect(vi.mocked(getPopulation)).toHaveBeenCalledTimes(1);

    // The ticket's read has its own pace: one every SERIES_POLL_SECONDS, and none of them reads the readout.
    await settle({ advance: ACCOUNT_MS });
    expect(vi.mocked(getMe)).toHaveBeenCalledTimes(2);
    expect(vi.mocked(getPopulation)).toHaveBeenCalledTimes(1);

    await settle({ advance: POPULATION_MS - ACCOUNT_MS - 1 });
    expect(vi.mocked(getPopulation)).toHaveBeenCalledTimes(1);
    await settle({ advance: 1 });
    expect(vi.mocked(getPopulation)).toHaveBeenCalledTimes(2);
    expect(vi.mocked(getMe).mock.calls.length).toBe(1 + POPULATION_MS / ACCOUNT_MS);

    await settle({ advance: POPULATION_MS });
    expect(vi.mocked(getPopulation)).toHaveBeenCalledTimes(3);
  });

  it("R3207000 an idle lobby reads the population once", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    render(<PlayRoute token={TOKEN} />);
    await settle({ advance: 0 });
    expect(vi.mocked(getPopulation)).toHaveBeenCalledTimes(1);

    await settle({ advance: 3 * POPULATION_MS });
    expect(vi.mocked(getPopulation)).toHaveBeenCalledTimes(1);
  });

  it("R3207000 leaving the wait ends the population poll", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    rememberQueued("bo1");
    vi.mocked(dequeue).mockResolvedValue({ cancelled: true, ticketId: "tk-1" });
    render(<PlayRoute token={TOKEN} />);
    await settle({ advance: 0 });
    expect(vi.mocked(getPopulation)).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByTestId(playTestid.leaveQueue));
    await settle({ advance: 0 });
    await settle({ advance: 3 * POPULATION_MS });
    expect(vi.mocked(getPopulation)).toHaveBeenCalledTimes(1);
  });
});

describe("R3792000 the wait says when the server cannot be reached", () => {
  const ACCOUNT_MS = SERIES_POLL_SECONDS * 1000;
  const NOTICE = "Can't reach the server. Still trying…";

  beforeEach(() => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
  });
  afterEach(() => {
    vi.useRealTimers();
  });

  const down = (): void => {
    vi.mocked(getMe).mockRejectedValue(new ApiUnreachableError(new TypeError("Failed to fetch")));
  };

  /** Mount the queue wait and let `reads` account reads pass (the mount's among them). */
  async function waitReads(reads: number): Promise<void> {
    rememberQueued("bo1");
    render(<PlayRoute token={TOKEN} />);
    await settle({ advance: 0 });
    for (let i = 1; i < reads; i += 1) await settle({ advance: ACCOUNT_MS });
  }

  it("R3792000 the constant's count of unreachable reads shows the notice and keeps the queue line", async () => {
    down();
    await waitReads(LOBBY_UNREACHABLE_AFTER_READS);
    expect(vi.mocked(getMe)).toHaveBeenCalledTimes(LOBBY_UNREACHABLE_AFTER_READS);
    const notice = screen.getByTestId(playTestid.unreachable);
    expect(notice).toHaveTextContent(NOTICE);
    expect(notice).toHaveAttribute("role", "status");
    expect(screen.getByTestId(playTestid.status)).toHaveTextContent(QUEUED);
    expect(screen.getByTestId(playTestid.wait).querySelector("[data-mode-art]")).toHaveAttribute("data-mode-art", "bo1");
    expect(screen.getByTestId(playTestid.searching)).toBeInTheDocument();
  });

  it("R3792000 fewer failed reads than the constant show nothing", async () => {
    down();
    await waitReads(LOBBY_UNREACHABLE_AFTER_READS - 1);
    expect(vi.mocked(getMe)).toHaveBeenCalledTimes(LOBBY_UNREACHABLE_AFTER_READS - 1);
    expect(screen.queryByTestId(playTestid.unreachable)).toBeNull();
  });

  it("R3792000 a good read after the notice clears it and starts the count again", async () => {
    down();
    await waitReads(LOBBY_UNREACHABLE_AFTER_READS);
    expect(screen.getByTestId(playTestid.unreachable)).toBeInTheDocument();

    vi.mocked(getMe).mockResolvedValue({ ...me(null), queued: true });
    await settle({ advance: ACCOUNT_MS });
    expect(screen.queryByTestId(playTestid.unreachable)).toBeNull();

    down();
    for (let i = 1; i < LOBBY_UNREACHABLE_AFTER_READS; i += 1) await settle({ advance: ACCOUNT_MS });
    expect(screen.queryByTestId(playTestid.unreachable)).toBeNull();
    await settle({ advance: ACCOUNT_MS });
    expect(screen.getByTestId(playTestid.unreachable)).toBeInTheDocument();
  });

  it("R3792000 reads saying the ticket is gone still end the wait after the notice", async () => {
    down();
    await waitReads(LOBBY_UNREACHABLE_AFTER_READS);
    expect(screen.getByTestId(playTestid.unreachable)).toBeInTheDocument();

    vi.mocked(getMe).mockResolvedValue({ ...me(null), queued: false });
    for (let i = 0; i < QUEUE_ENDED_AFTER_READS; i += 1) await settle({ advance: ACCOUNT_MS });
    expect(screen.getByText("Your queue expired. Find a match to queue again.")).toBeInTheDocument();
    expect(screen.queryByTestId(playTestid.unreachable)).toBeNull();
    expect(readQueued()).toBeNull();
  });

  it("R3792000 a read the server refused with a 4xx is not an unreachable one", async () => {
    vi.mocked(getMe).mockRejectedValue(new ApiRequestError(403, { code: "forbidden", message: "No." }));
    await waitReads(LOBBY_UNREACHABLE_AFTER_READS + 2);
    expect(vi.mocked(getMe)).toHaveBeenCalledTimes(LOBBY_UNREACHABLE_AFTER_READS + 2);
    expect(screen.queryByTestId(playTestid.unreachable)).toBeNull();
  });

  it("R3846000 a run of 5xx answers shows the notice like unreachable reads", async () => {
    vi.mocked(getMe).mockRejectedValue(new ApiRequestError(503, { code: "unavailable", message: "Try again." }));
    await waitReads(LOBBY_UNREACHABLE_AFTER_READS);
    expect(vi.mocked(getMe)).toHaveBeenCalledTimes(LOBBY_UNREACHABLE_AFTER_READS);
    expect(screen.getByTestId(playTestid.unreachable)).toHaveTextContent(NOTICE);
    expect(screen.getByTestId(playTestid.status)).toHaveTextContent(QUEUED);
    expect(screen.getByTestId(playTestid.wait).querySelector("[data-mode-art]")).toHaveAttribute("data-mode-art", "bo1");
  });

  it("R3846000 fewer 5xx answers than the constant show nothing", async () => {
    vi.mocked(getMe).mockRejectedValue(new ApiRequestError(500, { code: "internal", message: "Oops." }));
    await waitReads(LOBBY_UNREACHABLE_AFTER_READS - 1);
    expect(vi.mocked(getMe)).toHaveBeenCalledTimes(LOBBY_UNREACHABLE_AFTER_READS - 1);
    expect(screen.queryByTestId(playTestid.unreachable)).toBeNull();
  });

  it("R3846000 a 4xx answer after the notice clears it and starts the count again", async () => {
    const unavailable = new ApiRequestError(503, { code: "unavailable", message: "Try again." });
    vi.mocked(getMe).mockRejectedValue(unavailable);
    await waitReads(LOBBY_UNREACHABLE_AFTER_READS);
    expect(screen.getByTestId(playTestid.unreachable)).toBeInTheDocument();

    vi.mocked(getMe).mockRejectedValue(new ApiRequestError(401, { code: "unauthorized", message: "No." }));
    await settle({ advance: ACCOUNT_MS });
    expect(screen.queryByTestId(playTestid.unreachable)).toBeNull();

    vi.mocked(getMe).mockRejectedValue(unavailable);
    for (let i = 1; i < LOBBY_UNREACHABLE_AFTER_READS; i += 1) await settle({ advance: ACCOUNT_MS });
    expect(screen.queryByTestId(playTestid.unreachable)).toBeNull();
    await settle({ advance: ACCOUNT_MS });
    expect(screen.getByTestId(playTestid.unreachable)).toBeInTheDocument();
  });

  it("R3846000 a mixed run of transport failures and 5xx answers counts together", async () => {
    vi.mocked(getMe)
      .mockRejectedValueOnce(new ApiUnreachableError(new TypeError("Failed to fetch")))
      .mockRejectedValue(new ApiRequestError(502, { code: "bad_gateway", message: "Try again." }));
    await waitReads(LOBBY_UNREACHABLE_AFTER_READS);
    expect(vi.mocked(getMe)).toHaveBeenCalledTimes(LOBBY_UNREACHABLE_AFTER_READS);
    expect(screen.getByTestId(playTestid.unreachable)).toHaveTextContent(NOTICE);
  });

  it("R3792000 an idle lobby never shows it", async () => {
    down();
    render(<PlayRoute token={TOKEN} />);
    await settle({ advance: 0 });
    await settle({ advance: 2 * LOBBY_UNREACHABLE_AFTER_READS * ACCOUNT_MS });
    expect(screen.queryByTestId(playTestid.unreachable)).toBeNull();
  });

  it("R3792000 on /play the page's notice is the only one", async () => {
    down();
    rememberQueued("bo1");
    render(
      <MenuShellContext.Provider value={{ status: null }}>
        <QueueBanner mode="bo1" token={TOKEN} />
        <PlayRoute token={TOKEN} />
      </MenuShellContext.Provider>,
    );
    await settle({ advance: 0 });
    for (let i = 1; i < LOBBY_UNREACHABLE_AFTER_READS; i += 1) await settle({ advance: ACCOUNT_MS });
    expect(screen.getByTestId(playTestid.unreachable)).toBeInTheDocument();
    // The follow watches no card-game queue on /play, so the shell banner stays quiet.
    expect(screen.getByTestId(menuShellTestid.queue)).toBeInTheDocument();
    expect(screen.queryByTestId(menuShellTestid.queueUnreachable)).toBeNull();
  });
});

/** The account a gate that read `body` just now hands the lobby: signed in, and kept fresh as `useAccount` keeps it. */
function handedFresh(body: ReturnType<typeof me>): ReturnType<typeof me> {
  writeSession({ accessToken: TOKEN });
  keepRead(TOKEN, "/api/auth/me", body);
  return body;
}

describe("R3207003 the lobby takes the gate's account", () => {
  afterEach(() => {
    vi.useRealTimers();
    clearSession();
  });

  it("R3207003 a lobby handed an account that names no game reads none at mount", async () => {
    render(<PlayRoute token={TOKEN} me={handedFresh(me(null))} />);
    await waitFor(() => {
      expect(vi.mocked(getDecks)).toHaveBeenCalled();
    });
    await settle({ macrotasks: 3 });

    expect(vi.mocked(getMe)).not.toHaveBeenCalled();
    expect(vi.mocked(navigate)).not.toHaveBeenCalled();
  });

  it("R3207003 a queue wait handed an account that names no game starts its reads at its first tick", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    rememberQueued("bo1");
    render(<PlayRoute token={TOKEN} me={handedFresh(me(null))} />);
    await settle({ advance: 0 });
    expect(vi.mocked(getMe)).not.toHaveBeenCalled();

    await settle({ advance: SERIES_POLL_SECONDS * 1000 });
    expect(vi.mocked(getMe)).toHaveBeenCalledTimes(1);
  });

  it("R3207003 an account the gate opened on from an old kept answer is read again at mount, and a game that started since takes the player there", async () => {
    // The gate opens on a kept answer of any age (R2630000) and reads again behind it: this one is old, so it
    // is no stand-in for the mount read, and the game it does not know of is found.
    const stale = handedFresh(me(null));
    expireRead(TOKEN, "/api/auth/me");
    vi.mocked(getMe).mockResolvedValue(me("match-42"));
    render(<PlayRoute token={TOKEN} me={stale} />);

    await waitFor(
      () => {
        expect(vi.mocked(navigate)).toHaveBeenCalledWith("/match/match-42");
      },
      { timeout: 5000 },
    );
    expect(vi.mocked(getMe)).toHaveBeenCalledTimes(1);
  });

  it("R3207003 an account that names a match is read again, and a match that ended keeps the player in the lobby", async () => {
    // The gate's answer may be 45 s old (R3206000): it says a match, the server now says none.
    vi.mocked(getMe).mockResolvedValue(me(null));
    render(<PlayRoute token={TOKEN} me={handedFresh(me("match-42"))} />);
    await waitFor(() => {
      expect(vi.mocked(getMe)).toHaveBeenCalledTimes(1);
    });
    await settle({ macrotasks: 3 });

    expect(vi.mocked(navigate)).not.toHaveBeenCalled();
    expect(screen.queryByTestId(playTestid.status)).toBeNull();
  });

  it("R3207003 an account that names a match, read again, still takes the player there while the match is on", async () => {
    vi.mocked(getMe).mockResolvedValue(me("match-42"));
    render(<PlayRoute token={TOKEN} me={handedFresh(me("match-42"))} />);

    await waitFor(
      () => {
        expect(vi.mocked(navigate)).toHaveBeenCalledWith("/match/match-42");
      },
      { timeout: 5000 },
    );
    expect(vi.mocked(getMe)).toHaveBeenCalledTimes(1);
  });
});
