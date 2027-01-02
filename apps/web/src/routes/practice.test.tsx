// `/practice`: B32 and B33 (https://github.com/Jlore-Studios/JackiOh/blob/636d34b9a749d069264b438f761b82c9238e2bd7/docs/polish/3-ai.md).

import { act, cleanup, fireEvent, render, renderHook, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import type { Mock } from "vitest";
import type { ReactElement, ReactNode } from "react";

import { AI_GATE_BUDGET, FIXTURE_BANNED_IDS } from "@jackioh/ai";
import { CATALOG, CATALOG_VERSION } from "@jackioh/cards";
import { DECK_SIZE, dealEmoteHand } from "@jackioh/engine";
import { formatSets, newestShippedSet, opponentOf } from "@jackioh/shared";
import type { ActionBody, CardDefs, GameEvent, PlayerId } from "@jackioh/shared";

import { setAudioEngineForTests } from "../audio/engine.ts";
import type { AudioEngine } from "../audio/types.ts";
import { __resetSettingsForTests, writeSettings } from "../settings/store.ts";
import { INSPECT_HOVER, closeInspect } from "../cards/index.ts";
import { HOVER_DELAY_MS } from "../cards/inspect/constants.ts";
import { CardFace } from "../cards/CardFace.tsx";
import { showcaseFamilyOf } from "../cards/art/pictures.ts";
import { resetCosmeticsForTests, writeCardLevel } from "../cards/cosmetics.ts";
import { faceModel } from "../cards/model.ts";
import { VERSION_SET_SHOWCASE_ID, offeredOn } from "../cards/versions.ts";
import { FX_LETHAL_LEAD_MAX_MS, FX_RESULT_MS } from "../fx/constants.ts";
import { resetFxSettingsForTests, setFxSettings } from "../fx/settings.ts";

import { DECK_NAME_MAX_LENGTH, ECONOMY_LIVE, MAX_SAVED_DECKS, MAX_SAVED_TRIOS } from "@jackioh/server-config";
import { ApiRequestError, type DecksResponse, type TutorialAccountProgress } from "../net/api.ts";
import { paths, practiceDeckPath } from "../net/navigate.ts";
import type { PracticeClaimAnswer, PracticeEarningApi, PracticeSeedIssued, PracticeSeedReleased } from "../net/practice.ts";
import type { Account } from "../net/gate.ts";
import {
  PRACTICE_PACING,
  PRACTICE_PACING_FAST,
  PRACTICE_PACING_REDUCED,
  PRACTICE_SETUP_KEY,
  PRACTICE_SHOWCASE_HOLD_MAX_MS,
  PRACTICE_VOICE_HOLD_MAX_MS,
  type PracticePacing,
} from "../practice/config.ts";
import {
  PRACTICE_PRESETS,
  deckChoiceFromValue,
  deckChoiceValue,
  type PracticeSavedDeck,
} from "../practice/decks.ts";
import { createPracticeHost, type PracticeHost } from "../practice/host.ts";
import { writeLastBoard } from "../practice/lastBoard.ts";
import type {
  PracticeDebug,
  PracticeRequestBody,
  PracticeResponse,
  PracticeSnapshot,
  PracticeStartConfig,
} from "../practice/protocol.ts";
import { PRACTICE_RESUME_STORAGE_KEY, readPracticeResumeState } from "../practice/resume.ts";
import { memorySaveStore, type PracticeSaveStore } from "../practice/saveStore.ts";
import { leanChoices } from "../game/LeanNewest.tsx";
import { practiceTestid } from "../practice/testids.ts";
import { baseView, emptySide } from "../test/fixtures.ts";
import { pressBack } from "../test/history.ts";
import { stubPhoneBar } from "../test/phoneBar.ts";
import { settle } from "../test/settle.ts";
import { parseSheet } from "../test/cssSheet.ts";
import { readSheet, setReducedMotion } from "../test/setup.ts";
import type { TutorialAccountApi } from "../tutorial/accountSync.ts";
import { TUTORIAL_LESSONS } from "../tutorial/lessons.ts";
import { __resetTutorialProgressForTests, markLessonComplete, readTutorialProgress } from "../tutorial/progress.ts";
import { tutorialTestid } from "../tutorial/testids.ts";
import { replayTestid } from "../replay/ReplayPlayer.tsx";
import { gifTestid } from "../replay/ShareGif.tsx";
import { practiceDeckIssues } from "../wire/validator.ts";
import { MenuShellContext } from "../shell/context.ts";
import { MenuShell } from "../shell/MenuShell.tsx";
import { menuShellTestid } from "../shell/testids.ts";
import { must } from "../test/stubServer.ts";
import { reloadPage } from "../net/update.ts";
import { practiceWorkers, requestsOf, stubDeployedBuild } from "../test/practiceWorker.ts";
import { navTestid } from "./nav.tsx";
import { useBoardAnimating } from "../practice/aiTable.ts";
import PracticeRoute, { readPracticeParams } from "./practice.tsx";
import type { PracticeRouteProps } from "./practice.tsx";

// R768000: "Share the last turn" makes a GIF at once; the export itself is `gif/export.test.ts`'s.
vi.mock("../replay/gif/export.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../replay/gif/export.ts")>();
  return { ...actual, exportGif: vi.fn(() => new Promise(() => undefined)), canShareFile: vi.fn(() => false), shareGif: vi.fn() };
});

vi.mock("../net/update.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  reloadPage: vi.fn(),
}));

/** e2e/support/testids.ts mirrors these exact Surface testids. */
const T = {
  setup: "practice-setup",
  easy: "practice-difficulty-easy",
  medium: "practice-difficulty-medium",
  hard: "practice-difficulty-hard",
  deck: "practice-deck",
  start: "practice-start",
  loading: "practice-loading",
  error: "practice-error",
  hud: "practice-hud",
  thinking: "practice-thinking",
  newGame: "practice-new-game",
  leave: "practice-leave",
  leaveConfirm: "practice-leave-confirm",
  leaveStay: "practice-leave-stay",
  result: "practice-result",
  playAgain: "practice-play-again",
  changeSetup: "practice-change-setup",
  viewBoard: "practice-view-board",
  mainMenu: "practice-main-menu",
  watchReplay: "practice-watch-replay",
  shareLastTurn: "practice-share-last-turn",
  outcome: "practice-outcome",
  deckHint: "practice-deck-hint",
  deckPreview: "practice-deck-preview",
  deckCurve: "practice-deck-curve",
  menu: "practice-menu",
  leaveSave: "practice-leave-save",
  resumeLost: "practice-resume-lost",
  resumeUnkept: "practice-resume-unkept",
  resumeUnopened: "practice-resume-unopened",
  startUnkept: "practice-start-unkept",
  resumeBanner: "practice-resume-banner",
  resume: "practice-resume",
  liveBanner: "live-game-banner",
  rejoin: "live-game-rejoin",
} as const;

const PRESET_VALUES = PRACTICE_PRESETS.map((preset) => `preset:${preset.id}`);

/** Three complete saved decks of distinct Core cards. */
const SAVED_DECKS: string[][] = [0, 1, 2].map((deck) =>
  Array.from({ length: DECK_SIZE }, (_, i) => `core-${String(deck * DECK_SIZE + i + 1).padStart(3, "0")}`),
);

const SAVED_NAMES = ["Humans Rising", "Burn Pile", "Big Guys"] as const;

const SAVED: PracticeSavedDeck[] = SAVED_DECKS.map((cards, i) => ({ id: `deck-${String(i + 1)}`, name: SAVED_NAMES[i] ?? "", cards }));

// Accounts and saved decks.

const ANONYMOUS: Account = { kind: "anonymous" };

function readyAccount(status: "active" | "pending" | "banned"): Account {
  return {
    kind: "ready",
    token: "tok-1",
    me: {
      profile: { id: "u1", status },
      emailVerified: true,
      currentMatchId: null,
      email: "player@example.com",
    },
  };
}

/** Saved decks are listed oldest first (R250); null has none. */
function decksResponse(decks: readonly PracticeSavedDeck[] | null): DecksResponse {
  return {
    catalogVersion: "v1",
    decks: (decks ?? []).map((deck, i) => ({
      id: deck.id,
      name: deck.name,
      cards: [...deck.cards],
      catalogVersion: "v1",
      portrait: deck.portrait ?? null,
      createdAt: i,
      updatedAt: i,
    })),
    trios: [],
    limits: { decks: MAX_SAVED_DECKS, trios: MAX_SAVED_TRIOS, nameLength: DECK_NAME_MAX_LENGTH },
  };
}

// The scripted host.

type HostOptions = {
  start?: "started" | "failed" | "hold";
  failure?: string;
  /** #7620: every act is refused, so the game fails mid-board with its snapshot kept. */
  act?: "failed";
  aiToAct?: boolean;
  holdAiSteps?: boolean;
  catalog?: "answer" | "fail";
  /** R668: a `failed` resume cannot fold the saved game; R8807000: an `unopened` one never reaches it. */
  resume?: "started" | "failed" | "unopened";
  /** R768000: the worker keeps the conceded game as game 3, of two steps, and answers its replay. */
  kept?: boolean;
  /** Issue #1146: the conceded game's last view carries the burst that ended it. */
  lethal?: boolean;
  /** R2102000: the started game's snapshot says the human has lethal (R2291000). */
  lethalHint?: boolean;
};

/** Fake definitions cost each card by its id's final digit. */
const FAKE_DEFS: CardDefs = Object.fromEntries(
  [...new Set([...PRACTICE_PRESETS.flatMap((preset) => preset.cards), ...SAVED_DECKS.flat()])].map((id) => [
    id,
    {
      id,
      index: id.slice(5),
      name: `Card ${id}`,
      set: "Core",
      type: "Unit",
      tags: [],
      rarity: "Common",
      token: false,
      cost: Number(id.slice(-1)),
      base: { attack: 1, health: 1, keywords: [], text: "" },
      radiant: { attack: 2, health: 2, keywords: [], text: "" },
    } as unknown as CardDefs[string],
  ]),
);

type RouteHost = {
  factory: Mock<() => PracticeHost>;
  requests: PracticeRequestBody[];
  starts(): PracticeStartConfig[];
  disposals(): number;
  /** #6060: the setup's preview reads the page's catalog, which this stands in for. */
  readCatalog: () => CardDefs;
  catalogReads(): number;
  releaseStart(): void;
  releaseAiStep(aiToAct: boolean): void;
  debug: PracticeDebug;
};

function snapshotFor(human: PlayerId, aiToAct: boolean): PracticeSnapshot {
  const ai = opponentOf(human);
  return {
    view: baseView({
      viewer: human,
      turn: 1,
      active: aiToAct ? ai : human,
      phase: "main",
      you: emptySide(human),
      opponent: emptySide(ai, { hand: { count: 4 } }),
    }),
    legal: aiToAct ? [] : [{ type: "endTurn" }, { type: "concede" }],
    aiToAct,
    error: null,
  };
}

/** §2.5: conceding gives the AI the game. */
function concededSnapshot(human: PlayerId, lethal = false): PracticeSnapshot {
  const base = snapshotFor(human, false);
  const winner = opponentOf(human);
  const events: GameEvent[] = lethal
    ? [
        { type: "turnStarted", player: human, turn: 1 },
        { type: "damage", sourceId: null, targetId: `hero-${human}`, amount: 30, combat: false },
        { type: "gameOver", winner, reason: "hero-death" },
      ]
    : [];
  return { ...base, view: { ...base.view, events, result: { winner, reason: "concede" } }, legal: [] };
}

function routeHost(options: HostOptions = {}): RouteHost {
  const requests: PracticeRequestBody[] = [];
  let id = 0;
  let human: PlayerId = "p1";
  /** The seed the game in the worker began on, which its claim names (R1303000). */
  let seed = "fake-seed";
  let disposals = 0;
  let catalogReads = 0;
  let heldStart: (() => void) | null = null;
  const heldSteps: ((aiToAct: boolean) => void)[] = [];
  const debug: PracticeDebug = {
    seed: "fake-seed",
    decks: [[], []],
    handicaps: {},
    log: [],
    state: { fake: true },
    hash: "0badc0de",
    difficulty: "easy",
    humanSeat: "p1",
  };

  const host: PracticeHost = {
    request(body) {
      requests.push(body);
      id += 1;
      const mine = id;
      if (body.type === "start") {
        human = body.config.humanSeat;
        seed = body.config.seed;
        if (options.start === "failed") {
          return Promise.resolve({ id: mine, type: "failed", message: options.failure ?? "the core refused" });
        }
        const started: PracticeResponse = {
          id: mine,
          type: "started",
          snapshot: {
            ...snapshotFor(human, options.aiToAct ?? false),
            ...(options.lethalHint === true ? { lethal: true as const } : {}),
          },
          defs: {},
          aiSeat: opponentOf(human),
        };
        if (options.start === "hold") {
          return new Promise<PracticeResponse>((resolve) => {
            heldStart = () => resolve(started);
          });
        }
        return Promise.resolve(started);
      }
      if (body.type === "resume") {
        human = body.config.humanSeat;
        seed = body.config.seed;
        if (options.resume === "failed") {
          return Promise.resolve({ id: mine, type: "failed", message: "the saved game does not fold", refused: true });
        }
        if (options.resume === "unopened") {
          return Promise.resolve({ id: mine, type: "failed", message: "the practice worker couldn't start" });
        }
        return Promise.resolve({
          id: mine,
          type: "started",
          snapshot: snapshotFor(human, false),
          defs: {},
          aiSeat: opponentOf(human),
        });
      }
      if (body.type === "aiStep" && options.holdAiSteps === true) {
        return new Promise<PracticeResponse>((resolve) => {
          heldSteps.push((aiToAct) => resolve({ id: mine, type: "snapshot", snapshot: snapshotFor(human, aiToAct) }));
        });
      }
      if (body.type === "debug") return Promise.resolve({ id: mine, type: "debug", debug });
      if (body.type === "claim") {
        // R1303000: the conceded game's claim, as the worker answers it once the game is over.
        return Promise.resolve({ id: mine, type: "claim", claim: { seed, result: "loss", log: [] } });
      }
      if (body.type === "act" && options.act === "failed") {
        return Promise.resolve({ id: mine, type: "failed", message: options.failure ?? "the act was refused" });
      }
      if (body.type === "act" && body.action.type === "concede") {
        const conceded = concededSnapshot(human, options.lethal);
        return Promise.resolve({
          id: mine,
          type: "snapshot",
          snapshot: options.kept === true ? { ...conceded, replay: { game: 3, steps: 2 } } : conceded,
        });
      }
      if (body.type === "replay") {
        const views = [snapshotFor(human, false).view, concededSnapshot(human).view];
        return Promise.resolve({
          id: mine,
          type: "replay",
          game: body.game,
          from: body.from,
          steps: views.slice(body.from, body.from + body.count).map((view, k) => ({ step: body.from + k, turn: 1, view })),
          total: views.length,
        });
      }
      return Promise.resolve({ id: mine, type: "snapshot", snapshot: snapshotFor(human, false) });
    },
    dispose() {
      disposals += 1;
    },
  };

  return {
    factory: vi.fn(() => host),
    requests,
    starts: () =>
      requests.flatMap((body) => (body.type === "start" ? [body.config] : [])),
    disposals: () => disposals,
    readCatalog: () => {
      catalogReads += 1;
      if (options.catalog === "fail") throw new Error("the engine could not give the cards");
      return FAKE_DEFS;
    },
    catalogReads: () => catalogReads,
    releaseStart: () => {
      if (heldStart === null) throw new Error("no start is being held");
      heldStart();
    },
    releaseAiStep: (aiToAct) => {
      const next = heldSteps.shift();
      if (next === undefined) throw new Error("no aiStep is being held");
      next(aiToAct);
    },
    debug,
  };
}

// Rendering.

/**
 * The route on `host`. R1310000: a test earns nothing (the route's own calls would ask the server for a
 * seed) unless it passes `practiceEarning` (`undefined` for the route's own default).
 */
function renderRoute(
  host: RouteHost,
  props: Partial<PracticeRouteProps> = {},
  wrapper?: (props: { children: ReactNode }) => ReactElement,
): ReturnType<typeof render> {
  return render(
    <PracticeRoute
      page={window.location.pathname === "/tutorial" ? "tutorial" : "practice"}
      hostFactory={host.factory}
      readCatalog={host.readCatalog}
      pacing={PRACTICE_PACING_FAST}
      account={ANONYMOUS}
      loadDecks={vi.fn(() => Promise.reject(new Error("an anonymous page has no saved decks")))}
      practiceEarning={null}
      {...props}
    />,
    wrapper === undefined ? undefined : { wrapper },
  );
}

function visit(search: string, path = new URLSearchParams(search).has("lesson") ? "/tutorial" : "/practice"): void {
  window.history.replaceState(null, "", `${path}${search}`);
}

function deckOptions(): string[] {
  const select = screen.getByTestId(T.deck) as HTMLSelectElement;
  return Array.from(select.options).map((option) => option.value);
}

function savedOptions(): string[] {
  return deckOptions().filter((value) => value.startsWith("saved:"));
}

/** Only the confirmation dialog's Concede sends the action. */
function concedeOnBoard(): void {
  fireEvent.click(screen.getByTestId("concede"));
  fireEvent.click(screen.getByTestId("concede-confirm"));
}

let fetchSpy: Mock<() => Promise<never>>;
let socketSpy: Mock<(url: string) => void>;

beforeEach(() => {
  visit("");
  try {
    window.localStorage.clear();
  } catch {
    // Storage may refuse.
  }
  fetchSpy = vi.fn<() => Promise<never>>(() => Promise.reject(new Error("practice needs no server")));
  vi.stubGlobal("fetch", fetchSpy);
  socketSpy = vi.fn<(url: string) => void>();
  vi.stubGlobal(
    "WebSocket",
    class {
      constructor(url: string) {
        socketSpy(url);
      }
    },
  );
});

afterEach(() => {
  cleanup();
  document.body.removeAttribute("data-speaking");
  document.body.removeAttribute("data-showcase");
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  vi.useRealTimers();
  delete window.__jackiohPractice;
  try {
    window.localStorage.clear();
  } catch {
    // Storage may refuse.
  }
  window.history.replaceState(null, "", "/");
});

describe("B32 /practice shows setup to anyone", () => {
  it("R1578000 the lobby offers no More ways to play and backs to Play", async () => {
    renderRoute(routeHost(), { loadDecks: vi.fn(() => Promise.resolve(decksResponse(SAVED))) });
    await settle({ ticks: 10 });

    // The Play hub holds the other ways; the setup links to none of them.
    expect(screen.queryByRole("navigation", { name: "More ways to play" })).toBeNull();
    expect(screen.queryByRole("link", { name: /^(Play together|Friends)$/ })).toBeNull();

    fireEvent.click(screen.getByTestId(navTestid.back));
    expect(window.location.pathname).toBe("/play");
  });

  it("B32 renders with no account, session or server: three difficulty radios on easy and random plus every preset", async () => {
    const host = routeHost();
    const loadDecks = vi.fn(() => Promise.resolve(decksResponse(SAVED)));
    renderRoute(host, { loadDecks });
    await settle({ ticks: 10 });

    expect(screen.getByTestId(T.setup)).toBeInTheDocument();
    for (const id of [T.easy, T.medium, T.hard]) {
      expect(screen.getByTestId(id)).toHaveAttribute("type", "radio");
    }
    expect(screen.getByTestId(T.easy)).toBeChecked();
    expect(screen.getByTestId(T.medium)).not.toBeChecked();
    expect(screen.getByTestId(T.hard)).not.toBeChecked();

    expect(screen.getByTestId(T.deck).tagName).toBe("SELECT");
    expect([...deckOptions()].sort()).toEqual(["random", ...PRESET_VALUES].sort());
    expect(savedOptions()).toEqual([]);

    expect(loadDecks).not.toHaveBeenCalled();
    expect(fetchSpy).not.toHaveBeenCalled();
    expect(socketSpy).not.toHaveBeenCalled();
    expect(screen.queryByTestId(T.hud)).toBeNull();
    expect(screen.queryByTestId("game")).toBeNull();
  });

  it("B32 the initial difficulty and deck come from jackioh.practice.setup", async () => {
    window.localStorage.setItem(PRACTICE_SETUP_KEY, JSON.stringify({ difficulty: "hard", deck: "preset:humans" }));
    renderRoute(routeHost());
    await settle({ ticks: 10 });

    expect(PRACTICE_SETUP_KEY).toBe("jackioh.practice.setup");
    expect(screen.getByTestId(T.hard)).toBeChecked();
    expect(screen.getByTestId(T.easy)).not.toBeChecked();
    expect((screen.getByTestId(T.deck) as HTMLSelectElement).value).toBe("preset:humans");
  });

  it("B32 a saved setup that cannot be read falls back to easy", async () => {
    const unreadable = [
      () => window.localStorage.setItem(PRACTICE_SETUP_KEY, "{not json"),
      () =>
        window.localStorage.setItem(
          PRACTICE_SETUP_KEY,
          JSON.stringify({ difficulty: "nightmare", deck: "random" }),
        ),
      () => {
        vi.spyOn(Storage.prototype, "getItem").mockImplementation(() => {
          throw new Error("site data is blocked");
        });
        vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
          throw new Error("site data is blocked");
        });
      },
    ];
    for (const spoil of unreadable) {
      spoil();
      renderRoute(routeHost());
      await settle({ ticks: 10 });
      expect(screen.getByTestId(T.setup)).toBeInTheDocument();
      expect(screen.getByTestId(T.easy)).toBeChecked();
      expect(screen.getByTestId(T.hard)).not.toBeChecked();
      cleanup();
    }
  });

  it("B32 an active signed-in account with saved decks also gets saved:1..3", async () => {
    const loadDecks = vi.fn(() => Promise.resolve(decksResponse(SAVED)));
    renderRoute(routeHost(), { account: readyAccount("active"), loadDecks });

    await waitFor(() => {
      expect(savedOptions().sort()).toEqual(["saved:1", "saved:2", "saved:3"]);
    });
    expect(loadDecks).toHaveBeenCalledWith("tok-1");
    expect(deckOptions()).toEqual(expect.arrayContaining(["random", ...PRESET_VALUES]));
    expect(screen.queryByTestId(T.deckHint)).toBeNull();
  });

  it("offers each saved deck from GET /api/decks by its name, in the saved list's order", async () => {
    const loadDecks = vi.fn(() => Promise.resolve(decksResponse(SAVED)));
    renderRoute(routeHost(), { account: readyAccount("active"), loadDecks });

    await waitFor(() => {
      expect(savedOptions()).toEqual(["saved:1", "saved:2", "saved:3"]);
    });
    const select = screen.getByTestId(T.deck) as HTMLSelectElement;
    const labels = Array.from(select.options)
      .filter((option) => option.value.startsWith("saved:"))
      .map((option) => option.textContent);
    expect(labels).toEqual([...SAVED_NAMES]);
  });

  it("lists a saved deck that is not complete, disabled, with the reason", async () => {
    const short = { id: "short", name: "Half Built", cards: (SAVED_DECKS[0] ?? []).slice(0, 12) };
    const loadDecks = vi.fn(() => Promise.resolve(decksResponse([short, ...SAVED.slice(1)])));
    window.localStorage.setItem(PRACTICE_SETUP_KEY, JSON.stringify({ difficulty: "easy", deckId: short.id }));
    renderRoute(routeHost(), { account: readyAccount("active"), loadDecks });

    await waitFor(() => {
      expect(savedOptions()).toEqual(["saved:1", "saved:2", "saved:3"]);
    });
    const select = screen.getByTestId(T.deck) as HTMLSelectElement;
    const first = Array.from(select.options).find((option) => option.value === "saved:1");
    expect(first).toBeDisabled();
    expect(first?.textContent).toBe(`Half Built (12 of ${String(SAVED_DECKS[0]?.length ?? 0)} cards, not complete)`);
    expect(Array.from(select.options).find((option) => option.value === "saved:2")).not.toBeDisabled();
    expect(select.value).toBe("random");
    expect(deckChoiceFromValue("saved:1", [short])).toBeNull();
  });

  it("lists DECK_SIZE-card saved decks the engine refuses, disabled, says why under the picker with a link to Decks, and starts none of them", async () => {
    const cards = SAVED_DECKS[0] ?? [];
    const repeated = { id: "repeated", name: "Twice Over", cards: [...cards.slice(0, -1), cards[0] ?? ""] };
    const unknown = { id: "unknown", name: "Lost Card", cards: [...cards.slice(0, -1), "core-999"] };
    const loadDecks = vi.fn(() => Promise.resolve(decksResponse([repeated, unknown, ...SAVED.slice(2)])));
    window.localStorage.setItem(PRACTICE_SETUP_KEY, JSON.stringify({ difficulty: "easy", deckId: repeated.id }));
    const host = routeHost();
    renderRoute(host, { account: readyAccount("active"), loadDecks });

    await waitFor(() => {
      expect(savedOptions()).toEqual(["saved:1", "saved:2", "saved:3"]);
    });
    const select = screen.getByTestId(T.deck) as HTMLSelectElement;
    const option = (value: string) => Array.from(select.options).find((o) => o.value === value);
    expect(option("saved:1")).toBeDisabled();
    expect(option("saved:1")?.textContent).toBe("Twice Over (needs a fix)");
    expect(option("saved:2")).toBeDisabled();
    expect(option("saved:2")?.textContent).toBe("Lost Card (needs a fix)");
    expect(option("saved:3")).not.toBeDisabled();
    expect(select.value).toBe("random");

    const hint = screen.getByTestId(T.deckHint);
    expect(hint).toHaveTextContent(practiceDeckIssues(repeated)[0]?.message ?? "no issue");
    expect(hint).toHaveTextContent(practiceDeckIssues(unknown)[0]?.message ?? "no issue");
    expect(hint).toHaveTextContent("Fix them in Decks to play them here.");
    expect(within(hint).getByRole("link", { name: "Decks" })).toHaveAttribute("href", "/decks");

    fireEvent.click(screen.getByTestId(T.start));
    await screen.findByTestId("game");
    expect(host.starts()[0]?.deck).toEqual({ kind: "random" });
  });

  it("one refused saved deck is sent to Decks in the singular, and the legal one stays selectable", async () => {
    const cards = SAVED_DECKS[0] ?? [];
    const repeated = { id: "repeated", name: "Twice Over", cards: [...cards.slice(0, -1), cards[0] ?? ""] };
    const loadDecks = vi.fn(() => Promise.resolve(decksResponse([...SAVED.slice(0, 1), repeated])));
    renderRoute(routeHost(), { account: readyAccount("active"), loadDecks });

    await waitFor(() => {
      expect(savedOptions()).toEqual(["saved:1", "saved:2"]);
    });
    const select = screen.getByTestId(T.deck) as HTMLSelectElement;
    const option = (value: string) => Array.from(select.options).find((o) => o.value === value);
    expect(option("saved:1")).not.toBeDisabled();
    expect(option("saved:2")).toBeDisabled();
    expect(screen.getByTestId(T.deckHint)).toHaveTextContent("Fix it in Decks to play it here.");
    // #2562: the Decks link moves in place on a plain click and leaves a ctrl or meta click to the browser.
    const decks = within(screen.getByTestId(T.deckHint)).getByRole("link", { name: "Decks" });
    const here = window.location.pathname;
    expect(fireEvent.click(decks, { button: 0, ctrlKey: true })).toBe(true);
    expect(fireEvent.click(decks, { button: 0, metaKey: true })).toBe(true);
    expect(window.location.pathname).toBe(here);
    expect(fireEvent.click(decks, { button: 0 })).toBe(false);
    expect(window.location.pathname).toBe("/decks");
  });

  it("B32 a pending or banned account gets no saved decks", async () => {
    for (const status of ["pending", "banned"] as const) {
      const loadDecks = vi.fn(() => Promise.resolve(decksResponse(SAVED)));
      renderRoute(routeHost(), { account: readyAccount(status), loadDecks });
      await settle({ ticks: 10 });

      expect(screen.getByTestId(T.setup)).toBeInTheDocument();
      expect(savedOptions()).toEqual([]);
      cleanup();
    }
  });

  it("B32 an active account that has saved no deck gets no saved options", async () => {
    const loadDecks = vi.fn(() => Promise.resolve(decksResponse(null)));
    renderRoute(routeHost(), { account: readyAccount("active"), loadDecks });
    await settle({ ticks: 10 });

    expect(savedOptions()).toEqual([]);
    expect([...deckOptions()].sort()).toEqual(["random", ...PRESET_VALUES].sort());
  });

  it("B32 saved decks that fail to load simply show no saved options", async () => {
    const loadDecks = vi.fn(() => Promise.reject(new Error("503 service unavailable")));
    renderRoute(routeHost(), { account: readyAccount("active"), loadDecks });
    await settle({ ticks: 10 });

    expect(loadDecks).toHaveBeenCalled();
    expect(screen.getByTestId(T.setup)).toBeInTheDocument();
    expect(savedOptions()).toEqual([]);
    expect(screen.queryByTestId(T.error)).toBeNull();
  });

  it("B32 the route is not gated: an account still loading, or one that could not be read, gets setup", async () => {
    for (const account of [{ kind: "loading" }, { kind: "error", message: "offline" }] as Account[]) {
      renderRoute(routeHost(), { account });
      await settle({ ticks: 10 });
      expect(screen.getByTestId(T.setup)).toBeInTheDocument();
      expect(savedOptions()).toEqual([]);
      cleanup();
    }
  });

  it("B32 the testids are the Surface's strings", () => {
    expect(practiceTestid).toMatchObject({
      setup: T.setup,
      deck: T.deck,
      start: T.start,
      loading: T.loading,
      error: T.error,
      hud: T.hud,
      thinking: T.thinking,
      newGame: T.newGame,
      leave: T.leave,
      leaveConfirm: T.leaveConfirm,
      leaveStay: T.leaveStay,
      result: T.result,
      playAgain: T.playAgain,
      changeSetup: T.changeSetup,
      viewBoard: T.viewBoard,
      watchReplay: T.watchReplay,
      shareLastTurn: T.shareLastTurn,
      outcome: T.outcome,
      deckHint: T.deckHint,
      deckPreview: T.deckPreview,
      deckCurve: T.deckCurve,
      menu: T.menu,
      leaveSave: T.leaveSave,
      resumeLost: T.resumeLost,
      resumeUnkept: T.resumeUnkept,
      resumeUnopened: T.resumeUnopened,
    });
    expect(practiceTestid.deckCard("core-001")).toBe("practice-deck-card-core-001");
    expect(practiceTestid.difficulty("easy")).toBe(T.easy);
    expect(practiceTestid.difficulty("medium")).toBe(T.medium);
    expect(practiceTestid.difficulty("hard")).toBe(T.hard);
  });
});

