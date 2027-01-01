// M5-T2 acceptance: one test per `PromptKind` (all ten), each asserting the exact action. R81 splits
// them in two: `discover`, `target`, `mode`, `mulligan` and `hand` answer a `PendingChoice` that has
// paused resolution, so they submit an `answer` (or, for the mulligan, §10.2's `mulligan` action);
// `zone`, `tribute`, `direction`, `x` and `embiggen` are the card's own play choices, driven by the
// in-flight `Interaction` with `view.pending` null, and submit a `play`.

import { CATALOG } from "@jackioh/cards";
import { KY_COMPETITION_SECONDS, MAX_MANA } from "@jackioh/engine/config";
import type { ActionBody, CraftRecipe, PendingOption, PendingView, PlayerView } from "@jackioh/shared";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { CHINESE } from "../cards/chinese.ts";
import { resetLocaleForTests, setLocaleForTests } from "../i18n/i18n.ts";
import { minuteSecondText } from "./countWords.ts";
import { formatClock } from "./Clock.tsx";
import Prompt, { PromptModal } from "./Prompt.tsx";
import { IDLE, type Interaction } from "./actions.ts";
import { DISCOVER_OPTION_LIMIT, X_CARD_LIMIT, testid } from "./contract.ts";
import { withCatalog } from "../test/board.tsx";
import { baseView, card, emptySide, faceDownBackrow, pendingFor, unit, waitingPending } from "../test/fixtures.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { closeSequence } from "./sequenceClock.ts";

afterEach(cleanup);

function viewWith(over: Partial<PlayerView> = {}): PlayerView {
  return baseView({
    you: emptySide("p1", {
      hand: [card({ instanceId: "h1", defId: "core-002" }), card({ instanceId: "h2", defId: "core-019" })],
      units: [unit("p1", { instanceId: "u1" }), unit("p1", { instanceId: "u2" }), null, null, null],
    }),
    opponent: emptySide("p2", {
      hand: { count: 3 },
      units: [unit("p2", { instanceId: "e1" }), null, null, null, null],
    }),
    ...over,
  });
}

function playing(candidates: ActionBody[], instanceId = "h1"): Interaction {
  return { stage: "playing", instanceId, candidates, picked: {} };
}

function optionTestids(): string[] {
  return [...document.querySelectorAll("[data-testid^='prompt-option-']")].map(
    (node) => node.getAttribute("data-testid") ?? "",
  );
}

function kindOfModal(): string | null {
  return screen.getByTestId("prompt-modal").getAttribute("data-prompt-kind");
}

// The five prompt-driven kinds: an open `PendingChoice`, answered with `answer` / `mulligan`.

describe("prompt-driven pickers answer the open PendingChoice (§10.6)", () => {
  it("discover shows exactly three options as cards and answers with the chosen def", () => {
    const onAction = vi.fn();
    const view = viewWith({
      pending: pendingFor("discover", [
        { key: "mode:core-043", label: "Flood", defId: "core-043" },
        { key: "mode:core-055", label: "Archivist", defId: "core-055" },
        { key: "mode:core-066", label: "Lava Golem", defId: "core-066" },
      ]),
    });

    render(<Prompt view={view} onAction={onAction} />);

    expect(kindOfModal()).toBe("discover");
    expect(optionTestids()).toHaveLength(3);

    fireEvent.click(screen.getByTestId("prompt-option-mode:core-055"));

    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith({
      type: "answer",
      choiceId: "ch1",
      selection: [{ pick: "mode", option: "core-055" }],
    });
  });

  it("target lists its options and also marks the board", () => {
    const onAction = vi.fn();
    const view = viewWith({
      pending: pendingFor("target", [
        { key: "instance:e1", label: "Enemy unit", instanceId: "e1" },
        { key: "hero:p2", label: "Enemy hero", player: "p2" },
      ]),
    });

    render(<Prompt view={view} legal={[]} onAction={onAction} />);

    expect(kindOfModal()).toBe("target");
    const blessed = screen.getByTestId("prompt-modal").getAttribute("data-board-testids") ?? "";
    expect(blessed.split(" ")).toContain("card-e1");
    expect(blessed.split(" ")).toContain("hero-opponent");

    fireEvent.click(screen.getByTestId("prompt-option-instance:e1"));

    expect(onAction).toHaveBeenCalledWith({
      type: "answer",
      choiceId: "ch1",
      selection: [{ pick: "instance", instanceId: "e1" }],
    });
  });

  it("a short mode menu is a Discover pop-up and answers with the option string", () => {
    const onAction = vi.fn();
    const view = viewWith({
      pending: pendingFor("mode", [
        { key: "mode:Deal 3 damage", label: "Deal 3 damage" },
        { key: "mode:Draw a card", label: "Draw a card" },
      ]),
    });

    render(<Prompt view={view} onAction={onAction} />);

    expect(kindOfModal()).toBe("discover");

    fireEvent.click(screen.getByTestId("prompt-option-mode:Draw a card"));

    expect(onAction).toHaveBeenCalledWith({
      type: "answer",
      choiceId: "ch1",
      selection: [{ pick: "mode", option: "Draw a card" }],
    });
  });

  it("mulligan toggles per card and confirms with its own action type (§10.2)", () => {
    const onAction = vi.fn();
    const view = viewWith({
      pending: pendingFor(
        "mulligan",
        [
          { key: "h1", label: "One", instanceId: "h1" },
          { key: "h2", label: "Two", instanceId: "h2" },
        ],
        { min: 0, max: 2, prompt: "Keep which cards?" },
      ),
    });

    render(<Prompt view={view} onAction={onAction} />);

    expect(kindOfModal()).toBe("mulligan");

    // Every card opens kept (R9 names the cards kept), so a toggle marks one to go back. A toggle
    // alone sends nothing: the mulligan always waits for the confirm.
    fireEvent.click(screen.getByTestId("prompt-option-h2"));
    expect(onAction).not.toHaveBeenCalled();

    fireEvent.click(screen.getByTestId("prompt-submit"));

    expect(onAction).toHaveBeenCalledWith({ type: "mulligan", keep: ["h1"] });
  });

  it("hand shows the viewer's cards and answers with the instance", () => {
    const onAction = vi.fn();
    const view = viewWith({
      pending: pendingFor("hand", [
        { key: "instance:h1", label: "One", instanceId: "h1" },
        { key: "instance:h2", label: "Two", instanceId: "h2" },
      ]),
    });

    render(<Prompt view={view} onAction={onAction} />);

    expect(kindOfModal()).toBe("hand");

    fireEvent.click(screen.getByTestId("prompt-option-instance:h2"));

    expect(onAction).toHaveBeenCalledWith({
      type: "answer",
      choiceId: "ch1",
      selection: [{ pick: "instance", instanceId: "h2" }],
    });
  });
});

// The five R81 kinds: no prompt is open, and each submits a `play`.

