// `/practice` with the tutorial (SPEC §9.10): the lesson path tops the lobby, a lesson starts as a
// practice game that names it, and plays under the tutorial's HUD with the coach over the board.
// Seams are injected as in practice.test.tsx, plus a small fake coach script; the fake host decides
// the game's outcome.

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { CATALOG } from "@jackioh/cards";
import { opponentOf } from "@jackioh/shared";
import type { CardDefs, PlayerId } from "@jackioh/shared";

import { readCardSettings } from "../cards/settings.ts";
import type { Account } from "../net/gate.ts";
import { PRACTICE_PACING_FAST } from "../practice/config.ts";
import type { PracticeHost } from "../practice/host.ts";
import type { PracticeRequestBody, PracticeResponse, PracticeSnapshot, PracticeStartConfig } from "../practice/protocol.ts";
import { practiceTestid } from "../practice/testids.ts";
import { baseView, card, emptySide } from "../test/fixtures.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { settle } from "../test/settle.ts";
import type { LessonScript } from "../tutorial/coach.ts";
import { TUTORIAL_LESSONS } from "../tutorial/lessons.ts";
import { __resetTutorialProgressForTests, markLessonComplete, readTutorialProgress } from "../tutorial/progress.ts";
import { tutorialTestid } from "../tutorial/testids.ts";
import { expectOnePageTitle } from "../test/pageTitle.ts";
import PracticeRoute, { practiceLessonRedirect, type PracticePage } from "./practice.tsx";
import { lesson } from "../test/lookups.ts";

const ANONYMOUS: Account = { kind: "anonymous" };

/** Every lesson gets this script: a welcome that holds the AI, then "end your turn". */
const FAKE_SCRIPT: LessonScript = {
  lessonId: "fake",
  steps: [
    { id: "welcome", kind: "info", title: "Welcome", text: "This is the board.", anchor: { kind: "hand" }, holdAi: true },
    {
      id: "end",
      kind: "moment",
      title: "End your turn",
      text: "Press End turn.",
      anchor: { kind: "endTurn" },
      done: (ctx, since) => ctx.view.turn !== since.turn,
    },
    { id: "last", kind: "info", title: "Well played", text: "Finish the game.", final: true },
  ],
  tips: [],
};

// the scripted host: `endTurn` wins the game for the human, `concede` loses it

type HostOptions = { aiToAct?: boolean; defs?: CardDefs };

type RouteHost = {
  factory: () => PracticeHost;
  requests: PracticeRequestBody[];
  starts(): PracticeStartConfig[];
};

function snapshotFor(human: PlayerId, aiToAct: boolean, over: Partial<PracticeSnapshot["view"]> = {}): PracticeSnapshot {
  const ai = opponentOf(human);
  return {
    view: baseView({
      viewer: human,
      turn: 1,
      active: aiToAct ? ai : human,
      phase: "main",
      you: emptySide(human, { hand: [card({ instanceId: "h1", defId: "core-008", cost: 1 })] }),
      opponent: emptySide(ai, { hand: { count: 4 } }),
      ...over,
    }),
    legal: aiToAct ? [] : [{ type: "endTurn" }, { type: "concede" }],
    aiToAct,
    error: null,
  };
}