// Saved-deck hints.

describe("the deck hint says why no saved deck is offered, and never tells a signed-in player to sign in", () => {
  function hint(): string | null {
    return screen.queryByTestId(T.deckHint)?.textContent ?? null;
  }

  it("an anonymous visitor is told to sign in", async () => {
    renderRoute(routeHost());
    await settle({ ticks: 10 });
    expect(hint()).toBe("Sign in and save a deck to play one of your own decks here.");
    // #9339: in place, without a page load.
    const link = within(screen.getByTestId(T.deckHint)).getByRole("link", { name: "Sign in" });
    expect(link).toHaveAttribute("href", "/login");
    expect(fireEvent.click(link, { button: 0 })).toBe(false);
    expect(window.location.pathname).toBe("/login");
  });

  it("an active account that never saved a deck is sent to Decks, not to sign in", async () => {
    renderRoute(routeHost(), {
      account: readyAccount("active"),
      loadDecks: vi.fn(() => Promise.resolve(decksResponse(null))),
    });
    await settle({ ticks: 10 });
    expect(hint()).toMatch(/Save a deck in Decks/);
    expect(hint()).not.toMatch(/sign in/i);
    expect(screen.getByRole("link", { name: "Decks" })).toHaveAttribute("href", "/decks");
    // #2562: in place, without a page load.
    expect(fireEvent.click(screen.getByRole("link", { name: "Decks" }), { button: 0 })).toBe(false);
    expect(window.location.pathname).toBe("/decks");
  });

  it("a pending or banned account hears that its decks come once it is active", async () => {
    for (const status of ["pending", "banned"] as const) {
      renderRoute(routeHost(), { account: readyAccount(status) });
      await settle({ ticks: 10 });
      expect(hint()).toMatch(/once your account is active/);
      expect(hint()).not.toMatch(/sign in/i);
      cleanup();
    }
  });

  it("while the account or its saved decks are read, the hint says it is looking", async () => {
    renderRoute(routeHost(), { account: { kind: "loading" } });
    await settle({ ticks: 10 });
    expect(hint()).toMatch(/Looking for your saved decks/);
    cleanup();

    renderRoute(routeHost(), {
      account: readyAccount("active"),
      loadDecks: vi.fn(() => new Promise<DecksResponse>(() => undefined)),
    });
    await settle({ ticks: 10 });
    expect(hint()).toMatch(/Looking for your saved decks/);
  });

  it("saved decks that fail to load, or an account that cannot be read, are reported as such", async () => {
    renderRoute(routeHost(), {
      account: readyAccount("active"),
      loadDecks: vi.fn(() => Promise.reject(new Error("503"))),
    });
    await settle({ ticks: 10 });
    expect(hint()).toMatch(/didn't load/);
    expect(hint()).not.toMatch(/sign in/i);
    cleanup();

    renderRoute(routeHost(), { account: { kind: "error", message: "offline" } });
    await settle({ ticks: 10 });
    expect(hint()).toMatch(/didn't load/);
  });

  it("#1691 saved decks that failed offer Try again, which lists them", async () => {
    const loadDecks = vi
      .fn<() => Promise<DecksResponse>>()
      .mockRejectedValueOnce(new Error("503"))
      .mockResolvedValue(decksResponse(SAVED));
    renderRoute(routeHost(), { account: readyAccount("active"), loadDecks });
    await settle({ ticks: 10 });
    expect(hint()).toMatch(/didn't load/);
    expect(screen.getByTestId(practiceTestid.savedRetry)).toBeEnabled();

    fireEvent.click(screen.getByTestId(practiceTestid.savedRetry));
    await waitFor(() => {
      expect(savedOptions()).toHaveLength(3);
    });
    expect(loadDecks).toHaveBeenCalledTimes(2);
    expect(screen.queryByTestId(practiceTestid.savedRetry)).toBeNull();
    expect(hint()).toBeNull();
  });

  it("#1691 saved decks refused for a rate limit hold Try again through the wait", async () => {
    const loadDecks = vi.fn(() =>
      Promise.reject(new ApiRequestError(429, { code: "rate_limited", message: "slow down", details: { retryAfterMs: 60_000 } })),
    );
    renderRoute(routeHost(), { account: readyAccount("active"), loadDecks });
    await settle({ ticks: 10 });
    const retry = screen.getByTestId(practiceTestid.savedRetry);
    expect(retry).toBeDisabled();
    expect(retry).toHaveTextContent(/Try again in \d+ s/);
  });

  it("#1691 an account that could not be read offers its retry, held through a stated wait", async () => {
    const retry = vi.fn();
    renderRoute(routeHost(), { account: { kind: "error", message: "offline", retry } });
    await settle({ ticks: 10 });
    expect(hint()).toMatch(/didn't load/);
    fireEvent.click(screen.getByTestId(practiceTestid.savedRetry));
    expect(retry).toHaveBeenCalledTimes(1);
    cleanup();

    renderRoute(routeHost(), { account: { kind: "error", message: "offline", retry, retryAfterMs: 60_000 } });
    await settle({ ticks: 10 });
    const held = screen.getByTestId(practiceTestid.savedRetry);
    expect(held).toBeDisabled();
    expect(held).toHaveTextContent(/Try again in \d+ s/);
    fireEvent.click(held);
    expect(retry).toHaveBeenCalledTimes(1);
  });
});

// Deck preview.

describe("a link in a tight column's prose (#9428)", () => {
  /** What the one rule for `selector` outside any `@media` that declares `prop` gives it. */
  function declared(sheet: string, selector: string, prop: string): string {
    const values = parseSheet(readSheet(sheet)).rules.flatMap((rule) =>
      rule.media === null && rule.selectors.includes(selector) && rule.decls.has(prop) ? [must(rule.decls.get(prop), prop)] : [],
    );
    expect(values, `${selector}'s ${prop}`).toHaveLength(1);
    return must(values[0], prop);
  }

  /** `6px`, `var(--space-4)` or `calc(<either> / 2)`, in px. */
  function px(value: string): number {
    const plain = value.replace(/var\((--space-\d+)\)/, (_, token: string) => declared("src/spacing.css", ":root", token));
    const parts = /^(?:calc\()?(\d+)px(?: \/ (\d+)\))?$/.exec(plain);
    expect(parts, value).not.toBeNull();
    return Number(parts?.[1]) / Number(parts?.[2] ?? 1);
  }

  it("R2122000 a tight column's prose links reach at most half its gap", () => {
    const bands = parseSheet(readSheet("src/auth/tavern.css")).rules.filter((rule) =>
      rule.selectors.some((selector) => selector.startsWith(".tavern.app-shell p a:") && selector.endsWith("::before")),
    );
    expect(bands.map((rule) => rule.decls.get("inset"))).toEqual(["calc(-1 * var(--prose-reach, 14px)) -6px"]);
    for (const [sheet, column] of [
      ["src/practice/practice.css", ".practice-setup__deck"],
      ["src/puzzles/puzzles.css", ".puzzles-panel"],
    ] as const) {
      const reach = px(declared(sheet, column, "--prose-reach"));
      expect(reach, column).toBeGreaterThan(0);
      expect(reach, column).toBeLessThanOrEqual(px(declared(sheet, column, "gap")) / 2);
    }
  });
});

describe("the setup previews the chosen deck", () => {
  function preview(): HTMLElement {
    return screen.getByTestId(T.deckPreview);
  }

  function previewedIds(): string[] {
    return Array.from(preview().querySelectorAll('[data-testid^="practice-deck-card-"]')).map((row) =>
      (row.getAttribute("data-testid") ?? "").replace("practice-deck-card-", ""),
    );
  }

  function curve(): Record<string, number> {
    return Object.fromEntries(
      Array.from(screen.getByTestId(T.deckCurve).querySelectorAll("[data-cost]")).map((bar) => [
        bar.getAttribute("data-cost") ?? "",
        Number(bar.getAttribute("data-count")),
      ]),
    );
  }

  it("every preset has a name of its own and a one-line identity, and the picker shows the name", () => {
    const names = PRACTICE_PRESETS.map((preset) => preset.name);
    expect(new Set(names).size).toBe(names.length);
    for (const preset of PRACTICE_PRESETS) {
      expect(preset.name).not.toMatch(/^(Preset|Starter)\b/);
      expect(preset.identity.length).toBeGreaterThan(20);
    }
  });

  it("a preset shows its name, identity, every card and a curve that adds up to the deck", async () => {
    const host = routeHost();
    renderRoute(host);
    await settle({ ticks: 10 });
    expect(host.catalogReads()).toBeGreaterThan(0);

    for (const preset of PRACTICE_PRESETS) {
      fireEvent.change(screen.getByTestId(T.deck), { target: { value: `preset:${preset.id}` } });
      const option = Array.from((screen.getByTestId(T.deck) as HTMLSelectElement).options).find(
        (entry) => entry.value === `preset:${preset.id}`,
      );
      expect(option?.textContent).toBe(preset.name);
      expect(preview()).toHaveTextContent(preset.name);
      expect(preview()).toHaveTextContent(preset.identity);
      expect([...previewedIds()].sort()).toEqual([...preset.cards].sort());
      const bars = curve();
      expect(Object.values(bars).reduce((sum, count) => sum + count, 0)).toBe(preset.cards.length);
      const expectedAtTwo = preset.cards.filter((id) => id.endsWith("2")).length;
      expect(bars["2"]).toBe(expectedAtTwo);
    }
  });

  it("resting the pointer on a previewed card shows the whole card", async () => {
    renderRoute(routeHost());
    await settle({ ticks: 10 });
    const preset = PRACTICE_PRESETS[0];
    if (preset === undefined) throw new Error("no preset");
    fireEvent.change(screen.getByTestId(T.deck), { target: { value: `preset:${preset.id}` } });
    const id = preset.cards[0] ?? "";
    vi.useFakeTimers();
    try {
      fireEvent.pointerEnter(screen.getByTestId(`practice-deck-card-${id}`), { pointerType: "mouse" });
      act(() => {
        vi.advanceTimersByTime(HOVER_DELAY_MS);
      });
      expect(screen.getByTestId(INSPECT_HOVER).querySelector(".card-name")).toHaveTextContent(`Card ${id}`);
    } finally {
      act(() => {
        closeInspect();
      });
      vi.useRealTimers();
    }
  });

  it("the random deck says it is dealt fresh each game and lists no cards", async () => {
    renderRoute(routeHost());
    await settle({ ticks: 10 });
    expect((screen.getByTestId(T.deck) as HTMLSelectElement).value).toBe("random");
    expect(preview()).toHaveTextContent("Random deck");
    expect(preview()).toHaveTextContent(/every game/);
    expect(previewedIds()).toEqual([]);
  });

  it("a saved deck previews exactly its own cards", async () => {
    renderRoute(routeHost(), {
      account: readyAccount("active"),
      loadDecks: vi.fn(() => Promise.resolve(decksResponse(SAVED))),
    });
    await waitFor(() => {
      expect(savedOptions()).toHaveLength(3);
    });
    fireEvent.change(screen.getByTestId(T.deck), { target: { value: "saved:2" } });
    expect(preview()).toHaveTextContent(SAVED_NAMES[1] ?? "");
    expect([...previewedIds()].sort()).toEqual([...(SAVED_DECKS[1] ?? [])].sort());
  });

  it("a catalog the page cannot read still leaves the deck named, explained and playable", async () => {
    const host = routeHost({ catalog: "fail" });
    renderRoute(host);
    await settle({ ticks: 10 });
    fireEvent.change(screen.getByTestId(T.deck), { target: { value: "preset:blitz" } });
    expect(preview()).toHaveTextContent("Blitz");
    expect(preview()).toHaveTextContent(/card list didn't load/);
    expect(previewedIds()).toEqual([]);

    fireEvent.click(screen.getByTestId(T.start));
    await screen.findByTestId("game");
    expect(host.starts()[0]?.deck).toEqual({ kind: "preset", id: "blitz" });
  });

  it("#1691 a card list the page could not read offers Try again, which previews the deck", async () => {
    const options: HostOptions = { catalog: "fail" };
    renderRoute(routeHost(options));
    await settle({ ticks: 10 });
    fireEvent.change(screen.getByTestId(T.deck), { target: { value: "preset:blitz" } });
    expect(preview()).toHaveTextContent(/card list didn't load/);
    expect(previewedIds()).toEqual([]);

    options.catalog = "answer";
    fireEvent.click(screen.getByTestId(practiceTestid.defsRetry));
    await settle({ ticks: 10 });
    expect(previewedIds()).not.toEqual([]);
    expect(screen.queryByTestId(practiceTestid.defsRetry)).toBeNull();
  });

  it("#6060 the setup previews from the page's catalog and boots one host that sends nothing before a game starts, and an autostarted game asks for no catalog", async () => {
    const host = routeHost();
    renderRoute(host);
    await settle({ ticks: 10 });
    fireEvent.change(screen.getByTestId(T.deck), { target: { value: "preset:blitz" } });
    expect(previewedIds()).not.toEqual([]);
    expect(host.catalogReads()).toBeGreaterThan(0);
    // #6217: the setup boots its host while the player picks, and the waiting host sends nothing.
    expect(host.factory).toHaveBeenCalledTimes(1);
    expect(host.requests).toEqual([]);
    cleanup();

    visit("?seed=cat1&difficulty=easy&deck=random&seat=p1");
    const autostarted = routeHost();
    renderRoute(autostarted);
    await screen.findByTestId("game");
    expect(autostarted.requests.filter((body) => body.type === "catalog")).toEqual([]);
  });
});

describe("#6217 the setup pre-boots the practice worker", () => {
  it("R6217000 the setup mounts one host and sends it nothing", async () => {
    const host = routeHost();
    renderRoute(host);
    await screen.findByTestId(T.setup);
    expect(host.factory).toHaveBeenCalledTimes(1);
    expect(host.requests).toEqual([]);
    expect(fetchSpy).not.toHaveBeenCalled();
    expect(socketSpy).not.toHaveBeenCalled();
  });

  it("R6217000 Start reuses the mounted host", async () => {
    const host = routeHost();
    renderRoute(host);
    await screen.findByTestId(T.setup);
    expect(host.factory).toHaveBeenCalledTimes(1);
    expect(fetchSpy).not.toHaveBeenCalled();
    expect(socketSpy).not.toHaveBeenCalled();

    fireEvent.click(screen.getByTestId(T.start));
    await screen.findByTestId("game");
    // The game claims the mounted host: no second boot, and the one host starts once.
    expect(host.factory).toHaveBeenCalledTimes(1);
    expect(host.starts()).toHaveLength(1);
    expect(host.disposals()).toBe(0);
    // The board preloads its music over fetch, as before; nothing new reaches the site
    // Worker: no /api/ request and no socket.
    expect(
      (fetchSpy.mock.calls as unknown[][]).filter((call) => String(call[0]).includes("/api/")),
    ).toEqual([]);
    expect(socketSpy).not.toHaveBeenCalled();
  });

  it("R6217000 leaving the setup without starting disposes the mounted host", async () => {
    const host = routeHost();
    const { unmount } = renderRoute(host);
    await screen.findByTestId(T.setup);
    expect(host.factory).toHaveBeenCalledTimes(1);
    expect(host.disposals()).toBe(0);
    unmount();
    expect(host.disposals()).toBe(1);
    expect(host.requests).toEqual([]);
  });
});

describe("B32 deck choice values", () => {
  it("B32 random and presets map to their option values and back", () => {
    expect(deckChoiceValue({ kind: "random" })).toBe("random");
    expect(deckChoiceFromValue("random", null)).toEqual({ kind: "random" });
    for (const preset of PRACTICE_PRESETS) {
      expect(deckChoiceValue({ kind: "preset", id: preset.id })).toBe(`preset:${preset.id}`);
      expect(deckChoiceFromValue(`preset:${preset.id}`, null)).toEqual({ kind: "preset", id: preset.id });
    }
  });

  it("B32 saved:<n> names the n-th saved deck and maps back to the same value", () => {
    for (const n of [1, 2, 3]) {
      const choice = deckChoiceFromValue(`saved:${String(n)}`, SAVED);
      expect(choice).toMatchObject({ kind: "saved", cards: SAVED_DECKS[n - 1] });
      if (choice === null) return;
      expect(deckChoiceValue(choice)).toBe(`saved:${String(n)}`);
    }
  });

  it("B32 a value naming nothing is null", () => {
    expect(deckChoiceFromValue("saved:1", null)).toBeNull();
    expect(deckChoiceFromValue("saved:0", SAVED)).toBeNull();
    expect(deckChoiceFromValue("saved:4", SAVED)).toBeNull();
    expect(deckChoiceFromValue("saved:two", SAVED)).toBeNull();
    expect(deckChoiceFromValue("", null)).toBeNull();
    expect(deckChoiceFromValue("garbage", SAVED)).toBeNull();
  });
});

describe("B32 URL parameters", () => {
  it("B32 readPracticeParams keeps every valid value", () => {
    expect(readPracticeParams("?seed=s1&difficulty=hard&deck=random&seat=p2&pace=fast")).toEqual({
      seed: "s1",
      difficulty: "hard",
      deck: "random",
      seat: "p2",
      pace: "fast",
    });
    expect(readPracticeParams("")).toEqual({});
  });

  it("R10807001 readPracticeParams keeps a level of Jlore Jlards, and drops any other", () => {
    expect(readPracticeParams("?complexity=1")).toEqual({ complexity: 1 });
    for (const bad of ["0", "5", "1.0", "one", ""]) expect(readPracticeParams(`?complexity=${bad}`), bad).toEqual({});
  });

  it("B32 readPracticeParams drops an invalid difficulty, seat or pace", () => {
    expect(readPracticeParams("?difficulty=nightmare&seat=p3&pace=slow")).toEqual({});
    expect(readPracticeParams("?seed=s2&difficulty=Easy&seat=P1")).toEqual({ seed: "s2" });
  });

  it("issue #1113 readPracticeParams keeps aipool=fixture outside production, and drops any other pool", () => {
    expect(readPracticeParams("?aipool=fixture")).toEqual({ aipool: "fixture" });
    expect(readPracticeParams("?seed=s1&aipool=fixture")).toEqual({ seed: "s1", aipool: "fixture" });
    expect(readPracticeParams("?aipool=other")).toEqual({});
    expect(readPracticeParams("?aipool=")).toEqual({});
  });

  it("issue #1113 a production build ignores aipool", () => {
    vi.stubEnv("MODE", "production");
    try {
      expect(readPracticeParams("?aipool=fixture")).toEqual({});
    } finally {
      vi.unstubAllEnvs();
    }
  });

  it("issue #1991 the deck editor's ?deck=saved:2, with three saved decks, picks the second and starts no game", async () => {
    window.history.replaceState(null, "", practiceDeckPath(2));
    // R9143000: the URL's deck wins over the remembered one.
    window.localStorage.setItem(PRACTICE_SETUP_KEY, JSON.stringify({ difficulty: "easy", deckId: "deck-3" }));
    const host = routeHost();
    const loadDecks = vi.fn(() => Promise.resolve(decksResponse(SAVED)));
    renderRoute(host, { account: readyAccount("active"), loadDecks });
    await waitFor(() => {
      expect(savedOptions()).toEqual(["saved:1", "saved:2", "saved:3"]);
    });
    const select = screen.getByTestId(T.deck) as HTMLSelectElement;
    expect(select.value).toBe("saved:2");
    expect(select.options[select.selectedIndex]?.textContent).toBe(SAVED_NAMES[1]);
    await settle({ ticks: 10 });
    expect(screen.getByTestId(T.setup)).toBeInTheDocument();
    expect(host.starts()).toEqual([]);
  });
});

describe("R9143000 the setup remembers a saved deck by its id", () => {
  const storedSetup = (): unknown => JSON.parse(window.localStorage.getItem(PRACTICE_SETUP_KEY) ?? "null");
  const deckSelect = (): HTMLSelectElement => screen.getByTestId(T.deck) as HTMLSelectElement;

  /** The setup of an active account whose list is `decks`, once it has offered all of them. */
  async function openSetup(decks: readonly PracticeSavedDeck[], host: RouteHost = routeHost()): Promise<RouteHost> {
    renderRoute(host, { account: readyAccount("active"), loadDecks: vi.fn(() => Promise.resolve(decksResponse(decks))) });
    await waitFor(() => {
      expect(savedOptions()).toHaveLength(decks.length);
    });
    return host;
  }

  async function startGame(): Promise<void> {
    fireEvent.click(screen.getByTestId(T.start));
    await screen.findByTestId("game");
  }

  async function leaveGame(): Promise<void> {
    fireEvent.click(screen.getByTestId(T.newGame));
    fireEvent.click(await screen.findByTestId(T.leaveConfirm));
    await screen.findByTestId(T.setup);
  }

  it("R9143000 a deck deleted above the remembered one leaves it picked, and Start plays its cards", async () => {
    await openSetup(SAVED);
    fireEvent.change(deckSelect(), { target: { value: "saved:2" } });
    await startGame();
    expect(storedSetup()).toEqual({ difficulty: "easy", deckId: "deck-2" });
    await leaveGame();
    cleanup();

    const host = await openSetup(SAVED.slice(1));
    expect(deckSelect().value).toBe("saved:1");
    expect(deckSelect().options[deckSelect().selectedIndex]?.textContent).toBe(SAVED_NAMES[1]);
    await startGame();
    expect(host.starts()[0]?.deck).toMatchObject({ kind: "saved", index: 1, cards: SAVED_DECKS[1] });
  });

  it("R9143000 the remembered deck deleted, or another account's list, opens on Random", async () => {
    const deleted = SAVED.filter((deck) => deck.id !== "deck-2");
    const another = SAVED.map((deck) => ({ ...deck, id: `other-${deck.id}` }));
    for (const decks of [deleted, another]) {
      window.localStorage.setItem(PRACTICE_SETUP_KEY, JSON.stringify({ difficulty: "easy", deckId: "deck-2" }));
      const host = await openSetup(decks);
      expect(deckSelect().value).toBe("random");
      await startGame();
      expect(host.starts()[0]?.deck).toEqual({ kind: "random" });
      await leaveGame();
      cleanup();
    }
  });

  it("R9143000 back at the setup in the same page, a list read again without an older deck still has the remembered deck picked", async () => {
    const loadDecks = vi
      .fn<() => Promise<DecksResponse>>()
      .mockResolvedValueOnce(decksResponse(SAVED))
      .mockResolvedValue(decksResponse(SAVED.slice(1)));
    const host = routeHost();
    const route = (token: string): ReactElement => (
      <PracticeRoute
        hostFactory={host.factory}
        readCatalog={host.readCatalog}
        pacing={PRACTICE_PACING_FAST}
        account={{ ...readyAccount("active"), token } as Account}
        loadDecks={loadDecks}
        practiceEarning={null}
      />
    );
    const view = render(route("tok-1"));
    await waitFor(() => {
      expect(savedOptions()).toHaveLength(3);
    });
    fireEvent.change(deckSelect(), { target: { value: "saved:2" } });
    await startGame();

    view.rerender(route("tok-2"));
    await settle({ ticks: 10 });
    await leaveGame();

    expect(savedOptions()).toHaveLength(2);
    expect(deckSelect().value).toBe("saved:1");
    expect(deckSelect().options[deckSelect().selectedIndex]?.textContent).toBe(SAVED_NAMES[1]);
  });

  it("R9143000 a setup that kept a place opens on Random with its difficulty, lean and format", async () => {
    window.localStorage.setItem(
      PRACTICE_SETUP_KEY,
      JSON.stringify({ difficulty: "hard", deck: "saved:2", leanSet: "Classic+", format: "classic" }),
    );
    await openSetup(SAVED);
    expect(deckSelect().value).toBe("random");
    expect(screen.getByTestId(T.hard)).toBeChecked();
    expect((screen.getByTestId(practiceTestid.leanNewest) as HTMLSelectElement).value).toBe("Classic+");
    expect((screen.getByTestId(practiceTestid.format) as HTMLSelectElement).value).toBe("classic");
  });
});

describe("B33 starting renders the game with no HUD above the board", () => {
  it("B33 practice-start sends the chosen setup and renders <Game> for the human seat", async () => {
    const host = routeHost();
    renderRoute(host);
    await settle({ ticks: 10 });

    fireEvent.click(screen.getByTestId(T.medium));
    fireEvent.change(screen.getByTestId(T.deck), { target: { value: "random" } });
    fireEvent.click(screen.getByTestId(T.start));

    await screen.findByTestId("game");
    const [config] = host.starts();
    expect(host.starts()).toHaveLength(1);
    if (config === undefined) return;
    expect(config.difficulty).toBe("medium");
    expect(config.deck).toEqual({ kind: "random" });
    expect(config.seed).toMatch(/^[0-9a-fA-F]{8}$/);
    expect(["p1", "p2"]).toContain(config.humanSeat);

    expect(screen.getByTestId("game")).toHaveAttribute("data-viewer", config.humanSeat);
    // Nothing but gameplay is drawn above the board: no practice-hud, and the enemy hero's
    // seat names the AI and the difficulty in place of OPPONENT.
    expect(screen.queryByTestId("practice-hud")).toBeNull();
    expect(screen.getByTestId("hero-opponent")).toHaveTextContent("AI · Medium");
    expect(screen.getByTestId("hero-you")).toHaveTextContent("You");
    expect(screen.queryByTestId(T.setup)).toBeNull();
  });

  it("R1373 R924000 the Random deck's pick travels on the deck choice, and a preset never carries it", async () => {
    const host = routeHost();
    renderRoute(host);
    await settle({ ticks: 10 });

    fireEvent.change(screen.getByTestId(T.deck), { target: { value: "random" } });
    const picker = screen.getByTestId(practiceTestid.leanNewest) as HTMLSelectElement;
    expect(picker.value).toBe("");
    expect(picker.closest("label")).toHaveTextContent("More cards from");
    expect(within(picker).getByText(`The newest set (${newestShippedSet()})`)).toBeInTheDocument();
    fireEvent.change(picker, { target: { value: "Classic+" } });
    fireEvent.change(screen.getByTestId(T.deck), { target: { value: "preset:humans" } });
    expect(screen.queryByTestId(practiceTestid.leanNewest)).toBeNull();
    fireEvent.change(screen.getByTestId(T.deck), { target: { value: "random" } });
    expect((screen.getByTestId(practiceTestid.leanNewest) as HTMLSelectElement).value).toBe("Classic+");
    fireEvent.click(screen.getByTestId(T.start));
    await screen.findByTestId("game");

    expect(host.starts()[0]?.deck).toEqual({ kind: "random", leanSet: "Classic+" });
    expect(JSON.parse(window.localStorage.getItem(PRACTICE_SETUP_KEY) ?? "null")).toEqual({
      difficulty: "easy",
      deck: "random",
      leanSet: "Classic+",
    });
  });

  it("R1373 R924000 the remembered pick comes back on the next visit, R1373's switch as newest, and a preset started with it keeps it for later", async () => {
    window.localStorage.setItem(PRACTICE_SETUP_KEY, JSON.stringify({ difficulty: "easy", deck: "random", leanNewest: true }));
    const host = routeHost();
    renderRoute(host);
    await settle({ ticks: 10 });
    expect((screen.getByTestId(practiceTestid.leanNewest) as HTMLSelectElement).value).toBe("newest");

    fireEvent.change(screen.getByTestId(T.deck), { target: { value: "preset:humans" } });
    fireEvent.click(screen.getByTestId(T.start));
    await screen.findByTestId("game");
    expect(host.starts()[0]?.deck).toEqual({ kind: "preset", id: "humans" });
    expect(JSON.parse(window.localStorage.getItem(PRACTICE_SETUP_KEY) ?? "null")).toMatchObject({ leanSet: "newest" });
  });

  it("R6372000 the Random deck gets the Format picker and the lean lists only the format's sets", async () => {
    const host = routeHost();
    renderRoute(host);
    await settle({ ticks: 10 });

    fireEvent.change(screen.getByTestId(T.deck), { target: { value: "random" } });
    const format = screen.getByTestId(practiceTestid.format) as HTMLSelectElement;
    expect(format.value).toBe("all");
    expect(format.closest("label")).toHaveTextContent("Format");
    const lean = (): HTMLSelectElement => screen.getByTestId(practiceTestid.leanNewest) as HTMLSelectElement;
    const offered = (): string[] => Array.from(lean().options).map((option) => option.value);
    expect(offered()).toEqual(["", ...leanChoices()]);

    fireEvent.change(format, { target: { value: "classic" } });
    expect(offered()).toEqual(["", ...leanChoices("classic")]);
    expect(offered().filter((value) => value !== "" && value !== "newest")).toEqual(formatSets("classic"));
    fireEvent.change(lean(), { target: { value: "Classic+" } });

    // A preset takes no format, and the pick waits for the Random deck.
    fireEvent.change(screen.getByTestId(T.deck), { target: { value: "preset:humans" } });
    expect(screen.queryByTestId(practiceTestid.format)).toBeNull();
    fireEvent.change(screen.getByTestId(T.deck), { target: { value: "random" } });
    expect((screen.getByTestId(practiceTestid.format) as HTMLSelectElement).value).toBe("classic");
    fireEvent.click(screen.getByTestId(T.start));
    await screen.findByTestId("game");

    expect(host.starts()[0]).toMatchObject({ deck: { kind: "random", leanSet: "Classic+" }, format: "classic" });
    // Practice keeps its own pick (R2031000), apart from the online one.
    expect(JSON.parse(window.localStorage.getItem(PRACTICE_SETUP_KEY) ?? "null")).toEqual({
      difficulty: "easy",
      deck: "random",
      leanSet: "Classic+",
      format: "classic",
    });
  });

  it("R6372000 All sets sends no format, and a setup kept before formats reads All sets", async () => {
    window.localStorage.setItem(PRACTICE_SETUP_KEY, JSON.stringify({ difficulty: "easy", deck: "random", leanSet: "Classic+" }));
    const host = routeHost();
    renderRoute(host);
    await settle({ ticks: 10 });
    expect((screen.getByTestId(practiceTestid.format) as HTMLSelectElement).value).toBe("all");
    fireEvent.click(screen.getByTestId(T.start));
    await screen.findByTestId("game");
    expect(host.starts()[0]?.format, "All sets is left off").toBeUndefined();
    expect(JSON.parse(window.localStorage.getItem(PRACTICE_SETUP_KEY) ?? "null")).not.toHaveProperty("format");
  });

  it("R6372000 a preset deck deals no format, and the pick is kept for the Random deck", async () => {
    window.localStorage.setItem(PRACTICE_SETUP_KEY, JSON.stringify({ difficulty: "easy", deck: "preset:humans", format: "core" }));
    const presetHost = routeHost();
    renderRoute(presetHost);
    await settle({ ticks: 10 });
    fireEvent.click(screen.getByTestId(T.start));
    await screen.findByTestId("game");
    expect(presetHost.starts()[0]?.format, "a preset deals no format").toBeUndefined();
    expect(JSON.parse(window.localStorage.getItem(PRACTICE_SETUP_KEY) ?? "null")).toMatchObject({ format: "core" });
  });

  it("R6372000 a remembered lean outside the format reads as none and All sets restores it", async () => {
    window.localStorage.setItem(
      PRACTICE_SETUP_KEY,
      JSON.stringify({ difficulty: "easy", deck: "random", leanSet: "Classic+", format: "core" }),
    );
    const host = routeHost();
    renderRoute(host);
    await settle({ ticks: 10 });
    const lean = (): HTMLSelectElement => screen.getByTestId(practiceTestid.leanNewest) as HTMLSelectElement;
    expect((screen.getByTestId(practiceTestid.format) as HTMLSelectElement).value).toBe("core");
    expect(lean().value).toBe("");

    fireEvent.change(screen.getByTestId(practiceTestid.format), { target: { value: "all" } });
    expect(lean().value).toBe("Classic+");
    fireEvent.change(screen.getByTestId(practiceTestid.format), { target: { value: "core" } });
    expect(lean().value).toBe("");
    fireEvent.click(screen.getByTestId(T.start));
    await screen.findByTestId("game");

    // Nothing outside the format is sent, and the pick is kept for All sets.
    expect(host.starts()[0]).toMatchObject({ deck: { kind: "random" }, format: "core" });
    expect(host.starts()[0]?.deck).toEqual({ kind: "random" });
    expect(JSON.parse(window.localStorage.getItem(PRACTICE_SETUP_KEY) ?? "null")).toMatchObject({
      leanSet: "Classic+",
      format: "core",
    });
  });

  it("R923000 the Sandbox box starts a sandbox game: the HUD says so and its dev tools go to the host as acts", async () => {
    const host = routeHost();
    renderRoute(host);
    await settle({ ticks: 10 });

    fireEvent.click(screen.getByTestId(practiceTestid.sandbox));
    fireEvent.click(screen.getByTestId(T.start));
    await screen.findByTestId("game");
    const [config] = host.starts();
    expect(config?.sandbox).toBe(true);
    expect(screen.getByTestId("hero-opponent")).toHaveTextContent("AI · Sandbox");
    expect(screen.getByTestId(practiceTestid.sandboxPanel)).toBeInTheDocument();

    fireEvent.click(screen.getByTestId(practiceTestid.sandboxDraw));
    await waitFor(() => {
      expect(host.requests).toContainEqual({
        type: "act",
        action: { type: "sandbox", op: { kind: "draw", player: config?.humanSeat, count: 1 } },
      });
    });
  });

  it("R923000 a game started without the box is no sandbox and shows no tools", async () => {
    const host = routeHost();
    renderRoute(host);
    await settle({ ticks: 10 });
    fireEvent.click(screen.getByTestId(T.start));
    await screen.findByTestId("game");
    expect(host.starts()[0]?.sandbox).toBeUndefined();
    expect(screen.getByTestId("hero-opponent")).toHaveTextContent("AI · Easy");
    expect(screen.getByTestId("hero-opponent")).not.toHaveTextContent("Sandbox");
    expect(screen.queryByTestId(practiceTestid.sandboxPanel)).toBeNull();
    expect(screen.queryByTestId(practiceTestid.sandboxToggle)).toBeNull();
  });

  it("R923000 the panel's hold keeps the AI's next step back until it is let go", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    const host = routeHost({ aiToAct: true });
    const gap = 200;
    renderRoute(host, { pacing: { firstActionMs: gap, actionGapMs: gap, promptAnswerMs: gap } });
    await settle({ ticks: 10 });
    fireEvent.click(screen.getByTestId(practiceTestid.sandbox));
    fireEvent.click(screen.getByTestId(T.start));
    await settle({ ticks: 10 });
    expect(screen.getByTestId("game")).toBeInTheDocument();

    fireEvent.click(screen.getByTestId(practiceTestid.sandboxHold));
    expect(screen.getByTestId(practiceTestid.sandboxHold)).toBeChecked();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(gap + 1);
    });
    expect(host.requests.filter((body) => body.type === "aiStep"), "no step while the AI is held").toEqual([]);

    fireEvent.click(screen.getByTestId(practiceTestid.sandboxHold));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(gap + 1);
    });
    expect(host.requests).toContainEqual({ type: "aiStep" });
  });

  it("B33 a saved deck chosen in setup travels as that deck's cards", async () => {
    const host = routeHost();
    renderRoute(host, { account: readyAccount("active"), loadDecks: vi.fn(() => Promise.resolve(decksResponse(SAVED))) });
    await waitFor(() => {
      expect(savedOptions()).toContain("saved:2");
    });

    fireEvent.change(screen.getByTestId(T.deck), { target: { value: "saved:2" } });
    fireEvent.click(screen.getByTestId(T.start));
    await screen.findByTestId("game");

    expect(host.starts()[0]?.deck).toMatchObject({ kind: "saved", cards: SAVED_DECKS[1] });
  });

  it("B33 ?difficulty=&deck= autostarts with the URL's seed and seat", async () => {
    visit("?seed=abc123&difficulty=hard&deck=preset:humans&seat=p2");
    const host = routeHost();
    renderRoute(host);

    await screen.findByTestId("game");
    expect(host.starts()).toEqual([
      // R3976000: dealt its portraits with the config, a preset deck's human the default.
      { seed: "abc123", difficulty: "hard", humanSeat: "p2", deck: { kind: "preset", id: "humans" }, portraits: { p1: expect.any(String), p2: "vanilla" } },
    ]);
    expect(screen.getByTestId("game")).toHaveAttribute("data-viewer", "p2");
    expect(screen.getByTestId("hero-opponent")).toHaveTextContent("AI · Hard");
    expect(screen.queryByTestId(T.setup)).toBeNull();
  });

  it("issue #1113 ?aipool=fixture autostarts dealing the AI from the frozen pool, and without it the config names no pool", async () => {
    visit("?seed=pool1&difficulty=easy&deck=random&seat=p1&aipool=fixture");
    const host = routeHost();
    renderRoute(host);

    await screen.findByTestId("game");
    expect(host.starts()).toEqual([
      {
        seed: "pool1",
        difficulty: "easy",
        humanSeat: "p1",
        deck: { kind: "random" },
        aiBanned: [...FIXTURE_BANNED_IDS],
        portraits: { p1: expect.any(String), p2: expect.any(String) },
      },
    ]);
    cleanup();

    visit("?seed=pool2&difficulty=easy&deck=random&seat=p1");
    const live = routeHost();
    renderRoute(live);

    await screen.findByTestId("game");
    expect(live.starts()).toEqual([
      { seed: "pool2", difficulty: "easy", humanSeat: "p1", deck: { kind: "random" }, portraits: { p1: expect.any(String), p2: expect.any(String) } },
    ]);
  });

  it("B33 no autostart without a valid difficulty and a random or preset deck", async () => {
    for (const search of [
      "?difficulty=nightmare&deck=random",
      "?difficulty=easy&deck=saved:1",
      "?difficulty=easy&deck=preset:",
      "?difficulty=easy",
      "?deck=random",
    ]) {
      visit(search);
      const host = routeHost();
      renderRoute(host);
      await settle({ ticks: 10 });
      expect(screen.getByTestId(T.setup), search).toBeInTheDocument();
      expect(host.starts(), search).toEqual([]);
      cleanup();
    }
  });

  it("B33 an invalid ?seat is dropped: the autostart still seats the human on p1 or p2", async () => {
    visit("?seed=seat1&difficulty=easy&deck=random&seat=p3");
    const host = routeHost();
    renderRoute(host);

    await screen.findByTestId("game");
    const [config] = host.starts();
    expect(host.starts()).toHaveLength(1);
    if (config === undefined) return;
    expect(config.seed).toBe("seat1");
    expect(["p1", "p2"]).toContain(config.humanSeat);
    expect(screen.getByTestId("game")).toHaveAttribute("data-viewer", config.humanSeat);
  });

  it("B33 practice-loading shows while the start is in flight", async () => {
    visit("?seed=load1&difficulty=easy&deck=random&seat=p1");
    const host = routeHost({ start: "hold" });
    renderRoute(host);

    expect(await screen.findByTestId(T.loading)).toBeInTheDocument();
    expect(screen.queryByTestId(T.hud)).toBeNull();

    await act(async () => {
      host.releaseStart();
      await Promise.resolve();
    });
    expect(await screen.findByTestId("game")).toBeInTheDocument();
    expect(screen.queryByTestId(T.loading)).toBeNull();
  });

  it("B33 a start the core refuses shows practice-error with its message and no board", async () => {
    visit("?seed=bad1&difficulty=easy&deck=random&seat=p1");
    const host = routeHost({ start: "failed", failure: "the engine refused the deck" });
    renderRoute(host);

    const error = await screen.findByTestId(T.error);
    expect(error).toHaveTextContent("the engine refused the deck");
    expect(screen.queryByTestId("game")).toBeNull();
    expect(screen.queryByTestId(T.hud)).toBeNull();
  });

  describe("#7620 Try again on the practice failure screen", () => {
    it("the failed screen offers Try again beside New game", async () => {
      visit("?seed=bad1&difficulty=easy&deck=random&seat=p1");
      const host = routeHost({ start: "failed", failure: "the engine refused the deck" });
      renderRoute(host);

      const error = await screen.findByTestId(T.error);
      expect(error).toHaveTextContent("the engine refused the deck");
      const retry = screen.getByTestId(practiceTestid.retry);
      expect(retry).toHaveTextContent("Try again");
      expect(screen.getByTestId(T.newGame)).toHaveTextContent("New game");
      expect(screen.queryByTestId(T.setup)).toBeNull();

      fireEvent.click(retry);
      await waitFor(() => {
        expect(host.factory).toHaveBeenCalledTimes(2);
      });
      expect(await screen.findByTestId(T.error)).toBeInTheDocument();
      expect(screen.queryByTestId(T.setup)).toBeNull();
    });

    it("Try again starts the identical config on a new controller", async () => {
      visit("?seed=retry1&difficulty=easy&deck=random&seat=p1");
      const host = routeHost({ act: "failed" });
      renderRoute(host);
      await screen.findByTestId("game");

      concedeOnBoard();
      const error = await screen.findByTestId(T.error);
      expect(error).toHaveTextContent("the act was refused");
      expect(host.starts()).toHaveLength(1);
      const first = host.starts()[0];
      expect(first).toMatchObject({ seed: "retry1", difficulty: "easy", humanSeat: "p1" });
      expect(screen.queryByTestId(T.setup)).toBeNull();

      fireEvent.click(screen.getByTestId(practiceTestid.retry));
      await screen.findByTestId("game");
      await waitFor(() => {
        expect(host.factory).toHaveBeenCalledTimes(2);
      });
      expect(host.starts()).toHaveLength(2);
      expect(host.starts()[1]).toEqual(first);
      expect(host.disposals()).toBe(1);
      expect(screen.queryByTestId(T.setup)).toBeNull();
      expect(host.requests.filter((body) => body.type === "resume")).toEqual([]);
    });

    it("Try again requests no new server seed for earning games", async () => {
      const requestSeed = vi.fn<PracticeEarningApi["requestSeed"]>(() =>
        Promise.resolve({ seed: "server-seed-1", lastBoard: [], expiresAt: 1 }),
      );
      const claim = vi.fn<PracticeEarningApi["claim"]>(() =>
        Promise.resolve({ paid: true, jlore: 5, xp: 7, jloreCapped: false, tracks: [], quests: [] }),
      );
      const release = vi.fn<PracticeEarningApi["release"]>(() => Promise.resolve({ released: true as const }));
      const host = routeHost({ act: "failed" });
      renderRoute(host, {
        account: readyAccount("active"),
        loadDecks: vi.fn(() => Promise.resolve(decksResponse(null))),
        practiceEarning: { requestSeed, claim, release },
      });
      await settle({ ticks: 10 });
      fireEvent.change(screen.getByTestId(T.deck), { target: { value: "random" } });
      fireEvent.click(screen.getByTestId(T.start));
      await screen.findByTestId("game");
      expect(requestSeed).toHaveBeenCalledTimes(1);
      expect(host.starts()).toHaveLength(1);
      expect(host.starts()[0]).toMatchObject({ seed: "server-seed-1", earning: true });

      concedeOnBoard();
      await screen.findByTestId(T.error);
      fireEvent.click(screen.getByTestId(practiceTestid.retry));
      await screen.findByTestId("game");
      await waitFor(() => {
        expect(host.starts()).toHaveLength(2);
      });
      expect(host.starts()[1]).toEqual(host.starts()[0]);
      expect(requestSeed).toHaveBeenCalledTimes(1);
      expect(screen.queryByTestId(T.setup)).toBeNull();
    });

    it("New game still clears the game and returns to the setup", async () => {
      visit("?seed=bad1&difficulty=easy&deck=random&seat=p1");
      const host = routeHost({ start: "failed", failure: "the engine refused the deck" });
      renderRoute(host);
      await screen.findByTestId(T.error);

      fireEvent.click(screen.getByTestId(T.newGame));
      expect(await screen.findByTestId(T.setup)).toBeInTheDocument();
      expect(screen.queryByTestId(T.error)).toBeNull();
      expect(host.factory).toHaveBeenCalledTimes(1);
    });

    it("a failed lesson retries the same lesson", async () => {
      const lessonId = TUTORIAL_LESSONS[0]?.id;
      if (lessonId === undefined) throw new Error("the tutorial has a lesson");
      const lesson = TUTORIAL_LESSONS[0];
      if (lesson === undefined) throw new Error("the tutorial has a lesson");
      visit(`?lesson=${lessonId}`);
      const host = routeHost({ start: "failed", failure: "the engine refused the lesson" });
      renderRoute(host);
      await screen.findByTestId(T.error);

      fireEvent.click(screen.getByTestId(practiceTestid.retry));
      await waitFor(() => {
        expect(host.factory).toHaveBeenCalledTimes(2);
      });
      await waitFor(() => {
        expect(host.starts()).toHaveLength(2);
      });
      expect(host.starts()[1]).toEqual(host.starts()[0]);
      expect(host.starts()[1]).toMatchObject({ seed: lesson.seed, humanSeat: lesson.humanSeat, lesson: lessonId });
      expect(screen.queryByTestId(T.setup)).toBeNull();
    });
  });

  it("B33 a board action goes to the host as an act", async () => {
    visit("?seed=act1&difficulty=easy&deck=random&seat=p1");
    const host = routeHost();
    renderRoute(host);
    await screen.findByTestId("game");

    fireEvent.click(screen.getByTestId("end-turn"));
    await waitFor(() => {
      expect(host.requests).toContainEqual({ type: "act", action: { type: "endTurn" } });
    });
  });

  it("R1341 the player's emote menu offers the hand the game's seed deals their seat, as a match would", async () => {
    visit("?seed=hand1&difficulty=easy&deck=random&seat=p2");
    const host = routeHost();
    renderRoute(host);
    await screen.findByTestId("game");

    fireEvent.click(screen.getByTestId("hero-you"));
    const menu = await screen.findByTestId("emote-menu");
    const offered = Array.from(menu.querySelectorAll<HTMLElement>("[role=menuitem]")).map((item) => item.dataset.testid);
    expect(offered).toEqual(dealEmoteHand("hand1", "p2").map((emote) => `emote-${emote}`));
  });

  it("the board's Concede asks first: Keep playing sends nothing, and only the dialog's Concede concedes", async () => {
    visit("?seed=concede1&difficulty=easy&deck=random&seat=p1");
    const host = routeHost();
    renderRoute(host);
    await screen.findByTestId("game");
    const concedes = (): PracticeRequestBody[] =>
      host.requests.filter((body) => body.type === "act" && body.action.type === "concede");

    fireEvent.click(screen.getByTestId("concede"));
    expect(screen.getByTestId("concede-dialog")).toHaveAttribute("role", "alertdialog");
    fireEvent.click(screen.getByTestId("concede-cancel"));
    await settle({ ticks: 10 });
    expect(screen.queryByTestId("concede-dialog")).toBeNull();
    expect(concedes(), "Keep playing sent nothing").toEqual([]);
    expect(screen.queryByTestId(T.result)).toBeNull();

    concedeOnBoard();
    await screen.findByTestId(T.result);
    expect(concedes()).toEqual([{ type: "act", action: { type: "concede" } }]);
  });

  it("#2883 a practice game draws no Offer draw on the desktop bar, and Concede stays", async () => {
    visit("?seed=nodraw1&difficulty=easy&deck=random&seat=p1");
    renderRoute(routeHost());
    await screen.findByTestId("game");

    expect(screen.queryByTestId("offer-draw")).toBeNull();
    expect(screen.getByTestId("concede")).toBeInTheDocument();
  });

  it("#2883 on a phone, a practice game's ⋯ menu holds Concede and no Offer draw", async () => {
    onTestFinished(stubPhoneBar(true));
    visit("?seed=nodraw2&difficulty=easy&deck=random&seat=p1");
    renderRoute(routeHost());
    await screen.findByTestId("game");

    expect(screen.getByTestId("match-menu-panel").contains(screen.getByTestId("concede"))).toBe(true);
    expect(screen.queryByTestId("offer-draw")).toBeNull();
  });

  it("B33 R7329000 the turn plate shows the think indicator while the AI owes an action, and drops it once it does not", async () => {
    visit("?seed=think1&difficulty=easy&deck=random&seat=p1");
    const host = routeHost({ aiToAct: true, holdAiSteps: true });
    renderRoute(host);

    const indicator = await screen.findByTestId(T.thinking);
    expect(indicator).toHaveAttribute("role", "status");
    expect(indicator).toHaveTextContent("The AI is thinking…");
    // R7329000: the turn plate's last line, not a second box in the status row.
    expect(indicator.closest(".control-bar")).not.toBeNull();
    expect(indicator.closest(".turn-plate-note")?.parentElement).toHaveClass("turn-plate");
    expect(indicator.closest(".board-status")).toBeNull();
    expect(indicator.closest('[aria-hidden="true"]')).toBeNull();
    // #7906: the status row is kept, empty and unpainted, so a modifier chip arriving later moves nothing.
    expect(document.querySelector(".control-bar .board-status")).toHaveAttribute("data-empty", "true");
    expect(document.querySelector(".control-bar .board-status")?.childElementCount).toBe(0);
    // The practice table carries the flag that lights the AI hero's ring.
    const table = screen.getByTestId("game").closest(".practice-table");
    expect(table).not.toBeNull();
    expect(table).toHaveAttribute("data-thinking", "true");
    expect(table).toHaveAttribute("data-difficulty", "easy");
    expect(screen.queryByTestId("practice-hud")).toBeNull();

    await waitFor(() => {
      expect(host.requests).toContainEqual({ type: "aiStep" });
    });
    await act(async () => {
      host.releaseAiStep(false);
      await Promise.resolve();
    });
    await waitFor(() => {
      expect(screen.queryByTestId(T.thinking)).toBeNull();
    });
    expect(screen.getByTestId("game").closest(".practice-table")).toHaveAttribute("data-thinking", "false");
    // #7906: the note's line stays, empty, so its going moved nothing.
    expect(document.querySelector(".turn-plate-note")).toBeEmptyDOMElement();
  });

  it("the AI's next step waits while anything on the board carries data-animating", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    visit("?seed=gate1&difficulty=easy&deck=random&seat=p1");
    const host = routeHost({ aiToAct: true });
    // Let the mark arrive before a step that would otherwise be sent.
    const gap = 400;
    renderRoute(host, { pacing: { firstActionMs: gap, actionGapMs: gap, promptAnswerMs: gap } });
    await settle({ ticks: 10 });
    expect(screen.getByTestId("game")).toBeInTheDocument();

    // Runner in-flight marker (game/animations.ts).
    const board = screen.getByTestId("game");
    const busy = document.createElement("span");
    busy.setAttribute("data-animating", "summoned");
    board.appendChild(busy);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(gap + 1);
    });
    expect(host.requests.filter((body) => body.type === "aiStep"), "no step while the board animates").toEqual([]);

    busy.remove();
    await act(async () => {
      await vi.advanceTimersByTimeAsync(gap + 1);
    });
    expect(host.requests).toContainEqual({ type: "aiStep" });
  });

  it("the AI's next step waits while the board marks a voice line with data-speaking", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    visit("?seed=voice1&difficulty=easy&deck=random&seat=p1");
    const host = routeHost({ aiToAct: true });
    const gap = 40;
    renderRoute(host, { pacing: { firstActionMs: gap, actionGapMs: gap, promptAnswerMs: gap } });
    await settle({ ticks: 10 });
    expect(screen.getByTestId("game")).toBeInTheDocument();

    // The voice mark lives on the board's Game root (Game.tsx).
    const board = screen.getByTestId("game");
    board.setAttribute("data-speaking", "core-011-play");
    try {
      await act(async () => {
        await vi.advanceTimersByTimeAsync(gap + 1);
      });
      expect(host.requests.filter((body) => body.type === "aiStep"), "no step while a line plays").toEqual([]);
    } finally {
      board.removeAttribute("data-speaking");
    }
    await act(async () => {
      await vi.advanceTimersByTimeAsync(gap + 1);
    });
    expect(host.requests).toContainEqual({ type: "aiStep" });
  });

  it("a data-speaking mark outside the board does not hold the AI's next step", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    visit("?seed=voice6&difficulty=easy&deck=random&seat=p1");
    const host = routeHost({ aiToAct: true });
    const gap = 40;
    renderRoute(host, { pacing: { firstActionMs: gap, actionGapMs: gap, promptAnswerMs: gap } });
    await settle({ ticks: 10 });
    expect(screen.getByTestId("game")).toBeInTheDocument();

    // The voice hold watches the board only: a mark elsewhere on the page holds nothing back.
    document.body.setAttribute("data-speaking", "off-board");
    try {
      await act(async () => {
        await vi.advanceTimersByTimeAsync(gap + 1);
      });
      expect(host.requests, "the off-board mark holds nothing back").toContainEqual({ type: "aiStep" });
    } finally {
      document.body.removeAttribute("data-speaking");
    }
  });

  it("a voice mark nobody clears holds the AI for PRACTICE_VOICE_HOLD_MAX_MS and no longer", async () => {
    vi.useFakeTimers();
    try {
      visit("?seed=voice2&difficulty=easy&deck=random&seat=p1");
      const host = routeHost({ aiToAct: true, holdAiSteps: true });
      const gap = 40;
      renderRoute(host, { pacing: { firstActionMs: gap, actionGapMs: gap, promptAnswerMs: gap } });
      await settle({ ticks: 10 });
      // The hold watches the board, so the stuck mark stands on the board's Game root.
      screen.getByTestId("game").setAttribute("data-speaking", "stuck");
      // Let the board's observer see the mark before the clock moves: the sync advance below would
      // otherwise fire the AI's gap ahead of the observer's microtask.
      await settle({ ticks: 10 });
      const aiSteps = (): number => host.requests.filter((body) => body.type === "aiStep").length;

      await act(async () => {
        vi.advanceTimersByTime(PRACTICE_VOICE_HOLD_MAX_MS - 1);
        await Promise.resolve();
      });
      expect(aiSteps(), "held by the mark").toBe(0);
      await act(async () => {
        vi.advanceTimersByTime(1 + gap);
        await Promise.resolve();
      });
      expect(aiSteps(), "the cap ran out, so the AI plays on").toBe(1);
    } finally {
      vi.useRealTimers();
    }
  });

  it("the AI's next step waits while its last card is held up (data-showcase), and goes once it is down", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    visit("?seed=show1&difficulty=easy&deck=random&seat=p1");
    const host = routeHost({ aiToAct: true });
    const gap = 40;
    document.body.setAttribute("data-showcase", "played");
    renderRoute(host, { pacing: { firstActionMs: gap, actionGapMs: gap, promptAnswerMs: gap } });
    await settle({ ticks: 10 });
    expect(screen.getByTestId("game")).toBeInTheDocument();

    try {
      await act(async () => {
        await vi.advanceTimersByTimeAsync(gap + 1);
      });
      expect(host.requests.filter((body) => body.type === "aiStep"), "no step while the card is held up").toEqual([]);
    } finally {
      document.body.removeAttribute("data-showcase");
    }
    await act(async () => {
      await vi.advanceTimersByTimeAsync(gap + 1);
    });
    expect(host.requests).toContainEqual({ type: "aiStep" });
  });

  it("a showcase mark nobody clears holds the AI for PRACTICE_SHOWCASE_HOLD_MAX_MS and no longer", async () => {
    vi.useFakeTimers();
    try {
      visit("?seed=show2&difficulty=easy&deck=random&seat=p1");
      const host = routeHost({ aiToAct: true, holdAiSteps: true });
      const gap = 40;
      document.body.setAttribute("data-showcase", "stuck");
      renderRoute(host, { pacing: { firstActionMs: gap, actionGapMs: gap, promptAnswerMs: gap } });
      await settle({ ticks: 10 });
      const aiSteps = (): number => host.requests.filter((body) => body.type === "aiStep").length;

      await act(async () => {
        vi.advanceTimersByTime(PRACTICE_SHOWCASE_HOLD_MAX_MS - 1);
        await Promise.resolve();
      });
      expect(aiSteps(), "held by the mark").toBe(0);
      await act(async () => {
        vi.advanceTimersByTime(1 + gap);
        await Promise.resolve();
      });
      expect(aiSteps(), "the cap ran out, so the AI plays on").toBe(1);
    } finally {
      document.body.removeAttribute("data-showcase");
      vi.useRealTimers();
    }
  });

  it("a Set showcase look in hand (data-set-look) holds nothing, and the overlay (data-showcase) still holds the AI", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    try {
      // Transmogulate: a Spell offered Set showcase alone (versionLooks4's part-4 levels), in Core's look.
      expect(offeredOn(VERSION_SET_SHOWCASE_ID, "core-083")).toBe(true);
      expect(showcaseFamilyOf(CATALOG["core-083"]?.set ?? null)).toBe("core");
      writeCardLevel("core-083", VERSION_SET_SHOWCASE_ID);
      const def = CATALOG["core-083"];
      if (def === undefined) throw new Error("no core-083");
      const { container } = render(<CardFace face={faceModel({ defId: "core-083", def, radiant: false })} layout="full" worn />);
      const face = container.querySelector<HTMLElement>(".cf");
      if (face === null) throw new Error("no face for core-083");
      expect(face.getAttribute("data-set-look")).toBe("core");
      expect(face.getAttribute("data-showcase")).toBeNull();

      visit("?seed=setlook1&difficulty=easy&deck=random&seat=p1");
      const host = routeHost({ aiToAct: true, holdAiSteps: true });
      const gap = 40;
      renderRoute(host, { pacing: { firstActionMs: gap, actionGapMs: gap, promptAnswerMs: gap } });
      await settle({ ticks: 10 });
      expect(screen.getByTestId("game")).toBeInTheDocument();
      const aiSteps = (): number => host.requests.filter((body) => body.type === "aiStep").length;

      await act(async () => {
        await vi.advanceTimersByTimeAsync(gap + 1);
      });
      expect(aiSteps(), "a hand card's look holds nothing").toBe(1);

      // The overlay's mark still holds the AI until it drops.
      document.body.setAttribute("data-showcase", "played");
      await act(async () => {
        await Promise.resolve();
      });
      host.releaseAiStep(true);
      await act(async () => {
        await vi.advanceTimersByTimeAsync(gap + 1);
      });
      expect(aiSteps(), "no step while the card is held up").toBe(1);
      document.body.removeAttribute("data-showcase");
      await act(async () => {
        await vi.advanceTimersByTimeAsync(gap + 1);
      });
      expect(aiSteps(), "the AI plays on once the card is down").toBe(2);
    } finally {
      writeCardLevel("core-083", null);
      resetCosmeticsForTests();
      document.body.removeAttribute("data-showcase");
      vi.useRealTimers();
    }
  });

  it("?pace=fast (e2e) does not wait for the showcase", async () => {
    visit("?seed=show3&difficulty=easy&deck=random&seat=p1&pace=fast");
    const host = routeHost({ aiToAct: true });
    document.body.setAttribute("data-showcase", "played");
    renderRoute(host, { pacing: undefined });
    await screen.findByTestId("game");
    await waitFor(() => {
      expect(host.requests).toContainEqual({ type: "aiStep" });
    });
  });

  it("B33 practice-new-game asks first mid-game, and confirming leaves the game for setup", async () => {
    visit("?seed=again1&difficulty=easy&deck=random&seat=p1");
    const host = routeHost();
    renderRoute(host);
    await screen.findByTestId("game");

    // New game rides the control bar beside Concede on desktop (and the ⋯ menu on phones).
    expect(screen.getByTestId(T.newGame).closest(".control-bar")).not.toBeNull();
    expect(screen.getByTestId(T.menu).closest(".control-bar")).not.toBeNull();
    fireEvent.click(screen.getByTestId(T.newGame));
    const leave = await screen.findByTestId(T.leave);
    expect(leave).toHaveAttribute("role", "alertdialog");
    expect(screen.getByTestId(T.leaveStay)).toHaveFocus();
    expect(screen.getByTestId("game")).toBeInTheDocument();

    fireEvent.click(screen.getByTestId(T.leaveConfirm));
    expect(await screen.findByTestId(T.setup)).toBeInTheDocument();
    expect(screen.queryByTestId("game")).toBeNull();
    expect(screen.queryByTestId(T.hud)).toBeNull();
    expect(screen.queryByTestId(T.leave)).toBeNull();
  });

  it("B33 Keep playing, Escape or a click outside closes the question and the game carries on", async () => {
    visit("?seed=stay1&difficulty=easy&deck=random&seat=p1");
    const host = routeHost();
    renderRoute(host);
    await screen.findByTestId("game");

    fireEvent.click(screen.getByTestId(T.newGame));
    fireEvent.click(await screen.findByTestId(T.leaveStay));
    expect(screen.queryByTestId(T.leave)).toBeNull();

    fireEvent.click(screen.getByTestId(T.newGame));
    await screen.findByTestId(T.leave);
    fireEvent.keyDown(window, { key: "Escape" });
    await waitFor(() => {
      expect(screen.queryByTestId(T.leave)).toBeNull();
    });

    fireEvent.click(screen.getByTestId(T.newGame));
    const scrim = (await screen.findByTestId(T.leave)).parentElement;
    expect(scrim).not.toBeNull();
    fireEvent.click(scrim as HTMLElement);
    expect(screen.queryByTestId(T.leave)).toBeNull();

    expect(screen.getByTestId("game")).toBeInTheDocument();
    expect(screen.queryByTestId(T.setup)).toBeNull();
    expect(host.starts()).toHaveLength(1);
  });

  it("B33 once the game is over, practice-new-game goes straight back to setup", async () => {
    visit("?seed=over9&difficulty=easy&deck=random&seat=p1");
    const host = routeHost();
    renderRoute(host);
    await screen.findByTestId("game");
    concedeOnBoard();
    await screen.findByTestId(T.result);

    fireEvent.click(screen.getByTestId(T.newGame));
    expect(await screen.findByTestId(T.setup)).toBeInTheDocument();
    expect(screen.queryByTestId(T.leave)).toBeNull();
  });

  it("practice-menu asks first mid-game, and confirming leaves for the main menu, the Play hub's Solo group (#4742)", async () => {
    visit("?seed=menu1&difficulty=easy&deck=random&seat=p1");
    renderRoute(routeHost());
    await screen.findByTestId("game");

    fireEvent.click(screen.getByTestId(T.menu));
    const leave = await screen.findByTestId(T.leave);
    expect(leave).toHaveTextContent("main menu");
    expect(screen.getByTestId(T.leaveStay)).toHaveFocus();
    expect(window.location.pathname).toBe("/practice");

    fireEvent.click(screen.getByTestId(T.leaveConfirm));
    expect(window.location.pathname).toBe("/play");
    expect(window.location.hash).toBe("#solo");
  });

  it("once the game is over, practice-menu goes straight to the main menu, the Play hub's Solo group (#4742)", async () => {
    visit("?seed=menu2&difficulty=easy&deck=random&seat=p1");
    renderRoute(routeHost());
    await screen.findByTestId("game");
    concedeOnBoard();
    await screen.findByTestId(T.result);

    fireEvent.click(screen.getByTestId(T.menu));
    expect(screen.queryByTestId(T.leave)).toBeNull();
    expect(window.location.pathname).toBe("/play");
    expect(window.location.hash).toBe("#solo");
  });

  it("R668 a reload or a closed tab asks first while a lesson is on, and not for a free game (it is saved), at setup or once it is over", async () => {
    function unloadIsCanceled(): boolean {
      const event = new Event("beforeunload", { cancelable: true });
      window.dispatchEvent(event);
      return event.defaultPrevented;
    }

    renderRoute(routeHost());
    await settle({ ticks: 10 });
    expect(screen.getByTestId(T.setup)).toBeInTheDocument();
    expect(unloadIsCanceled(), "the setup screen").toBe(false);
    cleanup();

    visit("?seed=unload1&difficulty=easy&deck=random&seat=p1");
    renderRoute(routeHost());
    await screen.findByTestId("game");
    expect(unloadIsCanceled(), "a free game in progress comes back after a reload").toBe(false);
    cleanup();

    visit(`?lesson=${TUTORIAL_LESSONS[0]?.id ?? ""}`);
    renderRoute(routeHost());
    await screen.findByTestId("game");
    expect(unloadIsCanceled(), "a lesson in progress").toBe(true);

    concedeOnBoard();
    await waitFor(() => {
      expect(unloadIsCanceled(), "a finished lesson").toBe(false);
    });
    cleanup();
    expect(unloadIsCanceled(), "after the route unmounts").toBe(false);
  });
});

