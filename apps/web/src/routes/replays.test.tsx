// R768000 (#768): `/replays`, the recent games: the device's practice games and, signed in, the
// account's online games a page at a time. R970000: an owed consent screen comes before the online half.
// R1141000: a watchable row downloads as one JSON file, which opens again in the player or is refused (#1160).
// R5125000: an Infinite Assault fight is kept with them, named by its level and enemy.

import { readFileSync } from "node:fs";
import { faceTestid } from "../profile/ProfileFace.tsx";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { AI_GATE_BUDGET } from "@jackioh/ai";
import { CATALOG_VERSION } from "@jackioh/cards";
import { AI_DIFFICULTY, HUMAN_HANDICAP } from "@jackioh/engine/config";
import { REPLAY_PAGE_STEPS } from "@jackioh/engine/config";
import type { AssaultFightSetup } from "@jackioh/run";
import type { PlayerId } from "@jackioh/shared";
import { TERMS_VERSION } from "@jackioh/server-config";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { consentTestid } from "../auth/testids.ts";
import { INSPECT_SHEET } from "../cards/inspect/testids.ts";
import { testid } from "../game/contract.ts";
import type { SeatPortraits } from "../game/contract.ts";
import type { DuosReplaySteps } from "../duos/DuosReplay.tsx";
import { duosReplayJson, duosReplayJsonFile } from "../duos/download.ts";
import { duosTestid } from "../duos/testids.ts";
import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { API_UNREACHABLE_MESSAGE, ApiRequestError, ApiUnreachableError, getMe, getReplaySteps, getReplays, postConsent } from "../net/api.ts";
import type { OnlineReplayListing } from "../net/api.ts";
import { documentTitleFor, screenNameFor } from "../net/head.ts";
import { navigate, paths, replayPath } from "../net/navigate.ts";
import { automatedTestid } from "../bots/testids.ts";
import { E2E_SESSION_STORAGE_KEY } from "../net/session.ts";
import type { PracticeDriverEnv } from "../practice/driver.ts";
import { PRACTICE_PRESETS } from "../practice/decks.ts";
import { createPracticeHost } from "../practice/host.ts";
import type { PracticeHost } from "../practice/host.ts";
import { memorySaveStore } from "../practice/saveStore.ts";
import type { PracticeSaveStore } from "../practice/saveStore.ts";
import { replayTestid } from "../replay/ReplayPlayer.tsx";
import { REPLAY_JSON_MAX_BYTES, REPLAY_JSON_MAX_STEPS } from "../replay/config.ts";
import { REPLAY_JSON_FORMAT, REPLAY_JSON_VERSION, practiceGame, replayJsonFile } from "../replay/download.ts";
import type { ReplayJson } from "../replay/download.ts";
import { expectLoadFailed } from "../test/failed.ts";
import { expectEmptyState } from "../test/empty.ts";
import { duosView } from "../test/fixtures.ts";
import { pressBack } from "../test/history.ts";
import { fakeReplaySource, foldedReplaySteps } from "../test/replay.ts";
import { savedReplay } from "../test/savedReplay.ts";
import { isRecord } from "../wire/json.ts";
import { expectSkeleton } from "../test/skeleton.ts";
import { expectOnePageTitle } from "../test/pageTitle.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { ReplaysRoute, replaysTestid } from "./replays.tsx";

vi.mock("../net/api.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../net/api.ts")>();
  return { ...actual, getMe: vi.fn(), getReplays: vi.fn(), getReplaySteps: vi.fn(), postConsent: vi.fn() };
});

const TOKEN = "e2e-token-p1";
const ENV: PracticeDriverEnv = { now: () => 0, dev: true, budget: AI_GATE_BUDGET };
const HUMAN: PlayerId = "p2";
const steps = foldedReplaySteps();

const hosts: PracticeHost[] = [];

/** A host over `saves`, as the route makes its own: in this thread, with the device's kept games. */
function hostOn(saves: PracticeSaveStore): PracticeHost {
  const host = createPracticeHost({ forceInThread: true, env: { ...ENV, saves } });
  hosts.push(host);
  return host;
}

/** A store holding one finished practice game: started (dealt `portraits`, if given) and conceded at once. */
async function storeWithGame(portraits?: SeatPortraits): Promise<PracticeSaveStore> {
  const saves = memorySaveStore();
  const host = hostOn(saves);
  await host.request({
    type: "start",
    config: { seed: "replays-list", difficulty: "easy", humanSeat: HUMAN, deck: { kind: "random" }, ...(portraits === undefined ? {} : { portraits }) },
  });
  const done = await host.request({ type: "act", action: { type: "concede" } });
  if (done.type !== "snapshot" || done.snapshot.view.result === null) throw new Error("the conceded game did not end");
  return saves;
}

/** R5125000: a store holding one finished Infinite Assault fight, level 7 against Rogue Model, conceded at once. */
async function storeWithAssaultFight(): Promise<PracticeSaveStore> {
  const [human, enemy] = PRACTICE_PRESETS.map((preset) => [...preset.cards]);
  if (human === undefined || enemy === undefined) throw new Error("two practice presets are needed");
  const setup: AssaultFightSetup = {
    seed: "replays-assault-L7-A1",
    humanDeck: human,
    humanHandicap: { ...HUMAN_HANDICAP, deckSize: human.length },
    enemyDeck: enemy,
    enemyHandicap: { ...AI_DIFFICULTY.easy, deckSize: enemy.length },
    enemyMarks: [{ index: 0, radiant: true, upgrades: 1 }],
    enemySets: [],
    level: {
      level: 7,
      enemy: "Rogue Model",
      doctrine: null,
      commander: null,
      escalations: [],
      upgrades: [],
      rarities: [enemy.length, 0, 0, 0, 0],
      deck: enemy,
      marks: [],
      handicap: { ...AI_DIFFICULTY.easy, deckSize: enemy.length },
    },
  };
  const saves = memorySaveStore();
  const host = hostOn(saves);
  await host.request({ type: "start", config: { seed: setup.seed, difficulty: "easy", humanSeat: "p1", deck: { kind: "random" }, assault: setup } });
  const done = await host.request({ type: "act", action: { type: "concede" } });
  if (done.type !== "snapshot" || done.snapshot.view.result === null) throw new Error("the conceded fight did not end");
  return saves;
}

function renderRoute(saves: PracticeSaveStore): void {
  render(<ReplaysRoute hostFactory={() => hostOn(saves)} />);
}

function listing(over: Partial<OnlineReplayListing> = {}): OnlineReplayListing {
  return {
    matchId: "m-1",
    mode: "bo1",
    endedAt: 0,
    seat: "p1",
    result: "win",
    turns: steps[steps.length - 1]?.turn ?? 0,
    steps: steps.length,
    portraits: { p1: "vanilla", p2: "vanilla" },
    opponent: { profileId: "profile-p2", username: "rival" },
    ...over,
  };
}

function signIn(owed: { termsOwed?: boolean } = {}): void {
  window.localStorage.setItem(E2E_SESSION_STORAGE_KEY, JSON.stringify({ accessToken: TOKEN }));
  vi.mocked(getMe).mockResolvedValue({
    profile: { id: "profile-p1", status: "active" },
    needsInviteCode: false,
    emailVerified: true,
    currentMatchId: null,
    email: "player@example.test",
    ...owed,
  } as Awaited<ReturnType<typeof getMe>>);
}

function serveSteps(portraits?: SeatPortraits): void {
  vi.mocked(getReplaySteps).mockImplementation((_token, matchId, from, count) =>
    Promise.resolve({
      matchId,
      from,
      steps: steps.slice(from, from + Math.min(count, REPLAY_PAGE_STEPS)),
      total: steps.length,
      ...(portraits === undefined ? {} : { portraits }),
    }),
  );
}

/** R3976000: the portrait each hero of the board on screen wears, the viewer's first. */
function heroPortraits(): (string | null)[] {
  return (["you", "opponent"] as const).map(
    (side) => screen.getByTestId(testid.hero(side)).querySelector(".hero-portrait")?.getAttribute("data-portrait") ?? null,
  );
}

/** A promise and its resolve, so a test chooses when a page of the list lands. */
function held<T>(): { promise: Promise<T>; resolve: (value: T) => void } {
  let resolve: (value: T) => void = () => undefined;
  const promise = new Promise<T>((done) => {
    resolve = done;
  });
  return { promise, resolve };
}

type ReplayList = Awaited<ReturnType<typeof getReplays>>;

/** The gate hears this tab's session change through `storage` (R194): `token`, now `profileId`'s. */
function switchSession(token: string, profileId: string): void {
  vi.mocked(getMe).mockResolvedValue({
    profile: { id: profileId, status: "active" },
    needsInviteCode: false,
    emailVerified: true,
    currentMatchId: null,
    email: "player@example.test",
  } as Awaited<ReturnType<typeof getMe>>);
  window.localStorage.setItem(E2E_SESSION_STORAGE_KEY, JSON.stringify({ accessToken: token }));
  window.dispatchEvent(new StorageEvent("storage", { key: E2E_SESSION_STORAGE_KEY }));
}

/** R4619000: `/replays` with `/play` the page before it, where a Back off the list lands. */
function arriveFromPlay(): void {
  window.history.replaceState(null, "", paths.play);
  window.history.pushState(null, "", paths.replays);
}

beforeEach(() => {
  window.localStorage.clear();
  window.history.replaceState(null, "", paths.replays);
});

afterEach(() => {
  cleanup();
  resetLocaleForTests();
  for (const host of hosts.splice(0)) host.dispose();
  vi.clearAllMocks();
  window.localStorage.clear();
});

