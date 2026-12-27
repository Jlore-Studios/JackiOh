// The per-card states, drawn wherever the view lets the viewer read the card (SPEC §10.8): a Brittle count (R385),
// what a Nerf and a Buff changed (R386, R513, R1320), the enchantments riding a card (B5 E39), a backrow pile's depth
// (E21), an Animated card's stats and standing as a Unit (R383), a face's own type (B2.7), a card's lines of code
// (E36), which a match hides (R693), and a Lucky given to a hand card (R1438). Every view is a fixture shaped as
// `viewFor` builds it (src/test/fixtures.ts), rendered on the board and in the inspect overlays; each state is
// checked on each surface, and its absence draws nothing.

import { existsSync, readFileSync } from "node:fs";
import { resolve } from "node:path";

import { CATALOG } from "@jackioh/cards";
import { fillParams, type BackrowView, type Keyword, type PlayerView, type Tuning } from "@jackioh/shared";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { resetFxSettingsForTests } from "../fx/settings.ts";
import { CARD_SETTINGS_DEFAULTS, writeCardSettings } from "./settings.ts";
import { lookupFromDefs } from "../game/catalog.ts";
import { testid } from "../game/contract.ts";
import { liveFace } from "../game/faces.ts";
import { __resetSettingsForTests } from "../settings/store.ts";
import { renderBoard } from "../test/board.tsx";
import { baseView, card, emptySide, faceUpBackrow, fusedDef, unit } from "../test/fixtures.ts";
import { arabicDigits, writeArabicDigits } from "../test/otherDigits.ts";
import { must } from "../test/stubServer.ts";
import { CardFace, tuningLine } from "./CardFace.tsx";
import {
  BERSERK_WORDS,
  DORMANT_GLYPH,
  DORMANT_NEXT_TURN_WORDS,
  DORMANT_WORDS,
  EVOLVED_GLYPH,
  EVOLVED_WORDS,
  FROZEN_FOREVER_WORDS,
  FROZEN_GLYPH,
  FROZEN_WORDS,
  PILE_WORDS,
  STARSHIP_GLYPH,
  TEMPORARY_GLYPH,
  animatedWords,
  brittleWords,
  dormantWords,
  enchantmentWords,
  faceTuning,
  glossaryFor,
  stateBadges,
  starshipWords,
  temporaryWords,
} from "../test/faceWords.ts";
import { legacyText } from "../test/faceData.ts";
import { MARK_PALETTES, TEMPORARY_LAST_COLOR, markColorOf, markWords } from "./marks.ts";
import { setMarkOf } from "./setMark.ts";
import { closeInspect } from "./inspect/store.ts";
import {
  INSPECT_GLOSSARY,
  INSPECT_LOC,
  INSPECT_PRINTED,
  INSPECT_SHEET,
  INSPECT_STATES,
  INSPECT_TUNED,
} from "./inspect/testids.ts";
import { faceModel, type FaceModel } from "./model.ts";
import { def } from "../test/catalog.ts";
import { withoutHeroicOptions } from "../test/heroicText.ts";
import { hover } from "../test/ui.ts";

// R1017001: a full-art face prints none of its words, so full art is off here (fullArt.test.tsx).
beforeEach(() => {
  writeCardSettings({ fullArt: false });
});

afterEach(() => {
  writeCardSettings({ ...CARD_SETTINGS_DEFAULTS });
  act(() => {
    closeInspect();
  });
  cleanup();
  vi.useRealTimers();
  resetFxSettingsForTests();
  __resetSettingsForTests();
});

/* helpers */

const lookup = lookupFromDefs(CATALOG);

/** The `.cf` face inside a board card's root. */
function faceOf(root: HTMLElement): HTMLElement {
  return must(root.querySelector<HTMLElement>(".cf"), "a face inside the card");
}

/** The I key on `element` opens its inspect sheet (a touch hold shows the preview, R2617000), and the sheet. */
function sheetOf(element: HTMLElement): HTMLElement {
  fireEvent.keyDown(element, { key: "i" });
  return screen.getByTestId(INSPECT_SHEET);
}

function handView(over: Parameters<typeof card>[0]): PlayerView {
  return baseView({ you: emptySide("p1", { hand: [card({ instanceId: "h1", ...over })] }) });
}

function handRoot(): HTMLElement {
  return screen.getByTestId(testid.handCard("h1"));
}

function inPlay(id: string, over: Partial<Parameters<typeof faceModel>[0]["inPlay"]> = {}, radiant = false): FaceModel {
  return faceModel({ defId: id, def: def(id), radiant, inPlay: { ...over } });
}

/* R385 Brittle */

describe("R385 Brittle: a cracked-glass badge with the count, on every face that shows one", () => {
  it("R385 the words: \"Brittle 2: crumbles at 0\"", () => {
    expect(brittleWords(2)).toBe("Brittle 2: crumbles at 0");
    expect(brittleWords(0)).toBe("Brittle 0: crumbles at 0");
  });

  it("R385 a hand card the view gives a count wears the badge: the count over a cracked pane, its words as tooltip and name", () => {
    renderBoard(handView({ defId: "classicplus-074", cost: 2, brittle: 2 }));
    const badge = must(handRoot().querySelector<HTMLElement>('.cf-state[data-state="brittle"]'), "the Brittle badge");
    expect(badge.getAttribute("data-brittle")).toBe("2");
    expect(badge.textContent).toBe("2");
    expect(badge.getAttribute("title")).toBe("Brittle 2: crumbles at 0");
    expect(badge.getAttribute("aria-label")).toBe("Brittle 2: crumbles at 0");
    expect(badge.getAttribute("role")).toBe("img");
    expect(badge.querySelector("img.cf-icon--brittle")).not.toBeNull();
  });

  it("R385 a face-up backrow card wears it on its compact face", () => {
    const entry = faceUpBackrow("p1", { instanceId: "b1", defId: "classicplus-074", type: "Field Trap", brittle: 3 });
    renderBoard(baseView({ you: emptySide("p1", { backrow: [entry, null, null, null, null] }) }));
    const face = faceOf(screen.getByTestId(testid.card("b1")));
    expect(face.getAttribute("data-layout")).toBe("compact");
    expect(face.querySelector('.cf-state[data-state="brittle"]')?.getAttribute("data-brittle")).toBe("3");
  });

  it("R385 the board minion draws the count as its cracks (the keyword treatment), even with no Brittle keyword listed, and not twice", () => {
    renderBoard(
      baseView({
        you: emptySide("p1", {
          units: [unit("p1", { instanceId: "u1", defId: "core-004", keywords: [], brittle: 1 }), null, null, null, null],
        }),
      }),
    );
    const root = screen.getByTestId(testid.card("u1"));
    const cracks = must(root.querySelector('[data-keyword-fx="Brittle"]'), "the Brittle treatment");
    expect(cracks.getAttribute("data-n")).toBe("1");
    expect(root.querySelector('.cf-state[data-state="brittle"]')).toBeNull();
  });

  it("R385 the inspect overlays spell it out beside the face, and the glossary explains Brittle", () => {
    vi.useFakeTimers();
    renderBoard(handView({ defId: "core-004", cost: 1, attack: 1, health: 1, brittle: 2 }));
    const preview = hover(handRoot());
    expect(preview.querySelector('.cf-state[data-state="brittle"]')).not.toBeNull();
    const states = within(preview).getByTestId(INSPECT_STATES);
    expect(states.textContent).toContain("Brittle 2: crumbles at 0");
    expect(within(preview).getByTestId(INSPECT_GLOSSARY).querySelector('[data-glossary-term="Brittle"]')).not.toBeNull();
    fireEvent.pointerLeave(handRoot(), { pointerType: "mouse" });

    const sheet = sheetOf(handRoot());
    expect(within(sheet).getByTestId(INSPECT_STATES).textContent).toContain("Brittle 2: crumbles at 0");
  });

  it("R385 a card with no count has no badge, no line and no Brittle entry it did not print", () => {
    vi.useFakeTimers();
    renderBoard(handView({ defId: "core-004", cost: 1, attack: 1, health: 1 }));
    expect(handRoot().querySelector(".cf-states")).toBeNull();
    const preview = hover(handRoot());
    expect(within(preview).queryByTestId(INSPECT_STATES)).toBeNull();
    expect(preview.querySelector('[data-glossary-term="Brittle"]')).toBeNull();
  });
});

