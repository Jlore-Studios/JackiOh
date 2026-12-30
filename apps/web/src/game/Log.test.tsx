// The game log's wording for events the view redacted (SPEC §10.10, R97, R177). The log is built
// from the event payload alone, so a redacted payload must not read as a real statement.

import { CATALOG } from "@jackioh/cards";
import type { GameEvent, PlayerView } from "@jackioh/shared";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import type { ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { INSPECT_CLOSE, INSPECT_HOVER, INSPECT_SHEET, closeInspect } from "../cards/index.ts";
import { HOVER_DELAY_MS } from "../cards/inspect/index.ts";
import Log, { LOG_CARD_TESTID, keptLineFor } from "./Log.tsx";
import { BoardModeContext, type BoardMode } from "./boardMode.ts";
import { CatalogContext, lookupFromDefs } from "./catalog.ts";
import { LOG_HISTORY_LIMIT } from "./config.ts";
import { testid } from "./contract.ts";
import { LogStepsContext, type LogSteps } from "./logSteps.ts";
import { EMPTY_LOG_HISTORY, advanceLogHistory } from "./useLogHistory.ts";
import { CHINESE } from "../cards/chinese.ts";
import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { baseView, docked, emptySide, fullBoardView, fusedDef, fusedInto, unit, withEvents } from "../test/fixtures.ts";
import { readSheet } from "../test/setup.ts";

/**
 * #4614: what the page says of the log's layout; null where it has none, as the jsdom of
 * every other suite has none (so those suites draw every line, as before). The windowing
 * suite drives it by hand.
 */
const layout = vi.hoisted(() => ({
  viewport: null as { scrollTop: number; clientHeight: number } | null,
}));

vi.mock("./logWindow.ts", async (importOriginal) => ({
  ...(await importOriginal<typeof import("./logWindow.ts")>()),
  readLogViewport: () => layout.viewport,
}));

afterEach(() => {
  cleanup();
  closeInspect();
  vi.useRealTimers();
});

/** A card's printed name: the module names a card by the catalog it carries, with or without one in context. */
const catalogName = (defId: string): string => CATALOG[defId]?.name ?? defId;

describe("Log: whose words", () => {
  it("R10317001 the card game's log says what a card cost, and a Battlegrounds fight's does not", () => {
    const view = withEvents(baseView(), [
      { type: "cardPlayed", player: "p1", instanceId: "c1", defId: "core-041", costPaid: 0 },
      { type: "manaChanged", player: "p1", current: 3, max: 3 },
    ]);
    const said = (mode: BoardMode): string[] => {
      render(
        <BoardModeContext.Provider value={mode}>
          <Log view={view} />
        </BoardModeContext.Provider>,
      );
      const lines = [...screen.getByTestId(testid.log).querySelectorAll(".log-line")].map((li) => li.textContent);
      cleanup();
      return lines;
    };
    const name = catalogName("core-041");
    expect(said("cards")[0]).toBe(`You played ${name} for 0`);
    expect(said("cards")).toHaveLength(2);
    expect(said("battlegrounds")).toEqual([`You played ${name}`]);
  });
});

describe("Log: told from its steps", () => {
  const STEPS = 40;
  const views = Array.from({ length: STEPS }, (_, step) =>
    withEvents(baseView(), [{ type: "buffed", instanceId: "hidden", attack: 0, health: 0 }, { type: "cardPlayed", player: "p1", instanceId: `c${String(step)}`, defId: "core-041", costPaid: step }]),
  );
  const texts = (): string[] => [...screen.getByTestId(testid.log).querySelectorAll(".log-line")].map((li) => li.textContent);
  const keys = (): (string | null)[] => [...screen.getByTestId(testid.log).querySelectorAll(".log-line")].map((li) => li.getAttribute("data-log-key"));
  const log = (at: number, steps: LogSteps | null): ReactElement => (
    <LogStepsContext.Provider value={steps}>
      <Log view={views[at] ?? baseView()} />
    </LogStepsContext.Provider>
  );

  it("R10337000 no line is lost and none is said to be, however many steps are told at once", () => {
    const { rerender } = render(log(1, { views, at: 1 }));
    expect(texts()).toHaveLength(4);
    const before = keys();
    rerender(log(1, { views, at: STEPS - 1 }));
    expect(texts()).toHaveLength(2 * STEPS);
    expect(texts().filter((line) => line.startsWith("You played")).map((line) => Number(line.split(" ").at(-1)))).toEqual(views.map((_, step) => step));
    expect(texts().join("\n")).not.toContain("missing");
    expect(keys().slice(0, 4)).toEqual(before);
    expect(new Set(keys()).size).toBe(2 * STEPS);
    expect(screen.getByTestId(testid.logLive)).toHaveTextContent(texts().at(-1) ?? "");
  });

  it("R10354002 of the step on the board, only what the board has begun to show is told", () => {
    const events = views[1]?.events ?? [];
    const step = (begun?: LogSteps["begun"]): LogSteps => ({ views, at: 1, ...(begun === undefined ? {} : { begun }) });
    const { rerender } = render(log(1, step(new Set())));
    expect(texts()).toHaveLength(2);
    rerender(log(1, step(new Set(events.slice(0, 1)))));
    expect(texts()).toHaveLength(3);
    // One the board shows nothing of is told with the next one it does.
    rerender(log(1, step(new Set(events.slice(1)))));
    expect(texts()).toHaveLength(4);
    rerender(log(1, step()));
    expect(texts()).toHaveLength(4);
  });

  it("#10354 a list of a hundred lines has room for their numbers", () => {
    render(log(1, { views, at: STEPS - 1 }));
    const digits = (): string => screen.getByTestId(testid.log).style.getPropertyValue("--log-digits");
    expect(digits()).toBe("2");
    cleanup();
    render(log(1, { views: [...views, ...views], at: 2 * STEPS - 1 }));
    expect(digits()).toBe("3");
  });

  it("R10337000 a match's log, with no steps, joins its windows and says where it could not", () => {
    const { rerender } = render(log(1, null));
    rerender(log(STEPS - 1, null));
    expect(texts()).toHaveLength(5);
    expect(texts()[2]).toBe("Some events may be missing here");
  });

  it("R10337000 a line opens its card, and is told again to a reader of another language", async () => {
    render(log(1, { views, at: 1 }));
    expect(screen.getAllByTestId(LOG_CARD_TESTID)[0]).toHaveAttribute("data-def-id", "core-041");
    await act(() => setLocale("zh-CN"));
    expect(texts()).toHaveLength(4);
    expect(texts().join("")).not.toContain("played");
    act(() => {
      resetLocaleForTests();
    });
  });
});

describe("Log: redacted events", () => {
  it("R177 says a hidden card was buffed rather than '+0/+0', and names a public buff in full", () => {
    const view = fullBoardView();
    const mine = view.you.units.find((unit) => unit !== null)?.instanceId ?? "";
    const logged = withEvents(view, [
      { type: "buffed", instanceId: "hidden", attack: 0, health: 0 },
      { type: "buffed", instanceId: mine, attack: 2, health: 1 },
    ]);

    render(<Log view={logged} />);

    const lines = [...screen.getByTestId(testid.log).querySelectorAll(".log-line")].map((li) => li.textContent);
    expect(lines[0]).toBe("A hidden card was buffed");
    expect(lines[1]).toMatch(/gained \+2\/\+1$/);
    expect(lines.join("\n")).not.toContain("+0/+0");
  });
});

describe("Log: a line never prints an id or the sentinel (integration QA)", () => {
  function lines(): string[] {
    return [...screen.getByTestId(testid.log).querySelectorAll(".log-line")].map((li) => li.textContent ?? "");
  }

  it("R154 an opponent's trap the viewer may not read fires as a face-down trap, not as 'hidden'", () => {
    const view = fullBoardView();
    render(
      <Log
        view={withEvents(view, [
          { type: "trapFired", instanceId: "hidden", defId: "hidden", controller: "p2", row: "backrow", lane: 2 },
        ])}
      />,
    );
    expect(lines()).toEqual(["The opponent's face-down Trap fired"]);
  });

  it("R370 a card set face down reads as a face-down trap, with the cost its back shows while it stands there", () => {
    const set: GameEvent = { type: "summoned", player: "p2", instanceId: "hidden", defId: "hidden", row: "backrow", lane: 3 };
    const withCost = baseView({ opponent: { ...baseView().opponent, backrow: [null, null, { faceDown: true, cost: 2 }, null, null] } });
    render(<Log view={withEvents(withCost, [set])} />);
    expect(lines()).toEqual(["The opponent's backrow lane 3: a face-down Trap was set, (2) Cost"]);
    cleanup();
    // Gone from the zone (it fired), or a back with no cost: the line claims none.
    render(<Log view={withEvents(baseView(), [set])} />);
    expect(lines()).toEqual(["The opponent's backrow lane 3: a face-down Trap was set"]);
    expect(lines().join("\n")).not.toContain("hidden");
  });

  it("R432 a prompt names what it asks for, and a number a card's text changed names its key in words", () => {
    const view = fullBoardView();
    const unit = view.you.units[0];
    if (unit === null || unit === undefined) throw new Error("the fixture has a unit in lane 1");
    render(
      <Log
        view={withEvents(view, [
          { type: "promptOpened", player: "p2", choiceId: "c1", kind: "pick" },
          { type: "numberChanged", instanceId: unit.instanceId, defId: unit.defId, key: "drawLimit", value: 2 },
          { type: "numberChanged", instanceId: unit.instanceId, defId: unit.defId, key: "cost", value: 1 },
        ])}
      />,
    );
    const text = lines().join("\n");
    expect(text).toContain("must choose cards to take");
    expect(text).toContain("draw limit became 2");
    expect(text).toContain("now costs (1)");
    expect(text).not.toMatch(/\(pick\)|drawLimit/);
  });

  it("names a unit that has left the board from the window's own public events, and never prints its id", () => {
    const view = fullBoardView();
    render(
      <Log
        view={withEvents(view, [
          { type: "summoned", player: "p2", instanceId: "c46", defId: "core-002", row: "units", lane: 1 },
          { type: "attackDeclared", attackerId: "c46", targetId: "hero-p1", forced: false },
          { type: "damage", sourceId: "c46", targetId: "c46", amount: 12, combat: true },
          { type: "attackDeclared", attackerId: "c99", targetId: "c98", forced: false },
        ])}
      />,
    );
    const text = lines();
    expect(text[1]).toBe(`${catalogName("core-002")} attacked your hero`);
    expect(text[2]).toBe(`${catalogName("core-002")} took 12 damage in combat`);
    // Nothing public ever named c99 or c98: they read as units, not as ids.
    expect(text[3]).toBe("A Unit attacked a Unit");
    expect(text.join("\n")).not.toMatch(/\bc\d+\b/);
  });

  it("says mana and summons in words, prints a modifier's label, and leaves out 'finished resolving'", () => {
    const view = fullBoardView();
    const modifier = view.you.modifiers[0];
    render(
      <Log
        view={withEvents(view, [
          { type: "manaChanged", player: "p1", current: 2, max: 2 },
          { type: "summoned", player: "p1", instanceId: "x1", defId: "core-015", row: "units", lane: 1 },
          { type: "cardResolved", player: "p1", instanceId: "x1", defId: "core-015", permanent: true, costPaid: 1 },
          { type: "modifierChanged", player: "p1", modifierId: modifier?.id ?? "", added: true } as never,
          { type: "modifierChanged", player: "p2", modifierId: "m-gone", added: false } as never,
        ])}
      />,
    );
    const text = lines();
    expect(text[0]).toBe("You have 2/2 mana");
    expect(text[1]).toBe(`${catalogName("core-015")} entered your lane 1`);
    expect(text).toHaveLength(4);
    expect(text[2]).toBe(`You gained "${modifier?.label ?? ""}"`);
    expect(text[3]).toBe("Opponent lost an effect");
  });

  it("R1000 a night market reads as a deal at the night market", () => {
    render(<Log view={withEvents(baseView(), [{ type: "promptOpened", player: "p2", choiceId: "c1", kind: "market" }])} />);
    const text = lines().join("\n");
    expect(text).toContain("a deal at the night market");
    expect(text).not.toContain("(market)");
  });

  it("R831003 KY's Papaya's curve reads as drawn across the board, whoever drew it", () => {
    render(
      <Log
        view={withEvents(fullBoardView(), [
          { type: "curveDrawn", player: "p1", cells: [{ player: "p2", row: "units", lane: 3 }] },
          { type: "curveDrawn", player: "p2", cells: [] },
        ])}
      />,
    );
    expect(lines()).toEqual(["You drew the curve y = 2 across the board", "Opponent drew a curve across the board"]);
  });

  it("R1847001 a starscape travel reads as the node its player's map reaches", () => {
    render(
      <Log
        view={withEvents(fullBoardView(), [
          { type: "starscapeTravelled", player: "p1", node: 3, reward: "heal" },
          { type: "starscapeTravelled", player: "p2", node: 20, reward: "edge" },
        ])}
      />,
    );
    expect(lines()).toEqual(["Your starscape map reaches node 3", "The opponent's starscape map reaches node 20"]);
  });

  it("cells that make no curve (off the board, or two in one lane) keep the generic line", () => {
    const cell = (lane: number, player: "p1" | "p2" = "p1"): { player: "p1" | "p2"; row: "units"; lane: number } => ({ player, row: "units", lane });
    render(
      <Log
        view={withEvents(fullBoardView(), [
          { type: "curveDrawn", player: "p1", cells: [] },
          { type: "curveDrawn", player: "p1", cells: [cell(0)] },
          { type: "curveDrawn", player: "p1", cells: [cell(2), cell(2, "p2")] },
        ])}
      />,
    );
    expect(lines()).toEqual([
      "You drew a curve across the board",
      "You drew a curve across the board",
      "You drew a curve across the board",
    ]);
  });

  it("R831003 the log names KY's Papaya's curve as the equation its cells make, read from the caster's side", () => {
    render(
      <Log
        view={withEvents(fullBoardView(), [
          {
            type: "curveDrawn",
            player: "p1",
            cells: [
              { player: "p1", row: "backrow", lane: 1 },
              { player: "p2", row: "units", lane: 2 },
              { player: "p2", row: "backrow", lane: 3 },
              { player: "p2", row: "backrow", lane: 4 },
              { player: "p2", row: "units", lane: 5 },
            ],
          },
          {
            type: "curveDrawn",
            player: "p2",
            cells: [
              { player: "p2", row: "backrow", lane: 1 },
              { player: "p1", row: "units", lane: 2 },
              { player: "p1", row: "backrow", lane: 3 },
              { player: "p1", row: "backrow", lane: 4 },
              { player: "p1", row: "units", lane: 5 },
            ],
          },
        ])}
      />,
    );
    expect(lines()).toEqual([
      "You drew the curve y = −¹⁄₂x² + ⁵⁄₂x across the board",
      "Opponent drew the curve y = −¹⁄₂x² + ⁵⁄₂x across the board",
    ]);
  });

  it("ends the game in words", () => {
    render(<Log view={withEvents(fullBoardView(), [{ type: "gameOver", winner: "p2", reason: "concede" }])} />);
    expect(lines()).toEqual(["Opponent won. You conceded."]);
  });

  it("R860 a kept secret's line names no choice; a revealed one names it", () => {
    render(
      <Log
        view={withEvents(fullBoardView(), [
          { type: "secretChosen", player: "p1", secretId: "secret-1" },
          { type: "secretRevealed", player: "p1", secretId: "secret-1", choice: "greed" },
          { type: "predicted", player: "p2", secretId: "secret-1", guess: "attack", outcome: "won" },
        ])}
      />,
    );
    expect(lines()).toEqual([
      "You kept a secret",
      "Your secret was Greed",
      "Opponent guessed Attack: the reward is canceled",
    ]);
    expect(lines().join("\n")).not.toContain("greed");
  });
});

describe("Log: a line about a card opens that card", () => {
  const lookup = lookupFromDefs(CATALOG);
  const nameOf = (defId: string): string => CATALOG[defId]?.name ?? defId;

  function renderLog(view: PlayerView): void {
    render(
      <CatalogContext.Provider value={lookup}>
        <Log view={view} />
      </CatalogContext.Provider>,
    );
  }

  function cardLines(): HTMLElement[] {
    return within(screen.getByTestId(testid.log)).queryAllByTestId(LOG_CARD_TESTID);
  }

  const PLAY: GameEvent = { type: "cardPlayed", player: "p2", instanceId: "c7", defId: "core-032", costPaid: 2 };

  it("hovering the line with a mouse shows the card's face after the hover delay; leaving hides it", () => {
    vi.useFakeTimers();
    renderLog(withEvents(baseView(), [PLAY]));
    const [line] = cardLines();
    expect(line).toBeDefined();
    if (line === undefined) return;
    expect(line.tagName).toBe("BUTTON");
    expect(line).toHaveAttribute("data-def-id", "core-032");
    expect(line).toHaveTextContent(`Opponent played ${nameOf("core-032")} for 2`);

    fireEvent.pointerEnter(line, { pointerType: "mouse" });
    act(() => {
      vi.advanceTimersByTime(HOVER_DELAY_MS - 1);
    });
    expect(screen.queryByTestId(INSPECT_HOVER)).toBeNull();
    act(() => {
      vi.advanceTimersByTime(1);
    });
    expect(screen.getByTestId(INSPECT_HOVER)).toHaveTextContent(nameOf("core-032"));
    fireEvent.pointerLeave(line, { pointerType: "mouse" });
    expect(screen.queryByTestId(INSPECT_HOVER)).toBeNull();
  });

  it("a click (a tap, Enter or Space on the button) opens the card in the sheet; Escape closes it and gives focus back", () => {
    renderLog(withEvents(baseView(), [PLAY]));
    const [line] = cardLines();
    if (line === undefined) throw new Error("no card line");
    line.focus();
    fireEvent.click(line);
    const sheet = screen.getByTestId(INSPECT_SHEET);
    expect(sheet).toHaveAttribute("role", "dialog");
    expect(sheet).toHaveTextContent(nameOf("core-032"));
    expect(screen.getByTestId(INSPECT_CLOSE)).toHaveFocus();
    fireEvent.keyDown(window, { key: "Escape" });
    expect(screen.queryByTestId(INSPECT_SHEET)).toBeNull();
    expect(line).toHaveFocus();
  });

  it("R97 a line that names no card opens nothing: the sentinel, a hero, a draw, a mana change", () => {
    renderLog(
      withEvents(baseView(), [
        { type: "cardPlayed", player: "p2", instanceId: "hidden", defId: "hidden", costPaid: 1 },
        { type: "summoned", player: "p2", instanceId: "hidden", defId: "hidden", row: "backrow", lane: 3 },
        { type: "damage", sourceId: null, targetId: "hero-p1", amount: 3, combat: false },
        // Even the viewer's own draw, whose card it may read: the log never names a draw.
        { type: "drawn", player: "p1", instanceId: "c1", defId: "core-011" },
        { type: "manaChanged", player: "p1", current: 2, max: 2 },
        { type: "trapFired", instanceId: "hidden", defId: "hidden", controller: "p2", row: "backrow", lane: 2 },
      ] as GameEvent[]),
    );
    expect(cardLines()).toHaveLength(0);
    expect(screen.getByTestId(testid.log).innerHTML).not.toMatch(/core-\d+/);
  });

  it("names a unit that has left the board from the window's own events, as the line's words do", () => {
    renderLog(
      withEvents(baseView(), [
        { type: "summoned", player: "p2", instanceId: "c46", defId: "core-002", row: "units", lane: 1 },
        { type: "attackDeclared", attackerId: "c46", targetId: "hero-p1", forced: false },
        { type: "attackDeclared", attackerId: "c99", targetId: "c98", forced: false },
      ]),
    );
    const lines = cardLines();
    expect(lines.map((line) => line.getAttribute("data-def-id"))).toEqual(["core-002", "core-002"]);
    expect(screen.getByText("A Unit attacked a Unit").querySelector(`[data-testid="${LOG_CARD_TESTID}"]`)).toBeNull();
  });

  it("a line about a card on the board opens the face the board shows it with, and a radiantSet the radiant one", () => {
    vi.useFakeTimers();
    const view = fullBoardView();
    const radiantUnit = view.you.units.find((u) => u !== null && u.radiant);
    if (radiantUnit === undefined || radiantUnit === null) throw new Error("the fixture has a radiant unit");
    renderLog(
      withEvents(view, [
        { type: "buffed", instanceId: radiantUnit.instanceId, attack: 1, health: 1 },
        {
          type: "radiantSet",
          instanceId: "c5",
          defId: "core-005",
          zone: { z: "graveyard", player: "p1" },
        } as GameEvent,
      ]),
    );
    const [buffed, radiant] = cardLines();
    if (buffed === undefined || radiant === undefined) throw new Error("two card lines");
    fireEvent.pointerEnter(buffed, { pointerType: "mouse" });
    act(() => {
      vi.advanceTimersByTime(HOVER_DELAY_MS);
    });
    expect(screen.getByTestId(INSPECT_HOVER).querySelector(".cf")).toHaveAttribute("data-radiant-face", "true");
    fireEvent.pointerLeave(buffed, { pointerType: "mouse" });
    fireEvent.pointerEnter(radiant, { pointerType: "mouse" });
    act(() => {
      vi.advanceTimersByTime(HOVER_DELAY_MS);
    });
    expect(screen.getByTestId(INSPECT_HOVER)).toHaveTextContent(nameOf("core-005"));
    expect(screen.getByTestId(INSPECT_HOVER).querySelector(".cf")).toHaveAttribute("data-radiant-face", "true");
  });

  it("R1301 the log names a Chinese unit by its Chinese name", () => {
    const chinese = CHINESE["core-002"]?.name ?? "";
    const view = baseView({
      opponent: emptySide("p2", {
        units: [unit("p2", { instanceId: "u9", defId: "core-002", chinese: true }), unit("p2", { instanceId: "u8", defId: "core-002" }), null, null, null],
      }),
    });
    renderLog(
      withEvents(view, [
        // A translation gets no line of its own: the card's face says it.
        { type: "translated", instanceId: "u9" },
        { type: "damage", sourceId: null, targetId: "u9", amount: 2, combat: false },
        { type: "damage", sourceId: null, targetId: "u8", amount: 1, combat: false },
      ]),
    );
    const lines = cardLines();
    expect(lines.map((line) => line.textContent)).toEqual([`${chinese} took 2 damage`, `${nameOf("core-002")} took 1 damage`]);
    expect(chinese).not.toBe("");
    // The line opens the card as the board draws it: in Chinese.
    fireEvent.click(lines[0] ?? document.body);
    expect(screen.getByTestId(INSPECT_SHEET)).toHaveTextContent(chinese);
    expect(screen.getByTestId(INSPECT_SHEET)).not.toHaveTextContent(nameOf("core-002"));
  });
});

describe("R745 the log keeps the whole game, not only the view's window", () => {
  /** What the log says where a window shares no event with the one before (jackioh-shared writes it). */
  const GAP_TEXT = "Some events may be missing here";

  /** The engine's `VIEW_EVENT_LIMIT`: how many of the newest events a view carries (R168). */
  const WINDOW = 32;

  const lost = (n: number): GameEvent => ({ type: "healthLost", player: "p1", amount: n });
  const game = (count: number): GameEvent[] => Array.from({ length: count }, (_, i) => lost(i + 1));
  const windowOf = (events: readonly GameEvent[], end: number): GameEvent[] => events.slice(Math.max(0, end - WINDOW), end);
  const said = (n: number): string => `You lost ${String(n)} Health`;
  const saidRange = (from: number, to: number): string[] => Array.from({ length: to - from + 1 }, (_, i) => said(from + i));
  const lines = (): string[] => [...screen.getByTestId(testid.log).querySelectorAll(".log-line")].map((li) => li.textContent ?? "");

  it("R745 joins windows that slide past the view's last 32 events, in order, with no line shown twice", () => {
    const events = game(80);
    const { rerender } = render(<Log view={withEvents(baseView(), windowOf(events, 8))} />);
    for (let end = 16; end <= 80; end += 8) {
      rerender(<Log view={withEvents(baseView(), windowOf(events, end))} />);
    }
    expect(lines()).toEqual(saidRange(1, 80));
  });

  it("R745 keeps a line that has left the window under the card name it was shown with, and stores no instance id", () => {
    const lookup = lookupFromDefs(CATALOG);
    const name = CATALOG["core-002"]?.name ?? "core-002";
    const first: GameEvent = { type: "summoned", player: "p2", instanceId: "c46", defId: "core-002", row: "units", lane: 1 };
    const second: GameEvent = { type: "attackDeclared", attackerId: "c46", targetId: "hero-p1", forced: false };
    const filler = game(WINDOW);
    const views = [
      withEvents(baseView(), [first, second]),
      withEvents(baseView(), [first, second, ...filler.slice(0, WINDOW - 2)]),
      withEvents(baseView(), filler),
    ];
    const [one, two, three] = views;
    if (one === undefined || two === undefined || three === undefined) throw new Error("three views");
    const at = (view: PlayerView): ReactElement => (
      <CatalogContext.Provider value={lookup}>
        <Log view={view} />
      </CatalogContext.Provider>
    );
    const { rerender } = render(at(one));
    rerender(at(two));
    rerender(at(three));

    const log = screen.getByTestId(testid.log);
    const [entered, attacked] = [...log.querySelectorAll(".log-line")];
    expect(entered?.textContent).toBe(`${name} entered the opponent's lane 1`);
    expect(attacked?.textContent).toBe(`${name} attacked your hero`);
    expect(within(log).getAllByTestId(LOG_CARD_TESTID).map((line) => line.getAttribute("data-def-id"))).toEqual([
      "core-002",
      "core-002",
    ]);
    expect(log.innerHTML).not.toMatch(/\bc46\b/);

    const history = views.reduce((h, view) => advanceLogHistory(h, view, keptLineFor(view, lookup)), EMPTY_LOG_HISTORY);
    const seat = history.seats.p1;
    expect(seat?.kept.map((line) => line.text.full)).toEqual([`${name} entered the opponent's lane 1`, `${name} attacked your hero`]);
    expect(seat?.kept.map((line) => line.face?.defId)).toEqual(["core-002", "core-002"]);
    expect(JSON.stringify(seat?.kept)).not.toContain("c46");
    expect(JSON.stringify(seat?.window.map((entry) => entry.line))).not.toContain("c46");
  });

  it("R745 keeps one history per viewer, and a new game starts with an empty one", () => {
    const events = game(40);
    const p2View = baseView({
      viewer: "p2",
      active: "p2",
      you: emptySide("p2"),
      opponent: emptySide("p1", { hand: { count: 4 } }),
    });
    const { rerender } = render(<Log view={withEvents(baseView(), windowOf(events, 20))} />);
    expect(lines()).toEqual(saidRange(1, 20));

    rerender(<Log view={withEvents(p2View, [{ type: "healthLost", player: "p1", amount: 500 }])} />);
    expect(lines()).toEqual(["Opponent lost 500 Health"]);

    rerender(<Log view={withEvents(baseView(), windowOf(events, 40))} />);
    expect(lines()).toEqual(saidRange(1, 40));
    expect(lines().join("\n")).not.toContain("500");

    // A view with a result, then one without: the next game, with nothing of the last.
    rerender(<Log view={{ ...withEvents(baseView(), windowOf(events, 40)), result: { winner: "p1", reason: "concede" } }} />);
    rerender(<Log view={withEvents(baseView(), [lost(7)])} />);
    expect(lines()).toEqual([said(7)]);
  });

  it("R745 holds at most LOG_HISTORY_LIMIT lines, dropping the oldest first", () => {
    const total = LOG_HISTORY_LIMIT + 40;
    const events = game(total);
    let end = WINDOW;
    const { rerender } = render(<Log view={withEvents(baseView(), windowOf(events, end))} />);
    while (end < total) {
      end = Math.min(end + WINDOW - 1, total);
      rerender(<Log view={withEvents(baseView(), windowOf(events, end))} />);
    }
    const read = lines();
    expect(read).toHaveLength(LOG_HISTORY_LIMIT);
    expect(read[0]).toBe(said(total - LOG_HISTORY_LIMIT + 1));
    expect(read[read.length - 1]).toBe(said(total));
  });

  it("R745 draws a divider before each turn's first line but the log's first", () => {
    render(
      <Log
        view={withEvents(baseView(), [
          { type: "turnStarted", player: "p1", turn: 3 },
          lost(1),
          { type: "turnStarted", player: "p2", turn: 4 },
          lost(2),
        ])}
      />,
    );
    // #757: drawn only, kept from assistive tech: a list holds list items, and the line names the turn.
    const dividers = [...screen.getByTestId(testid.log).querySelectorAll(".log-divider")];
    expect(dividers).toHaveLength(1);
    expect(dividers[0]).toHaveAttribute("aria-hidden", "true");
    expect(dividers[0]?.nextElementSibling?.textContent).toBe("Turn 4: Opponent");
    expect(lines()).toEqual(["Turn 3: You", said(1), "Turn 4: Opponent", said(2)]);
  });

  it("writes (extra turn) on an extra turn's line", () => {
    render(
      <Log
        view={withEvents(baseView(), [
          { type: "turnStarted", player: "p1", turn: 3 },
          { type: "turnStarted", player: "p1", turn: 4, extra: true },
        ])}
      />,
    );
    expect(lines()).toEqual(["Turn 3: You", "Turn 4: You (extra turn)"]);
  });

  it("R745 says in one line where a view shares no event with the one before, and keeps what it had", () => {
    const events = game(80);
    const { rerender } = render(<Log view={withEvents(baseView(), windowOf(events, 32))} />);
    rerender(<Log view={withEvents(baseView(), windowOf(events, 80))} />);
    expect(lines()).toEqual([...saidRange(1, 32), GAP_TEXT, ...saidRange(49, 80)]);
    expect(screen.getByText(GAP_TEXT)).toHaveAttribute("data-event", "gap");
  });
});

describe("R1850003 a permanent held beneath a card", () => {
  const lookup = lookupFromDefs(CATALOG);
  const nameOf = (defId: string): string => CATALOG[defId]?.name ?? defId;

  it("R1850003 names the card that was taken and the card it is held beneath", () => {
    const view = fullBoardView();
    const holder = view.you.backrow[0];
    const taken = view.opponent.units[0];
    if (holder === null || holder === undefined || holder.faceDown || taken === null || taken === undefined) {
      throw new Error("the fixture has a face-up backrow card and an enemy unit");
    }
    render(
      <CatalogContext.Provider value={lookup}>
        <Log
          view={withEvents(view, [
            { type: "held", player: "p2", instanceId: taken.instanceId, defId: taken.defId, holderId: holder.instanceId },
          ])}
        />
      </CatalogContext.Provider>,
    );
    const [line] = [...screen.getByTestId(testid.log).querySelectorAll(".log-line")].map((li) => li.textContent ?? "");
    expect(line).toMatch(/is held beneath/);
    expect(line).toContain(nameOf(taken.defId));
    expect(line).toContain(nameOf(holder.defId));
  });
});

// #552 (MN09): the lines the Meditative play-through turned up, read as English. The lines about one
// card shown in Chinese name it in Chinese, whichever field the event names it by (R1301).
describe("#552 the log reads as English on the Meditative cards' events", () => {
  const lookup = lookupFromDefs(CATALOG);
  const nameOf = (defId: string): string => CATALOG[defId]?.name ?? defId;

  function lines(view: PlayerView): string[] {
    render(
      <CatalogContext.Provider value={lookup}>
        <Log view={view} />
      </CatalogContext.Provider>,
    );
    return [...screen.getByTestId(testid.log).querySelectorAll(".log-line")].map((li) => li.textContent ?? "");
  }

  it("R1320 a Nerf, a Buff and a changed number on a card the viewer may not read open with a capital", () => {
    expect(
      lines(
        withEvents(baseView(), [
          { type: "degraded", instanceId: "hidden", defId: "hidden", change: { kind: "none" } },
          { type: "upgraded", instanceId: "hidden", defId: "hidden", change: { kind: "none" } },
          { type: "numberChanged", instanceId: "hidden", defId: "hidden", key: "hidden", value: 0 },
          { type: "crumbled", instanceId: "hidden", defId: "hidden", owner: "p2", zone: "field" },
        ]),
      ),
    ).toEqual(["A card was nerfed", "A card was buffed", "A card changed", "A card crumbled"]);
  });

  it("R97 a hidden card turned into another hidden card says only that it was transformed, and a public one names both", () => {
    expect(
      lines(
        withEvents(baseView(), [
          { type: "transformed", instanceId: "hidden", fromDefId: "hidden", toDefId: "hidden", newInstanceId: "hidden" },
          { type: "transformed", instanceId: "c1", fromDefId: "meditative-037", toDefId: "core-005", newInstanceId: "c2" },
        ]),
      ),
    ).toEqual(["A hidden card was transformed", `${nameOf("meditative-037")} became ${nameOf("core-005")}`]);
  });

  it("a line that opens on the viewer's own seat opens with a capital: a lock, an unlock, a trap and the hero's health", () => {
    expect(
      lines(
        withEvents(baseView(), [
          { type: "locked", player: "p1", row: "units", lane: 2 },
          { type: "unlocked", player: "p1", row: "backrow", lane: 1 },
          { type: "trapFired", instanceId: "c1", defId: "core-005", controller: "p1", row: "backrow", lane: 1 },
          { type: "healthSet", player: "p1", health: 10, sourceId: null },
        ]),
      ),
    ).toEqual([
      "Your lane 2 was locked",
      "Your backrow lane 1 was unlocked",
      `Your Trap ${nameOf("core-005")} fired`,
      "Your hero's Health was set to 10",
    ]);
  });

  it("R2657001 a Field Trap firing again is logged as a trigger, not a trap firing, on either seat", () => {
    const first: GameEvent = { type: "trapFired", instanceId: "c1", defId: "core-018", controller: "p1", row: "backrow", lane: 1 };
    expect(
      lines(
        withEvents(baseView(), [
          first,
          { ...first, again: true } as GameEvent,
          { type: "trapFired", instanceId: "c9", defId: "classic-005", controller: "p2", row: "backrow", lane: 3, again: true },
        ]),
      ),
    ).toEqual([`Your Trap ${nameOf("core-018")} fired`, `Your ${nameOf("core-018")} triggered`, `The opponent's ${nameOf("classic-005")} triggered`]);
  });

  it("R2734000 an opponent's trap the view names is logged by its name", () => {
    expect(
      lines(
        withEvents(baseView(), [{ type: "trapFired", instanceId: "b41", defId: "core-041", controller: "p2", row: "backrow", lane: 2 }]),
      ),
    ).toEqual([`The opponent's Trap ${nameOf("core-041")} fired`]);
  });

  it("R880 a craft prompt reads as a card to craft", () => {
    expect(lines(withEvents(baseView(), [{ type: "promptOpened", player: "p2", choiceId: "ch1", kind: "craft" }]))).toEqual([
      "Opponent must choose a card to craft",
    ]);
  });

  it("the other seat's prompt says whose it is and not what it asks for, since its event names no kind", () => {
    expect(lines(withEvents(baseView(), [{ type: "promptOpened", player: "p2" }]))).toEqual(["Opponent must choose"]);
  });

  it("R1301 R1320 the lines about a unit shown in Chinese all name it in Chinese: its stat buff and its Buff", () => {
    const chinese = CHINESE["meditative-023"]?.name ?? "";
    const view = baseView({
      you: emptySide("p1", { units: [unit("p1", { instanceId: "u5", defId: "meditative-023", chinese: true }), null, null, null, null] }),
    });
    expect(chinese).not.toBe("");
    expect(
      lines(
        withEvents(view, [
          { type: "buffed", instanceId: "u5", attack: 2, health: 2 },
          { type: "upgraded", instanceId: "u5", defId: "meditative-023", change: { kind: "stats", attack: 1, health: 1 } },
          { type: "destroyed", instanceId: "u5", defId: "meditative-023", owner: "p1", controller: "p1", attack: 3, maxHealth: 5, killerId: null },
        ]),
      ),
    ).toEqual([`${chinese} gained +2/+2`, `${chinese} was buffed`, `${chinese} was destroyed`]);
  });
});

describe("the Starship's fuse line in the log", () => {
  const lookup = lookupFromDefs(CATALOG);
  const fused = (pieces: number): GameEvent => ({ type: "starshipFused", player: "p1", instanceId: "u1", pieceId: "u2", defId: "core-008", pieces });

  it("counts one piece as a piece and more as pieces", () => {
    /** The line the log keeps for an event of a window (the events a history is handed are the window's own). */
    const kept = (event: GameEvent): string | undefined => {
      const view = withEvents(baseView(), [event]);
      const [windowed] = view.events;
      return windowed === undefined ? undefined : keptLineFor(view, lookup)(windowed)?.text.full;
    };
    expect(kept(fused(1))).toMatch(/Dormant Starship \(1 piece\)$/);
    expect(kept(fused(3))).toMatch(/Dormant Starship \(3 pieces\)$/);
  });
});

describe("R3045000 a fused Dormant Starship is named for its hull in the log", () => {
  const hull = CATALOG["stinkyscape-t-dormant-starship"];
  const miner = CATALOG["stinkyscape-062"];
  const beam = CATALOG["stinkyscape-050"];
  const host = CATALOG["core-020"];
  if (hull === undefined || miner === undefined || beam === undefined || host === undefined) throw new Error("the catalog has the hull and its pieces");
  const once = docked([hull, miner], 1);
  const twice = docked([once, beam], 2);
  const equipped = fusedInto([beam, host], 3);
  // The view carries the definitions its cards name (R243), here the outer fusion alone.
  const lookup = lookupFromDefs({ ...CATALOG, [once.id]: once, [twice.id]: twice, [equipped.id]: equipped });
  const fusedEvent = (defId: string): GameEvent => ({ type: "fused", instanceIds: ["u1", "u2"], resultInstanceId: "u1", defId });
  /** The line the log keeps for a fusion into `fused`, the view carrying its definition. */
  const kept = (fused: typeof once) => {
    const view = baseView({ defs: { [fused.id]: fused }, events: [fusedEvent(fused.id)] });
    const [event] = view.events;
    return event === undefined ? null : keptLineFor(view, lookup)(event);
  };

  afterEach(() => {
    resetLocaleForTests();
  });

  it("R3045000 the fused line names the Dormant Starship and counts what went into it (R9157000)", () => {
    expect(kept(once)?.text.full).toBe("1 card fused into Dormant Starship");
    expect(kept(twice)?.text.full).toBe("1 card fused into Dormant Starship");
    // The face that line opens is the Starship's too.
    expect(kept(twice)?.face?.name).toBe("Dormant Starship");
  });

  it("R5050000 R9157000 a card something is fused into is named as itself; R9157001 cards fused together as the token they made", () => {
    expect(kept(equipped)?.text.full).toBe("1 card fused into Pointmaster");
    expect(kept(fusedDef([beam, host], 4))?.text.full).toBe("2 cards fused into Fused Unit");
  });

  it("R3045000 a reader of Chinese reads the hull's Chinese name", async () => {
    await setLocale("zh-CN");
    const name = CHINESE["stinkyscape-t-dormant-starship"]?.name ?? "";
    expect(name).not.toBe("");
    for (const fused of [once, twice]) expect(kept(fused)?.text.full).toContain(name);
  });
});

describe("#2252 a play names what it aimed at, and a hit off combat what dealt it", () => {
  const lookup = lookupFromDefs(CATALOG);
  const nameOf = (defId: string): string => CATALOG[defId]?.name ?? defId;
  const SPELL = "core-044";
  const PANTHER = "core-032";
  const VANILLA = "core-008";
  const P = nameOf(PANTHER);
  const V = nameOf(VANILLA);

  /** Your Panther `u1` and the opponent's Vanilla `e1`. */
  const board = (): PlayerView =>
    baseView({
      you: emptySide("p1", { units: [unit("p1", { instanceId: "u1", defId: PANTHER }), null, null, null, null] }),
      opponent: emptySide("p2", { units: [unit("p2", { instanceId: "e1", defId: VANILLA }), null, null, null, null] }),
    });
  const announce = (targets: string[], over: Partial<Extract<GameEvent, { type: "cardAnnounced" }>> = {}): GameEvent => ({
    type: "cardAnnounced",
    player: "p2",
    instanceId: "s1",
    defId: SPELL,
    cardType: "Spell",
    costPaid: 1,
    targets,
    ...over,
  });
  const play = (over: Partial<Extract<GameEvent, { type: "cardPlayed" }>> = {}): GameEvent => ({
    type: "cardPlayed",
    player: "p2",
    instanceId: "s1",
    defId: SPELL,
    costPaid: 1,
    ...over,
  });
  const hit = (over: Partial<Extract<GameEvent, { type: "damage" }>> = {}): GameEvent => ({
    type: "damage",
    sourceId: "s1",
    targetId: "u1",
    amount: 4,
    combat: false,
    ...over,
  });
  const absorbedHit = (over: Partial<Extract<GameEvent, { type: "damageAbsorbed" }>> = {}): GameEvent => ({
    type: "damageAbsorbed",
    sourceId: "e1",
    targetId: "u1",
    absorbed: 3,
    combat: false,
    ...over,
  });
  const AIMED = `Opponent played ${nameOf(SPELL)} for 1, aiming at ${P}`;
  const DEALT = `${nameOf(SPELL)} dealt 4 damage to ${P}`;

  function lines(view: PlayerView): string[] {
    cleanup();
    render(
      <CatalogContext.Provider value={lookup}>
        <Log view={view} />
      </CatalogContext.Provider>,
    );
    return [...screen.getByTestId(testid.log).querySelectorAll(".log-line")].map((li) => li.textContent ?? "");
  }

  it("a spell played at an enemy unit logs one play line naming it, and its hit names the spell", () => {
    expect(lines(withEvents(board(), [announce(["u1"]), play(), hit()]))).toEqual([AIMED, DEALT]);
    expect([...screen.getAllByTestId(LOG_CARD_TESTID)].map((button) => button.getAttribute("data-def-id"))).toEqual([SPELL, PANTHER]);
  });

  it("names each target the viewer may read, a hero among them, joined as the reader's list", () => {
    expect(
      lines(
        withEvents(board(), [
          announce(["e1", "hero-p2", "hidden"], { player: "p1", instanceId: "s2" }),
          play({ player: "p1", instanceId: "s2" }),
        ]),
      ),
    ).toEqual([`You played ${nameOf(SPELL)} for 1, aiming at ${V}; the opponent's hero`]);
  });

  it("R97 a face-down set, a play with no targets, and targets the view hid log as they did", () => {
    expect(
      lines(
        withEvents(board(), [
          announce(["hidden"], { instanceId: "hidden", defId: "hidden", cardType: "Trap", costPaid: 2, row: "backrow", lane: 3, faceDown: true }),
          play({ instanceId: "hidden", defId: "hidden", costPaid: 2 }),
          // The same id on both on purpose: `faceDown` alone has to stop the pairing.
          announce(["e1"], { player: "p1", instanceId: "t1", defId: "core-041", cardType: "Trap", row: "backrow", lane: 1, faceDown: true }),
          play({ player: "p1", instanceId: "t1", defId: "core-041" }),
          announce([], { instanceId: "s3" }),
          play({ instanceId: "s3" }),
          announce(["hidden"], { instanceId: "s4" }),
          play({ instanceId: "s4" }),
          announce(["c99"], { instanceId: "s5" }),
          play({ instanceId: "s5" }),
        ]),
      ),
    ).toEqual([
      "Opponent played a hidden card for 2",
      `You played ${nameOf("core-041")} for 1`,
      `Opponent played ${nameOf(SPELL)} for 1`,
      `Opponent played ${nameOf(SPELL)} for 1`,
      `Opponent played ${nameOf(SPELL)} for 1`,
    ]);
  });

  it("R97 a hit names its source off combat only, and only where the view names it", () => {
    expect(
      lines(
        withEvents(board(), [
          hit({ sourceId: "e1", amount: 3, combat: true }),
          hit({ sourceId: "hidden", amount: 2 }),
          hit({ sourceId: null, targetId: "hero-p1", amount: 3 }),
          hit({ sourceId: "c99", amount: 1 }),
          hit({ sourceId: "e1", amount: 1, absorbed: 2 }),
          hit({ sourceId: "hero-p2", targetId: "hero-p1", amount: 2 }),
          absorbedHit(),
          absorbedHit({ combat: true }),
          absorbedHit({ sourceId: "hidden" }),
        ]),
      ),
    ).toEqual([
      `${P} took 3 damage in combat`,
      `${P} took 2 damage`,
      "Your hero took 3 damage",
      `${P} took 1 damage`,
      `${V} dealt 1 damage to ${P}, 2 absorbed by Armor`,
      "The opponent's hero dealt 2 damage to your hero",
      `${P}'s Armor absorbed 3 damage from ${V}`,
      `${P}'s Armor absorbed 3 damage in combat`,
      `${P}'s Armor absorbed 3 damage`,
    ]);
  });

  it("R745 keeps a play's aim once it leaves the window, pairs each play with its own announce, and reads as before when its announce is out of reach", () => {
    const filler: GameEvent[] = Array.from({ length: 32 }, (_, i) => ({ type: "healthLost", player: "p1", amount: i + 1 }));
    const turn = [announce(["u1"]), play(), hit()];
    const views = [withEvents(board(), turn), withEvents(board(), [...turn, ...filler.slice(0, 29)]), withEvents(board(), filler)];
    const history = views.reduce((kept, view) => advanceLogHistory(kept, view, keptLineFor(view, lookup)), EMPTY_LOG_HISTORY);
    expect(history.seats.p1?.kept.map((line) => line.text.full)).toEqual([AIMED, DEALT]);

    // Each play pairs with its own announce, by the event itself.
    expect(lines(withEvents(board(), [announce(["u1"]), play(), announce(["hero-p1"]), { ...play() }]))).toEqual([
      AIMED,
      `Opponent played ${nameOf(SPELL)} for 1, aiming at your hero`,
    ]);

    expect(lines(withEvents(board(), [play(), hit()]))).toEqual([`Opponent played ${nameOf(SPELL)} for 1`, DEALT]);
  });
});

describe("#4140 the log speaks its newest line to screen readers", () => {
  const lost = (n: number): GameEvent => ({ type: "healthLost", player: "p1", amount: n });
  const said = (n: number): string => `You lost ${String(n)} Health`;
  const announcer = (): HTMLElement => screen.getByTestId(testid.logLive);

  it("#4140 a mount with history says nothing", () => {
    render(<Log view={withEvents(baseView(), [lost(1), lost(2)])} />);
    const live = announcer();
    expect(live).toHaveAttribute("aria-live", "polite");
    expect(live).toHaveAttribute("aria-atomic", "true");
    expect(live.textContent).toBe("");
  });

  it("#4140 a new line is announced once when it lands", () => {
    const first = [lost(1)];
    const { rerender } = render(<Log view={withEvents(baseView(), first)} />);
    expect(announcer().textContent).toBe("");
    const both = withEvents(baseView(), [...first, lost(2)]);
    rerender(<Log view={both} />);
    expect(announcer().textContent).toBe(said(2));
    rerender(<Log view={both} />);
    expect(announcer().textContent).toBe(said(2));
  });

  it("#4174 repeated words still announce each arrival", () => {
    const { rerender } = render(<Log view={withEvents(baseView(), [lost(1)])} />);
    expect(announcer().textContent).toBe("");
    const primed = announcer().firstElementChild;
    rerender(<Log view={withEvents(baseView(), [lost(1), lost(1)])} />);
    expect(announcer().textContent).toBe(said(1));
    const first = announcer().firstElementChild;
    expect(first).not.toBeNull();
    expect(first).not.toBe(primed);
    rerender(<Log view={withEvents(baseView(), [lost(1), lost(1), lost(1)])} />);
    expect(announcer().textContent).toBe(said(1));
    const second = announcer().firstElementChild;
    expect(second).not.toBeNull();
    expect(second).not.toBe(first);
  });

  it("#4140 revealing the phone log and re-rendering announces nothing extra", () => {
    const view = withEvents(baseView(), [lost(1), lost(2)]);
    const { rerender } = render(<Log view={view} />);
    expect(announcer().textContent).toBe("");
    rerender(<Log view={view} revealed />);
    expect(announcer().textContent).toBe("");
    rerender(<Log view={withEvents(baseView(), [lost(1), lost(2)])} />);
    expect(announcer().textContent).toBe("");
  });

  it("#4140 a redacted arrival announces its shown redacted words", () => {
    const trap: GameEvent = { type: "trapFired", instanceId: "hidden", defId: "hidden", controller: "p2", row: "backrow", lane: 2 };
    const { rerender } = render(<Log view={withEvents(baseView(), [])} />);
    expect(announcer().textContent).toBe("");
    rerender(<Log view={withEvents(baseView(), [trap])} />);
    expect(announcer().textContent).toBe("The opponent's face-down Trap fired");
    expect(announcer().textContent).not.toMatch(/hidden|core-\d+|\bc\d+\b/);
  });

  it("#4140 a new turn announces the turn's own line", () => {
    const third: GameEvent = { type: "turnStarted", player: "p1", turn: 3 };
    const { rerender } = render(<Log view={withEvents(baseView(), [third])} />);
    expect(announcer().textContent).toBe("");
    rerender(<Log view={withEvents(baseView(), [third, { type: "turnStarted", player: "p2", turn: 4 }])} />);
    expect(announcer().textContent).toBe("Turn 4: Opponent");
  });
});

// WCAG 2.5.8: with a mouse each card-naming log line is a 24 px target, while the log
// still reads as the same dense list; on a touch screen each line keeps its 44 px row.
// jsdom cannot measure pixels, so these hold the stylesheet text, not a layout.
describe("the log's card-name target size", () => {
  const css = readSheet("src/game/inspectable.css");

  it("with anything but a finger each card-naming log line is a 24px target while the list stays inline", () => {
    // "Not coarse", so a pointer-less headless browser (the e2e axe run) gets the target too.
    expect(css).toMatch(
      /@media not all and \(pointer: coarse\)\s*\{\s*\.log \.log-card\s*\{[^}]*display: inline-block;[^}]*min-height: 24px;[^}]*\}\s*\}/,
    );
    // The dense-list look for the fallback: the base rule still reads as the line it is.
    expect(css).toMatch(/\.log \.log-card\s*\{[^}]*display: inline;/);
  });

  it("on a touch screen each log line keeps its 44px row", () => {
    expect(css).toMatch(
      /@media \(pointer: coarse\)\s*\{\s*\.log \.log-card\s*\{\s*display: flex;\s*align-items: center;\s*width: 100%;\s*min-height: 44px;\s*\}\s*\}/,
    );
  });
});

