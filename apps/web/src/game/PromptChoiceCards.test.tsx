// #2646: every choice of DISCOVER_OPTION_LIMIT options or fewer (R7962000: six) whose options name no card is a Discover
// of choice cards (ChoiceCard.tsx): each option drawn as a card with art, its label for a name and what
// it does as its text, and no cost, stats or card id. One test per picker the issue moves, each also
// rendered with one option past the limit, where the picker keeps its list. R2646000: an engine
// prompt's asking card, when the view names it, names the picker's dialog and gives each option its words.

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";

import { CATALOG } from "@jackioh/cards";
import { SHIPPED_SETS, fillParams, type ActionBody, type ActivationView, type PendingOption, type PendingView, type PlayerView } from "@jackioh/shared";

import { CARD_SETTINGS_DEFAULTS, INSPECT_HOVER, INSPECT_SHEET, closeInspect, writeCardSettings } from "../cards/index.ts";
import { HOVER_DELAY_MS, LONG_PRESS_MS } from "../cards/inspect/constants.ts";
import { stinkySubject } from "../cards/art/stinkyscape.ts";
import { setMarkOf } from "../cards/setMark.ts";
import { resetLocaleForTests, setLocale } from "../i18n/i18n.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import type { Interaction } from "./actions.ts";
import { CatalogContext, lookupFromDefs } from "./catalog.ts";
import { BADGE_BUBBLE_TESTID } from "./badgeBubble.tsx";
import { DISCOVER_OPTION_LIMIT } from "./contract.ts";
import { MODE_TEXT } from "./modeText.ts";
import Prompt from "./Prompt.tsx";
import { baseView, card, emptySide, faceUpBackrow, pendingFor } from "../test/fixtures.ts";
import { must } from "../test/stubServer.ts";

afterEach(() => {
  act(() => {
    closeInspect();
  });
  cleanup();
  vi.useRealTimers();
  writeCardSettings(CARD_SETTINGS_DEFAULTS);
});

const lookup = lookupFromDefs(CATALOG);

function nameOf(defId: string): string {
  const def = CATALOG[defId];
  if (def === undefined) throw new Error(`the catalog has no ${defId}`);
  return def.name;
}

type Pending = Extract<PendingView, { forYou: true }>;

/** Route 1: an engine prompt in the view. */
function renderPending(pending: PendingView, onAction = vi.fn(), cards = lookup): ReturnType<typeof vi.fn> {
  const view = baseView({
    you: emptySide("p1", { hand: [card({ instanceId: "h0", defId: "core-002" })] }),
    opponent: emptySide("p2", { hand: { count: 3 } }),
    pending,
  });
  render(
    <CatalogContext.Provider value={cards}>
      <Prompt view={view} onAction={onAction} />
    </CatalogContext.Provider>,
  );
  return onAction;
}

/** Route 2: a play (or an activation) being built from `candidates`, the card `h1` in hand. */
function renderBuild(view: PlayerView, interaction: Interaction, onAction = vi.fn()): ReturnType<typeof vi.fn> {
  render(
    <CatalogContext.Provider value={lookup}>
      <Prompt view={view} interaction={interaction} legal={"candidates" in interaction ? interaction.candidates : []} onAction={onAction} />
    </CatalogContext.Provider>,
  );
  return onAction;
}

function handView(defId: string): PlayerView {
  return baseView({
    you: emptySide("p1", { hand: [card({ instanceId: "h1", defId })] }),
    opponent: emptySide("p2", { hand: { count: 3 } }),
  });
}

function playing(candidates: ActionBody[]): Interaction {
  return { stage: "playing", instanceId: "h1", candidates, picked: {} };
}

const modal = (): HTMLElement => screen.getByTestId("prompt-modal");

/**
 * The option is a choice card: art, a name and words, and nothing a card to play has (no gem, no
 * stats), so it reads as a Discover's card that is no card.
 */
function expectChoiceCard(key: string, art: "art" | "set" = "art"): HTMLElement {
  const option = screen.getByTestId(`prompt-option-${key}`);
  expect(option, key).toHaveClass("prompt-card--choice");
  expect(option.parentElement, key).toBe(screen.getByTestId("prompt-cards"));
  if (art === "art") expect(option.querySelector(".choice-card-art .cf-art"), key).not.toBeNull();
  else expect(option.querySelector(".choice-card-art img.prompt-set-mark"), key).not.toBeNull();
  const name = option.querySelector(".choice-card-name")?.textContent ?? "";
  const text = option.querySelector(".choice-card-text")?.textContent ?? "";
  expect(name, key).not.toBe("");
  expect(text, key).not.toBe("");
  expect(option.getAttribute("aria-label"), key).toBe(`${name}: ${text}`);
  for (const part of [".cf", ".cf-gem", ".cost-gem", ".card-cost", ".cf-attack", ".cf-health", ".cf-set"]) {
    expect(option.querySelector(part), `${key} ${part}`).toBeNull();
  }
  return option;
}