/* R386 Nerf / Buff */

describe("R386 R513 a Nerf and a Buff: what changed, marked better or worse", () => {
  const BOOK = "classic-012"; // Book of Blood: "Deal {damage} damage to a Unit.", damage 4, better up.

  it("R513 R1320 each change is better or worse for the card's controller, and the card as a whole Buffed, Nerfed or Tuned", () => {
    const book = def(BOOK);
    expect(faceTuning(book, false, undefined, undefined)).toBeNull();
    expect(faceTuning(book, false, undefined, { damage: 4 })).toBeNull();

    const up = must(faceTuning(book, false, { numbers: { damage: 1 } }, { damage: 5 }), "a change");
    expect(up.verdict).toBe("upgraded");
    expect(up.changes).toEqual([{ kind: "number", key: "damage", printed: 4, value: 5, way: "better" }]);

    const down = must(faceTuning(book, false, { numbers: { damage: -1 } }, { damage: 3 }), "a change");
    expect(down.verdict).toBe("degraded");

    // A number better lower (Twice Forward's "every {plays} cards", better down).
    const twice = def("classicplus-074");
    expect(faceTuning(twice, false, undefined, { plays: 3, brittleGain: 1 })?.changes).toEqual([
      { kind: "number", key: "plays", printed: 2, value: 3, way: "worse" },
    ]);

    // Stats, keywords, numbered keywords and X: up is better, except Tribute, where less is.
    const mixed: Tuning = {
      attack: 2,
      health: -2,
      addKeywords: [{ kind: "Rush" }],
      removeKeywords: ["Taunt"],
      x: { Armor: -1, Tribute: -1, X: 1 },
    };
    const tuned = must(faceTuning(def("core-004"), false, mixed, undefined), "changes");
    expect(tuned.verdict).toBe("tuned");
    expect(tuned.attack).toBe("better");
    expect(tuned.health).toBe("worse");
    expect(tuned.added).toEqual([{ kind: "Rush" }]);
    expect(tuned.removed).toEqual(["Taunt"]);
    expect(tuned.changeWords).toEqual([
      "+2 Attack",
      "−2 Health",
      "Gained Rush",
      "Lost Taunt",
      "Armor −1",
      "Tribute −1",
      "X +1",
    ]);
    expect(tuned.changes.filter((change) => change.kind === "count").map((change) => change.kind === "count" && change.way)).toEqual([
      "worse",
      "better",
      "better",
    ]);

    // KY's Constant's "to N" on something that is not a declared number is neither better nor worse.
    const set = must(faceTuning(def("core-004"), false, { set: { Armor: 3 } }, undefined), "a set");
    expect(set.verdict).toBe("tuned");
    expect(set.changeWords).toEqual(["Armor set to 3"]);
    expect(up.summary).toBe("Buffed: Damage 4 → 5");
    expect([up.glyph, up.word]).toEqual(["▲", "Buffed"]);
  });

  it("R386 a face fills every catalog text exactly as fillParams does, and boxes only the numbers that moved", () => {
    let moved = 0;
    for (const card of Object.values(CATALOG)) {
      for (const radiant of [false, true]) {
        const face = radiant ? "radiant" : "base";
        const printed = faceModel({ defId: card.id, def: card, radiant });
        expect(printed.text.full, `${card.id} ${face}`).toBe(withoutHeroicOptions(fillParams(card, face)));
        expect(legacyText(printed.text).tuned ?? [], `${card.id} ${face}`).toEqual([]);
        // A Call to Chaos card reads "???" in play (jackioh-shared `face/power.rs`): its numbers show nowhere.
        if (card.tags.includes("Call to Chaos")) continue;
        const values = Object.fromEntries((card.params ?? []).map((param) => [param.key, param[face] + 2]));
        const filled = faceModel({ defId: card.id, def: card, radiant, inPlay: { params: values } });
        expect(filled.text.full, `${card.id} ${face} moved`).toBe(withoutHeroicOptions(fillParams(card, face, values)));
        for (const range of legacyText(filled.text).tuned ?? []) {
          expect(filled.text.full.slice(range.start, range.end), `${card.id} ${face} ${range.key}`).toMatch(/^-?\d+$/u);
          moved += 1;
        }
      }
    }
    expect(moved).toBeGreaterThan(50);
  });

  it("R386 a hand card whose number moved boxes it with ▲ or ▼, keeps the number as its text, and says what was printed", () => {
    renderBoard(handView({ defId: BOOK, cost: 1, params: { damage: 5 }, tuning: { numbers: { damage: 1 } } }));
    const face = faceOf(handRoot());
    expect(face.getAttribute("data-tuned")).toBe("upgraded");
    const number = must(face.querySelector<HTMLElement>(".cf-tuned"), "the boxed number");
    expect(number.textContent).toBe("5");
    expect(number.getAttribute("data-way")).toBe("better");
    expect(number.getAttribute("data-printed")).toBe("4");
    expect(number.getAttribute("title")).toBe("Better than printed: 4");
    expect(face.querySelector(".card-text")?.textContent).toContain("Deal 5 damage to a Unit.");
    const mark = must(face.querySelector('.cf-state[data-state="tuned"]'), "the tuned mark");
    expect(mark.getAttribute("data-tuned")).toBe("upgraded");
    expect(mark.textContent).toBe("▲");
    expect(mark.getAttribute("title")).toBe("Buffed: Damage 4 → 5");
  });

  it("R386 a number moved the worse way is marked ▼ and the card Nerfed", () => {
    renderBoard(handView({ defId: BOOK, cost: 1, params: { damage: 3 }, tuning: { numbers: { damage: -1 } } }));
    const face = faceOf(handRoot());
    expect(face.getAttribute("data-tuned")).toBe("degraded");
    expect(face.querySelector(".cf-tuned")?.getAttribute("data-way")).toBe("worse");
    expect(face.querySelector('.cf-state[data-state="tuned"]')?.textContent).toBe("▼");
  });

  it("R386 a tuned unit's stats carry the way they went beside their tones, on the hand face and on the minion", () => {
    const tuning: Tuning = { attack: 3, health: -1 };
    renderBoard(
      baseView({
        you: emptySide("p1", {
          hand: [card({ instanceId: "h1", defId: "core-004", cost: 1, attack: 4, health: 1, tuning })],
          units: [unit("p1", { instanceId: "u1", defId: "core-004", attack: 4, maxHealth: 1, health: 1, tuning }), null, null, null, null],
        }),
      }),
    );
    const hand = faceOf(handRoot());
    expect(hand.querySelector(".cf-atk")?.getAttribute("data-tuned")).toBe("better");
    expect(hand.querySelector(".cf-atk")?.getAttribute("data-tone")).toBe("buffed");
    expect(hand.querySelector(".cf-hp")?.getAttribute("data-tuned")).toBe("worse");
    const minion = screen.getByTestId(testid.card("u1"));
    expect(minion.querySelector(".stat-attack")?.getAttribute("data-tuned")).toBe("better");
    expect(minion.querySelector(".stat-health")?.getAttribute("data-tuned")).toBe("worse");
    // The numbers the tests and e2e read stay the numbers.
    expect(minion.querySelector(".stat-attack")?.textContent).toBe("4");
    expect(faceOf(minion).getAttribute("data-tuned")).toBe("tuned");
    expect(minion.querySelector('.cf-state[data-state="tuned"]')?.getAttribute("data-tuned")).toBe("tuned");
  });

  it("R386 keywords a Buff added are \"+\" chips and keywords a Nerf removed are struck \"−\" chips, and an added one is not also listed as gained", () => {
    const tuning: Tuning = { addKeywords: [{ kind: "Rush" }], removeKeywords: ["Taunt"] };
    // React warns of two chips sharing a key: each chip is keyed by its own sign and keyword.
    const errors = vi.spyOn(console, "error");
    renderBoard(
      baseView({
        you: emptySide("p1", {
          hand: [card({ instanceId: "h1", defId: "core-004", cost: 1, attack: 1, health: 1, tuning })],
          units: [unit("p1", { instanceId: "u1", defId: "core-004", keywords: [{ kind: "Rush" }, { kind: "Lifesteal" }], tuning }), null, null, null, null],
        }),
      }),
    );
    const chips = Array.from(faceOf(handRoot()).querySelectorAll<HTMLElement>(".cf-text-tuning .cf-kw-chip"));
    expect(chips.map((chip) => [chip.getAttribute("data-tuned"), chip.textContent])).toEqual([
      ["added", "+Rush"],
      ["removed", "−Taunt"],
    ]);
    expect(chips.map((chip) => chip.getAttribute("title"))).toEqual(["Gained Rush", "Lost Taunt"]);
    expect(errors.mock.calls.filter((call) => call.some((arg) => String(arg).includes("same key")))).toEqual([]);
    errors.mockRestore();
    const field = liveFace(must(lookup("core-004", false), "Gary"), unit("p1", { defId: "core-004", keywords: [{ kind: "Rush" }, { kind: "Lifesteal" }], tuning }));
    expect(field.gained.map((keyword) => keyword.kind)).toEqual(["Lifesteal"]);
    // The chips as the box's words, which its text tier and fit measure.
    expect(tuningLine(field)).toBe("+Rush −Taunt");
  });

  it("R386 the hover preview gives the ribbon, every change in words, and the printed text beside a face whose numbers moved", () => {
    vi.useFakeTimers();
    renderBoard(handView({ defId: BOOK, cost: 1, params: { damage: 5 }, tuning: { numbers: { damage: 1 }, attack: 0 } }));
    const preview = hover(handRoot());
    const ribbon = within(preview).getByTestId(INSPECT_TUNED);
    expect(ribbon.getAttribute("data-tuned")).toBe("upgraded");
    expect(ribbon.querySelector(".inspect-tuned-ribbon")?.textContent).toBe("▲Buffed");
    const lines = Array.from(ribbon.querySelectorAll<HTMLElement>(".inspect-tuned-change"));
    expect(lines.map((line) => line.getAttribute("data-way"))).toEqual(["better"]);
    expect(lines[0]?.textContent).toBe("▲Damage 4 → 5 (better)");
    expect(within(preview).getByTestId(INSPECT_PRINTED).textContent).toContain("Deal 4 damage to a Unit.");
    // R5722000: Buff prints bold in the ribbon and has no glossary line.
    expect(preview.querySelector('[data-glossary-term="Buff"]')).toBeNull();
    fireEvent.pointerLeave(handRoot(), { pointerType: "mouse" });

    const sheet = sheetOf(handRoot());
    expect(within(sheet).getByTestId(INSPECT_TUNED).textContent).toContain("Damage 4 → 5");
    expect(within(sheet).getByTestId(INSPECT_PRINTED)).toBeInTheDocument();
  });

  it("R386 an untuned card, or one whose numbers stand at their printed values, carries no mark", () => {
    vi.useFakeTimers();
    renderBoard(handView({ defId: BOOK, cost: 1, params: { damage: 4 } }));
    const face = faceOf(handRoot());
    expect(face.getAttribute("data-tuned")).toBeNull();
    expect(face.querySelector(".cf-tuned, .cf-states, .cf-text-tuning")).toBeNull();
    const preview = hover(handRoot());
    expect(within(preview).queryByTestId(INSPECT_TUNED)).toBeNull();
    expect(within(preview).queryByTestId(INSPECT_PRINTED)).toBeNull();
    expect(preview.querySelector('[data-glossary-term="Buff"], [data-glossary-term="Nerf"]')).toBeNull();
  });

  it("R386 a fused card's text is filled from the view's numbers, never shows a brace, and marks nothing as moved", () => {
    const fused = fusedDef([def(BOOK), def("classic-020")], 3);
    expect(fused.params).toBeUndefined();
    expect(fused.base.text).toContain("{damage}");
    const view = baseView({
      you: emptySide("p1", { hand: [card({ instanceId: "h1", defId: fused.id, cost: 3, params: { damage: 7, discards: 1 } })] }),
      defs: { [fused.id]: fused },
    });
    renderBoard(view);
    const text = faceOf(handRoot()).querySelector(".card-text")?.textContent ?? "";
    expect(text).not.toContain("{");
    expect(text).toContain("Deal 7 damage");
    expect(faceOf(handRoot()).querySelector(".cf-tuned")).toBeNull();
  });
});

