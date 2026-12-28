// R4582000–R4582002 (#4582), R5125000 (#5125): an Infinite Assault fight's screen, with a mocked
// `assaultFightSetup`, a scripted worker as in `routes/practice.test.tsx`, and `onAction` recording.

import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Mock } from "vitest";

import { AI_DIFFICULTY, HUMAN_HANDICAP } from "@jackioh/engine/config";
import type { AssaultAction, AssaultDay, AssaultFightSetup, AssaultLevel, AssaultState } from "@jackioh/run";
import type { ModifierView } from "@jackioh/shared";

import { cosmeticsOf, resetCosmeticsForTests, writeCosmetics, type CosmeticKind } from "../../cards/cosmetics.ts";
import { paths } from "../../net/navigate.ts";
import { resetLocaleForTests } from "../../i18n/i18n.ts";
import { arabicDigits, writeArabicDigits } from "../../test/otherDigits.ts";
import { settle } from "../../test/settle.ts";
import { at, must } from "../../test/stubServer.ts";
import { reloadPage } from "../../net/update.ts";
import { practiceWorkers, requestsOf, stubDeployedBuild } from "../../test/practiceWorker.ts";

import { PRACTICE_PACING_FAST, type PracticePacing } from "../../practice/config.ts";
import type { PracticeHost } from "../../practice/host.ts";
import type { PracticeRequestBody, PracticeResponse, PracticeSnapshot, PracticeStartConfig } from "../../practice/protocol.ts";
import { CONCEDE_BODY } from "../../game/ConfirmConcede.tsx";
import { modifierListTestid } from "../../game/ModifierList.tsx";
import { testid } from "../../game/contract.ts";
import { replayTestid } from "../../replay/ReplayPlayer.tsx";
import { baseView, emptySide, opponentModifiers } from "../../test/fixtures.ts";
import { AssaultFightScreen } from "./FightScreen.tsx";
import type { AssaultLooks } from "../store.ts";
import type { StatusLine } from "../../statusLine.ts";
import { assaultFightTestid } from "./testids.ts";

const plan = vi.hoisted(() => ({ setup: null as unknown, asked: [] as { state: unknown; day: unknown }[] }));

vi.mock("../../wasm/index.ts", async (importOriginal) => {
  const actual = await importOriginal<typeof import("../../wasm/index.ts")>();
  return {
    ...actual,
    assaultFightSetup: (state: unknown, day: unknown) => {
      plan.asked.push({ state, day });
      return plan.setup;
    },
  };
});

const LEVEL: AssaultLevel = {
  level: 3,
  enemy: "Rogue Model",
  doctrine: null,
  commander: null,
  escalations: [],
  upgrades: [
    { kind: "heroArmor", stacks: 2 },
    { kind: "radiant", stacks: 1 },
  ],
  rarities: [20, 5, 2, 1, 0],
  deck: ["core-003"],
  marks: [],
  handicap: { deckSize: 1, manaBonus: 0, manaCap: 4, extraOpeningCards: 0, extraDrawsPerTurn: 0, heroHealth: 30 },
};

vi.mock("../../net/update.ts", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  reloadPage: vi.fn(),
}));

const SETUP: AssaultFightSetup = {
  seed: "ASSAULTSED-1-3",
  humanDeck: ["core-001", "core-002"],
  humanHandicap: { ...HUMAN_HANDICAP, deckSize: 2, heroHealth: 17 },
  enemyDeck: ["core-003"],
  enemyHandicap: { ...AI_DIFFICULTY.medium, deckSize: 1, heroHealth: 30 },
  enemyMarks: [{ index: 1, radiant: true, upgrades: 0 }],
  enemySets: [],
  level: LEVEL,
};

const STATE = {
  setup: { date: "2026-11-23", deck: [], source: "saved", startLevel: 1, attempt: 1 },
  level: 3,
  phase: "fight",
  beaten: [1, 2],
  turns: 0,
} as unknown as AssaultState;

const DAY = {
  date: "2026-11-23",
  seed: "assault-2026-11-23",
  levels: [],
} as unknown as AssaultDay;

type OnAction = (action: AssaultAction) => StatusLine | null;

const WON: AssaultAction = { kind: "fightOver", won: true, turns: 7 };
const LOST: AssaultAction = { kind: "fightOver", won: false, turns: 3 };

const COMMANDER_SETUP: AssaultFightSetup = {
  ...SETUP,
  level: { ...LEVEL, enemy: "Commander Vex", commander: "Commander Vex" },
};

/** R169 */
type SideModifiers = { you?: ModifierView[]; opponent?: ModifierView[] };

function snapshotFor(
  result: PracticeSnapshot["view"]["result"] = null,
  aiToAct = false,
  modifiers: SideModifiers = {},
  lethal = false,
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
    ...(lethal ? { lethal: true as const } : {}),
  };
}

type AssaultFightHost = {
  factory: Mock<() => PracticeHost>;
  requests: PracticeRequestBody[];
  starts(): PracticeStartConfig[];
  resumes(): PracticeStartConfig[];
  reports(): number;
};