/** A picker of DISCOVER_OPTION_LIMIT + 1 options keeps its list: no card layout, no choice card. */
function expectList(kind: string): void {
  expect(modal()).toHaveAttribute("data-prompt-kind", kind);
  expect(modal()).not.toHaveAttribute("data-prompt-layout");
  expect(document.querySelector(".choice-card")).toBeNull();
}

function expectCards(kind: string): void {
  expect(modal()).toHaveAttribute("data-prompt-kind", kind);
  expect(modal()).toHaveAttribute("data-prompt-layout", "cards");
}

const OVER = DISCOVER_OPTION_LIMIT + 1;

describe("#2646 route 2: a play's short choices are choice cards", () => {
  it("#2646 a play's Choose one (Pocket Chaos) is choice cards in MODE_TEXT's words, and more options a list", () => {
    const modes = ["health", "board", "library"];
    const onAction = renderBuild(handView("core-087"), playing(modes.map((mode): ActionBody => ({ type: "play", instanceId: "h1", modes: [mode] }))));
    expectCards("discover");
    for (const mode of modes) {
      const option = expectChoiceCard(mode);
      expect(option.querySelector(".choice-card-name")?.textContent).toBe(MODE_TEXT["core-087"]?.[mode]?.label);
      expect(option.querySelector(".choice-card-text")?.textContent).toBe(MODE_TEXT["core-087"]?.[mode]?.detail);
    }
    fireEvent.click(screen.getByTestId("prompt-option-board"));
    expect(onAction).toHaveBeenCalledWith({ type: "play", instanceId: "h1", modes: ["board"] });
    cleanup();

    const many = Array.from({ length: OVER }, (_, at) => `o${String(at)}`);
    renderBuild(handView("core-087"), playing(many.map((mode): ActionBody => ({ type: "play", instanceId: "h1", modes: [mode] }))));
    expectList("mode");
  });

  it("R7962000 Swear Loyalities' five factions are choice cards in MODE_TEXT's words", () => {
    const factions = ["Vanguard Coalition", "ETHICS", "Golden Accord", "Pegasus", "Star-jumper Core"];
    const onAction = renderBuild(handView("stinkyscape-163"), playing(factions.map((mode): ActionBody => ({ type: "play", instanceId: "h1", modes: [mode] }))));
    expectCards("discover");
    for (const mode of factions) {
      const option = expectChoiceCard(mode);
      expect(option.querySelector(".choice-card-name")?.textContent).toBe(MODE_TEXT["stinkyscape-163"]?.[mode]?.label);
      expect(option.querySelector(".choice-card-text")?.textContent).toBe(MODE_TEXT["stinkyscape-163"]?.[mode]?.detail);
    }
    expect(screen.getByTestId("prompt-cards")).toHaveAttribute("data-per-row", "3");
    fireEvent.click(screen.getByTestId("prompt-option-Pegasus"));
    expect(onAction).toHaveBeenCalledWith({ type: "play", instanceId: "h1", modes: ["Pegasus"] });
  });

  it("#2646 a card's abilities (R1751000) are choice cards, and more abilities a list", () => {
    const abilities = (count: number): ActivationView[] =>
      Array.from({ length: count }, (_, at) => ({ ability: `a${String(at)}`, label: `Ability ${String(at)}`, usesLeft: 1, usable: true }));
    const viewWith = (count: number): PlayerView =>
      baseView({
        you: emptySide("p1", {
          backrow: [faceUpBackrow("p1", { instanceId: "h1", defId: "classic-020", activations: abilities(count) }), null, null, null, null],
        }),
        opponent: emptySide("p2", { hand: { count: 3 } }),
      });
    const activating = (count: number): Interaction => ({
      stage: "activating",
      instanceId: "h1",
      candidates: abilities(count).map((a): ActionBody => ({ type: "activate", instanceId: "h1", ability: a.ability })),
      picked: {},
      cardAbilities: abilities(count).map((a) => a.ability),
    });
    const onAction = renderBuild(viewWith(2), activating(2));
    expectCards("discover");
    expect(expectChoiceCard("a0").querySelector(".choice-card-text")?.textContent).toBe("1 use left this turn");
    expectChoiceCard("a1");
    fireEvent.click(screen.getByTestId("prompt-option-a1"));
    expect(onAction).toHaveBeenCalledWith({ type: "activate", instanceId: "h1", ability: "a1" });
    cleanup();

    renderBuild(viewWith(OVER), activating(OVER));
    expectList("mode");
    cleanup();

    // #7002: the same line reads in the reader's digits.
    const restore = writeArabicDigits();
    try {
      renderBuild(viewWith(2), activating(2));
      expect(expectChoiceCard("a0").querySelector(".choice-card-text")?.textContent).toBe(`${arabicDigits(1)} use left this turn`);
    } finally {
      restore();
    }
  });

  it("R3291000 an ability's choice card wears the art of the card that prints it, else the activated card's own", () => {
    const BEAM = "stinkyscape-050";
    const OWN = "classic-020";
    const activations: ActivationView[] = [
      { ability: "beam", label: "Deal damage to an enemy Unit, with Cleave", usesLeft: 1, usable: true, printedOn: { defId: BEAM } },
      { ability: "punish", label: "Choose one", usesLeft: 1, usable: true },
    ];
    const view = baseView({
      you: emptySide("p1", { backrow: [faceUpBackrow("p1", { instanceId: "h1", defId: OWN, activations }), null, null, null, null] }),
      opponent: emptySide("p2", { hand: { count: 3 } }),
    });
    const onAction = renderBuild(view, {
      stage: "activating",
      instanceId: "h1",
      candidates: activations.map((a): ActionBody => ({ type: "activate", instanceId: "h1", ability: a.ability })),
      picked: {},
      cardAbilities: activations.map((a) => a.ability),
    });
    expectCards("discover");
    const beam = expectChoiceCard("beam");
    expect(beam.querySelector(".choice-card")).toHaveAttribute("data-art-of", BEAM);
    // The Stinkyscape painter draws Beam mk3's subject, which the seeded picture never would.
    const def = CATALOG[BEAM];
    if (def === undefined) throw new Error(`the catalog has no ${BEAM}`);
    expect(beam.querySelector(".cf-art")).toHaveAttribute("data-art-family", stinkySubject(BEAM, def.name, def.tags, def.type).family);
    expect(expectChoiceCard("punish").querySelector(".choice-card")).toHaveAttribute("data-art-of", OWN);
    fireEvent.click(screen.getByTestId("prompt-option-beam"));
    expect(onAction).toHaveBeenCalledWith({ type: "activate", instanceId: "h1", ability: "beam" });
  });

  it("R5049000 the ability picker fills a fused ability's words from its ingredient", () => {
    const activations: ActivationView[] = [
      {
        ability: "mine",
        label: "Add {resources|random Radiant Resource|random Radiant Resources} to your hand",
        usesLeft: 1,
        usable: true,
        printedOn: { defId: "vainglorious-172", radiant: true },
      },
      { ability: "quake", label: "Deal {damage} damage to a random enemy", usesLeft: 1, usable: true, printedOn: { defId: "vainglorious-117" } },
    ];
    // The fused card's own definition is in no catalog, and it declares no numbers (R77).
    const view = baseView({
      you: emptySide("p1", {
        backrow: [faceUpBackrow("p1", { instanceId: "h1", defId: "t-1", activations, params: { resources: 3, damage: 9 } }), null, null, null, null],
      }),
      opponent: emptySide("p2", { hand: { count: 3 } }),
    });
    renderBuild(view, {
      stage: "activating",
      instanceId: "h1",
      candidates: activations.map((a): ActionBody => ({ type: "activate", instanceId: "h1", ability: a.ability })),
      picked: {},
      cardAbilities: activations.map((a) => a.ability),
    });
    expect(expectChoiceCard("mine").querySelector(".choice-card-name")?.textContent).toBe("Add 3 random Radiant Resources to your hand");
    expect(expectChoiceCard("quake").querySelector(".choice-card-name")?.textContent).toBe("Deal 2 damage to a random enemy");
  });

  it("#2646 Equip or Stack (R1086) is two choice cards, Equip first", () => {
    const zone = { row: "units" as const, lane: 1 };
    const candidates: ActionBody[] = [
      { type: "play", instanceId: "h1", zone },
      { type: "play", instanceId: "h1", zone, equip: true },
    ];
    const onAction = renderBuild(handView("meditative-065"), playing(candidates));
    expectCards("mode");
    expect(screen.getAllByTestId(/^prompt-option-/).map((option) => option.getAttribute("data-testid"))).toEqual(["prompt-option-true", "prompt-option-false"]);
    expect(expectChoiceCard("true").querySelector(".choice-card-name")?.textContent).toBe("Equip");
    expect(expectChoiceCard("false").querySelector(".choice-card-name")?.textContent).toBe("Stack");
    fireEvent.click(screen.getByTestId("prompt-option-true"));
    expect(onAction).toHaveBeenCalledWith(candidates[1]);
    // Equip or Stack is a yes or no: it never has more than two options, so it never reaches the list.
  });

  it("#2646 R7962000 how a card is played (R783004) is choice cards, all five ways too", () => {
    const zone = { row: "backrow" as const, lane: 1 };
    const ways = ["endOfThisTurn", "startOfNextTurn", "endOfNextTurn", "cloaked"] as const;
    const short: ActionBody[] = [{ type: "play", instanceId: "h1", zone }, { type: "play", instanceId: "h1", zone, faceDown: "cloaked" }];
    const onAction = renderBuild(handView("core-002"), playing(short));
    expectCards("mode");
    expect(expectChoiceCard("up").querySelector(".choice-card-name")?.textContent).toBe("Face-up");
    expect(expectChoiceCard("cloaked").querySelector(".choice-card-text")?.textContent).toBe("Set face-down: reveal it with its Activate");
    fireEvent.click(screen.getByTestId("prompt-option-cloaked"));
    expect(onAction).toHaveBeenCalledWith(short[1]);
    cleanup();

    // Five ways is within the limit, so how a card is played never reaches the list.
    renderBuild(handView("core-002"), playing([{ type: "play", instanceId: "h1", zone }, ...ways.map((faceDown): ActionBody => ({ type: "play", instanceId: "h1", zone, faceDown }))]));
    expectCards("mode");
    for (const way of ["up", ...ways]) expectChoiceCard(way);
    expect(screen.getByTestId("prompt-cards")).toHaveAttribute("data-per-row", "3");
  });

  it("R10232002 a play Certified Throwcon may swap offers the Scout Trap beside the card itself", () => {
    const up: ActionBody = { type: "play", instanceId: "h1", zone: { row: "units", lane: 2 } };
    const swapped: ActionBody = { type: "play", instanceId: "h1", zone: { row: "backrow", lane: 4 }, faceDown: "replaced" };
    const onAction = renderBuild(handView("core-002"), playing([up, swapped]));
    expectCards("mode");
    expect(expectChoiceCard("replaced").querySelector(".choice-card-name")?.textContent).toBe("Scout Trap");
    expect(expectChoiceCard("replaced").querySelector(".choice-card-text")?.textContent).toBe("Set it as a Scout Trap");
    fireEvent.click(screen.getByTestId("prompt-option-replaced"));
    expect(onAction).toHaveBeenCalledWith(swapped);
  });

  it("#2646 a play's Plague Counter payment (B5 E11) is choice cards, and many ways a row of chips", () => {
    const zone = { row: "units" as const, lane: 5 };
    const pay = (tokens: number): ActionBody => ({ type: "play", instanceId: "h1", zone, plague: { from: "fs2", tokens } });
    const mana: ActionBody = { type: "play", instanceId: "h1", zone };
    const onAction = renderBuild(handView("core-004"), playing([mana, pay(2)]));
    expectCards("number");
    expect(expectChoiceCard("none").querySelector(".choice-card-name")?.textContent).toBe("Pay in mana only");
    expectChoiceCard(JSON.stringify(["fs2", 2]));
    fireEvent.click(screen.getByTestId(`prompt-option-${JSON.stringify(["fs2", 2])}`));
    expect(onAction).toHaveBeenCalledWith(pay(2));
    cleanup();

    renderBuild(handView("core-004"), playing([mana, ...Array.from({ length: OVER - 1 }, (_, at) => pay(at + 1))]));
    expectList("number");
    expect(document.querySelector(".prompt-plague")).not.toBeNull();
  });
});

