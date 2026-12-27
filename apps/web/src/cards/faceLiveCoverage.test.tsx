// Every live field a face is built from renders somewhere a player looks (SPEC §10.10).
//
// Upkeep: the map below (`ROWS`) has one row per live view field that reaches a face —
// `FaceSource`'s live inputs, every optional field of `InPlay`, `LiveStats`, and `LiveFacts`.
// Adding a view field without a rendering fails this file until its row is added: the totality
// test reads the generated view types (`wire/generated`, `game/faces.ts`) as text and fails naming
// any field the map does not cover, and every row is load-bearing (its without-field variant
// renders different output, so deleting the row's setup fails naming the field).
//
// The fixture is a real `CardView`/`UnitView` in a real `PlayerView`, rendered through each
// surface's own component — hand, field and backrow via `Board` (`game/Card.tsx`, `MinionFace`
// for field units), prompt options via `Prompt` (mulligan options), the drag ghost via `DragLayer`,
// pile dialog entries via `Board`'s graveyard pile, the log line via `Log`, the opponent's held-up
// play via `CardShowcase`, and inspect via the hover preview and the sheet — never one `CardFace`
// rendered eight times. #8484's drag ghost showed the wrong cost while every other surface was
// right, so rendering `CardFace` directly would pass while a surface lags.
//
// By-design hiding is expected, not asserted against: a compact backrow face prints no text, tags
// or stats; a full-art face prints no words (`R1017001`), so full art stays off; an unrevealed
// backrow card asserts the back/veil path (`R370`, `R371`), not face fields. No snapshots: every
// assertion names the field it checks, so a failure says which value went missing.
//
// No production code, no spec change, no ruling: a test-only change.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { CATALOG } from "@jackioh/cards";
import type {
  BackrowView,
  CardMark,
  PlayerView,
  UnitView,
} from "@jackioh/shared";

import { CARD_SETTINGS_DEFAULTS, closeInspect, writeCardSettings } from "./index.ts";
import { INSPECT_LIST_CARD, INSPECT_LIST_SHEET } from "./inspect/testids.ts";
import { cosmeticsOf, resetCosmeticsForTests, writeCardPick, type CosmeticId } from "./cosmetics.ts";
import { __resetSettingsForTests } from "../settings/store.ts";
import { renderBoard, withCatalog } from "../test/board.tsx";
import { baseView, card, emptySide, faceUpBackrow, fusedDef, unit } from "../test/fixtures.ts";
import { def } from "../test/catalog.ts";
import { hover } from "../test/ui.ts";
import Board from "../game/Board.tsx";
import { CatalogContext, lookupFromDefs } from "../game/catalog.ts";
import Prompt from "../game/Prompt.tsx";
import Log from "../game/Log.tsx";
import CardShowcase from "../game/showcase/CardShowcase.tsx";
import { showcaseTestid } from "../game/showcase/constants.ts";
import { pendingFor, withEvents } from "../test/fixtures.ts";
import { testid } from "../game/contract.ts";
import DragLayer from "../game/drag/DragLayer.tsx";
import { IDLE } from "../game/actions.ts";

const STEAL: CardMark = { mark: "steal", color: "purple" };
const GENERATOR = "core-004";

function crafted(): { id: string; defs: Record<string, ReturnType<typeof def>> } {
  const made = fusedDef([def("core-011"), def("core-089")], 1);
  return { id: made.id, defs: { [made.id]: made } };
}

/* Helpers: each surface through its real component. */

function handRoot(instanceId: string): HTMLElement {
  return screen.getByTestId(testid.handCard(instanceId));
}

function cardRoot(instanceId: string): HTMLElement {
  return screen.getByTestId(testid.card(instanceId));
}

function renderMax(view: PlayerView = maxedView()): void {
  renderBoard(view);
}

/** The inspect sheet for `root`, opened with the keyboard the way a player opens it. */
function sheetOf(root: HTMLElement): HTMLElement {
  fireEvent.keyDown(root, { key: "i" });
  return screen.getByTestId("inspect-sheet");
}

/** The hover preview for `root`, through the real hover trigger. */
function previewOf(root: HTMLElement): HTMLElement {
  return hover(root);
}

function mount(row: Row, view: PlayerView): void {
  cleanup();
  (row.render ?? renderMax)(view);
}

function targetRoot(row: Row): HTMLElement {
  return row.target.startsWith("h-") ? handRoot(row.target) : cardRoot(row.target);
}

/** The surface output a row asserts against, for the load-bearing comparison. */
function surfaceHtml(row: Row): string {
  if (row.surface === "board") return document.body.innerHTML;
  if (row.surface === "sheet") {
    const html = sheetOf(targetRoot(row)).outerHTML;
    act(() => {
      closeInspect();
    });
    return html;
  }
  return previewOf(targetRoot(row)).outerHTML;
}

/** Clone the maxed view so a row can unset its field without touching the fixture. */
function withoutField(strip: (view: PlayerView) => void): PlayerView {
  const view = structuredClone(maxedView());
  strip(view);
  return view;
}

function findCard(view: PlayerView, instanceId: string): Exclude<PlayerView["you"]["hand"], { count: number }>[number] {
  const hand = view.you.hand;
  if (!Array.isArray(hand)) throw new Error("the hand is a count");
  const found = hand.find((entry) => entry.instanceId === instanceId);
  if (found === undefined) throw new Error(`no hand card ${instanceId}`);
  return found;
}

function findUnit(view: PlayerView, instanceId: string): UnitView {
  for (const side of [view.you, view.opponent]) {
    for (const entry of side.units) {
      if (entry !== null && entry.instanceId === instanceId) return entry;
    }
  }
  throw new Error(`no unit ${instanceId}`);
}

function findBackrow(view: PlayerView, instanceId: string): Extract<BackrowView, { faceDown: false }> {
  for (const side of [view.you, view.opponent]) {
    for (const entry of side.backrow) {
      if (entry !== null && !entry.faceDown && entry.instanceId === instanceId) return entry;
    }
  }
  throw new Error(`no backrow card ${instanceId}`);
}

/* The field-to-selector map.
 *
 * One row per live view field that reaches a face. `strip` unsets the field (or restores the
 * printed value where the view type requires one); `expectPresent` fails naming the field while
 * the maxed view does not render it. The load-bearing test renders the stripped variant and fails
 * naming the field while the surface's output is unchanged.
 */