describe("R768000 /replays", () => {
  it("R768000 lists the device's practice games and opens one; Back returns to the list", async () => {
    renderRoute(await storeWithGame());
    const row = await screen.findByTestId(replaysTestid.practice(1));
    expect(row).toHaveTextContent(/^Loss · Practice · \d+ turns? · /u);
    expect(screen.getByTestId(replaysTestid.signIn)).toHaveTextContent("Sign in to watch your online games again.");
    expect(getReplays).not.toHaveBeenCalled();

    fireEvent.click(within(row).getByRole("button", { name: "Watch" }));
    const player = await screen.findByTestId(replayTestid.player);
    await waitFor(() => expect(player).toHaveAttribute("data-step", "0"));
    expect(screen.queryByTestId(replaysTestid.practice(1))).toBeNull();
    expect(screen.getByTestId("game")).toHaveAttribute("data-replay", "true");

    fireEvent.click(screen.getByTestId(replayTestid.back));
    expect(await screen.findByTestId(replaysTestid.practice(1))).toBeInTheDocument();
    expect(screen.queryByTestId(replayTestid.player)).toBeNull();
  });

  it("R3223000 the list and an opened replay each have one visible h1, the PageTitle, and the lists are h2 section headings", async () => {
    renderRoute(await storeWithGame());
    const row = await screen.findByTestId(replaysTestid.practice(1));
    expectOnePageTitle("Replays");
    for (const section of screen.getAllByRole("heading", { level: 2 })) expect(section).toHaveClass("section-heading");

    fireEvent.click(within(row).getByRole("button", { name: "Watch" }));
    await screen.findByTestId(replayTestid.player);
    expectOnePageTitle("Replays");
  });

  it("R768000 says so when the device keeps no game", async () => {
    renderRoute(memorySaveStore());
    expect(await screen.findByTestId(replaysTestid.noPractice)).toHaveTextContent("Finish a practice game and it is kept here.");
  });

  it("R768000 signed in, lists the account's online games and opens one through getReplaySteps", async () => {
    signIn();
    serveSteps();
    const gone = listing({ matchId: "m-2", opponent: { profileId: "", username: "" }, mode: null, result: "loss" });
    vi.mocked(getReplays).mockResolvedValue({ replays: [listing(), gone], nextBefore: null });
    renderRoute(memorySaveStore());

    const first = await screen.findByTestId(replaysTestid.online("m-1"));
    expect(getReplays).toHaveBeenCalledWith(TOKEN);
    expect(first).toHaveTextContent(/^Win · vs rival · Best of 1 · \d+ turns? · /u);
    expect(screen.getByTestId(replaysTestid.online("m-2"))).toHaveTextContent(/^Loss · vs a deleted account · \d+ turns?/u);
    expect(screen.queryByTestId(replaysTestid.signIn)).toBeNull();
    expect(screen.queryByTestId(replaysTestid.more)).toBeNull();

    fireEvent.click(within(first).getByRole("button", { name: "Watch" }));
    await waitFor(() => expect(screen.getByTestId(replayTestid.player)).toHaveAttribute("data-step", "0"));
    expect(getReplaySteps).toHaveBeenCalledWith(TOKEN, "m-1", 0, REPLAY_PAGE_STEPS);
  });

  it("R10039002 a past opponent's picture stands beside their name", async () => {
    signIn();
    const face = { picture: "picture-void", frame: "frame-ink" };
    const met = listing({ matchId: "m-2", opponent: { profileId: "profile-p3", username: "other", face } });
    vi.mocked(getReplays).mockResolvedValue({ replays: [listing(), met], nextBefore: null });
    renderRoute(memorySaveStore());
    const pictureIn = async (matchId: string): Promise<string | null> =>
      within(await screen.findByTestId(replaysTestid.online(matchId))).getByTestId(faceTestid).getAttribute("data-picture");
    expect(await pictureIn("m-1")).toBe("picture-standard");
    expect(await pictureIn("m-2")).toBe("picture-void");
  });

  it("R6371000 a game dealt in a format wears its badge, a drawn Random format as the one drawn; All sets none", async () => {
    signIn();
    serveSteps();
    vi.mocked(getReplays).mockResolvedValue({
      replays: [
        listing({ matchId: "m-core", mode: "random", format: "core" }),
        listing({ matchId: "m-drawn", mode: "random", format: "meditative" }),
        listing({ matchId: "m-all", mode: "random" }),
      ],
      nextBefore: null,
    });
    renderRoute(memorySaveStore());

    const core = await screen.findByTestId(replaysTestid.online("m-core"));
    expect(within(core).getByTestId(replaysTestid.format("m-core"))).toHaveTextContent("Core");
    expect(core).toHaveTextContent(/^Win · vs rival · All random Core · \d+ turns?/u);
    expect(screen.getByTestId(replaysTestid.format("m-drawn"))).toHaveTextContent("Meditative");
    expect(screen.queryByTestId(replaysTestid.format("m-all"))).toBeNull();
  });

  it("R3976000 a practice row's replay draws the portraits its summary holds", async () => {
    renderRoute(await storeWithGame({ p1: "gary", p2: "shredder" }));
    const row = await screen.findByTestId(replaysTestid.practice(1));
    fireEvent.click(within(row).getByRole("button", { name: "Watch" }));
    await waitFor(() => expect(screen.getByTestId(replayTestid.player)).toHaveAttribute("data-step", "0"));
    // The human sat at p2, so the viewer's hero is p2's.
    expect(heroPortraits()).toEqual(["shredder", "gary"]);
  });

  it("R3976000 an online row's replay draws the portraits its pages carry", async () => {
    signIn();
    const viewer = steps[0]?.view.viewer ?? "p1";
    serveSteps(viewer === "p1" ? { p1: "gary", p2: "shredder" } : { p1: "shredder", p2: "gary" });
    vi.mocked(getReplays).mockResolvedValue({ replays: [listing()], nextBefore: null });
    renderRoute(memorySaveStore());
    const row = await screen.findByTestId(replaysTestid.online("m-1"));
    fireEvent.click(within(row).getByRole("button", { name: "Watch" }));
    await waitFor(() => expect(screen.getByTestId(replayTestid.player)).toHaveAttribute("data-step", "0"));
    expect(heroPortraits()).toEqual(["gary", "shredder"]);
  });

  it("#3698 an online row's replay names its opponent, a deleted account when the name is gone", async () => {
    signIn();
    serveSteps();
    const gone = listing({ matchId: "m-2", opponent: { profileId: "", username: "" }, mode: null, result: "loss" });
    vi.mocked(getReplays).mockResolvedValue({ replays: [listing(), gone], nextBefore: null });
    renderRoute(memorySaveStore());

    for (const [matchId, name] of [
      ["m-1", "rival"],
      ["m-2", "a deleted account"],
    ] as const) {
      const row = await screen.findByTestId(replaysTestid.online(matchId));
      fireEvent.click(within(row).getByRole("button", { name: "Watch" }));
      await waitFor(() => expect(screen.getByTestId(replayTestid.player)).toHaveAttribute("data-step", "0"));
      expect(screen.getByTestId("hero-opponent").querySelector(".hero-seat")).toHaveTextContent(name);
      expect(screen.getByTestId("hero-you").querySelector(".hero-seat")).toHaveTextContent("You");
      fireEvent.click(screen.getByTestId(replayTestid.back));
    }
  });

  it("#3698 a practice row's replay labels the opponent AI", async () => {
    renderRoute(await storeWithGame());
    const row = await screen.findByTestId(replaysTestid.practice(1));
    fireEvent.click(within(row).getByRole("button", { name: "Watch" }));
    await waitFor(() => expect(screen.getByTestId(replayTestid.player)).toHaveAttribute("data-step", "0"));
    expect(screen.getByTestId("hero-opponent").querySelector(".hero-seat")).toHaveTextContent("AI");
  });

  it("R5125000 a kept Infinite Assault fight is listed by its level and enemy, and its replay names the enemy", async () => {
    renderRoute(await storeWithAssaultFight());
    const row = await screen.findByTestId(replaysTestid.practice(1));
    expect(row).toHaveTextContent(/^Loss · Infinite Assault · Level 7 · Rogue Model · \d+ turns? · /u);

    fireEvent.click(within(row).getByRole("button", { name: "Watch" }));
    await waitFor(() => expect(screen.getByTestId(replayTestid.player)).toHaveAttribute("data-step", "0"));
    expect(screen.getByTestId("hero-opponent").querySelector(".hero-seat")).toHaveTextContent("Rogue Model");
  });

  it("#6844 a row writes its level and its turns in the reader's digits", async () => {
    const restore = writeArabicDigits();
    try {
      renderRoute(await storeWithAssaultFight());
      const row = await screen.findByTestId(replaysTestid.practice(1));
      expect(row.textContent).toMatch(new RegExp(`Infinite Assault · Level ${arabicDigits(7)} · Rogue Model · [٠-٩]+ turns`, "u"));
    } finally {
      restore();
    }
  });

  it("R768000 shows older online games a page at a time", async () => {
    signIn();
    vi.mocked(getReplays)
      .mockResolvedValueOnce({ replays: [listing()], nextBefore: "0_m-1" })
      .mockResolvedValueOnce({ replays: [listing({ matchId: "m-older" })], nextBefore: null });
    renderRoute(memorySaveStore());

    await screen.findByTestId(replaysTestid.online("m-1"));
    fireEvent.click(screen.getByTestId(replaysTestid.more));
    expect(await screen.findByTestId(replaysTestid.online("m-older"))).toBeInTheDocument();
    expect(getReplays).toHaveBeenLastCalledWith(TOKEN, "0_m-1");
    expect(screen.getByTestId(replaysTestid.online("m-1"))).toBeInTheDocument();
    expect(screen.queryByTestId(replaysTestid.more)).toBeNull();
  });

  it("R768000 a page of older games that fails keeps the list and its button, says why, and the button tries again", async () => {
    signIn();
    vi.mocked(getReplays)
      .mockResolvedValueOnce({ replays: [listing()], nextBefore: "0_m-1" })
      .mockRejectedValueOnce(new ApiUnreachableError(new TypeError("Failed to fetch")))
      .mockResolvedValueOnce({ replays: [listing({ matchId: "m-older" })], nextBefore: null });
    renderRoute(memorySaveStore());
    await screen.findByTestId(replaysTestid.online("m-1"));
    fireEvent.click(screen.getByTestId(replaysTestid.more));

    const failed = await screen.findByTestId(replaysTestid.moreFailed);
    expect(failed).toHaveTextContent(API_UNREACHABLE_MESSAGE);
    expect(failed).toBe(screen.getByRole("alert"));
    expect(screen.getByTestId(replaysTestid.online("m-1"))).toBeInTheDocument();
    expect(screen.getByTestId(replaysTestid.more)).toBeEnabled();
    expect(screen.getByTestId(replaysTestid.more)).toHaveTextContent("Show older games");

    fireEvent.click(screen.getByTestId(replaysTestid.more));
    expect(await screen.findByTestId(replaysTestid.online("m-older"))).toBeInTheDocument();
    expect(screen.getByTestId(replaysTestid.online("m-1"))).toBeInTheDocument();
    expect(getReplays).toHaveBeenCalledTimes(3);
    expect(getReplays).toHaveBeenLastCalledWith(TOKEN, "0_m-1");
    expect(screen.queryByTestId(replaysTestid.moreFailed)).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
    expect(screen.queryByTestId(replaysTestid.more)).toBeNull();
  });

  it("R768000 a failed page of older games says why in the reader's language", async () => {
    await setLocale("zh-CN");
    signIn();
    vi.mocked(getReplays)
      .mockResolvedValueOnce({ replays: [listing()], nextBefore: "0_m-1" })
      .mockRejectedValueOnce(new ApiUnreachableError(new TypeError("Failed to fetch")));
    renderRoute(memorySaveStore());
    await screen.findByTestId(replaysTestid.online("m-1"));
    fireEvent.click(screen.getByTestId(replaysTestid.more));

    expect(await screen.findByTestId(replaysTestid.moreFailed)).toHaveTextContent(
      "无法连接 JackiOh。请检查网络连接后重试。",
    );
    expect(screen.getByTestId(replaysTestid.online("m-1"))).toBeInTheDocument();
  });

  it("R768000 a list that could not be read says why in the reader's language", async () => {
    await setLocale("zh-CN");
    signIn();
    vi.mocked(getReplays).mockRejectedValue(new ApiUnreachableError(new TypeError("Failed to fetch")));
    renderRoute(memorySaveStore());
    // R7364000
    const failed = await screen.findByTestId(replaysTestid.onlineError);
    expect(failed).toHaveTextContent("你的在线对局未能加载。");
    expect(failed).toHaveTextContent("无法连接 JackiOh。请检查网络连接后重试。");
  });

  it("R768000 says why a game cannot be shown and keeps its Watch button off", async () => {
    signIn();
    vi.mocked(getReplays).mockResolvedValue({ replays: [listing({ unavailable: "earlier_patch" })], nextBefore: null });
    renderRoute(memorySaveStore());

    const row = await screen.findByTestId(replaysTestid.online("m-1"));
    expect(row).toHaveTextContent("This game was played on an earlier patch.");
    expect(within(row).getByRole("button", { name: "Watch" })).toBeDisabled();
  });

  it("R768000 names a list the server refused", async () => {
    signIn();
    vi.mocked(getReplays).mockRejectedValue(new ApiRequestError(429, { code: "rate_limited", message: "Too many requests" }));
    renderRoute(memorySaveStore());
    // R7364000
    const failed = await screen.findByTestId(replaysTestid.onlineError);
    expect(failed).toHaveTextContent("Too many requests from this account or network.");
    expect(failed).toHaveTextContent("Error 429");
  });

  it("R2108000 the device's games wait behind a skeleton, and none kept offers Play vs AI", async () => {
    renderRoute(memorySaveStore());
    expectSkeleton(screen.getByText("Loading the games kept on this device…"), "rows");
    const root = expectEmptyState(await screen.findByTestId(replaysTestid.noPractice));
    const link = within(root).getByText("Play against the AI");
    expect(link).toHaveAttribute("href", paths.practice);
  });

  it("R2108000 signed in with no online game kept, the empty state offers Find a match", async () => {
    signIn();
    vi.mocked(getReplays).mockResolvedValue({ replays: [], nextBefore: null });
    renderRoute(memorySaveStore());
    const root = expectEmptyState(await screen.findByTestId(replaysTestid.noOnline));
    const link = within(root).getByText("Find a match");
    expect(link).toHaveAttribute("href", paths.play);
  });
});

