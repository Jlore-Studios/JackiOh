// B22–B26 (DR14 part E, #2706): a mocked `runFightSetup`, a scripted worker host as in
// `routes/practice.test.tsx`, and a fake `Dungeon` whose `act` records what the screen sends.

import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import type { Mock } from "vitest";

import { AI_DIFFICULTY, HUMAN_HANDICAP } from "@jackioh/engine/config";
import type { RunAction, RunContent, RunFightSetup, RunNode, RunState } from "@jackioh/run";
import type { ModifierView } from "@jackioh/shared";

import { navigate, paths } from "../../net/navigate.ts";
import { at, must } from "../../test/stubServer.ts";
import { reloadPage } from "../../net/update.ts";
import { practiceWorkers, requestsOf, stubDeployedBuild } from "../../test/practiceWorker.ts";

import {
  PRACTICE_PACING_FAST,
  PRACTICE_SHOWCASE_HOLD_MAX_MS,
  PRACTICE_VOICE_HOLD_MAX_MS,
  type PracticePacing,
} from "../../practice/config.ts";
import type { PracticeHost } from "../../practice/host.ts";
import type { PracticeRequestBody, PracticeResponse, PracticeSnapshot, PracticeStartConfig } from "../../practice/protocol.ts";
import { CONCEDE_BODY } from "../../game/ConfirmConcede.tsx";
import { modifierListTestid } from "../../game/ModifierList.tsx";
import { baseView, emptySide, opponentModifiers, yourModifiers } from "../../test/fixtures.ts";
import { resetLocaleForTests } from "../../i18n/i18n.ts";
import { arabicDigits, writeArabicDigits } from "../../test/otherDigits.ts";
import { stubPhoneBar } from "../../test/phoneBar.ts";
import { settle } from "../../test/settle.ts";
import type { StatusLine } from "../../statusLine.ts";
import type { Dungeon } from "../store.ts";
import { FightScreen } from "./FightScreen.tsx";
import { fightTestid } from "./testids.ts";

const plan = vi.hoisted(() => ({ setup: null as unknown, asked: [] as { state: unknown; content: unknown }[] }));

vi.mock("../../wasm/index.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../wasm/index.ts")>();
  return {
    ...actual,
    runFightSetup: (state: unknown, content: unknown) => {
      plan.asked.push({ state, content });
      return plan.setup;
    },
  };
});

vi.mock("../../net/update.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  reloadPage: vi.fn(),
}));

const SETUP: RunFightSetup = {
  seed: "RUNSED-2-1",
  humanDeck: ["core-001", "core-002"],
  humanHandicap: { ...HUMAN_HANDICAP, deckSize: 2, heroHealth: 17 },
  humanMarks: [{ index: 1, radiant: true, upgrades: 0 }],
  enemyDeck: ["core-003"],
  enemyHandicap: { ...AI_DIFFICULTY.medium, deckSize: 1, heroHealth: 30 },
  enemy: { id: "cave-troll", name: "Cave Troll", tier: 7, deck: ["core-003"], artifacts: ["war-banner"] },
};

/** #3586: a plain fight. */
const FIGHT_NODE: RunNode = { kind: "fight", enemy: SETUP.enemy, event: null, artifact: null, column: 0, next: [] };

const RUN = {
  seed: "RUNSED",
  hp: 17,
  deck: [],
  artifacts: [{ id: "lucky-coin", level: 2 }],
  blessings: ["blessing-of-dawn"],
  phase: { phase: "fight" },
  row: 0,
  col: 0,
  map: [[FIGHT_NODE]],
} as unknown as RunState;

/** #3586: an elite. */
const ELITE_RUN = { ...RUN, map: [[{ ...FIGHT_NODE, kind: "elite" }]] } as RunState;

const CONTENT = {
  pool: [],
  starterAccess: [],
  enemies: [],
  passives: [
    { id: "lucky-coin", name: "Lucky Coin", kind: "economic", text: "Gain 5 more Coins after each fight.", tier: "bronze" },
    { id: "blessing-of-dawn", name: "Blessing of Dawn", kind: "blessing", text: "Heal 3 after each fight.", tier: null },
    { id: "war-banner", name: "War Banner", kind: "enemy", text: "The enemy's own banner.", tier: null },
  ],
  events: [],
  curses: [],
} as unknown as RunContent;

const LOST: RunAction = { type: "fightOver", won: false, hp: 0, damageDealt: 4, healingDone: 0, cardsDrawn: 5, turns: 3 };

/** R169 */
type SideModifiers = { you?: ModifierView[]; opponent?: ModifierView[] };

function snapshotFor(
  result: PracticeSnapshot["view"]["result"] = null,
  aiToAct = false,
  modifiers: SideModifiers = {},
): PracticeSnapshot {
  return {
    view: baseView({
      viewer: "p1",
      turn: 1,
      active: aiToAct ? "p2" : "p1",
      phase: "main",
      you: emptySide("p1", { modifiers: modifiers.you ?? [] }),
      opponent: emptySide("p2", { hand: { count: 4 }, modifiers: modifiers.opponent ?? [] }),
      result,
    }),
    legal: result === null && !aiToAct ? [{ type: "endTurn" }, { type: "concede" }] : [],
    aiToAct,
    error: null,
  };
}

type FightHost = {
  factory: Mock<() => PracticeHost>;
  requests: PracticeRequestBody[];
  starts(): PracticeStartConfig[];
  resumes(): PracticeStartConfig[];
  reports(): number;
  aiSteps(): number;
};