type Source = "FaceSource" | "InPlay" | "LiveStats" | "LiveFacts";
type Surface = "board" | "sheet" | "preview";

type Row = {
  source: Source;
  field: string;
  /** The card whose face carries the field, for failure messages. */
  target: string;
  surface: Surface;
  strip: (view: PlayerView) => void;
  expectPresent: () => void;
  /** How to mount the view; default is the plain board. */
  render?: (view: PlayerView) => void;
};

/** A non-default border pick, so the Created card's generator visibly dresses it (R1956001). */
function createdBorderPick(): CosmeticId {
  const borders = cosmeticsOf("border").filter((entry) => !entry.default);
  const pick = borders[0];
  if (pick === undefined) throw new Error("no non-default border pick");
  return pick.id;
}

function textOf(root: Element | null, selector: string, field: string): string {
  const node = root?.querySelector(selector);
  if (node === null || node === undefined) throw new Error(`${field}: no ${selector} on the face`);
  return node.textContent ?? "";
}

function attrOf(root: Element, selector: string, attr: string, field: string): string | null {
  const node = selector === ":root" ? root : root.querySelector(selector);
  if (node === null) throw new Error(`${field}: no ${selector} on the face`);
  return node.getAttribute(attr);
}

/** A Discover of one card from its own definition, keyed by `option`: its place, or its past id. */
function pastOffer(option: string): NonNullable<PlayerView["pending"]> {
  const face = def("core-013");
  return pendingFor("discover", [{ key: `mode:${option}`, label: face.name, defId: face.id, face }], { prompt: "Discover a card" });
}