describe("R81 inline pickers submit a play with no PendingChoice at all", () => {
  it("R3864000 zone opens no grid: the hint and Cancel, and the board answers (PromptBoardZone.test.tsx)", () => {
    const view = viewWith();
    const interaction = playing([
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 3 } },
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 5 } },
    ]);

    render(
      <Prompt
        view={view}
        interaction={interaction}
        legal={interaction.stage === "playing" ? interaction.candidates : []}
        onAction={vi.fn()}
        onInteraction={vi.fn()}
      />,
    );

    expect(view.pending).toBeNull();
    expect(kindOfModal()).toBe("zone");
    expect(optionTestids()).toEqual([]);
    expect(document.querySelector(".prompt-zones")).toBeNull();
  });

  it("tribute is a multi-select gated by min and max", () => {
    const onAction = vi.fn();
    const view = viewWith();
    const interaction = playing([
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 }, tributes: ["u1", "u2"] },
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 }, tributes: ["u1", "e1"] },
    ]);

    render(<Prompt view={view} interaction={interaction} onAction={onAction} />);

    expect(kindOfModal()).toBe("tribute");

    const confirm = screen.getByTestId("prompt-submit");
    expect(confirm).toHaveAttribute("aria-disabled", "true");

    fireEvent.click(screen.getByTestId("prompt-option-u1"));
    expect(confirm).toHaveAttribute("aria-disabled", "true");
    fireEvent.click(confirm);
    expect(onAction).not.toHaveBeenCalled();

    fireEvent.click(screen.getByTestId("prompt-option-u2"));
    expect(confirm).toHaveAttribute("aria-disabled", "false");

    fireEvent.click(confirm);

    expect(onAction).toHaveBeenCalledWith({
      type: "play",
      instanceId: "h1",
      zone: { row: "units", lane: 1 },
      tributes: ["u1", "u2"],
    });
  });

  it("out-of-range Confirm surfaces the count words and sends nothing", () => {
    const onAction = vi.fn();
    const view = viewWith();
    const interaction = playing([
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 }, tributes: ["u1", "u2"] },
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 }, tributes: ["u1", "e1"] },
    ]);

    const { rerender } = render(<Prompt view={view} interaction={interaction} onAction={onAction} />);

    const count = document.querySelector(".prompt-count");
    expect(count).not.toBeNull();
    const words = count?.textContent ?? "";
    const confirm = screen.getByTestId("prompt-submit");
    expect(confirm).toHaveAttribute("aria-disabled", "true");
    expect(confirm.getAttribute("title")).toBe(words);
    expect(confirm.getAttribute("aria-describedby")).toBe(count?.id);
    expect(screen.queryByTestId("prompt-count-tap")).toBeNull();
    fireEvent.click(confirm);
    expect(onAction).not.toHaveBeenCalled();
    const tap = screen.getByTestId("prompt-count-tap");
    expect(tap).toHaveAttribute("role", "status");
    expect(tap).toHaveTextContent(words);

    fireEvent.click(screen.getByTestId("prompt-option-u1"));
    expect(screen.queryByTestId("prompt-count-tap")).toBeNull();

    // Out of range again (one of two picked): the tap shows the fresh count words and sends nothing ...
    const oneWord = document.querySelector(".prompt-count")?.textContent ?? "";
    expect(oneWord).not.toBe(words);
    fireEvent.click(confirm);
    expect(screen.getByTestId("prompt-count-tap")).toHaveTextContent(oneWord);
    expect(onAction).not.toHaveBeenCalled();
    // ... and a new view drops it too.
    rerender(<Prompt view={viewWith()} interaction={interaction} onAction={onAction} />);
    expect(screen.queryByTestId("prompt-count-tap")).toBeNull();

    // Back in range (u1 is still picked): an in-range tap sends exactly as before.
    fireEvent.click(screen.getByTestId("prompt-option-u2"));
    const submit = screen.getByTestId("prompt-submit");
    expect(submit).toHaveAttribute("aria-disabled", "false");
    expect(submit.getAttribute("title")).toBeNull();
    expect(submit.getAttribute("aria-describedby")).toBeNull();
    fireEvent.click(submit);
    expect(onAction).toHaveBeenCalledWith({
      type: "play",
      instanceId: "h1",
      zone: { row: "units", lane: 1 },
      tributes: ["u1", "u2"],
    });
  });

  it("direction is two arrows and builds the play's modes", () => {
    const onAction = vi.fn();
    const view = viewWith();
    const interaction = playing([
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 2 }, modes: ["left"] },
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 2 }, modes: ["right"] },
    ]);

    render(<Prompt view={view} interaction={interaction} onAction={onAction} />);

    expect(kindOfModal()).toBe("direction");
    expect(screen.getByTestId("direction-left")).toBeInTheDocument();
    expect(screen.getByTestId("direction-right")).toBeInTheDocument();

    fireEvent.click(screen.getByTestId("direction-left"));

    expect(onAction).toHaveBeenCalledWith({
      type: "play",
      instanceId: "h1",
      zone: { row: "units", lane: 2 },
      modes: ["left"],
    });
  });

  it("a Choose one names the card asking in its dialog's name and says what each option does, answering with the card's own option string", () => {
    const onAction = vi.fn();
    const view = viewWith({
      you: emptySide("p1", { hand: [card({ instanceId: "h3", defId: "core-087" })] }),
    });
    const interaction = playing(
      ["health", "board", "library"].map((mode): ActionBody => ({ type: "play", instanceId: "h3", modes: [mode] })),
      "h3",
    );

    render(<Prompt view={view} interaction={interaction} onAction={onAction} />);

    expect(kindOfModal()).toBe("discover");
    expect(document.querySelector(".prompt-title")).toBeNull();
    expect(screen.getByTestId("prompt-modal").getAttribute("aria-label")).toMatch(/: Choose one$/);
    const board = screen.getByTestId("prompt-option-board");
    expect(board).toHaveTextContent("Swap boards");
    expect(board).toHaveTextContent("Every zone changes sides");
    expect(screen.getByTestId("prompt-option-health")).toHaveTextContent("Swap hero Health");
    expect(screen.getByTestId("prompt-option-library")).toHaveTextContent("Swap decks");
    for (const raw of ["health", "board", "library"]) {
      expect(screen.getByTestId(`prompt-option-${raw}`).textContent).not.toBe(raw);
    }

    fireEvent.click(board);
    expect(onAction).toHaveBeenCalledWith({ type: "play", instanceId: "h3", modes: ["board"] });
  });

  it("#8460 a Heroic play's choice cards say what each option does, under its name", () => {
    // Lyra (VG #106) before Mighty: the four options the play offers, of the five her script declares.
    const options = ["arcanePassage", "principalArcanum", "imperialSigil", "brightBulwark"];
    const view = viewWith({ you: emptySide("p1", { hand: [card({ instanceId: "h106", defId: "vainglorious-106" })] }) });
    const interaction = playing(
      options.map((mode): ActionBody => ({ type: "play", instanceId: "h106", modes: [mode] })),
      "h106",
    );

    render(withCatalog(<Prompt view={view} interaction={interaction} onAction={vi.fn()} />));

    expect(kindOfModal()).toBe("discover");
    const words: Record<string, readonly [string, string]> = {
      arcanePassage: ["Arcane Passage", "Move this to any zone."],
      principalArcanum: ["Principal Arcanum", "Gain Windfury and “When this attacks, Freeze its target.”"],
      imperialSigil: ["Imperial Sigil", "For 3 turns, at the end of each turn, deal 4 damage to the enemies in a lane and heal your Units there 4."],
      brightBulwark: ["Bright Bulwark", "For 3 turns, the Units in the 8 zones around this are Vanilla."],
    };
    for (const option of options) {
      const choice = screen.getByTestId(`prompt-option-${option}`);
      const [label, detail] = words[option] ?? ["", ""];
      expect(choice.querySelector(".choice-card-name")?.textContent).toBe(label);
      expect(choice.querySelector(".choice-card-text")?.textContent).toBe(detail);
    }
  });

  it("#24 Efficiency Dividend's choices read printed and live params from the card (§8 #24)", () => {
    const def = CATALOG["core-024"];
    const damage = def?.params?.find((param) => param.key === "damage");
    const heal = def?.params?.find((param) => param.key === "heal");
    if (def === undefined || damage === undefined || heal === undefined || heal.step === undefined) {
      throw new Error("core-024 must declare damage and a stepped heal param");
    }

    const modes = ["damage", "heal", "mana"];
    const pickerFor = (radiant: boolean, params?: Record<string, number>): void => {
      const view = viewWith({
        you: emptySide("p1", {
          hand: [card({ instanceId: "h24", defId: "core-024", radiant, ...(params === undefined ? {} : { params }) })],
        }),
      });
      const interaction = playing(
        modes.map((mode): ActionBody => ({ type: "play", instanceId: "h24", x: 2, modes: [mode] })),
        "h24",
      );
      render(withCatalog(<Prompt view={view} interaction={interaction} onAction={vi.fn()} />));
    };
    const expectOption = (option: string, label: string, detail: string): void => {
      const choice = screen.getByTestId(`prompt-option-${option}`);
      expect(choice.querySelector(".choice-card-name")).toHaveTextContent(label);
      expect(choice.querySelector(".choice-card-text")).toHaveTextContent(detail);
    };

    pickerFor(false);
    expectOption("damage", `Deal ${String(damage.base)}X damage`, `Deal ${String(damage.base)}X damage to a Unit.`);
    expectOption("heal", `Heal ${String(heal.base)}X`, `Heal a target by ${String(heal.base)} times X.`);
    expectOption("mana", "Mana next turn", "Gain X mana next turn.");
    cleanup();

    pickerFor(true);
    expectOption("damage", `Deal ${String(damage.radiant)}X damage`, `Deal ${String(damage.radiant)}X damage to a Unit.`);
    expectOption("heal", `Heal ${String(heal.radiant)}X`, `Heal a target by ${String(heal.radiant)} times X.`);
    expectOption("mana", "Mana next turn", "Gain X plus 1 mana next turn.");
    cleanup();

    const pending = viewWith({
      pending: pendingFor("mode", [{ key: "mode:heal", label: "Heal" }], {
        sourceDefId: def.id,
        sourceRadiant: true,
      }),
    });
    render(withCatalog(<Prompt view={pending} onAction={vi.fn()} />));
    expectOption("mode:heal", "Heal", `Heal a target by ${String(heal.radiant)} times X.`);
    cleanup();

    const liveHeal = heal.base + heal.step;
    pickerFor(false, { damage: damage.base, heal: liveHeal });
    expectOption("heal", `Heal ${String(liveHeal)}X`, `Heal a target by ${String(liveHeal)} times X.`);
  });

  it("an option no card text covers is its own word, capitalised", () => {
    const view = viewWith();
    const interaction = playing([
      { type: "play", instanceId: "h1", modes: ["alpha"] },
      { type: "play", instanceId: "h1", modes: ["beta"] },
    ]);
    render(<Prompt view={view} interaction={interaction} onAction={vi.fn()} />);
    expect(screen.getByTestId("prompt-option-alpha")).toHaveTextContent(/^Alpha$/);
  });

  it("x is a numeric stepper over the values the engine listed, when it lists more than a few", () => {
    const onAction = vi.fn();
    const view = viewWith();
    // One value more than the card picker takes: 0 to X_CARD_LIMIT.
    const values = Array.from({ length: X_CARD_LIMIT + 1 }, (_, x) => x);
    const interaction = playing(values.map((x): ActionBody => ({ type: "play", instanceId: "h2", x })));

    render(<Prompt view={view} interaction={interaction} onAction={onAction} />);

    expect(kindOfModal()).toBe("x");
    expect(screen.getByTestId("prompt-modal")).not.toHaveAttribute("data-prompt-layout");
    expect(screen.getByTestId("x-stepper")).toBeInTheDocument();
    expect(screen.getByTestId("x-value")).toHaveTextContent("0");

    for (let press = 0; press <= values.length; press += 1) fireEvent.click(screen.getByTestId("x-plus"));
    expect(screen.getByTestId("x-value")).toHaveTextContent(String(X_CARD_LIMIT));

    fireEvent.click(screen.getByTestId("prompt-submit"));

    expect(onAction).toHaveBeenCalledWith({ type: "play", instanceId: "h2", x: X_CARD_LIMIT });
  });

  it("R9280002 X is picked from five cards, three to a row, at a full turn's mana, and from the stepper past it", () => {
    const pick = (most: number) => {
      const values = Array.from({ length: most }, (_, at) => at + 1);
      const { unmount } = render(
        <Prompt
          view={viewWith()}
          interaction={playing(values.map((x): ActionBody => ({ type: "play", instanceId: "h2", x })))}
          onAction={vi.fn()}
        />,
      );
      const shown = {
        options: optionTestids().length,
        stepper: screen.queryByTestId("x-stepper") !== null,
        perRow: document.querySelector("[data-per-row]")?.getAttribute("data-per-row") ?? null,
      };
      unmount();
      return shown;
    };
    expect(X_CARD_LIMIT).toBe(MAX_MANA);
    expect(pick(MAX_MANA)).toEqual({ options: MAX_MANA, stepper: false, perRow: "3" });
    expect(pick(MAX_MANA + 1)).toEqual({ options: MAX_MANA + 1, stepper: true, perRow: null });
  });

  it("#7002 the X stepper's value and chips write the reader's digits while the keys stay plain", () => {
    const restore = writeArabicDigits();
    try {
      const onAction = vi.fn();
      const values = Array.from({ length: X_CARD_LIMIT + 1 }, (_, x) => x);
      const interaction = playing(values.map((x): ActionBody => ({ type: "play", instanceId: "h2", x })));
      render(<Prompt view={viewWith()} interaction={interaction} onAction={onAction} />);

      expect(screen.getByTestId("x-value")).toHaveTextContent(arabicDigits(0));
      fireEvent.click(screen.getByTestId("x-plus"));
      expect(screen.getByTestId("x-value")).toHaveTextContent(arabicDigits(1));
      expect(screen.getByTestId("prompt-option-2")).toHaveTextContent(arabicDigits(2));
      expect(optionTestids()).toEqual(values.map((x) => `prompt-option-${String(x)}`));

      fireEvent.click(screen.getByTestId("prompt-submit"));
      expect(onAction).toHaveBeenCalledWith({ type: "play", instanceId: "h2", x: 1 });
    } finally {
      restore();
    }
  });

  it("#7002 a few X values with no card to wear stay number cards in the reader's digits, keyed plainly", () => {
    const restore = writeArabicDigits();
    try {
      const onAction = vi.fn();
      const interaction = playing([1, 2, 3].map((x): ActionBody => ({ type: "play", instanceId: "gone", x })), "gone");
      render(<Prompt view={viewWith()} interaction={interaction} onAction={onAction} />);
      const two = screen.getByTestId("prompt-option-2");
      expect(two).toHaveAttribute("data-number", "2");
      expect(two).toHaveAccessibleName(`Number ${arabicDigits(2)}`);
      expect(two.querySelector(".prompt-number-value")).toHaveTextContent(arabicDigits(2));
      expect(optionTestids()).toEqual(["prompt-option-1", "prompt-option-2", "prompt-option-3"]);
      fireEvent.click(two);
      expect(onAction).toHaveBeenCalledWith({ type: "play", instanceId: "gone", x: 2 });
    } finally {
      restore();
    }
  });

  it("#492 a few X values are cards in the middle, the card once per X, and a card sends its X", () => {
    const onAction = vi.fn();
    const interaction = playing([
      { type: "play", instanceId: "h2", x: 1 },
      { type: "play", instanceId: "h2", x: 2 },
      { type: "play", instanceId: "h2", x: 3 },
    ], "h2");

    render(<Prompt view={viewWith()} interaction={interaction} onAction={onAction} />);

    expect(kindOfModal()).toBe("x");
    expect(screen.getByTestId("prompt-modal")).toHaveAttribute("data-prompt-layout", "cards");
    expect(screen.getByTestId("prompt-cards")).toHaveAttribute("data-choice", "x");
    expect(screen.queryByTestId("x-stepper")).toBeNull();
    expect(optionTestids()).toEqual(["prompt-option-1", "prompt-option-2", "prompt-option-3"]);
    expect(screen.getByTestId("prompt-option-2")).toHaveTextContent("X = 2");
    expect(screen.getByTestId("prompt-option-2").querySelector(".cf")).not.toBeNull();

    fireEvent.click(screen.getByTestId("prompt-option-2"));

    expect(onAction).toHaveBeenCalledWith({ type: "play", instanceId: "h2", x: 2 });
  });

  it("x can also be picked straight off a chip", () => {
    const onAction = vi.fn();
    const interaction = playing([
      { type: "play", instanceId: "h2", x: 0 },
      { type: "play", instanceId: "h2", x: 1 },
    ]);

    render(<Prompt view={viewWith()} interaction={interaction} onAction={onAction} />);
    fireEvent.click(screen.getByTestId("prompt-option-1"));

    expect(onAction).toHaveBeenCalledWith({ type: "play", instanceId: "h2", x: 1 });
  });

  it("#492 embiggen is two cards in the middle, the card at its normal price and at its embiggen price", () => {
    const onAction = vi.fn();
    const view = viewWith();
    const interaction = playing([
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 }, embiggen: false },
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 }, embiggen: true },
    ]);

    render(<Prompt view={view} interaction={interaction} onAction={onAction} />);

    expect(kindOfModal()).toBe("embiggen");
    expect(screen.getByTestId("prompt-modal")).toHaveAttribute("data-prompt-layout", "cards");
    expect(screen.getByTestId("prompt-cards")).toHaveAttribute("data-choice", "embiggen");
    expect(optionTestids()).toEqual(["prompt-option-false", "prompt-option-true"]);
    expect(screen.getByTestId("prompt-option-false")).toHaveAttribute("data-price", "normal");
    expect(screen.getByTestId("prompt-option-false")).toHaveTextContent("Normal");
    expect(screen.getByTestId("prompt-option-true")).toHaveAttribute("data-price", "embiggen");
    expect(screen.getByTestId("prompt-option-true")).toHaveTextContent("Embiggened");

    fireEvent.click(screen.getByTestId("prompt-option-true"));

    expect(onAction).toHaveBeenCalledWith({
      type: "play",
      instanceId: "h1",
      zone: { row: "units", lane: 1 },
      embiggen: true,
    });
  });

  it("R1175000 the price picker asks for the normal or the Embiggened version, its two cards captioned Normal and Embiggened", () => {
    render(
      <Prompt
        view={viewWith()}
        interaction={playing([
          { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 }, embiggen: false },
          { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 }, embiggen: true },
        ])}
        onAction={vi.fn()}
      />,
    );

    expect(document.querySelector(".prompt-title")).toBeNull();
    expect(screen.getByTestId("prompt-modal").getAttribute("aria-label")).toMatch(/Play the normal or the Embiggened version\?$/);
    expect(screen.getByTestId("prompt-modal")).not.toHaveTextContent(/embiggen price/i);
    expect(screen.getByTestId("prompt-option-false")).toHaveTextContent("Normal");
    expect(screen.getByTestId("prompt-option-true")).toHaveTextContent("Embiggened");
  });

  it('R5865551 a Tribute or discarded-deck Mighty choice reads "Play the normal or the Mighty version?" with a Mighty card not styled Radiant', () => {
    // Catherine (VG #44, Mighty: Tribute) and Viola (VG #54, Mighty: Discard your deck) print one price.
    for (const defId of ["vainglorious-044", "vainglorious-054"]) {
      const view = viewWith({ you: emptySide("p1", { hand: [card({ instanceId: "hh", defId })] }) });
      const interaction = playing(
        [
          ...["one", "two"].map((mode): ActionBody => ({ type: "play", instanceId: "hh", embiggen: false, modes: [mode] })),
          { type: "play", instanceId: "hh", embiggen: true, modes: ["mighty"] },
        ],
        "hh",
      );

      render(withCatalog(<Prompt view={view} interaction={interaction} onAction={vi.fn()} />));

      expect(kindOfModal()).toBe("embiggen");
      expect(screen.getByTestId("prompt-modal").getAttribute("aria-label")).toMatch(/Play the normal or the Mighty version\?$/);
      const mighty = screen.getByTestId("prompt-option-true");
      expect(mighty).toHaveTextContent("Mighty");
      expect(mighty).not.toHaveTextContent("Radiant");
      expect(mighty.getAttribute("aria-label")).toMatch(/^Mighty: /);
      expect(mighty.querySelector("[data-radiant-face]")).toBeNull();
      expect(screen.getByTestId("prompt-option-false")).toHaveTextContent("Normal");
      cleanup();
    }
  });

  it('R5865551 a one-price card under Mountaintop Garden still asks "Play it as it is, or Radiant?"', () => {
    // Speciesist (Core #2) prints one price and declares no Mighty play: its dearer price is the Garden's Radiant one.
    const interaction = playing([
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 }, embiggen: false },
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 }, embiggen: true },
    ]);

    render(withCatalog(<Prompt view={viewWith()} interaction={interaction} onAction={vi.fn()} />));

    expect(screen.getByTestId("prompt-modal").getAttribute("aria-label")).toMatch(/Play it as it is, or Radiant\?$/);
    const radiant = screen.getByTestId("prompt-option-true");
    expect(radiant).toHaveTextContent("Radiant");
    expect(radiant.getAttribute("aria-label")).toMatch(/^Radiant: /);
  });

  it("R1086 the picker sends the choice", () => {
    const onAction = vi.fn();
    const view = viewWith();
    const interaction = playing([
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 } },
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 }, equip: true },
    ]);

    render(<Prompt view={view} interaction={interaction} onAction={onAction} />);

    expect(kindOfModal()).toBe("mode");
    expect(optionTestids()).toEqual(["prompt-option-true", "prompt-option-false"]);
    expect(screen.getByTestId("prompt-option-true")).toHaveTextContent("Equip");
    expect(screen.getByTestId("prompt-option-false")).toHaveTextContent("Stack");

    fireEvent.click(screen.getByTestId("prompt-option-true"));

    expect(onAction).toHaveBeenCalledWith({
      type: "play",
      instanceId: "h1",
      zone: { row: "units", lane: 1 },
      equip: true,
    });
  });

  it("a declared target pick builds the play's targets, not an answer", () => {
    const onAction = vi.fn();
    const interaction = playing([
      { type: "play", instanceId: "h2", targets: [{ pick: "instance", instanceId: "e1" }] },
      { type: "play", instanceId: "h2", targets: [{ pick: "hero", player: "p2" }] },
    ]);

    render(<Prompt view={viewWith()} interaction={interaction} onAction={onAction} />);

    expect(kindOfModal()).toBe("target");
    fireEvent.click(screen.getByTestId("prompt-option-hero:p2"));

    expect(onAction).toHaveBeenCalledWith({
      type: "play",
      instanceId: "h2",
      targets: [{ pick: "hero", player: "p2" }],
    });
  });

  it("R3777001 a declared target the viewer may not read is listed as a face-down card where its back lies, and picked by its id", () => {
    const onAction = vi.fn();
    const interaction = playing([
      { type: "play", instanceId: "h2", targets: [{ pick: "instance", instanceId: "t1" }] },
      { type: "play", instanceId: "h2", targets: [{ pick: "instance", instanceId: "e1" }] },
    ]);
    const view = viewWith({ hiddenTargets: [{ instanceId: "t1", zone: { player: "p2", row: "backrow", lane: 2 } }] });

    render(<Prompt view={view} interaction={interaction} onAction={onAction} />);

    const option = screen.getByTestId("prompt-option-instance:t1");
    expect(option.textContent).toContain("Face-down card");
    expect(option.textContent).toContain("Enemy backrow, lane 2");
    expect(option.textContent).not.toContain("t1");
    fireEvent.click(option);
    expect(onAction).toHaveBeenCalledWith({ type: "play", instanceId: "h2", targets: [{ pick: "instance", instanceId: "t1" }] });
  });

  it("a play's zone, target and Tribute picks say to tap the board; prompt.css shows it only where the picker is a bar with no options", () => {
    const hint = (): string | null => document.querySelector(".prompt-board-hint")?.textContent ?? null;
    const cases: [ActionBody[], string][] = [
      [
        [
          { type: "play", instanceId: "h1", zone: { row: "units", lane: 3 } },
          { type: "play", instanceId: "h1", zone: { row: "units", lane: 5 } },
        ],
        "Tap a highlighted zone on the board.",
      ],
      [
        [
          { type: "play", instanceId: "h2", targets: [{ pick: "instance", instanceId: "e1" }] },
          { type: "play", instanceId: "h2", targets: [{ pick: "hero", player: "p2" }] },
        ],
        "Tap a highlighted target on the board.",
      ],
      [
        [
          { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 }, tributes: ["u1", "u2"] },
          { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 }, tributes: ["u1", "e1"] },
        ],
        "Tap a highlighted Unit on the board.",
      ],
    ];
    for (const [candidates, text] of cases) {
      const instanceId = candidates[0]?.type === "play" ? candidates[0].instanceId : "h1";
      render(<Prompt view={viewWith()} interaction={playing(candidates, instanceId)} onAction={vi.fn()} />);
      expect(hint()).toBe(text);
      cleanup();
    }

    // R3864000: an engine zone prompt of one zone is a board pick too, so it has the hint.
    render(
      <Prompt
        view={viewWith({
          pending: pendingFor("zone", [{ key: "zone:p1:units:1", label: "Unit lane 1", player: "p1", row: "units", lane: 1 }]),
        })}
        onAction={vi.fn()}
      />,
    );
    expect(hint()).toBe("Tap a highlighted zone on the board.");
  });

  it("renders nothing when the play in flight needs no further choice", () => {
    const { container } = render(
      <Prompt view={viewWith()} interaction={playing([{ type: "play", instanceId: "h2" }])} onAction={vi.fn()} />,
    );

    expect(container).toBeEmptyDOMElement();
    expect(screen.queryByTestId("prompt-modal")).toBeNull();
  });

  it("renders nothing with no prompt and no play in flight", () => {
    const { container } = render(<Prompt view={viewWith()} interaction={IDLE} onAction={vi.fn()} />);
    expect(container).toBeEmptyDOMElement();
  });
});