describe("R668 resuming a practice game after a reload", () => {
  const LEFT: PracticeStartConfig = { seed: "resume1", difficulty: "hard", humanSeat: "p2", deck: { kind: "random" } };

  function keep(config: PracticeStartConfig): void {
    window.localStorage.setItem(PRACTICE_RESUME_STORAGE_KEY, JSON.stringify(config));
  }

  it("R668 with no params that start a game, the game this device left is asked back as resume and shows", async () => {
    keep(LEFT);
    const host = routeHost();
    renderRoute(host);
    await screen.findByTestId("game");
    expect(screen.getByTestId("hero-opponent")).toHaveTextContent("AI · Hard");
    expect(host.requests.filter((body) => body.type === "resume")).toEqual([{ type: "resume", config: LEFT }]);
    expect(host.starts()).toEqual([]);
    expect(readPracticeResumeState()?.config ?? null, "still the game to come back to").toEqual(LEFT);
  });

  it("#7620 a resumed game that fails on its board starts again from its first turn on Try again", async () => {
    keep(LEFT);
    const host = routeHost({ act: "failed" });
    renderRoute(host);
    await screen.findByTestId("game");
    concedeOnBoard();
    await screen.findByTestId(T.error);
    fireEvent.click(screen.getByTestId(practiceTestid.retry));
    await screen.findByTestId("game");
    await waitFor(() => {
      expect(host.starts()).toHaveLength(1);
    });
    expect(host.starts()[0]).toMatchObject({ seed: "resume1", difficulty: "hard", humanSeat: "p2" });
    expect(host.requests.filter((body) => body.type === "resume")).toEqual([{ type: "resume", config: LEFT }]);
    expect(readPracticeResumeState()?.config.seed).toBe("resume1");
  });

  it("a resumed game that fails on its board is picked up again by a reload instead", async () => {
    keep(LEFT);
    const { unmount } = renderRoute(routeHost({ act: "failed" }));
    await screen.findByTestId("game");
    concedeOnBoard();
    await screen.findByTestId(T.error);
    unmount();
    const next = routeHost();
    renderRoute(next);
    await screen.findByTestId("game");
    expect(next.requests.filter((body) => body.type === "resume")).toEqual([{ type: "resume", config: LEFT }]);
    expect(next.starts()).toEqual([]);
  });

  it("R3976000 a resumed game wears the portraits it kept", async () => {
    const kept: PracticeStartConfig = { ...LEFT, portraits: { p1: "gary", p2: "shredder" } };
    keep(kept);
    const host = routeHost();
    renderRoute(host);
    await screen.findByTestId("game");
    expect(host.requests.filter((body) => body.type === "resume")).toEqual([{ type: "resume", config: kept }]);
    const heroPortraits = (): (string | null)[] =>
      (["hero-you", "hero-opponent"] as const).map((id) => screen.getByTestId(id).querySelector(".hero-portrait")?.getAttribute("data-portrait") ?? null);
    // The human sits at p2, so the viewer's hero is p2's.
    await waitFor(() => expect(heroPortraits()).toEqual(["shredder", "gary"]));
    expect(readPracticeResumeState()?.config ?? null, "kept with its portraits").toEqual(kept);
  });

  it("R668 a URL that starts a game wins over the one left, and replaces it", async () => {
    keep(LEFT);
    visit("?seed=url1&difficulty=easy&deck=random&seat=p1");
    const host = routeHost();
    renderRoute(host);
    await screen.findByTestId("game");
    expect(host.requests.some((body) => body.type === "resume")).toBe(false);
    expect(host.starts()).toHaveLength(1);
    expect(readPracticeResumeState()?.config ?? null).toEqual({
      seed: "url1",
      difficulty: "easy",
      humanSeat: "p1",
      deck: { kind: "random" },
      portraits: { p1: expect.any(String), p2: expect.any(String) },
    });
  });

  it("R668 a game the worker cannot bring back is forgotten, and the player lands on the setup", async () => {
    keep(LEFT);
    renderRoute(routeHost({ resume: "failed" }));
    expect(await screen.findByTestId(T.setup)).toBeInTheDocument();
    expect(screen.queryByTestId(T.error)).toBeNull();
    expect(readPracticeResumeState()?.config ?? null).toBeNull();
  });

  // docs/implicit-states.md K25
  it("R6915000 R7047000 a reload's pickup whose rewrite the device refuses plays on silently, and the next reload finds no game", async () => {
    keep(LEFT);
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("full");
    });
    const host = routeHost();
    renderRoute(host);
    await screen.findByTestId("game");
    expect(host.requests.filter((body) => body.type === "resume")).toEqual([{ type: "resume", config: LEFT }]);
    // The refused rewrite removed the record, and the pickup says nothing of it.
    expect(readPracticeResumeState()).toBeNull();
    expect(screen.queryByTestId(T.startUnkept)).toBeNull();
    cleanup();

    visit("");
    const next = routeHost();
    renderRoute(next);
    expect(await screen.findByTestId(T.setup)).toBeInTheDocument();
    expect(screen.queryByTestId(T.resumeBanner)).toBeNull();
    expect(next.requests.some((body) => body.type === "resume")).toBe(false);
  });

  it("R668 leaving the game through New game gives it up", async () => {
    keep(LEFT);
    renderRoute(routeHost());
    await screen.findByTestId("game");
    fireEvent.click(screen.getByTestId(T.newGame));
    fireEvent.click(await screen.findByTestId(T.leaveConfirm));
    expect(await screen.findByTestId(T.setup)).toBeInTheDocument();
    expect(readPracticeResumeState()?.config ?? null).toBeNull();
  });

  it("R668 leaving through Menu gives it up too, and a finished game is not kept", async () => {
    keep(LEFT);
    renderRoute(routeHost());
    await screen.findByTestId("game");
    fireEvent.click(screen.getByTestId(T.menu));
    fireEvent.click(await screen.findByTestId(T.leaveConfirm));
    expect(window.location.pathname).toBe("/play");
    expect(readPracticeResumeState()?.config ?? null).toBeNull();
    cleanup();

    visit("?seed=over658&difficulty=easy&deck=random&seat=p1");
    renderRoute(routeHost());
    await screen.findByTestId("game");
    expect(readPracticeResumeState()?.config ?? null).not.toBeNull();
    concedeOnBoard();
    await screen.findByTestId(T.result);
    expect(readPracticeResumeState()?.config ?? null).toBeNull();
  });
});