const ROWS: Row[] = [
  {
    source: "FaceSource",
    field: "liveCost",
    target: "h-max",
    surface: "board",
    strip: (view) => {
      findCard(view, "h-max").cost = 1;
    },
    expectPresent: () => {
      const gem = handRoot("h-max").querySelector(".cost-gem");
      if (gem === null) throw new Error("liveCost: no .cost-gem on the hand face");
      expect(gem.getAttribute("data-cost"), "liveCost").toBe("0");
      expect(gem.getAttribute("data-tone"), "liveCost").toBe("down");
    },
  },
  {
    source: "FaceSource",
    field: "liveEmbiggenCost",
    target: "h-emb",
    surface: "board",
    strip: (view) => {
      delete findCard(view, "h-emb").embiggenCost;
    },
    expectPresent: () => {
      const alt = handRoot("h-emb").querySelector(".cf-cost-alt");
      if (alt === null) throw new Error("liveEmbiggenCost: no .cf-cost-alt beside the gem");
      expect(alt.textContent, "liveEmbiggenCost").toBe("2");
    },
  },
  {
    source: "FaceSource",
    field: "fixedX",
    target: "h-x",
    surface: "board",
    strip: (view) => {
      delete findCard(view, "h-x").fixedX;
    },
    expectPresent: () => {
      const gem = handRoot("h-x").querySelector(".cost-gem");
      if (gem === null) throw new Error("fixedX: no .cost-gem on the hand face");
      expect(gem.textContent?.trim(), "fixedX").toBe("3");
    },
  },
  {
    source: "FaceSource",
    field: "live",
    target: "h-max",
    surface: "board",
    strip: (view) => {
      const found = findCard(view, "h-max");
      delete found.attack;
      delete found.health;
    },
    expectPresent: () => {
      const face = handRoot("h-max").querySelector(".cf");
      if (face === null) throw new Error("live: no .cf on the hand card");
      expect(attrOf(face, ".cf-atk", "data-face-attack", "live"), "live").toBe("14");
      expect(attrOf(face, ".cf-hp", "data-face-health", "live"), "live").toBe("13");
    },
  },
  {
    source: "FaceSource",
    field: "inPlay",
    target: "h-max",
    surface: "board",
    strip: (view) => {
      const found = findCard(view, "h-max");
      delete found.attack;
      delete found.health;
      delete found.keywords;
      delete found.preview;
      delete found.brittle;
      delete found.element;
      delete found.rank;
      delete found.enchantments;
      delete found.marks;
      delete found.playReason;
      delete found.created;
      delete found.evolved;
    },
    expectPresent: () => {
      const face = handRoot("h-max").querySelector(".cf");
      if (face === null) throw new Error("inPlay: no .cf on the hand card");
      expect(face.getAttribute("data-in-play"), "inPlay").toBe("true");
    },
  },
  {
    source: "FaceSource",
    field: "tags",
    target: "h-max",
    surface: "board",
    strip: (view) => {
      delete findCard(view, "h-max").tags;
    },
    expectPresent: () => {
      const chip = handRoot("h-max").querySelector('.cf-tag[data-tag="Felinor"]');
      if (chip === null) throw new Error("tags: no granted Felinor chip on the hand face");
    },
  },
  {
    source: "FaceSource",
    field: "chinese",
    target: "h-max",
    surface: "board",
    strip: (view) => {
      delete findCard(view, "h-max").chinese;
    },
    expectPresent: () => {
      const name = textOf(handRoot("h-max"), ".card-name", "chinese");
      expect(name === "Mr. Vanilla", "chinese").toBe(false);
    },
  },
  {
    source: "FaceSource",
    field: "radiant",
    target: "h-max",
    surface: "board",
    strip: (view) => {
      findCard(view, "h-max").radiant = false;
    },
    expectPresent: () => {
      const face = handRoot("h-max").querySelector(".cf");
      if (face === null) throw new Error("radiant: no .cf on the hand card");
      expect(face.getAttribute("data-radiant-face"), "radiant").toBe("true");
    },
  },
  {
    source: "InPlay",
    field: "heroic",
    target: "u-max",
    surface: "board",
    strip: (view) => {
      delete findUnit(view, "u-max").heroic;
    },
    expectPresent: () => {
      expect(cardRoot("u-max").getAttribute("data-mighty"), "heroic").toBe("true");
    },
  },
  {
    source: "InPlay",
    field: "handStats",
    target: "h-max",
    surface: "board",
    strip: (view) => {
      const found = findCard(view, "h-max");
      delete found.attack;
      delete found.health;
    },
    expectPresent: () => {
      const face = handRoot("h-max").querySelector(".cf");
      if (face === null) throw new Error("handStats: no .cf on the hand card");
      expect(attrOf(face, ".cf-atk", "data-tone", "handStats"), "handStats").toBe("buffed");
      expect(attrOf(face, ".cf-hp", "data-tone", "handStats"), "handStats").toBe("buffed");
    },
  },
  {
    source: "InPlay",
    field: "handKeywords",
    target: "h-max",
    surface: "board",
    strip: (view) => {
      delete findCard(view, "h-max").keywords;
    },
    expectPresent: () => {
      // The gained line prints in the reader's language (Chinese here); its key stays English.
      const gained = handRoot("h-max").querySelector(".cf-text-gained");
      if (gained === null) throw new Error("handKeywords: no gained line on the hand face");
      expect(gained.getAttribute("data-gained"), "handKeywords").toContain("Temporary");
    },
  },
  {
    source: "InPlay",
    field: "vanilla",
    target: "u-van",
    surface: "board",
    strip: (view) => {
      delete findUnit(view, "u-van").vanilla;
    },
    expectPresent: () => {
      if (cardRoot("u-van").querySelector(".cf-vanilla") === null) throw new Error("vanilla: no .cf-vanilla stamp on the minion");
    },
  },
  {
    source: "InPlay",
    field: "power",
    target: "h-pow",
    surface: "board",
    strip: (view) => {
      delete findCard(view, "h-pow").power;
    },
    expectPresent: () => {
      expect(textOf(handRoot("h-pow"), ".card-text", "power"), "power").toContain("Steady Shot");
    },
  },
  {
    source: "InPlay",
    field: "label",
    target: "h-x",
    surface: "board",
    strip: (view) => {
      delete findCard(view, "h-x").label;
    },
    expectPresent: () => {
      expect(textOf(handRoot("h-x"), ".card-text", "label"), "label").toContain("FO");
    },
  },
  {
    source: "InPlay",
    field: "preview",
    target: "h-max",
    surface: "board",
    strip: (view) => {
      delete findCard(view, "h-max").preview;
    },
    expectPresent: () => {
      expect(textOf(handRoot("h-max"), ".card-text", "preview"), "preview").toContain("{7}");
    },
  },
  {
    source: "InPlay",
    field: "params",
    target: "h-pow",
    surface: "board",
    strip: (view) => {
      delete findCard(view, "h-pow").params;
    },
    expectPresent: () => {
      expect(textOf(handRoot("h-pow"), ".card-text", "params"), "params").toContain("Deal 8 damage");
    },
  },
  {
    source: "InPlay",
    field: "stamped",
    target: "h-jolt",
    surface: "board",
    strip: (view) => {
      delete findCard(view, "h-jolt").stamped;
    },
    expectPresent: () => {
      // R5865303: the stamped numbers word the face; unstamped it keeps its printed words.
      const text = textOf(handRoot("h-jolt"), ".card-text", "stamped");
      expect(text, "stamped").toContain("Costs (3).");
      expect(text, "stamped").toContain("Deal 9 damage and heal your hero by 9.");
    },
  },
  {
    source: "InPlay",
    field: "fixedEffect",
    target: "h-fixed",
    surface: "board",
    strip: (view) => {
      delete findCard(view, "h-fixed").stamped;
    },
    expectPresent: () => {
      // R8566010: a Mechanic Break made with its effect fixed prints that effect alone.
      expect(textOf(handRoot("h-fixed"), ".card-text", "fixedEffect"), "fixedEffect").toContain("A Unit Ignores Taunt.");
    },
  },
  {
    source: "InPlay",
    field: "spellDamage",
    target: "h-sd",
    surface: "board",
    strip: (view) => {
      delete findCard(view, "h-sd").spellDamage;
    },
    expectPresent: () => {
      // R8393000: the raised damage prints with the Spell Damage named, as a moved number is drawn.
      expect(textOf(handRoot("h-sd"), ".card-text", "spellDamage"), "spellDamage").toContain("Deal 5 damage");
      const raised = handRoot("h-sd").querySelector(".cf-tuned");
      if (raised === null) throw new Error("spellDamage: no raised number on the hand face");
      expect(raised.getAttribute("data-spell-damage"), "spellDamage").toBe("2");
      expect(raised.getAttribute("title"), "spellDamage").toBe("+2 Spell Damage");
    },
  },
  {
    source: "InPlay",
    field: "brittle",
    target: "h-max",
    surface: "board",
    strip: (view) => {
      delete findCard(view, "h-max").brittle;
    },
    expectPresent: () => {
      if (handRoot("h-max").querySelector('.cf-state[data-state="brittle"]') === null) {
        throw new Error("brittle: no brittle badge on the hand face");
      }
    },
  },
  {
    source: "InPlay",
    field: "inHand",
    target: "h-max",
    surface: "board",
    strip: (view) => {
      // `inHand` reaches the face as the Temporary count, which needs the keyword: dropping it
      // is the variant without the count. Hand cards always carry the fact itself.
      delete findCard(view, "h-max").keywords;
    },
    expectPresent: () => {
      if (handRoot("h-max").querySelector('.cf-state[data-state="temporary"]') === null) {
        throw new Error("inHand: no Temporary badge on the hand face");
      }
    },
  },
  {
    source: "InPlay",
    field: "element",
    target: "h-max",
    surface: "board",
    strip: (view) => {
      delete findCard(view, "h-max").element;
    },
    expectPresent: () => {
      if (handRoot("h-max").querySelector('[data-testid="card-element"]') === null) {
        throw new Error("element: no element badge on the hand face");
      }
    },
  },
  {
    source: "InPlay",
    field: "rank",
    target: "h-max",
    surface: "board",
    strip: (view) => {
      delete findCard(view, "h-max").rank;
    },
    expectPresent: () => {
      expect(textOf(handRoot("h-max"), '[data-testid="card-rank"]', "rank"), "rank").toBe("4");
    },
  },
  {
    source: "InPlay",
    field: "tuning",
    target: "u-max",
    surface: "board",
    strip: (view) => {
      delete findUnit(view, "u-max").tuning;
    },
    expectPresent: () => {
      expect(attrOf(cardRoot("u-max"), ".stat-attack", "data-tuned", "tuning"), "tuning").toBe("better");
    },
  },
  {
    source: "InPlay",
    field: "enchantments",
    target: "h-max",
    surface: "board",
    strip: (view) => {
      delete findCard(view, "h-max").enchantments;
    },
    expectPresent: () => {
      if (handRoot("h-max").querySelector('.cf-state[data-enchantment="castOnDraw"]') === null) {
        throw new Error("enchantments: no cast-on-draw badge on the hand face");
      }
    },
  },
  {
    source: "InPlay",
    field: "animated",
    target: "u-anim",
    surface: "preview",
    strip: (view) => {
      delete findUnit(view, "u-anim").animated;
    },
    expectPresent: () => {
      const badge = previewOf(cardRoot("u-anim")).querySelector('.cf-state[data-state="animated"]');
      if (badge === null) throw new Error("animated: no animated badge in the hover preview");
      expect(badge.getAttribute("data-animated"), "animated").toBe("2");
    },
  },
  {
    source: "InPlay",
    field: "berserk",
    target: "u-max",
    surface: "sheet",
    strip: (view) => {
      delete findUnit(view, "u-max").berserk;
    },
    expectPresent: () => {
      if (sheetOf(cardRoot("u-max")).querySelector('[data-state="berserk"]') === null) {
        throw new Error("berserk: no berserk line in the inspect sheet");
      }
    },
  },
  {
    source: "InPlay",
    field: "frozen",
    target: "u-van",
    surface: "sheet",
    strip: (view) => {
      delete findUnit(view, "u-van").frozen;
    },
    expectPresent: () => {
      if (sheetOf(cardRoot("u-van")).querySelector('[data-state="frozen"][data-frozen="true"]') === null) {
        throw new Error("frozen: no frozen line in the inspect sheet");
      }
    },
  },
  {
    source: "InPlay",
    field: "dormant",
    target: "u-van",
    surface: "board",
    strip: (view) => {
      delete findUnit(view, "u-van").slumber;
    },
    expectPresent: () => {
      const seal = cardRoot("u-van").querySelector("[data-dormant]");
      if (seal === null) throw new Error("dormant: no dormant seal on the minion");
      expect(seal.getAttribute("data-dormant"), "dormant").toBe("2");
    },
  },
  {
    source: "InPlay",
    field: "frozenForever",
    target: "u-max",
    surface: "sheet",
    strip: (view) => {
      // `frozenForever` modifies `frozen`: the badge needs both, so the variant drops only the modifier.
      delete findUnit(view, "u-max").frozenForever;
    },
    expectPresent: () => {
      if (sheetOf(cardRoot("u-max")).querySelector('[data-state="frozen"][data-frozen="forever"]') === null) {
        throw new Error("frozenForever: no frozen-forever line in the inspect sheet");
      }
    },
  },
  {
    source: "InPlay",
    field: "starship",
    target: "u-ship",
    surface: "preview",
    strip: (view) => {
      delete findUnit(view, "u-ship").starship;
    },
    expectPresent: () => {
      const pieces = previewOf(cardRoot("u-ship")).querySelector(".cf-starship");
      if (pieces === null) throw new Error("starship: no pieces list in the hover preview");
      expect(pieces.getAttribute("data-pieces"), "starship").toBe("2");
    },
  },
  {
    source: "InPlay",
    field: "created",
    target: "h-max",
    surface: "sheet",
    strip: (view) => {
      delete findCard(view, "h-max").created;
    },
    expectPresent: () => {
      if (sheetOf(handRoot("h-max")).querySelector('[data-state="created"]') === null) {
        throw new Error("created: no Created line in the inspect sheet");
      }
    },
  },
  {
    source: "InPlay",
    field: "evolved",
    target: "h-max",
    surface: "sheet",
    strip: (view) => {
      delete findCard(view, "h-max").evolved;
    },
    expectPresent: () => {
      if (sheetOf(handRoot("h-max")).querySelector('[data-state="evolved"]') === null) {
        throw new Error("evolved: no Evolved line in the inspect sheet");
      }
    },
  },
  {
    source: "InPlay",
    field: "createdBy",
    target: "h-emb",
    surface: "board",
    strip: (view) => {
      delete findCard(view, "h-emb").createdBy;
    },
    expectPresent: () => {
      const face = handRoot("h-emb").querySelector(".cf");
      if (face === null) throw new Error("createdBy: no .cf on the hand card");
      expect(face.getAttribute("data-frame"), "createdBy").toBe(createdBorderPick());
    },
    render: (view) => {
      writeCardPick(GENERATOR, "border", createdBorderPick());
      render(withCatalog(<Board view={view} wearCosmetics />));
    },
  },
  {
    source: "InPlay",
    field: "maker",
    target: "h-max",
    surface: "sheet",
    strip: (view) => {
      delete findCard(view, "h-max").maker;
    },
    expectPresent: () => {
      const line = sheetOf(handRoot("h-max")).querySelector('[data-state="created"]');
      if (line === null) throw new Error("maker: no Created line in the inspect sheet");
      expect(line.textContent, "maker").toContain("由");
    },
  },
  {
    // R9534000: a prompt's option alone carries it: any other past card's version is in its id.
    source: "InPlay",
    field: "past",
    target: "prompt-option-mode:offer-0",
    surface: "board",
    strip: (view) => {
      view.pending = pastOffer("offer-0");
    },
    expectPresent: () => {
      expect(document.querySelector("[data-testid^='prompt-option-mode:'] .card-name-version")?.textContent, "past").toBe("[v0.6.7b]");
    },
    render: (view) => {
      render(withCatalog(<Prompt view={{ ...view, pending: view.pending ?? pastOffer("core-013@v0.6.7b") }} onAction={vi.fn()} />));
    },
  },
  {
    source: "InPlay",
    field: "marks",
    target: "h-max",
    surface: "board",
    strip: (view) => {
      delete findCard(view, "h-max").marks;
    },
    expectPresent: () => {
      expect(handRoot("h-max").getAttribute("data-marks"), "marks").toContain("steal");
    },
  },
  {
    source: "InPlay",
    field: "quest",
    target: "u-qc",
    surface: "sheet",
    strip: (view) => {
      delete findUnit(view, "u-qc").quest;
    },
    expectPresent: () => {
      const line = sheetOf(cardRoot("u-qc")).querySelector('[data-state="quest"]');
      if (line === null) throw new Error("quest: no quest line in the inspect sheet");
      expect(line.textContent, "quest").toContain("1/2");
    },
  },
  {
    source: "InPlay",
    field: "copies",
    target: "u-qc",
    surface: "sheet",
    strip: (view) => {
      delete findUnit(view, "u-qc").copies;
    },
    expectPresent: () => {
      const line = sheetOf(cardRoot("u-qc")).querySelector('[data-state="copies"]');
      if (line === null) throw new Error("copies: no copying line in the inspect sheet");
      expect(line.getAttribute("data-copies"), "copies").toBe("core-002");
    },
  },
  {
    source: "InPlay",
    field: "grants",
    target: "u-max",
    surface: "preview",
    strip: (view) => {
      delete findUnit(view, "u-max").grants;
    },
    expectPresent: () => {
      const granted = previewOf(cardRoot("u-max")).querySelector(".cf-text-granted");
      if (granted === null) throw new Error("grants: no granted line in the hover preview");
      expect(granted.textContent, "grants").toContain("Deal 1 damage to the enemy hero.");
    },
  },
  {
    source: "InPlay",
    field: "attacks",
    target: "u-max",
    surface: "sheet",
    strip: (view) => {
      delete findUnit(view, "u-max").attacks;
    },
    expectPresent: () => {
      const line = sheetOf(cardRoot("u-max")).querySelector('[data-state="attacks"]');
      if (line === null) throw new Error("attacks: no attacks line in the inspect sheet");
      expect(line.textContent, "attacks").toContain("Attacks left: 3 of 6");
    },
  },
  {
    source: "InPlay",
    field: "attackReason",
    target: "u-max",
    surface: "sheet",
    strip: (view) => {
      delete findUnit(view, "u-max").attackReason;
    },
    expectPresent: () => {
      const line = sheetOf(cardRoot("u-max")).querySelector('[data-state="attackReason"]');
      if (line === null) throw new Error("attackReason: no reason line in the inspect sheet");
      expect(line.textContent, "attackReason").toContain("It is asleep.");
    },
  },
  {
    source: "InPlay",
    field: "switchReason",
    target: "u-max",
    surface: "sheet",
    strip: (view) => {
      delete findUnit(view, "u-max").switchReason;
    },
    expectPresent: () => {
      const line = sheetOf(cardRoot("u-max")).querySelector('[data-state="switchReason"]');
      if (line === null) throw new Error("switchReason: no switch line in the inspect sheet");
      expect(line.textContent, "switchReason").toContain("It moved.");
    },
  },
  {
    source: "InPlay",
    field: "tallies",
    target: "u-max",
    surface: "sheet",
    strip: (view) => {
      delete findUnit(view, "u-max").tallies;
    },
    expectPresent: () => {
      const line = sheetOf(cardRoot("u-max")).querySelector('[data-state="tally"]');
      if (line === null) throw new Error("tallies: no tally line in the inspect sheet");
      expect(line.getAttribute("data-value"), "tallies").toBe("1");
    },
  },
  {
    source: "InPlay",
    field: "playReason",
    target: "h-max",
    surface: "sheet",
    strip: (view) => {
      delete findCard(view, "h-max").playReason;
    },
    expectPresent: () => {
      const line = sheetOf(handRoot("h-max")).querySelector('[data-state="playReason"]');
      if (line === null) throw new Error("playReason: no reason line in the inspect sheet");
      expect(line.textContent, "playReason").toContain("Not now.");
    },
  },
  {
    source: "LiveStats",
    field: "attack",
    target: "u-max",
    surface: "board",
    strip: (view) => {
      // The view type requires stats: the variant without the field is the printed 3.
      findUnit(view, "u-max").attack = 3;
    },
    expectPresent: () => {
      expect(textOf(cardRoot("u-max"), ".stat-attack", "live.attack"), "live.attack").toBe("9");
    },
  },
  {
    source: "LiveStats",
    field: "health",
    target: "u-max",
    surface: "board",
    strip: (view) => {
      findUnit(view, "u-max").health = 3;
    },
    expectPresent: () => {
      expect(attrOf(cardRoot("u-max"), ".stat-health", "data-health", "live.health"), "live.health").toBe("8");
    },
  },
  {
    source: "LiveStats",
    field: "maxHealth",
    target: "u-max",
    surface: "board",
    strip: (view) => {
      findUnit(view, "u-max").maxHealth = 8;
    },
    expectPresent: () => {
      expect(attrOf(cardRoot("u-max"), ".stat-health", "data-max-health", "live.maxHealth"), "live.maxHealth").toBe("10");
    },
  },
  {
    source: "LiveStats",
    field: "keywords",
    target: "u-max",
    surface: "board",
    strip: (view) => {
      findUnit(view, "u-max").keywords = [{ kind: "Rush" }, { kind: "First Strike" }];
    },
    expectPresent: () => {
      const root = cardRoot("u-max");
      if (root.querySelector('[data-keyword="Crit"]') === null) throw new Error("live.keywords: no Crit chip on the minion");
      if (root.querySelector('[data-keyword="Lucky"]') === null) throw new Error("live.keywords: no Lucky chip on the minion");
    },
  },
  {
    source: "LiveFacts",
    field: "type",
    target: "b-max",
    surface: "board",
    strip: (view) => {
      // The backrow entry requires a type: the variant without the live one is the definition's.
      findBackrow(view, "b-max").type = "Unit";
    },
    expectPresent: () => {
      expect(textOf(cardRoot("b-max"), ".card-type", "facts.type"), "facts.type").toBe("Field Spell");
    },
  },
  {
    source: "LiveFacts",
    field: "fieldPower",
    target: "b-pow",
    surface: "preview",
    strip: (view) => {
      view.you.hero.powers = [];
      view.you.hero.power = null;
    },
    expectPresent: () => {
      expect(previewOf(cardRoot("b-pow")).textContent ?? "", "facts.fieldPower").toContain("Steady Shot");
    },
  },
  {
    source: "LiveFacts",
    field: "copied",
    target: "u-qc",
    surface: "preview",
    strip: (view) => {
      delete findUnit(view, "u-qc").copies;
    },
    expectPresent: () => {
      expect(previewOf(cardRoot("u-qc")).textContent ?? "", "facts.copied").toContain("Destroy an enemy");
    },
  },
  {
    source: "LiveFacts",
    field: "tallies",
    target: "u-max",
    surface: "board",
    strip: (view) => {
      delete findUnit(view, "u-max").tallies;
    },
    expectPresent: () => {
      const pills = cardRoot("u-max").querySelector('[data-testid="tallies-u-max"]');
      if (pills === null) throw new Error("facts.tallies: no tally pills on the minion");
      expect(pills.querySelector(".tally-badge")?.getAttribute("data-value"), "facts.tallies").toBe("1");
    },
  },
  {
    source: "LiveFacts",
    field: "inHand",
    target: "h-max",
    surface: "board",
    strip: (view) => {
      // As with InPlay.inHand: the fact has no view toggle in a hand, so the variant drops the
      // Temporary keyword the count is read off.
      delete findCard(view, "h-max").keywords;
    },
    expectPresent: () => {
      if (handRoot("h-max").querySelector('.cf-state[data-state="temporary"]') === null) {
        throw new Error("facts.inHand: no Temporary badge on the hand face");
      }
    },
  },
];