// #4614: a windowed log mounts only the rows near the viewport, holding the rest's place
// with spacers. The layout is the viewport this file hands the hook's reads; the rows keep
// their estimate tall, as jsdom lays none out.
describe("#4614 a windowed log mounts only the rows near the viewport", () => {
  const lookup = lookupFromDefs(CATALOG);
  const nameOf = (defId: string): string => CATALOG[defId]?.name ?? defId;

  const lost = (n: number): GameEvent => ({ type: "healthLost", player: "p1", amount: n });
  const said = (n: number): string => `You lost ${String(n)} Health`;
  /** The engine's `VIEW_EVENT_LIMIT`: how many of the newest events a view carries (R168). */
  const WINDOW = 32;
  const game = (count: number): GameEvent[] => Array.from({ length: count }, (_, i) => lost(i + 1));
  const windowOf = (events: readonly GameEvent[], end: number): GameEvent[] => events.slice(Math.max(0, end - WINDOW), end);
  const log = (): HTMLElement => screen.getByTestId(testid.log);
  const mounted = (): Element[] => [...log().querySelectorAll(".log-line")];

  /** A log of `total` kept lines, joined window by window as a long match joins them. */
  function renderHistory(total: number): void {
    const events = game(total);
    let end = WINDOW;
    const first = render(<Log view={withEvents(baseView(), windowOf(events, end))} />);
    while (end < total) {
      end = Math.min(end + WINDOW - 1, total);
      first.rerender(<Log view={withEvents(baseView(), windowOf(events, end))} />);
    }
  }

  beforeEach(() => {
    layout.viewport = { scrollTop: 0, clientHeight: 400 };
  });

  afterEach(() => {
    layout.viewport = null;
  });

  it("windows about 1000 lines to a bounded row count, tenfold lines mounting no more", () => {
    renderHistory(100);
    const hundred = mounted().length;
    expect(hundred).toBeLessThanOrEqual(60);
    expect(log()).toHaveClass("log--virtual");
    // The window sits at the top: no head spacer, and the first line numbers itself.
    expect(log().querySelector(".log-spacer")).not.toBeNull();
    expect(log().firstElementChild).toHaveClass("log-line");
    expect(mounted()[0]?.getAttribute("value")).toBeNull();

    cleanup();
    renderHistory(1000);
    const thousand = mounted().length;
    expect(thousand).toBeLessThanOrEqual(60);
    expect(thousand).toBe(hundred);
  });

  it("a new arrival keeps the newest line in view", () => {
    const events = game(41);
    const { rerender } = render(<Log view={withEvents(baseView(), windowOf(events, 40))} />);
    const list = log();
    Object.defineProperty(list, "scrollHeight", { value: 5000, configurable: true });
    rerender(<Log view={withEvents(baseView(), windowOf(events, 41))} />);
    expect(list.scrollTop).toBe(list.scrollHeight);
  });

  /** The list's laid-out heights, which jsdom leaves at zero. */
  function sized(list: HTMLElement, scrollHeight: number, clientHeight: number): void {
    Object.defineProperty(list, "scrollHeight", { value: scrollHeight, configurable: true });
    Object.defineProperty(list, "clientHeight", { value: clientHeight, configurable: true });
  }

  /** The reader scrolls the list to `top`. */
  function scrolledTo(list: HTMLElement, top: number): void {
    list.scrollTop = top;
    fireEvent.scroll(list);
  }

  it("#5491 an arrival leaves a log its reader scrolled up where it is", () => {
    const events = game(41);
    const { rerender } = render(<Log view={withEvents(baseView(), windowOf(events, 40))} />);
    const list = log();
    sized(list, 5000, 400);
    scrolledTo(list, 0);
    rerender(<Log view={withEvents(baseView(), windowOf(events, 41))} />);
    expect(list.scrollTop).toBe(0);
  });

  it("#5491 a reader back at the end follows arrivals again", () => {
    const events = game(41);
    const { rerender } = render(<Log view={withEvents(baseView(), windowOf(events, 40))} />);
    const list = log();
    sized(list, 5000, 400);
    scrolledTo(list, 0);
    scrolledTo(list, 4600);
    rerender(<Log view={withEvents(baseView(), windowOf(events, 41))} />);
    expect(list.scrollTop).toBe(5000);
  });

  it("#5491 opening the phone log scrolls a scrolled-up log to its newest line", () => {
    const view = withEvents(baseView(), windowOf(game(40), 40));
    const { rerender } = render(<Log view={view} />);
    const list = log();
    sized(list, 5000, 400);
    scrolledTo(list, 0);
    rerender(<Log view={view} revealed />);
    expect(list.scrollTop).toBe(5000);
  });

  it("#5491 a log that fitted its box follows the arrival that overflows it", () => {
    const events = game(40);
    const { rerender } = render(<Log view={withEvents(baseView(), windowOf(events, 40))} />);
    const list = log();
    sized(list, 5000, 400);
    scrolledTo(list, 0);
    // A new game's short log fits its box: nothing to scroll, so the scrolled-up reader stays at the top.
    sized(list, 300, 400);
    rerender(<Log view={withEvents(baseView(), game(3))} />);
    expect(list.scrollTop).toBe(0);
    // The arrival that overflows the box shows its newest line.
    sized(list, 5000, 400);
    rerender(<Log view={withEvents(baseView(), game(4))} />);
    expect(list.scrollTop).toBe(5000);
  });

  it("#5491 a new reader (the hotseat's hand-over) starts at the newest line", () => {
    const events = game(40);
    const { rerender } = render(<Log view={withEvents(baseView(), windowOf(events, 40))} />);
    const list = log();
    sized(list, 5000, 400);
    scrolledTo(list, 0);
    rerender(
      <Log
        view={withEvents(
          baseView({ viewer: "p2", you: emptySide("p2"), opponent: emptySide("p1", { hand: { count: 4 } }) }),
          windowOf(events, 40),
        )}
      />,
    );
    expect(list.scrollTop).toBe(5000);
  });

  it("unmounted lines render nothing, near or far", () => {
    renderHistory(1000);
    expect(mounted().length).toBeLessThanOrEqual(60);
    expect(log().innerHTML).toContain(said(1));
    expect(log().innerHTML).not.toContain(said(1000));
  });

  it("draws dividers before each turn's first line but the log's first, wherever the window sits", () => {
    const mixed = (count: number): GameEvent[] =>
      Array.from({ length: count }, (_, i) =>
        i % 20 === 0
          ? ({ type: "turnStarted", player: i % 40 === 0 ? "p1" : "p2", turn: i / 20 + 1 } as GameEvent)
          : lost(i + 1),
      );
    const events = mixed(200);
    let end = WINDOW;
    const first = render(<Log view={withEvents(baseView(), windowOf(events, end))} />);
    while (end < 200) {
      end = Math.min(end + WINDOW - 1, 200);
      first.rerender(<Log view={withEvents(baseView(), windowOf(events, end))} />);
    }
    // The window sits at the top: the log's first line is a turn with no divider before it.
    expect(log().firstElementChild).toHaveClass("log-line");
    expect(log().firstElementChild?.textContent).toBe("Turn 1: You");

    // Scrolled down, the first mounted row numbers its whole-log place, and each mounted
    // turn past the log's first keeps its divider.
    layout.viewport = { scrollTop: 1200, clientHeight: 400 };
    fireEvent.scroll(log());
    const rows = mounted();
    expect(rows.length).toBeGreaterThan(0);
    expect(rows.length).toBeLessThan(200);
    expect(rows[0]?.getAttribute("value")).toBe("41");
    const dividers = [...log().querySelectorAll(".log-divider")];
    expect(dividers.length).toBe(2);
    for (const divider of dividers) {
      expect(divider).toHaveAttribute("aria-hidden", "true");
      expect(divider.nextElementSibling?.textContent).toMatch(/^Turn \d+/);
    }
  });

  it("a card line still opens its inspect sheet", () => {
    const PLAY: GameEvent = { type: "cardPlayed", player: "p2", instanceId: "c7", defId: "core-032", costPaid: 2 };
    const events = [...game(100), PLAY];
    let end = WINDOW;
    const first = render(
      <CatalogContext.Provider value={lookup}>
        <Log view={withEvents(baseView(), windowOf(events, end))} />
      </CatalogContext.Provider>,
    );
    while (end < events.length) {
      end = Math.min(end + WINDOW - 1, events.length);
      first.rerender(
        <CatalogContext.Provider value={lookup}>
          <Log view={withEvents(baseView(), windowOf(events, end))} />
        </CatalogContext.Provider>,
      );
    }
    // The card's line is the newest: scroll the window to the log's end.
    layout.viewport = { scrollTop: 100_000, clientHeight: 400 };
    fireEvent.scroll(log());
    const line = within(log()).getByTestId(LOG_CARD_TESTID);
    expect(line).toHaveTextContent(`Opponent played ${nameOf("core-032")} for 2`);
    line.focus();
    fireEvent.click(line);
    expect(screen.getByTestId(INSPECT_SHEET)).toHaveTextContent(nameOf("core-032"));
  });

  it("the live region still speaks only the newest line, even where it is unmounted", () => {
    const events = game(101);
    const { rerender } = render(<Log view={withEvents(baseView(), windowOf(events, 100))} />);
    expect(screen.getByTestId(testid.logLive).textContent).toBe("");
    rerender(<Log view={withEvents(baseView(), windowOf(events, 101))} />);
    expect(screen.getByTestId(testid.logLive).textContent).toBe(said(101));
    // The window never left the top: the newest line spoke without mounting.
    expect(log().innerHTML).not.toContain(said(101));
  });
});
