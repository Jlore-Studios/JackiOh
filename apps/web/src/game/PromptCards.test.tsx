// The prompt pickers that offer cards (a mulligan, a Discover, a card from hand) draw each option as
// the card's face, with the same hover preview the hand has. The picking itself is Prompt.test.tsx's:
// the option is the `prompt-option-<key>` button, and a click picks it.

import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { CATALOG } from "@jackioh/cards";
import { fillParams, type ActionBody, type PlayerView } from "@jackioh/shared";

import type { FaceCall } from "../wire/generated/FaceCall.ts";

import { CARD_SETTINGS_DEFAULTS, INSPECT_HOVER, closeInspect, writeCardSettings } from "../cards/index.ts";
import { HOVER_DELAY_MS } from "../cards/inspect/constants.ts";
import { inLanguage, resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { setMarkOf } from "../cards/setMark.ts";
import type { Interaction } from "./actions.ts";
import { CatalogContext, lookupFromDefs } from "./catalog.ts";
import { modeText } from "./modeText.ts";
import Prompt from "./Prompt.tsx";
import { baseView, card, emptySide, pendingFor } from "../test/fixtures.ts";

afterEach(() => {
  act(() => {
    closeInspect();
  });
  cleanup();
  vi.useRealTimers();
  writeCardSettings(CARD_SETTINGS_DEFAULTS);
  faceCalls.length = 0;
  resetLocaleForTests();
});

const lookup = lookupFromDefs(CATALOG);

function nameOf(defId: string): string {
  const def = CATALOG[defId];
  if (def === undefined) throw new Error(`the catalog has no ${defId}`);
  return def.name;
}

/** A face's printed text as a card prints it: its declared numbers filled in (B3.4 rule 5, R280). */
function printedText(defId: string, face: "base" | "radiant"): string {
  const def = CATALOG[defId];
  if (def === undefined) throw new Error(`the catalog has no ${defId}`);
  return fillParams(def, face);
}

/** The printed price a face's gem shows for a card with no live cost (a Discover option). */
function costOf(defId: string): string {
  const cost = CATALOG[defId]?.cost;
  return typeof cost === "number" || typeof cost === "string" ? String(cost) : String(cost?.base);
}

function renderPrompt(view: PlayerView, onAction = vi.fn()): void {
  render(
    <CatalogContext.Provider value={lookup}>
      <Prompt view={view} onAction={onAction} />
    </CatalogContext.Provider>,
  );
}

/** Every `face` call an open picker made since the calls were last cleared, in order. */
const faceCalls = vi.hoisted(() => [] as FaceCall[]);

vi.mock("../wasm/index.ts", async (importOriginal) => {
  const real = await importOriginal<typeof import("../wasm/index.ts")>();
  return {
    ...real,
    face: (request: FaceCall) => {
      faceCalls.push(request);
      return real.face(request);
    },
  };
});

const DISCOVER = ["core-043", "core-055", "core-066"] as const;

function discoverView(): PlayerView {
  return baseView({
    you: emptySide("p1", { hand: [card({ instanceId: "h1", defId: "core-002" })] }),
    opponent: emptySide("p2", { hand: { count: 3 } }),
    pending: pendingFor(
      "discover",
      DISCOVER.map((defId) => ({ key: `mode:${defId}`, label: defId, defId })),
    ),
  });
}

describe("card options are card faces", () => {
  it("B42 each Discover option draws the full face of its card, named, with art, and no text square", () => {
    renderPrompt(discoverView());
    for (const defId of DISCOVER) {
      const option = screen.getByTestId(`prompt-option-mode:${defId}`);
      const face = option.querySelector(".cf-option > .cf");
      expect(face, defId).not.toBeNull();
      expect(face?.getAttribute("data-layout"), defId).toBe("full");
      expect(face?.querySelector(".card-name")?.textContent, defId).toBe(nameOf(defId));
      expect(face?.querySelector(".cf-art"), defId).not.toBeNull();
      expect(option.querySelector(".prompt-card-name"), defId).toBeNull();
      expect(option.getAttribute("aria-label"), defId).toBe(`${nameOf(defId)}, costs (${costOf(defId)})`);
    }
  });

  it("B42 a mulligan's options are the faces of the hand cards they name", () => {
    const view = baseView({
      you: emptySide("p1", {
        hand: [card({ instanceId: "h1", defId: "core-002" }), card({ instanceId: "h2", defId: "core-019" })],
      }),
      opponent: emptySide("p2", { hand: { count: 3 } }),
      pending: pendingFor(
        "mulligan",
        [
          { key: "h1", label: "One", instanceId: "h1" },
          { key: "h2", label: "Two", instanceId: "h2" },
        ],
        { min: 0, max: 2, prompt: "Keep which cards?" },
      ),
    });
    renderPrompt(view);
    const names = ["h1", "h2"].map(
      (key) => screen.getByTestId(`prompt-option-${key}`).querySelector(".cf .card-name")?.textContent,
    );
    expect(names).toEqual([nameOf("core-002"), nameOf("core-019")]);
  });

  // Open kept: R9 names the cards kept, and Hearthstone keeps the hand until a card is marked.
  it("a mulligan's options show each card's live cost, open kept, and say Keep or Redraw", () => {
    const onAction = vi.fn();
    const view = baseView({
      you: emptySide("p1", {
        hand: [card({ instanceId: "h1", defId: "core-002", cost: 0 }), card({ instanceId: "h2", defId: "core-019", cost: 5 })],
      }),
      opponent: emptySide("p2", { hand: { count: 3 } }),
      pending: pendingFor(
        "mulligan",
        [
          { key: "h1", label: "One", instanceId: "h1" },
          { key: "h2", label: "Two", instanceId: "h2" },
        ],
        { min: 0, max: 2, prompt: "Keep which cards?" },
      ),
    });
    renderPrompt(view, onAction);
    const option = (key: string): HTMLElement => screen.getByTestId(`prompt-option-${key}`);

    expect(option("h1").querySelector(".cost-gem")?.getAttribute("data-cost")).toBe("0");
    expect(option("h2").querySelector(".cost-gem")?.getAttribute("data-cost")).toBe("5");
    expect(option("h2").getAttribute("aria-label")).toBe(`${nameOf("core-019")}, costs (5)`);

    for (const key of ["h1", "h2"]) {
      expect(option(key)).toHaveAttribute("aria-pressed", "true");
      expect(option(key)).toHaveAttribute("data-verdict", "keep");
      expect(option(key).querySelector(".prompt-card-verdict")?.textContent).toBe("Keep");
    }

    fireEvent.click(option("h2"));
    expect(option("h2")).toHaveAttribute("aria-pressed", "false");
    expect(option("h2")).toHaveAttribute("data-verdict", "redraw");
    expect(option("h2").querySelector(".prompt-card-verdict")?.textContent).toBe("Redraw");

    fireEvent.click(screen.getByTestId("prompt-submit"));
    expect(onAction).toHaveBeenCalledWith({ type: "mulligan", keep: ["h1"] });
  });

  it("Confirm on an untouched mulligan keeps the whole hand", () => {
    const onAction = vi.fn();
    const view = baseView({
      you: emptySide("p1", {
        hand: [card({ instanceId: "h1", defId: "core-002" }), card({ instanceId: "h2", defId: "core-019" })],
      }),
      opponent: emptySide("p2", { hand: { count: 3 } }),
      pending: pendingFor(
        "mulligan",
        [
          { key: "h1", label: "One", instanceId: "h1" },
          { key: "h2", label: "Two", instanceId: "h2" },
        ],
        { min: 0, max: 2 },
      ),
    });
    renderPrompt(view, onAction);
    fireEvent.click(screen.getByTestId("prompt-submit"));
    expect(onAction).toHaveBeenCalledWith({ type: "mulligan", keep: ["h1", "h2"] });
  });

  it("mulligan Ready answers when met and stays silent short of its minimum", () => {
    const onAction = vi.fn();
    const view = baseView({
      you: emptySide("p1", {
        hand: [card({ instanceId: "h1", defId: "core-002" }), card({ instanceId: "h2", defId: "core-019" })],
      }),
      opponent: emptySide("p2", { hand: { count: 3 } }),
      pending: pendingFor(
        "mulligan",
        [
          { key: "h1", label: "One", instanceId: "h1" },
          { key: "h2", label: "Two", instanceId: "h2" },
        ],
        { min: 2, max: 2, prompt: "Keep which cards?" },
      ),
    });
    render(
      <CatalogContext.Provider value={lookup}>
        <Prompt view={view} onAction={onAction} />
      </CatalogContext.Provider>,
    );
    const ready = screen.getByTestId("prompt-submit");
    expect(ready).toHaveTextContent("Ready");
    expect(ready).toHaveAttribute("aria-disabled", "false");
    expect(ready.getAttribute("title")).toBeNull();

    // One short of the minimum: a live mulligan draws no count line, so Ready stays silent.
    fireEvent.click(screen.getByTestId("prompt-option-h2"));
    expect(ready).toHaveAttribute("aria-disabled", "true");
    expect(document.querySelector(".prompt-count")).toBeNull();
    expect(ready.getAttribute("title")).toBeNull();
    expect(ready.getAttribute("aria-describedby")).toBeNull();
    fireEvent.click(ready);
    expect(onAction).not.toHaveBeenCalled();

    fireEvent.click(screen.getByTestId("prompt-option-h2"));
    expect(ready).toHaveAttribute("aria-disabled", "false");
    fireEvent.click(ready);
    expect(onAction).toHaveBeenCalledWith({ type: "mulligan", keep: ["h1", "h2"] });
  });

  it("a Discover has no verdicts: nothing is picked before the player picks", () => {
    renderPrompt(discoverView());
    for (const defId of DISCOVER) {
      const option = screen.getByTestId(`prompt-option-mode:${defId}`);
      expect(option).toHaveAttribute("aria-pressed", "false");
      expect(option).not.toHaveAttribute("data-verdict");
    }
  });

  it("resting a mouse on an option previews the card, and a click still picks it", () => {
    vi.useFakeTimers();
    const onAction = vi.fn();
    renderPrompt(discoverView(), onAction);
    const option = screen.getByTestId("prompt-option-mode:core-055");
    fireEvent.pointerEnter(option, { pointerType: "mouse" });
    act(() => {
      vi.advanceTimersByTime(HOVER_DELAY_MS);
    });
    expect(screen.getByTestId(INSPECT_HOVER).querySelector(".card-name")?.textContent).toBe(nameOf("core-055"));

    fireEvent.pointerLeave(option, { pointerType: "mouse" });
    fireEvent.click(option);
    expect(onAction).toHaveBeenCalledTimes(1);
  });
});

describe("R831004: #82 KY's Trial's first Discover offers sets", () => {
  /** The chooser's view as `viewFor` builds it: each option a set, keyed `mode:<set>`, labeled with it. */
  const SETS = ["Core", "Classic+", "Meditative"] as const;

  function setView(): PlayerView {
    return baseView({
      you: emptySide("p1", { hand: [card({ instanceId: "h1", defId: "core-002" })] }),
      opponent: emptySide("p2", { hand: { count: 3 } }),
      pending: pendingFor(
        "mode",
        SETS.map((set) => ({ key: `mode:${set}`, label: set })),
        { prompt: "KY's Trial: Discover a set" },
      ),
    });
  }

  it("R831004 draws each set's mark beside its name, and picking one answers with that set", () => {
    const onAction = vi.fn();
    renderPrompt(setView(), onAction);
    // A short `mode` prompt is drawn as a Discover pop-up, which is where e2e spec 17 looks for it.
    expect(screen.getByTestId("prompt-modal")).toHaveAttribute("data-prompt-kind", "discover");
    for (const set of SETS) {
      const option = screen.getByTestId(`prompt-option-mode:${set}`);
      expect(option).toHaveAttribute("data-set", set);
      expect(option.querySelector("img.prompt-set-mark")?.getAttribute("src")).toBe(setMarkOf(set).src);
      expect(option.textContent).toContain(set);
    }
    fireEvent.click(screen.getByTestId("prompt-option-mode:Classic+"));
    expect(onAction).toHaveBeenCalledWith(
      expect.objectContaining({ type: "answer", selection: [{ pick: "mode", option: "Classic+" }] }),
    );
  });

  it("R831004 an option that names no set draws no mark", () => {
    renderPrompt(
      baseView({
        you: emptySide("p1", { hand: [card({ instanceId: "h1", defId: "core-002" })] }),
        opponent: emptySide("p2", { hand: { count: 3 } }),
        pending: pendingFor("mode", [{ key: "mode:left", label: "Left" }, { key: "mode:right", label: "Right" }], { prompt: "Choose" }),
      }),
    );
    expect(screen.getByTestId("prompt-option-mode:left").querySelector("img.prompt-set-mark")).toBeNull();
    expect(screen.getByTestId("prompt-option-mode:left")).not.toHaveAttribute("data-set");
  });
});

describe("R247: #82 KY's Trial's Discover offers numbers", () => {
  /**
   * The chooser's view exactly as `viewFor` builds it for #82 (the "R247 …" test beside its script,
   * crates/cards/src/scripts/core/c082_kys_trial.rs).
   */
  const NUMBERS = ["17", "42", "88"] as const;

  function trialView(): PlayerView {
    return baseView({
      you: emptySide("p1", { hand: [card({ instanceId: "h1", defId: "core-002" })] }),
      opponent: emptySide("p2", { hand: { count: 3 } }),
      pending: pendingFor(
        "discover",
        NUMBERS.map((n) => ({ key: `mode:${n}`, label: n })),
        { prompt: "KY's Trial: Discover a number" },
      ),
    });
  }

  /** The cards those numbers name, which the picker must not show. */
  const NAMED = NUMBERS.map((n) => Object.values(CATALOG).find((def) => def.index === n)?.name ?? n);

  it("R247 draws each option as its number on a card back, with no face, name or text of the card it names", () => {
    renderPrompt(trialView());
    const modal = screen.getByTestId("prompt-modal");
    expect(modal).toHaveAttribute("data-prompt-kind", "discover");
    for (const n of NUMBERS) {
      const option = screen.getByTestId(`prompt-option-mode:${n}`);
      expect(option).toHaveAttribute("data-number", n);
      expect(option.querySelector(".prompt-number-value")?.textContent).toBe(n);
      expect(option.querySelector(".cf-back")).not.toBeNull();
      expect(option.querySelector(".cf"), n).toBeNull();
      expect(option.querySelector(".card-name"), n).toBeNull();
      expect(option.getAttribute("aria-label")).toBe(`Number ${n}`);
    }
    for (const name of NAMED) expect(modal.textContent).not.toContain(name);
  });

  it("R247 a number opens no preview, and picking one answers with that number", () => {
    vi.useFakeTimers();
    const onAction = vi.fn();
    renderPrompt(trialView(), onAction);
    const option = screen.getByTestId("prompt-option-mode:42");
    fireEvent.pointerEnter(option, { pointerType: "mouse" });
    act(() => {
      vi.advanceTimersByTime(HOVER_DELAY_MS * 2);
    });
    expect(screen.queryByTestId(INSPECT_HOVER)).toBeNull();

    fireEvent.click(option);
    expect(onAction).toHaveBeenCalledWith({ type: "answer", choiceId: "ch1", selection: [{ pick: "mode", option: "42" }] });
  });

  it("R247 every other Discover still offers its cards' faces", () => {
    renderPrompt(discoverView());
    for (const defId of DISCOVER) {
      const option = screen.getByTestId(`prompt-option-mode:${defId}`);
      expect(option).not.toHaveAttribute("data-number");
      expect(option.querySelector(".cf .card-name")?.textContent).toBe(nameOf(defId));
    }
  });
});

describe("R1183005: Meditative+ #25 KY's Intuition's Discover offers code", () => {
  /**
   * The chooser's view as `viewFor` builds it for M+ #25 (crates/engine's `option_view`): each option
   * is a place in the offer, labeled with a card's code block.
   */
  const CODES = [
    'fn tech(radiant: bool) -> Script {\n    Script {\n        cry: Some(hook(move |_ctx| ...)),',
    "pub fn script() -> CardScripts {\n    let base = Script::default();",
    'fn bomb() -> Script {\n    heal(json_as(json!({ "target": { "of": "selfHero" } })))',
  ] as const;

  function codeView(): PlayerView {
    return baseView({
      you: emptySide("p1", { hand: [card({ instanceId: "h1", defId: "core-002" })] }),
      opponent: emptySide("p2", { hand: { count: 3 } }),
      pending: pendingFor(
        "discover",
        CODES.map((code, at) => ({ key: `mode:code-${at}`, label: code, code: true as const })),
        { prompt: "Discover a card by its code" },
      ),
    });
  }

  it("R1183005 draws each option as its code alone, with no face, name or preview", () => {
    vi.useFakeTimers();
    renderPrompt(codeView());
    const modal = screen.getByTestId("prompt-modal");
    expect(modal).toHaveAttribute("data-prompt-kind", "discover");
    CODES.forEach((code, at) => {
      const option = screen.getByTestId(`prompt-option-mode:code-${at}`);
      expect(option).toHaveAttribute("data-code", "true");
      // The code as written, its lines kept: never a sentence to translate.
      expect(option.querySelector("pre.prompt-code code")?.textContent).toBe(code);
      expect(option.querySelector(".cf"), code).toBeNull();
      expect(option.querySelector(".card-name"), code).toBeNull();
      fireEvent.pointerEnter(option, { pointerType: "mouse" });
      act(() => {
        vi.advanceTimersByTime(HOVER_DELAY_MS * 2);
      });
      expect(screen.queryByTestId(INSPECT_HOVER)).toBeNull();
    });
  });

  it("R1183005 picking a block answers with its place in the offer", () => {
    const onAction = vi.fn();
    renderPrompt(codeView(), onAction);
    fireEvent.click(screen.getByTestId("prompt-option-mode:code-1"));
    expect(onAction).toHaveBeenCalledWith({ type: "answer", choiceId: "ch1", selection: [{ pick: "mode", option: "code-1" }] });
  });
});

describe("R8688000 a place-keyed Discover (FvH #113 Ball Knower) draws its options as cards", () => {
  const UNITS = ["core-043", "core-055", "core-066"] as const;
  const PAST_ATTACK = 9;

  /** The view a Ball Knower offer reaches its chooser in: places for keys, each with its face; the middle one a past version's. */
  function placeView(): PlayerView {
    return baseView({
      you: emptySide("p1", { hand: [card({ instanceId: "h1", defId: "core-002" })] }),
      opponent: emptySide("p2", { hand: { count: 3 } }),
      pending: pendingFor(
        "discover",
        UNITS.map((defId, at) => {
          const def = CATALOG[defId];
          if (def === undefined) throw new Error(`the catalog has no ${defId}`);
          const face = at === 1 ? { ...def, base: { ...def.base, attack: PAST_ATTACK } } : def;
          return { key: `mode:offer-${at}`, label: def.name, defId, face };
        }),
        { prompt: "Discover a Unit, one of them from the past" },
      ),
    });
  }

  it("R8688000 draws each place as its card, the face's own stats over the catalog's", () => {
    renderPrompt(placeView());
    UNITS.forEach((defId, at) => {
      const option = screen.getByTestId(`prompt-option-mode:offer-${at}`);
      expect(option.querySelector(".cf"), defId).not.toBeNull();
      expect(option).toHaveAccessibleName(expect.stringContaining(nameOf(defId)));
      const attack = option.querySelector("[data-face-attack]")?.getAttribute("data-face-attack");
      expect(attack, defId).toBe(String(at === 1 ? PAST_ATTACK : CATALOG[defId]?.base.attack));
    });
  });

  it("R9534000 an option keyed by a past id prints its version after its name, and a place says none", () => {
    const [current, old] = UNITS;
    const OLD_KEY = `mode:${old}@v0.6.7b`;
    const view = placeView();
    renderPrompt({
      ...view,
      pending: pendingFor(
        "discover",
        [current, old].map((defId) => ({ key: defId === old ? OLD_KEY : `mode:${defId}`, label: nameOf(defId), defId, face: CATALOG[defId] })),
        { prompt: "Discover a card" },
      ),
    });
    expect(screen.getByTestId(`prompt-option-${OLD_KEY}`)).toHaveAccessibleName(expect.stringContaining(`${nameOf(old)} [v0.6.7b]`));
    expect(screen.getByTestId(`prompt-option-${OLD_KEY}`).querySelector(".card-name")).toHaveTextContent(`${nameOf(old)} [v0.6.7b]`);
    expect(screen.getByTestId(`prompt-option-mode:${current}`)).toHaveAccessibleName(expect.not.stringContaining("["));
  });

  it("R8688000 picking a card answers with its place in the offer", () => {
    const onAction = vi.fn();
    renderPrompt(placeView(), onAction);
    fireEvent.click(screen.getByTestId("prompt-option-mode:offer-1"));
    expect(onAction).toHaveBeenCalledWith({ type: "answer", choiceId: "ch1", selection: [{ pick: "mode", option: "offer-1" }] });
  });
});

describe("#492 one card picker, front and center, for every short choice", () => {
  const AURA = "core-084"; // Going Long, "2 embiggen 4" (Unbiased Immigration was until #8341 made it "1 embiggen 4")
  const APPROPRIATIONS = "classicplus-040"; // an X Spell with a "Choose one" of four

  function handView(defId: string, over: { cost?: number; embiggenCost?: number; radiant?: boolean } = {}): PlayerView {
    return baseView({
      you: emptySide("p1", { hand: [card({ instanceId: "h1", defId, ...over })] }),
      opponent: emptySide("p2", { hand: { count: 3 } }),
    });
  }

  function renderPlay(view: PlayerView, candidates: ActionBody[], onAction = vi.fn()): void {
    const interaction: Interaction = { stage: "playing", instanceId: "h1", candidates, picked: {} };
    render(
      <CatalogContext.Provider value={lookup}>
        <Prompt view={view} interaction={interaction} legal={candidates} onAction={onAction} />
      </CatalogContext.Provider>,
    );
  }

  const PRICES: ActionBody[] = [
    { type: "play", instanceId: "h1", zone: { row: "backrow", lane: 1 }, embiggen: false },
    { type: "play", instanceId: "h1", zone: { row: "backrow", lane: 1 }, embiggen: true },
  ];

  /** What a face's gem says, and the smaller price beside it, if any. */
  function gem(option: HTMLElement): { text: string; alt: string | null } {
    const copy = option.querySelector(".cost-gem")?.cloneNode(true) as Element | undefined;
    const alt = copy?.querySelector(".cf-cost-alt")?.textContent ?? null;
    copy?.querySelector(".cf-cost-alt")?.remove();
    return { text: (copy?.textContent ?? "").trim(), alt };
  }

  it("#492 the embiggen price is the card itself twice: at the price it shows in hand, and at its embiggen price", () => {
    const onAction = vi.fn();
    renderPlay(handView(AURA, { cost: 2, embiggenCost: 4 }), PRICES, onAction);

    const modal = screen.getByTestId("prompt-modal");
    expect(modal).toHaveAttribute("data-prompt-kind", "embiggen");
    expect(modal).toHaveAttribute("data-prompt-layout", "cards");
    expect(modal.querySelector(".prompt-title")).toBeNull();
    expect(modal.getAttribute("aria-label")).toBe(`${nameOf(AURA)}: Play the normal or the Embiggened version?`);

    const normal = screen.getByTestId("prompt-option-false");
    const bigger = screen.getByTestId("prompt-option-true");
    for (const option of [normal, bigger]) {
      expect(option.querySelector(".cf-option > .cf .card-name")?.textContent).toBe(nameOf(AURA));
      expect(option.querySelector(".card-text")?.textContent).toBe(printedText(AURA, "base"));
    }
    expect(gem(normal)).toEqual({ text: "2", alt: null });
    expect(normal.querySelector(".prompt-card-caption")?.textContent).toBe("NormalPay (2)");
    expect(normal.getAttribute("aria-label")).toBe(`Normal: ${nameOf(AURA)}, costs (2)`);
    expect(gem(bigger)).toEqual({ text: "4", alt: null });
    expect(bigger.querySelector(".prompt-card-caption")?.textContent).toBe("EmbiggenedPay (4)");
    expect(bigger.getAttribute("aria-label")).toBe(`Embiggened: ${nameOf(AURA)}, costs (4)`);

    fireEvent.click(bigger);
    expect(onAction).toHaveBeenCalledWith(PRICES[1]);
  });

  it("R9596000 a price's label is English whole where the language lacks its sentence", () => {
    const label = (words: Record<string, string>): string | null => {
      inLanguage("es", words, () => renderPlay(handView(AURA, { cost: 2, embiggenCost: 4 }), PRICES));
      const said = screen.getByTestId("prompt-option-true").getAttribute("aria-label");
      cleanup();
      return said;
    };
    const parts = { Embiggened: "Agrandada" };
    expect(label({ ...parts, "{name}, costs ({cost})": "{name}, cuesta ({cost})" })).toBe(`Agrandada: ${nameOf(AURA)}, cuesta (4)`);
    expect(label(parts)).toBe(`Embiggened: ${nameOf(AURA)}, costs (4)`);
  });

  it("R5109001 both cards print the Embiggened line by its premium, (+2), and under a discount the Embiggened card's gem is the view's embiggenCost", () => {
    // A discount of 3 on a 2 embiggen 4: the engine prices (0), and (0) plus the premium of 2.
    renderPlay(handView(AURA, { cost: 0, embiggenCost: 2 }), PRICES);
    const normal = screen.getByTestId("prompt-option-false");
    const bigger = screen.getByTestId("prompt-option-true");
    for (const option of [normal, bigger]) {
      const text = option.querySelector(".card-text")?.textContent ?? "";
      expect(text.split("\n").some((line) => line.startsWith("Embiggened (+2): "))).toBe(true);
      expect(text).not.toContain("Embiggened (4)");
    }
    expect(gem(normal)).toEqual({ text: "0", alt: null });
    expect(gem(bigger)).toEqual({ text: "2", alt: null });
    expect(bigger.querySelector(".prompt-card-caption-detail")?.textContent).toBe("Pay (2)");
  });

  it("#492 a Radiant card offers its Radiant face at both prices", () => {
    renderPlay(handView(AURA, { cost: 2, embiggenCost: 4, radiant: true }), PRICES);
    for (const key of ["false", "true"]) {
      const option = screen.getByTestId(`prompt-option-${key}`);
      expect(option.querySelector(".card-text")?.textContent).toBe(printedText(AURA, "radiant"));
    }
  });

  it("#492 under a discount both cards show the view's prices: cost on the Normal card, embiggenCost on the Embiggened one", () => {
    renderPlay(handView(AURA, { cost: 1, embiggenCost: 3 }), PRICES);
    const normal = screen.getByTestId("prompt-option-false");
    const bigger = screen.getByTestId("prompt-option-true");
    expect(gem(normal)).toEqual({ text: "1", alt: null });
    expect(normal.querySelector(".prompt-card-caption-detail")?.textContent).toBe("Pay (1)");
    expect(gem(bigger)).toEqual({ text: "3", alt: null });
    expect(bigger.querySelector(".cost-gem")).toHaveAttribute("data-tone", "down");
    expect(bigger.querySelector(".prompt-card-caption-detail")?.textContent).toBe("Pay (3)");
    expect(bigger.getAttribute("aria-label")).toBe(`Embiggened: ${nameOf(AURA)}, costs (3)`);
  });

  it("#492 R1181002: a premium only the Embiggened price pays lowers only the Embiggened card", () => {
    // A Radiant Mountaintop Garden's premium of (1) replaces the card's (2) (R5109000): 2 stays 2, and the
    // dearer price is 2 + 1. Only the view can say so.
    renderPlay(handView(AURA, { cost: 2, embiggenCost: 3 }), PRICES);
    expect(gem(screen.getByTestId("prompt-option-false"))).toEqual({ text: "2", alt: null });
    expect(gem(screen.getByTestId("prompt-option-true"))).toEqual({ text: "3", alt: null });
  });

  it("#492 under a surcharge the Embiggened card's gem shows the raised price", () => {
    renderPlay(handView(AURA, { cost: 3, embiggenCost: 5 }), PRICES);
    const bigger = screen.getByTestId("prompt-option-true");
    expect(gem(bigger)).toEqual({ text: "5", alt: null });
    expect(bigger.querySelector(".cost-gem")).toHaveAttribute("data-tone", "up");
    expect(bigger.querySelector(".prompt-card-caption-detail")?.textContent).toBe("Pay (5)");
  });

  it("#492 a card view without embiggenCost shows the printed embiggen price while the card stands at its printed price, and else claims none", () => {
    renderPlay(handView(AURA, { cost: 2 }), PRICES);
    expect(gem(screen.getByTestId("prompt-option-true"))).toEqual({ text: "4", alt: null });
    cleanup();

    renderPlay(handView(AURA, { cost: 1 }), PRICES);
    const bigger = screen.getByTestId("prompt-option-true");
    // CLAUDE.md rule 7: the client never works out a discounted embiggen price.
    expect(gem(bigger)).toEqual({ text: "?", alt: null });
    expect(bigger.querySelector(".prompt-card-caption-detail")?.textContent).toBe("Pay the Embiggened cost");
  });

  it("#492 a few X values are the card once per X, each captioned with its X", () => {
    const onAction = vi.fn();
    const candidates: ActionBody[] = [1, 2, 3].map((x) => ({ type: "play", instanceId: "h1", x }));
    renderPlay(handView(APPROPRIATIONS, { cost: 0 }), candidates, onAction);

    expect(screen.getByTestId("prompt-modal")).toHaveAttribute("data-prompt-kind", "x");
    for (const x of [1, 2, 3]) {
      const option = screen.getByTestId(`prompt-option-${String(x)}`);
      expect(option.querySelector(".cf .card-name")?.textContent).toBe(nameOf(APPROPRIATIONS));
      expect(option.querySelector(".prompt-card-caption")?.textContent).toBe(`X = ${String(x)}`);
      expect(option).not.toHaveAttribute("data-price");
    }
    fireEvent.click(screen.getByTestId("prompt-option-3"));
    expect(onAction).toHaveBeenCalledWith({ type: "play", instanceId: "h1", x: 3 });
  });

  it("R3135002 R4154105 R4666000 R5700000 R8341008 Appropriations' four options read their reach and numbers on both faces: field and hand at ⌊X/2⌋+1, X Books, (9X+5)% and 2X, then ⌊9X/4⌋, 3X−1, (20X+10)% and 5X+1", () => {
    const detail = (option: string, radiant: boolean): string | undefined => modeText(APPROPRIATIONS, option, radiant).detail;
    const where = "Your Units on the field and in your hand get";
    expect(detail("Military", false)).toBe(`${where} +(⌊X/2⌋+1) Attack and Rush.`);
    expect(detail("Education", false)).toBe("Shuffle X random Radiant Books into your deck. They have Cast on draw.");
    expect(detail("Culture", false)).toBe("Each card on your field, in your hand and in your deck has a (9X+5)% chance to become Radiant.");
    expect(detail("Healthcare", false)).toBe(`${where} +2X Health and Armor X.`);
    expect(detail("Military", true)).toBe(`${where} +⌊9X/4⌋ Attack and Rush.`);
    expect(detail("Education", true)).toBe("Shuffle 3X−1 random Radiant Books into your deck. They have Cast on draw.");
    expect(detail("Culture", true)).toBe("Each card on your field, in your hand and in your deck has a (20X+10)% chance to become Radiant.");
    expect(detail("Healthcare", true)).toBe(`${where} +(5X+1) Health and Armor 2X.`);
  });

  it("#492 a short Choose one, an embiggen price and a short X are the one card layout: cards in a row in the middle", () => {
    const modes = ["Military", "Education", "Culture", "Healthcare"];
    const pickers: [PlayerView, ActionBody[]][] = [
      [handView(APPROPRIATIONS), modes.map((mode): ActionBody => ({ type: "play", instanceId: "h1", x: 1, modes: [mode] }))],
      [handView(AURA, { cost: 2, embiggenCost: 4 }), PRICES],
      [handView(APPROPRIATIONS), [1, 2].map((x): ActionBody => ({ type: "play", instanceId: "h1", x }))],
    ];
    for (const [view, candidates] of pickers) {
      renderPlay(view, candidates);
      const modal = screen.getByTestId("prompt-modal");
      expect(modal).toHaveAttribute("data-prompt-layout", "cards");
      const row = screen.getByTestId("prompt-cards");
      expect(row.parentElement).toBe(modal);
      const options = screen.getAllByTestId(/^prompt-option-/);
      expect(options).toHaveLength(candidates.length);
      for (const option of options) {
        expect(option.parentElement).toBe(row);
        expect(option).toHaveClass("prompt-card");
      }
      cleanup();
    }
  });
});

describe("#4511 an open picker builds no option's face twice", () => {
  it("#4511 a board re-render that leaves the picker's options unchanged builds no option's face, and a language switch rebuilds every face", async () => {
    const view = discoverView();
    const tree = (
      <CatalogContext.Provider value={lookup}>
        <Prompt view={view} onAction={vi.fn()} />
      </CatalogContext.Provider>
    );
    const { rerender } = render(tree);
    for (const defId of DISCOVER) expect(screen.getByTestId(`prompt-option-mode:${defId}`)).toBeInTheDocument();
    const optionCalls = (defId: string): number =>
      faceCalls.filter((request) => request.call === "card" && request.source.defId === defId).length;
    for (const defId of DISCOVER) expect(optionCalls(defId)).toBeGreaterThan(0);
    faceCalls.length = 0;

    // A board re-render that leaves the picker's options unchanged (a hover, an animation step).
    rerender(
      <CatalogContext.Provider value={lookup}>
        <Prompt view={view} onAction={vi.fn()} />
      </CatalogContext.Provider>,
    );
    expect(faceCalls.filter((request) => request.call === "card")).toHaveLength(0);

    await act(async () => {
      await setLocale("zh-CN");
    });
    for (const defId of DISCOVER) expect(optionCalls(defId)).toBeGreaterThan(0);
  });
});