// The five R81 kinds are still valid prompt kinds (§10.6 keeps them for later sets).

describe("the R81 kinds render the same picker when the engine does open them as prompts", () => {
  const cases: [string, Parameters<typeof pendingFor>[1], string][] = [
    ["tribute", [{ key: "instance:u1", label: "One", instanceId: "u1" }], "prompt-option-instance:u1"],
    ["direction", [{ key: "mode:left", label: "left" }, { key: "mode:right", label: "right" }], "direction-left"],
    // More X values than the card picker takes keep the stepper; a few are cards (#492, below).
    ["x", Array.from({ length: X_CARD_LIMIT + 1 }, (_, x) => ({ key: String(x), label: String(x) })), "x-stepper"],
    ["embiggen", [{ key: "false", label: "Normal" }, { key: "true", label: "Embiggened" }], "prompt-cards"],
  ];

  for (const [kind, options, present] of cases) {
    it(`${kind} keeps its picker and its data-prompt-kind`, () => {
      const onAction = vi.fn();
      const view = viewWith({
        pending: pendingFor(kind as Parameters<typeof pendingFor>[0], options),
      });

      render(<Prompt view={view} onAction={onAction} />);

      expect(kindOfModal()).toBe(kind);
      expect(screen.getByTestId(present)).toBeInTheDocument();
    });
  }

  it("R3864000 zone is a board pick: its data-prompt-kind and no list", () => {
    const view = viewWith({
      pending: pendingFor("zone", [{ key: "zone:p1:units:1", label: "Unit lane 1", player: "p1", row: "units", lane: 1 }]),
    });
    render(<Prompt view={view} onAction={vi.fn()} />);
    expect(kindOfModal()).toBe("zone");
    expect(screen.getByTestId("prompt-modal")).toHaveAttribute("data-board-pick", "true");
    expect(optionTestids()).toEqual([]);
  });

  // Each of the five answers its PendingChoice: the picker's answer is the `answer` action, with the
  // selection the engine stored for the option picked (`selectionForOption`).
  const answers: [string, Parameters<typeof pendingFor>[1], () => void, ActionBody][] = [
    [
      "tribute",
      [
        { key: "instance:u1", label: "One", instanceId: "u1" },
        { key: "instance:u2", label: "Two", instanceId: "u2" },
      ],
      () => {
        fireEvent.click(screen.getByTestId("prompt-option-instance:u2"));
        fireEvent.click(screen.getByTestId("prompt-submit"));
      },
      { type: "answer", choiceId: "ch1", selection: [{ pick: "instance", instanceId: "u2" }] },
    ],
    [
      "direction",
      [{ key: "mode:left", label: "left" }, { key: "mode:right", label: "right" }],
      () => fireEvent.click(screen.getByTestId("direction-right")),
      { type: "answer", choiceId: "ch1", selection: [{ pick: "mode", option: "right" }] },
    ],
    [
      "x",
      Array.from({ length: X_CARD_LIMIT + 1 }, (_, x) => ({ key: String(x), label: String(x) })),
      () => {
        fireEvent.click(screen.getByTestId("x-plus"));
        fireEvent.click(screen.getByTestId("x-plus"));
        fireEvent.click(screen.getByTestId("prompt-submit"));
      },
      { type: "answer", choiceId: "ch1", selection: [{ pick: "mode", option: "2" }] },
    ],
    [
      "embiggen",
      [{ key: "false", label: "Normal" }, { key: "true", label: "Embiggened" }],
      () => fireEvent.click(screen.getByTestId("prompt-option-true")),
      { type: "answer", choiceId: "ch1", selection: [{ pick: "mode", option: "true" }] },
    ],
  ];

  for (const [kind, options, pick, action] of answers) {
    it(`${kind} as a prompt submits its answer`, () => {
      const onAction = vi.fn();
      const view = viewWith({
        pending: pendingFor(kind as Parameters<typeof pendingFor>[0], options),
      });

      render(<Prompt view={view} onAction={onAction} />);
      pick();

      expect(onAction).toHaveBeenCalledTimes(1);
      expect(onAction).toHaveBeenCalledWith(action);
    });
  }

  it("R880 a craft prompt opens the block editor", () => {
    const onAction = vi.fn();
    const recipe: CraftRecipe = {
      cost: 2,
      type: "Unit",
      adjective: "Pure",
      noun: "Closure",
      attack: 5,
      health: 6,
      keywords: [],
      echo: 0,
      hats: [],
    };
    const view = viewWith({
      pending: pendingFor(
        "craft",
        [{ key: "craft:#digest", label: "Pure Closure", recipe: { ...recipe } }],
        { budget: 2 },
      ),
    });

    render(<Prompt view={view} onAction={onAction} />);

    expect(kindOfModal()).toBe("craft");
    expect(screen.getByTestId("prompt-modal")).toHaveAttribute("data-prompt-kind", "craft");
    expect(screen.getByTestId("craft-points")).toHaveTextContent("10/10 pts");
    fireEvent.click(screen.getByTestId("prompt-submit"));
    expect(onAction).toHaveBeenCalledWith({
      type: "answer",
      choiceId: "ch1",
      selection: [{ pick: "craft", recipe: { ...recipe } }],
    });
  });

  it("R1182002 a from-scratch craft prompt opens the editor on an empty canvas with no suggestions", () => {
    const onAction = vi.fn();
    const preset: CraftRecipe = {
      cost: 2,
      type: "Unit",
      adjective: "Pure",
      noun: "Closure",
      attack: 5,
      health: 6,
      keywords: [],
      echo: 0,
      hats: [],
    };
    const view = viewWith({
      pending: pendingFor("craft", [{ key: "craft:#digest", label: "Pure Closure", recipe: preset }], {
        budget: 2,
        craftMode: "scratch",
      }),
    });

    render(<Prompt view={view} onAction={onAction} />);

    expect(kindOfModal()).toBe("craft");
    expect(screen.getByTestId("prompt-modal")).toHaveAttribute("data-craft-mode", "scratch");
    expect(screen.queryByTestId("craft-preset-0")).toBeNull();
    expect(screen.getByTestId("craft-points")).toHaveTextContent("0/12 pts");
  });

  it("R1182000 R1563008 a potion craft prompt opens the editor in the potion frame", () => {
    const onAction = vi.fn();
    const potion: CraftRecipe = {
      cost: 1,
      type: "Spell",
      adjective: "Pure",
      noun: "Closure",
      attack: 0,
      health: 1,
      keywords: [],
      echo: 0,
      hats: [{ hat: "whenCast", effects: [{ verb: "damageEnemyHero", n: 4 }] }],
      frame: "potion",
    };
    const view = viewWith({
      pending: pendingFor("craft", [{ key: "craft:#potion", label: "Pure Closure Potion", recipe: potion }], {
        budget: 1,
        craftMode: "potion",
      }),
    });

    render(<Prompt view={view} onAction={onAction} />);

    expect(screen.getByTestId("prompt-modal")).toHaveAttribute("data-craft-mode", "potion");
    expect(screen.getByTestId("craft-points")).toHaveTextContent("4/4 pts");
    fireEvent.click(screen.getByTestId("prompt-submit"));
    expect(onAction).toHaveBeenCalledWith({
      type: "answer",
      choiceId: "ch1",
      selection: [{ pick: "craft", recipe: potion }],
    });
  });

  it("#492 an x prompt of a few values is the card picker too, each number on a card", () => {
    const onAction = vi.fn();
    const view = viewWith({
      pending: pendingFor("x", [
        { key: "1", label: "1" },
        { key: "2", label: "2" },
      ]),
    });

    render(<Prompt view={view} onAction={onAction} />);

    expect(kindOfModal()).toBe("x");
    expect(screen.getByTestId("prompt-modal")).toHaveAttribute("data-prompt-layout", "cards");
    expect(screen.queryByTestId("x-stepper")).toBeNull();
    expect(screen.getByTestId("prompt-option-2")).toHaveAttribute("data-number", "2");
    fireEvent.click(screen.getByTestId("prompt-option-2"));
    expect(onAction).toHaveBeenCalledWith({ type: "answer", choiceId: "ch1", selection: [{ pick: "mode", option: "2" }] });
  });
});