describe("#2646 route 1: an engine prompt's short choices are choice cards", () => {
  const PICKLE: PendingOption[] = [
    { key: "mode:discard", label: "Discard 1" },
    { key: "mode:exile", label: "Exile 1" },
    { key: "mode:draw", label: "Draw 1" },
  ];

  it("#2646 a choice-cards prompt answers with one tap: no Confirm and no new words", () => {
    renderPending(pendingFor("mode", PICKLE, { prompt: "Pickle: choose one", sourceDefId: "classic-008", sourceRadiant: false }));
    expectCards("discover");
    expectChoiceCard("mode:discard");
    expect(screen.queryByTestId("prompt-submit")).toBeNull();
    expect(document.querySelector(".prompt-count")).toBeNull();
  });

  it("#2646 an engine Choose one (Classic #8 Pickle, by the opponent) is choice cards, and more options a list", () => {
    const onAction = renderPending(pendingFor("mode", PICKLE, { prompt: "Pickle: choose one", sourceDefId: "classic-008", sourceRadiant: false }));
    expectCards("discover");
    for (const option of PICKLE) {
      const drawn = expectChoiceCard(option.key);
      // The label is the engine's, which carries the count; the words are the card's.
      expect(drawn.querySelector(".choice-card-name")?.textContent).toBe(option.label);
      expect(drawn.querySelector(".choice-card-text")?.textContent).toBe(MODE_TEXT["classic-008"]?.[option.key.slice("mode:".length)]?.detail);
    }
    // The dialog's name says the asking card once, though the engine's prompt names it too.
    expect(modal().querySelector(".prompt-title")).toBeNull();
    expect(modal().getAttribute("aria-label")).toBe(`${nameOf("classic-008")}: choose one`);
    fireEvent.click(screen.getByTestId("prompt-option-mode:exile"));
    expect(onAction).toHaveBeenCalledWith({ type: "answer", choiceId: "ch1", selection: [{ pick: "mode", option: "exile" }] });
    cleanup();

    renderPending(pendingFor("mode", Array.from({ length: OVER }, (_, at) => ({ key: `mode:o${String(at)}`, label: `Option ${String(at)}` }))));
    expectList("mode");
  });

  it.each([
    ["zh-CN", "左右为难：你的选择（第1次，共2次）"],
    ["es", "En un aprieto: tu elección (1 de 2)"],
    ["id", "Acar: pilihanmu (1 dari 2)"],
  ] as const)("R2646000 the dialog says the asking card once in the reader's language too: %s", async (locale, title) => {
    try {
      await act(async () => {
        await setLocale(locale);
      });
      renderPending(pendingFor("mode", PICKLE, { prompt: "Pickle: your choice (1 of 2)", sourceDefId: "classic-008", sourceRadiant: false }));
      expect(modal().getAttribute("aria-label")).toBe(title);
    } finally {
      resetLocaleForTests();
    }
  });

  it("#2646 a multiple-choice problem's answers (Classic+ #42) are choice cards named by their letters, Stop a button under them, and more answers a list", () => {
    const answers = ["285", "295", "185", "286"];
    const options: PendingOption[] = [...answers.map((text, at) => ({ key: `mode:${"ABCD"[at] ?? ""}`, label: text })), { key: "none", label: "Stop" }];
    const onAction = renderPending(pendingFor("answer", options, { prompt: "482 − 197 = ?", streak: 1 }));
    expectCards("answer");
    answers.forEach((text, at) => {
      const letter = "ABCD"[at] ?? "";
      const option = expectChoiceCard(`mode:${letter}`);
      expect(option).toHaveAttribute("data-letter", letter);
      expect(option.getAttribute("aria-label")).toBe(`${letter}: ${text}`);
    });
    const stop = screen.getByTestId("prompt-option-none");
    expect(stop).not.toHaveClass("prompt-card");
    expect(stop.parentElement).toBe(modal());
    expect(screen.getByTestId("prompt-cards")).toHaveAttribute("role", "group");
    fireEvent.click(screen.getByTestId("prompt-option-mode:B"));
    expect(onAction).toHaveBeenCalledWith({ type: "answer", choiceId: "ch1", selection: [{ pick: "mode", option: "B" }] });
    cleanup();

    renderPending(pendingFor("answer", Array.from({ length: OVER }, (_, at) => ({ key: `mode:${"ABCDEFG"[at] ?? ""}`, label: String(at) })), { prompt: "?" }));
    expectList("answer");
    expect(document.querySelector(".prompt-answers")).not.toBeNull();
  });

  it("#2646 a quest's rewards (Classic #90) are choice cards named by their letters, and more rewards a list", () => {
    const rewards = ["Heal your hero 6", "Deal 3 damage to a target"];
    const onAction = renderPending(
      pendingFor(
        "reward",
        rewards.map((label, at) => ({ key: `mode:${"AB"[at] ?? ""}`, label })),
        { prompt: "Quest complete! Draw 2 cards", sourceDefId: "classic-090" },
      ),
    );
    expectCards("reward");
    expect(modal().querySelector(".prompt-title")).toBeNull();
    expect(screen.queryByTestId("prompt-quest-complete")).toBeNull();
    expect(modal().getAttribute("aria-label")).toBe("Quest complete! Draw 2 cards");
    rewards.forEach((label, at) => {
      const option = expectChoiceCard(`mode:${"AB"[at] ?? ""}`);
      expect(option.querySelector(".choice-card-name")?.textContent).toBe(`Reward ${"AB"[at] ?? ""}`);
      expect(option.querySelector(".choice-card-text")?.textContent).toBe(label);
    });
    fireEvent.click(screen.getByTestId("prompt-option-mode:B"));
    expect(onAction).toHaveBeenCalledWith({ type: "answer", choiceId: "ch1", selection: [{ pick: "mode", option: "B" }] });
    cleanup();

    renderPending(pendingFor("reward", Array.from({ length: OVER }, (_, at) => ({ key: `mode:r${String(at)}`, label: `Reward ${String(at)}` })), { prompt: "Quest complete!" }));
    expectList("reward");
  });

  it("#2646 R831004 a Discover of sets (#82 KY's Trial) is choice cards whose art is the set's mark, and more sets a list", () => {
    const sets = ["Core", "Classic+", "Meditative"];
    const onAction = renderPending(pendingFor("mode", sets.map((set) => ({ key: `mode:${set}`, label: set })), { prompt: "KY's Trial: Discover a set", sourceDefId: "core-082" }));
    expectCards("discover");
    for (const set of sets) {
      const option = expectChoiceCard(`mode:${set}`, "set");
      expect(option).toHaveAttribute("data-set", set);
      expect(option.querySelector("img.prompt-set-mark")?.getAttribute("src")).toBe(setMarkOf(set).src);
      expect(option.querySelector("img.prompt-set-mark"), `${set} starts no native drag`).toHaveAttribute("draggable", "false");
      expect(option.querySelector("img.prompt-set-mark"), `${set} decodes off the critical path`).toHaveAttribute("decoding", "async");
      expect(option.querySelector(".choice-card-text")?.textContent).toContain(set);
    }
    fireEvent.click(screen.getByTestId("prompt-option-mode:Classic+"));
    expect(onAction).toHaveBeenCalledWith({ type: "answer", choiceId: "ch1", selection: [{ pick: "mode", option: "Classic+" }] });
    cleanup();

    const many = SHIPPED_SETS.slice(0, OVER);
    expect(many).toHaveLength(OVER);
    renderPending(pendingFor("mode", many.map((set) => ({ key: `mode:${set}`, label: set })), { sourceDefId: "core-082" }));
    expectList("mode");
  });

  it("#7349 tapping a choice card's set mark reads the set's name and picks nothing", () => {
    const sets = ["Core", "Classic+", "Meditative"];
    const onAction = renderPending(pendingFor("mode", sets.map((set) => ({ key: `mode:${set}`, label: set })), { prompt: "KY's Trial: Discover a set", sourceDefId: "core-082" }));
    const option = expectChoiceCard("mode:Core", "set");
    const glyph = must(option.querySelector("img.prompt-set-mark"), "a set glyph");
    const label = setMarkOf("Core").label;
    expect(glyph).toHaveAttribute("title", label);
    fireEvent.click(glyph);
    expect(screen.getByTestId(BADGE_BUBBLE_TESTID)).toHaveTextContent(label);
    expect(glyph).toHaveAttribute("title", label);
    expect(onAction, "the tap reads without choosing").not.toHaveBeenCalled();
    // #8623: a press on the bubble itself stops there too; it crosses no portal to the option beneath.
    fireEvent.click(screen.getByTestId(BADGE_BUBBLE_TESTID));
    expect(onAction, "a tap on the bubble picks nothing either").not.toHaveBeenCalled();
  });

  it("R2646000 an engine mode prompt names its asking card in its dialog's name and reads each option's words off it", () => {
    const pending: Pending = {
      ...(pendingFor("mode", [
        { key: "mode:health", label: "health" },
        { key: "mode:board", label: "board" },
      ]) as Pending),
      prompt: "Choose one",
      sourceDefId: "core-087",
      sourceRadiant: false,
    };
    renderPending(pending);
    expect(modal().querySelector(".prompt-title")).toBeNull();
    expect(modal().getAttribute("aria-label")).toBe(`${nameOf("core-087")}: Choose one`);
    expect(screen.getByTestId("prompt-option-mode:health").querySelector(".choice-card-text")?.textContent).toBe(MODE_TEXT["core-087"]?.health?.detail);
    cleanup();

    // No asking card named (hidden from the chooser, or none): the dialog's name is the ask, and no words to read.
    const { sourceDefId: _s, sourceRadiant: _r, ...unnamed } = pending;
    renderPending(unnamed);
    expect(modal().getAttribute("aria-label")).toBe("Choose one");
    expect(screen.getByTestId("prompt-option-mode:health").querySelector(".choice-card-text")).toBeNull();
  });

  it("R10803000 a cast's Choose one names each option in the card's words", () => {
    const name = (key: string) => screen.getByTestId(`prompt-option-mode:${key}`).querySelector(".choice-card-name")?.textContent;
    const keys = ["ironMandate", "overwhelm", "wolfsMaw"];
    // The engine labels a cast's option with its key; KY's Archive casts a past version, which its id says.
    for (const sourceDefId of ["stinkyscapeplus-004", "stinkyscapeplus-004@v0.6.6h"]) {
      renderPending(pendingFor("mode", keys.map((key) => ({ key: `mode:${key}`, label: key })), { prompt: "Cast: Profe Yates", sourceDefId, sourceRadiant: false }));
      expect(keys.map(name), sourceDefId).toEqual(["Iron Mandate", "Overwhelm", "Wolf's Maw"]);
      cleanup();
    }
    // A label that is not the option's key is the engine's, which can carry a rolled number.
    renderPending(
      pendingFor("mode", [{ key: "mode:overwhelm", label: "Overwhelm 7" }, { key: "mode:wolfsMaw", label: "wolfsMaw" }], { sourceDefId: "stinkyscapeplus-004", sourceRadiant: false }),
    );
    expect(name("overwhelm")).toBe("Overwhelm 7");
    expect(name("wolfsMaw")).toBe("Wolf's Maw");
    cleanup();

    // S++ #40's stance is named with its number; v0.8.0's card had none to fill in, so the option's own word is.
    const stronghold = CATALOG["stinkyscapeplusplus-040"];
    if (stronghold === undefined) throw new Error("the catalog has no stinkyscapeplusplus-040");
    const { params: _params, ...past } = { ...stronghold, id: "stinkyscapeplusplus-040@v0.8.0" };
    const stance = (sourceDefId: string) => {
      renderPending(pendingFor("mode", [{ key: "mode:Armor 10", label: "Armor 10" }], { sourceDefId, sourceRadiant: true }), vi.fn(), lookupFromDefs({ ...CATALOG, [past.id]: past }));
      return name("Armor 10");
    };
    expect(stance(past.id)).toBe("Armor 10");
    cleanup();
    expect(stance(stronghold.id)).toBe(`Armor ${String(stronghold.params?.find(({ key }) => key === "stanceArmor")?.radiant)}`);
  });
});