// R765: saving, leaving, and practice-menu banners.

describe("R765 leaving a practice game: Save and leave, or Leave without saving", () => {
  const KEPT: PracticeStartConfig = { seed: "kept1", difficulty: "medium", humanSeat: "p1", deck: { kind: "random" } };

  function keep(config: PracticeStartConfig, saved: boolean): void {
    window.localStorage.setItem(PRACTICE_RESUME_STORAGE_KEY, JSON.stringify(saved ? { ...config, saved: true } : config));
  }

  function resumes(host: RouteHost): PracticeStartConfig[] {
    return host.requests.flatMap((body) => (body.type === "resume" ? [body.config] : []));
  }

  async function askToLeave(control: "newGame" | "menu"): Promise<HTMLElement> {
    fireEvent.click(screen.getByTestId(T[control]));
    return screen.findByTestId(T.leave);
  }

  it("R765 a free game's question offers Keep playing, Save and leave and Leave without saving; a lesson's keeps Leave game", async () => {
    visit("?seed=save1&difficulty=easy&deck=random&seat=p1");
    renderRoute(routeHost());
    await screen.findByTestId("game");
    const leave = await askToLeave("newGame");
    expect(leave).toHaveAttribute("data-can-save", "true");
    expect(leave).toHaveTextContent("practice menu");
    expect(screen.getByTestId(T.leaveStay)).toHaveFocus();
    expect(screen.getByTestId(T.leaveSave)).toHaveTextContent("Save and leave");
    expect(screen.getByTestId(T.leaveConfirm)).toHaveTextContent("Leave without saving");
    // #3219: leaving without saving is the danger role, Keep playing the primary, Save the secondary.
    expect(screen.getByTestId(T.leaveConfirm)).toHaveClass("button-danger");
    expect(screen.getByTestId(T.leaveStay)).toHaveClass("button-primary");
    expect(screen.getByTestId(T.leaveSave)).toHaveClass("button-secondary");
    cleanup();

    visit(`?lesson=${TUTORIAL_LESSONS[0]?.id ?? ""}`);
    renderRoute(routeHost());
    await screen.findByTestId("game");
    fireEvent.click(screen.getByTestId(tutorialTestid.exit));
    const lessonLeave = await screen.findByTestId(T.leave);
    expect(lessonLeave).toHaveAttribute("data-can-save", "false");
    expect(screen.queryByTestId(T.leaveSave)).toBeNull();
    expect(screen.getByTestId(T.leaveConfirm)).toHaveTextContent("Leave");
    expect(screen.getByTestId(T.leaveConfirm)).toHaveClass("button-danger");
  });

  it("R765 Save and leave from New game keeps the game: the setup shows its banner, and so does the next visit, with no resume", async () => {
    visit("?seed=save2&difficulty=hard&deck=random&seat=p2");
    renderRoute(routeHost());
    await screen.findByTestId("game");
    await askToLeave("newGame");
    fireEvent.click(screen.getByTestId(T.leaveSave));

    expect(await screen.findByTestId(T.setup)).toBeInTheDocument();
    const banner = screen.getByTestId(T.resumeBanner);
    expect(banner).toHaveAttribute("data-difficulty", "hard");
    expect(banner).toHaveTextContent("Game in progress");
    expect(banner).toHaveTextContent("Hard");
    expect(banner).toHaveTextContent("Starting a new game ends it.");
    expect(screen.getByTestId(T.resume)).toHaveTextContent("Resume");
    const kept = { seed: "save2", difficulty: "hard", humanSeat: "p2", deck: { kind: "random" }, portraits: { p1: expect.any(String), p2: expect.any(String) } };
    expect(readPracticeResumeState()).toEqual({ config: kept, saved: true });
    cleanup();

    visit("");
    const next = routeHost();
    renderRoute(next);
    expect(await screen.findByTestId(T.setup)).toBeInTheDocument();
    expect(screen.getByTestId(T.resumeBanner)).toBeInTheDocument();
    expect(resumes(next)).toEqual([]);
    expect(next.starts()).toEqual([]);
  });

  it("R6915000 Save and leave with storage refusing the write says the game could not be kept, and Resume still works from memory", async () => {
    visit("?seed=unkept1&difficulty=hard&deck=random&seat=p2");
    renderRoute(routeHost());
    await screen.findByTestId("game");
    // The running game's autosave landed before storage started refusing.
    expect(readPracticeResumeState()?.saved).toBe(false);
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("full");
    });
    await askToLeave("newGame");
    fireEvent.click(screen.getByTestId(T.leaveSave));

    expect(await screen.findByTestId(T.setup)).toBeInTheDocument();
    expect(screen.getByTestId(T.resumeBanner)).toBeInTheDocument();
    const unkept = screen.getByTestId(T.resumeUnkept);
    expect(unkept).toHaveAttribute("role", "status");
    expect(unkept).toHaveTextContent("couldn't keep");
    expect(readPracticeResumeState()).toBeNull();

    fireEvent.click(screen.getByTestId(T.resume));
    await screen.findByTestId("game");
    cleanup();

    // A reload finds nothing: no banner and no notice, as the notice said.
    visit("");
    renderRoute(routeHost());
    expect(await screen.findByTestId(T.setup)).toBeInTheDocument();
    expect(screen.queryByTestId(T.resumeBanner)).toBeNull();
    expect(screen.queryByTestId(T.resumeUnkept)).toBeNull();
  });

  it("R7047000 starting a game with refusing storage says the game is not kept, while it plays on", async () => {
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("full");
    });
    visit("?seed=unkept7&difficulty=hard&deck=random&seat=p2");
    renderRoute(routeHost());
    await screen.findByTestId("game");

    const unkept = await screen.findByTestId(T.startUnkept);
    expect(unkept).toHaveAttribute("role", "status");
    expect(unkept).toHaveTextContent("couldn't keep this game");
    expect(readPracticeResumeState()).toBeNull();
    cleanup();

    // A reload finds nothing, as the notice said, and says nothing of it.
    visit("");
    renderRoute(routeHost());
    expect(await screen.findByTestId(T.setup)).toBeInTheDocument();
    expect(screen.queryByTestId(T.resumeBanner)).toBeNull();
    expect(screen.queryByTestId(T.startUnkept)).toBeNull();
  });

  it("R7047000 a start the device refused, then a Save and leave that lands, clears the start notice on in-page Resume", async () => {
    const refuse = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("full");
    });
    visit("?seed=unkept8&difficulty=hard&deck=random&seat=p2");
    renderRoute(routeHost());
    await screen.findByTestId("game");
    await screen.findByTestId(T.startUnkept);
    refuse.mockRestore();

    await askToLeave("newGame");
    fireEvent.click(screen.getByTestId(T.leaveSave));
    expect(await screen.findByTestId(T.setup)).toBeInTheDocument();
    expect(readPracticeResumeState()?.saved).toBe(true);

    fireEvent.click(screen.getByTestId(T.resume));
    await screen.findByTestId("game");
    expect(screen.queryByTestId(T.startUnkept)).toBeNull();
  });

  it("R7047000 a start that landed, then a Save and leave the device refuses, raises the start notice on in-page Resume", async () => {
    visit("?seed=unkept9&difficulty=hard&deck=random&seat=p2");
    renderRoute(routeHost());
    await screen.findByTestId("game");
    expect(screen.queryByTestId(T.startUnkept)).toBeNull();
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("full");
    });

    await askToLeave("newGame");
    fireEvent.click(screen.getByTestId(T.leaveSave));
    expect(await screen.findByTestId(T.resumeUnkept)).toBeInTheDocument();
    expect(readPracticeResumeState()).toBeNull();

    fireEvent.click(screen.getByTestId(T.resume));
    await screen.findByTestId("game");
    expect(await screen.findByTestId(T.startUnkept)).toBeInTheDocument();
  });

  it("R7047000 an in-page Resume whose write lands clears the notice a refused Save and leave raised", async () => {
    visit("?seed=unkept10&difficulty=hard&deck=random&seat=p2");
    renderRoute(routeHost());
    await screen.findByTestId("game");
    const refuse = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("full");
    });
    await askToLeave("newGame");
    fireEvent.click(screen.getByTestId(T.leaveSave));
    expect(await screen.findByTestId(T.resumeUnkept)).toBeInTheDocument();
    refuse.mockRestore();

    fireEvent.click(screen.getByTestId(T.resume));
    await screen.findByTestId("game");
    // The device holds the game again, so a reload picks it up.
    expect(readPracticeResumeState()?.saved).toBe(false);
    await waitFor(() => expect(screen.queryByTestId(T.startUnkept)).toBeNull());
  });

  it("R7047000 a game that was kept raises no start notice", async () => {
    visit("?seed=kept7&difficulty=easy&deck=random&seat=p1");
    renderRoute(routeHost());
    await screen.findByTestId("game");
    expect(screen.queryByTestId(T.startUnkept)).toBeNull();
    expect(readPracticeResumeState()?.saved).toBe(false);
  });

  it("R6915000 Save and leave with storage available shows no notice", async () => {
    visit("?seed=kept2&difficulty=easy&deck=random&seat=p1");
    renderRoute(routeHost());
    await screen.findByTestId("game");
    await askToLeave("newGame");
    fireEvent.click(screen.getByTestId(T.leaveSave));

    expect(await screen.findByTestId(T.setup)).toBeInTheDocument();
    expect(screen.getByTestId(T.resumeBanner)).toBeInTheDocument();
    expect(screen.queryByTestId(T.resumeUnkept)).toBeNull();
    expect(readPracticeResumeState()?.saved).toBe(true);
  });

  it("R6915000 a game never saved shows no notice, even with storage failing", async () => {
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("full");
    });
    // Leave without saving: nothing was asked to be kept.
    visit("?seed=drop2&difficulty=easy&deck=random&seat=p1");
    renderRoute(routeHost());
    await screen.findByTestId("game");
    await askToLeave("newGame");
    fireEvent.click(screen.getByTestId(T.leaveConfirm));

    expect(await screen.findByTestId(T.setup)).toBeInTheDocument();
    expect(screen.queryByTestId(T.resumeBanner)).toBeNull();
    expect(screen.queryByTestId(T.resumeUnkept)).toBeNull();
    cleanup();

    // A lesson is never kept, so exiting one never warns either.
    visit(`?lesson=${TUTORIAL_LESSONS[0]?.id ?? ""}`);
    renderRoute(routeHost());
    await screen.findByTestId("game");
    fireEvent.click(screen.getByTestId(tutorialTestid.exit));
    fireEvent.click(await screen.findByTestId(T.leaveConfirm));
    expect(await screen.findByTestId(tutorialTestid.path)).toBeInTheDocument();
    expect(screen.queryByTestId(T.resumeUnkept)).toBeNull();
  });

  it("R6915000 Save and leave for the menu with a failed write stays on the setup with the notice", async () => {
    visit("?seed=unkept3&difficulty=easy&deck=random&seat=p1");
    renderRoute(routeHost());
    await screen.findByTestId("game");
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("full");
    });
    const leave = await askToLeave("menu");
    expect(leave).toHaveTextContent("main menu");
    fireEvent.click(screen.getByTestId(T.leaveSave));

    expect(await screen.findByTestId(T.setup)).toBeInTheDocument();
    expect(window.location.pathname).toBe("/practice");
    expect(screen.getByTestId(T.resumeBanner)).toBeInTheDocument();
    expect(screen.getByTestId(T.resumeUnkept)).toHaveTextContent("couldn't keep");
  });

  it("R6915000 Back from loading a resume with a failed write says so", async () => {
    keep(KEPT, false);
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("full");
    });
    const hold: RouteHost = routeHost();
    // A pending resume can return to setup.
    hold.factory.mockImplementation(() => ({
      request: (body) =>
        body.type === "resume" ? new Promise<PracticeResponse>(() => {}) : routeHost().factory().request(body),
      dispose: () => undefined,
    }));
    renderRoute(hold);
    await screen.findByTestId(T.loading);
    fireEvent.click(screen.getByTestId("nav-back"));

    expect(await screen.findByTestId(T.setup)).toBeInTheDocument();
    expect(screen.getByTestId(T.resumeBanner)).toBeInTheDocument();
    expect(screen.getByTestId(T.resumeUnkept)).toHaveTextContent("couldn't keep");
    expect(readPracticeResumeState()).toBeNull();
  });

  it("R765 Resume picks the saved game up as a resume, and a reload after that picks it up at once (R668)", async () => {
    keep(KEPT, true);
    const host = routeHost();
    renderRoute(host);
    await screen.findByTestId(T.setup);
    fireEvent.click(screen.getByTestId(T.resume));

    await screen.findByTestId("game");
    expect(screen.getByTestId("hero-opponent")).toHaveTextContent("AI · Medium");
    expect(resumes(host)).toEqual([KEPT]);
    expect(host.starts()).toEqual([]);
    expect(readPracticeResumeState()).toEqual({ config: KEPT, saved: false });
    cleanup();

    const reload = routeHost();
    renderRoute(reload);
    await screen.findByTestId("game");
    expect(resumes(reload)).toEqual([KEPT]);
    expect(screen.queryByTestId(T.resumeBanner)).toBeNull();
  });

  it("R765 Leave without saving gives the game up: no banner now, and none on the next visit", async () => {
    visit("?seed=drop1&difficulty=easy&deck=random&seat=p1");
    renderRoute(routeHost());
    await screen.findByTestId("game");
    await askToLeave("newGame");
    fireEvent.click(screen.getByTestId(T.leaveConfirm));

    expect(await screen.findByTestId(T.setup)).toBeInTheDocument();
    expect(screen.queryByTestId(T.resumeBanner)).toBeNull();
    expect(readPracticeResumeState()).toBeNull();
    cleanup();

    visit("");
    const next = routeHost();
    renderRoute(next);
    expect(await screen.findByTestId(T.setup)).toBeInTheDocument();
    expect(screen.queryByTestId(T.resumeBanner)).toBeNull();
    expect(resumes(next)).toEqual([]);
  });

  it("R765 Save and leave from Menu goes to the main menu, and /practice then shows the banner", async () => {
    visit("?seed=save3&difficulty=easy&deck=random&seat=p1");
    renderRoute(routeHost());
    await screen.findByTestId("game");
    const leave = await askToLeave("menu");
    expect(leave).toHaveTextContent("main menu");
    fireEvent.click(screen.getByTestId(T.leaveSave));
    expect(window.location.pathname).toBe("/play");
    expect(window.location.hash).toBe("#solo");
    expect(readPracticeResumeState()?.saved).toBe(true);
    cleanup();

    visit("");
    renderRoute(routeHost());
    expect(await screen.findByTestId(T.resumeBanner)).toBeInTheDocument();
    expect(screen.getByTestId(T.setup)).toBeInTheDocument();
  });

  it("R765 starting a new game from the setup ends the saved one, and the banner is gone", async () => {
    keep(KEPT, true);
    const host = routeHost();
    renderRoute(host);
    await screen.findByTestId(T.resumeBanner);
    fireEvent.click(screen.getByTestId(T.start));

    await screen.findByTestId("game");
    expect(resumes(host)).toEqual([]);
    expect(host.starts()).toHaveLength(1);
    const started = host.starts()[0];
    expect(started?.seed).not.toBe(KEPT.seed);
    expect(readPracticeResumeState()).toEqual({
      config: { seed: started?.seed, difficulty: started?.difficulty, humanSeat: started?.humanSeat, deck: started?.deck, portraits: started?.portraits },
      saved: false,
    });

    await askToLeave("newGame");
    fireEvent.click(screen.getByTestId(T.leaveConfirm));
    expect(await screen.findByTestId(T.setup)).toBeInTheDocument();
    expect(screen.queryByTestId(T.resumeBanner)).toBeNull();
  });

  it("R765 R8375000 starting a tutorial lesson from the path ends the saved game too", async () => {
    keep(KEPT, true);
    visit("", "/tutorial");
    renderRoute(routeHost());
    await screen.findByTestId(T.resumeBanner);
    const first = TUTORIAL_LESSONS[0]?.id ?? "";
    fireEvent.click(screen.getByTestId(tutorialTestid.lessonStart(first)));
    await screen.findByTestId("game");
    expect(readPracticeResumeState()).toBeNull();
  });

  // #8441 (docs/implicit-states.md, K27): the tutorial's page reads a free game left unsaved as saved, for
  // the page only, so it is offered on the banner rather than picked up, and /practice still picks it up.
  it("R8375000 a free game left unsaved is offered on the tutorial page's banner, not picked up, and /practice still picks it up", async () => {
    keep(KEPT, false);
    visit("", "/tutorial");
    const tutorial = routeHost();
    renderRoute(tutorial);
    await screen.findByTestId(T.resumeBanner);
    await settle({ ticks: 10 });
    expect(resumes(tutorial)).toEqual([]);
    expect(tutorial.starts()).toEqual([]);
    expect(screen.queryByTestId("game")).toBeNull();
    expect(readPracticeResumeState(), "the page's saved mark is never written").toEqual({ config: KEPT, saved: false });
    cleanup();

    visit("", "/practice");
    const practice = routeHost();
    renderRoute(practice);
    await screen.findByTestId("game");
    expect(resumes(practice)).toEqual([KEPT]);
  });

  it("R10376000 a kept game of another mode is offered on the page's banner, not picked up, and its own page picks it up", async () => {
    const jlards: PracticeStartConfig = { ...KEPT, deck: { kind: "jlards" } };
    for (const [kept, other, own] of [
      [jlards, "practice", "jlards"],
      [KEPT, "jlards", "practice"],
    ] as const) {
      keep(kept, false);
      visit("", other === "jlards" ? "/jlards/practice" : "/practice");
      const away = routeHost();
      renderRoute(away, { page: other });
      await screen.findByTestId(T.resumeBanner);
      await settle({ ticks: 10 });
      expect(resumes(away)).toEqual([]);
      expect(screen.queryByTestId("game")).toBeNull();
      expect(readPracticeResumeState()).toEqual({ config: kept, saved: false });
      cleanup();

      visit("", own === "jlards" ? "/jlards/practice" : "/practice");
      const home = routeHost();
      renderRoute(home, { page: own });
      await screen.findByTestId("game");
      expect(resumes(home)).toEqual([kept]);
      cleanup();
    }
  });

  it("R765 a Resume the worker cannot fold says so on the setup, and the banner is gone", async () => {
    keep(KEPT, true);
    renderRoute(routeHost({ resume: "failed" }));
    await screen.findByTestId(T.resumeBanner);
    fireEvent.click(screen.getByTestId(T.resume));

    const lost = await screen.findByTestId(T.resumeLost);
    expect(lost).toHaveAttribute("role", "status");
    expect(screen.getByTestId(T.setup)).toBeInTheDocument();
    expect(screen.queryByTestId(T.resumeBanner)).toBeNull();
    expect(screen.queryByTestId(T.error)).toBeNull();
    expect(readPracticeResumeState()).toBeNull();
  });

  it("R765 Back while a resume is still folding keeps the game, saved for the banner; Back from a new game's deal gives it up", async () => {
    keep(KEPT, false);
    const hold: RouteHost = routeHost();
    // A pending resume can return to setup.
    hold.factory.mockImplementation(() => ({
      request: (body) =>
        body.type === "resume" ? new Promise<PracticeResponse>(() => {}) : routeHost().factory().request(body),
      dispose: () => undefined,
    }));
    renderRoute(hold);
    await screen.findByTestId(T.loading);
    fireEvent.click(screen.getByTestId("nav-back"));

    expect(await screen.findByTestId(T.setup)).toBeInTheDocument();
    expect(screen.getByTestId(T.resumeBanner)).toBeInTheDocument();
    expect(readPracticeResumeState()).toEqual({ config: KEPT, saved: true });
    cleanup();

    visit("?seed=hold2&difficulty=easy&deck=random&seat=p1");
    renderRoute(routeHost({ start: "hold" }));
    await screen.findByTestId(T.loading);
    fireEvent.click(screen.getByTestId("nav-back"));
    expect(await screen.findByTestId(T.setup)).toBeInTheDocument();
    expect(screen.queryByTestId(T.resumeBanner)).toBeNull();
  });

  it("R765 a reload in the middle of a game, never left through the menu, still picks it up at once (R668)", async () => {
    keep(KEPT, false);
    const host = routeHost();
    renderRoute(host);
    await screen.findByTestId("game");
    expect(resumes(host)).toEqual([KEPT]);
    expect(screen.queryByTestId(T.setup)).toBeNull();
  });
});