// The other seat, and the confirm gate.

describe("R821000 a Plague Counter placement is answered on the board, not from a list", () => {
  const placement = (prompt: string) =>
    pendingFor(
      "target",
      [
        { key: "instance:u1", label: "Mine", instanceId: "u1", defId: "core-002" },
        { key: "instance:e1", label: "Theirs", instanceId: "e1", defId: "core-002" },
        { key: "instance:t1", label: "Face-down card", instanceId: "t1", player: "p2", row: "backrow", lane: 3 },
      ],
      { prompt },
    );

  it.each(["Place a Plague Counter on a permanent", "Place 3 Plague Counters on a permanent"])(
    "'%s' shows its question and where the answers are, with no list, no confirm and no cancel",
    (prompt) => {
      const onAction = vi.fn();
      render(<Prompt view={viewWith({ pending: placement(prompt) })} legal={[]} onAction={onAction} />);

      const modal = screen.getByTestId("prompt-modal");
      expect(kindOfModal()).toBe("target");
      expect(modal.getAttribute("data-board-only")).toBe("true");
      expect(modal).toHaveTextContent(prompt);
      expect(modal.querySelector(".prompt-list")).toBeNull();
      expect(optionTestids()).toEqual([]);
      expect(screen.queryByTestId("prompt-submit")).toBeNull();
      expect(screen.queryByTestId("prompt-cancel")).toBeNull();

      // The board is what lights: both units and the zone a face-down card's back lies in.
      const lit = (modal.getAttribute("data-board-testids") ?? "").split(" ");
      expect(lit).toContain(testid.card("u1"));
      expect(lit).toContain(testid.card("e1"));
      expect(lit).toContain(testid.zone("opponent", "backrow", 3));
      expect(onAction).not.toHaveBeenCalled();
    },
  );

  it("any other target prompt over the same cards still lists them", () => {
    render(<Prompt view={viewWith({ pending: placement("Choose a target") })} legal={[]} onAction={vi.fn()} />);

    expect(screen.getByTestId("prompt-modal").getAttribute("data-board-only")).toBeNull();
    expect(optionTestids()).toContain("prompt-option-instance:e1");
  });
});

describe("R4781000 a target prompt keeps its list and also answers on the board", () => {
  const options: PendingOption[] = [
    { key: "instance:e1", label: "Enemy unit", instanceId: "e1" },
    { key: "instance:u1", label: "Your unit", instanceId: "u1" },
    { key: "instance:t1", label: "Face-down card", instanceId: "t1", player: "p2", row: "backrow", lane: 3 },
    { key: "hero:p2", label: "Enemy hero", player: "p2" },
  ];
  const targetView = (pending: PendingView): PlayerView =>
    baseView({
      you: emptySide("p1", {
        hand: [card({ instanceId: "h1", defId: "core-002" })],
        units: [unit("p1", { instanceId: "u1" }), null, null, null, null],
      }),
      opponent: emptySide("p2", {
        hand: { count: 3 },
        units: [unit("p2", { instanceId: "e1" }), null, null, null, null],
        backrow: [null, null, faceDownBackrow, null, null],
      }),
      pending,
    });

  it("a single target prompt keeps its list and marks the board, and a list click still sends at once", () => {
    const onAction = vi.fn();
    render(
      <Prompt
        view={targetView(pendingFor("target", options, { prompt: "Choose a target" }))}
        legal={[]}
        onAction={onAction}
      />,
    );

    expect(kindOfModal()).toBe("target");
    expect(optionTestids()).toContain("prompt-option-instance:e1");
    expect(screen.getByTestId("prompt-submit")).toBeInTheDocument();
    const blessed = (screen.getByTestId("prompt-modal").getAttribute("data-board-testids") ?? "").split(" ");
    expect(blessed).toContain(testid.card("e1"));
    expect(blessed).toContain(testid.card("u1"));
    expect(blessed).toContain(testid.hero("opponent"));
    expect(blessed).toContain(testid.zone("opponent", "backrow", 3));
    expect(screen.getByTestId("prompt-modal")).toHaveTextContent("Highlighted on the board as well.");
    expect(screen.queryByTestId("prompt-board-preview")).toBeNull();

    fireEvent.click(screen.getByTestId("prompt-option-instance:e1"));
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith({
      type: "answer",
      choiceId: "ch1",
      selection: [{ pick: "instance", instanceId: "e1" }],
    });
  });

  it("a several-pick target prompt keeps its list with Confirm gating", () => {
    const onAction = vi.fn();
    render(
      <Prompt
        view={targetView(pendingFor("target", options, { prompt: "Choose two targets", min: 1, max: 2 }))}
        legal={[]}
        onAction={onAction}
      />,
    );

    expect(kindOfModal()).toBe("target");
    expect(optionTestids()).toContain("prompt-option-instance:e1");
    expect(screen.getByTestId("prompt-modal")).toHaveTextContent("Highlighted on the board as well.");
    expect(screen.queryByTestId("prompt-board-preview")).toBeNull();

    // A list click stages the pick and sends nothing until Confirm.
    fireEvent.click(screen.getByTestId("prompt-option-instance:e1"));
    expect(onAction).not.toHaveBeenCalled();
    fireEvent.click(screen.getByTestId("prompt-submit"));
    expect(onAction).toHaveBeenCalledTimes(1);
    expect(onAction).toHaveBeenCalledWith({
      type: "answer",
      choiceId: "ch1",
      selection: [{ pick: "instance", instanceId: "e1" }],
    });
  });
});