describe("R7962000 up to six options are choice cards, three to a row past four", () => {
  const options = (count: number, prefix = "o"): PendingOption[] =>
    Array.from({ length: count }, (_, at) => ({ key: `mode:${prefix}${String(at)}`, label: `Option ${String(at)}` }));

  it("R7962000 five and six options are choice cards on every picker the limit gates, and seven a list", () => {
    expect(DISCOVER_OPTION_LIMIT).toBe(6);
    for (const count of [5, 6, 7]) {
      const cards = count <= DISCOVER_OPTION_LIMIT;
      renderPending(pendingFor("mode", options(count)));
      if (cards) expectCards("discover");
      else expectList("mode");
      cleanup();
      renderPending(pendingFor("reward", options(count, "r"), { prompt: "Quest complete!" }));
      if (cards) expectCards("reward");
      else expectList("reward");
      cleanup();
      const letters = Array.from({ length: count }, (_, at) => ({ key: `mode:${"ABCDEFG"[at] ?? ""}`, label: String(at) }));
      renderPending(pendingFor("answer", [...letters, { key: "none", label: "Stop" }], { prompt: "?" }));
      if (cards) expectCards("answer");
      else expectList("answer");
      cleanup();
    }
  });

  it("R7962000 the cards row carries the three-per-row key at five and six, not at four", () => {
    for (const [count, key] of [[4, null], [5, "3"], [6, "3"]] as const) {
      renderPending(pendingFor("mode", options(count)));
      expect(screen.getByTestId("prompt-cards").getAttribute("data-per-row"), String(count)).toBe(key);
      cleanup();
    }
    // A Discover of real cards takes the same rows.
    const six = ["core-043", "core-055", "core-066", "core-002", "core-019", "core-004"].map((defId) => ({ key: `mode:${defId}`, label: defId, defId }));
    renderPending(pendingFor("discover", six));
    expect(screen.getByTestId("prompt-cards")).toHaveAttribute("data-per-row", "3");
  });
});

