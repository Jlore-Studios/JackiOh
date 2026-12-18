// ME-CRAFT (Meditative #17, R880–R883): the block editor on the real WASM — the meters and the
// preview face are the engine's own `craftPreview`, so these tests prove the editor shows what
// the reducer will say.

import type { Action, ActionBody, PlayerId, PlayerView } from "@jackioh/shared";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { Profiler } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { CraftMode, CraftOffer, CraftRecipe, PendingOption, PendingPromptView } from "../../wire/index.ts";
import { CRAFT_HAT_PRICES, SANDBOX_MANA_MAX } from "../../wire/engineConfig.ts";
import { devDeck, realPort } from "../../audio/test/realGame.ts";
import { INSPECT_HOVER, INSPECT_SHEET, closeInspect } from "../../cards/index.ts";
import { arabicDigits, writeArabicDigits } from "../../test/otherDigits.ts";
import { LONG_PRESS_MS } from "../../cards/inspect/index.ts";
import Prompt from "../Prompt.tsx";
import { CraftEditor } from "./CraftEditor.tsx";
import { HAT_LABELS } from "./recipe.ts";
import { resetLocaleForTests, setLocale } from "../../i18n/i18n.ts";

/** `requestAnimationFrame` held until a test flushes it, as `DragLayer.raf.test.tsx` holds it. */
let frames: Map<number, FrameRequestCallback>;
let nextFrame = 1;

function flushFrames(): void {
  const pending = [...frames.values()];
  frames.clear();
  for (const callback of pending) callback(performance.now());
}

beforeEach(() => {
  frames = new Map();
  nextFrame = 1;
  vi.spyOn(window, "requestAnimationFrame").mockImplementation((callback) => {
    const id = nextFrame;
    nextFrame += 1;
    frames.set(id, callback);
    return id;
  });
  vi.spyOn(window, "cancelAnimationFrame").mockImplementation((id) => {
    frames.delete(id);
  });
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

/** A valid Unit preset at cost 2: 5+6−1 = 10 of Meditative #17's 10 points (R3043000), 3 of 24 lines. */
function unitPreset(): CraftRecipe {
  return {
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
}

/** A valid Spell preset at cost 2: a When cast dealing 8, 8 of 10 points. */
function spellPreset(): CraftRecipe {
  return {
    cost: 2,
    type: "Spell",
    adjective: "Seeded",
    noun: "Reducer",
    attack: 0,
    health: 1,
    keywords: [],
    echo: 0,
    hats: [{ hat: "whenCast", effects: [{ verb: "damageEnemyHero", n: 8 }] }],
  };
}

function pendingForCraft(options: PendingOption[], budget = 2): PendingPromptView {
  return {
    forYou: true,
    choiceId: "ch-craft",
    kind: "craft",
    options,
    min: 1,
    max: 1,
    prompt: "Craft a card",
    budget,
  };
}

function presetOption(recipe: CraftRecipe, index: number): PendingOption {
  return { key: `craft:preset-${index}`, label: `${recipe.adjective} ${recipe.noun}`, recipe };
}

function editorProps(over: { options?: PendingOption[]; budget?: number } = {}): {
  pending: PendingPromptView;
  onAction: (body: ActionBody) => void;
} {
  const onAction = vi.fn();
  return {
    pending: pendingForCraft(over.options ?? [presetOption(unitPreset(), 0), presetOption(spellPreset(), 1)], over.budget),
    onAction,
  };
}

/** jsdom has no `document.elementFromPoint`, which the drag reads on release to find the drop
 * target: stand one in that always answers `target`, and give back what restores the document. */
function pointAt(target: Element): () => void {
  const own = Object.getOwnPropertyDescriptor(document, "elementFromPoint");
  Object.defineProperty(document, "elementFromPoint", { configurable: true, value: () => target });
  return () => {
    if (own === undefined) Reflect.deleteProperty(document, "elementFromPoint");
    else Object.defineProperty(document, "elementFromPoint", own);
  };
}

describe("the block editor (R880)", () => {
  it("R880 shows the engine's meters and the preview face", () => {
    const props = editorProps();
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    expect(screen.getByTestId("prompt-modal").getAttribute("data-prompt-kind")).toBe("craft");
    expect(screen.getByTestId("craft-points")).toHaveTextContent("10/10 pts");
    expect(screen.getByTestId("craft-loc")).toHaveTextContent("3/24 lines");
    expect(screen.getByTestId("prompt-submit").getAttribute("aria-disabled")).toBe("false");
    expect(screen.getByRole("status")).toBeEmptyDOMElement();
    expect(document.body.textContent).toContain("Pure Closure");
  });

  it("R880 a suggestion loads, and Craft sends its recipe", () => {
    const props = editorProps();
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    fireEvent.click(screen.getByTestId("craft-preset-1"));
    expect(screen.getByTestId("craft-points")).toHaveTextContent("8/10 pts");

    fireEvent.click(screen.getByTestId("prompt-submit"));
    expect(props.onAction).toHaveBeenCalledTimes(1);
    expect(props.onAction).toHaveBeenCalledWith({
      type: "answer",
      choiceId: "ch-craft",
      selection: [{ pick: "craft", recipe: spellPreset() }],
    });
  });

  it("R880 Craft is disabled while the recipe is refused", () => {
    const over: CraftRecipe = { ...unitPreset(), attack: 10, health: 10 };
    const props = editorProps({ options: [presetOption(over, 0)] });
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    expect(screen.getByTestId("prompt-submit").getAttribute("aria-disabled")).toBe("true");
    expect(screen.getByRole("status").textContent).toContain("over the budget");

    fireEvent.click(screen.getByTestId("prompt-submit"));
    expect(props.onAction).not.toHaveBeenCalled();
  });

  it("R880 a stat past the cap is refused in the reader's language (#4827)", async () => {
    // The engine's own reasons for a 24/24 Unit, each read through the zh-CN dictionary.
    const over: CraftRecipe = { ...unitPreset(), attack: 24, health: 24 };
    const props = editorProps({ options: [presetOption(over, 0)] });
    await setLocale("zh-CN");
    try {
      render(<CraftEditor pending={props.pending} onAction={props.onAction} />);
      const reasons = screen.getByRole("status").textContent;
      expect(reasons).toContain("攻击力为24，高于23");
      expect(reasons).toContain("生命值为24，高于23");
      expect(reasons).not.toContain("above");
    } finally {
      resetLocaleForTests();
    }
  });

  it("R883 clicking a palette block snaps it under the selected hat", () => {
    const props = editorProps({ options: [presetOption(spellPreset(), 0)] });
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    // The Spell preset's When cast holds one effect; snapping a second under it is valid.
    fireEvent.click(screen.getByRole("button", { name: /^Heal your hero ·/ }));
    expect(screen.getByTestId("craft-points")).toHaveTextContent("9/10 pts");
    expect(screen.getByLabelText("Heal your hero 1 under When cast")).toBeInTheDocument();
  });

  it("#7035 the effect and Armor amounts read in the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      const recipe: CraftRecipe = {
        ...unitPreset(),
        keywords: [{ kind: "Armor", n: 12 }],
        hats: [{ hat: "cry", effects: [{ verb: "damageEnemyHero", n: 12 }] }],
      };
      const props = editorProps({ options: [presetOption(recipe, 0)] });
      render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

      expect(screen.getByTestId("prompt-modal")).toHaveTextContent(`Armor ${arabicDigits(12)}`);
      expect(screen.getByLabelText(`Deal damage to the enemy hero ${arabicDigits(12)} under Cry`)).toBeInTheDocument();
    } finally {
      restore();
    }
  });

  it("R880 keyboard stepping and removal", () => {
    const props = editorProps({ options: [presetOption(spellPreset(), 0)] });
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    const block = screen.getByLabelText("Deal damage to the enemy hero 8 under When cast");
    block.focus();
    fireEvent.keyDown(block, { key: "+" });
    expect(screen.getByTestId("craft-points")).toHaveTextContent("9/10 pts");
    fireEvent.keyDown(block, { key: "-" });
    expect(screen.getByTestId("craft-points")).toHaveTextContent("8/10 pts");
    fireEvent.keyDown(block, { key: "Delete" });
    // No effects left: the Spell has no When cast effect, so it is refused.
    expect(screen.getByRole("status").textContent).toContain("no effect");
  });

  it("R880 a drag from the palette snaps the block under the hat", () => {
    const props = editorProps({ options: [presetOption(spellPreset(), 0)] });
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    const palette = screen.getByRole("button", { name: /^Heal your hero ·/ });
    const hat = screen.getByLabelText("When cast hat");
    const restore = pointAt(hat);
    try {
      fireEvent.pointerDown(palette, { clientX: 10, clientY: 10, pointerType: "mouse", button: 0 });
      fireEvent.pointerMove(window, { clientX: 60, clientY: 60 });
      fireEvent.pointerUp(window, { clientX: 60, clientY: 60 });
    } finally {
      restore();
    }
    expect(screen.getByLabelText("Heal your hero 1 under When cast")).toBeInTheDocument();
    expect(screen.getByTestId("craft-points")).toHaveTextContent("9/10 pts");
  });

  it("R880 a drag reorders the canvas", () => {
    const props = editorProps({ options: [presetOption(spellPreset(), 0)] });
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    fireEvent.click(screen.getByRole("button", { name: /^Heal your hero ·/ }));
    const blocks = () =>
      [...document.querySelectorAll(".craft-placed")].map(
        (node) => node.getAttribute("aria-label") ?? "",
      );
    expect(blocks()).toEqual([
      "Deal damage to the enemy hero 8 under When cast",
      "Heal your hero 1 under When cast",
    ]);

    // Drag the first block onto the second: it lands after it.
    const first = screen.getByLabelText("Deal damage to the enemy hero 8 under When cast");
    const second = screen.getByLabelText("Heal your hero 1 under When cast");
    const restore = pointAt(second);
    try {
      fireEvent.pointerDown(first, { clientX: 10, clientY: 10, pointerType: "mouse", button: 0 });
      fireEvent.pointerMove(window, { clientX: 60, clientY: 60 });
      fireEvent.pointerUp(window, { clientX: 60, clientY: 60 });
    } finally {
      restore();
    }
    expect(blocks()).toEqual([
      "Heal your hero 1 under When cast",
      "Deal damage to the enemy hero 8 under When cast",
    ]);
  });

  it("R880 the phone bottom sheet", () => {
    const query = { matches: true, addEventListener: vi.fn(), removeEventListener: vi.fn() };
    vi.stubGlobal("matchMedia", vi.fn(() => query));
    try {
      const props = editorProps();
      render(<CraftEditor pending={props.pending} onAction={props.onAction} />);
      expect(screen.getByTestId("prompt-modal").getAttribute("data-layout")).toBe("sheet");
    } finally {
      vi.unstubAllGlobals();
    }
  });
});