describe("#10063 a preview and board highlights read as one helper line", () => {
  // No picker sets both today (`pickerForNeed`'s `mode` case alone sets `boards`), so the merge is
  // drawn straight through `PromptModal` with a `target` picker carrying a preview board.
  it("#10063 a target picker with both shows one status line saying both", () => {
    const board = "Mr. Vanilla 1/1, ? | 2";
    render(
      withCatalog(
        <PromptModal
          source="play"
          view={baseView()}
          picker={{
            chrome: "target",
            title: "Choose a target",
            items: [{ key: "instance:e1", label: "Enemy unit" }],
            min: 1,
            max: 1,
            immediate: true,
            initial: ["instance:e1"],
            submit: () => ({}),
            boards: new Map([["instance:e1", board]]),
          }}
          boardTestids={["card-e1"]}
          onAction={vi.fn()}
        />,
      ),
    );

    const modal = screen.getByTestId("prompt-modal");
    const preview = screen.getByTestId("prompt-board-preview");
    expect(preview).toHaveTextContent("The board this leaves:");
    expect(preview).toHaveTextContent("highlighted on the board.");
    expect(modal.querySelectorAll(".prompt-board-preview, .prompt-board-note")).toHaveLength(1);
    expect(modal.querySelectorAll('[role="status"]')).toHaveLength(1);
  });
});

describe("the seat that is only watching (§10.6, §10.8)", () => {
  it("shows 'waiting for choice' and not one option", () => {
    const onAction = vi.fn();
    const view = viewWith({ pending: waitingPending });

    render(<Prompt view={view} onAction={onAction} />);

    expect(screen.getByTestId("prompt-modal")).toHaveTextContent(/waiting for choice/i);
    expect(optionTestids()).toEqual([]);
    expect(screen.queryByTestId("prompt-submit")).toBeNull();
    expect(onAction).not.toHaveBeenCalled();
  });
});

describe("min and max gate the confirm, and both came from the view", () => {
  it("mulligan: two of two before the confirm is live", () => {
    const onAction = vi.fn();
    const view = viewWith({
      pending: pendingFor(
        "mulligan",
        [
          { key: "h1", label: "One", instanceId: "h1" },
          { key: "h2", label: "Two", instanceId: "h2" },
        ],
        { min: 2, max: 2 },
      ),
    });

    render(<Prompt view={view} onAction={onAction} />);
    const confirm = screen.getByTestId("prompt-submit");

    // Both cards open kept, so two of two holds at once; marking one to go back drops below min.
    expect(confirm).toHaveAttribute("aria-disabled", "false");
    fireEvent.click(screen.getByTestId("prompt-option-h1"));
    expect(confirm).toHaveAttribute("aria-disabled", "true");
    fireEvent.click(confirm);
    expect(onAction).not.toHaveBeenCalled();

    fireEvent.click(screen.getByTestId("prompt-option-h1"));
    expect(confirm).toHaveAttribute("aria-disabled", "false");
    fireEvent.click(confirm);
    expect(onAction).toHaveBeenCalledWith({ type: "mulligan", keep: ["h1", "h2"] });
  });

  it("will not select past max", () => {
    const onAction = vi.fn();
    const view = viewWith({
      pending: pendingFor(
        "tribute",
        [
          { key: "instance:u1", label: "One", instanceId: "u1" },
          { key: "instance:u2", label: "Two", instanceId: "u2" },
          { key: "instance:e1", label: "Three", instanceId: "e1" },
        ],
        { min: 1, max: 2 },
      ),
    });

    render(<Prompt view={view} onAction={onAction} />);

    fireEvent.click(screen.getByTestId("prompt-option-instance:u1"));
    fireEvent.click(screen.getByTestId("prompt-option-instance:u2"));
    fireEvent.click(screen.getByTestId("prompt-option-instance:e1"));
    fireEvent.click(screen.getByTestId("prompt-submit"));

    expect(onAction).toHaveBeenCalledWith({
      type: "answer",
      choiceId: "ch1",
      selection: [
        { pick: "instance", instanceId: "u1" },
        { pick: "instance", instanceId: "u2" },
      ],
    });
  });

  it("offers cancel only when the caller can cancel", () => {
    const view = viewWith({
      pending: pendingFor("mode", [{ key: "mode:a", label: "A" }]),
    });
    const onCancel = vi.fn();

    const { unmount } = render(<Prompt view={view} onAction={vi.fn()} onCancel={onCancel} />);
    fireEvent.click(screen.getByTestId("prompt-cancel"));
    expect(onCancel).toHaveBeenCalledTimes(1);
    unmount();

    render(<Prompt view={view} onAction={vi.fn()} />);
    expect(screen.queryByTestId("prompt-cancel")).toBeNull();
  });
});

describe("#6894 the budget, the streak and lane labels read in the reader's digits", () => {
  it("#6894 a pick's budget reads the spent and the limit in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      render(
        <Prompt
          view={viewWith({
            pending: pendingFor(
              "pick",
              [
                { key: "a", label: "A" },
                { key: "b", label: "B" },
              ],
              { budget: 5, min: 0, max: 1 },
            ),
          })}
          onAction={vi.fn()}
        />,
      );
      expect(screen.getByTestId("prompt-budget")).toHaveTextContent(`(${arabicDigits(0)}) of (${arabicDigits(5)}) spent`);
    } finally {
      restore();
    }
  });

  it("#6894 an answer's streak reads in the reader's digits while data stays machine-raw", () => {
    const restore = writeArabicDigits();
    try {
      render(
        <Prompt
          view={viewWith({
            pending: pendingFor(
              "answer",
              [
                { key: "mode:A", label: "First" },
                { key: "mode:B", label: "Second" },
              ],
              { streak: 3, prompt: "Question?" },
            ),
          })}
          onAction={vi.fn()}
          sequenceClock={false}
        />,
      );
      const streak = screen.getByTestId("prompt-streak");
      expect(streak).toHaveAttribute("data-streak", "3");
      expect(streak).toHaveTextContent(`Right answers in a row: ${arabicDigits(3)}`);
    } finally {
      restore();
    }
  });

  it("#6894 a target list tells a unit's lane in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      render(
        <Prompt
          view={viewWith({
            pending: pendingFor("target", [{ key: "instance:u1", label: "Your unit", instanceId: "u1" }]),
          })}
          legal={[]}
          onAction={vi.fn()}
        />,
      );
      expect(screen.getByTestId("prompt-option-instance:u1")).toHaveTextContent(`Your Unit, lane ${arabicDigits(1)}`);
    } finally {
      restore();
    }
  });
});

describe("R1044 the face-down picker asks how to play it", () => {
  it("shows its labels, and a pick sends", () => {
    const onAction = vi.fn();
    const onInteraction = vi.fn();
    const view = viewWith();
    const set = {
      type: "play",
      instanceId: "h1",
      zone: { row: "backrow", lane: 1 },
      faceDown: "startOfNextTurn",
    } as const;
    const interaction = playing([
      { type: "play", instanceId: "h1", zone: { row: "units", lane: 3 } },
      { ...set, faceDown: "endOfThisTurn" },
      set,
      { ...set, faceDown: "endOfNextTurn" },
    ]);

    render(
      <Prompt
        view={view}
        interaction={interaction}
        legal={interaction.stage === "playing" ? interaction.candidates : []}
        onAction={onAction}
        onInteraction={onInteraction}
      />,
    );

    expect(kindOfModal()).toBe("mode");
    expect(document.querySelector(".prompt-title")).toBeNull();
    expect(screen.getByTestId("prompt-modal").getAttribute("aria-label")).toBe("Play it how?");
    expect(optionTestids()).toEqual([
      "prompt-option-up",
      "prompt-option-endOfThisTurn",
      "prompt-option-startOfNextTurn",
      "prompt-option-endOfNextTurn",
    ]);
    expect(screen.getByText("Play it face-up")).not.toBeNull();
    expect(screen.getByText("Set face-down: reveal at the start of your next turn")).not.toBeNull();

    fireEvent.click(screen.getByTestId("prompt-option-up"));

    expect(onAction).toHaveBeenCalledWith({
      type: "play",
      instanceId: "h1",
      zone: { row: "units", lane: 3 },
    });
    expect(onInteraction).toHaveBeenCalledWith(IDLE);
  });

  it("R783004 offers a Cloaked set as its own choice", () => {
    const onAction = vi.fn();
    const onInteraction = vi.fn();
    const view = viewWith();
    const cloaked = {
      type: "play",
      instanceId: "h1",
      zone: { row: "backrow", lane: 1 },
      faceDown: "cloaked",
    } as const;
    const interaction = playing([{ type: "play", instanceId: "h1", zone: { row: "units", lane: 3 } }, cloaked]);

    render(
      <Prompt
        view={view}
        interaction={interaction}
        legal={interaction.stage === "playing" ? interaction.candidates : []}
        onAction={onAction}
        onInteraction={onInteraction}
      />,
    );

    expect(kindOfModal()).toBe("mode");
    expect(document.querySelector(".prompt-title")).toBeNull();
    expect(screen.getByTestId("prompt-modal").getAttribute("aria-label")).toBe("Play it how?");
    expect(optionTestids()).toEqual(["prompt-option-up", "prompt-option-cloaked"]);
    // #2646: each way is a choice card, its sentence the card's text.
    expect(screen.getByTestId("prompt-option-up").querySelector(".choice-card-text")?.textContent).toBe("Play it face-up");
    expect(screen.getByTestId("prompt-option-cloaked").querySelector(".choice-card-text")?.textContent).toBe("Set face-down: reveal it with its Activate");

    fireEvent.click(screen.getByTestId("prompt-option-cloaked"));

    expect(onAction).toHaveBeenCalledWith(cloaked);
    expect(onInteraction).toHaveBeenCalledWith(IDLE);
  });
});

// #1204: a card picker folds away to show the board and comes back with its pick kept.