/* E39 enchantments */

describe("E39 enchantments: a glyph and words on every face that shows the card", () => {
  it("E39 R432 the words: \"Returns to hand · can't cost less than (2)\", \"Cast on draw\", \"Targets enemies\"", () => {
    expect(enchantmentWords({ kind: "returnAfterResolve", floor: 2 })).toBe("Returns to hand · can't cost less than (2)");
    expect(enchantmentWords({ kind: "castOnDraw" })).toBe("Cast on draw");
    expect(enchantmentWords({ kind: "targetEnemies" })).toBe("Targets enemies");
    expect(
      inPlay("classic-012", { enchantments: [{ kind: "castOnDraw" }, { kind: "targetEnemies" }, { kind: "castOnDraw" }] }).badges.map((badge) => badge.kind),
    ).toEqual(["castOnDraw", "targetEnemies"]);
  });

  it("E39 a hand card, a unit and a face-up backrow card each wear a badge per enchantment", () => {
    const enchantments = [{ kind: "returnAfterResolve", floor: 2 } as const, { kind: "castOnDraw" } as const, { kind: "targetEnemies" } as const];
    renderBoard(
      baseView({
        you: emptySide("p1", {
          hand: [card({ instanceId: "h1", defId: "classic-012", cost: 2, enchantments: [...enchantments] })],
          units: [unit("p1", { instanceId: "u1", defId: "core-004", enchantments: [{ kind: "returnAfterResolve", floor: 1 }] }), null, null, null, null],
          backrow: [faceUpBackrow("p1", { instanceId: "b1", defId: "classic-020", type: "Field Spell", enchantments: [{ kind: "castOnDraw" }] }), null, null, null, null],
        }),
      }),
    );
    const hand = Array.from(handRoot().querySelectorAll<HTMLElement>(".cf-state"));
    expect(hand.map((badge) => badge.getAttribute("data-enchantment"))).toEqual(["returnAfterResolve", "castOnDraw", "targetEnemies"]);
    expect(hand.map((badge) => badge.getAttribute("title"))).toEqual([
      "Returns to hand · can't cost less than (2)",
      "Cast on draw",
      "Targets enemies",
    ]);
    expect(hand[0]?.getAttribute("data-floor")).toBe("2");
    for (const badge of hand) expect(badge.querySelector("img.cf-icon"), badge.getAttribute("data-state") ?? "").not.toBeNull();
    // On a small face the first two show and the rest fold into "+n" (cardstate.css draws the fold).
    expect(handRoot().querySelector(".cf-states-more")?.textContent).toBe("+1");

    const minion = screen.getByTestId(testid.card("u1"));
    expect(minion.querySelector('.cf-state[data-enchantment="returnAfterResolve"]')?.getAttribute("title")).toBe(
      "Returns to hand · can't cost less than (1)",
    );
    const backrow = screen.getByTestId(testid.card("b1"));
    expect(backrow.querySelector('.cf-state[data-enchantment="castOnDraw"]')).not.toBeNull();
  });

  it("E39 the sheet lists each in words, and Cast on draw's glossary entry rides along", () => {
    vi.useFakeTimers();
    renderBoard(handView({ defId: "classic-012", cost: 2, enchantments: [{ kind: "castOnDraw" }, { kind: "targetEnemies" }] }));
    const sheet = sheetOf(handRoot());
    const lines = Array.from(within(sheet).getByTestId(INSPECT_STATES).querySelectorAll("li"));
    // #7349: the touch sheet spells the face's own set name first (StateNotes' set line).
    const set = must(def("classic-012").set, "classic-012 has a set");
    expect(lines.map((line) => line.getAttribute("data-state"))).toEqual(["set", "castOnDraw", "targetEnemies"]);
    expect(lines[0]?.textContent).toContain(setMarkOf(set).label);
    expect(sheet.querySelector('[data-state="tags"]'), "one whole tag prints no tags line").toBeNull();
    expect(lines.slice(1).map((line) => line.textContent)).toEqual(["Cast on draw", "Targets enemies"]);
    expect(sheet.querySelector('[data-glossary-term="Cast on draw"]')).not.toBeNull();
  });

  it("E39 a card with none has no badge and no line", () => {
    renderBoard(handView({ defId: "classic-012", cost: 2, enchantments: [] }));
    expect(handRoot().querySelector(".cf-states")).toBeNull();
    expect(stateBadges(inPlay("classic-012"))).toEqual([]);
  });
});