function routeHost(options: HostOptions = {}): RouteHost {
  const requests: PracticeRequestBody[] = [];
  let id = 0;
  let human: PlayerId = "p1";
  const host: PracticeHost = {
    request(body) {
      requests.push(body);
      id += 1;
      const mine = id;
      let response: PracticeResponse;
      switch (body.type) {
        case "start":
        case "resume":
          human = body.config.humanSeat;
          response = {
            id: mine,
            type: "started",
            snapshot: snapshotFor(human, options.aiToAct ?? false),
            defs: options.defs ?? {},
            aiSeat: opponentOf(human),
          };
          break;
        case "act":
          response = {
            id: mine,
            type: "snapshot",
            snapshot:
              body.action.type === "endTurn"
                ? { ...snapshotFor(human, false, { turn: 2, result: { winner: human, reason: "hero-death" } }), legal: [] }
                : body.action.type === "concede"
                  ? { ...snapshotFor(human, false, { result: { winner: opponentOf(human), reason: "concede" } }), legal: [] }
                  : snapshotFor(human, false),
          };
          break;
        case "aiStep":
          response = { id: mine, type: "snapshot", snapshot: snapshotFor(human, false) };
          break;
        case "catalog":
          response = { id: mine, type: "catalog", defs: {} };
          break;
        case "replays":
        case "replay":
          // R768: nothing on screen asks yet.
          response = { id: mine, type: "failed", message: "this route keeps no replays" };
          break;
        case "claim":
          // R1303000: a lesson is never on a server seed, so it never claims.
          response = { id: mine, type: "failed", message: "a lesson earns nothing" };
          break;
        case "runReport":
          // R2706000: a lesson is no dungeon run's fight, so it reports nothing to a run.
          response = { id: mine, type: "failed", message: "this practice game is not a dungeon run's fight" };
          break;
        case "assaultReport":
          // R4582000: a lesson is no Infinite Assault fight, so it reports nothing to an attempt.
          response = { id: mine, type: "failed", message: "this practice game is not an Infinite Assault fight" };
          break;
        case "undo":
        case "reset":
        case "puzzleReport":
          // R8355001, R8355002: a lesson is no puzzle.
          response = { id: mine, type: "failed", message: "only a puzzle is undone or reset" };
          break;
        case "timerFired":
          // R1563006: a lesson sets no timer, so none comes due.
          response = { id: mine, type: "failed", message: "a lesson sets no timer" };
          break;
        case "debug":
          response = {
            id: mine,
            type: "debug",
            debug: {
              seed: "s",
              decks: [[], []],
              handicaps: {},
              log: [],
              state: {},
              hash: "0",
              difficulty: "easy",
              humanSeat: human,
              lesson: "basics",
            },
          };
          break;
      }
      return Promise.resolve(response);
    },
    dispose() {},
  };
  return {
    factory: () => host,
    requests,
    starts: () => requests.flatMap((body) => (body.type === "start" ? [body.config] : [])),
  };
}

function renderRoute(host: RouteHost, page: PracticePage = "tutorial"): ReturnType<typeof render> {
  return render(
    <PracticeRoute
      page={page}
      hostFactory={host.factory}
      pacing={PRACTICE_PACING_FAST}
      account={ANONYMOUS}
      loadDecks={vi.fn(() => Promise.reject(new Error("an anonymous page has no decks")))}
      coachScript={() => FAKE_SCRIPT}
    />,
  );
}

function visit(search: string, path = "/tutorial"): void {
  window.history.replaceState(null, "", `${path}${search}`);
}