describe("R8807000 a pickup that failed without refusing the game keeps it", () => {
  const LEFT: PracticeStartConfig = { seed: "unopened1", difficulty: "medium", humanSeat: "p1", deck: { kind: "random" } };

  function keep(): void {
    window.localStorage.setItem(PRACTICE_RESUME_STORAGE_KEY, JSON.stringify(LEFT));
  }

  it("R8807000 a reload's pickup that fails unrefused keeps the game as saved, with the banner and the notice", async () => {
    keep();
    const host = routeHost({ resume: "unopened" });
    renderRoute(host);
    const notice = await screen.findByTestId(T.resumeUnopened);
    expect(notice).toHaveAttribute("role", "status");
    expect(notice).toHaveTextContent("couldn't be opened just now. Try Resume again.");
    expect(screen.getByTestId(T.setup)).toBeInTheDocument();
    expect(screen.getByTestId(T.resumeBanner)).toHaveAttribute("data-difficulty", "medium");
    expect(screen.queryByTestId(T.resumeLost)).toBeNull();
    expect(screen.queryByTestId(T.resumeUnkept)).toBeNull();
    expect(screen.queryByTestId(T.error)).toBeNull();
    expect(readPracticeResumeState()).toEqual({ config: LEFT, saved: true });
    cleanup();

    // The next visit offers it without picking it up, and a Resume that fails again keeps it again.
    visit("");
    const next = routeHost({ resume: "unopened" });
    renderRoute(next);
    expect(await screen.findByTestId(T.resumeBanner)).toBeInTheDocument();
    await settle({ ticks: 10 });
    expect(next.requests.some((body) => body.type === "resume")).toBe(false);
    expect(screen.queryByTestId(T.resumeUnopened)).toBeNull();
    fireEvent.click(screen.getByTestId(T.resume));
    expect(await screen.findByTestId(T.resumeUnopened)).toBeInTheDocument();
    expect(screen.getByTestId(T.resumeBanner)).toBeInTheDocument();
    expect(screen.queryByTestId(T.resumeLost)).toBeNull();
    expect(readPracticeResumeState()).toEqual({ config: LEFT, saved: true });

    fireEvent.click(screen.getByTestId(T.start));
    await screen.findByTestId("game");
    fireEvent.click(screen.getByTestId(T.newGame));
    fireEvent.click(await screen.findByTestId(T.leaveConfirm));
    await screen.findByTestId(T.setup);
    expect(screen.queryByTestId(T.resumeBanner)).toBeNull();
    expect(screen.queryByTestId(T.resumeUnopened)).toBeNull();
  });

  it("R8807000 R6915000 a pickup that fails unrefused on a full device says both, and a reload finds nothing", async () => {
    keep();
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("full");
    });
    renderRoute(routeHost({ resume: "unopened" }));
    expect(await screen.findByTestId(T.resumeUnopened)).toBeInTheDocument();
    expect(screen.getByTestId(T.resumeBanner)).toBeInTheDocument();
    expect(screen.getByTestId(T.resumeUnkept)).toBeInTheDocument();
    expect(readPracticeResumeState()).toBeNull();
  });

  it("R8807000 a refused reload shows neither the banner nor the notice", async () => {
    keep();
    renderRoute(routeHost({ resume: "failed" }));
    await screen.findByTestId(T.setup);
    expect(screen.queryByTestId(T.resumeBanner)).toBeNull();
    expect(screen.queryByTestId(T.resumeUnopened)).toBeNull();
    expect(screen.queryByTestId(T.resumeLost)).toBeNull();
    expect(readPracticeResumeState()).toBeNull();
  });
});