describe("the palettes' prices are singular at 1", () => {
  it("a 1-line effect reads 1 line, a 2-line effect 2 lines, and Deft reads 1 pt", () => {
    const props = editorProps({ options: [presetOption(spellPreset(), 0)] });
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    const one = screen.getByRole("button", { name: /^Deal damage to the enemy hero ·/ });
    expect(one.textContent).toMatch(/· 1 line$/);
    const two = screen.getByRole("button", { name: /^Deal damage to a target ·/ });
    expect(two.textContent).toMatch(/· 2 lines/);
    expect(one.getAttribute("title")).not.toMatch(/1 lines/);
    expect(screen.getByRole("button", { name: /^Deft ·/ }).textContent).toMatch(/· 1 pt$/);
    expect(screen.getByRole("button", { name: /^Lifesteal ·/ }).textContent).toMatch(/· 2 pts$/);
  });
});

describe("R883 the palettes offer what the card's type takes", () => {
  it("R883 on a Spell, Taunt's click is inert and aria-disabled while Lifesteal still toggles", () => {
    const props = editorProps({ options: [presetOption(spellPreset(), 0)] });
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    const taunt = screen.getByRole("button", { name: /^Taunt ·/ });
    const lifesteal = screen.getByRole("button", { name: /^Lifesteal ·/ });
    expect(taunt.getAttribute("aria-disabled")).toBe("true");
    expect(taunt.getAttribute("title")).toBe("A Spell cannot take Taunt");
    expect(lifesteal.getAttribute("aria-disabled")).toBe("false");

    fireEvent.click(taunt);
    expect(taunt.getAttribute("aria-pressed")).toBe("false");
    expect(screen.queryByLabelText("Chosen keywords")).toBeNull();
    expect(screen.getByRole("status", { name: "Why this recipe is refused" })).toBeEmptyDOMElement();

    fireEvent.click(lifesteal);
    expect(lifesteal.getAttribute("aria-pressed")).toBe("true");
    expect(screen.getByLabelText("Chosen keywords")).toHaveTextContent("Lifesteal");
    expect(taunt.getAttribute("aria-pressed")).toBe("false");
  });

  it("R883 tapping a keyword the type cannot take shows why under the row and leaves the recipe unchanged", () => {
    const props = editorProps({ options: [presetOption(spellPreset(), 0)] });
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    const taunt = screen.getByRole("button", { name: /^Taunt ·/ });
    expect(screen.queryByTestId("craft-keyword-reason")).toBeNull();
    fireEvent.click(taunt);

    expect(screen.getByTestId("craft-keyword-reason")).toHaveTextContent("A Spell cannot take Taunt");
    expect(taunt.getAttribute("aria-pressed")).toBe("false");
    expect(screen.queryByLabelText("Chosen keywords")).toBeNull();
    expect(taunt.getAttribute("title")).toBe("A Spell cannot take Taunt");
    expect(taunt.getAttribute("aria-disabled")).toBe("true");
  });

  it("R883 the refused-keyword line goes when the type changes to one that takes it", () => {
    const props = editorProps();
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    fireEvent.click(screen.getByTestId("craft-preset-1"));
    fireEvent.click(screen.getByRole("button", { name: /^Taunt ·/ }));
    expect(screen.getByTestId("craft-keyword-reason")).toHaveTextContent("A Spell cannot take Taunt");

    fireEvent.click(screen.getByTestId("craft-preset-0"));
    expect(screen.queryByTestId("craft-keyword-reason")).toBeNull();
  });

  it("R883 tapping a takable keyword still toggles it and clears the line", () => {
    const props = editorProps({ options: [presetOption(spellPreset(), 0)] });
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    fireEvent.click(screen.getByRole("button", { name: /^Taunt ·/ }));
    expect(screen.getByTestId("craft-keyword-reason")).toBeInTheDocument();

    const lifesteal = screen.getByRole("button", { name: /^Lifesteal ·/ });
    fireEvent.click(lifesteal);
    expect(lifesteal.getAttribute("aria-pressed")).toBe("true");
    expect(screen.queryByTestId("craft-keyword-reason")).toBeNull();
  });

  it("R883 a drag from a refused keyword does not show the reason", () => {
    const props = editorProps({ options: [presetOption(spellPreset(), 0)] });
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    const taunt = screen.getByRole("button", { name: /^Taunt ·/ });
    const restore = pointAt(screen.getByLabelText("When cast hat"));
    try {
      fireEvent.pointerDown(taunt, { clientX: 10, clientY: 10, pointerType: "mouse", button: 0 });
      fireEvent.pointerMove(window, { clientX: 60, clientY: 60 });
      fireEvent.pointerUp(window, { clientX: 60, clientY: 60 });
      fireEvent.click(taunt);
    } finally {
      restore();
    }
    expect(screen.queryByTestId("craft-keyword-reason")).toBeNull();
  });

  it("R883 a drag from an aria-disabled keyword still snaps a Give a unit a keyword effect under the hat", () => {
    const props = editorProps({ options: [presetOption(spellPreset(), 0)] });
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    const taunt = screen.getByRole("button", { name: /^Taunt ·/ });
    expect(taunt.getAttribute("aria-disabled")).toBe("true");
    const restore = pointAt(screen.getByLabelText("When cast hat"));
    try {
      fireEvent.pointerDown(taunt, { clientX: 10, clientY: 10, pointerType: "mouse", button: 0 });
      fireEvent.pointerMove(window, { clientX: 60, clientY: 60 });
      fireEvent.pointerUp(window, { clientX: 60, clientY: 60 });
    } finally {
      restore();
    }
    expect(screen.getByLabelText("Give a unit a keyword under When cast")).toBeInTheDocument();
    expect(screen.queryByLabelText("Chosen keywords")).toBeNull();
  });

  it("R883 the hat palette offers only the hats the card's type takes", () => {
    const props = editorProps({ options: [presetOption(spellPreset(), 0)] });
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    const offered = () =>
      within(screen.getByRole("region", { name: "Hats" }))
        .getAllByRole("button")
        .map((button) => button.textContent?.split(" · ")[0]);
    expect(offered()).toEqual(["When cast"]);

    fireEvent.click(screen.getByRole("button", { name: "Unit" }));
    expect(offered()).toEqual(CRAFT_HAT_PRICES.filter((row) => row.types.includes("Unit")).map((row) => HAT_LABELS[row.hat]));
  });
});