/**
 * A conceded game is lost; `runReport` answers each of `reports` in turn, then the action. `aiToAct`
 * starts on the AI's turn. `resume` answers `started` only when asked, else `failed`; the first
 * `startFails` starts fail. Snapshots list `modifiers` (R169); a concede ends with `ending`.
 */
function fightHost(
  reports: ("action" | "error")[] = [],
  aiToAct = false,
  resume: "started" | "failed" = "failed",
  startFails = 0,
  modifiers: SideModifiers = {},
  ending: PracticeSnapshot["view"]["result"] = { winner: "p2", reason: "concede" },
): FightHost {
  const requests: PracticeRequestBody[] = [];
  let id = 0;
  let failures = startFails;
  const host: PracticeHost = {
    request(body) {
      requests.push(body);
      id += 1;
      const mine = id;
      let response: PracticeResponse = { id: mine, type: "snapshot", snapshot: snapshotFor(null, false, modifiers) };
      if (body.type === "resume") {
        response =
          resume === "started"
            ? { id: mine, type: "started", snapshot: snapshotFor(null, aiToAct, modifiers), defs: {}, aiSeat: "p2" }
            : { id: mine, type: "failed", message: "no practice game is saved on this device" };
      }
      if (body.type === "start") {
        if (failures > 0) {
          failures -= 1;
          response = { id: mine, type: "failed", message: "the fight could not be dealt" };
        } else {
          response = { id: mine, type: "started", snapshot: snapshotFor(null, aiToAct, modifiers), defs: {}, aiSeat: "p2" };
        }
      }
      if (body.type === "act" && body.action.type === "concede") {
        response = { id: mine, type: "snapshot", snapshot: snapshotFor(ending, false, modifiers) };
      }
      if (body.type === "runReport") {
        response =
          reports.shift() === "error"
            ? { id: mine, type: "runReport", error: "the fight does not fold" }
            : { id: mine, type: "runReport", action: LOST };
      }
      return Promise.resolve(response);
    },
    dispose() {},
  };
  return {
    factory: vi.fn(() => host),
    requests,
    starts: () => requests.flatMap((body) => (body.type === "start" ? [body.config] : [])),
    resumes: () => requests.flatMap((body) => (body.type === "resume" ? [body.config] : [])),
    reports: () => requests.filter((body) => body.type === "runReport").length,
    aiSteps: () => requests.filter((body) => body.type === "aiStep").length,
  };
}

function fakeDungeon(
  act: Mock<(action: RunAction) => StatusLine | null>,
  elapsedMs: number | null = 65_000,
  holdReport: Mock<(action: RunAction) => void> = vi.fn(),
): Dungeon {
  return {
    content: CONTENT,
    progress: { unlocks: {}, embers: 0 },
    run: RUN,
    elapsedMs,
    resumedAt: null,
    start: vi.fn(() => null),
    act,
    holdReport,
    abandon: vi.fn(),
    buyLevel: vi.fn(() => null),
  } as unknown as Dungeon;
}

function renderFight(host: FightHost, dungeon: Dungeon, pacing: PracticePacing = PRACTICE_PACING_FAST): void {
  render(<FightScreen dungeon={dungeon} hostFactory={host.factory} pacing={pacing} />);
}

function concedeOnBoard(): void {
  fireEvent.click(screen.getByTestId("concede"));
  fireEvent.click(screen.getByTestId("concede-confirm"));
}

beforeEach(() => {
  vi.mocked(reloadPage).mockClear();
  plan.setup = SETUP;
  plan.asked = [];
  vi.stubGlobal(
    "fetch",
    vi.fn(() => Promise.reject(new Error("a fight needs no server"))),
  );
});

afterEach(() => {
  cleanup();
  document.body.removeAttribute("data-speaking");
  document.body.removeAttribute("data-showcase");
  vi.useRealTimers();
  vi.unstubAllGlobals();
  window.localStorage.clear();
  resetLocaleForTests();
});

describe("B22 a fight node starts a practice game from runFightSetup", () => {
  it("B22 the game starts from the run's setup, the AI playing the enemy, whose name is shown", async () => {
    const host = fightHost();
    renderFight(host, fakeDungeon(vi.fn(() => null)));
    await screen.findByTestId(fightTestid.screen);

    expect(plan.asked[0]).toEqual({ state: RUN, content: CONTENT });
    expect(host.starts()).toEqual([expect.objectContaining({ seed: SETUP.seed, humanSeat: "p1", run: SETUP })]);
    expect(screen.getByTestId(fightTestid.enemy)).toHaveTextContent("Cave Troll");
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Fight against Cave Troll");
  });

  it("B22 a run on no fight it can set up starts no game and says so", async () => {
    plan.setup = null;
    const host = fightHost();
    renderFight(host, fakeDungeon(vi.fn(() => null)));
    expect(await screen.findByTestId(fightTestid.noSetup)).toHaveAttribute("role", "alert");
    expect(host.factory).not.toHaveBeenCalled();
  });
});

describe("B23 both sides' relics beside their heroes", () => {
  it("B23 each side's tray sits beside its hero, and its button opens each one's name and text", async () => {
    renderFight(fightHost(), fakeDungeon(vi.fn(() => null)));
    await screen.findByTestId(fightTestid.screen);

    const own = screen.getByTestId(fightTestid.tray("own"));
    expect(own.closest(".hero-aside")?.parentElement).toHaveClass("seat-you");
    expect(within(own).getByTestId(fightTestid.trayIcon("own", "lucky-coin"))).toHaveAttribute("data-tier", "bronze");
    expect(within(own).getByTestId(fightTestid.trayIcon("own", "blessing-of-dawn"))).toHaveAttribute("data-tier", "none");
    const enemy = screen.getByTestId(fightTestid.tray("enemy"));
    expect(enemy.closest(".hero-aside")?.parentElement).toHaveClass("seat-opponent");

    fireEvent.click(screen.getByRole("button", { name: "Your relics and blessings: 2" }));
    const coin = screen.getByTestId(fightTestid.trayItem("own", "lucky-coin"));
    expect(coin).toHaveTextContent("Lucky Coin");
    expect(coin).toHaveTextContent("Level 2");
    expect(coin).toHaveTextContent("Gain 5 more Coins after each fight.");

    fireEvent.click(screen.getByRole("button", { name: "The enemy's relics: 1" }));
    expect(screen.getByTestId(fightTestid.trayItem("enemy", "war-banner"))).toHaveTextContent("War Banner");
  });
});