describe("#1204 View the board folds a card picker to a bar", () => {
  const DISCOVER_OPTIONS: PendingOption[] = [
    { key: "mode:core-043", label: "Flood", defId: "core-043" },
    { key: "mode:core-055", label: "Archivist", defId: "core-055" },
    { key: "mode:core-066", label: "Lava Golem", defId: "core-066" },
  ];
  const HAND_OPTIONS: PendingOption[] = [
    { key: "instance:h1", label: "One", instanceId: "h1" },
    { key: "instance:h2", label: "Two", instanceId: "h2" },
  ];
  const MULLIGAN_OPTIONS: PendingOption[] = [
    { key: "h1", label: "One", instanceId: "h1" },
    { key: "h2", label: "Two", instanceId: "h2" },
  ];
  const EMBIGGEN: ActionBody[] = [
    { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 }, embiggen: false },
    { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 }, embiggen: true },
  ];
  const peek = (): HTMLElement => screen.getByTestId("prompt-peek");

  it("#1204 every card picker offers View the board, and no board picker does", () => {
    const xValues = (values: number[]): ActionBody[] =>
      values.map((x): ActionBody => ({ type: "play", instanceId: "h2", x }));
    const rows: [string, PlayerView, Interaction | undefined, boolean][] = [
      ["discover", viewWith({ pending: pendingFor("discover", DISCOVER_OPTIONS) }), undefined, true],
      ["hand", viewWith({ pending: pendingFor("hand", HAND_OPTIONS) }), undefined, true],
      ["pick", viewWith({ pending: pendingFor("pick", HAND_OPTIONS, { min: 1, max: 2 }) }), undefined, true],
      ["mulligan", viewWith({ pending: pendingFor("mulligan", MULLIGAN_OPTIONS, { min: 0, max: 2 }) }), undefined, true],
      ["embiggen", viewWith(), playing(EMBIGGEN), true],
      ["x", viewWith(), playing(xValues([1, 2, 3]), "h2"), true],
      [
        "target",
        viewWith({
          pending: pendingFor("target", [
            { key: "instance:e1", label: "Enemy unit", instanceId: "e1" },
            { key: "hero:p2", label: "Enemy hero", player: "p2" },
          ]),
        }),
        undefined,
        false,
      ],
      [
        "zone",
        viewWith(),
        playing([
          { type: "play", instanceId: "h1", zone: { row: "units", lane: 3 } },
          { type: "play", instanceId: "h1", zone: { row: "units", lane: 5 } },
        ]),
        false,
      ],
      [
        "tribute",
        viewWith(),
        playing([
          { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 }, tributes: ["u1", "u2"] },
          { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 }, tributes: ["u1", "e1"] },
        ]),
        false,
      ],
      [
        "direction",
        viewWith(),
        playing([
          { type: "play", instanceId: "h1", zone: { row: "units", lane: 2 }, modes: ["left"] },
          { type: "play", instanceId: "h1", zone: { row: "units", lane: 2 }, modes: ["right"] },
        ]),
        false,
      ],
      [
        "mode",
        viewWith({
          pending: pendingFor(
            "mode",
            Array.from({ length: DISCOVER_OPTION_LIMIT + 1 }, (_, at) => ({
              key: `mode:m${String(at)}`,
              label: `Mode ${String(at)}`,
            })),
          ),
        }),
        undefined,
        false,
      ],
      [
        "number",
        viewWith({
          pending: pendingFor(
            "number",
            ["0", "1", "2"].map((n) => ({ key: `mode:${n}`, label: n })),
          ),
        }),
        undefined,
        false,
      ],
      [
        "cell",
        viewWith({
          pending: pendingFor("cell", [
            { key: "zone:p2:units:2", label: "p2 units 2", player: "p2", row: "units", lane: 2 },
            { key: "none", label: "Done" },
          ]),
        }),
        undefined,
        false,
      ],
      ["x", viewWith(), playing(xValues(Array.from({ length: X_CARD_LIMIT + 1 }, (_, x) => x)), "h2"), false],
    ];

    for (const [kind, view, interaction, offered] of rows) {
      render(<Prompt view={view} interaction={interaction} onAction={vi.fn()} />);
      expect(kindOfModal(), kind).toBe(kind);
      expect(screen.queryByTestId("prompt-peek") !== null, kind).toBe(offered);
      cleanup();
    }
  });

  it("#1204 View the board folds the picker to its title and a way back, and the way back restores it", () => {
    render(<Prompt view={viewWith({ pending: pendingFor("discover", DISCOVER_OPTIONS) })} onAction={vi.fn()} />);
    const modal = screen.getByTestId("prompt-modal");
    const scrim = screen.getByTestId("prompt-scrim");

    expect(peek()).toHaveAttribute("aria-pressed", "false");
    expect(peek()).toHaveTextContent("View the board");
    expect(modal).not.toHaveAttribute("data-collapsed");

    fireEvent.click(peek());

    expect(modal).toHaveAttribute("data-collapsed", "true");
    expect(scrim).toHaveAttribute("data-collapsed", "true");
    expect(modal).toHaveAttribute("aria-modal", "false");
    expect(modal.querySelector(".prompt-title")).toHaveTextContent("Choose (discover)");
    expect(optionTestids()).toEqual([]);
    expect(screen.getAllByRole("button").map((button) => button.getAttribute("data-testid"))).toEqual(["prompt-peek"]);
    expect(peek()).toHaveAttribute("aria-pressed", "true");
    expect(peek()).toHaveTextContent("Back to the choice");

    fireEvent.click(peek());

    expect(modal).not.toHaveAttribute("data-collapsed");
    expect(scrim).not.toHaveAttribute("data-collapsed");
    expect(modal).toHaveAttribute("aria-modal", "true");
    expect(optionTestids()).toHaveLength(3);
    expect(screen.queryByTestId("prompt-submit")).toBeNull();
    expect(peek()).toHaveAttribute("aria-pressed", "false");
  });

  it("#1204 a choice made before the fold is still made after it, and Confirm sends the same answer", () => {
    const view = viewWith({ pending: pendingFor("pick", HAND_OPTIONS, { min: 1, max: 2 }) });

    const plain = vi.fn();
    render(<Prompt view={view} onAction={plain} />);
    fireEvent.click(screen.getByTestId("prompt-option-instance:h2"));
    fireEvent.click(screen.getByTestId("prompt-submit"));
    cleanup();

    const folded = vi.fn();
    render(<Prompt view={view} onAction={folded} />);
    fireEvent.click(screen.getByTestId("prompt-option-instance:h2"));
    fireEvent.click(peek());
    fireEvent.click(peek());
    expect(screen.getByTestId("prompt-option-instance:h2")).toHaveAttribute("aria-pressed", "true");
    expect(screen.getByTestId("prompt-option-instance:h1")).toHaveAttribute("aria-pressed", "false");
    fireEvent.click(screen.getByTestId("prompt-submit"));

    expect(folded.mock.calls).toEqual(plain.mock.calls);
    expect(folded).toHaveBeenCalledTimes(1);
    expect(folded).toHaveBeenCalledWith({
      type: "answer",
      choiceId: "ch1",
      selection: [{ pick: "instance", instanceId: "h2" }],
    });
    cleanup();

    const onAction = vi.fn();
    render(
      <Prompt
        view={viewWith({ pending: pendingFor("mulligan", MULLIGAN_OPTIONS, { min: 0, max: 2 }) })}
        onAction={onAction}
      />,
    );
    fireEvent.click(screen.getByTestId("prompt-option-h2"));
    fireEvent.click(peek());
    fireEvent.click(peek());
    expect(screen.getByTestId("prompt-option-h2")).toHaveAttribute("data-verdict", "redraw");
    fireEvent.click(screen.getByTestId("prompt-submit"));

    expect(onAction).toHaveBeenCalledWith({ type: "mulligan", keep: ["h1"] });
  });

  it("#1204 folding and unfolding send nothing", () => {
    const onAction = vi.fn();
    const onInteraction = vi.fn();
    const onCancel = vi.fn();

    render(
      <Prompt
        view={viewWith()}
        interaction={playing(EMBIGGEN)}
        onAction={onAction}
        onInteraction={onInteraction}
        onCancel={onCancel}
      />,
    );

    fireEvent.click(peek());
    expect(screen.queryByTestId("prompt-cancel")).toBeNull();
    fireEvent.click(peek());
    expect(screen.getByTestId("prompt-cancel")).toBeInTheDocument();

    expect(onAction).not.toHaveBeenCalled();
    expect(onInteraction).not.toHaveBeenCalled();
    expect(onCancel).not.toHaveBeenCalled();
  });

  it("#1204 the same prompt stays folded across a new view, and a new prompt opens unfolded", () => {
    const onAction = vi.fn();
    const { rerender } = render(
      <Prompt view={viewWith({ pending: pendingFor("discover", DISCOVER_OPTIONS) })} onAction={onAction} />,
    );
    fireEvent.click(peek());

    rerender(<Prompt view={viewWith({ pending: pendingFor("discover", DISCOVER_OPTIONS) })} onAction={onAction} />);
    expect(screen.getByTestId("prompt-modal")).toHaveAttribute("data-collapsed", "true");

    rerender(
      <Prompt
        view={viewWith({ pending: pendingFor("discover", DISCOVER_OPTIONS, { choiceId: "ch2" }) })}
        onAction={onAction}
      />,
    );
    expect(screen.getByTestId("prompt-modal")).not.toHaveAttribute("data-collapsed");
    expect(screen.getByTestId("prompt-scrim")).not.toHaveAttribute("data-collapsed");
    expect(optionTestids()).toHaveLength(3);
    expect(peek()).toHaveAttribute("aria-pressed", "false");
    expect(onAction).not.toHaveBeenCalled();
  });
});

// A replay's board: the open prompt as offered, folded and inert (R2211000).