// R6169000: a scroll (browser `pointercancel`) or a window `blur` ends the craft-editor drag with
// nothing dropped, no frozen ghost and no swallowed next click; another pointer's moves, releases
// and cancels are ignored.
describe("R6169000 a scroll cancels the craft drag", () => {
  it("R6169000 a scroll-cancelled palette-hat drag drops nothing and the next click still runs", () => {
    const props = editorProps({ options: [presetOption(spellPreset(), 0)] });
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    const hat = within(screen.getByRole("region", { name: "Hats" })).getByRole("button", { name: /^When cast ·/ });
    fireEvent.pointerDown(hat, { pointerType: "touch", pointerId: 7, clientX: 10, clientY: 10 });
    fireEvent.pointerMove(window, { pointerId: 7, clientX: 60, clientY: 60 });
    expect(document.querySelector(".craft-ghost")).not.toBeNull();
    fireEvent.pointerCancel(window, { pointerId: 7, clientX: 60, clientY: 60 });
    expect(document.querySelector(".craft-ghost")).toBeNull();

    // A later tap elsewhere drops nothing: one hat still, points unchanged.
    const canvas = screen.getByLabelText("When cast hat");
    fireEvent.pointerDown(canvas, { pointerType: "touch", pointerId: 9, clientX: 200, clientY: 200 });
    fireEvent.pointerUp(window, { pointerId: 9, clientX: 200, clientY: 200 });
    expect(document.querySelectorAll(".craft-hat")).toHaveLength(1);
    expect(screen.getByTestId("craft-points")).toHaveTextContent("8/10 pts");

    // The next click is not swallowed: the effect snaps under the hat.
    fireEvent.click(screen.getByRole("button", { name: /^Heal your hero ·/ }));
    expect(screen.getByLabelText("Heal your hero 1 under When cast")).toBeInTheDocument();
  });

  it("R6169000 a blurred window cancels the palette-hat drag and drops nothing", () => {
    const props = editorProps({ options: [presetOption(spellPreset(), 0)] });
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    const hat = within(screen.getByRole("region", { name: "Hats" })).getByRole("button", { name: /^When cast ·/ });
    fireEvent.pointerDown(hat, { pointerType: "touch", pointerId: 7, clientX: 10, clientY: 10 });
    fireEvent.pointerMove(window, { pointerId: 7, clientX: 60, clientY: 60 });
    expect(document.querySelector(".craft-ghost")).not.toBeNull();
    act(() => {
      window.dispatchEvent(new Event("blur"));
    });
    expect(document.querySelector(".craft-ghost")).toBeNull();

    const canvas = screen.getByLabelText("When cast hat");
    fireEvent.pointerDown(canvas, { pointerType: "touch", pointerId: 9, clientX: 200, clientY: 200 });
    fireEvent.pointerUp(window, { pointerId: 9, clientX: 200, clientY: 200 });
    expect(document.querySelectorAll(".craft-hat")).toHaveLength(1);
    expect(screen.getByTestId("craft-points")).toHaveTextContent("8/10 pts");

    fireEvent.click(screen.getByRole("button", { name: /^Heal your hero ·/ }));
    expect(screen.getByLabelText("Heal your hero 1 under When cast")).toBeInTheDocument();
  });

  it("R6169000 moves and releases of another pointer neither move nor drop the drag", () => {
    const props = editorProps({ options: [presetOption(spellPreset(), 0)] });
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    const palette = screen.getByRole("button", { name: /^Heal your hero ·/ });
    const hat = screen.getByLabelText("When cast hat");
    const restore = pointAt(hat);
    try {
      fireEvent.pointerDown(palette, { pointerType: "touch", pointerId: 7, clientX: 10, clientY: 10 });
      fireEvent.pointerMove(window, { pointerId: 8, clientX: 60, clientY: 60 });
      expect(document.querySelector(".craft-ghost")).toBeNull();
      fireEvent.pointerUp(window, { pointerId: 8, clientX: 60, clientY: 60 });
      expect(screen.queryByLabelText("Heal your hero 1 under When cast")).toBeNull();
      expect(screen.getByTestId("craft-points")).toHaveTextContent("8/10 pts");
      fireEvent.pointerMove(window, { pointerId: 7, clientX: 60, clientY: 60 });
      expect(document.querySelector(".craft-ghost")).not.toBeNull();
      fireEvent.pointerUp(window, { pointerId: 7, clientX: 60, clientY: 60 });
    } finally {
      restore();
    }
    expect(screen.getByLabelText("Heal your hero 1 under When cast")).toBeInTheDocument();
    expect(screen.getByTestId("craft-points")).toHaveTextContent("9/10 pts");
  });
});