describe("#2646 a choice card is no card", () => {
  function pickle(): PendingView {
    return pendingFor(
      "mode",
      [
        { key: "mode:discard", label: "Discard 1" },
        { key: "mode:exile", label: "Exile 1" },
      ],
      { sourceDefId: "classic-008" },
    );
  }

  it("#2646 a choice card opens no inspect overlay or long-press sheet", () => {
    vi.useFakeTimers();
    renderPending(pickle());
    const option = screen.getByTestId("prompt-option-mode:discard");
    fireEvent.pointerEnter(option, { pointerType: "mouse" });
    act(() => {
      vi.advanceTimersByTime(HOVER_DELAY_MS * 2);
    });
    expect(screen.queryByTestId(INSPECT_HOVER)).toBeNull();
    fireEvent.pointerDown(option, { pointerType: "touch", pointerId: 3, isPrimary: true, button: 0 });
    act(() => {
      vi.advanceTimersByTime(LONG_PRESS_MS * 2);
    });
    expect(screen.queryByTestId(INSPECT_HOVER)).toBeNull();
    expect(screen.queryByTestId(INSPECT_SHEET)).toBeNull();
    // It names no card, so nothing in it does either.
    expect(within(option).queryByTestId(/^card-/)).toBeNull();
    expect(option).not.toHaveAttribute("data-def-id");
  });

  it("#2646 an option keeps its art across renders, and two options of one prompt differ", () => {
    const art = (key: string): string => screen.getByTestId(`prompt-option-${key}`).querySelector(".cf-art")?.getAttribute("style") ?? "";
    renderPending(pickle());
    const discard = art("mode:discard");
    const exile = art("mode:exile");
    expect(discard).not.toBe("");
    expect(discard).not.toBe(exile);
    cleanup();
    renderPending(pickle());
    expect(art("mode:discard")).toBe(discard);
    expect(art("mode:exile")).toBe(exile);
  });
});