describe("#3586 the enemy's tier beside its relics", () => {
  it("#3586 the enemy's tier shows beside its relic tray", async () => {
    renderFight(fightHost(), fakeDungeon(vi.fn(() => null)));
    await screen.findByTestId(fightTestid.screen);

    const tier = screen.getByTestId(fightTestid.tier);
    expect(tier).toHaveTextContent(/^Tier 7$/);
    const aside = tier.closest(".hero-aside");
    expect(aside?.parentElement).toHaveClass("seat-opponent");
    expect(aside).toContainElement(screen.getByTestId(fightTestid.tray("enemy")));
  });

  it("#3586 an elite's tier says Elite", async () => {
    renderFight(fightHost(), { ...fakeDungeon(vi.fn(() => null)), run: ELITE_RUN } as Dungeon);
    await screen.findByTestId(fightTestid.screen);
    expect(screen.getByTestId(fightTestid.tier)).toHaveTextContent(/^Elite, tier 7$/);
  });

  it("#3586 an enemy with no relic still shows its tier", async () => {
    plan.setup = { ...SETUP, enemy: { ...SETUP.enemy, artifacts: [] } };
    renderFight(fightHost(), fakeDungeon(vi.fn(() => null)));
    await screen.findByTestId(fightTestid.screen);
    expect(screen.getByTestId(fightTestid.tier)).toHaveTextContent(/^Tier 7$/);
    expect(screen.queryByTestId(fightTestid.tray("enemy"))).toBeNull();
  });

  it("R711000 the enemy tier label reads in the reader's digits", async () => {
    const restore = writeArabicDigits();
    try {
      renderFight(fightHost(), fakeDungeon(vi.fn(() => null)));
      await screen.findByTestId(fightTestid.screen);
      expect(screen.getByTestId(fightTestid.tier)).toHaveTextContent(`Tier ${arabicDigits(7)}`);
      cleanup();

      renderFight(fightHost(), { ...fakeDungeon(vi.fn(() => null)), run: ELITE_RUN } as Dungeon);
      await screen.findByTestId(fightTestid.screen);
      expect(screen.getByTestId(fightTestid.tier)).toHaveTextContent(`Elite, tier ${arabicDigits(7)}`);
    } finally {
      restore();
    }
  });
});

describe("B24 the run's timer on screen", () => {
  it("B24 the board's rail shows the time since the run started", async () => {
    renderFight(fightHost(), fakeDungeon(vi.fn(() => null)));
    await screen.findByTestId(fightTestid.screen);
    const timer = screen.getByTestId(fightTestid.timer);
    expect(timer.closest(".board-status")).not.toBeNull();
    expect(timer).toHaveTextContent(/Run time 1:0\d/);
  });
});

describe("R3912000 a fight's rail lists the live modifiers (R169)", () => {
  it("R3912000 a modifier on your side shows the chip in the rail, and tapping it lists the label under You", async () => {
    const mine = yourModifiers.slice(0, 1);
    renderFight(fightHost([], false, "failed", 0, { you: mine }), fakeDungeon(vi.fn(() => null)));
    await screen.findByTestId(fightTestid.screen);

    const chip = screen.getByTestId(modifierListTestid.chip);
    expect(chip).toHaveAttribute("data-count", "1");
    // A sibling of the rail's text, not inside its wrapping span.
    expect(chip.closest(".modifier-list")?.parentElement).toHaveClass("board-status");
    expect(chip.closest(".dungeon-fight__status")).toBeNull();
    expect(screen.queryByTestId(modifierListTestid.panel)).toBeNull();

    fireEvent.click(chip);
    const panel = await screen.findByTestId(modifierListTestid.panel);
    for (const modifier of mine) expect(panel).toHaveTextContent(modifier.label);
    expect([...panel.querySelectorAll(".modifier-list__who")].map((who) => who.textContent)).toEqual(["You"]);
  });

  it("R3912000 a modifier on the enemy's side is listed under the enemy's name", async () => {
    renderFight(fightHost([], false, "failed", 0, { opponent: opponentModifiers }), fakeDungeon(vi.fn(() => null)));
    await screen.findByTestId(fightTestid.screen);

    const chip = screen.getByTestId(modifierListTestid.chip);
    expect(chip).toHaveAttribute("data-count", String(opponentModifiers.length));
    fireEvent.click(chip);
    const panel = await screen.findByTestId(modifierListTestid.panel);

    const side = panel.querySelector('[data-side="opponent"]');
    expect(side?.querySelector(".modifier-list__who")).toHaveTextContent("Cave Troll");
    expect(side?.querySelector(".modifier-list__who")?.textContent).toBe(screen.getByTestId(fightTestid.enemy).textContent);
    for (const modifier of opponentModifiers) expect(side).toHaveTextContent(modifier.label);
    expect(panel.querySelector('[data-side="you"]')).toBeNull();
  });

  it("R3912000 a modifier on each side is counted together and listed under each name", async () => {
    renderFight(
      fightHost([], false, "failed", 0, { you: yourModifiers, opponent: opponentModifiers }),
      fakeDungeon(vi.fn(() => null)),
    );
    await screen.findByTestId(fightTestid.screen);

    const chip = screen.getByTestId(modifierListTestid.chip);
    expect(chip).toHaveAttribute("data-count", String(yourModifiers.length + opponentModifiers.length));
    fireEvent.click(chip);
    const panel = await screen.findByTestId(modifierListTestid.panel);

    expect([...panel.querySelectorAll(".modifier-list__who")].map((who) => who.textContent)).toEqual(["You", "Cave Troll"]);
    for (const modifier of [...yourModifiers, ...opponentModifiers]) expect(panel).toHaveTextContent(modifier.label);
  });

  it("R3912000 with no modifier on either side no chip renders", async () => {
    renderFight(fightHost(), fakeDungeon(vi.fn(() => null)));
    await screen.findByTestId(fightTestid.screen);

    expect(screen.queryByTestId(modifierListTestid.chip)).toBeNull();
    expect(screen.queryByTestId(modifierListTestid.panel)).toBeNull();
  });
});