describe("R2211000 a read-only prompt, a replay's", () => {
  const DISCOVER: PendingOption[] = [
    { key: "mode:core-043", label: "Flood", defId: "core-043" },
    { key: "mode:core-055", label: "Archivist", defId: "core-055" },
    { key: "mode:core-066", label: "Lava Golem", defId: "core-066" },
  ];
  const MULLIGAN: PendingOption[] = [
    { key: "h1", label: "One", instanceId: "h1" },
    { key: "h2", label: "Two", instanceId: "h2" },
  ];
  const peek = (): HTMLElement => screen.getByTestId("prompt-peek");

  /** Every kind a read-only picker draws, as the engine opens it as a prompt. */
  const KINDS: [string, PendingView][] = [
    ["discover", pendingFor("discover", DISCOVER)],
    ["mulligan", pendingFor("mulligan", MULLIGAN, { min: 0, max: 2 })],
    [
      "target",
      pendingFor("target", [
        { key: "instance:e1", label: "Enemy unit", instanceId: "e1" },
        { key: "hero:p2", label: "Enemy hero", player: "p2" },
      ]),
    ],
    [
      "mode",
      pendingFor(
        "mode",
        Array.from({ length: DISCOVER_OPTION_LIMIT + 1 }, (_, at) => ({
          key: `mode:m${String(at)}`,
          label: `Mode ${String(at)}`,
        })),
      ),
    ],
    ["number", pendingFor("number", ["0", "1", "2"].map((n) => ({ key: `mode:${n}`, label: n })))],
    [
      "answer",
      pendingFor(
        "answer",
        [
          { key: "mode:A", label: "285" },
          { key: "mode:B", label: "295" },
          { key: "none", label: "Stop" },
        ],
        { prompt: "482 − 197 = ?", streak: 1 },
      ),
    ],
    // R3864000: a one-zone `cell` is a board pick: no peek, the title stays (PromptBoardZone.test.tsx).
    [
      "reward",
      pendingFor(
        "reward",
        [
          { key: "mode:A", label: "Heal your hero 6" },
          { key: "mode:B", label: "Deal 3 damage" },
        ],
        { prompt: "Quest complete: Draw 2 cards" },
      ),
    ],
    [
      "direction",
      pendingFor("direction", [
        { key: "mode:left", label: "left" },
        { key: "mode:right", label: "right" },
      ]),
    ],
    ["x", pendingFor("x", Array.from({ length: X_CARD_LIMIT + 1 }, (_, x) => ({ key: String(x), label: String(x) })))],
  ];

  it("R2211000 opens folded under its title, with only the way back", () => {
    const onAction = vi.fn();
    render(
      <Prompt
        view={viewWith({ pending: pendingFor("discover", DISCOVER) })}
        onAction={onAction}
        onCancel={vi.fn()}
        readOnly
      />,
    );
    const modal = screen.getByTestId("prompt-modal");
    const scrim = screen.getByTestId("prompt-scrim");

    expect(modal).toHaveAttribute("data-read-only", "true");
    expect(scrim).toHaveAttribute("data-read-only", "true");
    expect(modal).toHaveAttribute("data-collapsed", "true");
    expect(scrim).toHaveAttribute("data-collapsed", "true");
    expect(modal).toHaveAttribute("aria-modal", "false");
    expect(modal.querySelector(".prompt-title")).toHaveTextContent("Choose (discover)");
    expect(optionTestids()).toEqual([]);
    expect(screen.getAllByRole("button").map((button) => button.getAttribute("data-testid"))).toEqual(["prompt-peek"]);
    expect(peek()).toHaveTextContent("Back to the choice");

    fireEvent.click(peek());

    expect(modal).not.toHaveAttribute("data-collapsed");
    expect(optionTestids()).toHaveLength(3);
    expect(modal).toHaveAttribute("aria-modal", "false");
    expect(screen.queryByTestId("prompt-submit")).toBeNull();
    expect(screen.queryByTestId("prompt-cancel")).toBeNull();
    expect(onAction).not.toHaveBeenCalled();
  });

  for (const [kind, pending] of KINDS) {
    it(`R2211000 ${kind}: its options are aria-disabled and a click picks nothing`, () => {
      const onAction = vi.fn();
      const onInteraction = vi.fn();
      render(
        <Prompt view={viewWith({ pending })} legal={[]} onAction={onAction} onInteraction={onInteraction} readOnly />,
      );
      expect(kindOfModal()).toBe(kind);
      expect(screen.getByTestId("prompt-modal")).toHaveAttribute("data-collapsed", "true");
      fireEvent.click(peek());

      const options = [...document.querySelectorAll<HTMLElement>("[data-testid^='prompt-option-']")].map(
        (node) => node.closest<HTMLElement>('button, [role="button"]') ?? node,
      );
      expect(options.length, kind).toBeGreaterThan(0);
      const before = options.map((option) => option.getAttribute("aria-pressed"));
      for (const option of options) {
        expect(option, kind).toHaveAttribute("aria-disabled", "true");
        fireEvent.click(option);
        fireEvent.keyDown(option, { key: "Enter" });
      }

      expect(options.map((option) => option.getAttribute("aria-pressed")), kind).toEqual(before);
      expect(screen.queryByTestId("prompt-submit"), kind).toBeNull();
      expect(screen.queryByTestId("prompt-sequence-clock"), kind).toBeNull();
      expect(screen.getByTestId("prompt-modal").getAttribute("data-board-testids"), kind).toBe("");
      expect(onAction, kind).not.toHaveBeenCalled();
      expect(onInteraction, kind).not.toHaveBeenCalled();

      if (kind === "x") {
        const value = screen.getByTestId("x-value").textContent;
        expect(screen.getByTestId("x-minus")).toHaveAttribute("aria-disabled", "true");
        expect(screen.getByTestId("x-plus")).toHaveAttribute("aria-disabled", "true");
        expect(screen.getByTestId("prompt-x")).toHaveAttribute("readonly");
        fireEvent.click(screen.getByTestId("x-plus"));
        fireEvent.change(screen.getByTestId("prompt-x"), { target: { value: "2" } });
        expect(screen.getByTestId("x-value")).toHaveTextContent(value ?? "");
        expect(onAction).not.toHaveBeenCalled();
      }
    });
  }

  it("R2211000 a click on the board's zones answers nothing, though the prompt names them (a cell)", () => {
    const onAction = vi.fn();
    const zone = document.createElement("div");
    zone.setAttribute("data-testid", "zone-opponent-units-2");
    document.body.append(zone);
    render(
      <Prompt
        view={viewWith({
          pending: pendingFor("cell", [{ key: "zone:p2:units:2", label: "p2 units 2", player: "p2", row: "units", lane: 2 }]),
        })}
        legal={[]}
        onAction={onAction}
        readOnly
      />,
    );

    fireEvent.click(zone);
    fireEvent.keyDown(zone, { key: "Enter" });

    expect(onAction).not.toHaveBeenCalled();
    zone.remove();
  });

  it("R2211000 a craft, a market and a board-only placement show the waiting panel under the prompt's words", () => {
    const recipe: CraftRecipe = {
      cost: 2,
      type: "Unit",
      adjective: "Pure",
      noun: "Closure",
      attack: 5,
      health: 6,
      keywords: [],
      echo: 0,
      hats: [],
    };
    const cases: [PendingView, string][] = [
      [pendingFor("craft", [{ key: "craft:#digest", label: "Pure Closure", recipe }], { budget: 2, prompt: "Craft a card" }), "Craft a card"],
      [pendingFor("market", [{ key: "leave", label: "Leave" }], { budget: 3, prompt: "Night market" }), "Night market"],
      [
        pendingFor(
          "target",
          [
            { key: "instance:u1", label: "Mine", instanceId: "u1", defId: "core-002" },
            { key: "instance:e1", label: "Theirs", instanceId: "e1", defId: "core-002" },
          ],
          { prompt: "Place 3 Plague Counters on a permanent" },
        ),
        "Place 3 Plague Counters on a permanent",
      ],
    ];

    for (const [pending, words] of cases) {
      const onAction = vi.fn();
      render(<Prompt view={viewWith({ pending })} legal={[]} onAction={onAction} readOnly />);

      const modal = screen.getByTestId("prompt-modal");
      expect(modal, words).toHaveAttribute("data-prompt-waiting", "waiting");
      expect(modal, words).toHaveAttribute("data-read-only", "true");
      expect(modal, words).toHaveAttribute("data-pending-for", "p1");
      expect(modal, words).not.toHaveAttribute("data-prompt-kind");
      expect(modal, words).toHaveTextContent(words);
      expect(modal, words).toHaveTextContent("A replay doesn't show this choice.");
      expect(optionTestids(), words).toEqual([]);
      expect(screen.queryByTestId("prompt-submit"), words).toBeNull();
      expect(screen.queryByTestId("craft-points"), words).toBeNull();
      expect(onAction, words).not.toHaveBeenCalled();
      cleanup();
    }
  });

  it("R2211000 the other seat's prompt and an answered mulligan draw as live", () => {
    render(<Prompt view={viewWith({ pending: waitingPending })} onAction={vi.fn()} readOnly />);
    const modal = screen.getByTestId("prompt-modal");
    expect(modal).toHaveAttribute("data-prompt-waiting", "waiting");
    expect(modal).toHaveTextContent("Your opponent is choosing…");
    expect(modal).not.toHaveAttribute("data-read-only");
    expect(optionTestids()).toEqual([]);
    cleanup();

    render(
      <Prompt
        view={viewWith({
          pending: waitingPending,
          mulligan: { youReady: true, opponentReady: false, kept: ["h1"] },
        })}
        onAction={vi.fn()}
        readOnly
      />,
    );
    expect(screen.getByTestId(testid.mulliganWaiting)).toHaveAttribute("data-returning", "1");
  });

  it("R2211000 a prompt with no readOnly is the live one, unfolded and bare, and one tap answers it", () => {
    const onAction = vi.fn();
    render(<Prompt view={viewWith({ pending: pendingFor("discover", DISCOVER) })} onAction={onAction} />);

    const modal = screen.getByTestId("prompt-modal");
    expect(modal).not.toHaveAttribute("data-read-only");
    expect(modal).not.toHaveAttribute("data-collapsed");
    expect(modal).toHaveAttribute("data-bare", "true");
    expect(screen.queryByTestId("prompt-submit")).toBeNull();
    expect(screen.getByTestId("prompt-option-mode:core-043")).not.toHaveAttribute("aria-disabled");

    fireEvent.click(screen.getByTestId("prompt-option-mode:core-043"));
    expect(onAction).toHaveBeenCalledTimes(1);
  });
});

describe("#6937 the prompt's leftover digits", () => {
  it("#6937 a number option, a pick count and the mulligan wait write the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      render(
        <Prompt
          view={viewWith({
            pending: pendingFor(
              "discover",
              ["0", "1", "2"].map((n) => ({ key: `mode:${n}`, label: n })),
            ),
          })}
          onAction={vi.fn()}
        />,
      );
      const two = screen.getByTestId("prompt-option-mode:2");
      expect(two).toHaveAttribute("data-number", "2");
      expect(two).toHaveAccessibleName(`Number ${arabicDigits(2)}`);
      expect(two.querySelector(".prompt-number-value")).toHaveTextContent(arabicDigits(2));
      cleanup();

      render(
        <Prompt
          view={viewWith({
            pending: pendingFor(
              "mulligan",
              [
                { key: "h1", label: "One", instanceId: "h1" },
                { key: "h2", label: "Two", instanceId: "h2" },
              ],
              { min: 0, max: 2 },
            ),
          })}
          onAction={vi.fn()}
          lesson
        />,
      );
      expect(screen.getByTestId("prompt-modal").querySelector(".prompt-count")).toHaveTextContent(
        `Choose ${arabicDigits(0)}–${arabicDigits(2)}: ${arabicDigits(2)} chosen`,
      );
      cleanup();

      render(
        <Prompt
          view={viewWith({ pending: waitingPending, mulligan: { youReady: true, opponentReady: false, kept: [] } })}
          onAction={vi.fn()}
          readOnly
        />,
      );
      expect(screen.getByTestId(testid.mulliganWaiting)).toHaveTextContent(
        `You're ready. ${arabicDigits(2)} cards go back`,
      );
      expect(screen.getByTestId(testid.mulliganWaiting)).toHaveAttribute("data-returning", "2");
    } finally {
      restore();
    }
  });
});