/** The maxed-out view: every live field set, across a hand, a field, a backrow, piles and a hero. */
function maxedView(): PlayerView {
  const { id: fusedId, defs } = crafted();
  return baseView({
    you: emptySide("p1", {
      hero: {
        health: 21,
        armor: 0,
        powers: [
          {
            instanceId: "b-pow",
            defId: "core-098",
            name: "burn",
            title: "Steady Shot",
            x: 1,
            usedThisTurn: false,
          },
        ],
        power: {
          instanceId: "b-pow",
          defId: "core-098",
          name: "burn",
          title: "Steady Shot",
          x: 1,
          usedThisTurn: false,
        },
      },
      hand: [
        card({
          instanceId: "h-max",
          defId: "core-008",
          cost: 0,
          radiant: true,
          attack: 14,
          health: 13,
          chinese: true,
          tags: ["Felinor"],
          brittle: 2,
          element: "火",
          rank: 4,
          preview: [{ label: "all permanents", value: 7 }],
          keywords: [{ kind: "Temporary" }],
          enchantments: [{ kind: "castOnDraw" }],
          marks: [STEAL],
          playReason: "Not now.",
          created: true,
          maker: GENERATOR,
          evolved: true,
        }),
        card({ instanceId: "h-emb", defId: "core-059", cost: 0, embiggenCost: 2, created: true, createdBy: GENERATOR }),
        card({ instanceId: "h-x", defId: "core-024", cost: 0, fixedX: 3, label: "FO" }),
        card({ instanceId: "h-pow", defId: "core-098", cost: 0, power: "burn", params: { shot: 8 } }),
        card({ instanceId: "h-sd", defId: "core-035", cost: 1, params: { damage: 3, discount: 1 }, spellDamage: 2 }),
        // R5865303: a Second Jolt made with its numbers printed on it, as the engine's own test pins it.
        card({
          instanceId: "h-jolt",
          defId: "vainglorious-062-1",
          cost: 3,
          fixedX: 3,
          stamped: { cost: 3, damage: 9, heal: 9 },
        }),
        card({ instanceId: "h-fixed", defId: "vainglorious-080-3", cost: 1, stamped: { effect: 0 } }),
        card({ instanceId: "h-fuse", defId: fusedId, cost: 2, attack: 5, health: 5 }),
      ],
      units: [
        unit("p1", {
          instanceId: "u-max",
          defId: "core-011",
          radiant: true,
          cost: 0,
          attack: 9,
          maxHealth: 10,
          health: 8,
          keywords: [
            { kind: "Crit", n: 10 },
            { kind: "Lucky", n: 3 },
          ],
          tuning: { attack: 2, health: -1 },
          marks: [STEAL],
          tallies: [{ defId: "core-002", value: 1, goal: 2 }],
          attacks: { left: 3, of: 6 },
          attackReason: "It is asleep.",
          switchReason: "It moved.",
          grants: ["Deal 1 damage to the enemy hero."],
          berserk: true,
          frozen: true,
          frozenForever: true,
          heroic: { mighty: true },
        }),
        unit("p1", { instanceId: "u-van", defId: "core-013", vanilla: true, slumber: { turns: 2 }, frozen: true }),
        unit("p1", { instanceId: "u-anim", defId: "core-013", animated: { home: 2 } }),
        unit("p1", {
          instanceId: "u-qc",
          defId: "core-013",
          quest: { open: [{ id: "q1", text: "Deal 5 damage.", progress: 1, goal: 2, rewards: [] }], auras: [] },
          copies: { defId: "core-002", radiant: false },
        }),
        unit("p1", {
          instanceId: "u-ship",
          defId: "core-011",
          starship: { pieces: [{ defId: "stinkyscape-062" }, { defId: "stinkyscape-050" }] },
        }),
      ],
      backrow: [
        faceUpBackrow("p1", { instanceId: "b-max", defId: "core-020", type: "Field Spell" }),
        faceUpBackrow("p1", { instanceId: "b-unrev", defId: "core-041", type: "Trap", unrevealed: true }),
        faceUpBackrow("p1", { instanceId: "b-pow", defId: "core-098", type: "Field Spell" }),
        null,
        null,
      ],
      graveyard: [card({ instanceId: "g-max", defId: "core-008", cost: 0, attack: 6, health: 5 })],
    }),
    opponent: emptySide("p2", {
      hand: { count: 3 },
      units: [
        unit("p2", {
          instanceId: "e-max",
          defId: "core-011",
          cost: 2,
          attack: 9,
          maxHealth: 10,
          health: 8,
          keywords: [{ kind: "Crit", n: 10 }],
        }),
        null,
        null,
        null,
        null,
      ],
    }),
    defs,
  });
}