/* E21 backrow piles */

describe("E21 a backrow pile shows its depth, as a unit pile does", () => {
  it("E21 a face-up top with cards under it, and a face-down one, each show the count in their zone", () => {
    const faceDownPile = { faceDown: true, cost: 2, buried: 1 } as unknown as BackrowView;
    renderBoard(
      baseView({
        you: emptySide("p1", {
          backrow: [faceUpBackrow("p1", { instanceId: "b1", defId: "classic-020", type: "Field Spell", buried: 2 }), faceDownPile, null, null, null],
        }),
      }),
    );
    const first = screen.getByTestId(testid.zone("you", "backrow", 1));
    const pile = must(first.querySelector<HTMLElement>(":scope > .backrow-pile"), "the first zone's depth");
    // A press opens the pile as a wheel (issue #124), so the depth is a button, not a span.
    expect(pile.tagName).toBe("BUTTON");
    expect(pile.getAttribute("data-buried")).toBe("2");
    expect(pile.textContent).toBe("2");
    expect(pile.getAttribute("title")).toBe(PILE_WORDS);
    expect(pile.classList.contains("buried-badge")).toBe(true);
    // Beside the card, not inside it: the card's own root is untouched.
    expect(screen.getByTestId(testid.card("b1")).querySelector(".backrow-pile")).toBeNull();

    const second = screen.getByTestId(testid.zone("you", "backrow", 2));
    expect(second.querySelector(":scope > .backrow-pile")?.getAttribute("data-buried")).toBe("1");
  });

  it("E21 a backrow card with nothing under it shows no depth", () => {
    renderBoard(
      baseView({
        you: emptySide("p1", {
          backrow: [faceUpBackrow("p1", { instanceId: "b1" }), { faceDown: true, cost: 1 }, null, null, null],
        }),
      }),
    );
    expect(document.querySelector(".backrow-pile")).toBeNull();
  });
});

describe("E21 the pile badge's stylesheets", () => {
  function sheet(fromWeb: string): string {
    for (const candidate of [fromWeb, `apps/web/${fromWeb}`]) {
      const path = resolve(process.cwd(), candidate);
      if (existsSync(path)) return readFileSync(path, "utf8");
    }
    throw new Error(`${fromWeb} not found from ${process.cwd()}`);
  }

  function block(css: string, selector: string): string {
    const at = css.indexOf(`${selector} {`);
    expect(at, `a rule for ${selector}`).toBeGreaterThanOrEqual(0);
    return css.slice(at, css.indexOf("}", at));
  }

  it("E21 the badge reads as the badge, not an app-shell button: board.css outranks index.css's padding", () => {
    const rule = block(sheet("src/game/board.css"), ".board button.buried-badge");
    expect(rule).toMatch(/padding:\s*0 var\(--space-1\)/);
    expect(rule).toMatch(/border:\s*0/);
  });

  it("E21 a backrow pile's badge takes a press: its rule sets no pointer-events: none", () => {
    const rule = block(sheet("src/cards/cardstate.css"), ".zone > .backrow-pile");
    expect(rule).not.toMatch(/pointer-events:\s*none/);
  });
});

/* R383 Animated */