describe("B25, B26 the fight's end goes to the run", () => {
  it("B25 when the game ends the page asks the worker for runReport, and Continue sends its FightOver to the run", async () => {
    const host = fightHost();
    const act = vi.fn<(action: RunAction) => StatusLine | null>(() => null);
    renderFight(host, fakeDungeon(act));
    await screen.findByTestId(fightTestid.screen);
    expect(host.reports()).toBe(0);

    concedeOnBoard();
    const proceed = await screen.findByTestId(fightTestid.continue);
    await waitFor(() => {
      expect(proceed).toBeEnabled();
    });
    expect(host.reports()).toBe(1);
    expect(act).not.toHaveBeenCalled();

    fireEvent.click(proceed);
    expect(act).toHaveBeenCalledTimes(1);
    expect(act).toHaveBeenCalledWith(LOST);
    expect(proceed).toBeDisabled();
  });

  it("B26 a lost fight sends the run a lost FightOver, and there is no Play again: one game, then the run", async () => {
    const host = fightHost();
    const act = vi.fn<(action: RunAction) => StatusLine | null>(() => null);
    renderFight(host, fakeDungeon(act));
    await screen.findByTestId(fightTestid.screen);
    concedeOnBoard();
    const proceed = await screen.findByTestId(fightTestid.continue);
    await waitFor(() => {
      expect(proceed).toBeEnabled();
    });
    expect(screen.queryByText(/Play again/)).toBeNull();
    expect(screen.queryByTestId("practice-play-again")).toBeNull();

    fireEvent.click(proceed);
    expect(act).toHaveBeenCalledWith(expect.objectContaining({ type: "fightOver", won: false }));
    expect(host.starts()).toHaveLength(1);
  });

  it("B25 a report the worker could not read shows why, and Retry asks again", async () => {
    const host = fightHost(["error"]);
    const act = vi.fn<(action: RunAction) => StatusLine | null>(() => null);
    renderFight(host, fakeDungeon(act));
    await screen.findByTestId(fightTestid.screen);
    concedeOnBoard();

    expect(await screen.findByTestId(fightTestid.reportError)).toHaveTextContent("the fight does not fold");
    expect(screen.queryByTestId(fightTestid.continue)).toBeNull();
    fireEvent.click(screen.getByTestId(fightTestid.reportRetry));

    const proceed = await screen.findByTestId(fightTestid.continue);
    await waitFor(() => {
      expect(proceed).toBeEnabled();
    });
    expect(host.reports()).toBe(2);
    fireEvent.click(proceed);
    expect(act).toHaveBeenCalledWith(LOST);
  });

  it("B25 the failed report retry reads \"Try again\"", async () => {
    const host = fightHost(["error"]);
    const act = vi.fn<(action: RunAction) => StatusLine | null>(() => null);
    renderFight(host, fakeDungeon(act));
    await screen.findByTestId(fightTestid.screen);
    concedeOnBoard();

    expect(await screen.findByTestId(fightTestid.reportError)).toHaveTextContent("the fight does not fold");
    const retry = screen.getByTestId(fightTestid.reportRetry);
    expect(retry).toHaveTextContent("Try again");
    expect(retry).toBeEnabled();
    fireEvent.click(retry);

    const proceed = await screen.findByTestId(fightTestid.continue);
    await waitFor(() => {
      expect(proceed).toBeEnabled();
    });
    expect(host.reports()).toBe(2);
    fireEvent.click(proceed);
    expect(act).toHaveBeenCalledWith(LOST);
  });

  it("B25 the run's refusal of the report shows, and Continue may be pressed again", async () => {
    const act = vi.fn<(action: RunAction) => StatusLine | null>(() => ({ say: () => "the run is not in a fight" }));
    renderFight(fightHost(), fakeDungeon(act));
    await screen.findByTestId(fightTestid.screen);
    concedeOnBoard();
    const proceed = await screen.findByTestId(fightTestid.continue);
    await waitFor(() => {
      expect(proceed).toBeEnabled();
    });

    fireEvent.click(proceed);
    expect(screen.getByTestId(fightTestid.actRefusal)).toHaveTextContent("the run is not in a fight");
    expect(proceed).toBeEnabled();
  });
});

