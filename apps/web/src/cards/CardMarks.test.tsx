// R437: a marked card shows its mark (#50 K-Pop Fanatic's pending steal on its target), read through
// `marksOf` (marks.ts) and drawn by CardMarks on the board's card wrapper (game/Card.tsx).

import { readFileSync, existsSync } from "node:fs";
import { resolve } from "node:path";

import { CATALOG } from "@jackioh/cards";
import type { BackrowView, CardMark, CardView, Keyword, PlayerView, UnitView } from "@jackioh/shared";
import { cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { lookupFromDefs } from "../game/catalog.ts";
import { testid } from "../game/contract.ts";
import { liveFace } from "../game/faces.ts";
import { renderBoard } from "../test/board.tsx";
import { baseView, card as cardView, emptySide, faceUpBackrow, fullBoardView, unit } from "../test/fixtures.ts";
import CardMarks, { marksTestid } from "./CardMarks.tsx";
import { StateNotes, hasStateNotes } from "./inspect/StateNotes.tsx";
import {
  ALLURE_MARK,
  ALLURE_MARK_COLOR,
  BRITTLE_LAST_COLOR,
  DEFAULT_MARK_COLOR,
  DUO_MARK,
  DUO_MARK_COLOR,
  MARK_MOTE_PHASES,
  MARK_MOTES,
  MARK_PALETTES,
  MARK_WORDS,
  TEMPORARY_LAST_COLOR,
  UNKNOWN_MARK_WORDS,
  markColorOf,
  markEventOf,
  markWords,
  marksOf,
  paletteFor,
} from "./marks.ts";
import { BRITTLE_LAST_COUNT, TEMPORARY_LAST_COUNT } from "./keywordVisuals.ts";

afterEach(() => {
  cleanup();
});

const lookup = lookupFromDefs(CATALOG);
const STEAL: CardMark = { mark: "steal", color: "purple" };

type FaceUp = Extract<BackrowView, { faceDown: false }>;

/** fullBoardView with marks on: the viewer's lane-1 unit, the enemy's lane-1 unit, a face-up backrow card on each seat. */
function markedView(marks: readonly CardMark[] = [STEAL]): { view: PlayerView; ids: Record<string, string> } {
  const view = fullBoardView();
  const mine = view.you.units[0] as UnitView;
  const theirs = view.opponent.units[0] as UnitView;
  const myField = view.you.backrow[0] as FaceUp;
  const theirField = view.opponent.backrow[2] as FaceUp;
  const next: PlayerView = {
    ...view,
    you: {
      ...view.you,
      units: view.you.units.map((u) => (u === mine ? { ...u, marks: [...marks] } : u)),
      backrow: view.you.backrow.map((b) => (b === myField ? { ...myField, marks: [...marks] } : b)),
    },
    opponent: {
      ...view.opponent,
      units: view.opponent.units.map((u) => (u === theirs ? { ...u, marks: [...marks] } : u)),
      backrow: view.opponent.backrow.map((b) => (b === theirField ? { ...theirField, marks: [...marks] } : b)),
    },
  };
  return { view: next, ids: { mine: mine.instanceId, theirs: theirs.instanceId, myField: myField.instanceId, theirField: theirField.instanceId } };
}

/**
 * The property names `body` sets, each directly before its colon, as `/([a-z-]+):/g` names them
 * (#4009: the name before `:` scans super-linearly on long runs).
 */
function declaredNames(body: string): (string | undefined)[] {
  const names: (string | undefined)[] = [];
  let at = 0;
  while (at < body.length) {
    const colon = body.indexOf(":", at);
    if (colon === -1) return names;
    let name = colon;
    while (name > 0 && /[a-z-]/.test(body.charAt(name - 1))) name--;
    if (name < colon) names.push(body.slice(name, colon));
    at = colon + 1;
  }
  return names;
}

function aura(root: ParentNode, instanceId: string): HTMLElement | null {
  return root.querySelector<HTMLElement>(`[data-testid="${marksTestid(instanceId)}"]`);
}

describe("R437 the mark on the board", () => {
  it("R437 renders on units and face-up backrow cards of both seats, inside the card, with the root naming the mark", () => {
    const { view, ids } = markedView();
    const root = renderBoard(view);
    for (const id of Object.values(ids)) {
      const card = root.querySelector(`[data-testid="${testid.card(id)}"]`);
      expect(card, id).not.toBeNull();
      expect(card?.getAttribute("data-marks"), id).toBe("steal");
      const marks = aura(root, id);
      expect(marks, id).not.toBeNull();
      expect(card?.contains(marks ?? null), `${id}'s aura sits on its card`).toBe(true);
      expect(marks?.getAttribute("data-mark-color")).toBe("purple");
      expect(marks?.querySelectorAll(".card-marks__mote").length).toBeGreaterThan(0);
      expect(marks?.querySelector(".card-marks__vignette")).not.toBeNull();
      expect(marks?.querySelector(".card-marks__edge")).not.toBeNull();
    }
  });

  it("R437 the badge says it in words and by shape: a sparkle, a tooltip and hidden text, and it never starts a card testid", () => {
    const { view, ids } = markedView();
    const root = renderBoard(view);
    const badge = aura(root, ids.theirs ?? "")?.querySelector<HTMLElement>(".card-mark-badge");
    expect(badge?.getAttribute("title")).toBe(MARK_WORDS.steal?.text);
    expect(badge?.querySelector(".card-mark-badge__text")?.textContent).toBe(MARK_WORDS.steal?.text);
    expect(badge?.querySelector(".card-mark-badge__glyph")?.querySelector(".icon--spark")).not.toBeNull();
    expect(marksTestid("u6").startsWith("card-")).toBe(false);
    // The aura takes no pointer event (marks.css); the card underneath keeps every click.
    expect(aura(root, ids.theirs ?? "")?.querySelector(".card-marks__aura")?.getAttribute("aria-hidden")).toBe("true");
  });

  it("R437 Classic #20's death mark wears #50's aura in red, with its own words", () => {
    const { view, ids } = markedView([{ mark: "destroy", color: "red" }]);
    const root = renderBoard(view);
    const marks = aura(root, ids.theirs ?? "");
    expect(marks?.getAttribute("data-marks")).toBe("destroy");
    expect(marks?.getAttribute("data-mark-color")).toBe("red");
    expect(marks?.style.getPropertyValue("--mark-rim")).toBe(MARK_PALETTES.red.rim);
    const badge = marks?.querySelector<HTMLElement>(".card-mark-badge");
    expect(badge?.getAttribute("title")).toBe(MARK_WORDS.destroy?.text);
    expect(badge?.querySelector(".card-mark-badge__text")?.textContent).toBe(MARK_WORDS.destroy?.text);
  });

  it("R1850001 the Duo mark is drawn gold with its own words", () => {
    const { view, ids } = markedView([{ mark: DUO_MARK, color: DUO_MARK_COLOR }]);
    const root = renderBoard(view);
    for (const id of Object.values(ids)) {
      const marks = aura(root, id);
      expect(marks?.getAttribute("data-marks"), id).toBe("duo");
      expect(marks?.getAttribute("data-mark-color"), id).toBe("gold");
      expect(marks?.style.getPropertyValue("--mark-rim"), id).toBe(MARK_PALETTES.gold.rim);
      const badge = marks?.querySelector<HTMLElement>(".card-mark-badge");
      expect(badge?.getAttribute("title"), id).toBe(markWords("duo").text);
      expect(badge?.querySelector(".card-mark-badge__text")?.textContent, id).toBe(markWords("duo").text);
    }
    expect(markWords("duo")).not.toEqual(UNKNOWN_MARK_WORDS);
  });

  it("R437 the color key maps through the palette table, one badge per mark, and an unknown key falls back to the default", () => {
    const { view, ids } = markedView([
      { mark: "steal", color: "green" },
      { mark: "curse", color: "ultraviolet" },
    ]);
    const root = renderBoard(view);
    const marks = aura(root, ids.mine ?? "");
    expect(marks?.getAttribute("data-marks")).toBe("steal curse");
    expect(marks?.style.getPropertyValue("--mark-rim")).toBe(MARK_PALETTES.green.rim);
    const badges = Array.from(marks?.querySelectorAll<HTMLElement>(".card-mark-badge") ?? []);
    expect(badges.map((badge) => badge.getAttribute("data-mark-color"))).toEqual(["green", DEFAULT_MARK_COLOR]);
    expect(badges[1]?.style.getPropertyValue("--mark-rim")).toBe(MARK_PALETTES[DEFAULT_MARK_COLOR].rim);
    expect(badges[1]?.getAttribute("title")).toBe(UNKNOWN_MARK_WORDS.text);
  });

  it("R437 R33 a marked face-down card's back carries the mark to the player who cannot read it, naming nothing", () => {
    const view = fullBoardView();
    // viewFor's face-down entry with its marks, read defensively as Backrow reads the cost.
    const marked = { faceDown: true, cost: 2, marks: [STEAL] } as unknown as BackrowView;
    const next: PlayerView = { ...view, opponent: { ...view.opponent, backrow: [marked, ...view.opponent.backrow.slice(1)] } };
    const root = renderBoard(next);
    const back = root.querySelector('[data-face-down="true"][data-marks="steal"]');
    expect(back).not.toBeNull();
    expect(back?.querySelector(".card-marks .card-mark-badge")?.getAttribute("title")).toBe(MARK_WORDS.steal?.text);
    expect(back?.innerHTML).not.toMatch(/core-\d+/);
    expect(root.querySelectorAll('[data-face-down="true"] .card-marks')).toHaveLength(1);
  });

  it("R437 no mark, no aura: the unmarked board renders none, and an empty list renders none", () => {
    const root = renderBoard(fullBoardView());
    expect(root.querySelector(".card-marks")).toBeNull();
    expect(root.querySelector("[data-marks]")).toBeNull();
    cleanup();
    const { view } = markedView([]);
    expect(renderBoard(view).querySelector(".card-marks")).toBeNull();
  });
});

describe("#2270 a card on the field at its last Brittle count wears Allure's aura in gray", () => {
  const FIELD = ["u1", "u2", "b1"] as const;
  /** Your lane-1 unit, the enemy's lane-1 unit and your lane-1 face-up backrow card, each given `over`. */
  function fieldView(over: { brittle?: number; marks?: CardMark[] }): PlayerView {
    return baseView({
      you: emptySide("p1", {
        units: [unit("p1", { instanceId: "u1", ...over }), null, null, null, null],
        backrow: [faceUpBackrow("p1", { instanceId: "b1", ...over }), null, null, null, null],
      }),
      opponent: emptySide("p2", { units: [unit("p2", { instanceId: "u2", ...over }), null, null, null, null] }),
    });
  }

  it("#2270 Brittle 1 on a unit of either seat and a face-up backrow card draws the aura alone, gray, with no badge and no mark", () => {
    expect(BRITTLE_LAST_COLOR).toBe("gray");
    const root = renderBoard(fieldView({ brittle: BRITTLE_LAST_COUNT }));
    for (const id of FIELD) {
      const host = root.querySelector(`[data-testid="${testid.card(id)}"]`);
      const marks = aura(root, id);
      expect(marks, id).not.toBeNull();
      expect(host?.contains(marks ?? null), `${id}'s aura sits on its card`).toBe(true);
      expect(marks?.getAttribute("data-mark-color")).toBe("gray");
      expect(marks?.style.getPropertyValue("--mark-rim")).toBe(MARK_PALETTES.gray.rim);
      expect(marks?.querySelector(".card-marks__aura")?.getAttribute("aria-hidden")).toBe("true");
      expect(marks?.querySelector(".card-marks__vignette")).not.toBeNull();
      expect(marks?.querySelector(".card-marks__edge")).not.toBeNull();
      expect(marks?.querySelectorAll(".card-marks__mote")).toHaveLength(MARK_MOTES);
      expect(marks?.querySelector(".card-mark-badge")).toBeNull();
      expect(marks?.hasAttribute("data-marks")).toBe(false);
      expect(host?.hasAttribute("data-marks")).toBe(false);
    }
    expect(root.querySelectorAll(".card-marks")).toHaveLength(FIELD.length);
  });

  it("#2270 gray is in the palette table, in hex like every color", () => {
    expect(markColorOf(BRITTLE_LAST_COLOR)).toBe("gray");
    for (const value of [MARK_PALETTES.gray.rim, MARK_PALETTES.gray.core, MARK_PALETTES.gray.glow]) {
      expect(value).toMatch(/^#[0-9a-f]{6}$/i);
    }
  });

  it("#2270 Brittle 2, or no Brittle, draws no aura", () => {
    expect(renderBoard(fieldView({ brittle: 2 })).querySelector(".card-marks")).toBeNull();
    cleanup();
    expect(renderBoard(fieldView({})).querySelector(".card-marks")).toBeNull();
  });

  it("#2270 a real mark outranks it: Brittle 1 under Allure draws Allure's pink aura and badge, never the gray", () => {
    const root = renderBoard(fieldView({ brittle: BRITTLE_LAST_COUNT, marks: [{ mark: ALLURE_MARK, color: ALLURE_MARK_COLOR }] }));
    for (const id of FIELD) {
      const marks = aura(root, id);
      expect(marks?.getAttribute("data-marks"), id).toBe(ALLURE_MARK);
      expect(marks?.getAttribute("data-mark-color"), id).toBe("pink");
      expect(marks?.querySelector('.card-mark-badge[data-mark="allure"]'), id).not.toBeNull();
    }
    expect(root.querySelectorAll(".card-marks")).toHaveLength(FIELD.length);
    expect(root.querySelector('.card-marks[data-mark-color="gray"]')).toBeNull();
  });

  it("#2270 a hand card or a resolving card with Brittle 1 draws none: Brittle ticks on the field only", () => {
    const root = renderBoard(
      baseView({ you: emptySide("p1", { hand: [cardView({ instanceId: "h1", brittle: BRITTLE_LAST_COUNT })], resolving: [cardView({ instanceId: "r1", brittle: BRITTLE_LAST_COUNT })] }) }),
    );
    expect(root.querySelector(`[data-testid="${testid.handCard("h1")}"]`)).not.toBeNull();
    expect(root.querySelector(`[data-testid="${testid.card("r1")}"]`)).not.toBeNull();
    expect(aura(root, "h1")).toBeNull();
    expect(aura(root, "r1")).toBeNull();
    expect(root.querySelector(".card-marks")).toBeNull();
  });
});

const TEMPORARY_ONE: Keyword[] = [{ kind: "Temporary", n: TEMPORARY_LAST_COUNT }];

describe("#2437 a hand card at its last Temporary count wears Allure's aura in fuchsia", () => {
  /** The viewer's hand, each card given its view's keywords. */
  function handView(hand: CardView[]): PlayerView {
    return baseView({ you: emptySide("p1", { hand }) });
  }

  it("#2437 a hand card with plain Temporary, with Temporary 1, and Fortify Mind whose view lists no keywords each draw the aura alone, fuchsia, with no badge and no mark", () => {
    expect(TEMPORARY_LAST_COLOR).toBe("fuchsia");
    const root = renderBoard(
      handView([
        cardView({ instanceId: "h1", keywords: [{ kind: "Temporary" }] }),
        cardView({ instanceId: "h2", keywords: TEMPORARY_ONE }),
        cardView({ instanceId: "h3", defId: "meditative-022-1", cost: 0 }),
      ]),
    );
    for (const id of ["h1", "h2", "h3"]) {
      const host = root.querySelector(`[data-testid="${testid.handCard(id)}"]`);
      const marks = aura(root, id);
      expect(marks, id).not.toBeNull();
      expect(host?.contains(marks ?? null), `${id}'s aura sits on its card`).toBe(true);
      expect(marks?.getAttribute("data-mark-color"), id).toBe("fuchsia");
      expect(marks?.style.getPropertyValue("--mark-rim")).toBe(MARK_PALETTES.fuchsia.rim);
      expect(marks?.querySelector(".card-marks__vignette")).not.toBeNull();
      expect(marks?.querySelector(".card-marks__edge")).not.toBeNull();
      expect(marks?.querySelectorAll(".card-marks__mote")).toHaveLength(MARK_MOTES);
      expect(marks?.querySelector(".card-mark-badge")).toBeNull();
      expect(marks?.hasAttribute("data-marks")).toBe(false);
      expect(host?.hasAttribute("data-marks")).toBe(false);
    }
    expect(root.querySelectorAll(".card-marks")).toHaveLength(3);
  });

  it("#2437 fuchsia is in the palette table, in hex, apart from Allure's pink", () => {
    expect(markColorOf(TEMPORARY_LAST_COLOR)).toBe("fuchsia");
    for (const value of [MARK_PALETTES.fuchsia.rim, MARK_PALETTES.fuchsia.core, MARK_PALETTES.fuchsia.glow]) {
      expect(value).toMatch(/^#[0-9a-f]{6}$/i);
    }
    expect(MARK_PALETTES.fuchsia.rim).not.toBe(MARK_PALETTES.pink.rim);
    expect(MARK_PALETTES.fuchsia.glow).not.toBe(MARK_PALETTES.pink.glow);
  });

  it("#2437 Temporary 2, or no Temporary, draws no aura on a hand card", () => {
    expect(renderBoard(handView([cardView({ instanceId: "h1", keywords: [{ kind: "Temporary", n: 2 }] })])).querySelector(".card-marks")).toBeNull();
    cleanup();
    expect(renderBoard(handView([cardView({ instanceId: "h1" })])).querySelector(".card-marks")).toBeNull();
  });

  it("#2437 a real mark outranks it: Temporary 1 under Allure draws Allure's pink aura and badge, never the fuchsia", () => {
    const root = renderBoard(
      handView([cardView({ instanceId: "h1", keywords: TEMPORARY_ONE, marks: [{ mark: ALLURE_MARK, color: ALLURE_MARK_COLOR }] })]),
    );
    const marks = aura(root, "h1");
    expect(marks?.getAttribute("data-marks")).toBe(ALLURE_MARK);
    expect(marks?.getAttribute("data-mark-color")).toBe("pink");
    expect(marks?.querySelector('.card-mark-badge[data-mark="allure"]')).not.toBeNull();
    expect(root.querySelector('.card-marks[data-mark-color="fuchsia"]')).toBeNull();
  });

  it("#2437 a Temporary 1 card on the field, in the resolving strip, and the opponent's hand of backs draw none", () => {
    const root = renderBoard(
      baseView({
        you: emptySide("p1", {
          units: [unit("p1", { instanceId: "u1", keywords: TEMPORARY_ONE }), null, null, null, null],
          backrow: [faceUpBackrow("p1", { instanceId: "b1", keywords: TEMPORARY_ONE }), null, null, null, null],
          resolving: [cardView({ instanceId: "r1", keywords: TEMPORARY_ONE })],
        }),
        opponent: emptySide("p2", { hand: { count: 3 } }),
      }),
    );
    for (const id of ["u1", "b1", "r1"]) {
      expect(root.querySelector(`[data-testid="${testid.card(id)}"]`), id).not.toBeNull();
      expect(aura(root, id), id).toBeNull();
    }
    expect(root.querySelectorAll('[data-testid="hand-opponent"] .card-back')).toHaveLength(3);
    expect(root.querySelector(".card-marks")).toBeNull();
  });
});

describe("R437 the tables and the adapters", () => {
  it("R437 at least purple, green, crimson, gold, cyan, blue and orange, each with its colors and particles", () => {
    for (const color of ["purple", "green", "crimson", "gold", "cyan", "blue", "orange"]) {
      expect(markColorOf(color)).toBe(color);
      const palette = paletteFor(color);
      for (const value of [palette.rim, palette.core, palette.glow]) expect(value).toMatch(/^#[0-9a-f]{6}$/i);
    }
    expect(markColorOf("ultraviolet")).toBe(DEFAULT_MARK_COLOR);
    expect(paletteFor("")).toBe(MARK_PALETTES[DEFAULT_MARK_COLOR]);
    expect(markColorOf("toString")).toBe(DEFAULT_MARK_COLOR);
  });

  it("R437 a mark's words, and generic words for a mark the table does not know", () => {
    expect(markWords("steal").text).toMatch(/stolen/);
    expect(markWords("hex")).toBe(UNKNOWN_MARK_WORDS);
    expect(markWords("constructor")).toBe(UNKNOWN_MARK_WORDS);
  });

  it("R437 marksOf reads the view's marks and nothing else; markEventOf reads the marked event", () => {
    expect(marksOf(null)).toEqual([]);
    expect(marksOf({})).toEqual([]);
    expect(marksOf({ marks: [STEAL] })).toEqual([STEAL]);
    expect(marksOf({ marks: [{ mark: 3, color: "x" } as unknown as CardMark, STEAL] })).toEqual([STEAL]);
    expect(markEventOf({ type: "marked", instanceId: "u6", mark: "steal", color: "purple", added: true })).toEqual({
      instanceId: "u6",
      mark: "steal",
      color: "purple",
      added: true,
    });
    expect(markEventOf({ type: "turnStarted", player: "p1", turn: 1 })).toBeNull();
  });
});

describe("R5391000 the aura's motes drift in groups", () => {
  it("R5391000 the motes are drawn in MARK_MOTE_PHASES groups, each mote in group index % MARK_MOTE_PHASES", () => {
    const { container } = render(<CardMarks marks={[STEAL]} instanceId="m1" />);
    const groups = [...container.querySelectorAll<HTMLElement>(".card-marks__motes")];
    expect(groups).toHaveLength(MARK_MOTE_PHASES);
    for (const [phase, group] of groups.entries()) {
      expect(group.getAttribute("data-phase")).toBe(String(phase));
      const motes = [...group.querySelectorAll<HTMLElement>(".card-marks__mote")];
      expect(motes.length).toBeGreaterThan(0);
      for (const mote of motes) expect(Number(mote.getAttribute("data-mote")) % MARK_MOTE_PHASES).toBe(phase);
    }
    expect(container.querySelectorAll(".card-marks__mote")).toHaveLength(MARK_MOTES);
  });
});

describe("R437 reduced motion", () => {
  function sheet(): string {
    for (const candidate of ["src/cards/marks.css", "apps/web/src/cards/marks.css"]) {
      const path = resolve(process.cwd(), candidate);
      if (existsSync(path)) return readFileSync(path, "utf8").replace(/\/\*[\s\S]*?\*\//g, "");
    }
    throw new Error("marks.css not found");
  }

  it("R437 under the media query and under <html data-reduce-motion> every part holds still and stays drawn", () => {
    const css = sheet();
    const media = /@media \(prefers-reduced-motion: reduce\) \{([\s\S]*?)\n\}/.exec(css)?.[1] ?? "";
    // R5391000: the motes' groups carry the animation now, so they are what holds still.
    for (const part of [".card-marks__vignette", ".card-marks__edge", ".card-marks__motes", ".card-mark-badge__glyph"]) {
      expect(media, `${part} under the media query`).toContain(part);
      expect(css, `${part} under the setting`).toContain(`:root[data-reduce-motion="true"] ${part}`);
    }
    expect(media).toMatch(/animation: none/);
    expect(css).toMatch(/:root\[data-reduce-motion="true"\] \.card-mark-badge__glyph \{\s*animation: none;/);
    // Still drawn: nothing hides the aura, and the motes rest visible.
    expect(css).not.toMatch(/display: none|visibility: hidden/);
    expect(media).toMatch(/\.card-marks__motes \{\s*opacity: 0\.8;/);
  });

  it("R437 every mark keyframe moves only what the compositor runs", () => {
    const css = sheet();
    const bodies = [...css.matchAll(/@keyframes [\w-]+ \{([\s\S]*?)\n\}/g)].map((match) => match[1] ?? "");
    expect(bodies.length).toBeGreaterThanOrEqual(4);
    for (const body of bodies) {
      for (const decl of declaredNames(body)) expect(["transform", "opacity"]).toContain(decl);
    }
  });
});

describe("R437 a mark in words, where no tooltip can be read", () => {
  it("R437 the inspect overlays spell out a marked card's mark (a touch sheet has no hover)", () => {
    const view = fullBoardView();
    const unit = view.opponent.units[0];
    if (unit === null || unit === undefined) throw new Error("the fixture has an enemy unit in lane 1");
    const face = liveFace(lookup(unit.defId, unit.radiant) ?? { name: unit.defId, type: "Unit", text: "", tags: [] }, { ...unit, marks: [STEAL] });
    expect(face.marks).toEqual([STEAL]);
    expect(hasStateNotes(face)).toBe(true);
    const { container } = render(<StateNotes face={face} />);
    const note = container.querySelector('[data-state="mark"]');
    expect(note).toHaveAttribute("data-mark", "steal");
    expect(note).toHaveAttribute("data-mark-color", "purple");
    expect(note).toHaveTextContent(MARK_WORDS.steal?.text ?? "");
    expect(liveFace(lookup(unit.defId, unit.radiant) ?? { name: unit.defId, type: "Unit", text: "", tags: [] }, unit).marks).toEqual([]);
  });
});