describe("R383 Animated: its face prints the Unit it becomes, and a card standing as a Unit says so", () => {
  it("R383 an Animated Field Trap in hand and in the collection shows its attack and health; another Field Trap shows none", () => {
    renderBoard(handView({ defId: "classic-005", cost: 2 }));
    const face = faceOf(handRoot());
    expect(face.getAttribute("data-card-type")).toBe("Field Trap");
    expect(face.querySelector(".cf-atk")?.getAttribute("data-face-attack")).toBe("1");
    expect(face.querySelector(".cf-hp")?.getAttribute("data-face-health")).toBe("4");
    cleanup();

    const collection = render(<CardFace face={faceModel({ defId: "classicplus-012-8", def: def("classicplus-012-8"), radiant: true })} />);
    expect(collection.container.querySelector(".cf-atk")?.getAttribute("data-face-attack")).toBe("14");
    expect(collection.container.querySelector(".cf-hp")?.getAttribute("data-face-health")).toBe("6");
    cleanup();

    const plain = render(<CardFace face={faceModel({ defId: "core-018", def: def("core-018"), radiant: false })} />);
    expect(plain.container.querySelector(".cf-stats")).toBeNull();
  });

  it("R383 a card standing in a unit zone: the minion's cog treatment, and its preview's words and glossary say where it goes back", () => {
    vi.useFakeTimers();
    renderBoard(
      baseView({
        you: emptySide("p1", {
          units: [
            unit("p1", { instanceId: "u1", defId: "classicplus-012-8", attack: 10, maxHealth: 3, health: 3, keywords: [{ kind: "Rush" }], animated: { home: 2 } }),
            null,
            null,
            null,
            null,
          ],
          reserved: { units: [false, false, false, false, false], backrow: [false, true, false, false, false] },
        }),
      }),
    );
    const root = screen.getByTestId(testid.card("u1"));
    expect(root.querySelector('[data-keyword-fx="Animated on your turn"]')).not.toBeNull();
    // The rail leaves the cog to the treatment.
    expect(root.querySelector('.cf-state[data-state="animated"]')).toBeNull();
    const preview = hover(root);
    expect(preview.querySelector('.cf-state[data-state="animated"]')?.getAttribute("data-animated")).toBe("2");
    expect(within(preview).getByTestId(INSPECT_STATES).textContent).toBe(animatedWords({ home: 2 }, "Field Spell"));
    expect(animatedWords({ home: 2 }, "Field Spell")).toBe(
      "Animated on your turn: back to its backrow (lane 2) at the end of its controller's turn",
    );
    expect(animatedWords({}, "Field Trap")).toBe("Animated: this Field Trap stands in a unit zone as a Unit");
    expect(preview.querySelector('[data-glossary-term="Animated on your turn"]')).not.toBeNull();
  });
});

/* B5 E35 Berserk */

describe("B5 E35 Berserk: a sword badge on the unit, in its glossary row's words", () => {
  it("E35 a Berserk unit wears the badge on the board and says why in its preview; a calm one wears none", () => {
    vi.useFakeTimers();
    renderBoard(
      baseView({
        you: emptySide("p1", {
          units: [unit("p1", { instanceId: "u1", defId: "classicplus-019-5", berserk: true }), unit("p1", { instanceId: "u2", defId: "classicplus-019-5" }), null, null, null],
        }),
      }),
    );
    const root = screen.getByTestId(testid.card("u1"));
    expect(root.querySelector('.cf-state[data-state="berserk"]')?.getAttribute("aria-label")).toBe(BERSERK_WORDS);
    expect(screen.getByTestId(testid.card("u2")).querySelector('.cf-state[data-state="berserk"]')).toBeNull();
    const preview = hover(root);
    expect(within(preview).getByTestId(INSPECT_STATES).textContent).toBe(BERSERK_WORDS);
    // The same words announce it (`marked`, "berserk"), in the crimson the engine's "red" names.
    expect(markWords("berserk").text).toBe(BERSERK_WORDS);
    expect(markColorOf("red")).toBe("red");
  });
});

/* R1174000 Frozen */

describe("R1174000 Frozen: a frost badge on a Frozen unit, on either seat", () => {
  it("R1174000 a Frozen unit wears the snowflake badge and says why in its preview; a thawed one wears none", () => {
    vi.useFakeTimers();
    renderBoard(
      baseView({
        you: emptySide("p1", {
          units: [unit("p1", { instanceId: "u1", defId: "core-008", frozen: true }), unit("p1", { instanceId: "u2", defId: "core-008" }), null, null, null],
        }),
        opponent: emptySide("p2", {
          units: [unit("p2", { instanceId: "u3", defId: "core-008", frozen: true }), null, null, null, null],
        }),
      }),
    );
    const root = screen.getByTestId(testid.card("u1"));
    const badge = root.querySelector('.cf-state[data-state="frozen"]');
    expect(badge?.getAttribute("aria-label")).toBe(FROZEN_WORDS);
    expect(badge?.textContent).toBe(FROZEN_GLYPH);
    expect(screen.getByTestId(testid.card("u2")).querySelector('.cf-state[data-state="frozen"]')).toBeNull();
    expect(screen.getByTestId(testid.card("u3")).querySelector('.cf-state[data-state="frozen"]')).not.toBeNull();
    const preview = hover(root);
    expect(within(preview).getByTestId(INSPECT_STATES).textContent).toBe(FROZEN_GLYPH + FROZEN_WORDS);
    // The same words announce the freeze and its thaw (`marked`, "frozen"), in the engine's "cyan".
    expect(markWords("frozen").text).toBe(FROZEN_WORDS);
    expect(markColorOf("cyan")).toBe("cyan");
  });
});

/* R3536005 Evolved */

describe("R3536005 Evolved: a star badge and a glow on an Evolved unit, on either seat", () => {
  it("R3536005 an Evolved unit wears the star badge and the glow; an unevolved one neither", () => {
    vi.useFakeTimers();
    renderBoard(
      baseView({
        you: emptySide("p1", {
          units: [unit("p1", { instanceId: "u1", defId: "core-008", evolved: true }), unit("p1", { instanceId: "u2", defId: "core-008" }), null, null, null],
        }),
        opponent: emptySide("p2", {
          units: [unit("p2", { instanceId: "u3", defId: "core-008", evolved: true }), null, null, null, null],
        }),
      }),
    );
    const root = screen.getByTestId(testid.card("u1"));
    const badge = root.querySelector('.cf-state[data-state="evolved"]');
    expect(badge?.getAttribute("aria-label")).toBe(EVOLVED_WORDS);
    expect(badge?.textContent).toBe(EVOLVED_GLYPH);
    expect(root.getAttribute("data-evolved")).toBe("true");
    expect(screen.getByTestId(testid.card("u2")).querySelector('.cf-state[data-state="evolved"]')).toBeNull();
    expect(screen.getByTestId(testid.card("u2")).getAttribute("data-evolved")).toBeNull();
    expect(screen.getByTestId(testid.card("u3")).querySelector('.cf-state[data-state="evolved"]')).not.toBeNull();
    const preview = hover(root);
    expect(within(preview).getByTestId(INSPECT_STATES).textContent).toBe(EVOLVED_GLYPH + EVOLVED_WORDS);
  });
});

/* R1839000 Dormant */