// #7542: the craft ghost follows the pointer on the compositor (`translate`), the same way the
// board's drag ghost does (#7502), so a pointer move never lays the page out.
describe("#7542 the craft ghost follows the pointer on translate", () => {
  it("#7542 a moved craft drag writes translate and never left/top", () => {
    const props = editorProps({ options: [presetOption(spellPreset(), 0)] });
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    const palette = screen.getByRole("button", { name: /^Heal your hero ·/ });
    const hat = screen.getByLabelText("When cast hat");
    const restore = pointAt(hat);
    try {
      fireEvent.pointerDown(palette, { pointerType: "mouse", pointerId: 1, clientX: 10, clientY: 10 });
      // Inside the 8px threshold a press is still a click: no ghost yet.
      fireEvent.pointerMove(window, { pointerId: 1, clientX: 14, clientY: 14 });
      expect(document.querySelector(".craft-ghost")).toBeNull();
      // Past the threshold the ghost shows at the pointer, on `translate`.
      fireEvent.pointerMove(window, { pointerId: 1, clientX: 60, clientY: 60 });
      const ghost = document.querySelector(".craft-ghost") as HTMLElement | null;
      expect(ghost).not.toBeNull();
      expect(ghost?.style.translate).toBe("60px 60px");
      expect(ghost?.style.left).toBe("");
      expect(ghost?.style.top).toBe("");
      // Another move rides the frame tick: the write lands on flush, still never `left`/`top`.
      fireEvent.pointerMove(window, { pointerId: 1, clientX: 90, clientY: 40 });
      expect(frames.size).toBe(1);
      flushFrames();
      const moved = document.querySelector(".craft-ghost") as HTMLElement | null;
      expect(moved).toBe(ghost);
      expect(moved?.style.translate).toBe("90px 40px");
      expect(moved?.style.left).toBe("");
      expect(moved?.style.top).toBe("");
      fireEvent.pointerUp(window, { pointerId: 1, clientX: 90, clientY: 40 });
    } finally {
      restore();
    }
    // Release still drops as before.
    expect(screen.getByLabelText("Heal your hero 1 under When cast")).toBeInTheDocument();
    expect(screen.getByTestId("craft-points")).toHaveTextContent("9/10 pts");
  });
});