describe("R4619000 Back closes a replay open on /replays", () => {
  /** The device's practice game, opened by its row's Watch from a `/replays` that `/play` is under. */
  async function watchPractice(): Promise<HTMLElement> {
    arriveFromPlay();
    renderRoute(await storeWithGame());
    const row = await screen.findByTestId(replaysTestid.practice(1));
    fireEvent.click(within(row).getByRole("button", { name: "Watch" }));
    const player = await screen.findByTestId(replayTestid.player);
    await waitFor(() => expect(player).toHaveAttribute("data-step", "0"));
    return player;
  }

  it("R4619000 one Back closes a practice row's replay and keeps the list and the address; a second Back leaves /replays", async () => {
    await watchPractice();

    await pressBack();
    expect(await screen.findByTestId(replaysTestid.practice(1))).toBeInTheDocument();
    expect(screen.queryByTestId(replayTestid.player)).toBeNull();
    expect(window.location.pathname).toBe(paths.replays);

    await pressBack();
    expect(window.location.pathname).toBe(paths.play);
  });

  it("R4619000 one Back closes an online row's replay", async () => {
    arriveFromPlay();
    signIn();
    serveSteps();
    vi.mocked(getReplays).mockResolvedValue({ replays: [listing()], nextBefore: null });
    renderRoute(memorySaveStore());
    const row = await screen.findByTestId(replaysTestid.online("m-1"));
    fireEvent.click(within(row).getByRole("button", { name: "Watch" }));
    await waitFor(() => expect(screen.getByTestId(replayTestid.player)).toHaveAttribute("data-step", "0"));

    await pressBack();
    expect(await screen.findByTestId(replaysTestid.online("m-1"))).toBeInTheDocument();
    expect(screen.queryByTestId(replayTestid.player)).toBeNull();
    expect(window.location.pathname).toBe(paths.replays);
  });

  it("R4619000 a replay closed by its corner arrow leaves no extra step: one Back then leaves /replays", async () => {
    await watchPractice();
    fireEvent.click(screen.getByTestId(replayTestid.back));
    expect(await screen.findByTestId(replaysTestid.practice(1))).toBeInTheDocument();

    await pressBack();
    expect(window.location.pathname).toBe(paths.play);
  });
});

describe("R194 a replay open on /replays reads its pages with the session", () => {
  it("R194 a replay left open keeps its place and loads on after the session renews", async () => {
    signIn();
    serveSteps();
    vi.mocked(getReplays).mockResolvedValue({ replays: [listing()], nextBefore: null });
    renderRoute(memorySaveStore());
    const row = await screen.findByTestId(replaysTestid.online("m-1"));
    fireEvent.click(within(row).getByRole("button", { name: "Watch" }));
    const player = await screen.findByTestId(replayTestid.player);
    fireEvent.click(await screen.findByTestId(replayTestid.forwardStep));
    await waitFor(() => expect(player).toHaveAttribute("data-step", "1"));
    // The opening page and the one prefetched after it; a later one is not asked for yet.
    await waitFor(() => expect(getReplaySteps).toHaveBeenCalledTimes(2));

    switchSession("e2e-token-p1-renewed", "profile-p1");
    await waitFor(() => expect(getReplays).toHaveBeenCalledTimes(2));
    fireEvent.click(screen.getByTestId(replayTestid.end));

    await waitFor(() => expect(player).toHaveAttribute("data-step", String(steps.length - 1)));
    expect(screen.getByTestId(replayTestid.player)).toBe(player);
    const calls = vi.mocked(getReplaySteps).mock.calls;
    expect(calls.slice(0, 2).map((call) => call[0])).toEqual([TOKEN, TOKEN]);
    expect(calls.length).toBeGreaterThan(2);
    expect(new Set(calls.slice(2).map((call) => call[0]))).toEqual(new Set(["e2e-token-p1-renewed"]));
  });
});