describe("R1839000 Dormant: a moon badge and its countdown on a Dormant card, on either seat, from the view alone", () => {
  it("R1839000 R1839001 a Dormant card wears the moon with the turns its countdown has left, or the moon alone; an awake one wears none", () => {
    vi.useFakeTimers();
    renderBoard(
      baseView({
        you: emptySide("p1", {
          units: [
            unit("p1", { instanceId: "u1", defId: "core-008", slumber: { turns: 2 }, canAct: false }),
            unit("p1", { instanceId: "u2", defId: "core-008" }),
            unit("p1", { instanceId: "u4", defId: "core-008", slumber: {}, canAct: false }),
            null,
            null,
          ],
        }),
        opponent: emptySide("p2", {
          units: [unit("p2", { instanceId: "u3", defId: "core-008", slumber: { turns: 1 } }), null, null, null, null],
        }),
      }),
    );
    const root = screen.getByTestId(testid.card("u1"));
    const badge = root.querySelector('.cf-state[data-state="dormant"]');
    expect(badge?.getAttribute("aria-label")).toBe(dormantWords(2));
    expect(badge?.textContent).toBe(`${DORMANT_GLYPH}2`);
    expect(screen.getByTestId(testid.card("u2")).querySelector('.cf-state[data-state="dormant"]')).toBeNull();
    // With no countdown, the moon alone, and the words say an effect must awaken it.
    const waiting = screen.getByTestId(testid.card("u4")).querySelector('.cf-state[data-state="dormant"]');
    expect(waiting?.textContent).toBe(DORMANT_GLYPH);
    expect(waiting?.getAttribute("aria-label")).toBe(DORMANT_WORDS);
    // The opponent's Dormant card shows its countdown too: a status is public.
    const theirs = screen.getByTestId(testid.card("u3")).querySelector('.cf-state[data-state="dormant"]');
    expect(theirs?.textContent).toBe(`${DORMANT_GLYPH}1`);
    expect(theirs?.getAttribute("aria-label")).toBe(DORMANT_NEXT_TURN_WORDS);
    const preview = hover(root);
    expect(within(preview).getByTestId(INSPECT_STATES).textContent).toBe(`${DORMANT_GLYPH}2${dormantWords(2)}`);
  });
});

/* #2437 Temporary */

describe("#2437 Temporary: an hourglass badge with the count left, on a hand card alone", () => {
  it("#2437 the words and the glyph", () => {
    expect(temporaryWords(1)).toBe("Temporary 1: discarded at the end of its owner's turn");
    expect(temporaryWords(3)).toBe("Temporary 3: discarded after 3 of its owner's ends of turn");
    expect(TEMPORARY_GLYPH.startsWith("\u231B")).toBe(true);
  });

  it("#2437 a hand card with plain Temporary, Temporary 1 and Temporary 3 wears the hourglass with its count, its words as tooltip and name, on the fuchsia disc", () => {
    const keywords = (n?: number): Keyword[] => [n === undefined ? { kind: "Temporary" } : { kind: "Temporary", n }];
    renderBoard(
      baseView({
        you: emptySide("p1", {
          hand: [
            card({ instanceId: "h1", keywords: keywords() }),
            card({ instanceId: "h2", keywords: keywords(1) }),
            card({ instanceId: "h3", keywords: keywords(3) }),
          ],
        }),
      }),
    );
    for (const [id, n] of [
      ["h1", 1],
      ["h2", 1],
      ["h3", 3],
    ] as const) {
      const badge = must(
        screen.getByTestId(testid.handCard(id)).querySelector<HTMLElement>('.cf-state[data-state="temporary"]'),
        `${id}'s Temporary badge`,
      );
      expect(badge.textContent, id).toBe(`${TEMPORARY_GLYPH}${String(n)}`);
      expect(badge.getAttribute("data-temporary"), id).toBe(String(n));
      expect(badge.getAttribute("title"), id).toBe(temporaryWords(n));
      expect(badge.getAttribute("aria-label"), id).toBe(temporaryWords(n));
      expect(badge.getAttribute("role"), id).toBe("img");
      expect(badge.style.getPropertyValue("--cf-temporary-rim"), id).toBe(MARK_PALETTES[TEMPORARY_LAST_COLOR].rim);
      expect(badge.style.getPropertyValue("--cf-temporary-glow"), id).toBe(MARK_PALETTES[TEMPORARY_LAST_COLOR].glow);
    }
  });

  it("#2437 a printed Temporary the view lists no keywords for reads its printed count", () => {
    renderBoard(handView({ defId: "meditative-022-1", cost: 0 }));
    const badge = must(handRoot().querySelector<HTMLElement>('.cf-state[data-state="temporary"]'), "Fortify Mind's Temporary badge");
    expect(badge.getAttribute("data-temporary")).toBe("1");
  });

  it("#2437 the inspect overlays spell it out", () => {
    vi.useFakeTimers();
    renderBoard(handView({ keywords: [{ kind: "Temporary", n: 2 }] }));
    const preview = hover(handRoot());
    expect(within(preview).getByTestId(INSPECT_STATES).textContent).toContain(temporaryWords(2));
  });

  it("#2437 a card with no Temporary, and a Temporary card off the hand, get none", () => {
    renderBoard(handView({}));
    expect(handRoot().querySelector('[data-state="temporary"]')).toBeNull();
    cleanup();
    const keywords: Keyword[] = [{ kind: "Temporary", n: 1 }];
    renderBoard(
      baseView({
        you: emptySide("p1", {
          units: [unit("p1", { instanceId: "u1", keywords }), null, null, null, null],
          backrow: [faceUpBackrow("p1", { instanceId: "b1", keywords }), null, null, null, null],
          resolving: [card({ instanceId: "r1", keywords })],
        }),
      }),
    );
    for (const id of ["u1", "b1", "r1"]) {
      const root = screen.getByTestId(testid.card(id));
      expect(root.querySelector('[data-state="temporary"]'), id).toBeNull();
      expect(root.querySelector("[data-temporary]"), id).toBeNull();
    }
    expect(stateBadges(inPlay("meditative-022-1")).map((badge) => badge.kind)).not.toContain("temporary");
    const inHand = stateBadges(inPlay("meditative-022-1", { inHand: true })).find((badge) => badge.kind === "temporary");
    expect(inHand?.data["data-temporary"]).toBe("1");
  });

  it("#2437 the badge sits right after the Brittle count", () => {
    const kinds = stateBadges(inPlay("meditative-022-1", { inHand: true, brittle: 2, enchantments: [{ kind: "castOnDraw" }] })).map(
      (badge) => badge.kind,
    );
    expect(kinds.slice(0, 3)).toEqual(["brittle", "temporary", "castOnDraw"]);
  });
});

/* R1848000 Frozen forever */

describe("R1848000 Frozen forever: the frost badge says it never thaws, on either seat", () => {
  it("R1848000 a unit Frozen forever wears the frost badge in its own words; one Frozen until it thaws keeps the old ones", () => {
    vi.useFakeTimers();
    renderBoard(
      baseView({
        you: emptySide("p1", {
          units: [unit("p1", { instanceId: "u1", defId: "core-008", frozen: true, frozenForever: true }), unit("p1", { instanceId: "u2", defId: "core-008", frozen: true }), null, null, null],
        }),
        opponent: emptySide("p2", {
          units: [unit("p2", { instanceId: "u3", defId: "core-008", frozen: true, frozenForever: true }), null, null, null, null],
        }),
      }),
    );
    const forever = screen.getByTestId(testid.card("u1")).querySelector('.cf-state[data-state="frozen"]');
    expect(forever?.getAttribute("aria-label")).toBe(FROZEN_FOREVER_WORDS);
    expect(forever?.textContent).toBe(FROZEN_GLYPH);
    const thawing = screen.getByTestId(testid.card("u2")).querySelector('.cf-state[data-state="frozen"]');
    expect(thawing?.getAttribute("aria-label")).toBe(FROZEN_WORDS);
    const theirs = screen.getByTestId(testid.card("u3")).querySelector('.cf-state[data-state="frozen"]');
    expect(theirs?.getAttribute("aria-label")).toBe(FROZEN_FOREVER_WORDS);
  });
});