// #8299: the palette ghost rides the frame tick, not a render per move: many moves in one frame
// schedule one write and no commit, and the flush lands on the latest pointer.
describe("#8299 the palette ghost rides the frame tick", () => {
  function dragPalette(): void {
    const palette = screen.getByRole("button", { name: /^Heal your hero ·/ });
    fireEvent.pointerDown(palette, { pointerType: "mouse", pointerId: 1, clientX: 10, clientY: 10 });
    // Past the 8px threshold the lift renders once and shows the ghost at the pointer.
    fireEvent.pointerMove(window, { pointerId: 1, clientX: 60, clientY: 60 });
    const ghost = document.querySelector(".craft-ghost") as HTMLElement | null;
    expect(ghost).not.toBeNull();
    expect(ghost?.style.translate).toBe("60px 60px");
  }

  it("#8299 thirty palette moves coalesce into one frame write, and the latest wins", () => {
    let commits = 0;
    const props = editorProps({ options: [presetOption(spellPreset(), 0)] });
    render(
      <Profiler
        id="craft-editor"
        onRender={() => {
          commits += 1;
        }}
      >
        <CraftEditor pending={props.pending} onAction={props.onAction} />
      </Profiler>,
    );
    dragPalette();
    commits = 0;

    // Thirty moves in one frame: one frame scheduled, no commit between moves.
    for (let step = 1; step <= 30; step += 1) {
      fireEvent.pointerMove(window, { pointerId: 1, clientX: 60 + step, clientY: 60 + step });
    }
    expect(frames.size).toBe(1);
    expect(commits).toBe(0);
    flushFrames();
    expect(frames.size).toBe(0);

    // The tick wrote the latest pointer straight to the ghost, with no render between.
    const ghost = document.querySelector(".craft-ghost") as HTMLElement | null;
    expect(ghost).not.toBeNull();
    expect(ghost?.style.translate).toBe("90px 90px");
    expect(ghost?.style.left).toBe("");
    expect(ghost?.style.top).toBe("");
    expect(commits).toBe(0);
  });

  it("#8299 without a frame clock palette moves still land on the latest pointer, with no render", () => {
    let commits = 0;
    const props = editorProps({ options: [presetOption(spellPreset(), 0)] });
    render(
      <Profiler
        id="craft-editor"
        onRender={() => {
          commits += 1;
        }}
      >
        <CraftEditor pending={props.pending} onAction={props.onAction} />
      </Profiler>,
    );
    const frame = window.requestAnimationFrame;
    const cancel = window.cancelAnimationFrame;
    Object.defineProperty(window, "requestAnimationFrame", { value: undefined, configurable: true, writable: true });
    Object.defineProperty(window, "cancelAnimationFrame", { value: undefined, configurable: true, writable: true });
    try {
      dragPalette();
      commits = 0;

      for (let step = 1; step <= 10; step += 1) {
        fireEvent.pointerMove(window, { pointerId: 1, clientX: 60 + step, clientY: 60 + step });
      }
      const ghost = document.querySelector(".craft-ghost") as HTMLElement | null;
      expect(ghost?.style.translate).toBe("70px 70px");
      expect(commits).toBe(0);
    } finally {
      Object.defineProperty(window, "requestAnimationFrame", { value: frame, configurable: true, writable: true });
      Object.defineProperty(window, "cancelAnimationFrame", { value: cancel, configurable: true, writable: true });
    }
  });

  it("#8299 a cancelled palette drag drops the pending frame, and the next click still runs", () => {
    const props = editorProps({ options: [presetOption(spellPreset(), 0)] });
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);
    dragPalette();
    fireEvent.pointerMove(window, { pointerId: 7, clientX: 61, clientY: 61 });
    fireEvent.pointerMove(window, { pointerId: 1, clientX: 90, clientY: 40 });
    expect(frames.size).toBe(1);
    fireEvent.pointerCancel(window, { pointerId: 1, clientX: 90, clientY: 40 });
    expect(frames.size).toBe(0);
    expect(() => flushFrames()).not.toThrow();
    expect(document.querySelector(".craft-ghost")).toBeNull();

    // The next click is not swallowed: the effect snaps under the hat.
    fireEvent.click(screen.getByRole("button", { name: /^Heal your hero ·/ }));
    expect(screen.getByLabelText("Heal your hero 1 under When cast")).toBeInTheDocument();
  });

  it("#8299 a blurred window drops the pending frame and the palette drag", () => {
    const props = editorProps({ options: [presetOption(spellPreset(), 0)] });
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);
    dragPalette();
    fireEvent.pointerMove(window, { pointerId: 1, clientX: 90, clientY: 40 });
    expect(frames.size).toBe(1);
    act(() => {
      window.dispatchEvent(new Event("blur"));
    });
    expect(frames.size).toBe(0);
    expect(() => flushFrames()).not.toThrow();
    expect(document.querySelector(".craft-ghost")).toBeNull();
  });
});

// #552 (MN09, mobile): the card being crafted is read as any card is: a touch long-press on its face
// opens the inspect sheet, and crafts nothing.
describe("R880 the crafted card shows on a touch hold", () => {
  afterEach(() => {
    act(() => {
      closeInspect();
    });
    vi.useRealTimers();
  });

  it("R880 R2617000 a touch held on the preview face shows its preview while the finger is down and sends no answer", () => {
    vi.useFakeTimers();
    const props = editorProps();
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);
    const face = screen.getByTestId("craft-face");
    fireEvent.pointerDown(face, { pointerType: "touch", pointerId: 1, clientX: 10, clientY: 10 });
    act(() => {
      vi.advanceTimersByTime(LONG_PRESS_MS);
    });
    expect(screen.getByTestId(INSPECT_HOVER)).toHaveTextContent("Pure Closure");
    fireEvent.pointerUp(face, { pointerType: "touch", pointerId: 1 });
    expect(screen.queryByTestId(INSPECT_HOVER)).toBeNull();
    expect(props.onAction).not.toHaveBeenCalled();
  });
});