describe("R765 the practice menu offers the way back into a live online game", () => {
  function inGame(
    currentMatchId: string | null,
    currentSeriesId: string | null = null,
    currentDuosMatchId: string | null = null,
  ): Account {
    const base = readyAccount("active");
    if (base.kind !== "ready") throw new Error("readyAccount is ready");
    return { ...base, me: { ...base.me, currentMatchId, currentSeriesId, currentDuosMatchId } };
  }

  it("R765 an account in a match sees the live banner atop the menu, and Rejoin links the board", async () => {
    renderRoute(routeHost(), { account: inGame("m-5"), loadDecks: vi.fn(() => Promise.resolve(decksResponse(null))) });
    const banner = await screen.findByTestId(T.liveBanner);
    expect(banner).toHaveAttribute("data-kind", "match");
    expect(screen.getByTestId(T.rejoin)).toHaveAttribute("href", "/match/m-5");
    expect(screen.getByTestId(T.setup)).toBeInTheDocument();
  });

  it("R1566000 an account in a live co-op game sees the live banner, and Rejoin links /duos/<id>", async () => {
    renderRoute(routeHost(), {
      account: inGame(null, null, "d-5"),
      loadDecks: vi.fn(() => Promise.resolve(decksResponse(null))),
    });
    const banner = await screen.findByTestId(T.liveBanner);
    expect(banner).toHaveAttribute("data-kind", "duos");
    expect(screen.getByTestId(T.rejoin)).toHaveAttribute("href", "/duos/d-5");
  });

  it("R765 between the games of a series it rejoins the series screen; with no game there is no banner", async () => {
    renderRoute(routeHost(), { account: inGame(null, "s-5"), loadDecks: vi.fn(() => Promise.resolve(decksResponse(null))) });
    expect(await screen.findByTestId(T.rejoin)).toHaveAttribute("href", "/series/s-5");
    cleanup();

    renderRoute(routeHost(), { account: inGame(null), loadDecks: vi.fn(() => Promise.resolve(decksResponse(null))) });
    await screen.findByTestId(T.setup);
    expect(screen.queryByTestId(T.liveBanner)).toBeNull();
  });

  it("R765 R7326001 inside the menus' shell the setup draws no live game banner: the shell's status row shows it", async () => {
    const inShell = ({ children }: { children: ReactNode }): ReactElement => (
      <MenuShellContext.Provider value={{ status: null }}>{children}</MenuShellContext.Provider>
    );
    // The same account off the shell sees the banner (above); inside it the setup reads no live game.
    renderRoute(routeHost(), { account: inGame("m-7"), loadDecks: vi.fn(() => Promise.resolve(decksResponse(null))) }, inShell);
    await screen.findByTestId(T.setup);
    await settle({ ticks: 10 });
    expect(screen.queryByTestId(T.liveBanner)).toBeNull();
    expect(screen.queryByTestId(T.rejoin)).toBeNull();
  });

  it("R765 both banners show at once: the saved practice game first, then the live one", async () => {
    window.localStorage.setItem(
      PRACTICE_RESUME_STORAGE_KEY,
      JSON.stringify({ seed: "both1", difficulty: "easy", humanSeat: "p1", deck: { kind: "random" }, saved: true }),
    );
    renderRoute(routeHost(), { account: inGame("m-6"), loadDecks: vi.fn(() => Promise.resolve(decksResponse(null))) });
    const live = await screen.findByTestId(T.liveBanner);
    const saved = screen.getByTestId(T.resumeBanner);
    expect(saved.compareDocumentPosition(live) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });
});

describe("R7326001 practice's setup in the menus' shell", () => {
  it("R7326001 Start game stands in the dock under the scrolling region, still the form's submit, and the game's board takes the navigation away", async () => {
    const host = routeHost();
    const inShell = ({ children }: { children: ReactNode }): ReactElement => (
      <MenuShell path={paths.practice}>{children}</MenuShell>
    );
    renderRoute(host, {}, inShell);
    await settle({ ticks: 10 });

    expect(screen.getByTestId(menuShellTestid.nav)).toBeInTheDocument();
    // Practice is no destination of the navigation: its page header keeps Back, to Play.
    expect(screen.getByTestId(navTestid.header)).toContainElement(screen.getByTestId(navTestid.back));
    const start = screen.getByTestId(T.start) as HTMLButtonElement;
    const dock = must(start.closest(".practice-dock"), "the Start dock");
    expect(start.closest(".one-screen__body")).toBeNull();
    // The dock follows the scrolling region, so nothing scrolls under it.
    expect(dock.previousElementSibling).toHaveClass("one-screen__body");
    expect(start.form).toBe(screen.getByTestId(T.setup));

    fireEvent.click(screen.getByTestId(T.medium));
    fireEvent.click(start);
    await screen.findByTestId("game");
    expect(host.starts()).toHaveLength(1);
    expect(host.starts()[0]?.difficulty).toBe("medium");
    await waitFor(() => {
      expect(screen.queryByTestId(menuShellTestid.nav)).toBeNull();
    });
    expect(screen.getByTestId(menuShellTestid.root)).toHaveAttribute("data-board");
  });
});

// Game end.

describe("the result dialog", () => {
  async function concede(search: string): Promise<RouteHost> {
    visit(search);
    const host = routeHost();
    renderRoute(host);
    await screen.findByTestId("game");
    expect(screen.queryByTestId(T.result)).toBeNull();
    expect(screen.queryByTestId(T.outcome)).toBeNull();
    concedeOnBoard();
    await screen.findByTestId(T.result);
    return host;
  }

  it("a finished game opens the dialog with the viewer's outcome and why, and the chip shows it too", async () => {
    await concede("?seed=over1&difficulty=medium&deck=random&seat=p2");

    const dialog = screen.getByTestId(T.result);
    expect(dialog).toHaveAttribute("role", "dialog");
    expect(dialog).toHaveAttribute("data-outcome", "loss");
    expect(dialog).toHaveTextContent("Defeat");
    expect(dialog).toHaveTextContent("You conceded.");
    expect(dialog).toHaveTextContent("Medium");
    expect(screen.getByTestId(T.playAgain)).toHaveFocus();
    // The board's own result chip carries the one outcome control: the Result button that
    // reopens the dialog. The chip's word stays the board's ("Loss", not "Defeat").
    expect(screen.getByTestId(T.outcome)).toHaveTextContent("Result");
    // Game's overlay remains for its other consumers.
    expect(screen.getByTestId("result-overlay")).toHaveTextContent("Loss");
  });

  it("Play again starts the same difficulty and deck with a fresh seed, and closes the dialog", async () => {
    const host = await concede("?difficulty=hard&deck=preset:humans&seat=p1");

    fireEvent.click(screen.getByTestId(T.playAgain));
    await waitFor(() => {
      expect(host.starts()).toHaveLength(2);
    });
    const [first, second] = host.starts();
    expect(second).toMatchObject({ difficulty: "hard", deck: { kind: "preset", id: "humans" }, humanSeat: "p1" });
    expect(second?.seed).not.toBe(first?.seed);
    await waitFor(() => {
      expect(screen.queryByTestId(T.result)).toBeNull();
    });
    expect(screen.getByTestId("hero-opponent")).toHaveTextContent("AI · Hard");
  });

  it("View the board closes the dialog, Escape does too, and the chip's outcome reopens it", async () => {
    await concede("?seed=over3&difficulty=easy&deck=random&seat=p1");

    fireEvent.click(screen.getByTestId(T.viewBoard));
    expect(screen.queryByTestId(T.result)).toBeNull();
    expect(screen.getByTestId("game")).toBeInTheDocument();

    fireEvent.click(screen.getByTestId(T.outcome));
    expect(screen.getByTestId(T.result)).toBeInTheDocument();

    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByTestId(T.result)).toBeNull();
  });

  it("R4742000 Main menu in the result dialog leaves at once for the Play hub's Solo group, as the board's Menu does, and gives the game up", async () => {
    await concede("?seed=over4742&difficulty=easy&deck=random&seat=p1");

    expect(screen.getByTestId(T.playAgain)).toHaveFocus();
    fireEvent.click(screen.getByTestId(T.mainMenu));
    expect(screen.queryByTestId(T.leave)).toBeNull();
    expect(window.location.pathname).toBe("/play");
    expect(window.location.hash).toBe("#solo");
    expect(readPracticeResumeState()?.config ?? null).toBeNull();
  });

  it("Change setup returns to the setup screen", async () => {
    await concede("?seed=over4&difficulty=easy&deck=random&seat=p1");

    fireEvent.click(screen.getByTestId(T.changeSetup));
    expect(await screen.findByTestId(T.setup)).toBeInTheDocument();
    expect(screen.queryByTestId(T.result)).toBeNull();
    expect(screen.queryByTestId(T.hud)).toBeNull();
  });
});

describe("R1303000 earning: an active account's free game on a server seed, claimed at its end", () => {
  const ISSUED: PracticeSeedIssued = { seed: "server-seed-1", lastBoard: [{ defId: "core-001", radiant: false }], expiresAt: 1 };

  type FakeEarning = {
    api: PracticeEarningApi;
    requestSeed: Mock<PracticeEarningApi["requestSeed"]>;
    claim: Mock<PracticeEarningApi["claim"]>;
    release: Mock<PracticeEarningApi["release"]>;
  };

  function fakeEarning(
    answers: {
      claim?: () => Promise<PracticeClaimAnswer>;
      seed?: () => Promise<PracticeSeedIssued>;
      release?: () => Promise<PracticeSeedReleased>;
    } = {},
  ): FakeEarning {
    let issued = 0;
    const requestSeed = vi.fn<PracticeEarningApi["requestSeed"]>(() => {
      issued += 1;
      return answers.seed?.() ?? Promise.resolve({ ...ISSUED, seed: `server-seed-${String(issued)}` });
    });
    const claim = vi.fn<PracticeEarningApi["claim"]>(() => answers.claim?.() ?? Promise.resolve({ paid: true, jlore: 5, xp: 7, jloreCapped: false, tracks: [], quests: [] }));
    const release = vi.fn<PracticeEarningApi["release"]>(() => answers.release?.() ?? Promise.resolve({ released: true as const }));
    return { api: { requestSeed, claim, release }, requestSeed, claim, release };
  }

  function renderEarning(host: RouteHost, earning: FakeEarning, account: Account = readyAccount("active")): void {
    renderRoute(host, {
      account,
      loadDecks: vi.fn(() => Promise.resolve(decksResponse(null))),
      practiceEarning: earning.api,
    });
  }

  function practiceFetches(): unknown[] {
    return (fetchSpy.mock.calls as unknown[][]).filter((call) => String(call[0]).includes("/api/practice/"));
  }

  async function startFromSetup(): Promise<void> {
    await settle({ ticks: 10 });
    fireEvent.change(screen.getByTestId(T.deck), { target: { value: "random" } });
    fireEvent.click(screen.getByTestId(T.start));
    await screen.findByTestId("game");
  }

  it("R1303000 Start asks for a seed, the game plays on it with the server's last board, and its end is claimed and shown", async () => {
    const host = routeHost();
    const earning = fakeEarning();
    renderEarning(host, earning);
    await startFromSetup();

    expect(earning.requestSeed).toHaveBeenCalledTimes(1);
    const [token, request] = earning.requestSeed.mock.calls[0] ?? [];
    expect(token).toBe("tok-1");
    expect(request).toEqual({
      difficulty: "easy",
      humanSeat: host.starts()[0]?.humanSeat,
      deck: { kind: "random", lean: null },
      catalog: CATALOG_VERSION,
    });
    // R1303003: the board the server kept, not the device's.
    expect(host.starts()).toHaveLength(1);
    expect(host.starts()[0]).toMatchObject({ seed: "server-seed-1", earning: true, lastBoard: ISSUED.lastBoard });
    expect(earning.claim).not.toHaveBeenCalled();

    concedeOnBoard();
    await screen.findByTestId(T.result);
    await waitFor(() => {
      expect(screen.getByTestId(practiceTestid.resultEarning)).toHaveAttribute("data-earning", "paid");
    });
    expect(earning.claim).toHaveBeenCalledTimes(1);
    expect(earning.claim).toHaveBeenCalledWith("tok-1", { seed: "server-seed-1", result: "loss", log: [] });
    expect(screen.getByTestId(practiceTestid.resultEarning)).toHaveTextContent("+5 Jlore, +7 XP");
    expect(practiceFetches(), "every call went through the injected API").toEqual([]);
  });

  it("R1483000 shows a capped claim in the practice result", async () => {
    const host = routeHost();
    const earning = fakeEarning({ claim: () => Promise.resolve({ paid: true, jlore: 0, xp: 7, jloreCapped: true, tracks: [], quests: [] }) });
    renderEarning(host, earning);
    await startFromSetup();
    concedeOnBoard();
    await screen.findByTestId(T.result);
    const line = await screen.findByTestId(practiceTestid.resultEarning);
    await waitFor(() => {
      expect(line).toHaveAttribute("data-earning", "paid");
    });
    expect(line).toHaveTextContent("+0 Jlore, +7 XP · Daily Jlore reached");
  });

  it("#1664 the paid answer's tracks and quests reach the result, and the pill is told to read the wallet", async () => {
    let announced = 0;
    const onChanged = (): void => {
      announced += 1;
    };
    window.addEventListener("jackioh:wallet-changed", onChanged);
    onTestFinished(() => {
      window.removeEventListener("jackioh:wallet-changed", onChanged);
    });
    const host = routeHost();
    const earning = fakeEarning({
      claim: () =>
        Promise.resolve({
          paid: true,
          jlore: 5,
          xp: 700,
          jloreCapped: false,
          tracks: [
            {
              setId: "Core",
              before: { level: 1, xp: 60, levelXp: 100, xpToNext: 40 },
              after: { level: 2, xp: 130, levelXp: 200, xpToNext: 170 },
              levels: [{ level: 2, rewards: { jlore: 25, setPacks: 0, cardTokens: 1 } }],
            },
          ],
          quests: [{ questId: "win-3", title: "Win 3 games", jlore: 80, xp: 4000 }],
        }),
    });
    renderEarning(host, earning);
    await startFromSetup();
    expect(announced).toBe(0);
    concedeOnBoard();
    await screen.findByTestId(T.result);

    const bar = await screen.findByTestId("xp-reveal-bar-Core");
    expect(bar).toHaveTextContent("Core track");
    expect(bar.querySelector("progress")).toHaveAttribute("max", "100");
    expect(screen.getByTestId("xp-reveal-level-Core")).toHaveAttribute("data-level", "1");
    expect(screen.getByTestId("xp-reveal-quest-win-3")).toHaveTextContent("Win 3 games");
    expect(screen.getByTestId(practiceTestid.resultEarning)).toHaveTextContent("+5 Jlore, +700 XP");
    expect(announced).toBe(1);
  });

  it("#1664 a paid answer that names no track or quest shows no bars", async () => {
    const host = routeHost();
    renderEarning(host, fakeEarning());
    await startFromSetup();
    concedeOnBoard();
    await screen.findByTestId(T.result);
    await waitFor(() => {
      expect(screen.getByTestId(practiceTestid.resultEarning)).toHaveAttribute("data-earning", "paid");
    });
    expect(screen.queryByTestId("xp-reveal")).toBeNull();
  });

  it("#1664 a refused claim shows no bars and tells the pill nothing", async () => {
    let announced = 0;
    const onChanged = (): void => {
      announced += 1;
    };
    window.addEventListener("jackioh:wallet-changed", onChanged);
    onTestFinished(() => {
      window.removeEventListener("jackioh:wallet-changed", onChanged);
    });
    const host = routeHost();
    renderEarning(host, fakeEarning({ claim: () => Promise.resolve({ paid: false, reason: "result_mismatch" }) }));
    await startFromSetup();
    concedeOnBoard();
    await screen.findByTestId(T.result);
    await waitFor(() => {
      expect(screen.getByTestId(practiceTestid.resultEarning)).toHaveAttribute("data-earning", "refused");
    });
    expect(screen.queryByTestId("xp-reveal")).toBeNull();
    expect(announced).toBe(0);
  });

  it("R1303001 a game on a server seed picked up after a reload is still claimed at its end, on its own seed", async () => {
    const left: PracticeStartConfig = { seed: "server-seed-left", difficulty: "easy", humanSeat: "p2", deck: { kind: "random" }, earning: true };
    window.localStorage.setItem(PRACTICE_RESUME_STORAGE_KEY, JSON.stringify(left));
    const host = routeHost();
    const earning = fakeEarning();
    renderEarning(host, earning);
    await screen.findByTestId("game");
    expect(host.requests.filter((body) => body.type === "resume")).toEqual([{ type: "resume", config: left }]);
    expect(earning.requestSeed, "a resumed game keeps its seed").not.toHaveBeenCalled();

    concedeOnBoard();
    await screen.findByTestId(T.result);
    await waitFor(() => {
      expect(screen.getByTestId(practiceTestid.resultEarning)).toHaveAttribute("data-earning", "paid");
    });
    expect(earning.claim).toHaveBeenCalledWith("tok-1", { seed: "server-seed-left", result: "loss", log: [] });
  });

  it("R1303000 a refused claim says why, and Play again still starts and asks for a fresh seed", async () => {
    const host = routeHost();
    const earning = fakeEarning({ claim: () => Promise.resolve({ paid: false, reason: "result_mismatch" }) });
    renderEarning(host, earning);
    await startFromSetup();
    concedeOnBoard();
    await screen.findByTestId(T.result);
    const line = await screen.findByTestId(practiceTestid.resultEarning);
    await waitFor(() => {
      expect(line).toHaveAttribute("data-earning", "refused");
    });
    expect(line).toHaveAttribute("data-reason", "result_mismatch");
    expect(line).toHaveTextContent("This game earned nothing (its result didn't check out).");

    fireEvent.click(screen.getByTestId(T.playAgain));
    await waitFor(() => {
      expect(host.starts()).toHaveLength(2);
    });
    expect(earning.requestSeed).toHaveBeenCalledTimes(2);
    expect(host.starts()[1]).toMatchObject({ seed: "server-seed-2", earning: true });
    await waitFor(() => {
      expect(screen.queryByTestId(T.result)).toBeNull();
    });
  });

  it("R1303000 a claim that fails shows that the server could not check it, and the dialog stays whole", async () => {
    const host = routeHost();
    const earning = fakeEarning({ claim: () => Promise.reject(new Error("offline")) });
    renderEarning(host, earning);
    await startFromSetup();
    concedeOnBoard();
    await screen.findByTestId(T.result);
    await waitFor(() => {
      expect(screen.getByTestId(practiceTestid.resultEarning)).toHaveAttribute("data-earning", "unreachable");
    });
    expect(screen.getByTestId(T.result)).toHaveTextContent("Defeat");
    expect(screen.getByTestId(T.playAgain)).toBeInTheDocument();
  });

  /** A claim that is lost once, then answers `answer`. */
  function lostOnce(answer: () => Promise<PracticeClaimAnswer>): () => Promise<PracticeClaimAnswer> {
    let calls = 0;
    return () => {
      calls += 1;
      return calls === 1 ? Promise.reject(new Error("offline")) : answer();
    };
  }

  async function finishWithLostClaim(earning: FakeEarning): Promise<void> {
    renderEarning(routeHost(), earning);
    await startFromSetup();
    concedeOnBoard();
    await screen.findByTestId(T.result);
    await waitFor(() => {
      expect(screen.getByTestId(practiceTestid.resultEarning)).toHaveAttribute("data-earning", "unreachable");
    });
  }

  it("R1303000 Try again after a failed claim re-sends it and settles to paid", async () => {
    const earning = fakeEarning({ claim: lostOnce(() => Promise.resolve({ paid: true, jlore: 5, xp: 7, jloreCapped: false, tracks: [], quests: [] })) });
    await finishWithLostClaim(earning);
    expect(earning.claim).toHaveBeenCalledTimes(1);
    fireEvent.click(screen.getByTestId(practiceTestid.resultEarningRetry));
    await waitFor(() => {
      expect(screen.getByTestId(practiceTestid.resultEarning)).toHaveAttribute("data-earning", "paid");
    });
    expect(screen.getByTestId(practiceTestid.resultEarning)).toHaveTextContent("+5 Jlore, +7 XP");
    expect(screen.queryByTestId(practiceTestid.resultEarningRetry)).toBeNull();
    expect(earning.claim).toHaveBeenCalledTimes(2);
    expect(earning.claim.mock.calls[1]).toEqual(earning.claim.mock.calls[0]);
  });

  it("R1303000 Try again settles to refused when the server refuses the retry", async () => {
    const earning = fakeEarning({ claim: lostOnce(() => Promise.resolve({ paid: false, reason: "result_mismatch" })) });
    await finishWithLostClaim(earning);
    fireEvent.click(screen.getByTestId(practiceTestid.resultEarningRetry));
    await waitFor(() => {
      expect(screen.getByTestId(practiceTestid.resultEarning)).toHaveAttribute("data-earning", "refused");
    });
    expect(screen.getByTestId(practiceTestid.resultEarning)).toHaveTextContent("This game earned nothing (its result didn't check out).");
    expect(screen.queryByTestId(practiceTestid.resultEarningRetry)).toBeNull();
  });

  it("R1303000 Try again settles to unreachable again with the button still there", async () => {
    const earning = fakeEarning({ claim: () => Promise.reject(new Error("offline")) });
    await finishWithLostClaim(earning);
    fireEvent.click(screen.getByTestId(practiceTestid.resultEarningRetry));
    await waitFor(() => {
      expect(earning.claim).toHaveBeenCalledTimes(2);
    });
    await waitFor(() => {
      expect(screen.getByTestId(practiceTestid.resultEarning)).toHaveAttribute("data-earning", "unreachable");
    });
    expect(screen.getByTestId(practiceTestid.resultEarningRetry)).toBeInTheDocument();
  });

  it("R1303000 an already_claimed answer to a retry reads as already counted, with no amounts", async () => {
    const earning = fakeEarning({ claim: lostOnce(() => Promise.resolve({ paid: false, reason: "already_claimed" })) });
    await finishWithLostClaim(earning);
    fireEvent.click(screen.getByTestId(practiceTestid.resultEarningRetry));
    await waitFor(() => {
      expect(screen.getByTestId(practiceTestid.resultEarning)).toHaveAttribute("data-earning", "refused");
    });
    const line = screen.getByTestId(practiceTestid.resultEarning);
    expect(line).toHaveAttribute("data-reason", "already_claimed");
    expect(line).toHaveTextContent(/^This game was already counted\.$/);
  });

  it("R1303000 the automatic claim fires once per game with no retry pressed", async () => {
    const host = routeHost();
    const earning = fakeEarning();
    renderEarning(host, earning);
    await startFromSetup();
    concedeOnBoard();
    await screen.findByTestId(T.result);
    await waitFor(() => {
      expect(screen.getByTestId(practiceTestid.resultEarning)).toHaveAttribute("data-earning", "paid");
    });
    await settle({ ticks: 10 });
    expect(earning.claim).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByTestId(T.playAgain));
    await waitFor(() => {
      expect(host.starts()).toHaveLength(2);
    });
    concedeOnBoard();
    await screen.findByTestId(T.result);
    await waitFor(() => {
      expect(earning.claim).toHaveBeenCalledTimes(2);
    });
    await settle({ ticks: 10 });
    expect(earning.claim).toHaveBeenCalledTimes(2);
  });

  it("R1303000 a seed the server will not issue leaves the game to play as before, and the wait has a way back", async () => {
    const refusing = routeHost();
    renderEarning(refusing, fakeEarning({ seed: () => Promise.reject(new Error("the economy is off")) }));
    await startFromSetup();
    const [unpaid] = refusing.starts();
    expect(unpaid?.earning).toBeUndefined();
    expect(unpaid?.seed).toMatch(/^[0-9a-fA-F]{8}$/);
    concedeOnBoard();
    await screen.findByTestId(T.result);
    expect(screen.getByTestId(practiceTestid.resultEarning)).toHaveAttribute("data-earning", "unearned");
    expect(screen.getByTestId(practiceTestid.unearned)).toHaveTextContent("This game won't earn anything.");
    expect(screen.getByTestId(practiceTestid.unearned).closest(".board-notices")).not.toBeNull();
    cleanup();

    const waiting = routeHost();
    const never = fakeEarning({ seed: () => new Promise<PracticeSeedIssued>(() => undefined) });
    renderEarning(waiting, never);
    await settle({ ticks: 10 });
    fireEvent.click(screen.getByTestId(T.start));
    expect(await screen.findByTestId(T.loading)).toBeInTheDocument();
    expect(waiting.starts()).toEqual([]);
    fireEvent.click(screen.getByTestId(navTestid.back));
    expect(await screen.findByTestId(T.setup)).toBeInTheDocument();
    expect(waiting.starts()).toEqual([]);
  });

  it("R2379000 Leave without saving an earning game gives its seed back, and leaving a game that earns nothing sends nothing", async () => {
    const host = routeHost();
    const earning = fakeEarning();
    renderEarning(host, earning);
    await startFromSetup();

    fireEvent.click(screen.getByTestId(T.newGame));
    await screen.findByTestId(T.leave);
    fireEvent.click(screen.getByTestId(T.leaveConfirm));
    expect(await screen.findByTestId(T.setup)).toBeInTheDocument();
    expect(earning.release).toHaveBeenCalledTimes(1);
    expect(earning.release).toHaveBeenCalledWith("tok-1", "server-seed-1");

    await startFromSetup();
    fireEvent.click(screen.getByTestId(T.menu));
    await screen.findByTestId(T.leave);
    fireEvent.click(screen.getByTestId(T.leaveConfirm));
    expect(earning.release).toHaveBeenCalledTimes(2);
    expect(earning.release).toHaveBeenLastCalledWith("tok-1", "server-seed-2");
    cleanup();

    visit("");
    const unpaid = routeHost();
    const none = fakeEarning({ seed: () => Promise.reject(new Error("offline")) });
    renderEarning(unpaid, none);
    await startFromSetup();
    fireEvent.click(screen.getByTestId(T.newGame));
    await screen.findByTestId(T.leave);
    fireEvent.click(screen.getByTestId(T.leaveConfirm));
    expect(await screen.findByTestId(T.setup)).toBeInTheDocument();
    expect(none.release).not.toHaveBeenCalled();
  });

  it("R2379000 Save and leave keeps the seed, and a new game over the saved one gives it back before asking for its own", async () => {
    let resolveRelease: () => void = () => undefined;
    const released = new Promise<PracticeSeedReleased>((resolve) => {
      resolveRelease = () => resolve({ released: true });
    });
    const host = routeHost();
    const earning = fakeEarning({ release: () => released });
    renderEarning(host, earning);
    await startFromSetup();

    fireEvent.click(screen.getByTestId(T.newGame));
    await screen.findByTestId(T.leave);
    fireEvent.click(screen.getByTestId(T.leaveSave));
    expect(await screen.findByTestId(T.setup)).toBeInTheDocument();
    expect(earning.release).not.toHaveBeenCalled();

    fireEvent.click(screen.getByTestId(T.start));
    await settle({ ticks: 10 });
    expect(earning.release).toHaveBeenCalledWith("tok-1", "server-seed-1");
    expect(earning.requestSeed).toHaveBeenCalledTimes(1);
    resolveRelease();
    await waitFor(() => {
      expect(host.starts()).toHaveLength(2);
    });
    expect(earning.requestSeed).toHaveBeenCalledTimes(2);
  });

  it("R2379000 a seed the server refuses starts the game with a line that it won't earn, and why", async () => {
    const host = routeHost();
    renderEarning(
      host,
      fakeEarning({
        seed: () =>
          Promise.reject(
            new ApiRequestError(409, { code: "conflict", message: "Claim one of your open practice games before starting another." }),
          ),
      }),
    );
    await startFromSetup();
    expect(screen.getByTestId(practiceTestid.unearned)).toHaveTextContent(
      "This game won't earn anything: Claim one of your open practice games before starting another.",
    );
    expect(host.starts()[0]?.earning).toBeUndefined();
    concedeOnBoard();
    await screen.findByTestId(T.result);
    expect(screen.getByTestId(practiceTestid.resultEarning)).toHaveAttribute("data-earning", "unearned");
  });

  it("R2378000 a seed refused past the account's waiting turns starts the game unearned, in the server's words", async () => {
    const busy = "your last purchase or opening is still going through; try again in a moment";
    const host = routeHost();
    renderEarning(
      host,
      fakeEarning({
        seed: () =>
          Promise.reject(
            new ApiRequestError(429, { code: "rate_limited", message: busy, details: { retryAfterMs: 1_000 } }),
          ),
      }),
    );
    await startFromSetup();
    expect(screen.getByTestId(practiceTestid.unearned)).toHaveTextContent(`This game won't earn anything: ${busy}`);
    expect(host.starts()[0]?.earning).toBeUndefined();
  });

  it("practice-unearned renders as a dismissible board notice, and Dismiss leaves the game going", async () => {
    const host = routeHost();
    renderEarning(
      host,
      fakeEarning({
        seed: () =>
          Promise.reject(
            new ApiRequestError(409, { code: "conflict", message: "Claim one of your open practice games before starting another." }),
          ),
      }),
    );
    await startFromSetup();

    const toast = screen.getByTestId(practiceTestid.unearned);
    expect(toast).toHaveAttribute("role", "status");
    expect(toast).toHaveTextContent(
      "This game won't earn anything: Claim one of your open practice games before starting another.",
    );
    expect(toast.closest(".board-notices")).not.toBeNull();
    expect(toast.closest(".field")).not.toBeNull();

    fireEvent.click(screen.getByRole("button", { name: "Dismiss" }));
    expect(screen.queryByTestId(practiceTestid.unearned)).toBeNull();
    // The game carries on: the board is still there and End turn still acts.
    expect(screen.getByTestId("game")).toBeInTheDocument();
    fireEvent.click(screen.getByTestId("end-turn"));
    await waitFor(() => {
      expect(host.requests).toContainEqual({ type: "act", action: { type: "endTurn" } });
    });
  });

  it("the modifier-list chip renders in the control bar and opens its panel", async () => {
    visit("?seed=mods1&difficulty=easy&deck=random&seat=p1");
    const view = baseView({
      viewer: "p1",
      you: emptySide("p1", { modifiers: [{ id: "m1", label: "Costs (1) less" }] }),
      opponent: emptySide("p2", { hand: { count: 4 }, modifiers: [{ id: "m2", label: "Next Spell gains Echo +1" }] }),
    });
    const snapshot: PracticeSnapshot = {
      view,
      legal: [{ type: "endTurn" }, { type: "concede" }],
      aiToAct: false,
      error: null,
    };
    const host: PracticeHost = {
      request: (body) =>
        body.type === "start" || body.type === "resume"
          ? Promise.resolve({ id: 1, type: "started", snapshot, defs: {}, aiSeat: "p2" })
          : Promise.resolve({ id: 2, type: "snapshot", snapshot }),
      dispose: () => undefined,
    };
    render(
      <PracticeRoute
        hostFactory={() => host}
        pacing={PRACTICE_PACING_FAST}
        account={ANONYMOUS}
        loadDecks={vi.fn(() => Promise.reject(new Error("no saved decks")))}
        practiceEarning={null}
      />,
    );
    await screen.findByTestId("game");

    const chip = screen.getByTestId("modifier-list");
    expect(chip).toHaveAttribute("data-count", "2");
    expect(chip.closest(".control-bar")).not.toBeNull();
    expect(chip.closest(".board-status")).not.toBeNull();

    fireEvent.click(chip);
    const panel = await screen.findByTestId("modifier-list-panel");
    expect(panel).toHaveTextContent("Costs (1) less");
    expect(panel).toHaveTextContent("Next Spell gains Echo +1");
  });

  it("R1303000 an anonymous player, a URL seed and a lesson ask for nothing", async () => {
    const anonymous = routeHost();
    const unasked = fakeEarning();
    renderEarning(anonymous, unasked, ANONYMOUS);
    await startFromSetup();
    expect(anonymous.starts()[0]?.earning).toBeUndefined();
    concedeOnBoard();
    await screen.findByTestId(T.result);
    cleanup();

    visit("?seed=fixed1");
    const seeded = routeHost();
    renderEarning(seeded, unasked);
    await startFromSetup();
    expect(seeded.starts()[0]).toMatchObject({ seed: "fixed1" });
    expect(seeded.starts()[0]?.earning).toBeUndefined();
    cleanup();

    visit(`?lesson=${TUTORIAL_LESSONS[0]?.id ?? ""}`);
    const lesson = routeHost();
    renderEarning(lesson, unasked);
    await waitFor(() => {
      expect(lesson.starts()).toHaveLength(1);
    });
    expect(lesson.starts()[0]?.earning).toBeUndefined();

    expect(unasked.requestSeed).not.toHaveBeenCalled();
    expect(unasked.claim).not.toHaveBeenCalled();
  });

  /** R2882000: the setup at medium, a random deck leaning on Classic+, then the deck picker on a preset and Sandbox ticked. */
  async function startTodaysDeal(): Promise<void> {
    vi.useFakeTimers({ toFake: ["Date"] });
    vi.setSystemTime(Date.parse("2026-11-03T12:00:00.000Z"));
    await settle({ ticks: 10 });
    fireEvent.click(screen.getByTestId(T.medium));
    fireEvent.change(screen.getByTestId(T.deck), { target: { value: "random" } });
    fireEvent.change(screen.getByTestId(practiceTestid.leanNewest), { target: { value: "Classic+" } });
    fireEvent.change(screen.getByTestId(T.deck), { target: { value: "preset:humans" } });
    fireEvent.click(screen.getByTestId(practiceTestid.sandbox));
    fireEvent.click(screen.getByTestId(practiceTestid.dailyDeal));
    await screen.findByTestId("game");
  }

  it("R2882000 Play today's deal starts the UTC day's deal at the setup's difficulty and pick: no server seed, no sandbox, no last board", async () => {
    writeLastBoard([{ defId: "core-008", radiant: false }]);
    const host = routeHost();
    const earning = fakeEarning();
    renderEarning(host, earning);
    await startTodaysDeal();

    expect(host.starts()[0]).toEqual({
      seed: "daily-2026-11-03",
      difficulty: "medium",
      humanSeat: "p1",
      deck: { kind: "random", leanSet: "Classic+" },
      dailyDeal: "2026-11-03",
      portraits: { p1: expect.any(String), p2: expect.any(String) },
    });
    expect(JSON.parse(window.localStorage.getItem(PRACTICE_SETUP_KEY) ?? "null")).toEqual({
      difficulty: "medium",
      deck: "preset:humans",
      leanSet: "Classic+",
    });
    expect(earning.requestSeed).not.toHaveBeenCalled();
  });

  it("R2882000 Play again on today's deal deals the day's deal at the click, the new day's after UTC midnight", async () => {
    const host = routeHost();
    const earning = fakeEarning();
    renderEarning(host, earning);
    await startTodaysDeal();
    concedeOnBoard();
    await screen.findByTestId(T.result);

    vi.setSystemTime(Date.parse("2026-11-04T00:00:01.000Z"));
    fireEvent.click(screen.getByTestId(T.playAgain));
    await waitFor(() => {
      expect(host.starts()).toHaveLength(2);
    });
    const [first, second] = host.starts();
    expect(second).toMatchObject({
      seed: "daily-2026-11-04",
      humanSeat: "p2",
      difficulty: first?.difficulty,
      deck: first?.deck,
      dailyDeal: "2026-11-04",
    });
    expect(earning.requestSeed).not.toHaveBeenCalled();
  });

  it("R1310000 with the economy live an active account's game asks for a seed", async () => {
    expect(ECONOMY_LIVE).toBe(true);
    // The server's side of the route's own calls (`PRACTICE_EARNING_API`): a seed issued, the claim paid.
    const reply = (status: number, body: unknown): Response =>
      ({ ok: status >= 200 && status < 300, status, text: () => Promise.resolve(JSON.stringify(body)) }) as unknown as Response;
    const server = vi.fn((url: string, _init?: RequestInit): Promise<Response> => {
      const path = new URL(url, "http://localhost").pathname;
      if (path === "/api/practice/seeds") return Promise.resolve(reply(201, ISSUED));
      if (path === "/api/practice/claims") return Promise.resolve(reply(200, { paid: true, jlore: 5, xp: 7 }));
      return Promise.reject(new Error("practice needs no other server call"));
    });
    vi.stubGlobal("fetch", server);
    const sent = (path: string, n: number) => {
      const [, init] = server.mock.calls.filter(([url]) => new URL(url, "http://localhost").pathname === path)[n] ?? [];
      return {
        method: init?.method,
        authorization: (init?.headers as Record<string, string> | undefined)?.authorization,
        body: typeof init?.body === "string" ? (JSON.parse(init.body) as unknown) : undefined,
      };
    };

    const host = routeHost();
    // No `practiceEarning`: the route's own default, which is the server's while the economy is live.
    renderRoute(host, { account: readyAccount("active"), loadDecks: vi.fn(() => Promise.resolve(decksResponse(null))), practiceEarning: undefined });
    await startFromSetup();
    expect(sent("/api/practice/seeds", 0)).toEqual({
      method: "POST",
      authorization: "Bearer tok-1",
      body: { difficulty: "easy", humanSeat: host.starts()[0]?.humanSeat, deck: { kind: "random", lean: null }, catalog: CATALOG_VERSION },
    });
    expect(host.starts()).toHaveLength(1);
    expect(host.starts()[0]).toMatchObject({ seed: "server-seed-1", earning: true, lastBoard: ISSUED.lastBoard });

    concedeOnBoard();
    await screen.findByTestId(T.result);
    await waitFor(() => {
      expect(screen.getByTestId(practiceTestid.resultEarning)).toHaveAttribute("data-earning", "paid");
    });
    expect(sent("/api/practice/claims", 0)).toEqual({
      method: "POST",
      authorization: "Bearer tok-1",
      body: { seed: "server-seed-1", result: "loss", log: [] },
    });
    expect(screen.getByTestId(practiceTestid.resultEarning)).toHaveTextContent("+5 Jlore, +7 XP");
  });
});