describe("R768000 leaving a replay returns to the list where it was left", () => {
  /** The list's scrolling box: a new element each time the list is drawn again. */
  function box(): HTMLElement {
    const found = screen.getByTestId(replaysTestid.root).querySelector<HTMLElement>(".one-screen__body");
    if (found === null) throw new Error("the list has no scrolling box");
    return found;
  }

  async function watch(rowId: string): Promise<void> {
    fireEvent.click(within(await screen.findByTestId(rowId)).getByRole("button", { name: "Watch" }));
    const player = await screen.findByTestId(replayTestid.player);
    await waitFor(() => expect(player).toHaveAttribute("data-step", "0"));
  }

  const arrow = (): void => {
    fireEvent.click(screen.getByTestId(replayTestid.back));
  };

  it("R768000 closing an online replay by its arrow puts the list back where it was, the older games still listed", async () => {
    signIn();
    serveSteps();
    vi.mocked(getReplays)
      .mockResolvedValueOnce({ replays: [listing()], nextBefore: "0_m-1" })
      .mockResolvedValueOnce({ replays: [listing({ matchId: "m-older" })], nextBefore: null });
    renderRoute(memorySaveStore());
    await screen.findByTestId(replaysTestid.online("m-1"));
    fireEvent.click(screen.getByTestId(replaysTestid.more));
    await screen.findByTestId(replaysTestid.online("m-older"));
    box().scrollTop = 400;

    await watch(replaysTestid.online("m-older"));
    arrow();
    expect(screen.getByTestId(replaysTestid.online("m-1"))).toBeInTheDocument();
    expect(screen.getByTestId(replaysTestid.online("m-older"))).toBeInTheDocument();
    expect(box().scrollTop).toBe(400);
    expect(getReplays).toHaveBeenCalledTimes(2);
  });

  it("R768000 closing a practice replay by its arrow or by Back puts the list back where it was", async () => {
    arriveFromPlay();
    renderRoute(await storeWithGame());
    await screen.findByTestId(replaysTestid.practice(1));
    box().scrollTop = 250;
    await watch(replaysTestid.practice(1));
    arrow();
    expect(box().scrollTop).toBe(250);

    box().scrollTop = 120;
    await watch(replaysTestid.practice(1));
    await pressBack();
    expect(screen.getByTestId(replaysTestid.practice(1))).toBeInTheDocument();
    expect(box().scrollTop).toBe(120);
  });

  it("R768000 in a short window the page's own scroll is put back", async () => {
    renderRoute(await storeWithGame());
    await screen.findByTestId(replaysTestid.practice(1));
    vi.stubGlobal("scrollY", 600);
    const scrollTo = vi.spyOn(window, "scrollTo");
    try {
      await watch(replaysTestid.practice(1));
      vi.stubGlobal("scrollY", 0);
      arrow();
      expect(scrollTo).toHaveBeenLastCalledWith(0, 600);
    } finally {
      scrollTo.mockRestore();
      vi.unstubAllGlobals();
    }
  });

  it("R768000 a fresh /replays starts at the top", async () => {
    const saves = await storeWithGame();
    renderRoute(saves);
    await screen.findByTestId(replaysTestid.practice(1));
    box().scrollTop = 300;
    await watch(replaysTestid.practice(1));
    arrow();
    cleanup();

    renderRoute(saves);
    await screen.findByTestId(replaysTestid.practice(1));
    expect(box().scrollTop).toBe(0);
  });
});

describe("R970000 /replays and the consent screen", () => {
  it("R970000 an account that owes the terms sees the practice half, and its online half only once it agrees", async () => {
    signIn({ termsOwed: true });
    vi.mocked(getReplays).mockResolvedValue({ replays: [listing()], nextBefore: null });
    vi.mocked(postConsent).mockImplementation(() => {
      signIn();
      return Promise.resolve({ ageCheckOwed: false, termsOwed: false });
    });
    renderRoute(await storeWithGame());

    expect(await screen.findByTestId(replaysTestid.practice(1))).toBeInTheDocument();
    const owed = await screen.findByTestId(replaysTestid.consent);
    expect(owed).toHaveTextContent("Agree to the Terms of service and the Privacy policy to see your online games.");
    expect(getReplays).not.toHaveBeenCalled();
    expect(screen.queryByTestId(replaysTestid.sharedWithMe)).toBeNull();
    expect(screen.queryByTestId(replaysTestid.online("m-1"))).toBeNull();

    fireEvent.click(within(owed).getByRole("button", { name: "Continue" }));
    expect(await screen.findByTestId(consentTestid.changed)).toBeInTheDocument();
    // Unticked, nothing is sent.
    fireEvent.click(screen.getByTestId(consentTestid.submit));
    expect(postConsent).not.toHaveBeenCalled();
    fireEvent.click(screen.getByTestId(consentTestid.agree));
    fireEvent.click(screen.getByTestId(consentTestid.submit));

    expect(await screen.findByTestId(replaysTestid.online("m-1"))).toBeInTheDocument();
    expect(postConsent).toHaveBeenCalledWith(TOKEN, { termsVersion: TERMS_VERSION });
    expect(getReplays).toHaveBeenCalledWith(TOKEN);
    expect(screen.getByTestId(replaysTestid.sharedWithMe)).toBeInTheDocument();
    expect(screen.queryByTestId(replaysTestid.consent)).toBeNull();
    expect(screen.getByTestId(replaysTestid.practice(1))).toBeInTheDocument();
  });

  it("R970000 an account that owes nothing is not asked", async () => {
    signIn({ termsOwed: false });
    vi.mocked(getReplays).mockResolvedValue({ replays: [listing()], nextBefore: null });
    renderRoute(memorySaveStore());
    expect(await screen.findByTestId(replaysTestid.online("m-1"))).toBeInTheDocument();
    expect(screen.queryByTestId(replaysTestid.consent)).toBeNull();
  });
});

describe("R768000 a route a production build keeps", () => {
  const SRC = join(dirname(fileURLToPath(import.meta.url)), "..");

  it("R768000 is named in every build and lazily loaded by main.tsx, and the GIF code stays on demand", () => {
    vi.stubEnv("MODE", "production");
    expect(screenNameFor(paths.replays)).toBe("Replays");
    expect(documentTitleFor(paths.replays)).toMatch(/^Replays · /u);
    vi.unstubAllEnvs();

    const chunks = readFileSync(join(SRC, "routes/chunks.tsx"), "utf8");
    expect(chunks).toContain('replays: routeChunk(() => import("./replays.tsx")),');
    const main = readFileSync(join(SRC, "main.tsx"), "utf8");
    expect(main).toContain("const ReplaysRoute = routeChunks.replays.Screen;");
    expect(main).not.toContain("DevReplaysRoute");
    // The player imports the export's module only for its type; the code itself is an `import()`.
    const share = readFileSync(join(SRC, "replay/ShareGif.tsx"), "utf8");
    expect(share).toMatch(/import type \* as Gif from "\.\/gif\/export\.ts";/u);
    expect(share).toContain('await import("./gif/export.ts")');
  });
});