/**
 * A conceded game ends with `ending` (a loss by default), an `endTurn` ends it won; `assaultReport`
 * answers `reports` errors, then the action. `resume` answers `started` only when asked; the first
 * `startFails` starts fail. Snapshots list `modifiers` (R169); `lethal` lights the hint (R2102000).
 * With `kept`, a conceded game is kept as game 3, of two steps (R5125000).
 */
function fightHost(
  reports: ("action" | "error")[] = [],
  resume: "started" | "failed" = "failed",
  startFails = 0,
  modifiers: SideModifiers = {},
  lethal = false,
  kept = false,
  ending: PracticeSnapshot["view"]["result"] = { winner: "p2", reason: "concede" },
): AssaultFightHost {
  const requests: PracticeRequestBody[] = [];
  let id = 0;
  let failures = startFails;
  let ended: "won" | "lost" | null = null;
  const host: PracticeHost = {
    request(body) {
      requests.push(body);
      id += 1;
      const mine = id;
      let response: PracticeResponse = { id: mine, type: "snapshot", snapshot: snapshotFor(null, false, modifiers, lethal) };
      if (body.type === "resume") {
        response =
          resume === "started"
            ? { id: mine, type: "started", snapshot: snapshotFor(null, false, modifiers, lethal), defs: {}, aiSeat: "p2" }
            : { id: mine, type: "failed", message: "no practice game is saved on this device" };
      }
      if (body.type === "start") {
        if (failures > 0) {
          failures -= 1;
          response = { id: mine, type: "failed", message: "the fight could not be dealt" };
        } else {
          response = { id: mine, type: "started", snapshot: snapshotFor(null, false, modifiers, lethal), defs: {}, aiSeat: "p2" };
        }
      }
      if (body.type === "act" && body.action.type === "concede") {
        ended = "lost";
        const conceded = snapshotFor(ending, false, modifiers, lethal);
        response = { id: mine, type: "snapshot", snapshot: kept ? { ...conceded, replay: { game: 3, steps: 2 } } : conceded };
      }
      if (body.type === "replay") {
        const views = [snapshotFor().view, snapshotFor({ winner: "p2", reason: "concede" }).view];
        response = {
          id: mine,
          type: "replay",
          game: body.game,
          from: body.from,
          steps: views.slice(body.from, body.from + body.count).map((view, k) => ({ step: body.from + k, turn: 1, view })),
          total: views.length,
        };
      }
      if (body.type === "act" && body.action.type === "endTurn") {
        ended = "won";
        response = { id: mine, type: "snapshot", snapshot: snapshotFor({ winner: "p1", reason: "hero-death" }, false, modifiers, lethal) };
      }
      if (body.type === "assaultReport") {
        response =
          reports.shift() === "error"
            ? { id: mine, type: "assaultReport", error: "the fight does not fold" }
            : { id: mine, type: "assaultReport", action: ended === "won" ? WON : LOST };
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
    reports: () => requests.filter((body) => body.type === "assaultReport").length,
  };
}

function renderFight(
  host: AssaultFightHost,
  onAction: Mock<OnAction> = vi.fn<OnAction>(() => null),
  onLeave?: () => void,
  pacing: PracticePacing = PRACTICE_PACING_FAST,
  onHold: Mock<(action: AssaultAction) => void> = vi.fn(),
): void {
  render(
    <AssaultFightScreen state={STATE} day={DAY} onAction={onAction} onHold={onHold} onLeave={onLeave} hostFactory={host.factory} pacing={pacing} />,
  );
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

describe("R4582000 a level's fight starts a practice game from assaultFightSetup", () => {
  it("R4582000 the game starts from assaultFightSetup's setup, the AI at p2, the enemy's name and level on the rail", async () => {
    const host = fightHost();
    renderFight(host);
    await screen.findByTestId(assaultFightTestid.screen);

    expect(plan.asked[0]).toEqual({ state: STATE, day: DAY });
    expect(host.resumes()).toEqual([expect.objectContaining({ seed: SETUP.seed, humanSeat: "p1", assault: SETUP })]);
    expect(host.starts()).toEqual([expect.objectContaining({ seed: SETUP.seed, humanSeat: "p1", assault: SETUP })]);
    expect(screen.getByTestId(assaultFightTestid.enemy)).toHaveTextContent("Rogue Model");
    expect(screen.getByTestId(assaultFightTestid.level)).toHaveTextContent("Level 3");
    expect(screen.getByRole("heading", { level: 1 })).toHaveTextContent("Fight against Rogue Model");
  });

  it("R711000 the fight header level reads in the reader's digits", async () => {
    const restore = writeArabicDigits();
    try {
      renderFight(fightHost());
      await screen.findByTestId(assaultFightTestid.screen);
      expect(screen.getByTestId(assaultFightTestid.level)).toHaveTextContent(`Level ${arabicDigits(3)}`);
    } finally {
      restore();
    }
  });

  it("R4582000 a state on no fight starts no game and says so", async () => {
    plan.setup = null;
    const host = fightHost();
    renderFight(host);
    expect(await screen.findByTestId(assaultFightTestid.noSetup)).toHaveAttribute("role", "alert");
    expect(host.factory).not.toHaveBeenCalled();
  });
});

describe("R4582000 the fight's end goes to the attempt", () => {
  it("R4582000 a lost fight's report reaches onAction on Continue, once", async () => {
    const host = fightHost();
    const onAction = vi.fn<OnAction>(() => null);
    renderFight(host, onAction);
    await screen.findByTestId(assaultFightTestid.screen);
    expect(host.reports()).toBe(0);

    concedeOnBoard();
    const proceed = await screen.findByTestId(assaultFightTestid.continue);
    await waitFor(() => {
      expect(proceed).toBeEnabled();
    });
    expect(host.reports()).toBe(1);
    expect(onAction).not.toHaveBeenCalled();

    fireEvent.click(proceed);
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith(LOST);
    expect(proceed).toBeDisabled();
  });

  it("R4582000 a won fight's report reaches onAction on Continue", async () => {
    const host = fightHost();
    const onAction = vi.fn<OnAction>(() => null);
    renderFight(host, onAction);
    await screen.findByTestId(assaultFightTestid.screen);

    fireEvent.click(screen.getByTestId("end-turn"));
    const proceed = await screen.findByTestId(assaultFightTestid.continue);
    await waitFor(() => {
      expect(proceed).toBeEnabled();
    });

    fireEvent.click(proceed);
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith(WON);
  });

  it("R4582000 a report the worker could not read shows why, and Retry asks again", async () => {
    const host = fightHost(["error"]);
    const onAction = vi.fn<OnAction>(() => null);
    renderFight(host, onAction);
    await screen.findByTestId(assaultFightTestid.screen);
    concedeOnBoard();

    expect(await screen.findByTestId(assaultFightTestid.reportError)).toHaveTextContent("the fight does not fold");
    expect(screen.queryByTestId(assaultFightTestid.continue)).toBeNull();
    fireEvent.click(screen.getByTestId(assaultFightTestid.reportRetry));

    const proceed = await screen.findByTestId(assaultFightTestid.continue);
    await waitFor(() => {
      expect(proceed).toBeEnabled();
    });
    expect(host.reports()).toBe(2);
    fireEvent.click(proceed);
    expect(onAction).toHaveBeenCalledWith(LOST);
  });

  it("R4582000 the failed report retry reads \"Try again\"", async () => {
    const host = fightHost(["error"]);
    const onAction = vi.fn<OnAction>(() => null);
    renderFight(host, onAction);
    await screen.findByTestId(assaultFightTestid.screen);
    concedeOnBoard();

    expect(await screen.findByTestId(assaultFightTestid.reportError)).toHaveTextContent("the fight does not fold");
    const retry = screen.getByTestId(assaultFightTestid.reportRetry);
    expect(retry).toHaveTextContent("Try again");
    expect(retry).toBeEnabled();
    fireEvent.click(retry);

    const proceed = await screen.findByTestId(assaultFightTestid.continue);
    await waitFor(() => {
      expect(proceed).toBeEnabled();
    });
    expect(host.reports()).toBe(2);
    fireEvent.click(proceed);
    expect(onAction).toHaveBeenCalledWith(LOST);
  });

  it("R4582000 the board draws no Offer draw, and the lethal hint shows when the worker finds one", async () => {
    renderFight(fightHost([], "failed", 0, {}, true));
    await screen.findByTestId(assaultFightTestid.screen);

    expect(screen.queryByTestId("offer-draw")).toBeNull();
    expect(screen.getByTestId("concede")).toBeInTheDocument();
    expect(await screen.findByTestId("lethal-hint")).toHaveTextContent("You have lethal");
  });

  it("R4582000 Concede says the attempt ends", async () => {
    const host = fightHost();
    renderFight(host);
    await screen.findByTestId(assaultFightTestid.screen);

    // The question says what a lost fight costs, not the usual body.
    fireEvent.click(screen.getByTestId("concede"));
    const dialog = screen.getByTestId("concede-dialog");
    expect(dialog).toHaveAccessibleDescription("Your opponent wins, and this attempt ends here.");
    expect(dialog).not.toHaveTextContent(CONCEDE_BODY);
    expect(host.reports()).toBe(0);
  });
});

describe("R5474000 a fight a Glitch voided is dealt again, never reported", () => {
  it("R5474000 a voided fight asks for no report, offers no Continue, and Deal it again deals the same fight fresh from its setup", async () => {
    const host = fightHost([], "failed", 0, {}, false, false, { winner: "draw", reason: "voided" });
    const onAction = vi.fn<OnAction>(() => null);
    const onHold = vi.fn<(action: AssaultAction) => void>();
    renderFight(host, onAction, undefined, PRACTICE_PACING_FAST, onHold);
    await screen.findByTestId(assaultFightTestid.screen);
    concedeOnBoard();

    expect(await screen.findByTestId(assaultFightTestid.voided)).toHaveTextContent(
      "A Glitch voided this fight, so it never happened. Your attempt stands where it was.",
    );
    expect(screen.queryByTestId(assaultFightTestid.continue)).toBeNull();
    expect(screen.queryByTestId(assaultFightTestid.reportError)).toBeNull();
    expect(screen.queryByTestId(assaultFightTestid.reportRetry)).toBeNull();
    expect(screen.queryByTestId(assaultFightTestid.watchReplay)).toBeNull();
    expect(host.reports(), "a void has no result to report").toBe(0);

    fireEvent.click(screen.getByTestId(assaultFightTestid.redeal));
    await waitFor(() => {
      expect(host.starts()).toHaveLength(2);
    });
    expect(host.starts()[1], "the same fight, from its setup").toEqual(
      expect.objectContaining({ seed: SETUP.seed, humanSeat: "p1", assault: SETUP }),
    );
    expect(host.resumes(), "dealt fresh, never resumed").toHaveLength(1);
    await waitFor(() => {
      expect(screen.queryByTestId(assaultFightTestid.voided)).toBeNull();
    });
    expect(onAction).not.toHaveBeenCalled();
    expect(onHold).not.toHaveBeenCalled();
  });

  it("R5474000 Menu after a void leaves to the day screen and sends the attempt nothing", async () => {
    at("/assault");
    const host = fightHost([], "failed", 0, {}, false, false, { winner: "draw", reason: "voided" });
    const onAction = vi.fn<OnAction>(() => null);
    const onHold = vi.fn<(action: AssaultAction) => void>();
    const onLeave = vi.fn();
    renderFight(host, onAction, onLeave, PRACTICE_PACING_FAST, onHold);
    await screen.findByTestId(assaultFightTestid.screen);
    concedeOnBoard();
    await screen.findByTestId(assaultFightTestid.voided);

    fireEvent.click(screen.getByTestId(assaultFightTestid.resultMenu));
    expect(onLeave).toHaveBeenCalledTimes(1);
    expect(onAction).not.toHaveBeenCalled();
    expect(onHold).not.toHaveBeenCalled();
    expect(host.reports()).toBe(0);
    expect(window.location.pathname).toBe("/assault");
    at("/");
  });
});

describe("R4582001 a kept fight is picked up, and Menu asks before leaving", () => {
  it("R4582001 a kept fight is picked up on its turn, and no fresh game is dealt", async () => {
    const host = fightHost([], "started");
    renderFight(host);
    await screen.findByTestId(assaultFightTestid.screen);

    expect(host.resumes()).toEqual([expect.objectContaining({ seed: SETUP.seed, humanSeat: "p1", assault: SETUP })]);
    expect(host.starts(), "the kept fight is picked up, not dealt fresh").toHaveLength(0);
  });

  it("R4582001 a fight no save folds for is dealt fresh from its seed", async () => {
    const host = fightHost([], "failed");
    renderFight(host);
    await screen.findByTestId(assaultFightTestid.screen);

    expect(host.resumes()).toHaveLength(1);
    expect(host.starts()).toEqual([expect.objectContaining({ seed: SETUP.seed, humanSeat: "p1", assault: SETUP })]);
  });

  it("R4582001 Try again deals the fight fresh, never resuming", async () => {
    const host = fightHost([], "failed", 1);
    renderFight(host);

    // The kept fight misses and the first deal fails.
    expect(await screen.findByTestId(assaultFightTestid.failed)).toBeInTheDocument();
    expect(host.resumes()).toHaveLength(1);
    expect(host.starts()).toHaveLength(1);

    fireEvent.click(screen.getByTestId(assaultFightTestid.retry));
    await screen.findByTestId(assaultFightTestid.screen);
    expect(host.starts(), "Try again deals the same fight fresh").toHaveLength(2);
    expect(host.resumes(), "Try again never resumes").toHaveLength(1);
  });

  it("R4582001 mid-fight Menu asks first: Stay keeps the fight, Leave goes back to the day screen", async () => {
    const host = fightHost();
    const onLeave = vi.fn();
    renderFight(host, vi.fn<OnAction>(() => null), onLeave);
    await screen.findByTestId(assaultFightTestid.screen);

    fireEvent.click(screen.getByTestId(assaultFightTestid.menu));
    const dialog = await screen.findByTestId(assaultFightTestid.leaveDialog);
    expect(dialog).toHaveAttribute("role", "alertdialog");
    expect(dialog).toHaveTextContent("It waits here and picks up where you left it.");
    expect(dialog).toHaveTextContent("Leave this fight?");
    expect(screen.getByTestId(assaultFightTestid.leaveStay)).toHaveFocus();

    fireEvent.click(screen.getByTestId(assaultFightTestid.leaveStay));
    expect(screen.queryByTestId(assaultFightTestid.leaveDialog)).toBeNull();
    expect(screen.getByTestId(assaultFightTestid.screen)).toBeInTheDocument();
    expect(onLeave).not.toHaveBeenCalled();
    expect(host.reports()).toBe(0);
    expect(host.starts()).toHaveLength(1);

    fireEvent.click(screen.getByTestId(assaultFightTestid.menu));
    fireEvent.click(await screen.findByTestId(assaultFightTestid.leaveConfirm));
    expect(onLeave).toHaveBeenCalledTimes(1);
  });

  it("R4582001 without a way back, Menu's Leave goes to the Play menu", async () => {
    at("/assault");
    const host = fightHost();
    renderFight(host);
    await screen.findByTestId(assaultFightTestid.screen);

    fireEvent.click(screen.getByTestId(assaultFightTestid.menu));
    const leave = await screen.findByTestId(assaultFightTestid.leaveConfirm);
    expect(leave).toHaveClass("button-danger");
    fireEvent.click(leave);
    expect(window.location.pathname).toBe(paths.play);
    expect(screen.getByTestId(assaultFightTestid.screen)).toBeInTheDocument();
    expect(host.reports()).toBe(0);
    expect(host.starts()).toHaveLength(1);
    at("/");
  });

  it("R4582001 once the fight has its result, Menu sends the report and leaves without asking", async () => {
    at("/assault");
    const host = fightHost();
    const onAction = vi.fn<OnAction>(() => null);
    const onLeave = vi.fn();
    renderFight(host, onAction, onLeave);
    await screen.findByTestId(assaultFightTestid.screen);
    concedeOnBoard();
    const proceed = await screen.findByTestId(assaultFightTestid.continue);
    await waitFor(() => {
      expect(proceed).toBeEnabled();
    });

    fireEvent.click(screen.getByTestId(assaultFightTestid.menu));
    expect(onAction).toHaveBeenCalledWith(LOST);
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onLeave).not.toHaveBeenCalled();
    expect(window.location.pathname).toBe(paths.play);
    expect(screen.queryByTestId(assaultFightTestid.leaveDialog)).toBeNull();
    at("/");
  });

  it("R4582001 a finished fight whose report could not be read still leaves through onLeave and sends nothing", async () => {
    at("/assault");
    const host = fightHost(["error"]);
    const onAction = vi.fn<OnAction>(() => null);
    const onLeave = vi.fn();
    renderFight(host, onAction, onLeave);
    await screen.findByTestId(assaultFightTestid.screen);
    concedeOnBoard();
    await screen.findByTestId(assaultFightTestid.reportError);

    fireEvent.click(screen.getByTestId(assaultFightTestid.menu));
    expect(onAction).not.toHaveBeenCalled();
    expect(onLeave).toHaveBeenCalledTimes(1);
    expect(window.location.pathname).toBe("/assault");
    at("/");
  });
});

describe("R4733000 a finished fight keeps its result when the player leaves before Continue", () => {
  it("R4733000 the report is held on arrival, before Continue", async () => {
    const host = fightHost();
    const onAction = vi.fn<OnAction>(() => null);
    const onHold = vi.fn<(action: AssaultAction) => void>();
    renderFight(host, onAction, undefined, PRACTICE_PACING_FAST, onHold);
    await screen.findByTestId(assaultFightTestid.screen);
    concedeOnBoard();
    const proceed = await screen.findByTestId(assaultFightTestid.continue);
    await waitFor(() => {
      expect(proceed).toBeEnabled();
    });

    // Held, sent to nothing yet: the board's end stays until Continue.
    expect(onHold).toHaveBeenCalledTimes(1);
    expect(onHold).toHaveBeenCalledWith(LOST);
    expect(onAction).not.toHaveBeenCalled();
    expect(proceed).toBeEnabled();
  });

  it("R4733000 unmounting after the report sends it once, without Continue", async () => {
    const host = fightHost();
    const onAction = vi.fn<OnAction>(() => null);
    renderFight(host, onAction);
    await screen.findByTestId(assaultFightTestid.screen);
    concedeOnBoard();
    const proceed = await screen.findByTestId(assaultFightTestid.continue);
    await waitFor(() => {
      expect(proceed).toBeEnabled();
    });
    expect(onAction).not.toHaveBeenCalled();

    cleanup();
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith(LOST);
  });

  it("R4733000 Continue then unmount sends nothing more", async () => {
    const host = fightHost();
    const onAction = vi.fn<OnAction>(() => null);
    renderFight(host, onAction);
    await screen.findByTestId(assaultFightTestid.screen);
    concedeOnBoard();
    const proceed = await screen.findByTestId(assaultFightTestid.continue);
    await waitFor(() => {
      expect(proceed).toBeEnabled();
    });

    fireEvent.click(proceed);
    expect(onAction).toHaveBeenCalledTimes(1);
    cleanup();
    expect(onAction).toHaveBeenCalledTimes(1);
  });

  it("R4733000 the attempt's refusal of the report shows, and Continue may be pressed again", async () => {
    const onAction = vi.fn<OnAction>(() => null);
    onAction.mockReturnValueOnce({ say: () => "The attempt is over." });
    renderFight(fightHost(), onAction);
    await screen.findByTestId(assaultFightTestid.screen);
    concedeOnBoard();
    const proceed = await screen.findByTestId(assaultFightTestid.continue);
    await waitFor(() => {
      expect(proceed).toBeEnabled();
    });
    expect(screen.queryByTestId(assaultFightTestid.actRefusal)).toBeNull();

    fireEvent.click(proceed);
    const line = screen.getByTestId(assaultFightTestid.actRefusal);
    expect(line).toHaveTextContent("The attempt is over.");
    expect(line).toHaveAttribute("role", "alert");
    expect(line.parentElement).toBe(proceed.parentElement);
    expect(proceed).toBeEnabled();

    fireEvent.click(proceed);
    expect(onAction.mock.calls).toEqual([[LOST], [LOST]]);
    expect(screen.queryByTestId(assaultFightTestid.actRefusal)).toBeNull();
    expect(proceed).toBeDisabled();

    fireEvent.click(proceed);
    cleanup();
    expect(onAction).toHaveBeenCalledTimes(2);
  });

  it("R4733000 Menu after a refused report still goes to the Play menu", async () => {
    at("/assault");
    const onAction = vi.fn<OnAction>(() => ({ say: () => "The attempt is over." }));
    const onHold = vi.fn<(action: AssaultAction) => void>();
    const onLeave = vi.fn();
    renderFight(fightHost(), onAction, onLeave, PRACTICE_PACING_FAST, onHold);
    await screen.findByTestId(assaultFightTestid.screen);
    concedeOnBoard();
    const proceed = await screen.findByTestId(assaultFightTestid.continue);
    await waitFor(() => {
      expect(proceed).toBeEnabled();
    });
    fireEvent.click(proceed);
    expect(screen.getByTestId(assaultFightTestid.actRefusal)).toBeInTheDocument();

    fireEvent.click(screen.getByTestId(assaultFightTestid.resultMenu));
    expect(window.location.pathname).toBe(paths.play);
    expect(onLeave).not.toHaveBeenCalled();
    expect(screen.queryByTestId(assaultFightTestid.leaveDialog)).toBeNull();
    expect(onHold.mock.calls).toEqual([[LOST]]);
    at("/");
  });
});

describe("R4742000 the Assault fight's result panel offers Main menu", () => {
  async function finished(onAction: Mock<OnAction>, onLeave?: () => void): Promise<HTMLElement> {
    renderFight(fightHost(), onAction, onLeave);
    await screen.findByTestId(assaultFightTestid.screen);
    expect(screen.queryByTestId(assaultFightTestid.resultMenu)).toBeNull();
    concedeOnBoard();
    const proceed = await screen.findByTestId(assaultFightTestid.continue);
    await waitFor(() => {
      expect(proceed).toBeEnabled();
    });
    return proceed;
  }

  it("R4742000 the result panel's Main menu follows Continue, sends the report once and goes to the Play menu without calling onLeave", async () => {
    at("/assault");
    const onAction = vi.fn<OnAction>(() => null);
    const onLeave = vi.fn();
    const proceed = await finished(onAction, onLeave);

    const menu = screen.getByTestId(assaultFightTestid.resultMenu);
    expect(menu).toHaveTextContent("Main menu");
    expect(menu.parentElement).toBe(proceed.parentElement);
    expect(proceed.parentElement?.firstElementChild).toBe(proceed);
    expect(proceed).toHaveClass("button-primary");
    expect(proceed.compareDocumentPosition(menu) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();

    fireEvent.click(menu);
    expect(onAction).toHaveBeenCalledWith(LOST);
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onLeave).not.toHaveBeenCalled();
    expect(window.location.pathname).toBe(paths.play);
    expect(screen.queryByTestId(assaultFightTestid.leaveDialog)).toBeNull();
    at("/");
  });

  it("R4742000 without a way back the panel's Main menu sends the report and goes to the Play menu", async () => {
    at("/assault");
    const onAction = vi.fn<OnAction>(() => null);
    await finished(onAction);

    fireEvent.click(screen.getByTestId(assaultFightTestid.resultMenu));
    expect(onAction).toHaveBeenCalledWith(LOST);
    expect(window.location.pathname).toBe(paths.play);
    expect(screen.queryByTestId(assaultFightTestid.leaveDialog)).toBeNull();
    at("/");
  });
});

describe("R5125000 a finished fight's result offers its replay", () => {
  /** `kept`: the worker kept the conceded fight. */
  async function conceded(kept: boolean, onAction: Mock<OnAction> = vi.fn<OnAction>(() => null)): Promise<AssaultFightHost> {
    const host = fightHost([], "failed", 0, {}, false, kept);
    renderFight(host, onAction);
    await screen.findByTestId(assaultFightTestid.screen);
    concedeOnBoard();
    const proceed = await screen.findByTestId(assaultFightTestid.continue);
    await waitFor(() => {
      expect(proceed).toBeEnabled();
    });
    return host;
  }

  it("R5125000 Watch the replay opens the kept fight through the worker with the enemy's name, and Back returns to the result", async () => {
    const onAction = vi.fn<OnAction>(() => null);
    const host = await conceded(true, onAction);
    const watch = screen.getByTestId(assaultFightTestid.watchReplay);
    expect(watch).toHaveTextContent("Watch the replay");
    // R4742000
    expect(screen.getByTestId(assaultFightTestid.resultMenu).compareDocumentPosition(watch) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();

    fireEvent.click(watch);
    const player = await screen.findByTestId(replayTestid.player);
    await waitFor(() => {
      expect(player).toHaveAttribute("data-step", "0");
    });
    expect(host.requests.filter((body) => body.type === "replay")[0]).toMatchObject({ type: "replay", game: 3, from: 0 });
    expect(screen.getByTestId("hero-opponent").querySelector(".hero-seat")).toHaveTextContent("Rogue Model");
    expect(onAction).not.toHaveBeenCalled();

    fireEvent.click(screen.getByTestId(replayTestid.back));
    const proceed = await screen.findByTestId(assaultFightTestid.continue);
    expect(screen.queryByTestId(replayTestid.player)).toBeNull();
    fireEvent.click(proceed);
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith(LOST);
  });

  it("R5125000 a fight the worker did not keep offers no replay", async () => {
    await conceded(false);
    expect(screen.queryByTestId(assaultFightTestid.watchReplay)).toBeNull();
  });
});

describe("R4582002 the fight shows what the Assault holds", () => {
  it("R4582002 the enemy's upgrades are listed beside its hero, each by name, stacks and effect", async () => {
    renderFight(fightHost());
    await screen.findByTestId(assaultFightTestid.screen);

    fireEvent.click(screen.getByRole("button", { name: "Boosts: 2" }));
    const armor = screen.getByTestId(assaultFightTestid.upgrade("heroArmor"));
    expect(armor).toHaveTextContent("Hardened Shell");
    expect(armor).toHaveTextContent("×2");
    expect(armor).toHaveTextContent("Its hero starts with Armor.");
    const radiant = screen.getByTestId(assaultFightTestid.upgrade("radiant"));
    expect(radiant).toHaveTextContent("Fine-Tuned");
    expect(radiant).toHaveTextContent("More of its cards start Radiant.");
  });

  it("R4582002 a level with no upgrade shows no tray", async () => {
    plan.setup = { ...SETUP, level: { ...LEVEL, upgrades: [] } };
    renderFight(fightHost());
    await screen.findByTestId(assaultFightTestid.screen);

    expect(screen.queryByTestId(assaultFightTestid.upgrades)).toBeNull();
  });

  it("R4582002 a Commander's name is on its hero; a normal enemy's hero keeps the default label", async () => {
    plan.setup = COMMANDER_SETUP;
    renderFight(fightHost());
    await screen.findByTestId(assaultFightTestid.screen);
    expect(screen.getByTestId(testid.hero("opponent")).querySelector(".hero-seat")).toHaveTextContent("Commander Vex");

    cleanup();
    plan.setup = SETUP;
    renderFight(fightHost());
    await screen.findByTestId(assaultFightTestid.screen);
    expect(screen.getByTestId(testid.hero("opponent")).querySelector(".hero-seat")).toHaveTextContent("Opponent");
  });

  it("R4582002 the rail lists a live modifier under the enemy's name", async () => {
    renderFight(fightHost([], "failed", 0, { opponent: opponentModifiers }));
    await screen.findByTestId(assaultFightTestid.screen);

    const chip = screen.getByTestId(modifierListTestid.chip);
    expect(chip).toHaveAttribute("data-count", String(opponentModifiers.length));
    fireEvent.click(chip);
    const panel = await screen.findByTestId(modifierListTestid.panel);

    const side = panel.querySelector('[data-side="opponent"]');
    expect(side?.querySelector(".modifier-list__who")).toHaveTextContent("Rogue Model");
    expect(side?.querySelector(".modifier-list__who")?.textContent).toBe(screen.getByTestId(assaultFightTestid.enemy).textContent);
    for (const modifier of opponentModifiers) expect(side).toHaveTextContent(modifier.label);
    expect(panel.querySelector('[data-side="you"]')).toBeNull();
  });
});

describe("R9486000 a Tower fight wears the saved deck's portrait and looks", () => {
  function item(kind: CosmeticKind, nth: number): string {
    const found = cosmeticsOf(kind).filter((cosmetic) => !cosmetic.default)[nth];
    if (found === undefined) throw new Error(`no ${kind} item`);
    return found.id;
  }

  const DECK = { table: item("table", 0), field: item("field", 0), cardBack: item("cardBack", 0) };
  const ACCOUNT = { table: item("table", 1), field: item("field", 1), cardBack: item("cardBack", 1) };
  const LOOKS: AssaultLooks = { portrait: "gary", cosmetics: DECK };

  beforeEach(() => {
    writeCosmetics(ACCOUNT);
  });

  afterEach(() => {
    resetCosmeticsForTests();
    vi.restoreAllMocks();
  });

  function fight(host: AssaultFightHost, looks?: AssaultLooks | null): void {
    render(
      <AssaultFightScreen state={STATE} day={DAY} looks={looks} onAction={vi.fn(() => null)} onHold={vi.fn()} hostFactory={host.factory} pacing={PRACTICE_PACING_FAST} />,
    );
  }

  const heroPortraits = (): (string | null)[] =>
    ["hero-you", "hero-opponent"].map(
      (id) => screen.getByTestId(id).querySelector(".hero-portrait")?.getAttribute("data-portrait") ?? null,
    );

  async function faces(): Promise<(string | null)[]> {
    await screen.findByTestId(assaultFightTestid.screen);
    await waitFor(() => {
      expect(heroPortraits()).not.toContain(null);
    });
    return heroPortraits();
  }

  function expectWorn(worn: typeof DECK): void {
    expect(document.querySelector(".field")).toHaveAttribute("data-table", worn.table);
    expect(document.querySelector(".board")).toHaveAttribute("data-backdrop", worn.field);
    expect(screen.getByTestId("library-you")).toHaveAttribute("data-card-back", worn.cardBack);
  }

  it("R9486000 a saved deck's portrait, playmat, backdrop and card back are on the player's side", async () => {
    const host = fightHost();
    fight(host, LOOKS);

    expect((await faces())[0]).toBe("gary");
    expectWorn(DECK);
    expect(screen.getByTestId("library-opponent")).not.toHaveAttribute("data-card-back");
    expect(host.starts()[0]?.portraits).toEqual({ p1: "gary", p2: heroPortraits()[1] });
  });

  it("R9486000 with no looks the board wears the account's", async () => {
    const host = fightHost();
    fight(host);
    await faces();

    expectWorn(ACCOUNT);
  });

  it("R9486000 a remount resumes with the same two faces", async () => {
    const random = vi.spyOn(Math, "random").mockReturnValue(0);
    const first = fightHost();
    fight(first);
    const before = await faces();
    cleanup();

    // A reload: a fresh page, whose `Math.random` answers otherwise.
    random.mockReturnValue(0.999);
    const again = fightHost([], "started");
    fight(again);

    expect(await faces()).toEqual(before);
    expect(again.resumes()[0]?.portraits).toEqual(first.resumes()[0]?.portraits);
    expect(again.starts()).toHaveLength(0);
  });

  it("R9486000 Watch the replay draws the faces the board drew", async () => {
    const host = fightHost([], "failed", 0, {}, false, true);
    fight(host, LOOKS);
    const drawn = await faces();
    expect(drawn[0]).toBe("gary");
    concedeOnBoard();

    fireEvent.click(await screen.findByTestId(assaultFightTestid.watchReplay));
    const player = await screen.findByTestId(replayTestid.player);
    await waitFor(() => {
      expect(player).toHaveAttribute("data-step", "0");
    });
    await waitFor(() => {
      expect(heroPortraits()).toEqual(drawn);
    });
  });
});

/** #9589: the screen on its own host, whose practice worker the test drives. */
function renderOnWorkers(): ReturnType<typeof practiceWorkers> {
  const workers = practiceWorkers();
  render(<AssaultFightScreen state={STATE} day={DAY} onAction={vi.fn(() => null)} onHold={vi.fn()} pacing={PRACTICE_PACING_FAST} />);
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
    expect(screen.getByTestId(assaultFightTestid.loading)).toBeInTheDocument();
    expect(screen.queryByTestId(assaultFightTestid.failed)).toBeNull();
  });

  it("R9589000 after a worker that never loaded, Try again makes a new worker and resumes the kept fight", async () => {
    stubDeployedBuild("current");
    const workers = renderOnWorkers();
    act(() => {
      must(workers()[0], "worker 0").fail();
    });
    expect(await screen.findByTestId(assaultFightTestid.failed)).toBeInTheDocument();

    fireEvent.click(screen.getByTestId(assaultFightTestid.retry));
    expect(workers()).toHaveLength(2);
    const next = must(workers()[1], "worker 1");
    const [resume] = requestsOf(next);
    expect(resume?.type).toBe("resume");
    act(() => {
      next.answer(started(resume?.id ?? 0));
    });
    await screen.findByTestId(assaultFightTestid.screen);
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
    fireEvent.click(await screen.findByTestId(assaultFightTestid.retry));
    act(() => {
      must(workers()[1], "worker 1").fail();
    });
    fireEvent.click(await screen.findByTestId(assaultFightTestid.retry));

    expect(workers()).toHaveLength(3);
    expect(requestsOf(must(workers()[2], "worker 2")).map((request) => request.type)).toEqual(["start"]);
  });

  it("R9589000 the stopped screen offers Reload, which reloads the page", async () => {
    renderFight(fightHost([], "failed", 1));
    expect(await screen.findByTestId(assaultFightTestid.failed)).toBeInTheDocument();
    expect(reloadPage).not.toHaveBeenCalled();

    fireEvent.click(screen.getByTestId(assaultFightTestid.reload));
    expect(reloadPage).toHaveBeenCalledTimes(1);
  });
});