describe("R4852000 a fight a Glitch voided is dealt again, never reported", () => {
  it("R4852000 a voided fight asks for no report, offers no Continue, and Deal it again deals the same fight fresh from its seed", async () => {
    const host = fightHost([], false, "failed", 0, {}, { winner: "draw", reason: "voided" });
    const act = vi.fn<(action: RunAction) => StatusLine | null>(() => null);
    const holdReport = vi.fn<(action: RunAction) => void>();
    renderFight(host, fakeDungeon(act, 65_000, holdReport));
    await screen.findByTestId(fightTestid.screen);
    concedeOnBoard();

    expect(await screen.findByTestId(fightTestid.voided)).toHaveTextContent("A Glitch voided this fight");
    expect(screen.queryByTestId(fightTestid.continue)).toBeNull();
    expect(screen.queryByTestId(fightTestid.reportError)).toBeNull();
    expect(host.reports(), "a void has no result to report").toBe(0);

    fireEvent.click(screen.getByTestId(fightTestid.redeal));
    await waitFor(() => {
      expect(host.starts()).toHaveLength(2);
    });
    expect(host.starts()[1], "the same fight, from its seed").toEqual(
      expect.objectContaining({ seed: SETUP.seed, humanSeat: "p1", run: SETUP }),
    );
    expect(host.resumes(), "dealt fresh, never resumed").toHaveLength(1);
    await waitFor(() => {
      expect(screen.queryByTestId(fightTestid.voided)).toBeNull();
    });
    expect(act).not.toHaveBeenCalled();
    expect(holdReport).not.toHaveBeenCalled();
  });

  it("R4852000 Menu after a void goes to Play and sends the run nothing", async () => {
    at(paths.dungeon);
    const host = fightHost([], false, "failed", 0, {}, { winner: "draw", reason: "voided" });
    const act = vi.fn<(action: RunAction) => StatusLine | null>(() => null);
    renderFight(host, fakeDungeon(act));
    await screen.findByTestId(fightTestid.screen);
    concedeOnBoard();
    await screen.findByTestId(fightTestid.voided);

    fireEvent.click(screen.getByTestId(fightTestid.resultMenu));
    expect(window.location.pathname).toBe(paths.play);
    expect(screen.queryByTestId(fightTestid.leaveDialog)).toBeNull();
    cleanup();
    expect(act).not.toHaveBeenCalled();
    expect(host.reports()).toBe(0);
    at("/");
  });
});

describe("R2972000 leaving a fight in progress asks first", () => {
  it("R2972000 leaving a fight in progress is held and says the fight waits", async () => {
    at(paths.dungeon);
    const host = fightHost();
    renderFight(host, fakeDungeon(vi.fn(() => null)));
    await screen.findByTestId(fightTestid.screen);

    expect(navigate(paths.play)).toBe(false);
    expect(window.location.pathname).toBe(paths.dungeon);
    const dialog = await screen.findByTestId(fightTestid.leaveDialog);
    expect(dialog).toHaveAttribute("role", "alertdialog");
    expect(dialog).toHaveTextContent("It waits here and picks up where you left it.");
    expect(screen.getByTestId(fightTestid.leaveStay)).toHaveFocus();

    // Stay: no report asked for, and the same game carries on.
    fireEvent.click(screen.getByTestId(fightTestid.leaveStay));
    expect(screen.queryByTestId(fightTestid.leaveDialog)).toBeNull();
    expect(screen.getByTestId(fightTestid.screen)).toBeInTheDocument();
    expect(host.reports()).toBe(0);
    expect(host.starts()).toHaveLength(1);
    at(paths.dungeon);
  });

  it("R2972000 confirming the question makes the held move off the fight", async () => {
    at(paths.dungeon);
    const host = fightHost();
    renderFight(host, fakeDungeon(vi.fn(() => null)));
    await screen.findByTestId(fightTestid.screen);

    expect(navigate(paths.play)).toBe(false);
    const leave = await screen.findByTestId(fightTestid.leaveConfirm);
    // #3219
    expect(leave).toHaveClass("button-danger");
    fireEvent.click(leave);
    expect(window.location.pathname).toBe(paths.play);
    expect(screen.getByTestId(fightTestid.screen)).toBeInTheDocument();
    expect(host.starts()).toHaveLength(1);
    at("/");
  });

  it("R2972000 a fight's Concede says the run ends", async () => {
    const host = fightHost();
    renderFight(host, fakeDungeon(vi.fn(() => null)));
    await screen.findByTestId(fightTestid.screen);

    // Asking sends nothing; the body says what a lost fight costs.
    fireEvent.click(screen.getByTestId("concede"));
    const dialog = screen.getByTestId("concede-dialog");
    expect(dialog).toHaveAccessibleDescription("Your opponent wins, and the whole run ends here for good.");
    expect(dialog).not.toHaveTextContent(CONCEDE_BODY);
    expect(host.reports()).toBe(0);
  });

  it("R3476000 a kept fight is picked up where it stood, and no fresh game is dealt", async () => {
    const host = fightHost([], false, "started");
    renderFight(host, fakeDungeon(vi.fn(() => null)));
    await screen.findByTestId(fightTestid.screen);

    expect(host.resumes()).toEqual([expect.objectContaining({ seed: SETUP.seed, humanSeat: "p1", run: SETUP })]);
    expect(host.starts(), "the kept fight is picked up, not dealt fresh").toHaveLength(0);
  });

  it("R3476000 a fight no save folds for is dealt fresh from its seed", async () => {
    const host = fightHost([], false, "failed");
    renderFight(host, fakeDungeon(vi.fn(() => null)));
    await screen.findByTestId(fightTestid.screen);

    expect(host.resumes()).toHaveLength(1);
    expect(host.starts()).toEqual([expect.objectContaining({ seed: SETUP.seed, humanSeat: "p1", run: SETUP })]);
  });

  it("R2972000 Try again deals the fight fresh, never resuming", async () => {
    const host = fightHost([], false, "failed", 1);
    renderFight(host, fakeDungeon(vi.fn(() => null)));

    // The kept fight misses and the first deal fails.
    expect(await screen.findByTestId(fightTestid.failed)).toBeInTheDocument();
    expect(host.resumes()).toHaveLength(1);
    expect(host.starts()).toHaveLength(1);

    fireEvent.click(screen.getByTestId(fightTestid.retry));
    await screen.findByTestId(fightTestid.screen);
    expect(host.starts(), "Try again deals the same fight fresh").toHaveLength(2);
    expect(host.resumes(), "Try again never resumes").toHaveLength(1);
  });

  it("R2972000 once the fight has its result nothing is held", async () => {
    at(paths.dungeon);
    const act = vi.fn<(action: RunAction) => StatusLine | null>(() => null);
    renderFight(fightHost(), fakeDungeon(act));
    await screen.findByTestId(fightTestid.screen);
    concedeOnBoard();
    const proceed = await screen.findByTestId(fightTestid.continue);
    await waitFor(() => {
      expect(proceed).toBeEnabled();
    });

    expect(navigate(paths.play)).toBe(true);
    expect(window.location.pathname).toBe(paths.play);
    expect(screen.queryByTestId(fightTestid.leaveDialog)).toBeNull();
    at("/");
  });
});