/* R1852000 Starship */

describe("R1852000 the Starship: a comet badge with its pieces on a Dormant Starship, and its launched name, from the view alone", () => {
  it("R1852000 R1852005 a Dormant Starship wears the comet with its piece count on either seat, and a launched one prints the name it took", () => {
    vi.useFakeTimers();
    const pieces = [{ defId: "core-008" }, { defId: "core-011", radiant: true as const }];
    renderBoard(
      baseView({
        you: emptySide("p1", {
          units: [
            unit("p1", { instanceId: "u1", defId: "core-008", slumber: {}, starship: { pieces }, canAct: false }),
            unit("p1", { instanceId: "u2", defId: "core-008" }),
            unit("p1", { instanceId: "u4", defId: "core-008", starship: { pieces, name: "Ember of Departure", launched: 1 } }),
            null,
            null,
          ],
        }),
        opponent: emptySide("p2", {
          units: [unit("p2", { instanceId: "u3", defId: "core-008", slumber: {}, starship: { pieces: [{ defId: "core-008" }] } }), null, null, null, null],
        }),
      }),
    );
    const root = screen.getByTestId(testid.card("u1"));
    const badge = root.querySelector('.cf-state[data-state="starship"]');
    expect(badge?.textContent).toBe(`${STARSHIP_GLYPH}2`);
    expect(badge?.getAttribute("aria-label")).toBe(starshipWords(2, false));
    expect(badge?.getAttribute("data-starship")).toBe("dormant");
    // It is Dormant too, with the moon beside the comet.
    expect(root.querySelector('.cf-state[data-state="dormant"]')).not.toBeNull();
    expect(screen.getByTestId(testid.card("u2")).querySelector('.cf-state[data-state="starship"]')).toBeNull();
    // The opponent's Dormant Starship shows its pieces too: the memory is public.
    const theirs = screen.getByTestId(testid.card("u3")).querySelector('.cf-state[data-state="starship"]');
    expect(theirs?.textContent).toBe(`${STARSHIP_GLYPH}1`);
    // A launched Starship wears the launched comet and prints the name it took.
    const launched = screen.getByTestId(testid.card("u4"));
    const comet = launched.querySelector('.cf-state[data-state="starship"]');
    expect(comet?.getAttribute("data-starship")).toBe("launched");
    expect(comet?.getAttribute("aria-label")).toBe(starshipWords(2, true));
    expect(launched.textContent).toContain("Ember of Departure");
  });
});

/* ----------------------------------------------------------------------------- MD-B6 R943 Created */

describe("MD-B6 R943 R2647000: a Created card says so in its hover preview, not on its face", () => {
  it("R943 R2647000 a Created card wears no Created mark on the board, in hand or in the backrow; its preview's state notes say it", () => {
    vi.useFakeTimers();
    renderBoard(
      baseView({
        you: emptySide("p1", {
          units: [unit("p1", { instanceId: "u1", defId: "classicplus-019-5", created: true }), unit("p1", { instanceId: "u2", defId: "classicplus-019-5" }), null, null, null],
          hand: [card({ instanceId: "h1", defId: "core-004", cost: 1, created: true })],
          backrow: [faceUpBackrow("p1", { instanceId: "b1", created: true }), null, null, null, null],
        }),
      }),
    );
    for (const root of [screen.getByTestId(testid.card("u1")), screen.getByTestId(testid.card("u2")), handRoot(), screen.getByTestId(testid.card("b1"))]) {
      faceOf(root);
      expect(root.querySelector('.cf-state[data-state="created"]')).toBeNull();
    }
    expect(stateBadges(inPlay("classicplus-019-5", { created: true })).map((badge) => badge.kind)).toContain("created");
    const preview = hover(handRoot());
    expect(preview.querySelector('.cf-state[data-state="created"]')).toBeNull();
    const line = must(within(preview).getByTestId(INSPECT_STATES).querySelector<HTMLElement>('.inspect-state[data-state="created"]'), "the Created line");
    expect(line.textContent).toContain("Created: made during the game");
  });

  const createdLine = (root: HTMLElement): string =>
    must(within(root).getByTestId(INSPECT_STATES).querySelector<HTMLElement>('.inspect-state[data-state="created"] .inspect-state-words'), "the Created line").textContent ?? "";

  it("R8748000 the hover preview and the inspect sheet name the card that made a Created card", () => {
    vi.useFakeTimers();
    renderBoard(
      baseView({
        opponent: emptySide("p2", {
          units: [unit("p2", { instanceId: "u1", defId: "classicplus-019-5", created: true, maker: "classicplus-012" }), null, null, null, null],
        }),
      }),
    );
    const words = `Created by ${def("classicplus-012").name}`;
    const root = screen.getByTestId(testid.card("u1"));
    expect(createdLine(hover(root))).toBe(words);
    expect(root.querySelector('.cf-state[data-state="created"]')).toBeNull();
    expect(createdLine(sheetOf(root))).toBe(words);
  });

  it("R9534001 a past version says so under the Created line, and its name ends with its version", () => {
    vi.useFakeTimers();
    const past = "classicplus-019-5@v0.6.7b";
    renderBoard(
      baseView({
        opponent: emptySide("p2", {
          units: [unit("p2", { instanceId: "u1", defId: past, created: true, maker: "classicplus-012" }), unit("p2", { instanceId: "u2", defId: "classicplus-019-5", created: true }), null, null, null],
        }),
        defs: { [past]: { ...def("classicplus-019-5"), id: past } },
      }),
    );
    const root = screen.getByTestId(testid.card("u1"));
    const name = `${def("classicplus-019-5").name} [v0.6.7b]`;
    expect(faceOf(root)).toHaveTextContent(name);
    for (const overlay of [hover(root), sheetOf(root)]) {
      expect(overlay).toHaveTextContent(name);
      const lines = [...within(overlay).getByTestId(INSPECT_STATES).querySelectorAll('.inspect-state[data-state="created"], .inspect-state[data-state="past"]')];
      expect(lines.map((line) => line.querySelector(".inspect-state-words")?.textContent)).toEqual([
        `Created by ${def("classicplus-012").name}`,
        "Past card: as it was in v0.6.7b",
      ]);
    }
    expect(root.querySelector('.cf-state[data-state="past"]')).toBeNull();
    expect(faceOf(screen.getByTestId(testid.card("u2")))).not.toHaveTextContent("[");
  });

  it("R8748000 a Created card with no maker told keeps the generic line", () => {
    renderBoard(baseView({ you: emptySide("p1", { hand: [card({ instanceId: "h1", defId: "core-t-coin", cost: 0, created: true })] }) }));
    expect(createdLine(sheetOf(handRoot()))).toBe("Created: made during the game");
  });
});

/* B2.7 face type */