function before(a: Element, b: Element): boolean {
  return (a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;
}

beforeEach(() => {
  visit("");
  window.localStorage.clear();
  __resetTutorialProgressForTests();
  vi.stubGlobal("fetch", vi.fn(() => Promise.reject(new Error("practice needs no server"))));
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  vi.useRealTimers();
  delete window.__jackiohPractice;
  delete window.__jackiohTutorial;
  window.localStorage.clear();
  __resetTutorialProgressForTests();
  window.history.replaceState(null, "", "/");
});

describe("the lesson path on /tutorial", () => {
  it("R8375000 is the tutorial page's whole lobby, under Back and the page's H1, with no practice setup", async () => {
    renderRoute(routeHost());
    await settle({ ticks: 10 });
    const back = screen.getByTestId("nav-back");
    const title = screen.getByRole("heading", { level: 1, name: "Tutorial" });
    const path = screen.getByTestId(tutorialTestid.path);
    expect(before(back, path)).toBe(true);
    expect(screen.getAllByRole("heading", { level: 1 })).toEqual([title]);
    expect(before(title, path)).toBe(true);
    expect(screen.queryByTestId(practiceTestid.setup)).toBeNull();
    expect(screen.queryByRole("heading", { name: "Practice against the AI" })).toBeNull();
  });

  it("R8375000 /practice is the setup alone: no lesson path, no Learn to play", async () => {
    visit("", "/practice");
    renderRoute(routeHost(), "practice");
    await settle({ ticks: 10 });
    expect(screen.getByRole("heading", { level: 1, name: "Practice" })).toBeInTheDocument();
    expect(screen.getByTestId(practiceTestid.setup)).toBeInTheDocument();
    expect(screen.queryByTestId(tutorialTestid.path)).toBeNull();
    expect(screen.queryByTestId(tutorialTestid.hidden)).toBeNull();
    expect(screen.queryByRole("heading", { name: "Learn to play" })).toBeNull();
  });

  it("R8375000 /practice?lesson=<id> goes on to /tutorial?lesson=<id>, its other params kept, and starts nothing itself", async () => {
    const search = `?lesson=${lesson(2).id}&pace=fast`;
    visit(search, "/practice");
    const host = routeHost();
    renderRoute(host, "practice");
    await settle({ ticks: 10 });
    expect(window.location.pathname).toBe("/tutorial");
    expect(window.location.search).toBe(search);
    expect(host.starts()).toEqual([]);
    expect(practiceLessonRedirect("?lesson=no-such-lesson")).toBeNull();
    expect(practiceLessonRedirect("")).toBeNull();
  });

  it("R8375000 the tutorial's page starts no free game from ?difficulty= and ?deck=", async () => {
    visit("?difficulty=easy&deck=random");
    const host = routeHost();
    renderRoute(host);
    await settle({ ticks: 10 });
    expect(host.starts()).toEqual([]);
    expect(screen.getByTestId(tutorialTestid.path)).toBeInTheDocument();
  });

  it("R3223000 each lobby has one visible h1, the PageTitle, and its section heading is an h2 of one class", async () => {
    renderRoute(routeHost());
    await settle({ ticks: 10 });
    expectOnePageTitle("Tutorial");
    const learn = screen.getByRole("heading", { name: "Learn to play" });
    cleanup();
    visit("", "/practice");
    renderRoute(routeHost(), "practice");
    await settle({ ticks: 10 });
    expectOnePageTitle("Practice");
    const practice = screen.getByRole("heading", { name: "Practice against the AI" });
    for (const heading of [learn, practice]) {
      expect(heading.tagName).toBe("H2");
      expect(heading).toHaveClass("section-heading");
    }
  });

  it("Start sends a practice start that names the lesson, on the lesson's own seed and seat", async () => {
    visit("?seed=mine&seat=p2");
    const host = routeHost();
    renderRoute(host);
    await settle({ ticks: 10 });
    fireEvent.click(screen.getByTestId(tutorialTestid.lessonStart(lesson(1).id)));
    await settle({ ticks: 10 });
    expect(host.starts()).toEqual([
      { seed: lesson(1).seed, difficulty: "easy", humanSeat: lesson(1).humanSeat, deck: { kind: "random" }, lesson: lesson(1).id },
    ]);
  });

  it("a locked lesson's button starts nothing", async () => {
    const host = routeHost();
    renderRoute(host);
    await settle({ ticks: 10 });
    fireEvent.click(screen.getByTestId(tutorialTestid.lessonStart(lesson(2).id)));
    await settle({ ticks: 10 });
    expect(host.starts()).toEqual([]);
    expect(screen.getByTestId(tutorialTestid.path)).toBeInTheDocument();
  });
});

describe("?lesson= starts a lesson at once", () => {
  it("?lesson=<id> autostarts it, and neither ?seed= nor ?seat= overrides the lesson's", async () => {
    visit(`?lesson=${lesson(2).id}&seed=other&seat=p2&pace=fast`);
    const host = routeHost();
    renderRoute(host);
    await settle({ ticks: 10 });
    expect(host.starts()).toHaveLength(1);
    expect(host.starts()[0]).toMatchObject({ seed: lesson(2).seed, humanSeat: lesson(2).humanSeat, lesson: lesson(2).id });
    expect(screen.getByTestId(tutorialTestid.hud)).toHaveAttribute("data-lesson", lesson(2).id);
  });

  it("an unknown lesson id is dropped: the lobby shows, and nothing starts", async () => {
    visit("?lesson=no-such-lesson");
    const host = routeHost();
    renderRoute(host);
    await settle({ ticks: 10 });
    expect(host.starts()).toEqual([]);
    expect(screen.getByTestId(tutorialTestid.path)).toBeInTheDocument();
  });
});

describe("a lesson plays under the tutorial HUD with the coach", () => {
  async function startLesson(number = 1, options: HostOptions = {}): Promise<RouteHost> {
    visit(`?lesson=${lesson(number).id}`);
    const host = routeHost(options);
    renderRoute(host);
    await settle({ ticks: 10 });
    return host;
  }

  it("the HUD names the lesson and the step, and the practice HUD is not drawn", async () => {
    await startLesson();
    const hud = screen.getByTestId(tutorialTestid.hud);
    expect(hud).toHaveTextContent(`Tutorial ·Lesson 1: ${lesson(1).title}`);
    expect(screen.getByTestId(tutorialTestid.step)).toHaveTextContent("Step 1 of 3");
    expect(screen.queryByTestId(practiceTestid.hud)).toBeNull();
    expect(screen.getByTestId("game")).toBeInTheDocument();
    expect(screen.getByTestId(tutorialTestid.coach)).toHaveAttribute("data-coach-step", "welcome");
  });

  it("#7060 the HUD's lesson title and both step lines read in the reader's digits", async () => {
    const restore = writeArabicDigits();
    try {
      await startLesson();
      const hud = screen.getByTestId(tutorialTestid.hud);
      expect(hud).toHaveTextContent(`Lesson ${arabicDigits(1)}: ${lesson(1).title}`);
      expect(screen.getByTestId(tutorialTestid.step)).toHaveTextContent(`Step ${arabicDigits(1)} of ${arabicDigits(3)}`);
      expect(screen.getByTestId(tutorialTestid.step)).toHaveTextContent(`${arabicDigits(1)}/${arabicDigits(3)}`);
      expect(screen.getByRole("heading", { level: 1, name: `Lesson ${arabicDigits(1)}: ${lesson(1).title}` })).toBeInTheDocument();
    } finally {
      restore();
    }
  });

  it("R314 without Skip step no step strands the player: no Skip in the HUD or the bubble, Got it moves an info step on, and Leave tutorial is in the HUD", async () => {
    await startLesson();
    const hud = screen.getByTestId(tutorialTestid.hud);
    const coach = (): HTMLElement => screen.getByTestId(tutorialTestid.coach);
    const noSkip = (): void => {
      expect(screen.queryByTestId("tutorial-skip")).toBeNull();
      expect(screen.queryByTestId("coach-skip")).toBeNull();
      expect(screen.queryAllByRole("button", { name: /skip/i })).toEqual([]);
      expect(within(hud).queryAllByText(/skip/i)).toEqual([]);
      expect(within(coach()).queryAllByText(/skip/i)).toEqual([]);
    };
    const exit = within(hud).getByRole("button", { name: "Leave tutorial" });
    expect(exit).toBe(screen.getByTestId(tutorialTestid.exit));
    noSkip();

    // The welcome is an info step: Got it, its only button, moves the coach on.
    expect(coach()).toHaveAttribute("data-coach-step", "welcome");
    expect(within(coach()).getAllByRole("button").map((button) => button.textContent)).toEqual(["Got it"]);
    fireEvent.click(within(coach()).getByRole("button", { name: "Got it" }));
    expect(screen.getByTestId(tutorialTestid.step)).toHaveTextContent("Step 2 of 3");
    expect(coach()).toHaveAttribute("data-coach-step", "end");

    // "End your turn" asks for an action: no button in the bubble, and still no Skip, but Exit.
    expect(within(coach()).queryAllByRole("button")).toEqual([]);
    noSkip();
    expect(within(hud).getByRole("button", { name: "Leave tutorial" })).toBe(exit);
  });

  it("a holdAi step holds the AI until Got it", async () => {
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
    const host = await startLesson(1, { aiToAct: true });
    await settle({ ticks: 10 });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(PRACTICE_PACING_FAST.firstActionMs + 1);
    });
    expect(host.requests.some((body) => body.type === "aiStep")).toBe(false);

    fireEvent.click(screen.getByTestId(tutorialTestid.coachAck));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(PRACTICE_PACING_FAST.firstActionMs + 1);
    });
    expect(host.requests.some((body) => body.type === "aiStep")).toBe(true);
  });

  it("Leave tutorial asks first mid-lesson; Keep playing stays, Leave goes back to the lesson path", async () => {
    await startLesson();
    const exit = screen.getByTestId(tutorialTestid.exit);
    expect(exit).toHaveAttribute("aria-haspopup", "dialog");
    fireEvent.click(exit);
    const leave = screen.getByTestId(practiceTestid.leave);
    expect(leave).toHaveTextContent("go back to the lessons");
    fireEvent.click(within(leave).getByTestId(practiceTestid.leaveStay));
    expect(screen.queryByTestId(practiceTestid.leave)).toBeNull();
    expect(screen.getByTestId(tutorialTestid.hud)).toBeInTheDocument();

    fireEvent.click(screen.getByTestId(tutorialTestid.exit));
    fireEvent.click(screen.getByTestId(practiceTestid.leaveConfirm));
    await settle({ ticks: 10 });
    expect(screen.queryByTestId(tutorialTestid.hud)).toBeNull();
    expect(screen.getByTestId(tutorialTestid.path)).toBeInTheDocument();
  });

  it("a win completes the lesson at once; the dialog opens the next lesson on its own seed", async () => {
    const host = await startLesson(1);
    fireEvent.click(screen.getByTestId("end-turn"));
    await settle({ ticks: 10 });
    expect(readTutorialProgress().completed).toEqual([lesson(1).id]);

    const dialog = await screen.findByTestId(tutorialTestid.result);
    expect(dialog).toHaveAttribute("data-outcome", "win");
    expect(dialog).toHaveTextContent(`Lesson 2: ${lesson(2).title} is unlocked.`);
    expect(screen.queryByTestId(practiceTestid.result)).toBeNull();

    // Closed, it comes back from the HUD's outcome chip; once over, Exit leaves without asking.
    fireEvent.click(screen.getByTestId(tutorialTestid.viewBoard));
    expect(screen.queryByTestId(tutorialTestid.result)).toBeNull();
    fireEvent.click(screen.getByTestId(tutorialTestid.outcome));
    expect(screen.getByTestId(tutorialTestid.result)).toBeInTheDocument();

    fireEvent.click(screen.getByTestId(tutorialTestid.next));
    await settle({ ticks: 10 });
    expect(host.starts().at(-1)).toMatchObject({ seed: lesson(2).seed, lesson: lesson(2).id });
    expect(screen.getByTestId(tutorialTestid.hud)).toHaveAttribute("data-lesson", lesson(2).id);
  });

  it("R2434002 a concede is a loss: it says so, offers the lesson's tip and Retry, which plays the same lesson on the same seed", async () => {
    const host = await startLesson(1);
    // Concede asks first (ConfirmConcede): the dialog's own Concede concedes.
    fireEvent.click(screen.getByTestId("concede"));
    fireEvent.click(screen.getByTestId("concede-confirm"));
    // The scripted host answers outside `act`, so the dialog's effect that keeps the loss can run after
    // `findByTestId` sees the dialog; `settle` flushes it first, as the win's test does.
    await settle({ ticks: 10 });
    const dialog = await screen.findByTestId(tutorialTestid.result);
    expect(dialog).toHaveAttribute("data-outcome", "loss");
    expect(dialog).toHaveTextContent("You conceded. That counts as a loss.");
    expect(dialog).toHaveTextContent(`Tip: ${lesson(1).retryTip}`);
    expect(readTutorialProgress().completed).toEqual([]);
    expect(readTutorialProgress().lost).toEqual([lesson(1).id]);

    fireEvent.click(screen.getByTestId(tutorialTestid.retry));
    await settle({ ticks: 10 });
    const starts = host.starts();
    expect(starts).toHaveLength(2);
    expect(starts[1]).toEqual(starts[0]);
    expect(starts[1]).not.toBe(starts[0]);
  });

  it("Back to lessons shows the path with the lesson completed", async () => {
    await startLesson(1);
    fireEvent.click(screen.getByTestId("end-turn"));
    await settle({ ticks: 10 });
    fireEvent.click(await screen.findByTestId(tutorialTestid.back));
    await settle({ ticks: 10 });
    expect(screen.getByTestId(tutorialTestid.lesson(lesson(1).id))).toHaveAttribute("data-status", "completed");
    expect(screen.getByTestId(tutorialTestid.lesson(lesson(2).id))).toHaveAttribute("data-status", "unlocked");
  });

  it("R4742000 Main menu in a lesson's result leaves for the Play menu's Solo group with the lesson kept completed", async () => {
    await startLesson(1);
    fireEvent.click(screen.getByTestId("end-turn"));
    await settle({ ticks: 10 });
    fireEvent.click(await screen.findByTestId(tutorialTestid.mainMenu));
    expect(window.location.pathname).toBe("/play");
    expect(window.location.hash).toBe("#solo");
    expect(readTutorialProgress().completed).toEqual([lesson(1).id]);
  });

  it("R8375000 after the last lesson, Play a practice game opens practice's own page", async () => {
    for (const each of TUTORIAL_LESSONS.slice(0, -1)) markLessonComplete(each.id);
    await startLesson(TUTORIAL_LESSONS.length);
    fireEvent.click(screen.getByTestId("end-turn"));
    await settle({ ticks: 10 });
    expect(await screen.findByTestId(tutorialTestid.result)).toHaveAccessibleName("Tutorial complete");
    fireEvent.click(screen.getByTestId(tutorialTestid.playPractice));
    await settle({ ticks: 10 });
    expect(window.location.pathname).toBe("/practice");
    expect(readTutorialProgress().completed).toHaveLength(TUTORIAL_LESSONS.length);
  });

  it("the dev handles: __jackiohTutorial reads the coach live, and the practice handle still works", async () => {
    await startLesson(1);
    const handle = window.__jackiohTutorial;
    expect(handle?.lessonId).toBe(lesson(1).id);
    expect(handle?.display).toMatchObject({ mode: "step", id: "welcome" });
    expect(handle?.suggested).toBeNull();
    fireEvent.click(screen.getByTestId(tutorialTestid.coachAck));
    expect(handle?.display).toMatchObject({ mode: "step", id: "end" });
    expect(window.__jackiohPractice).toBeDefined();
    await expect(window.__jackiohPractice?.snapshot()).resolves.toMatchObject({ lesson: "basics" });

    cleanup();
    expect(window.__jackiohTutorial).toBeUndefined();
  });
});