describe("R3932000 a dungeon fight has a Menu button that asks before it leaves", () => {
  it("R3932000 mid-fight Menu button opens the leave dialog and Stay cancels", async () => {
    at(paths.dungeon);
    const host = fightHost();
    renderFight(host, fakeDungeon(vi.fn(() => null)));
    await screen.findByTestId(fightTestid.screen);

    const menu = screen.getByTestId(fightTestid.menu);
    expect(menu).toHaveTextContent("Main menu");
    expect(menu).toHaveAttribute("aria-label", "Main menu");
    expect(menu).toHaveAttribute("title", "Main menu");
    expect(menu).toHaveAttribute("aria-haspopup", "dialog");
    expect(menu).toHaveClass("control", "control-practice-menu");

    fireEvent.click(menu);
    expect(window.location.pathname).toBe(paths.dungeon);
    const dialog = await screen.findByTestId(fightTestid.leaveDialog);
    expect(dialog).toHaveAttribute("role", "alertdialog");
    expect(screen.getByTestId(fightTestid.leaveStay)).toHaveFocus();

    fireEvent.click(screen.getByTestId(fightTestid.leaveStay));
    expect(screen.queryByTestId(fightTestid.leaveDialog)).toBeNull();
    expect(screen.getByTestId(fightTestid.screen)).toBeInTheDocument();
    expect(host.reports()).toBe(0);
    expect(host.starts()).toHaveLength(1);
    at("/");
  });

  it("R3932000 mid-fight Menu button confirms leave to the Play menu", async () => {
    at(paths.dungeon);
    const host = fightHost();
    renderFight(host, fakeDungeon(vi.fn(() => null)));
    await screen.findByTestId(fightTestid.screen);

    fireEvent.click(screen.getByTestId(fightTestid.menu));
    const leave = await screen.findByTestId(fightTestid.leaveConfirm);
    expect(leave).toHaveClass("button-danger");
    fireEvent.click(leave);
    expect(window.location.pathname).toBe(paths.play);
    expect(screen.getByTestId(fightTestid.screen)).toBeInTheDocument();
    expect(host.reports()).toBe(0);
    expect(host.starts()).toHaveLength(1);
    at("/");
  });

  it("R3932000 once the fight has its result Menu goes to Play without asking", async () => {
    at(paths.dungeon);
    const host = fightHost();
    renderFight(host, fakeDungeon(vi.fn(() => null)));
    await screen.findByTestId(fightTestid.screen);

    concedeOnBoard();
    const proceed = await screen.findByTestId(fightTestid.continue);
    await waitFor(() => {
      expect(proceed).toBeEnabled();
    });

    const menu = screen.getByTestId(fightTestid.menu);
    expect(menu).not.toHaveAttribute("aria-haspopup");

    fireEvent.click(menu);
    expect(window.location.pathname).toBe(paths.play);
    expect(screen.queryByTestId(fightTestid.leaveDialog)).toBeNull();
    at("/");
  });
});