/** R8395000: the seven Heroic cards (R5865020) and the mode strings their plays declare (`cardModes.json`). */
const HEROIC: readonly (readonly [string, readonly string[]])[] = [
  ["vainglorious-038", ["reizan", "shingetsu", "tsukuyomi", "unguarded"]],
  ["vainglorious-044", ["captainOfTheGuard", "mercilessPursuit", "stormguard", "blastTremor"]],
  ["vainglorious-054", ["melodiousTune", "harmony", "discord", "powerBallad"]],
  ["vainglorious-069", ["devastationFlail", "wolfsMaw", "overwhelm", "ironMandate"]],
  ["vainglorious-096-1", ["verdantAria", "starlightSonata", "ironRequiem", "staticLullaby"]],
  ["vainglorious-106", ["arcanePassage", "principalArcanum", "imperialSigil", "brightBulwark"]],
  ["vainglorious-177", ["lightRibbons", "shadowTendrils", "royalAmnesty", "wickedEscapade"]],
];

describe("R8395000 the Heroic choice shows each option's name and words", () => {
  afterEach(() => {
    resetLocaleForTests();
  });

  /** The English `Name: words` lines (their `{key}` numbers filled in) under a Heroic card's `Heroic:` line, in order. */
  function printedOptions(defId: string, radiant: boolean, params?: Record<string, number>): { name: string; words: string }[] {
    const def = CATALOG[defId];
    if (def === undefined) throw new Error(`no ${defId}`);
    const lines = fillParams(def, radiant ? "radiant" : "base", params).split("\n");
    const at = lines.findIndex((line) => line.startsWith("Heroic: "));
    const names = (lines[at] ?? "").slice("Heroic: ".length).replace(/\.$/, "").split(/, | or /);
    return names.map((name) => {
      const line = lines.slice(at + 1).find((candidate) => candidate.startsWith(`${name}: `));
      if (line === undefined) throw new Error(`${defId} has no line for ${name}`);
      // MODE_TEXT sets a quote in curly marks where the catalog's text has straight ones.
      return { name, words: line.slice(name.length + 2).replace(/"([^"]*)"/gu, "“$1”") };
    });
  }

  function playedAt(defId: string, radiant: boolean, keys: readonly string[], params?: Record<string, number>): void {
    const view = baseView({
      you: emptySide("p1", { hand: [card({ instanceId: "h1", defId, radiant, ...(params === undefined ? {} : { params }) })] }),
      opponent: emptySide("p2", { hand: { count: 3 } }),
    });
    renderBuild(view, playing(keys.map((mode): ActionBody => ({ type: "play", instanceId: "h1", embiggen: false, modes: [mode] }))));
  }

  it("R8395000 at the normal price each option is a choice card with its printed name and words, on both faces", () => {
    for (const [defId, keys] of HEROIC) {
      for (const radiant of [false, true]) {
        const printed = printedOptions(defId, radiant);
        expect(printed, defId).toHaveLength(keys.length);
        playedAt(defId, radiant, keys);
        expectCards("discover");
        keys.forEach((key, at) => {
          const option = expectChoiceCard(key);
          const where = `${defId} ${radiant ? "radiant" : "base"} ${key}`;
          expect(option.querySelector(".choice-card-name")?.textContent, where).toBe(printed[at]?.name);
          expect(option.querySelector(".choice-card-text")?.textContent, where).toBe(printed[at]?.words);
        });
        cleanup();
      }
    }
  });

  it("R8395000 each option's words carry the numbers the card declares now, not its printed ones", () => {
    let moved = 0;
    for (const [defId, keys] of HEROIC) {
      const declared = CATALOG[defId]?.params ?? [];
      if (declared.length === 0) continue;
      for (const radiant of [false, true]) {
        const params = Object.fromEntries(declared.map((param) => [param.key, param[radiant ? "radiant" : "base"] + 3]));
        const printed = printedOptions(defId, radiant, params);
        playedAt(defId, radiant, keys, params);
        keys.forEach((key, at) => {
          const words = expectChoiceCard(key).querySelector(".choice-card-text")?.textContent;
          expect(words, `${defId} ${radiant ? "radiant" : "base"} ${key}`).toBe(printed[at]?.words);
          if (words !== printedOptions(defId, radiant)[at]?.words) moved += 1;
        });
        cleanup();
      }
    }
    expect(moved, "some option's numbers moved").toBeGreaterThan(0);
  });

  it("R8395000 in Chinese no option's label or words fall back to English or to the key", async () => {
    await setLocale("zh-CN");
    const chinese = /[\u4e00-\u9fff]/;
    for (const [defId, keys] of HEROIC) {
      for (const radiant of [false, true]) {
        const printed = printedOptions(defId, radiant);
        playedAt(defId, radiant, keys);
        keys.forEach((key, at) => {
          const option = expectChoiceCard(key);
          const where = `${defId} ${radiant ? "radiant" : "base"} ${key}`;
          const name = option.querySelector(".choice-card-name")?.textContent ?? "";
          const text = option.querySelector(".choice-card-text")?.textContent ?? "";
          expect(name, where).toMatch(chinese);
          expect(text, where).toMatch(chinese);
          expect(name, where).not.toBe(key);
          expect(name, where).not.toBe(printed[at]?.name);
          expect(text, where).not.toBe(printed[at]?.words);
        });
        cleanup();
      }
    }
  });

  it("R8395000 the Mighty choice is as it was and a non-Heroic Choose one keeps its table's words", () => {
    playedAt("vainglorious-044", false, ["captainOfTheGuard", "mighty"]);
    expect(screen.getByTestId("prompt-option-mighty").querySelector(".choice-card-name")?.textContent).toBe("Mighty");
    expect(screen.getByTestId("prompt-option-mighty").querySelector(".choice-card-text")?.textContent).toBe("Every Heroic option, in the order printed.");
    cleanup();
    const modes = ["health", "board", "library"];
    renderBuild(handView("core-087"), playing(modes.map((mode): ActionBody => ({ type: "play", instanceId: "h1", modes: [mode] }))));
    expect(screen.getByTestId("prompt-option-board").querySelector(".choice-card-text")?.textContent).toBe(MODE_TEXT["core-087"]?.board?.detail);
  });
});