/* Totality: the map reads the generated view types, so a new view field fails here until its row lands. */

const HERE = dirname(fileURLToPath(import.meta.url));

function typeBlock(source: string, typeName: string): string {
  const text = readFileSync(join(HERE, source), "utf8");
  const match = new RegExp(`export type ${typeName} = \\{([\\s\\S]*?)\\};`, "").exec(text);
  if (match?.[1] === undefined) throw new Error(`no ${typeName} in ${source}`);
  // Comments name rulings with colons (`R1301: ...`), which would scan as fields.
  return match[1].replace(/\/\*[\s\S]*?\*\//g, "");
}

/**
 * A type block's member names, split on commas so one-line blocks read too. A member is `name?:`
 * (optional) or `name:` (required); anything else on the line — comments, index signatures like
 * `{ [key in string]: number }` — is not a bare identifier and is skipped. Plain string scans, so
 * no backtracking lint applies.
 */
function declaredFields(source: string, typeName: string, optional: boolean): string[] {
  const names = new Set<string>();
  for (const chunk of typeBlock(source, typeName).split(",")) {
    for (const line of chunk.split("\n")) {
      const colon = line.indexOf(":");
      if (colon < 0) continue;
      const head = line.slice(0, colon).trim();
      const marked = head.endsWith("?");
      if (marked !== optional) continue;
      const name = marked ? head.slice(0, -1).trim() : head;
      if (/^[A-Za-z0-9_]+$/.test(name)) names.add(name);
    }
  }
  return [...names].sort();
}

function optionalFields(source: string, typeName: string): string[] {
  return declaredFields(source, typeName, true);
}

function requiredFields(source: string, typeName: string): string[] {
  return declaredFields(source, typeName, false);
}

function fieldsOf(source: Source): string[] {
  return ROWS.filter((row) => row.source === source)
    .map((row) => row.field)
    .sort();
}

beforeEach(() => {
  vi.useFakeTimers();
  writeCardSettings({ fullArt: false });
});

afterEach(() => {
  cleanup();
  act(() => {
    closeInspect();
  });
  vi.useRealTimers();
  writeCardSettings(CARD_SETTINGS_DEFAULTS);
  resetCosmeticsForTests();
  __resetSettingsForTests();
  try {
    window.localStorage.clear();
  } catch {
    // Storage is optional.
  }
});

describe("face live coverage: the map is total over the live inputs", () => {
  it("every FaceSource live input has a map row", () => {
    // Definition identity is not live: the catalog's, else the view's match-made ones, else the id.
    const identity = ["def", "defId", "name", "type"];
    const live = [
      ...optionalFields("../wire/generated/FaceSource.ts", "FaceSource"),
      ...requiredFields("../wire/generated/FaceSource.ts", "FaceSource"),
    ]
      .filter((field) => !identity.includes(field))
      .sort();
    expect(fieldsOf("FaceSource")).toEqual(live);
  });

  it("every optional field of InPlay has a map row", () => {
    expect(fieldsOf("InPlay")).toEqual(optionalFields("../wire/generated/InPlay.ts", "InPlay"));
  });

  it("every field of LiveStats has a map row", () => {
    expect(fieldsOf("LiveStats")).toEqual(requiredFields("../wire/generated/LiveStats.ts", "LiveStats"));
  });

  it("every fact of LiveFacts has a map row", () => {
    expect(fieldsOf("LiveFacts")).toEqual(optionalFields("../game/faces.ts", "LiveFacts"));
  });
});

describe("face live coverage: every live field of the maxed-out view renders", () => {
  for (const row of ROWS) {
    it(`${row.source}.${row.field} renders on the ${row.surface} (${row.target})`, () => {
      mount(row, maxedView());
      row.expectPresent();
    });
  }
});

describe("face live coverage: every map row is load-bearing", () => {
  for (const row of ROWS) {
    it(
      `${row.source}.${row.field} is load-bearing: unsetting its field fails naming the field`,
      () => {
        mount(row, maxedView());
        const before = surfaceHtml(row);
        mount(row, withoutField(row.strip));
        let threw: unknown = null;
        try {
          row.expectPresent();
        } catch (error) {
          threw = error;
        }
        if (threw === null) {
          const after = surfaceHtml(row);
          expect(after, `${row.source}.${row.field}: unsetting the field changed no ${row.surface} output`).not.toBe(before);
        }
        cleanup();
      },
      60_000,
    );
  }
});

describe("face live coverage: the same fields render on every §10.10 surface", () => {
  it("hand, field and backrow faces carry the maxed values, and the veil path holds the unrevealed card", () => {
    renderMax();
    const hand = handRoot("h-max").querySelector(".cost-gem");
    expect(hand?.getAttribute("data-cost"), "hand liveCost").toBe("0");
    expect(textOf(handRoot("h-max"), ".card-name", "hand name")).not.toBe("Mr. Vanilla");
    expect(textOf(cardRoot("u-max"), ".stat-attack", "field attack"), "field attack").toBe("9");
    expect(cardRoot("u-max").querySelector('[data-keyword="Crit"]'), "field Crit").not.toBeNull();
    expect(textOf(cardRoot("b-max"), ".card-type", "backrow type"), "backrow type").toBe("Field Spell");
    expect(cardRoot("b-max").querySelector(".cost-gem")?.getAttribute("data-cost"), "backrow liveCost").toBe("1");
    const veiled = cardRoot("b-unrev");
    expect(veiled.getAttribute("data-unrevealed"), "unrevealed veil").toBe("true");
    expect(veiled.textContent, "unrevealed tag").toContain("Face down");
  });

  it("the match-made fused card in hand renders its fused name, falling back to its id without the view's definitions", () => {
    const view = maxedView();
    const fusedId = findCard(view, "h-fuse").defId;
    renderBoard(view);
    const root = handRoot("h-fuse");
    expect(textOf(root, ".card-name", "fused name")).toBe("Fused Unit");
    expect(root.textContent, "fused id").not.toContain(fusedId);
    cleanup();
    const { defs: _defs, ...bare } = view;
    renderBoard(bare);
    // Without the view's match-made definitions the same card has only its id to draw.
    expect(textOf(handRoot("h-fuse"), ".card-name", "fused fallback")).toBe(fusedId);
  });

  it("a mulligan prompt option draws the maxed hand card's live face", () => {
    const view = baseView({
      you: emptySide("p1", {
        hand: maxedView().you.hand,
        units: [null, null, null, null, null],
      }),
      opponent: emptySide("p2", { hand: { count: 3 } }),
      pending: pendingFor(
        "mulligan",
        [
          { key: "h-max", label: "One", instanceId: "h-max" },
          { key: "h-pow", label: "Two", instanceId: "h-pow" },
        ],
        { min: 0, max: 2, prompt: "Keep which cards?" },
      ),
    });
    render(
      withCatalog(<Prompt view={view} onAction={vi.fn()} />),
    );
    const maxed = screen.getByTestId("prompt-option-h-max");
    expect(maxed.querySelector(".cost-gem")?.getAttribute("data-cost"), "prompt liveCost").toBe("0");
    expect(maxed.querySelector(".cf-atk")?.getAttribute("data-face-attack"), "prompt live attack").toBe("14");
    const power = screen.getByTestId("prompt-option-h-pow");
    expect(power.textContent, "prompt power").toContain("Steady Shot");
    expect(power.textContent, "prompt params").toContain("Deal 8 damage");
  });

  it("the drag ghost shows the dragged card's live cost and stats, as the hand face does (#8484)", () => {
    const view = baseView({
      you: emptySide("p1", { hand: [findCard(maxedView(), "h-max")] }),
      opponent: emptySide("p2", { hand: { count: 3 } }),
    });
    // A stub board around the real DragLayer, as the drag tests mount it: the ghost
    // needs a legal play to lift.
    render(
      withCatalog(
        <div data-testid="board">
          <div data-testid="hand-card-h-max">h-max</div>
          <div data-testid="zone-you-units-3" data-side="you" data-row="units" data-lane="3" />
          <DragLayer
            view={view}
            legal={[{ type: "play", instanceId: "h-max", zone: { row: "units", lane: 3 } }]}
            interaction={IDLE}
            onInteraction={() => undefined}
            onAction={vi.fn()}
          />
        </div>,
      ),
    );
    const source = screen.getByTestId("hand-card-h-max");
    document.elementsFromPoint = (() => [source]) as unknown as Document["elementsFromPoint"];
    try {
      fireEvent.pointerDown(source, { pointerId: 1, button: 0, clientX: 200, clientY: 400 });
      document.elementsFromPoint = (() => [screen.getByTestId("board")]) as unknown as Document["elementsFromPoint"];
      fireEvent.pointerMove(window, { pointerId: 1, clientX: 200, clientY: 380 });
    } finally {
      delete (document as Partial<Document>).elementsFromPoint;
    }
    const ghost = screen.getByTestId("drag-ghost");
    expect(ghost.querySelector(".drag-ghost-cost")?.textContent, "ghost liveCost").toBe("0");
    expect(ghost.querySelector(".drag-ghost-attack")?.textContent, "ghost live attack").toBe("14");
    expect(ghost.querySelector(".drag-ghost-health")?.textContent, "ghost live health").toBe("13");
  });

  it("the pile dialog lists the maxed graveyard card with its live face", () => {
    renderMax();
    const pile = screen.getByTestId("graveyard-you");
    pile.focus();
    fireEvent.click(pile);
    const sheet = screen.getByTestId(INSPECT_LIST_SHEET);
    expect(sheet).toHaveAttribute("role", "dialog");
    const entries = within(sheet).getAllByTestId(INSPECT_LIST_CARD);
    expect(entries.map((entry) => entry.getAttribute("data-def-name"))).toContain("Mr. Vanilla");
    const face = entries.find((entry) => entry.getAttribute("data-def-name") === "Mr. Vanilla");
    if (face === undefined) throw new Error("pile: no maxed card entry in the dialog");
    expect(face.querySelector(".cost-gem")?.getAttribute("data-cost"), "pile liveCost").toBe("0");
  });

  it("the log line names the maxed unit and opens its live face", () => {
    const lookup = lookupFromDefs(CATALOG);
    const view = withEvents(maxedView(), [
      { type: "cardPlayed", player: "p2", instanceId: "e-max", defId: "core-011", costPaid: 2 },
    ]);
    render(
      <CatalogContext.Provider value={lookup}>
        <Log view={view} />
      </CatalogContext.Provider>,
    );
    const line = screen.getByTestId(testid.log).querySelector('[data-testid="log-card"]');
    if (line === null) throw new Error("log: no card line for the maxed unit");
    expect(line.getAttribute("data-def-id"), "log def").toBe("core-011");
    expect(line.textContent, "log name").toContain("Tempo Timmy");
    fireEvent.click(line);
    const sheet = screen.getByTestId("inspect-sheet");
    expect(sheet.textContent, "log live face").toContain("Tempo Timmy");
    expect(sheet.querySelector(".cf-atk")?.getAttribute("data-face-attack"), "log live attack").toBe("9");
  });

  it("the opponent's held-up play shows the maxed unit's live face", () => {
    const { rerender } = render(withCatalog(<CardShowcase view={withEvents(maxedView(), [])} />));
    rerender(
      withCatalog(
        <CardShowcase
          view={withEvents(maxedView(), [{ type: "cardPlayed", player: "p2", instanceId: "e-max", defId: "core-011", costPaid: 2 }])}
        />,
      ),
    );
    const root = screen.getByTestId(showcaseTestid.root);
    expect(root).toHaveAttribute("data-showcase", "played");
    const face = screen.getByTestId(showcaseTestid.face);
    expect(face.textContent, "showcase name").toContain("Tempo Timmy");
    expect(face.textContent, "showcase live attack").toContain("9");
  });

  it("inspect shows the maxed unit's reasons, tallies and marks beside its face", () => {
    renderMax();
    const preview = previewOf(cardRoot("u-max"));
    expect(preview.textContent, "inspect attackReason").toContain("It is asleep.");
    expect(preview.querySelector('[data-state="tally"]'), "inspect tallies").not.toBeNull();
    const sheet = sheetOf(cardRoot("u-max"));
    expect(sheet.querySelector('[data-state="attackReason"]'), "sheet attackReason").not.toBeNull();
    expect(sheet.querySelector('[data-state="switchReason"]'), "sheet switchReason").not.toBeNull();
    expect(sheet.querySelector('[data-state="tally"]'), "sheet tallies").not.toBeNull();
  });
});