describe("the result dialog waits for the board", () => {
  it("useBoardAnimating follows the board's data-animating mark, and only that one", async () => {
    const board = document.createElement("div");
    document.body.append(board);
    const { result, unmount } = renderHook(() => useBoardAnimating(board));
    await act(async () => {});
    expect(result.current).toBe(false);

    const mark = document.createElement("div");
    mark.setAttribute("data-animating", "damage");
    await act(async () => {
      board.append(mark);
    });
    expect(result.current).toBe(true);

    await act(async () => {
      mark.remove();
    });
    expect(result.current).toBe(false);

    // A voice line is not an animation: it never holds the result back.
    const voice = document.createElement("div");
    voice.setAttribute("data-speaking", "true");
    await act(async () => {
      board.append(voice);
    });
    expect(result.current).toBe(false);

    unmount();
    board.remove();
  });
});

describe("R768000 a kept game's replay from the result dialog", () => {
  async function concedeKept(kept: boolean): Promise<RouteHost> {
    visit("?seed=replay1&difficulty=easy&deck=random&seat=p1");
    const host = routeHost({ kept });
    renderRoute(host);
    await screen.findByTestId("game");
    concedeOnBoard();
    await screen.findByTestId(T.result);
    return host;
  }

  it("R768000 Watch the replay opens the kept game at step 0 through the worker, and Back returns to the dialog", async () => {
    const host = await concedeKept(true);

    fireEvent.click(screen.getByTestId(T.watchReplay));
    const player = await screen.findByTestId(replayTestid.player);
    await waitFor(() => expect(player).toHaveAttribute("data-step", "0"));
    expect(screen.queryByTestId(T.result)).toBeNull();
    expect(host.requests.filter((body) => body.type === "replay")[0]).toMatchObject({ type: "replay", game: 3, from: 0 });
    // #3698: the replay's opponent seat reads as the live board's did.
    expect(screen.getByTestId("hero-opponent").querySelector(".hero-seat")).toHaveTextContent("AI · Easy");

    fireEvent.click(screen.getByTestId(replayTestid.back));
    expect(await screen.findByTestId(T.result)).toBeInTheDocument();
    expect(screen.queryByTestId(replayTestid.player)).toBeNull();
  });

  it("R4619000 one Back on Watch the replay returns to the finished game's result on /practice", async () => {
    window.history.replaceState(null, "", paths.play);
    window.history.pushState(null, "", paths.practice);
    await concedeKept(true);

    fireEvent.click(screen.getByTestId(T.watchReplay));
    const player = await screen.findByTestId(replayTestid.player);
    await waitFor(() => expect(player).toHaveAttribute("data-step", "0"));

    await pressBack();
    expect(await screen.findByTestId(T.result)).toBeInTheDocument();
    expect(screen.queryByTestId(replayTestid.player)).toBeNull();
    expect(window.location.pathname).toBe(paths.practice);
  });

  it("R768000 Share the last turn opens the kept game at its last step with Share as GIF open", async () => {
    await concedeKept(true);

    fireEvent.click(screen.getByTestId(T.shareLastTurn));
    const player = await screen.findByTestId(replayTestid.player);
    await waitFor(() => expect(player).toHaveAttribute("data-step", "1"));
    await waitFor(() => expect(screen.getByTestId(gifTestid.toggle)).toHaveAttribute("aria-expanded", "true"));
  });

  it("R3976000 a free game is dealt its portraits with its config, and Watch the replay draws the ones its board drew", async () => {
    visit("?seed=replay1&difficulty=easy&deck=random&seat=p1");
    const host = routeHost({ kept: true });
    renderRoute(host);
    await screen.findByTestId("game");
    const dealt = host.starts()[0]?.portraits;
    if (dealt === undefined) throw new Error("the game was started without its portraits");
    const heroPortraits = (): (string | null)[] =>
      (["hero-you", "hero-opponent"] as const).map((id) => screen.getByTestId(id).querySelector(".hero-portrait")?.getAttribute("data-portrait") ?? null);
    // The human sits at p1, so the viewer's hero is p1's.
    await waitFor(() => expect(heroPortraits()).toEqual([dealt.p1, dealt.p2]));
    concedeOnBoard();
    await screen.findByTestId(T.result);

    fireEvent.click(screen.getByTestId(T.watchReplay));
    const player = await screen.findByTestId(replayTestid.player);
    await waitFor(() => expect(player).toHaveAttribute("data-step", "0"));
    expect(heroPortraits()).toEqual([dealt.p1, dealt.p2]);
  });

  it("R768000 a game the worker did not keep offers no replay", async () => {
    await concedeKept(false);
    expect(screen.queryByTestId(T.watchReplay)).toBeNull();
    expect(screen.queryByTestId(T.shareLastTurn)).toBeNull();
  });
});

// B40: dev handle.
describe("B40 the dev handle", () => {
  it("B40 window.__jackiohPractice names the AI seat and the view, and snapshot() is the core's debug", async () => {
    visit("?seed=handle1&difficulty=easy&deck=random&seat=p2");
    const host = routeHost();
    renderRoute(host);
    await screen.findByTestId("game");

    await waitFor(() => {
      expect(window.__jackiohPractice?.aiSeat).toBe("p1");
    });
    const handle = window.__jackiohPractice;
    if (handle === undefined) return;
    expect(handle.view?.viewer).toBe("p2");
    expect(handle.thinking).toBe(false);

    let debug: PracticeDebug | undefined;
    await act(async () => {
      debug = await handle.snapshot();
    });
    expect(debug).toEqual(host.debug);
    expect(host.requests).toContainEqual({ type: "debug" });
  });
});

describe("Surface: the setup is remembered, and the pacing follows ?pace and reduced motion", () => {
  it("starting a game stores its difficulty and deck under jackioh.practice.setup, and the next visit opens on them", async () => {
    renderRoute(routeHost());
    await settle({ ticks: 10 });
    fireEvent.click(screen.getByTestId(T.hard));
    fireEvent.change(screen.getByTestId(T.deck), { target: { value: "preset:humans" } });
    fireEvent.click(screen.getByTestId(T.start));
    await screen.findByTestId("game");

    expect(JSON.parse(window.localStorage.getItem(PRACTICE_SETUP_KEY) ?? "null")).toEqual({
      difficulty: "hard",
      deck: "preset:humans",
    });

    // End the game so the next visit opens setup rather than resumes (R668).
    fireEvent.click(screen.getByTestId(T.newGame));
    fireEvent.click(await screen.findByTestId(T.leaveConfirm));
    cleanup();
    renderRoute(routeHost());
    await settle({ ticks: 10 });
    expect(screen.getByTestId(T.hard)).toBeChecked();
    expect((screen.getByTestId(T.deck) as HTMLSelectElement).value).toBe("preset:humans");
  });

  it("the setup after New game and Leave reads the game just played, without a reload", async () => {
    renderRoute(routeHost());
    await settle({ ticks: 10 });
    fireEvent.click(screen.getByTestId(T.hard));
    fireEvent.change(screen.getByTestId(T.deck), { target: { value: "preset:humans" } });
    fireEvent.click(screen.getByTestId(T.start));
    await screen.findByTestId("game");

    fireEvent.click(screen.getByTestId(T.newGame));
    fireEvent.click(await screen.findByTestId(T.leaveConfirm));
    await screen.findByTestId(T.setup);
    expect(screen.getByTestId(T.hard)).toBeChecked();
    expect((screen.getByTestId(T.deck) as HTMLSelectElement).value).toBe("preset:humans");
    expect(screen.getByTestId(practiceTestid.sandbox)).not.toBeChecked();
  });

  it("the setup after a finished game's Change setup reads the game just played", async () => {
    renderRoute(routeHost());
    await settle({ ticks: 10 });
    fireEvent.click(screen.getByTestId(T.hard));
    fireEvent.change(screen.getByTestId(T.deck), { target: { value: "preset:humans" } });
    fireEvent.click(screen.getByTestId(T.start));
    await screen.findByTestId("game");

    concedeOnBoard();
    await screen.findByTestId(T.result);
    fireEvent.click(screen.getByTestId(T.changeSetup));
    await screen.findByTestId(T.setup);
    expect(screen.getByTestId(T.hard)).toBeChecked();
    expect((screen.getByTestId(T.deck) as HTMLSelectElement).value).toBe("preset:humans");
    expect(screen.getByTestId(practiceTestid.sandbox)).not.toBeChecked();
  });

  it("the More cards from pick of the game just played comes back after leaving it", async () => {
    renderRoute(routeHost());
    await settle({ ticks: 10 });
    fireEvent.change(screen.getByTestId(T.deck), { target: { value: "random" } });
    fireEvent.change(screen.getByTestId(practiceTestid.leanNewest), { target: { value: "Classic+" } });
    fireEvent.click(screen.getByTestId(T.start));
    await screen.findByTestId("game");

    fireEvent.click(screen.getByTestId(T.newGame));
    fireEvent.click(await screen.findByTestId(T.leaveConfirm));
    await screen.findByTestId(T.setup);
    expect((screen.getByTestId(T.deck) as HTMLSelectElement).value).toBe("random");
    expect((screen.getByTestId(practiceTestid.leanNewest) as HTMLSelectElement).value).toBe("Classic+");
    expect(screen.getByTestId(practiceTestid.sandbox)).not.toBeChecked();
    expect(JSON.parse(window.localStorage.getItem(PRACTICE_SETUP_KEY) ?? "null")).toEqual({
      difficulty: "easy",
      deck: "random",
      leanSet: "Classic+",
    });
  });

  it("a ?difficulty= in the URL seeds the first setup, and the stored setup wins after a Start", async () => {
    visit("?difficulty=hard");
    renderRoute(routeHost());
    await settle({ ticks: 10 });
    expect(screen.getByTestId(T.hard)).toBeChecked();

    fireEvent.click(screen.getByTestId(T.medium));
    fireEvent.change(screen.getByTestId(T.deck), { target: { value: "preset:humans" } });
    fireEvent.click(screen.getByTestId(T.start));
    await screen.findByTestId("game");

    fireEvent.click(screen.getByTestId(T.newGame));
    fireEvent.click(await screen.findByTestId(T.leaveConfirm));
    await screen.findByTestId(T.setup);
    expect(screen.getByTestId(T.medium)).toBeChecked();
    expect((screen.getByTestId(T.deck) as HTMLSelectElement).value).toBe("preset:humans");
    expect(screen.getByTestId(practiceTestid.sandbox)).not.toBeChecked();
  });

  it("a localStorage that refuses the write still starts the game", async () => {
    vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
      throw new Error("storage is full");
    });
    const host = routeHost();
    renderRoute(host);
    await settle({ ticks: 10 });
    fireEvent.click(screen.getByTestId(T.start));

    expect(await screen.findByTestId("game")).toBeInTheDocument();
    expect(host.starts()).toHaveLength(1);
  });

  const pacings: { name: string; search: string; reduced: boolean; expected: PracticePacing }[] = [
    { name: "with neither, the full pacing", search: "", reduced: false, expected: PRACTICE_PACING },
    { name: "under reduced motion, the reduced pacing", search: "", reduced: true, expected: PRACTICE_PACING_REDUCED },
    { name: "with ?pace=fast outside production, the fast pacing", search: "&pace=fast", reduced: false, expected: PRACTICE_PACING_FAST },
  ];

  for (const { name, search, reduced, expected } of pacings) {
    it(`${name}: the AI's first step waits exactly firstActionMs`, async () => {
      vi.useFakeTimers();
      setReducedMotion(reduced);
      try {
        visit(`?seed=pace1&difficulty=easy&deck=random&seat=p1${search}`);
        const host = routeHost({ aiToAct: true, holdAiSteps: true });
        renderRoute(host, { pacing: undefined });
        await settle({ ticks: 10 });
        const aiSteps = (): number => host.requests.filter((body) => body.type === "aiStep").length;

        expect(host.starts()).toHaveLength(1);
        expect(aiSteps()).toBe(0);
        if (expected.firstActionMs > 0) {
          await act(async () => {
            vi.advanceTimersByTime(expected.firstActionMs - 1);
            await Promise.resolve();
          });
          expect(aiSteps()).toBe(0);
          await act(async () => {
            vi.advanceTimersByTime(1);
            await Promise.resolve();
          });
        } else {
          await act(async () => {
            vi.advanceTimersByTime(0);
            await Promise.resolve();
          });
        }
        expect(aiSteps()).toBe(1);
      } finally {
        setReducedMotion(false);
        vi.useRealTimers();
      }
    });
  }
});

// Practice-board integration.