describe("R4733000 a finished fight keeps its result when the player leaves before Continue", () => {
  it("R4733000 the report is held on arrival, before Continue", async () => {
    const host = fightHost();
    const act = vi.fn<(action: RunAction) => StatusLine | null>(() => null);
    const holdReport = vi.fn<(action: RunAction) => void>();
    renderFight(host, fakeDungeon(act, 65_000, holdReport));
    await screen.findByTestId(fightTestid.screen);
    concedeOnBoard();
    const proceed = await screen.findByTestId(fightTestid.continue);
    await waitFor(() => {
      expect(proceed).toBeEnabled();
    });

    // Held on arrival, sent to nothing yet: the board's end stays until Continue.
    expect(holdReport).toHaveBeenCalledTimes(1);
    expect(holdReport).toHaveBeenCalledWith(LOST);
    expect(act).not.toHaveBeenCalled();
    expect(proceed).toBeEnabled();
  });

  it("R4733000 Menu after the report sends the report first, then goes to Play", async () => {
    at(paths.dungeon);
    const host = fightHost();
    const act = vi.fn<(action: RunAction) => StatusLine | null>(() => null);
    renderFight(host, fakeDungeon(act));
    await screen.findByTestId(fightTestid.screen);
    concedeOnBoard();
    const proceed = await screen.findByTestId(fightTestid.continue);
    await waitFor(() => {
      expect(proceed).toBeEnabled();
    });

    fireEvent.click(screen.getByTestId(fightTestid.menu));
    expect(act).toHaveBeenCalledTimes(1);
    expect(act).toHaveBeenCalledWith(LOST);
    expect(window.location.pathname).toBe(paths.play);
    expect(screen.queryByTestId(fightTestid.leaveDialog)).toBeNull();
    at("/");
  });

  it("R4733000 unmounting after the report applies it once, without Continue", async () => {
    const host = fightHost();
    const act = vi.fn<(action: RunAction) => StatusLine | null>(() => null);
    renderFight(host, fakeDungeon(act));
    await screen.findByTestId(fightTestid.screen);
    concedeOnBoard();
    const proceed = await screen.findByTestId(fightTestid.continue);
    await waitFor(() => {
      expect(proceed).toBeEnabled();
    });
    expect(act).not.toHaveBeenCalled();

    cleanup();
    expect(act).toHaveBeenCalledTimes(1);
    expect(act).toHaveBeenCalledWith(LOST);
  });

  it("R4733000 Continue then unmount applies nothing more", async () => {
    const host = fightHost();
    const act = vi.fn<(action: RunAction) => StatusLine | null>(() => null);
    renderFight(host, fakeDungeon(act));
    await screen.findByTestId(fightTestid.screen);
    concedeOnBoard();
    const proceed = await screen.findByTestId(fightTestid.continue);
    await waitFor(() => {
      expect(proceed).toBeEnabled();
    });

    fireEvent.click(proceed);
    expect(act).toHaveBeenCalledTimes(1);
    cleanup();
    expect(act).toHaveBeenCalledTimes(1);
  });
});