/** A Potion preset (Jazakus's frame): a Spell whose When cast deals 4, 4 of 4 points (R1563008). */
function potionPreset(): CraftRecipe {
  return {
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
}

function modeProps(
  mode: CraftMode | undefined,
  options: PendingOption[],
  budget: number,
  craftOffer?: CraftOffer,
): { pending: PendingPromptView; onAction: (body: ActionBody) => void } {
  const pending: PendingPromptView = { ...pendingForCraft(options, budget) };
  if (mode !== undefined) pending.craftMode = mode;
  if (craftOffer !== undefined) pending.craftOffer = craftOffer;
  return { pending, onAction: vi.fn() };
}

function typeCode(code: string): void {
  fireEvent.change(screen.getByTestId("craft-code"), { target: { value: code } });
}

// R3043000: the meter is the engine's budget for the prompt's mode, so the client restates none.
describe("R3043000 the points meter", () => {
  it("R3043000 shows Meditative #17's prompt 80% of the crafter's points and Scratch Pad's the whole", () => {
    // 6 + 6 − 1 = 11 points at cost 2: one over Meditative #17's 10, within Scratch Pad's 12.
    const eleven: CraftRecipe = { ...unitPreset(), attack: 6 };
    const free = editorProps({ options: [presetOption(eleven, 0)] });
    render(<CraftEditor pending={free.pending} onAction={free.onAction} />);
    expect(screen.getByTestId("craft-points")).toHaveTextContent("11/10 pts");
    expect(screen.getByTestId("prompt-submit").getAttribute("aria-disabled")).toBe("true");
    expect(screen.getByRole("status").textContent).toContain("over the budget of 10");
    cleanup();

    const scratch = modeProps("scratch", [presetOption(eleven, 0)], 2);
    render(<CraftEditor pending={scratch.pending} onAction={scratch.onAction} />);
    typeCode('card Unit "Pure Closure" {\n  stats(6, 6)\n}\n');
    expect(screen.getByTestId("craft-points")).toHaveTextContent("11/12 pts");
    expect(screen.getByTestId("prompt-submit").getAttribute("aria-disabled")).toBe("false");
    cleanup();

    // At cost 4: 18 of the crafter's 22.
    const dearest = modeProps(undefined, [presetOption({ ...unitPreset(), cost: 4, attack: 9, health: 10 }, 0)], 4);
    render(<CraftEditor pending={dearest.pending} onAction={dearest.onAction} />);
    expect(screen.getByTestId("craft-points")).toHaveTextContent("18/18 pts");
    expect(screen.getByTestId("prompt-submit").getAttribute("aria-disabled")).toBe("false");
  });
});

// Meditative+ #26 Scratch Pad (R1182002, R1563010): code typed as text.
describe("R1182002 R1563010 the from-scratch code editor", () => {
  it("R1182002 R1563010 opens as the empty card's code, with no suggestion, price, tooltip or refusal reason", () => {
    const props = modeProps("scratch", [presetOption(unitPreset(), 0), presetOption(spellPreset(), 1)], 2);
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    const modal = screen.getByTestId("prompt-modal");
    expect(modal.getAttribute("data-craft-mode")).toBe("scratch");
    expect(modal.getAttribute("aria-label")).toBe("Code a card from scratch");
    expect(screen.queryByTestId("craft-preset-0")).toBeNull();
    expect(screen.queryByLabelText("Suggestions")).toBeNull();
    expect(screen.queryByLabelText("Why this recipe is refused")).toBeNull();
    expect(screen.getByRole("navigation", { name: "Blocks" }).querySelectorAll("[title]")).toHaveLength(0);
    expect((screen.getByTestId("craft-code") as HTMLTextAreaElement).value).toBe(
      'card Unit "Pure Closure" {\n  stats(0, 1)\n}\n',
    );
    expect(screen.getByTestId("craft-points")).toHaveTextContent("0/12 pts");
    expect(screen.getByTestId("craft-loc")).toHaveTextContent("3/24 lines");
    // The blocks name themselves in the code's words and nothing more; a retired verb is no block.
    const names = within(screen.getByRole("navigation", { name: "Blocks" }));
    expect(names.getByRole("button", { name: "healYourHero" })).toBeInTheDocument();
    expect(names.getByRole("button", { name: "Taunt" })).toBeInTheDocument();
    expect(names.getByRole("button", { name: "cry" })).toBeInTheDocument();
    expect(names.queryByRole("button", { name: "gainArmor" })).toBeNull();
  });

  it("R1563010 the code typed is the card crafted, and Craft sends its recipe", () => {
    const props = modeProps("scratch", [presetOption(unitPreset(), 0)], 2);
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    typeCode('card Unit "Lazy Iterator" {\n  stats(3, 4)\n  keyword(Taunt)\n  cry {\n    damageTarget(2)\n  }\n}\n');
    // 3 + 4 − 1 + 2 (Taunt) + 2 = 10 of 12 points; 3 + 1 + 2 + 2 = 8 of 24 lines.
    expect(screen.getByTestId("craft-points")).toHaveTextContent("10/12 pts");
    expect(screen.getByTestId("craft-face")).toHaveTextContent("Lazy Iterator");
    expect(screen.getByTestId("prompt-submit").getAttribute("aria-disabled")).toBe("false");
    fireEvent.click(screen.getByTestId("prompt-submit"));
    expect(props.onAction).toHaveBeenCalledWith({
      type: "answer",
      choiceId: "ch-craft",
      selection: [
        {
          pick: "craft",
          recipe: {
            cost: 2,
            type: "Unit",
            adjective: "Lazy",
            noun: "Iterator",
            attack: 3,
            health: 4,
            keywords: [{ kind: "Taunt" }],
            echo: 0,
            hats: [{ hat: "cry", effects: [{ verb: "damageTarget", n: 2 }] }],
          },
        },
      ],
    });
  });

  it("R1563010 a syntax error names its line and keeps Craft off", () => {
    const props = modeProps("scratch", [presetOption(unitPreset(), 0)], 2);
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    typeCode('card Unit "Pure Closure" {\n  stats(3 4)\n}\n');
    expect(screen.getByTestId("craft-code-error")).toHaveTextContent("line 2");
    expect(screen.getByTestId("craft-code").getAttribute("aria-invalid")).toBe("true");
    expect(screen.getByTestId("prompt-submit").getAttribute("aria-disabled")).toBe("true");
    fireEvent.click(screen.getByTestId("prompt-submit"));
    expect(props.onAction).not.toHaveBeenCalled();
  });

  it("R1182002 Craft stays off while the engine refuses the card, with no reason shown", () => {
    const props = modeProps("scratch", [presetOption(unitPreset(), 0)], 2);
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    // A Spell with no When cast reads, but the engine refuses it.
    typeCode('card Spell "Pure Closure" {\n}\n');
    expect(screen.getByTestId("craft-code-error")).toBeEmptyDOMElement();
    expect(screen.getByTestId("prompt-submit").getAttribute("aria-disabled")).toBe("true");
    expect(screen.queryByLabelText("Why this recipe is refused")).toBeNull();
    fireEvent.click(screen.getByTestId("prompt-submit"));
    expect(props.onAction).not.toHaveBeenCalled();
  });

  it("R1563010 a block's name types itself at the caret", () => {
    const props = modeProps("scratch", [presetOption(unitPreset(), 0)], 2);
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    const area = screen.getByTestId("craft-code") as HTMLTextAreaElement;
    area.setSelectionRange(area.value.length, area.value.length);
    fireEvent.click(screen.getByRole("button", { name: "draw" }));
    expect(area.value.endsWith("}\ndraw()")).toBe(true);
  });

  it("R1182002 the face opens no glossary on a long-press", () => {
    vi.useFakeTimers();
    try {
      const props = modeProps("scratch", [presetOption(unitPreset(), 0)], 2);
      render(<CraftEditor pending={props.pending} onAction={props.onAction} />);
      const face = screen.getByTestId("craft-face");
      fireEvent.pointerDown(face, { pointerType: "touch", pointerId: 1, clientX: 10, clientY: 10 });
      act(() => {
        vi.advanceTimersByTime(LONG_PRESS_MS);
      });
      expect(screen.queryByTestId(INSPECT_SHEET)).toBeNull();
      expect(screen.queryByTestId(INSPECT_HOVER)).toBeNull();
      fireEvent.pointerUp(face, { pointerType: "touch", pointerId: 1 });
    } finally {
      vi.useRealTimers();
    }
  });
});

// Meditative+ #16 Jazakus and #16.1 Jazakus Prime (R1182000, R1182001, R1563008): the potion frame.
describe("R1182000 R1563008 the potion frame", () => {
  it("R1182000 R1563008 pins a Spell whose one hat is its When cast, with no type or hat palette", () => {
    const props = modeProps("potion", [presetOption(potionPreset(), 0)], 1);
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    const modal = screen.getByTestId("prompt-modal");
    expect(modal.getAttribute("data-craft-mode")).toBe("potion");
    expect(modal.getAttribute("aria-label")).toBe("Craft a Potion");
    expect(screen.queryByRole("button", { name: "Unit" })).toBeNull();
    expect(screen.queryByRole("region", { name: "Hats" })).toBeNull();
    expect(screen.queryByRole("group", { name: "Attack" })).toBeNull();
    expect(screen.getByLabelText("When cast hat")).toBeInTheDocument();
    expect(screen.queryByLabelText("Remove When cast hat")).toBeNull();
    expect(screen.getByTestId("craft-points")).toHaveTextContent("4/4 pts");
    expect(screen.getByTestId("craft-face")).toHaveTextContent("Pure Closure Potion");
    expect(screen.getByTestId("craft-preset-0")).toHaveTextContent("Pure Closure");
  });

  it("R1182000 R1563008 a palette block snaps under the When cast, and Craft sends the framed recipe", () => {
    const props = modeProps("potion", [presetOption(potionPreset(), 0)], 1);
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    fireEvent.click(screen.getByRole("button", { name: /^Heal your hero ·/ }));
    expect(screen.getByLabelText("Heal your hero 1 under When cast")).toBeInTheDocument();
    expect(screen.getByTestId("craft-points")).toHaveTextContent("5/4 pts");
    expect(screen.getByTestId("prompt-submit").getAttribute("aria-disabled")).toBe("true");
    expect(screen.getByRole("status").textContent).toContain("over the budget of 4");

    fireEvent.click(screen.getByLabelText("Remove Heal your hero 1"));
    fireEvent.click(screen.getByTestId("prompt-submit"));
    expect(props.onAction).toHaveBeenCalledWith({
      type: "answer",
      choiceId: "ch-craft",
      selection: [{ pick: "craft", recipe: potionPreset() }],
    });
  });

  it("R1182001 R1563008 a HUGE Potion has five times a Potion's points", () => {
    const huge: CraftRecipe = { ...potionPreset(), cost: 3, frame: "hugePotion" };
    const props = modeProps("hugePotion", [presetOption(huge, 0)], 3);
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    expect(screen.getByTestId("prompt-modal").getAttribute("aria-label")).toBe("Craft a HUGE Potion");
    expect(screen.getByTestId("craft-points")).toHaveTextContent("4/20 pts");
    expect(screen.getByTestId("craft-face")).toHaveTextContent("HUGE Pure Closure Potion");
  });

  it("R1563008 the editor's verdict is the prompt's: a Unit is no Potion", () => {
    const unit: CraftRecipe = { ...potionPreset(), type: "Unit", attack: 1, health: 1 };
    const props = modeProps("potion", [presetOption(unit, 0)], 1);
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    expect(screen.getByTestId("prompt-submit").getAttribute("aria-disabled")).toBe("true");
    expect(screen.getByRole("status").textContent).toContain("a Potion is a Spell");
  });
});

// R1563007: a craft prompt offers four keywords, two hats and three effects, Kazakus's way.
describe("R1563007 the palette is the prompt's offer", () => {
  const offer: CraftOffer = {
    keywords: ["Taunt", "Rush", "Lifesteal", "Armor"],
    hats: ["cry", "death"],
    verbs: ["damageTarget", "healYourHero", "draw"],
  };

  function names(section: string): (string | undefined)[] {
    return within(screen.getByRole("region", { name: section }))
      .getAllByRole("button")
      .map((button) => button.textContent?.split(" · ")[0]);
  }

  it("R1563007 shows only the offered keywords, hats and effects", () => {
    const props = modeProps(undefined, [presetOption(unitPreset(), 0)], 2, offer);
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    expect(names("Keywords")).toEqual(["Taunt", "Rush", "Lifesteal", "Armor"]);
    expect(names("Hats")).toEqual(["Cry", "Death"]);
    expect(names("Effects")).toEqual(["Deal damage to a target", "Heal your hero", "Draw cards"]);
  });

  it("R1563007 a block the offer lacks turns Craft off, as the engine refuses it", () => {
    const outside: CraftRecipe = {
      ...unitPreset(),
      attack: 1,
      health: 1,
      hats: [{ hat: "cry", effects: [{ verb: "damageEnemyHero", n: 1 }] }],
    };
    const props = modeProps(undefined, [presetOption(outside, 0)], 2, offer);
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    expect(screen.getByTestId("prompt-submit").getAttribute("aria-disabled")).toBe("true");
    expect(screen.getByRole("status").textContent).toContain("was not offered");
  });

  it("R1563009 with no offer, Gain Armor is still no block", () => {
    const props = editorProps({ options: [presetOption(spellPreset(), 0)] });
    render(<CraftEditor pending={props.pending} onAction={props.onAction} />);

    expect(screen.queryByRole("button", { name: /^Gain Armor ·/ })).toBeNull();
    expect(screen.getByRole("button", { name: /^Heal your hero ·/ })).toBeInTheDocument();
  });
});

// #4294: every web craft test above feeds a hand-written prompt. These drive the real engine (WebAssembly)
// as a player does: the card is played in a sandbox game, and the prompt `viewFor` redacts for its holder
// goes through Prompt into the editor, so the chain engine presets → `option_view`'s `recipe` → wire →
// Prompt → CraftEditor → the answer sent is proven whole (R97: only p1's own view is rendered).

/** Meditative #17 True Craft a Card: a `number` prompt for the cost, then the craft prompt with no mode. */
const TRUE_CRAFT = "meditative-017";
/** Meditative+ #16 Jazakus: its Cry opens a `potion` craft prompt (R1182000). */
const JAZAKUS = "meditativeplus-016";
/** Meditative+ #16.1 Jazakus Prime: its Cry opens a `hugePotion` craft prompt (R1182001). */
const JAZAKUS_PRIME = "meditativeplus-016-1";
/** Meditative+ #26 Scratch Pad: a cost, then a `scratch` craft prompt (R1182002). */
const SCRATCH_PAD = "meditativeplus-026";
/** More than the setup's mulligans and the prompts they open ever take. */
const SETUP_STEPS_MAX = 40;

const port = realPort();

type LiveCraft = { view(): PlayerView; answers(): ActionBody[]; act(body: ActionBody): void };

/** A sandbox game at p1's main phase with full mana, `defId` spawned into p1's hand and played. */
function castInSandbox(defId: string, radiant: boolean): LiveCraft {
  const cheap = devDeck("cheap20");
  let state = port.beginGame(
    port.createGame({ seed: "r1563007-live-craft", decks: [cheap, cheap], sandbox: true } as Parameters<typeof port.createGame>[0]),
  ).state;
  let nonce = 0;
  const raw = (player: PlayerId, body: ActionBody): void => {
    nonce += 1;
    const result = port.reduce(state, { ...body, playerId: player, nonce: `r1563007-${String(nonce)}` } as Action);
    if (result.error !== undefined) throw new Error(`${player} ${body.type}: ${result.error}`);
    state = result.state;
  };
  const actor = (): PlayerId | undefined =>
    (["p1", "p2"] as const).find((p) => port.legalActions(state, p).some((a) => a.type !== "concede" && a.type !== "offerDraw"));
  for (let step = 0; step < SETUP_STEPS_MAX; step += 1) {
    const v = port.viewFor(state, "p1");
    if (v.active === "p1" && v.phase === "main" && v.pending === null) break;
    const who = actor();
    if (who === undefined) break;
    const legal = port.legalActions(state, who);
    const hand = port.viewFor(state, who).you.hand;
    if (legal.some((a) => a.type === "mulligan")) raw(who, { type: "mulligan", keep: Array.isArray(hand) ? hand.map((c) => c.instanceId) : [] });
    else raw(who, legal.find((a) => a.type === "answer") ?? { type: "endTurn" });
  }
  const sandbox = (op: unknown): void => raw("p1", { type: "sandbox", op } as unknown as ActionBody);
  sandbox({ kind: "setMana", player: "p1", current: SANDBOX_MANA_MAX, max: SANDBOX_MANA_MAX });
  sandbox({ kind: "spawn", player: "p1", defId, ...(radiant ? { radiant: true } : {}), to: { zone: "hand" } });
  const hand = port.viewFor(state, "p1").you.hand;
  const card = Array.isArray(hand) ? hand.find((c) => c.defId === defId) : undefined;
  const play = port.legalActions(state, "p1").find((a) => a.type === "play" && a.instanceId === card?.instanceId && a.faceDown === undefined);
  if (play === undefined) throw new Error(`no play of ${defId}`);
  raw("p1", play);
  return {
    view: () => port.viewFor(state, "p1"),
    answers: () => port.legalActions(state, "p1").filter((a) => a.type === "answer"),
    act: (body) => raw("p1", body),
  };
}

/** Answers the cost prompt (True Craft's, Scratch Pad's) with `cost`. */
function answerCost(game: LiveCraft, cost: number): void {
  const want = JSON.stringify([{ pick: "mode", option: String(cost) }]);
  const answer = game.answers().find((a) => a.type === "answer" && JSON.stringify(a.selection) === want);
  if (answer === undefined) throw new Error(`no cost ${String(cost)} answer`);
  game.act(answer);
}

/** p1's open craft prompt, as its view carries it. */
function craftPrompt(view: PlayerView): PendingPromptView {
  const pending = view.pending;
  if (pending === null || !pending.forYou || pending.kind !== "craft") throw new Error("no craft prompt is open for p1");
  return pending;
}

/** Every preset of the live prompt is a suggestion under its heading, and Craft after it sends its recipe. */
function expectSuggestions(view: PlayerView, where: string): void {
  const pending = craftPrompt(view);
  expect(pending.options.length, where).toBeGreaterThan(0);
  const onAction = vi.fn();
  render(<Prompt view={view} onAction={onAction} />);
  const row = screen.getByLabelText("Suggestions");
  expect(within(row).getByRole("heading", { name: "Suggestions" }), where).toBeInTheDocument();
  pending.options.forEach((option, index) => {
    expect(option.recipe, `${where}: preset ${String(index)}'s recipe`).toBeDefined();
    fireEvent.click(within(row).getByTestId(`craft-preset-${String(index)}`));
    fireEvent.click(screen.getByTestId("prompt-submit"));
    expect(onAction, `${where}: preset ${String(index)}`).toHaveBeenLastCalledWith({
      type: "answer",
      choiceId: pending.choiceId,
      selection: [{ pick: "craft", recipe: option.recipe }],
    });
  });
  cleanup();
}

describe("R1563007 the live prompt's presets are its suggestions (#4294)", () => {
  it("R1563007 every cost and face of True Craft a Card, Jazakus and Jazakus Prime: viewFor's presets are suggestions that load and send their recipe", () => {
    const costs = castInSandbox(TRUE_CRAFT, false).answers().length;
    expect(costs).toBeGreaterThanOrEqual(1);
    for (const radiant of [false, true]) {
      for (let cost = 0; cost < costs; cost += 1) {
        const game = castInSandbox(TRUE_CRAFT, radiant);
        answerCost(game, cost);
        expect(craftPrompt(game.view()).budget).toBe(cost);
        expectSuggestions(game.view(), `True Craft cost ${String(cost)} radiant ${String(radiant)}`);
      }
    }
    for (const [defId, mode] of [
      [JAZAKUS, "potion"],
      [JAZAKUS_PRIME, "hugePotion"],
    ] as const) {
      const view = castInSandbox(defId, false).view();
      expect(craftPrompt(view).craftMode).toBe(mode);
      expectSuggestions(view, defId);
    }
  });

  it("R1182002 Scratch Pad's live prompt keeps its presets for the AI and shows no suggestion", () => {
    const game = castInSandbox(SCRATCH_PAD, false);
    answerCost(game, 2);
    const view = game.view();
    const pending = craftPrompt(view);
    expect(pending.craftMode).toBe("scratch");
    expect(pending.options.length).toBeGreaterThan(0);

    render(<Prompt view={view} onAction={vi.fn()} />);
    expect(screen.getByTestId("prompt-modal")).toHaveAttribute("data-craft-mode", "scratch");
    expect(screen.queryByLabelText("Suggestions")).toBeNull();
    expect(screen.queryAllByTestId(/^craft-preset-/)).toHaveLength(0);
  });
});