describe("practice plays on the full board, with sound and settings", () => {
  afterEach(() => {
    setAudioEngineForTests(null);
    __resetSettingsForTests();
    vi.useRealTimers();
  });

  function speakingEngine(): { engine: AudioEngine; say(on: boolean): void } {
    let speaking = false;
    const listeners = new Set<() => void>();
    const say = (on: boolean): void => {
      speaking = on;
      for (const listener of [...listeners]) listener();
    };
    const engine: AudioEngine = {
      state: () => "running",
      unlock: () => undefined,
      preloadVoices: () => undefined,
      addVoices: () => undefined,
      showCards: () => undefined,
      setBusy: () => undefined,
      log: () => [],
      clearLog: () => undefined,
      contextsCreated: () => 1,
      speaking: () => speaking,
      subscribeSpeaking: (listener) => {
        listeners.add(listener);
        return () => {
          listeners.delete(listener);
        };
      },
      musicOutput: () => null,
      sfxOutput: () => null,
      subscribeState: () => () => undefined,
      dispose: () => undefined,
      playSfx: () => true,
      playVoice: () => true,
      playEffect: () => true,
      // R5633000: the board's scope releases the held line when it closes, as the real engine does.
      scope: () => ({ state: () => "running", playSfx: () => true, playVoice: () => true, playEffect: () => true, playPickup: () => true, close: () => say(false) }),
      playPickup: () => true,
    };
    return { engine, say };
  }

  it("a line the audio engine is speaking marks the board data-speaking and holds the AI's next step", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    const voice = speakingEngine();
    setAudioEngineForTests(voice.engine);
    visit("?seed=voice3&difficulty=easy&deck=random&seat=p1");
    const host = routeHost({ aiToAct: true });
    const gap = 40;
    voice.say(true);
    renderRoute(host, { pacing: { firstActionMs: gap, actionGapMs: gap, promptAnswerMs: gap } });
    await settle({ ticks: 10 });
    expect(screen.getByTestId("game")).toBeInTheDocument();
    expect(screen.getByTestId("game")).toHaveAttribute("data-speaking", "true");

    await act(async () => {
      await vi.advanceTimersByTimeAsync(gap + 1);
    });
    expect(host.requests.filter((body) => body.type === "aiStep"), "no step while the card talks").toEqual([]);

    act(() => {
      voice.say(false);
    });
    expect(screen.getByTestId("game")).not.toHaveAttribute("data-speaking");
    await act(async () => {
      await vi.advanceTimersByTimeAsync(gap + 1);
    });
    expect(host.requests).toContainEqual({ type: "aiStep" });
  });

  it("?pace=fast (e2e) does not wait for voice lines", async () => {
    const voice = speakingEngine();
    setAudioEngineForTests(voice.engine);
    visit("?seed=voice4&difficulty=easy&deck=random&seat=p1&pace=fast");
    const host = routeHost({ aiToAct: true });
    voice.say(true);
    renderRoute(host, { pacing: undefined });
    await screen.findByTestId("game");
    expect(screen.getByTestId("game")).toHaveAttribute("data-speaking", "true");
    await waitFor(() => {
      expect(host.requests).toContainEqual({ type: "aiStep" });
    });
  });

  it("R5633000 a practice New game started mid-line mounts the new board without data-speaking", async () => {
    const voice = speakingEngine();
    setAudioEngineForTests(voice.engine);
    visit("?seed=voice5&difficulty=easy&deck=random&seat=p1");
    const host = routeHost();
    voice.say(true);
    renderRoute(host);
    await screen.findByTestId("game");
    expect(screen.getByTestId("game")).toHaveAttribute("data-speaking", "true");

    fireEvent.click(screen.getByTestId(T.newGame));
    fireEvent.click(await screen.findByTestId(T.leaveConfirm));
    expect(await screen.findByTestId(T.setup)).toBeInTheDocument();

    fireEvent.change(screen.getByTestId(T.deck), { target: { value: "random" } });
    fireEvent.click(screen.getByTestId(T.start));
    await screen.findByTestId("game");
    expect(screen.getByTestId("game")).not.toHaveAttribute("data-speaking");
  });

  it("the settings panel's Reduce motion gives the AI the reduced pacing, as the media query does", async () => {
    vi.useFakeTimers();
    writeSettings({ reduceMotion: true });
    visit("?seed=calm1&difficulty=easy&deck=random&seat=p1");
    const host = routeHost({ aiToAct: true, holdAiSteps: true });
    renderRoute(host, { pacing: undefined });
    await settle({ ticks: 10 });
    const aiSteps = (): number => host.requests.filter((body) => body.type === "aiStep").length;

    await act(async () => {
      vi.advanceTimersByTime(PRACTICE_PACING_REDUCED.firstActionMs + 1);
      await Promise.resolve();
    });
    expect(PRACTICE_PACING_REDUCED.firstActionMs).toBeLessThan(PRACTICE_PACING.firstActionMs);
    expect(aiSteps(), "the reduced gap, not the full one").toBe(1);
  });

  it("the loading screen has a way back to the setup, so a worker that never answers traps nobody", async () => {
    visit("?seed=hold9&difficulty=easy&deck=random&seat=p1");
    renderRoute(routeHost({ start: "hold" }));
    await screen.findByTestId(T.loading);
    fireEvent.click(screen.getByTestId("nav-back"));
    expect(await screen.findByTestId(T.setup)).toBeInTheDocument();
  });

  async function concedeWith(pacing: PracticePacing, options: HostOptions = {}): Promise<void> {
    visit("?seed=over9&difficulty=easy&deck=random&seat=p1");
    renderRoute(routeHost(options), { pacing });
    await screen.findByTestId("game");
    concedeOnBoard();
    await screen.findByTestId(T.outcome);
  }

  it("the result dialog waits for the board's game-over sequence, and the chip's outcome opens it at once", async () => {
    const pacing: PracticePacing = { ...PRACTICE_PACING_FAST, resultDelayMs: 150 };
    await concedeWith(pacing);
    expect(screen.queryByTestId(T.result), "Victory or Defeat plays on the board first").toBeNull();
    expect(await screen.findByTestId(T.result)).toBeInTheDocument();

    cleanup();
    await concedeWith(pacing);
    expect(screen.queryByTestId(T.result)).toBeNull();
    fireEvent.click(screen.getByTestId(T.outcome));
    expect(screen.getByTestId(T.result), "the chip does not wait").toBeInTheDocument();
  });

  it("with the effects off there is no sequence to wait for, so the dialog opens at once", async () => {
    setFxSettings({ intensity: "off" });
    try {
      await concedeWith({ ...PRACTICE_PACING_FAST, resultDelayMs: 60_000 });
      expect(await screen.findByTestId(T.result)).toBeInTheDocument();
    } finally {
      resetFxSettingsForTests();
    }
  });

  it("issue #1146: with the effects off the dialog still waits for the burst that ended the game", async () => {
    vi.useFakeTimers();
    setFxSettings({ intensity: "off" });
    try {
      visit("?seed=over9&difficulty=easy&deck=random&seat=p1");
      renderRoute(routeHost({ lethal: true }), { pacing: { ...PRACTICE_PACING_FAST, resultDelayMs: 0 } });
      await settle({ ticks: 10 });
      concedeOnBoard();
      await settle({ ticks: 10 });
      await act(async () => {
        vi.advanceTimersByTime(1);
      });
      expect(screen.getByTestId("animation-queue"), "the burst is playing").toBeInTheDocument();
      expect(screen.queryByTestId(T.result), "and the dialog does not cover it").toBeNull();
      await act(async () => {
        vi.advanceTimersByTime(30_000);
      });
      await settle({ ticks: 10 });
      await act(async () => {
        vi.advanceTimersByTime(1);
      });
      expect(screen.queryByTestId("animation-queue")).toBeNull();
      expect(screen.getByTestId(T.result)).toBeInTheDocument();
    } finally {
      resetFxSettingsForTests();
    }
  });

  it("the player's pacing waits out task 1's killing blow and result sequence", () => {
    expect(PRACTICE_PACING.resultDelayMs).toBe(FX_LETHAL_LEAD_MAX_MS + FX_RESULT_MS);
    expect(PRACTICE_PACING_FAST.resultDelayMs ?? 0).toBe(0);
    expect(PRACTICE_PACING_REDUCED.resultDelayMs ?? 0).toBe(0);
  });

  it("the board is the one hotseat and online play show: faces, both glows, drag, effects, sound and the gear", async () => {
    visit("?seed=board1&difficulty=easy&deck=random&seat=p1");
    // R195: worker view and legal list expose the playable hand card.
    const view = baseView({
      viewer: "p1",
      turn: 3,
      active: "p1",
      phase: "main",
      you: emptySide("p1", {
        hand: [{ instanceId: "h1", defId: "core-053", radiant: false, cost: 2, conditionActive: true }],
      }),
      opponent: emptySide("p2", { hand: { count: 4 } }),
    });
    const snapshot: PracticeSnapshot = {
      view,
      legal: [{ type: "play", instanceId: "h1" } as ActionBody, { type: "endTurn" }],
      aiToAct: false,
      error: null,
    };
    const host: PracticeHost = {
      request(body) {
        if (body.type === "start") {
          return Promise.resolve({ id: 1, type: "started", snapshot, defs: FAKE_DEFS, aiSeat: "p2" });
        }
        return Promise.resolve({ id: 2, type: "snapshot", snapshot });
      },
      dispose: () => undefined,
    };
    render(
      <PracticeRoute
        hostFactory={() => host}
        pacing={PRACTICE_PACING_FAST}
        account={ANONYMOUS}
        loadDecks={vi.fn(() => Promise.reject(new Error("no saved decks")))}
      />,
    );
    await screen.findByTestId("game");

    const handCard = screen.getByTestId("hand-card-h1");
    expect(handCard.querySelector(".cf"), "task 6's card face").not.toBeNull();
    expect(handCard, "task 7's yellow glow, from the worker's view").toHaveAttribute("data-condition-active", "true");
    expect(handCard, "task 7's green glow, from the worker's legal list").toHaveAttribute("data-glow", "ready");
    expect(screen.getByTestId("board"), "task 7's drag to play").toHaveAttribute("data-drag", "on");
    expect(screen.getByTestId("fx-layer"), "task 1's effects").toHaveAttribute("data-fx", "on");
    expect(screen.getByTestId("audio-toggle"), "task 2's sound").toBeInTheDocument();
    expect(screen.getByTestId("settings-open-game"), "task 7's settings").toBeInTheDocument();
  });
});

// R265: both mulligans open at once against the real core.

describe("R265 the practice mulligan: the human and the AI answer in either order", () => {
  function realHost(): PracticeHost {
    return createPracticeHost({ forceInThread: true, env: { now: () => 0, budget: AI_GATE_BUDGET } });
  }

  const BOOT = { timeout: 20_000 };

  async function mulliganPicker(): Promise<HTMLElement> {
    return screen.findByTestId("prompt-modal", {}, BOOT);
  }

  async function gameBegun(): Promise<void> {
    await waitFor(() => {
      expect(screen.getByTestId("board")).toHaveAttribute("data-phase", "main");
    }, BOOT);
    expect(screen.queryByTestId("mulligan-waiting")).toBeNull();
    expect(screen.queryByTestId("prompt-modal")).toBeNull();
  }

  it("R265 the AI answers its own mulligan while the human is still choosing, and the human's Ready then starts the game", { timeout: 60_000 }, async () => {
    // The human is seated first, and the AI still does not wait for it.
    visit("?seed=r265-ai-first&difficulty=easy&deck=random&seat=p1");
    render(
      <PracticeRoute
        hostFactory={realHost}
        pacing={PRACTICE_PACING_FAST}
        account={ANONYMOUS}
        loadDecks={vi.fn(() => Promise.reject(new Error("no saved decks")))}
      />,
    );
    const picker = await mulliganPicker();
    expect(picker).toHaveAttribute("data-prompt-kind", "mulligan");

    await screen.findByTestId("mulligan-opponent-ready", {}, BOOT);
    expect(screen.getByTestId("mulligan-opponent-status")).toHaveAttribute("data-ready", "true");
    expect(screen.getByTestId("prompt-modal")).toHaveAttribute("data-prompt-kind", "mulligan");
    expect(screen.getByTestId("prompt-submit")).toHaveTextContent("Ready");

    fireEvent.click(screen.getByTestId("prompt-submit"));
    await gameBegun();
    expect(screen.queryByTestId(T.error)).toBeNull();
  });

  it("R265 the human answers first, waits with its hand marked, and the AI's answer starts the game", { timeout: 60_000 }, async () => {
    visit("?seed=r265-human-first&difficulty=easy&deck=random&seat=p2");
    // A voice line holds the AI step so the human is first. The hold watches the board, so the
    // line is spoken through a stub audio engine: the board marks its own Game root from mount.
    let speaking = true;
    const listeners = new Set<() => void>();
    const say = (on: boolean): void => {
      speaking = on;
      for (const listener of [...listeners]) listener();
    };
    const engine: AudioEngine = {
      state: () => "running",
      unlock: () => undefined,
      preloadVoices: () => undefined,
      addVoices: () => undefined,
      showCards: () => undefined,
      setBusy: () => undefined,
      log: () => [],
      clearLog: () => undefined,
      contextsCreated: () => 1,
      speaking: () => speaking,
      subscribeSpeaking: (listener) => {
        listeners.add(listener);
        return () => {
          listeners.delete(listener);
        };
      },
      musicOutput: () => null,
      sfxOutput: () => null,
      subscribeState: () => () => undefined,
      dispose: () => undefined,
      playSfx: () => true,
      playVoice: () => true,
      playEffect: () => true,
      scope: () => ({ state: () => "running", playSfx: () => true, playVoice: () => true, playEffect: () => true, playPickup: () => true, close: () => say(false) }),
      playPickup: () => true,
    };
    setAudioEngineForTests(engine);
    onTestFinished(() => {
      setAudioEngineForTests(null);
    });
    render(
      <PracticeRoute
        hostFactory={realHost}
        pacing={{ firstActionMs: 0, actionGapMs: 0, promptAnswerMs: 0 }}
        account={ANONYMOUS}
        loadDecks={vi.fn(() => Promise.reject(new Error("no saved decks")))}
      />,
    );
    const picker = await mulliganPicker();
    expect(picker).toHaveAttribute("data-prompt-kind", "mulligan");
    expect(screen.getByTestId("game")).toHaveAttribute("data-speaking", "true");
    expect(screen.getByTestId("mulligan-opponent-status")).toHaveAttribute("data-ready", "false");
    expect(screen.queryByTestId("mulligan-opponent-ready")).toBeNull();

    const options = screen.getAllByTestId(/^prompt-option-/);
    const first = options[0];
    if (first === undefined) throw new Error("the mulligan offered no card");
    const returned = first.getAttribute("data-testid")?.slice("prompt-option-".length) ?? "";
    fireEvent.click(first);
    fireEvent.click(screen.getByTestId("prompt-submit"));

    const waiting = await screen.findByTestId("mulligan-waiting", {}, BOOT);
    expect(waiting).toHaveTextContent("Your opponent is choosing…");
    expect(waiting).toHaveAttribute("data-returning", "1");
    expect(screen.getByTestId(`mulligan-waiting-card-${returned}`)).toHaveAttribute("data-verdict", "redraw");
    expect(screen.queryByTestId("prompt-submit"), "nothing left to answer").toBeNull();

    act(() => {
      say(false);
    });
    await gameBegun();
    expect(screen.queryByTestId(`hand-card-${returned}`), "the returned card went back").toBeNull();
  });

  it("R668 a reload in the middle of a free game picks it up on the same state, against the real core", { timeout: 60_000 }, async () => {
    // One in-memory store stands in for IndexedDB across hosts.
    const saves = memorySaveStore();
    const host = (): PracticeHost =>
      createPracticeHost({ forceInThread: true, env: { now: () => 0, budget: AI_GATE_BUDGET, saves } });
    const route = (): ReturnType<typeof render> =>
      render(
        <PracticeRoute
          hostFactory={host}
          pacing={PRACTICE_PACING_FAST}
          account={ANONYMOUS}
          loadDecks={vi.fn(() => Promise.reject(new Error("no saved decks")))}
        />,
      );

    // Human first leaves no pending AI step after both mulligans. (Issue #3996's costs re-dealt `r658-reload`'s
    // random decks into a game whose AI moves before the snapshot, so the seed moved on, and again when the
    // Felinors vs Humans release, #5222, re-dealt `r658-reload-2`'s.)
    visit("?seed=r658-reload-4&difficulty=medium&deck=random&seat=p1");
    route();
    await mulliganPicker();
    fireEvent.click(screen.getByTestId("prompt-submit"));
    await gameBegun();
    const before = await window.__jackiohPractice?.snapshot();
    expect(before?.log.map((action) => action.type), "both mulligans are in").toEqual(["mulligan", "mulligan"]);

    cleanup();
    visit("");
    route();
    await screen.findByTestId("game", {}, BOOT);
    expect(screen.getByTestId("hero-opponent")).toHaveTextContent("AI · Medium");
    await gameBegun();
    const after = await window.__jackiohPractice?.snapshot();
    expect(after?.hash).toBe(before?.hash);
    expect(after?.log).toEqual(before?.log);
  });

  it("R8807000 Resume after a failed pickup boots a fresh host and brings the game back on its saved turn", { timeout: 60_000 }, async () => {
    const saves = memorySaveStore();
    const hostOn = (store: PracticeSaveStore): PracticeHost =>
      createPracticeHost({ forceInThread: true, env: { now: () => 0, budget: AI_GATE_BUDGET, saves: store } });
    const route = (factory: () => PracticeHost): ReturnType<typeof render> =>
      render(
        <PracticeRoute
          hostFactory={factory}
          pacing={PRACTICE_PACING_FAST}
          account={ANONYMOUS}
          loadDecks={vi.fn(() => Promise.reject(new Error("no saved decks")))}
        />,
      );

    visit("?seed=r658-reload-4&difficulty=medium&deck=random&seat=p1");
    route(() => hostOn(saves));
    await mulliganPicker();
    fireEvent.click(screen.getByTestId("prompt-submit"));
    await gameBegun();
    const before = await window.__jackiohPractice?.snapshot();

    cleanup();
    visit("");
    // The reload: the first worker finds storage it cannot read, and the next one reads it.
    const unread: PracticeSaveStore = { ...memorySaveStore(), unread: () => true };
    const factory = vi.fn<() => PracticeHost>(() => hostOn(saves)).mockImplementationOnce(() => hostOn(unread));
    route(factory);
    await screen.findByTestId(T.resumeUnopened, {}, BOOT);
    expect(factory).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByTestId(T.resume));
    await screen.findByTestId("game", {}, BOOT);
    await gameBegun();
    expect(factory).toHaveBeenCalledTimes(2);
    expect(screen.queryByTestId(T.resumeUnopened)).toBeNull();
    const after = await window.__jackiohPractice?.snapshot();
    expect(after?.hash).toBe(before?.hash);
    expect(after?.log).toEqual(before?.log);
  });
});

// R321: tutorial progress on an active account.
describe("R321 /tutorial keeps an active account's tutorial progress level with the device's", () => {
  const [first, second] = TUTORIAL_LESSONS.map((each) => each.id);

  /** R320: account progress merges completed lessons as `PUT /api/tutorial` does. */
  function tutorialAccount(completed: string[]): TutorialAccountApi & { load: Mock; save: Mock } {
    let stored: TutorialAccountProgress = { completed, hiddenChoice: null };
    return {
      load: vi.fn(() => Promise.resolve(structuredClone(stored))),
      save: vi.fn((_token: string, body: TutorialAccountProgress) => {
        stored = { completed: [...new Set([...stored.completed, ...body.completed])].sort(), hiddenChoice: body.hiddenChoice };
        return Promise.resolve(structuredClone(stored));
      }),
    };
  }

  beforeEach(() => {
    __resetTutorialProgressForTests();
    visit("", "/tutorial");
  });

  afterEach(() => {
    __resetTutorialProgressForTests();
  });

  it("R321 the path shows the account's lessons, and a lesson this device won goes up with them", async () => {
    if (first === undefined || second === undefined) throw new Error("the tutorial has two lessons");
    markLessonComplete(first);
    const account = tutorialAccount([second]);
    renderRoute(routeHost(), {
      account: readyAccount("active"),
      loadDecks: vi.fn(() => Promise.resolve(decksResponse(null))),
      tutorialAccount: account,
    });

    await waitFor(() => {
      expect(screen.getByTestId(tutorialTestid.lesson(second))).toHaveAttribute("data-status", "completed");
    });
    expect(screen.getByTestId(tutorialTestid.lesson(first))).toHaveAttribute("data-status", "completed");
    expect(account.load).toHaveBeenCalledWith("tok-1");
    await waitFor(() => {
      expect(account.save).toHaveBeenCalledWith("tok-1", { completed: [first, second], hiddenChoice: null });
    });
  });

  it("R321 an anonymous visitor or a pending account asks the account nothing, and the path is the device's", async () => {
    if (first === undefined) throw new Error("the tutorial has a lesson");
    markLessonComplete(first);
    for (const account of [ANONYMOUS, readyAccount("pending")]) {
      const tutorial = tutorialAccount([]);
      renderRoute(routeHost(), { account, tutorialAccount: tutorial });
      await settle({ ticks: 10 });
      expect(screen.getByTestId(tutorialTestid.lesson(first))).toHaveAttribute("data-status", "completed");
      expect(tutorial.load).not.toHaveBeenCalled();
      expect(tutorial.save).not.toHaveBeenCalled();
      cleanup();
    }
    expect(fetchSpy).not.toHaveBeenCalled();
    expect(readTutorialProgress().completed).toEqual([first]);
  });

  it("R321 an account that cannot be reached leaves the path and the lessons as the device has them", async () => {
    if (first === undefined) throw new Error("the tutorial has a lesson");
    markLessonComplete(first);
    const unreachable: TutorialAccountApi = {
      load: vi.fn(() => Promise.reject(new TypeError("Failed to fetch"))),
      save: vi.fn(() => Promise.reject(new TypeError("Failed to fetch"))),
    };
    renderRoute(routeHost(), {
      account: readyAccount("active"),
      loadDecks: vi.fn(() => Promise.resolve(decksResponse(null))),
      tutorialAccount: unreachable,
    });
    await settle({ ticks: 10 });

    expect(unreachable.load).toHaveBeenCalledTimes(1);
    expect(screen.getByTestId(tutorialTestid.path)).toBeInTheDocument();
    expect(screen.getByTestId(tutorialTestid.lesson(first))).toHaveAttribute("data-status", "completed");
  });
});

// R2102000, R2291000: the lethal hint of every game against the practice AI.

describe("R2102000 the lethal hint", () => {
  afterEach(() => {
    __resetSettingsForTests();
  });

  function shown(): boolean {
    return screen.queryByTestId("lethal-hint") !== null && screen.getByTestId("game").getAttribute("data-lethal-hint") === "true";
  }

  function dark(): boolean {
    return screen.queryByTestId("lethal-hint") === null && !screen.getByTestId("game").hasAttribute("data-lethal-hint");
  }

  it("R2102000 an Easy game whose snapshot says lethal shows the line and marks the board", async () => {
    visit("?seed=lethal1&difficulty=easy&deck=random&seat=p1");
    renderRoute(routeHost({ lethalHint: true }));
    await screen.findByTestId("game");
    expect(shown()).toBe(true);
    expect(screen.getByTestId("lethal-hint")).toHaveTextContent("You have lethal");
  });

  it("R2102000 an Easy game whose snapshot says nothing shows nothing", async () => {
    visit("?seed=lethal2&difficulty=easy&deck=random&seat=p1");
    renderRoute(routeHost());
    await screen.findByTestId("game");
    expect(dark()).toBe(true);
  });

  it("R2291000 Medium and Hard show it when the snapshot says lethal, and nothing when it does not", async () => {
    for (const difficulty of ["medium", "hard"] as const) {
      visit(`?seed=lethal3&difficulty=${difficulty}&deck=random&seat=p1`);
      renderRoute(routeHost({ lethalHint: true }));
      await screen.findByTestId("game");
      expect(shown(), difficulty).toBe(true);
      cleanup();

      renderRoute(routeHost());
      await screen.findByTestId("game");
      expect(dark(), difficulty).toBe(true);
      cleanup();
    }
  });

  it("R2291000 a sandbox game shows it when the snapshot says lethal", async () => {
    const host = routeHost({ lethalHint: true });
    renderRoute(host);
    await settle({ ticks: 10 });

    fireEvent.click(screen.getByTestId(practiceTestid.sandbox));
    fireEvent.click(screen.getByTestId(T.start));
    await screen.findByTestId("game");
    expect(host.starts()[0]?.sandbox).toBe(true);
    expect(shown()).toBe(true);
  });

  it("R2291000 a tutorial lesson shows it when the snapshot says lethal, and nothing when it does not", async () => {
    visit(`?lesson=${TUTORIAL_LESSONS[0]?.id ?? ""}`);
    renderRoute(routeHost({ lethalHint: true }));
    await screen.findByTestId("game");
    await waitFor(() => {
      expect(shown()).toBe(true);
    });
    cleanup();

    visit(`?lesson=${TUTORIAL_LESSONS[0]?.id ?? ""}`);
    renderRoute(routeHost());
    await screen.findByTestId("game");
    expect(dark()).toBe(true);
  });

  it("R2102000 the Lethal hint setting turns it off and on again live", async () => {
    writeSettings({ lethalHint: false });
    visit("?seed=lethal4&difficulty=easy&deck=random&seat=p1");
    renderRoute(routeHost({ lethalHint: true }));
    await screen.findByTestId("game");
    expect(dark()).toBe(true);

    act(() => {
      writeSettings({ lethalHint: true });
    });
    expect(shown()).toBe(true);

    act(() => {
      writeSettings({ lethalHint: false });
    });
    expect(dark()).toBe(true);
  });

  it("R2291000 the Lethal hint setting hides it live at Medium, at Hard and in a lesson", async () => {
    for (const [name, search] of [
      ["medium", "?seed=lethal5&difficulty=medium&deck=random&seat=p1"],
      ["hard", "?seed=lethal5&difficulty=hard&deck=random&seat=p1"],
      ["a lesson", `?lesson=${TUTORIAL_LESSONS[0]?.id ?? ""}`],
    ] as const) {
      visit(search);
      renderRoute(routeHost({ lethalHint: true }));
      await screen.findByTestId("game");
      await waitFor(() => {
        expect(shown(), name).toBe(true);
      });

      act(() => {
        writeSettings({ lethalHint: false });
      });
      expect(dark(), name).toBe(true);

      act(() => {
        writeSettings({ lethalHint: true });
      });
      expect(shown(), name).toBe(true);
      cleanup();
    }
  });
});

describe("R9589000 a practice worker that never loaded", () => {
  const LEFT: PracticeStartConfig = { seed: "gone1", difficulty: "medium", humanSeat: "p1", deck: { kind: "random" } };

  beforeEach(() => {
    vi.mocked(reloadPage).mockClear();
  });

  /** The route on its own host, whose practice worker the test drives. */
  function renderOnWorkers(): ReturnType<typeof practiceWorkers> {
    const workers = practiceWorkers();
    renderRoute(routeHost(), { hostFactory: createPracticeHost });
    return workers;
  }

  it("R9589000 the failure screen offers Reload, and Try again builds a new worker", async () => {
    visit("?seed=gone1&difficulty=easy&deck=random&seat=p1");
    stubDeployedBuild("current");
    const workers = renderOnWorkers();
    await settle({ ticks: 10 });
    act(() => {
      must(workers()[0], "the first worker").fail();
    });
    expect(await screen.findByTestId(T.error)).toHaveTextContent("reload the page");
    expect(reloadPage).not.toHaveBeenCalled();

    fireEvent.click(screen.getByTestId(practiceTestid.reload));
    expect(reloadPage).toHaveBeenCalledTimes(1);

    fireEvent.click(screen.getByTestId(practiceTestid.retry));
    await settle({ ticks: 10 });
    expect(workers()).toHaveLength(2);
    expect(requestsOf(must(workers()[1], "the second worker")).map((request) => request.type)).toEqual(["start"]);
  });

  it("R9589000 a pickup whose worker is gone after an update reloads, and the game is not marked saved", async () => {
    window.localStorage.setItem(PRACTICE_RESUME_STORAGE_KEY, JSON.stringify(LEFT));
    stubDeployedBuild("stale");
    const workers = renderOnWorkers();
    await settle({ ticks: 10 });
    const worker = must(workers()[0], "the first worker");
    expect(requestsOf(worker).map((request) => request.type)).toEqual(["resume"]);
    act(() => {
      worker.fail();
    });
    await waitFor(() => {
      expect(reloadPage).toHaveBeenCalledTimes(1);
    });
    await settle({ ticks: 10 });

    expect(screen.getByTestId(T.loading)).toBeInTheDocument();
    expect(screen.queryByTestId(T.setup)).toBeNull();
    expect(screen.queryByTestId(T.error)).toBeNull();
    expect(readPracticeResumeState()).toEqual({ config: LEFT, saved: false });
  });
});