describe("B2.7 a card the view gives a type of its own draws as that type", () => {
  it("B2.7 Blood Moon's Radiant face is a Field Trap: in hand by the view's type, in the collection by its face's", () => {
    renderBoard(handView({ defId: "classicplus-022", radiant: true, cost: 1, type: "Field Trap" }));
    const face = faceOf(handRoot());
    expect(face.getAttribute("data-card-type")).toBe("Field Trap");
    expect(face.querySelector(".card-type")?.textContent).toBe("Field Trap");
    expect(face.querySelector(".cf-art")?.className).toContain("cf-art--notched");
    expect(faceModel({ defId: "classicplus-022", def: def("classicplus-022"), radiant: true }).type).toBe("Field Trap");
    expect(faceModel({ defId: "classicplus-022", def: def("classicplus-022"), radiant: false }).type).toBe("Trap");
  });

  it("B2.7 a face-up backrow card draws as the type its view names", () => {
    const entry = faceUpBackrow("p1", { instanceId: "b1", defId: "classicplus-022", radiant: true, type: "Field Trap" });
    renderBoard(baseView({ you: emptySide("p1", { backrow: [entry, null, null, null, null] }) }));
    const face = faceOf(screen.getByTestId(testid.card("b1")));
    expect(face.getAttribute("data-card-type")).toBe("Field Trap");
    expect(face.querySelector(".card-type")?.textContent).toBe("Field Trap");
  });
});

/* R1438 a given Lucky */

describe("R1438 a Lucky given to a card in hand rides on its face", () => {
  const BOOK = "classicplus-053"; // Book of Tokens: its base face prints no keyword, its Radiant face Lucky 1.

  it("R1438 a hand card the view gives Lucky shows it, summed with its printed Lucky", () => {
    const base = must(lookup(BOOK, false), "Book of Tokens");
    const radiant = must(lookup(BOOK, true), "Radiant Book of Tokens");
    const given = liveFace(base, card({ defId: BOOK, cost: 1, keywords: [{ kind: "Lucky", n: 1 }] }));
    expect(given.keywords).toEqual([{ kind: "Lucky", n: 1 }]);
    expect(given.gained).toEqual([{ kind: "Lucky", n: 1 }]);
    // The view keeps each Lucky entry (the printed one and the given one), and the face prints their sum once.
    const summed = liveFace(radiant, card({ defId: BOOK, radiant: true, cost: 1, keywords: [{ kind: "Lucky", n: 1 }, { kind: "Lucky", n: 1 }] }));
    expect(summed.gained).toEqual([{ kind: "Lucky", n: 2 }]);
    // A hand card the view gives no keywords has gained none: its printed Lucky is its text's.
    expect(liveFace(base, card({ defId: BOOK, cost: 1 })).gained).toEqual([]);
    expect(liveFace(radiant, card({ defId: BOOK, radiant: true, cost: 1 })).gained).toEqual([]);

    // On the board the hand card prints the sum after its text.
    renderBoard(handView({ defId: BOOK, radiant: true, cost: 1, keywords: [{ kind: "Lucky", n: 1 }, { kind: "Lucky", n: 1 }] }));
    const line = must(faceOf(handRoot()).querySelector<HTMLElement>(".cf-text-gained"), "the gained keywords");
    expect(line.getAttribute("data-gained")).toBe("Lucky 2");
    expect(line.textContent).toBe("Lucky 2");
  });
});

/* E36 lines of code */

// R693 (#88): lines of code is a hidden stat in a match. The view still carries every count (§5) and
// the face model reads it, which is what the collection's overlays print (inspect.test.tsx), but no
// overlay opened from the board ends with it.
describe("E36 a card's lines of code in the inspect overlays", () => {
  it("E36 R693 the board's hover preview and sheet end with no lines of code, though the face carries them", () => {
    vi.useFakeTimers();
    const gary = def("core-004");
    const loc = must(gary.loc, "Gary's count");
    expect(faceModel({ defId: "core-004", def: gary, radiant: false }).loc).toBe(loc);
    renderBoard(handView({ defId: "core-004", cost: 1, attack: 1, health: 1 }));
    expect(within(hover(handRoot())).queryByTestId(INSPECT_LOC)).toBeNull();
    fireEvent.pointerLeave(handRoot(), { pointerType: "mouse" });
    expect(within(sheetOf(handRoot())).queryByTestId(INSPECT_LOC)).toBeNull();
  });

  it("E36 a fused card's count is the sum its definition carries (the engine's Fuse adds its ingredients' up), and the board hides it (R693)", () => {
    vi.useFakeTimers();
    const first = def("core-004");
    const second = def("core-019");
    const sum = must(first.loc, "a count") + must(second.loc, "a count");
    const fused = { ...fusedDef([first, second], 4), loc: sum };
    expect(faceModel({ defId: fused.id, def: fused, radiant: false }).loc).toBe(sum);
    renderBoard(
      baseView({
        you: emptySide("p1", { hand: [card({ instanceId: "h1", defId: fused.id, cost: 4, attack: 2, health: 2 })] }),
        defs: { [fused.id]: fused },
      }),
    );
    expect(within(hover(handRoot())).queryByTestId(INSPECT_LOC)).toBeNull();
  });

  it("E36 a card nobody counted has no line", () => {
    vi.useFakeTimers();
    // A match-made definition the engine wrote no count on.
    const uncounted = { ...fusedDef([def("core-004"), def("core-019")], 4) };
    delete uncounted.loc;
    renderBoard(
      baseView({
        you: emptySide("p1", { hand: [card({ instanceId: "h1", defId: uncounted.id, cost: 4, attack: 2, health: 2 })] }),
        defs: { [uncounted.id]: uncounted },
      }),
    );
    expect(within(hover(handRoot())).queryByTestId(INSPECT_LOC)).toBeNull();
  });
});

/* the glossary of states */

describe("R512 the glossary beside a face explains the states it wears", () => {
  it("R512 Brittle, an added keyword, Cast on draw and Animated join the terms its text names; Buff and Nerf print bold with no line (R5722000)", () => {
    const face = inPlay("core-004", {
      brittle: 1,
      tuning: { attack: 1, health: -1, addKeywords: [{ kind: "Lifesteal" }] },
      enchantments: [{ kind: "castOnDraw" }],
      animated: {},
    });
    const ids = glossaryFor(face).map((entry) => entry.id);
    expect(ids).toEqual(expect.arrayContaining(["Cry", "Brittle", "Lifesteal", "Cast on draw", "Animated"]));
    expect(ids).not.toContain("Buff");
    expect(ids).not.toContain("Nerf");
    expect(glossaryFor(inPlay("core-004")).map((entry) => entry.id)).toEqual(["Cry"]);
  });
});

describe("#6937 the state badges' digits", () => {
  it("#6937 the folded +n and the buried depth write the reader's digits", () => {
    const restore = writeArabicDigits();
    try {
      const enchantments = [{ kind: "returnAfterResolve", floor: 2 } as const, { kind: "castOnDraw" } as const, { kind: "targetEnemies" } as const];
      renderBoard(
        baseView({
          you: emptySide("p1", {
            hand: [card({ instanceId: "h1", defId: "classic-012", cost: 2, enchantments: [...enchantments] })],
            backrow: [faceUpBackrow("p1", { instanceId: "b1", defId: "classic-020", type: "Field Spell", buried: 2 }), null, null, null, null],
          }),
        }),
      );
      expect(handRoot().querySelector(".cf-states-more")?.textContent).toBe(`+${arabicDigits(1)}`);
      const pile = must(screen.getByTestId(testid.zone("you", "backrow", 1)).querySelector<HTMLElement>(":scope > .backrow-pile"), "the depth");
      expect(pile.getAttribute("data-buried")).toBe("2");
      expect(pile.textContent).toBe(arabicDigits(2));
    } finally {
      restore();
    }
  });
});