describe("R4742000 the dungeon fight's result panel offers Main menu", () => {
  it("R4742000 once the fight has its result, the panel's Main menu follows Continue and goes to Play without asking", async () => {
    at(paths.dungeon);
    const act = vi.fn(() => null);
    const host = fightHost();
    renderFight(host, fakeDungeon(act));
    await screen.findByTestId(fightTestid.screen);
    expect(screen.queryByTestId(fightTestid.resultMenu)).toBeNull();

    concedeOnBoard();
    const proceed = await screen.findByTestId(fightTestid.continue);
    await waitFor(() => {
      expect(proceed).toBeEnabled();
    });
    const menu = screen.getByTestId(fightTestid.resultMenu);
    expect(menu).toHaveTextContent("Main menu");
    // After Continue in its row: Continue stays the primary answer.
    expect(menu.parentElement).toBe(proceed.parentElement);
    expect(proceed.parentElement?.firstElementChild).toBe(proceed);
    expect(proceed).toHaveClass("button-primary");
    expect(proceed.compareDocumentPosition(menu) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();

    fireEvent.click(menu);
    expect(window.location.pathname).toBe(paths.play);
    expect(screen.queryByTestId(fightTestid.leaveDialog)).toBeNull();
    // R4733000: sends its report first, once.
    expect(act).toHaveBeenCalledTimes(1);
    expect(act).toHaveBeenCalledWith(expect.objectContaining({ type: "fightOver", won: false }));
    at("/");
  });
});

describe("#2925 a fight paces the AI as practice does", () => {
  const GAP = 40;
  const SLOW: PracticePacing = { firstActionMs: GAP, actionGapMs: GAP, promptAnswerMs: GAP };
  /** The held card portals its mark to the page, a voice line marks the board; each with its cap. */
  const MARKS = [
    { name: "a card held up", attribute: "data-showcase", value: "played", capMs: PRACTICE_SHOWCASE_HOLD_MAX_MS, scope: "page" },
    { name: "a voice line", attribute: "data-speaking", value: "core-011-play", capMs: PRACTICE_VOICE_HOLD_MAX_MS, scope: "board" },
  ] as const;

  type Mark = (typeof MARKS)[number];

  /** Starts on the AI's turn with the mark already standing, so the first gap waits. */
  async function markedFight(mark: Mark): Promise<FightHost> {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    const host = fightHost([], true);
    if (mark.scope === "page") document.body.setAttribute(mark.attribute, mark.value);
    renderFight(host, fakeDungeon(vi.fn(() => null)), SLOW);
    await settle({ ticks: 10 });
    expect(screen.getByTestId(fightTestid.screen)).toBeInTheDocument();
    // The voice mark lives on the board's Game root, which only exists once the fight renders.
    if (mark.scope === "board") screen.getByTestId("game").setAttribute(mark.attribute, mark.value);
    return host;
  }

  /** Drop the mark where `markedFight` stood it: the page for the showcase, the board for a voice line. */
  function clearMark(mark: Mark): void {
    if (mark.scope === "page") document.body.removeAttribute(mark.attribute);
    else screen.getByTestId("game").removeAttribute(mark.attribute);
  }

  it.each(MARKS)("#2925 the fight's AI waits while $name is marked $attribute, and goes once it clears", async (mark) => {
    const host = await markedFight(mark);

    await settle({ advance: GAP + 1 });
    expect(host.aiSteps(), "no step while the mark stands").toBe(0);

    clearMark(mark);
    await settle({ advance: GAP + 1 });
    expect(host.aiSteps(), "the mark cleared, so the AI plays on").toBe(1);
  });

  it.each(MARKS)("#2925 a $attribute mark nobody clears holds the fight's AI for its cap and no longer", async (mark) => {
    const host = await markedFight(mark);

    await settle({ advance: mark.capMs - 1 });
    expect(host.aiSteps(), "held by the mark").toBe(0);

    await settle({ advance: 1 + GAP });
    expect(host.aiSteps(), "the cap ran out, so the AI plays on").toBe(1);
  });

  it("#2925 a fight's board draws no Offer draw on the desktop bar, and Concede stays", async () => {
    renderFight(fightHost(), fakeDungeon(vi.fn(() => null)));
    await screen.findByTestId(fightTestid.screen);

    expect(screen.queryByTestId("offer-draw")).toBeNull();
    expect(screen.getByTestId("concede")).toBeInTheDocument();
  });

  it("#2925 on a phone, a fight's ⋯ menu holds Concede and no Offer draw", async () => {
    onTestFinished(stubPhoneBar(true));
    renderFight(fightHost(), fakeDungeon(vi.fn(() => null)));
    await screen.findByTestId(fightTestid.screen);

    expect(screen.getByTestId("match-menu-panel").contains(screen.getByTestId("concede"))).toBe(true);
    expect(screen.queryByTestId("offer-draw")).toBeNull();
  });
});

describe("R9486000 a dungeon fight's faces come from its seed", () => {
  it("R9486000 a remount resumes with the same two faces", async () => {
    const heroPortraits = (): (string | null)[] =>
      ["hero-you", "hero-opponent"].map(
        (id) => screen.getByTestId(id).querySelector(".hero-portrait")?.getAttribute("data-portrait") ?? null,
      );
    const faces = async (): Promise<(string | null)[]> => {
      await screen.findByTestId(fightTestid.screen);
      await waitFor(() => {
        expect(heroPortraits()).not.toContain(null);
      });
      return heroPortraits();
    };
    const random = vi.spyOn(Math, "random").mockReturnValue(0);
    renderFight(fightHost([], false, "failed"), fakeDungeon(vi.fn(() => null)));
    const before = await faces();
    cleanup();

    // A reload: a fresh page, whose `Math.random` answers otherwise.
    random.mockReturnValue(0.999);
    const again = fightHost([], false, "started");
    renderFight(again, fakeDungeon(vi.fn(() => null)));

    expect(await faces()).toEqual(before);
    expect(again.starts()).toHaveLength(0);
    random.mockRestore();
  });
});

/** #9589: the screen on its own host, whose practice worker the test drives. */
function renderOnWorkers(): ReturnType<typeof practiceWorkers> {
  const workers = practiceWorkers();
  render(<FightScreen dungeon={fakeDungeon(vi.fn(() => null))} pacing={PRACTICE_PACING_FAST} />);
  return workers;
}

function started(id: number): PracticeResponse {
  return { id, type: "started", snapshot: snapshotFor(), defs: {}, aiSeat: "p2" };
}

describe("R9589000 a fight whose worker never loaded", () => {
  it("R9589000 on an outdated build the fight reloads once, and its worker is never sent a start", async () => {
    stubDeployedBuild("stale");
    const workers = renderOnWorkers();
    const worker = must(workers()[0], "worker 0");
    act(() => {
      worker.fail();
    });
    await waitFor(() => {
      expect(reloadPage).toHaveBeenCalledTimes(1);
    });
    await settle({ ticks: 10 });

    expect(requestsOf(worker).map((request) => request.type)).toEqual(["resume"]);
    expect(screen.getByTestId(fightTestid.loading)).toBeInTheDocument();
    expect(screen.queryByTestId(fightTestid.failed)).toBeNull();
  });

  it("R9589000 after a worker that never loaded, Try again makes a new worker and resumes the kept fight", async () => {
    stubDeployedBuild("current");
    const workers = renderOnWorkers();
    act(() => {
      must(workers()[0], "worker 0").fail();
    });
    expect(await screen.findByTestId(fightTestid.failed)).toBeInTheDocument();

    fireEvent.click(screen.getByTestId(fightTestid.retry));
    expect(workers()).toHaveLength(2);
    const next = must(workers()[1], "worker 1");
    const [resume] = requestsOf(next);
    expect(resume?.type).toBe("resume");
    act(() => {
      next.answer(started(resume?.id ?? 0));
    });
    await screen.findByTestId(fightTestid.screen);
    expect(requestsOf(next).map((request) => request.type), "the kept fight is not dealt over").toEqual(["resume"]);
  });

  it("R9589000 a fresh deal whose worker never loaded is dealt fresh again", async () => {
    stubDeployedBuild("current");
    const workers = renderOnWorkers();
    const first = must(workers()[0], "worker 0");
    // No save folds, and the deal that follows fails.
    for (const message of ["no practice game is saved on this device", "the fight could not be dealt"]) {
      await act(async () => {
        first.answer({ id: requestsOf(first).at(-1)?.id, type: "failed", message });
        await Promise.resolve();
      });
      await settle({ ticks: 10 });
    }
    fireEvent.click(await screen.findByTestId(fightTestid.retry));
    act(() => {
      must(workers()[1], "worker 1").fail();
    });
    fireEvent.click(await screen.findByTestId(fightTestid.retry));

    expect(workers()).toHaveLength(3);
    expect(requestsOf(must(workers()[2], "worker 2")).map((request) => request.type)).toEqual(["start"]);
  });

  it("R9589000 the stopped screen offers Reload, which reloads the page", async () => {
    renderFight(fightHost([], false, "failed", 1), fakeDungeon(vi.fn(() => null)));
    expect(await screen.findByTestId(fightTestid.failed)).toBeInTheDocument();
    expect(reloadPage).not.toHaveBeenCalled();

    fireEvent.click(screen.getByTestId(fightTestid.reload));
    expect(reloadPage).toHaveBeenCalledTimes(1);
  });
});