describe("the sequence countdown's repaint pace", () => {
  const T = 1_700_000_000_000;

  function sequenceView(): PlayerView {
    return viewWith({
      pending: pendingFor(
        "answer",
        [
          { key: "mode:A", label: "First" },
          { key: "mode:B", label: "Second" },
        ],
        { prompt: "Question?", streak: 0 },
      ),
    });
  }

  it("the sequence countdown shows the whole seconds left at each tick", () => {
    try {
      closeSequence();
      vi.useFakeTimers({ toFake: ["Date", "setInterval", "clearInterval"] });
      vi.setSystemTime(T);
      render(<Prompt view={sequenceView()} onAction={vi.fn()} />);
      const countdown = screen.getByTestId("prompt-sequence-clock");
      expect(countdown).toHaveAttribute("data-seconds", String(KY_COMPETITION_SECONDS));
      expect(countdown).toHaveAttribute("role", "timer");
      expect(countdown).toHaveAttribute("aria-label", "Time left");
      expect(countdown).toHaveTextContent(`Time left ${minuteSecondText(KY_COMPETITION_SECONDS)}`);
      for (let step = 0; step < 5; step += 1) {
        act(() => {
          vi.advanceTimersByTime(1_000);
        });
        const left = KY_COMPETITION_SECONDS - 1 - step;
        expect(countdown).toHaveAttribute("data-seconds", String(left));
        expect(countdown).toHaveTextContent(`Time left ${minuteSecondText(left)}`);
      }
    } finally {
      closeSequence();
      vi.useRealTimers();
    }
  });
});

describe("R9598000 the language a prompt's option names", () => {
  afterEach(resetLocaleForTests);

  it("R9598000 R1301 a flagged card's name in a target list is marked zh-CN for a reader of any language, its place is not, and an English card's name is not", () => {
    const chinese = CHINESE["core-002"]?.name ?? "";
    expect(chinese).not.toBe("");
    const options: PendingOption[] = [
      { key: "instance:z1", label: "Enemy unit", instanceId: "z1", defId: "core-002", chinese: true },
      { key: "instance:z2", label: "Enemy unit", instanceId: "z2", defId: "core-002" },
    ];
    for (const reader of ["en", "th", "zh-TW"] as const) {
      setLocaleForTests(reader, {});
      render(<Prompt view={viewWith({ pending: pendingFor("target", options) })} legal={[]} onAction={() => undefined} />);
      const flagged = screen.getByTestId("prompt-option-instance:z1");
      expect([...flagged.querySelectorAll("[lang]")].map((part) => [part.getAttribute("lang"), part.textContent]), reader).toEqual([["zh-CN", chinese]]);
      expect(flagged.textContent, reader).toMatch(new RegExp(`^${chinese} — .+`));
      expect(flagged, "for the ghost it is dragged as").toHaveAttribute("data-flagged-name", chinese);
      const plain = screen.getByTestId("prompt-option-instance:z2");
      expect(plain.querySelector("[lang]"), reader).toBeNull();
      expect(plain).not.toHaveAttribute("data-flagged-name");
      cleanup();
    }
  });

  it("R9598000 R1301 a flagged card drawn as a face hands its name to the ghost it is dragged as", () => {
    const chinese = CHINESE["core-002"]?.name ?? "";
    const options: PendingOption[] = [{ key: "instance:c1", label: "A card", defId: "core-002", chinese: true }];
    render(<Prompt view={viewWith({ pending: pendingFor("discover", options) })} legal={[]} onAction={() => undefined} />);
    const option = screen.getByTestId("prompt-option-instance:c1");
    expect(option).toHaveAttribute("data-flagged-name", chinese);
    expect(option.getAttribute("aria-label")).toContain(chinese);
  });
});

describe("the engine prompt's countdown", () => {
  const LEFT_MS = 23_000;
  const DISCOVER: PendingOption[] = [
    { key: "mode:core-043", label: "Flood", defId: "core-043" },
    { key: "mode:core-055", label: "Archivist", defId: "core-055" },
    { key: "mode:core-066", label: "Lava Golem", defId: "core-066" },
  ];

  function sequenceView(): PlayerView {
    return viewWith({
      pending: pendingFor(
        "answer",
        [
          { key: "mode:A", label: "First" },
          { key: "mode:B", label: "Second" },
        ],
        { prompt: "Question?", streak: 0 },
      ),
    });
  }

  it("prompt countdown shows the live prompt deadline", () => {
    try {
      vi.useFakeTimers({ toFake: ["Date", "performance", "setInterval", "clearInterval"] });
      const endsAt = performance.now() + LEFT_MS;
      render(
        <Prompt view={viewWith({ pending: pendingFor("discover", DISCOVER) })} promptEndsAt={endsAt} onAction={vi.fn()} />,
      );
      const countdown = screen.getByTestId("prompt-countdown");
      expect(countdown).toHaveAttribute("role", "timer");
      expect(countdown).toHaveAttribute("aria-label", "Time left");
      expect(countdown).toHaveTextContent(formatClock(LEFT_MS));
      act(() => {
        vi.advanceTimersByTime(1_000);
      });
      expect(screen.getByTestId("prompt-countdown")).toHaveTextContent(formatClock(LEFT_MS - 1_000));
      // The device's wall clock moving is not time passing.
      vi.setSystemTime(Date.now() + 600_000);
      act(() => {
        vi.advanceTimersByTime(1_000);
      });
      expect(screen.getByTestId("prompt-countdown")).toHaveTextContent(formatClock(LEFT_MS - 2_000));
      cleanup();
      // A board pick's hint branch carries the same countdown.
      render(
        <Prompt
          view={viewWith({
            pending: pendingFor("zone", [{ key: "zone:p1:units:1", label: "Unit lane 1", player: "p1", row: "units", lane: 1 }]),
          })}
          promptEndsAt={endsAt}
          onAction={vi.fn()}
        />,
      );
      expect(screen.getByTestId("prompt-modal")).toHaveAttribute("data-board-pick", "true");
      expect(screen.getByTestId("prompt-countdown")).toHaveTextContent(formatClock(LEFT_MS - 2_000));
    } finally {
      vi.useRealTimers();
    }
  });

  it.each([
    ["craft", pendingFor("craft", [], { budget: 2 })],
    ["market", pendingFor("market", [{ key: "none", label: "Leave" }], { budget: 5 })],
    [
      "target",
      pendingFor("target", [{ key: "instance:e1", label: "Enemy unit", instanceId: "e1" }], { prompt: "Place a Plague Counter on a permanent" }),
    ],
  ])("prompt countdown shows in the %s prompt that draws its own dialog", (kind, pending) => {
    try {
      vi.useFakeTimers({ toFake: ["Date", "performance", "setInterval", "clearInterval"] });
      const view = viewWith({ pending });
      const { rerender } = render(<Prompt view={view} promptEndsAt={performance.now() + LEFT_MS} onAction={vi.fn()} />);
      const modal = screen.getByTestId("prompt-modal");
      expect(modal).toHaveAttribute("data-prompt-kind", kind);
      expect(modal.getAttribute("data-board-only")).toBe(kind === "target" ? "true" : null);
      expect(within(modal).getByTestId("prompt-countdown")).toHaveTextContent(formatClock(LEFT_MS));
      act(() => {
        vi.advanceTimersByTime(1_000);
      });
      expect(within(modal).getByTestId("prompt-countdown")).toHaveTextContent(formatClock(LEFT_MS - 1_000));
      rerender(<Prompt view={view} promptEndsAt={null} onAction={vi.fn()} />);
      expect(screen.queryByTestId("prompt-countdown")).toBeNull();
    } finally {
      vi.useRealTimers();
    }
  });

  it("prompt countdown hides without a deadline, on mulligan, and beside the sequence clock", () => {
    try {
      vi.useFakeTimers({ toFake: ["Date", "performance", "setInterval", "clearInterval"] });
      const endsAt = performance.now() + LEFT_MS;
      // No deadline: no countdown.
      render(<Prompt view={viewWith({ pending: pendingFor("discover", DISCOVER) })} onAction={vi.fn()} />);
      expect(screen.queryByTestId("prompt-countdown")).toBeNull();
      cleanup();
      // Mulligan keeps its shared countdown: no dialog countdown.
      render(
        <Prompt
          view={viewWith({
            pending: pendingFor(
              "mulligan",
              [
                { key: "h1", label: "One", instanceId: "h1" },
                { key: "h2", label: "Two", instanceId: "h2" },
              ],
              { min: 2, max: 2 },
            ),
          })}
          promptEndsAt={endsAt}
          onAction={vi.fn()}
        />,
      );
      expect(screen.getByTestId("prompt-modal")).toHaveAttribute("data-prompt-kind", "mulligan");
      expect(screen.queryByTestId("prompt-countdown")).toBeNull();
      cleanup();
      // A sequence question keeps its own countdown.
      closeSequence();
      render(<Prompt view={sequenceView()} promptEndsAt={endsAt} onAction={vi.fn()} />);
      expect(screen.getByTestId("prompt-sequence-clock")).toBeInTheDocument();
      expect(screen.queryByTestId("prompt-countdown")).toBeNull();
      cleanup();
      // A play's own picker is never on a deadline.
      render(
        <PromptModal
          source="play"
          view={baseView()}
          picker={{
            chrome: "target",
            title: "Choose a target",
            items: [{ key: "instance:e1", label: "Enemy unit" }],
            min: 1,
            max: 1,
            immediate: true,
            initial: ["instance:e1"],
            submit: () => ({}),
          }}
          boardTestids={[]}
          onAction={vi.fn()}
          promptEndsAt={endsAt}
        />,
      );
      expect(screen.queryByTestId("prompt-countdown")).toBeNull();
      cleanup();
      // A replay draws the prompt as offered: no countdown.
      render(
        <Prompt view={viewWith({ pending: pendingFor("discover", DISCOVER) })} promptEndsAt={endsAt} onAction={vi.fn()} readOnly />,
      );
      expect(screen.queryByTestId("prompt-countdown")).toBeNull();
    } finally {
      closeSequence();
      vi.useRealTimers();
    }
  });

  it("the sequence clock reads exactly as a prompt deadline clock with the same seconds left", () => {
    try {
      closeSequence();
      render(<Prompt view={sequenceView()} onAction={vi.fn()} />);
      const sequence = screen.getByTestId("prompt-sequence-clock");
      expect(sequence.getAttribute("class")).toBe("prompt-clock");
      expect(sequence).toHaveAttribute("role", "timer");
      expect(sequence).toHaveAttribute("aria-label", "Time left");
      expect(sequence.querySelector(".prompt-clock__label")?.textContent).toBe("Time left");
      expect(sequence).toHaveAttribute("data-seconds", String(KY_COMPETITION_SECONDS));
      expect(sequence.tagName).toBe("P");
      const text = sequence.textContent;
      const value = sequence.querySelector(".prompt-clock__value")?.textContent;
      expect(`Time left ${value ?? ""}`).toBe(text);
      cleanup();
      render(
        <Prompt
          view={viewWith({ pending: pendingFor("discover", DISCOVER) })}
          promptEndsAt={performance.now() + KY_COMPETITION_SECONDS * 1_000}
          onAction={vi.fn()}
        />,
      );
      const deadline = screen.getByTestId("prompt-countdown");
      expect(deadline.getAttribute("class")).toBe("prompt-clock");
      expect(deadline).toHaveAttribute("role", "timer");
      expect(deadline).toHaveAttribute("aria-label", "Time left");
      expect(deadline.querySelector(".prompt-clock__label")?.textContent).toBe("Time left");
      expect(deadline.textContent).toBe(text);
      expect(deadline.tagName).toBe("P");
      expect(deadline.querySelector(".prompt-clock__value")?.textContent).toBe(value);
      expect(deadline).not.toHaveAttribute("data-seconds");
    } finally {
      closeSequence();
    }
  });
});