// R1108000: a lesson's board (practice.tsx) prints no full art; a practice game's still does.
describe("R1108000 a lesson's board prints no full art", () => {
  /** Mr. Vanilla, the card `snapshotFor` holds in hand, and a hero's card, so full art when allowed. */
  function heroDefs(): CardDefs {
    const vanilla = CATALOG["core-008"];
    if (vanilla === undefined) throw new Error("no core-008");
    return { "core-008": vanilla };
  }

  function vanillaFaces(): HTMLElement[] {
    return [...screen.getByTestId("game").querySelectorAll<HTMLElement>(".cf")].filter(
      (face) => face.querySelector(".card-name, .cf-hand-name")?.textContent === "Mr. Vanilla",
    );
  }

  it("R1108000 a lesson's hand prints Mr. Vanilla with its type line and no full art, the Full-art cards setting on", async () => {
    visit(`?lesson=${lesson(1).id}`);
    renderRoute(routeHost({ defs: heroDefs() }));
    await screen.findByTestId(tutorialTestid.hud);
    expect(readCardSettings().fullArt).toBe(true);
    const faces = vanillaFaces();
    expect(faces.length).toBeGreaterThan(0);
    for (const face of faces) {
      expect(face.hasAttribute("data-full-art")).toBe(false);
      expect(face.querySelector(".card-type")).not.toBeNull();
    }
  });

  it("R1108000 a practice game's hand prints the same card in full art", async () => {
    visit("?seed=art1&difficulty=easy&deck=random&seat=p1", "/practice");
    renderRoute(routeHost({ defs: heroDefs() }), "practice");
    // No practice-hud above the board (#2878): the game itself is the start gate.
    await screen.findByTestId("game");
    const faces = vanillaFaces();
    expect(faces.length).toBeGreaterThan(0);
    for (const face of faces) expect(face.getAttribute("data-full-art")).toBe("true");
  });
});