describe("R7362001 /replays is one of the menus", () => {
  const SRC = join(dirname(fileURLToPath(import.meta.url)), "..");
  const css = readFileSync(join(SRC, "routes/replays.css"), "utf8").replace(/\/\*[\s\S]*?\*\//gu, " ");

  it("R7362001 the tavern's one-screen page, Open replay JSON a button in its page header that opens the file picker", async () => {
    const click = vi.spyOn(HTMLInputElement.prototype, "click").mockImplementation(() => undefined);
    renderRoute(memorySaveStore());
    await screen.findByTestId(replaysTestid.noPractice);
    const root = screen.getByTestId(replaysTestid.root);
    expect(root).toHaveClass("app-shell", "tavern", "one-screen");
    const open = screen.getByTestId(replaysTestid.openButton);
    expect(open.tagName).toBe("BUTTON");
    expect(open).toHaveClass("button-secondary");
    expect(open).toHaveTextContent("Open replay JSON");
    expect(open.closest('[data-testid="page-header"]')).not.toBeNull();
    // The browser's own file input is never drawn: the button opens it.
    const input = screen.getByTestId<HTMLInputElement>(replaysTestid.openFile);
    expect(input).toHaveAttribute("hidden");
    await waitFor(() => expect(open).toBeEnabled());
    fireEvent.click(open);
    expect(click).toHaveBeenCalledTimes(1);
    expect(click.mock.contexts[0]).toBe(input);
    click.mockRestore();
  });

  it("R7362001 signed out, the way to sign in is the empty state's button to the sign-in page, not a link in a sentence", async () => {
    renderRoute(memorySaveStore());
    const empty = expectEmptyState(await screen.findByTestId(replaysTestid.signIn));
    const action = within(empty).getByTestId(replaysTestid.signInAction);
    expect(action).toHaveClass("button-secondary");
    expect(action).toHaveTextContent(/^Sign in$/u);
    expect(action).toHaveAttribute("href", paths.login);
    expect(empty.querySelectorAll("a")).toHaveLength(1);
  });

  it("R7362001 the sheet keeps no column of its own and no breakpoint: a row's words and buttons wrap at any width", () => {
    expect(css).not.toMatch(/max-width:\s*\d+px|@media/u);
    for (const rule of css.split("}")) {
      if (!rule.includes("{")) continue;
      expect(rule.slice(0, rule.indexOf("{")), "every rule is the tavern's /replays").toContain(".tavern.app-shell.replays");
    }
    const row = css.slice(css.indexOf(".replays__row {"));
    expect(row.slice(0, row.indexOf("}"))).toContain("flex-wrap: wrap;");
    const actions = css.slice(css.indexOf(".replays__actions {"));
    expect(actions.slice(0, actions.indexOf("}"))).toContain("flex-wrap: wrap;");
  });
});

describe("R1141000 Download JSON", () => {
  /** The files handed to the browser's downloads, by the name each was saved under. */
  let saved: File[];

  beforeEach(() => {
    saved = [];
    Object.defineProperty(URL, "createObjectURL", {
      configurable: true,
      value: vi.fn((file: File) => {
        saved.push(file);
        return "blob:jackioh-replay";
      }),
    });
    Object.defineProperty(URL, "revokeObjectURL", { configurable: true, value: vi.fn() });
    vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => undefined);
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  async function savedJson(): Promise<{ file: File; text: string; json: ReplayJson }> {
    await waitFor(() => expect(saved).toHaveLength(1));
    const file = saved[0];
    if (file === undefined) throw new Error("nothing was saved");
    const { text, json } = await savedReplay(file);
    return { file, text, json: json as ReplayJson };
  }

  it("R1141000 a practice row saves every step of its game, in order, and nothing of its setup", async () => {
    renderRoute(await storeWithGame());
    const row = await screen.findByTestId(replaysTestid.practice(1));
    expect(within(row).getByRole("button", { name: "Watch" }).previousElementSibling).toBe(
      screen.getByTestId(replaysTestid.download("practice-1")),
    );
    fireEvent.click(screen.getByTestId(replaysTestid.download("practice-1")));

    const { file, text, json } = await savedJson();
    expect(file.name).toBe("jackioh-replay-practice-1.json.gz");
    expect(file.type).toBe("application/gzip");
    expect(Object.keys(json).sort()).toEqual(["catalogVersion", "format", "game", "savedAt", "steps", "version"]);
    expect(json).toMatchObject({ format: REPLAY_JSON_FORMAT, version: REPLAY_JSON_VERSION, catalogVersion: CATALOG_VERSION });
    expect(json.game).toMatchObject({ kind: "practice", game: 1, result: "loss", steps: json.steps.length });
    expect(Object.keys(json.game).sort()).toEqual(["endedAt", "game", "kind", "portraits", "result", "steps", "turns"]);
    expect(json.steps.map((step) => step.step)).toEqual(json.steps.map((_, index) => index));
    expect(json.steps.at(-1)?.view.result).not.toBeNull();
    // The game's seed and setup stay in the worker (CLAUDE.md rule 7).
    expect(text).not.toContain("replays-list");
    expect(text).not.toMatch(/"(seed|log|decks|handicaps|state)":/u);
    expect(text).not.toMatch(/"(profileId|accountId)":/u);
    await waitFor(() => expect(screen.getByTestId(replaysTestid.download("practice-1"))).toHaveTextContent("Download JSON"));
  });

  it("R1141000 an online row saves the server's steps and the match id, never the opponent's account", async () => {
    signIn();
    serveSteps();
    vi.mocked(getReplays).mockResolvedValue({ replays: [listing()], nextBefore: null });
    renderRoute(memorySaveStore());
    const row = await screen.findByTestId(replaysTestid.online("m-1"));
    expect(within(row).getByRole("button", { name: "Watch" }).previousElementSibling).toBe(
      screen.getByTestId(replaysTestid.download("online-m-1")),
    );
    fireEvent.click(screen.getByTestId(replaysTestid.download("online-m-1")));

    const { file, text, json } = await savedJson();
    expect(file.name).toBe("jackioh-replay-m-1.json.gz");
    expect(json.steps).toEqual(steps);
    expect(json.game).toEqual({
      kind: "online",
      matchId: "m-1",
      mode: "bo1",
      seat: "p1",
      endedAt: 0,
      result: "win",
      turns: listing().turns,
      steps: steps.length,
      portraits: { p1: "vanilla", p2: "vanilla" },
    });
    expect(text).not.toContain("rival");
    expect(text).not.toContain("profile-p2");
    expect(text).not.toMatch(/"(seed|log|decks|handicaps|state)":/u);
    expect(text).not.toMatch(/"(profileId|accountId)":/u);
    expect(getReplaySteps).toHaveBeenCalledWith(TOKEN, "m-1", 0, REPLAY_PAGE_STEPS);
    expect(getReplaySteps).toHaveBeenCalledWith(TOKEN, "m-1", REPLAY_PAGE_STEPS, REPLAY_PAGE_STEPS);
  });

  it("R1141000 a row this build cannot show offers no download", async () => {
    signIn();
    vi.mocked(getReplays).mockResolvedValue({ replays: [listing({ unavailable: "rules_changed" })], nextBefore: null });
    renderRoute(memorySaveStore());
    await screen.findByTestId(replaysTestid.online("m-1"));
    expect(screen.queryByTestId(replaysTestid.download("online-m-1"))).toBeNull();
  });

  it("R1141000 a page that cannot be had saves nothing and says why on the row", async () => {
    signIn();
    vi.mocked(getReplaySteps).mockRejectedValueOnce(new ApiRequestError(410, { code: "gone", message: "purged" }));
    vi.mocked(getReplays).mockResolvedValue({ replays: [listing()], nextBefore: null });
    renderRoute(memorySaveStore());
    const row = await screen.findByTestId(replaysTestid.online("m-1"));
    fireEvent.click(screen.getByTestId(replaysTestid.download("online-m-1")));

    expect(await within(row).findByTestId(replaysTestid.downloadFailed("online-m-1"))).toHaveTextContent("This replay has expired.");
    expect(saved).toEqual([]);
    expect(screen.getByTestId(replaysTestid.download("online-m-1"))).toBeEnabled();
  });

  it("#6465 a failed Download JSON follows a later language switch", async () => {
    signIn();
    vi.mocked(getReplaySteps).mockRejectedValueOnce(new ApiRequestError(410, { code: "gone", message: "purged" }));
    vi.mocked(getReplays).mockResolvedValue({ replays: [listing()], nextBefore: null });
    renderRoute(memorySaveStore());
    await screen.findByTestId(replaysTestid.online("m-1"));
    fireEvent.click(screen.getByTestId(replaysTestid.download("online-m-1")));

    const failed = replaysTestid.downloadFailed("online-m-1");
    expect(await screen.findByTestId(failed)).toHaveTextContent("This replay has expired.");
    await setLocale("zh-CN");
    expect(screen.getByTestId(failed)).toHaveTextContent("这个回放已过期。");
  });
});

describe("R1141000 Open replay JSON", () => {
  /** The file a download of a practice game makes: `replayJsonFile` over the folded steps. */
  function downloaded(portraits: SeatPortraits = { p1: "vanilla", p2: "vanilla" }): Promise<File> {
    const game = practiceGame({
      game: 1,
      endedAt: 0,
      result: "loss",
      turns: steps[steps.length - 1]?.turn ?? 0,
      steps: steps.length,
      portraits,
    });
    return replayJsonFile(game, fakeReplaySource(steps), 0);
  }

  /** The route, unsigned, over a device that keeps no game, once its card data is read and the input is ready. */
  async function openInput(): Promise<HTMLInputElement> {
    renderRoute(memorySaveStore());
    await screen.findByTestId(replaysTestid.noPractice);
    const input = screen.getByTestId<HTMLInputElement>(replaysTestid.openFile);
    await waitFor(() => expect(input).toBeEnabled());
    return input;
  }

  function choose(input: HTMLInputElement, file: File): void {
    fireEvent.change(input, { target: { files: [file] } });
  }

  it("R1141000 a file saved by replayJsonFile opens with its steps in order and turns to move by", async () => {
    const input = await openInput();
    expect(screen.getByLabelText("Open replay JSON")).toBe(input);
    choose(input, await downloaded());

    const player = await screen.findByTestId(replayTestid.player);
    await waitFor(() => expect(player).toHaveAttribute("data-step", "0"));
    expect(screen.queryByTestId(replaysTestid.root)).toBeNull();
    // No match id, so no share with a friend.
    expect(screen.queryByText("Share with a friend")).toBeNull();

    fireEvent.click(screen.getByTestId(replayTestid.forwardStep));
    await waitFor(() => expect(player).toHaveAttribute("data-step", "1"));
    const secondTurn = steps.findIndex((step) => step.turn !== steps[0]?.turn);
    expect(secondTurn).toBeGreaterThan(1);
    fireEvent.click(screen.getByTestId(replayTestid.forwardTurn));
    await waitFor(() => expect(player).toHaveAttribute("data-step", String(secondTurn)));
    fireEvent.click(screen.getByTestId(replayTestid.backTurn));
    await waitFor(() => expect(player).toHaveAttribute("data-step", "0"));
    fireEvent.click(screen.getByTestId(replayTestid.end));
    await waitFor(() => expect(player).toHaveAttribute("data-step", String(steps.length - 1)));

    fireEvent.click(screen.getByTestId(replayTestid.back));
    expect(await screen.findByTestId(replaysTestid.root)).toBeInTheDocument();
    expect(screen.queryByTestId(replayTestid.player)).toBeNull();
    expect(screen.queryByTestId(replaysTestid.openFailed)).toBeNull();
    // The input was emptied, so the same file can be chosen again.
    expect(screen.getByTestId<HTMLInputElement>(replaysTestid.openFile).value).toBe("");
  });

  it("R768000 a replay opened from a file returns to the same place in the list", async () => {
    const input = await openInput();
    const box = (): HTMLElement | null => screen.getByTestId(replaysTestid.root).querySelector<HTMLElement>(".one-screen__body");
    const before = box();
    if (before === null) throw new Error("the list has no scrolling box");
    before.scrollTop = 300;
    choose(input, await downloaded());
    await screen.findByTestId(replayTestid.player);
    fireEvent.click(screen.getByTestId(replayTestid.back));
    expect(box()).not.toBe(before);
    expect(box()?.scrollTop).toBe(300);
  });

  it("R3976000 a downloaded file draws the portraits it holds, and a file without them draws vanilla", async () => {
    const viewer = steps[0]?.view.viewer ?? "p1";
    const input = await openInput();
    choose(input, await downloaded(viewer === "p1" ? { p1: "gary", p2: "shredder" } : { p1: "shredder", p2: "gary" }));
    await waitFor(() => expect(screen.getByTestId(replayTestid.player)).toHaveAttribute("data-step", "0"));
    expect(heroPortraits()).toEqual(["gary", "shredder"]);
    fireEvent.click(screen.getByTestId(replayTestid.back));
    await screen.findByTestId(replaysTestid.root);

    // An older file, written before its game named portraits and before files were packed: plain JSON.
    const { json } = await savedReplay(await downloaded({ p1: "gary", p2: "shredder" }));
    if (!isRecord(json.game)) throw new Error("the file holds no game");
    delete json.game.portraits;
    const older = new File([JSON.stringify(json)], "older.json", { type: "application/json" });
    const again = screen.getByTestId<HTMLInputElement>(replaysTestid.openFile);
    await waitFor(() => expect(again).toBeEnabled());
    choose(again, older);
    await waitFor(() => expect(screen.getByTestId(replayTestid.player)).toHaveAttribute("data-step", "0"));
    expect(heroPortraits()).toEqual(["vanilla", "vanilla"]);
  });

  it("#6465 a refused replay file follows a later language switch", async () => {
    const input = await openInput();
    choose(input, new File(["{ not json"], "replay.json"));

    expect(await screen.findByTestId(replaysTestid.openFailed)).toHaveTextContent("This file isn't a JackiOh replay file.");
    await setLocale("zh-CN");
    expect(screen.getByTestId(replaysTestid.openFailed)).toHaveTextContent("这个文件不是 JackiOh 回放文件。");
  });

  it("R1141000 invalid, stale and over-limit files refuse before mounting", async () => {
    const input = await openInput();
    const file = (over: Record<string, unknown>): File =>
      new File(
        [JSON.stringify({ format: REPLAY_JSON_FORMAT, version: REPLAY_JSON_VERSION, catalogVersion: CATALOG_VERSION, savedAt: 0, game: {}, steps, ...over })],
        "replay.json",
      );
    const gap = [steps[0], steps[2]];
    const refused: [File, string][] = [
      [new File(["{ not json"], "replay.json"), "This file isn't a JackiOh replay file."],
      [file({ format: "jackioh-deck" }), "This replay file uses an unsupported format."],
      [file({ version: 999 }), "This replay file uses an unsupported format."],
      [file({ catalogVersion: "v0.0.0" }), "This replay file is from another patch and can't be opened here."],
      [file({ steps: gap }), "This file isn't a JackiOh replay file."],
      [file({ steps: Array.from({ length: REPLAY_JSON_MAX_STEPS + 1 }, (_, step) => ({ step, turn: 0, view: {} })) }), "This replay file is too big to open."],
      [new File(["x".repeat(REPLAY_JSON_MAX_BYTES + 1)], "replay.json"), "This replay file is too big to open."],
    ];
    for (const [bad, sentence] of refused) {
      choose(input, bad);
      await waitFor(() => expect(screen.getByTestId(replaysTestid.openFailed)).toHaveTextContent(sentence));
      await waitFor(() => expect(input).toBeEnabled());
      expect(screen.queryByTestId(replayTestid.player)).toBeNull();
      expect(screen.getByTestId(replaysTestid.root)).toBeInTheDocument();
    }
    // A good file after the refusals opens, and the sentence is gone from the list it returns to.
    choose(input, await downloaded());
    expect(await screen.findByTestId(replayTestid.player)).toBeInTheDocument();
    fireEvent.click(screen.getByTestId(replayTestid.back));
    await screen.findByTestId(replaysTestid.root);
    expect(screen.queryByTestId(replaysTestid.openFailed)).toBeNull();
  });

  const DUOS_STEPS: DuosReplaySteps = [duosView(0), duosView(1), duosView(1), duosView(2, { outcome: "win", winner: "b", reason: "concede" })];

  it("R1242000 a co-op file opens on the co-op replay player, offers no download and makes no request", async () => {
    const input = await openInput();
    const fetching = vi.spyOn(globalThis, "fetch");
    choose(input, await duosReplayJsonFile(DUOS_STEPS));

    const player = await screen.findByTestId(duosTestid.replay);
    await waitFor(() => expect(player).toHaveAttribute("data-step", "0"));
    expect(screen.queryByTestId(duosTestid.replayDownload)).toBeNull();

    fireEvent.click(screen.getByTestId(replayTestid.forwardTurn));
    await waitFor(() => expect(player).toHaveAttribute("data-step", "1"));
    fireEvent.click(screen.getByTestId(replayTestid.end));
    await waitFor(() => expect(player).toHaveAttribute("data-step", "3"));

    expect(getReplays).not.toHaveBeenCalled();
    expect(getReplaySteps).not.toHaveBeenCalled();
    expect(fetching.mock.calls.map(([url]) => String(url)).filter((url) => url.includes("/api/"))).toEqual([]);
    fetching.mockRestore();

    fireEvent.click(screen.getByTestId(replayTestid.back));
    expect(await screen.findByTestId(replaysTestid.root)).toBeInTheDocument();
    expect(screen.queryByTestId(duosTestid.replay)).toBeNull();
    expect(screen.getByTestId<HTMLInputElement>(replaysTestid.openFile).value).toBe("");
  });

  it("R4619000 one Back closes a co-op replay opened from a file", async () => {
    arriveFromPlay();
    const input = await openInput();
    choose(input, await duosReplayJsonFile(DUOS_STEPS));
    await screen.findByTestId(duosTestid.replay);

    await pressBack();
    expect(await screen.findByTestId(replaysTestid.root)).toBeInTheDocument();
    expect(screen.queryByTestId(duosTestid.replay)).toBeNull();
    expect(window.location.pathname).toBe(paths.replays);
  });

  it("R4619000 a card's sheet open over a replay closes on the first Back, and the replay on the next", async () => {
    arriveFromPlay();
    const input = await openInput();
    choose(input, await downloaded());
    const player = await screen.findByTestId(replayTestid.player);
    await waitFor(() => expect(player).toHaveAttribute("data-step", "0"));
    fireEvent.click(screen.getByTestId(replayTestid.forwardTurn));
    await waitFor(() => expect(player).not.toHaveAttribute("data-step", "0"));

    const face = screen.getByTestId("hand-you").querySelector<HTMLElement>('[data-testid^="hand-card-"][aria-keyshortcuts]');
    if (face === null) throw new Error("the replay's hand shows no card to inspect");
    fireEvent.keyDown(face, { key: "i" });
    expect(await screen.findByTestId(INSPECT_SHEET)).toBeInTheDocument();

    await pressBack();
    expect(screen.queryByTestId(INSPECT_SHEET)).toBeNull();
    expect(screen.getByTestId(replayTestid.player)).toBeInTheDocument();

    await pressBack();
    expect(await screen.findByTestId(replaysTestid.root)).toBeInTheDocument();
    expect(screen.queryByTestId(replayTestid.player)).toBeNull();
    expect(window.location.pathname).toBe(paths.replays);
  });

  it("R1242000 malformed, wrong-version, wrong-catalog, oversized and over-step co-op files refuse before mounting", async () => {
    const input = await openInput();
    const base = duosReplayJson(DUOS_STEPS);
    const file = (over: Record<string, unknown>): File =>
      new File([JSON.stringify({ ...base, ...over })], "jackioh-duos-replay.json");
    const refused: [File, string][] = [
      [new File(["{ not json"], "jackioh-duos-replay.json"), "This file isn't a JackiOh replay file."],
      [file({ version: 999 }), "This replay file uses an unsupported format."],
      [file({ catalogVersion: "v0.0.0" }), "This replay file is from another patch and can't be opened here."],
      [file({ seat: "p1" }), "This file isn't a JackiOh replay file."],
      [file({ steps: base.steps.filter((_, index) => index !== 1) }), "This file isn't a JackiOh replay file."],
      [
        file({
          steps: Array.from({ length: REPLAY_JSON_MAX_STEPS + 1 }, (_, step) => ({ step, round: 0, view: { seat: "a1", round: 0 } })),
        }),
        "This replay file is too big to open.",
      ],
      [
        new File([`${JSON.stringify(base)}${" ".repeat(REPLAY_JSON_MAX_BYTES)}`], "jackioh-duos-replay.json"),
        "This replay file is too big to open.",
      ],
    ];
    for (const [bad, sentence] of refused) {
      choose(input, bad);
      await waitFor(() => expect(screen.getByTestId(replaysTestid.openFailed)).toHaveTextContent(sentence));
      await waitFor(() => expect(input).toBeEnabled());
      expect(screen.queryByTestId(duosTestid.replay)).toBeNull();
      expect(screen.getByTestId(replaysTestid.root)).toBeInTheDocument();
    }
    // A good file after the refusals opens.
    choose(input, await duosReplayJsonFile(DUOS_STEPS));
    expect(await screen.findByTestId(duosTestid.replay)).toBeInTheDocument();
  });

  it("R1141000 opening makes no API request and keeps nothing of the file in storage", async () => {
    const input = await openInput();
    const fetching = vi.spyOn(globalThis, "fetch");
    const writing = vi.spyOn(Storage.prototype, "setItem");
    choose(input, await downloaded());
    const player = await screen.findByTestId(replayTestid.player);
    await waitFor(() => expect(player).toHaveAttribute("data-step", "0"));
    fireEvent.click(screen.getByTestId(replayTestid.forwardStep));
    await waitFor(() => expect(player).toHaveAttribute("data-step", "1"));

    expect(getReplays).not.toHaveBeenCalled();
    expect(getReplaySteps).not.toHaveBeenCalled();
    // The board's music is fetched as on any board; nothing is sent to the API.
    expect(fetching.mock.calls.map(([url]) => String(url)).filter((url) => url.includes("/api/"))).toEqual([]);
    // The board saves its own music rotation as on any board; nothing of the file or its steps is kept.
    const written = writing.mock.calls.map(([key, value]) => `${key}=${value}`);
    expect(written.filter((entry) => /jackioh-replay|replay\.json|catalogVersion|"step"/u.test(entry))).toEqual([]);
    vi.restoreAllMocks();
  });
});

describe("#1568 Try again on /replays", () => {
  it("#1568 a device list that could not be read offers Try again, which asks a new worker and lists the games", async () => {
    const saves = await storeWithGame();
    let made = 0;
    const broken: PracticeHost = {
      request: () => Promise.reject(new Error("the practice worker failed")),
      dispose: () => undefined,
    };
    render(
      <ReplaysRoute
        hostFactory={() => {
          made += 1;
          return made === 1 ? broken : hostOn(saves);
        }}
      />,
    );

    // R7364000
    const failed = expectLoadFailed(await screen.findByTestId(replaysTestid.practiceError), "The games on this device didn't load.");
    expect(failed).toHaveTextContent("the practice worker failed");
    expect(screen.getByTestId(replaysTestid.practiceRetry)).toBeInTheDocument();

    fireEvent.click(screen.getByTestId(replaysTestid.practiceRetry));
    expect(await screen.findByTestId(replaysTestid.practice(1))).toBeInTheDocument();
    expect(made).toBe(2);
    expect(screen.queryByTestId(replaysTestid.practiceError)).toBeNull();
    expect(screen.queryByTestId(replaysTestid.practiceRetry)).toBeNull();
  });

  it("#1568 an online list that could not be read offers Try again, which reads it again and lists the games", async () => {
    signIn();
    vi.mocked(getReplays)
      .mockRejectedValueOnce(new ApiUnreachableError(new TypeError("Failed to fetch")))
      .mockResolvedValueOnce({ replays: [listing()], nextBefore: null });
    renderRoute(memorySaveStore());

    const failed = expectLoadFailed(await screen.findByTestId(replaysTestid.onlineError), "Your online games didn't load.");
    expect(failed).toHaveTextContent(API_UNREACHABLE_MESSAGE);
    expect(screen.getByTestId(replaysTestid.onlineRetry)).toBeInTheDocument();

    fireEvent.click(screen.getByTestId(replaysTestid.onlineRetry));
    expect(await screen.findByTestId(replaysTestid.online("m-1"))).toBeInTheDocument();
    expect(getReplays).toHaveBeenCalledTimes(2);
    expect(screen.queryByTestId(replaysTestid.onlineError)).toBeNull();
    expect(screen.queryByTestId(replaysTestid.onlineRetry)).toBeNull();
  });
});

describe("#1691 Try again on /replays' account read", () => {
  it("#1691 an account that could not be read offers Try again, which lists the online games", async () => {
    signIn();
    vi.mocked(getMe).mockRejectedValueOnce(new ApiUnreachableError(new TypeError("Failed to fetch")));
    vi.mocked(getReplays).mockResolvedValue({ replays: [listing()], nextBefore: null });
    renderRoute(memorySaveStore());

    expect(await screen.findByTestId(replaysTestid.accountError)).toHaveTextContent(API_UNREACHABLE_MESSAGE);
    expect(screen.getByTestId(replaysTestid.accountRetry)).toBeEnabled();
    expect(getReplays).not.toHaveBeenCalled();

    fireEvent.click(screen.getByTestId(replaysTestid.accountRetry));
    expect(await screen.findByTestId(replaysTestid.online("m-1"))).toBeInTheDocument();
    expect(getMe).toHaveBeenCalledTimes(2);
    expect(screen.queryByTestId(replaysTestid.accountError)).toBeNull();
    expect(screen.queryByTestId(replaysTestid.accountRetry)).toBeNull();
  });

  it("#1691 a rate-limited account read holds Try again", async () => {
    signIn();
    vi.mocked(getMe).mockRejectedValue(
      new ApiRequestError(429, { code: "rate_limited", message: "slow down", details: { retryAfterMs: 60_000 } }),
    );
    renderRoute(memorySaveStore());

    expect(await screen.findByTestId(replaysTestid.accountError)).toHaveTextContent(/You can try again in \d+ s\./);
    const retry = screen.getByTestId(replaysTestid.accountRetry);
    expect(retry).toBeDisabled();
    expect(retry).toHaveTextContent(/Try again in \d+ s/);
  });
});

describe("recent games states 6533", () => {
  const OTHER_TOKEN = "e2e-token-p9";
  const RENEWED_TOKEN = "e2e-token-p1-renewed";

  it("R768000 the first page waits behind a skeleton and offers no older games", async () => {
    signIn();
    const first = held<ReplayList>();
    vi.mocked(getReplays).mockReturnValueOnce(first.promise);
    renderRoute(memorySaveStore());

    expectSkeleton(await screen.findByText("Loading your online games…"), "rows");
    expect(screen.queryByTestId(replaysTestid.more)).toBeNull();
    expect(screen.queryByTestId(replaysTestid.noOnline)).toBeNull();

    first.resolve({ replays: [listing()], nextBefore: null });
    expect(await screen.findByTestId(replaysTestid.online("m-1"))).toBeInTheDocument();
    expect(screen.queryByText("Loading your online games…")).toBeNull();
    expect(screen.queryByTestId(replaysTestid.more)).toBeNull();
  });

  it("R768000 a page of older games on its way holds the button off, and a second press asks for nothing", async () => {
    signIn();
    const older = held<ReplayList>();
    vi.mocked(getReplays)
      .mockResolvedValueOnce({ replays: [listing()], nextBefore: "0_m-1" })
      .mockReturnValueOnce(older.promise);
    renderRoute(memorySaveStore());
    await screen.findByTestId(replaysTestid.online("m-1"));
    expect(screen.getByTestId(replaysTestid.more)).toBeEnabled();

    fireEvent.click(screen.getByTestId(replaysTestid.more));
    const button = screen.getByTestId(replaysTestid.more);
    expect(button).toBeDisabled();
    expect(button).toHaveTextContent("Loading…");
    fireEvent.click(button);
    expect(getReplays).toHaveBeenCalledTimes(2);
    expect(screen.getByTestId(replaysTestid.online("m-1"))).toBeInTheDocument();

    older.resolve({ replays: [listing({ matchId: "m-older" })], nextBefore: "0_m-older" });
    expect(await screen.findByTestId(replaysTestid.online("m-older"))).toBeInTheDocument();
    expect(screen.getByTestId(replaysTestid.more)).toBeEnabled();
    expect(screen.getByTestId(replaysTestid.more)).toHaveTextContent("Show older games");
  });

  it("R768000 a page of older games that comes back empty keeps the list and takes the button away", async () => {
    signIn();
    vi.mocked(getReplays)
      .mockResolvedValueOnce({ replays: [listing()], nextBefore: "0_m-1" })
      .mockResolvedValueOnce({ replays: [], nextBefore: null });
    renderRoute(memorySaveStore());
    await screen.findByTestId(replaysTestid.online("m-1"));

    fireEvent.click(screen.getByTestId(replaysTestid.more));
    await waitFor(() => expect(screen.queryByTestId(replaysTestid.more)).toBeNull());
    expect(screen.getByTestId(replaysTestid.online("m-1"))).toBeInTheDocument();
    expect(screen.queryByTestId(replaysTestid.noOnline)).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("R768000 a first page asked before another account signed in never replaces that account's list", async () => {
    signIn();
    const stale = held<ReplayList>();
    vi.mocked(getReplays).mockImplementation((token) =>
      token === TOKEN ? stale.promise : Promise.resolve({ replays: [listing({ matchId: "m-other" })], nextBefore: null }),
    );
    renderRoute(memorySaveStore());
    await waitFor(() => expect(getReplays).toHaveBeenCalledWith(TOKEN));

    switchSession(OTHER_TOKEN, "profile-p9");
    expect(await screen.findByTestId(replaysTestid.online("m-other"))).toBeInTheDocument();
    stale.resolve({ replays: [listing({ matchId: "m-first" })], nextBefore: null });
    await stale.promise;
    await new Promise((settle) => setTimeout(settle, 0));
    expect(screen.queryByTestId(replaysTestid.online("m-first"))).toBeNull();
    expect(screen.getByTestId(replaysTestid.online("m-other"))).toBeInTheDocument();
  });

  it("R768000 another account signing in reads its own first page, the last account's rows shown until it lands", async () => {
    signIn();
    const other = held<ReplayList>();
    vi.mocked(getReplays).mockImplementation((token) =>
      token === TOKEN ? Promise.resolve({ replays: [listing({ matchId: "m-first" })], nextBefore: "0_m-first" }) : other.promise,
    );
    renderRoute(memorySaveStore());
    await screen.findByTestId(replaysTestid.online("m-first"));

    switchSession(OTHER_TOKEN, "profile-p9");
    await waitFor(() => expect(getReplays).toHaveBeenCalledWith(OTHER_TOKEN));
    // Unspecified: no skeleton between the two; the first account's row stays for the round trip.
    expect(screen.getByTestId(replaysTestid.online("m-first"))).toBeInTheDocument();

    other.resolve({ replays: [listing({ matchId: "m-other" })], nextBefore: null });
    expect(await screen.findByTestId(replaysTestid.online("m-other"))).toBeInTheDocument();
    expect(screen.queryByTestId(replaysTestid.online("m-first"))).toBeNull();
    expect(screen.queryByTestId(replaysTestid.more)).toBeNull();
  });

  it("R768000 a page of older games asked before another account signed in never puts the last account's rows back", async () => {
    signIn();
    const older = held<ReplayList>();
    vi.mocked(getReplays).mockImplementation((token, before) => {
      if (token !== TOKEN) return Promise.resolve({ replays: [listing({ matchId: "m-other" })], nextBefore: null });
      return before === undefined ? Promise.resolve({ replays: [listing({ matchId: "m-first" })], nextBefore: "0_m-first" }) : older.promise;
    });
    renderRoute(memorySaveStore());
    await screen.findByTestId(replaysTestid.online("m-first"));
    fireEvent.click(screen.getByTestId(replaysTestid.more));
    expect(getReplays).toHaveBeenLastCalledWith(TOKEN, "0_m-first");

    switchSession(OTHER_TOKEN, "profile-p9");
    expect(await screen.findByTestId(replaysTestid.online("m-other"))).toBeInTheDocument();
    older.resolve({ replays: [listing({ matchId: "m-older" })], nextBefore: null });
    await older.promise;
    await new Promise((settle) => setTimeout(settle, 0));

    expect(screen.queryByTestId(replaysTestid.online("m-first"))).toBeNull();
    expect(screen.queryByTestId(replaysTestid.online("m-older"))).toBeNull();
    expect(screen.getByTestId(replaysTestid.online("m-other"))).toBeInTheDocument();
  });

  it("R768000 a renewed token reads the first page again, and a page of older games asked before it is dropped", async () => {
    signIn();
    const older = held<ReplayList>();
    vi.mocked(getReplays).mockImplementation((token, before) => {
      if (token === RENEWED_TOKEN) return Promise.resolve({ replays: [listing({ matchId: "m-new" }), listing({ matchId: "m-first" })], nextBefore: "0_m-first" });
      return before === undefined ? Promise.resolve({ replays: [listing({ matchId: "m-first" })], nextBefore: "0_m-first" }) : older.promise;
    });
    renderRoute(memorySaveStore());
    await screen.findByTestId(replaysTestid.online("m-first"));
    fireEvent.click(screen.getByTestId(replaysTestid.more));

    switchSession(RENEWED_TOKEN, "profile-p1");
    expect(await screen.findByTestId(replaysTestid.online("m-new"))).toBeInTheDocument();
    older.resolve({ replays: [listing({ matchId: "m-older" })], nextBefore: null });
    await older.promise;
    await new Promise((settle) => setTimeout(settle, 0));

    expect(screen.getByTestId(replaysTestid.online("m-new"))).toBeInTheDocument();
    expect(screen.queryByTestId(replaysTestid.online("m-older"))).toBeNull();
    expect(screen.getByTestId(replaysTestid.more)).toBeEnabled();
    fireEvent.click(screen.getByTestId(replaysTestid.more));
    expect(getReplays).toHaveBeenLastCalledWith(RENEWED_TOKEN, "0_m-first");
  });
});

describe("R9056000 ?match= opens one online replay", () => {
  function follow(matchId: string): void {
    window.history.replaceState(null, "", replayPath(matchId));
  }

  function address(): string {
    return window.location.pathname + window.location.search;
  }

  async function opened(): Promise<HTMLElement> {
    const player = await screen.findByTestId(replayTestid.player);
    await waitFor(() => expect(player).toHaveAttribute("data-step", "0"));
    return player;
  }

  /** The account's list: `m-1`, then whatever `more` adds. */
  function serveList(...more: OnlineReplayListing[]): void {
    signIn();
    serveSteps();
    vi.mocked(getReplays).mockResolvedValue({ replays: [listing(), ...more], nextBefore: null });
  }

  it("R9056000 ?match= opens the game it names once the list is read, with the opponent's name on it", async () => {
    signIn();
    serveSteps();
    const first = held<ReplayList>();
    vi.mocked(getReplays).mockReturnValueOnce(first.promise);
    follow("m-2");
    renderRoute(memorySaveStore());

    await screen.findByText("Loading your online games…");
    expect(screen.queryByTestId(replayTestid.player)).toBeNull();

    first.resolve({ replays: [listing(), listing({ matchId: "m-2", opponent: { profileId: "profile-p3", username: "other" } })], nextBefore: null });
    await opened();
    expect(getReplaySteps).toHaveBeenCalledWith(TOKEN, "m-2", 0, REPLAY_PAGE_STEPS);
    expect(screen.getByTestId("hero-opponent").querySelector(".hero-seat")).toHaveTextContent("other");
  });

  it("R9056000 a renewed token reads the list again and does not open a closed replay, nor restart an open one", async () => {
    serveList();
    follow("m-1");
    renderRoute(memorySaveStore());
    const player = await opened();
    fireEvent.click(screen.getByTestId(replayTestid.forwardStep));
    await waitFor(() => expect(player).toHaveAttribute("data-step", "1"));

    switchSession("e2e-token-p1-renewed", "profile-p1");
    await waitFor(() => expect(getReplays).toHaveBeenCalledTimes(2));
    await act(() => new Promise<void>((settle) => setTimeout(settle, 0)));
    expect(screen.getByTestId(replayTestid.player)).toBe(player);
    expect(player).toHaveAttribute("data-step", "1");

    fireEvent.click(screen.getByTestId(replayTestid.back));
    await screen.findByTestId(replaysTestid.online("m-1"));
    switchSession("e2e-token-p1-renewed-again", "profile-p1");
    await waitFor(() => expect(getReplays).toHaveBeenCalledTimes(3));
    await act(() => new Promise<void>((settle) => setTimeout(settle, 0)));
    expect(screen.queryByTestId(replayTestid.player)).toBeNull();
  });

  it("R9056000 closing it leaves the address at /replays, and the same link opens it again", async () => {
    serveList();
    follow("m-1");
    renderRoute(memorySaveStore());
    await opened();
    expect(address()).toBe(replayPath("m-1"));

    fireEvent.click(screen.getByTestId(replayTestid.back));
    expect(await screen.findByTestId(replaysTestid.online("m-1"))).toBeInTheDocument();
    expect(address()).toBe(paths.replays);
    expect(screen.queryByTestId(replayTestid.player)).toBeNull();

    act(() => {
      navigate(replayPath("m-1"));
    });
    await opened();
  });

  it("R9056000 R4619000 one Back closes a replay a link opened, and the next goes to the page before the link", async () => {
    serveList();
    window.history.replaceState(null, "", paths.account);
    window.history.pushState(null, "", replayPath("m-1"));
    renderRoute(memorySaveStore());
    await opened();

    await pressBack();
    expect(await screen.findByTestId(replaysTestid.online("m-1"))).toBeInTheDocument();
    expect(screen.queryByTestId(replayTestid.player)).toBeNull();
    expect(address()).toBe(paths.replays);

    await pressBack();
    expect(address()).toBe(paths.account);
  });

  it.each([
    ["an unknown", "m-gone"],
    ["an unavailable", "m-old"],
  ])("R9056000 %s match shows the list and no error", async (_what, matchId) => {
    serveList(listing({ matchId: "m-old", unavailable: "earlier_patch" }));
    follow(matchId);
    renderRoute(memorySaveStore());

    expect(await screen.findByTestId(replaysTestid.online("m-1"))).toBeInTheDocument();
    await act(() => new Promise<void>((settle) => setTimeout(settle, 0)));
    expect(screen.queryByTestId(replayTestid.player)).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
    expect(getReplaySteps).not.toHaveBeenCalled();
  });

  it("R9056000 a match first listed by Show older games does not open by itself", async () => {
    signIn();
    serveSteps();
    vi.mocked(getReplays)
      .mockResolvedValueOnce({ replays: [listing()], nextBefore: "0_m-1" })
      .mockResolvedValueOnce({ replays: [listing({ matchId: "m-older" })], nextBefore: null });
    follow("m-older");
    renderRoute(memorySaveStore());
    await screen.findByTestId(replaysTestid.online("m-1"));

    fireEvent.click(screen.getByTestId(replaysTestid.more));
    expect(await screen.findByTestId(replaysTestid.online("m-older"))).toBeInTheDocument();
    await act(() => new Promise<void>((settle) => setTimeout(settle, 0)));
    expect(screen.queryByTestId(replayTestid.player)).toBeNull();
    expect(getReplaySteps).not.toHaveBeenCalled();
  });

  it("R9056000 a game the player opened before the list landed is not replaced by the link's", async () => {
    signIn();
    serveSteps();
    const first = held<ReplayList>();
    vi.mocked(getReplays).mockReturnValueOnce(first.promise);
    follow("m-1");
    renderRoute(await storeWithGame());
    fireEvent.click(within(await screen.findByTestId(replaysTestid.practice(1))).getByRole("button", { name: "Watch" }));
    await opened();

    first.resolve({ replays: [listing()], nextBefore: null });
    await act(() => new Promise<void>((settle) => setTimeout(settle, 0)));
    expect(screen.getByTestId("hero-opponent").querySelector(".hero-seat")).toHaveTextContent("AI");
    expect(getReplaySteps).not.toHaveBeenCalled();
  });

  it("R9056000 signed out, the link shows the sign-in state and opens nothing", async () => {
    follow("m-1");
    renderRoute(memorySaveStore());
    expect(await screen.findByTestId(replaysTestid.signIn)).toBeInTheDocument();
    await screen.findByTestId(replaysTestid.noPractice);
    expect(screen.queryByTestId(replayTestid.player)).toBeNull();
    expect(getReplays).not.toHaveBeenCalled();
    expect(address()).toBe(replayPath("m-1"));
  });

  it("R9056000 an account that owes the terms sees the consent line, and the replay opens once it agrees", async () => {
    signIn({ termsOwed: true });
    serveSteps();
    vi.mocked(getReplays).mockResolvedValue({ replays: [listing()], nextBefore: null });
    vi.mocked(postConsent).mockImplementation(() => {
      signIn();
      return Promise.resolve({ ageCheckOwed: false, termsOwed: false });
    });
    follow("m-1");
    renderRoute(memorySaveStore());

    const owed = await screen.findByTestId(replaysTestid.consent);
    expect(screen.queryByTestId(replayTestid.player)).toBeNull();
    expect(getReplays).not.toHaveBeenCalled();

    fireEvent.click(within(owed).getByRole("button", { name: "Continue" }));
    fireEvent.click(await screen.findByTestId(consentTestid.agree));
    fireEvent.click(screen.getByTestId(consentTestid.submit));
    await opened();
  });
});

describe("R8984000 /replays marks a bot's side", () => {
  it("R8984000 a row shows the Automated badge on the bot's side", async () => {
    signIn();
    vi.mocked(getMe).mockResolvedValue({
      profile: { id: "profile-p1", status: "active" },
      needsInviteCode: false,
      emailVerified: true,
      currentMatchId: null,
      email: "player@example.test",
      username: { name: "me#1", nextChangeAt: null, promptOwed: false },
    } as Awaited<ReturnType<typeof getMe>>);
    vi.mocked(getReplays).mockResolvedValue({
      replays: [
        listing({ matchId: "m-own", automated: { p1: true, p2: false } }),
        listing({ matchId: "m-theirs", automated: { p1: false, p2: true } }),
        listing({ matchId: "m-people" }),
      ],
      nextBefore: null,
    });
    renderRoute(memorySaveStore());

    const own = await screen.findByTestId(replaysTestid.online("m-own"));
    const badges = (row: HTMLElement): (string | null)[] =>
      within(row)
        .queryAllByTestId(automatedTestid.badge)
        .map((badge) => badge.getAttribute("title"));
    expect(badges(own)).toEqual(["This player is a bot run by me#1 through the Bot API"]);
    expect(own).toHaveTextContent(/^WinAutomated · vs rival · Best of 1/u);
    const theirs = screen.getByTestId(replaysTestid.online("m-theirs"));
    expect(badges(theirs)).toEqual(["This player is a bot run by rival through the Bot API"]);
    expect(theirs).toHaveTextContent(/^Win · vs rivalAutomated · Best of 1/u);
    expect(badges(screen.getByTestId(replaysTestid.online("m-people")))).toEqual([]);
  });
});
