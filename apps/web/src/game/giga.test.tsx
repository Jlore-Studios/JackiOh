// R3546004: a GIGA permanent drawn across its four zones (issue #3546). The engine marks only
// the anchor's view with `giga: true` and leaves the three covered zones empty, so the board
// stamps each zone `data-giga` (`game/giga.ts`) and the stylesheet spans the anchor's card.
// R5053000 (#5053): in Defense Position it lies on its side across the same four zones. R9762003: a wide
// Unit and a wide GIGA are drawn as it is, across three zones and their whole side, R10308004: their picture stretched. jsdom lays nothing
// out, so those tests resolve the sheets' cascade on a rendered card and work the boxes out for a few zone sizes.

import { cleanup } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import type { PlayerView } from "@jackioh/shared";

import { testid } from "./contract.ts";
import { keyframeBodies, parseDecls, parseSheet, splitTop, type Sheet } from "../test/cssSheet.ts";
import { baseView, emptySide, faceUpBackrow, unit } from "../test/fixtures.ts";
import { renderBoard } from "../test/board.tsx";
import { readSheet } from "../test/setup.ts";

afterEach(() => {
  cleanup();
});

function gigaOf(board: HTMLElement, side: "you" | "opponent", row: "units" | "backrow", lane: number): string | null {
  const zone = board.querySelector(`[data-testid="${testid.zone(side, row, lane)}"]`);
  if (zone === null) throw new Error(`no zone ${side} ${row} ${lane}`);
  return zone.getAttribute("data-giga");
}

describe("R3546004 a GIGA permanent drawn across its four zones", () => {
  it("R3546004 your GIGA unit's zone is the anchor and its three others are covered", () => {
    const board = renderBoard(
      baseView({
        you: {
          ...emptySide("p1"),
          units: [unit("p1", { giga: true }), null, null, null, null],
        },
      }),
    );
    expect(gigaOf(board, "you", "units", 1)).toBe("anchor");
    expect(gigaOf(board, "you", "units", 2)).toBe("covered");
    expect(gigaOf(board, "you", "backrow", 1)).toBe("covered");
    expect(gigaOf(board, "you", "backrow", 2)).toBe("covered");
    expect(gigaOf(board, "you", "units", 3)).toBeNull();
    expect(gigaOf(board, "you", "backrow", 3)).toBeNull();
  });

  it("R3546004 an enemy GIGA field spell covers its unit zones", () => {
    const board = renderBoard(
      baseView({
        opponent: {
          ...emptySide("p2"),
          backrow: [faceUpBackrow("p2", { giga: true }), null, null, null, null],
        },
      }),
    );
    expect(gigaOf(board, "opponent", "backrow", 1)).toBe("anchor");
    expect(gigaOf(board, "opponent", "backrow", 2)).toBe("covered");
    expect(gigaOf(board, "opponent", "units", 1)).toBe("covered");
    expect(gigaOf(board, "opponent", "units", 2)).toBe("covered");
    expect(gigaOf(board, "opponent", "units", 3)).toBeNull();
  });

  // R3572000 (#3572) once drew a GIGA unit's glyph and chip; R5357000 (#5357) took them off the board, the four-zone
  // frame already showing the keyword, and the badge stays in the DOM, hidden.
  it("R3546004 R5357000 a unit holding the GIGA keyword renders with GIGA's badge hidden and no GIGA treatment", () => {
    const board = renderBoard(
      baseView({
        you: {
          ...emptySide("p1"),
          units: [unit("p1", { keywords: [{ kind: "GIGA" }] }), null, null, null, null],
        },
      }),
    );
    // No throw above, and the kind draws as R5357000 says: no visible chip and no treatment.
    expect(board.querySelector('.keywords > [data-keyword="GIGA"]')?.getAttribute("data-chip")).toBe("hidden");
    expect(board.querySelector('[data-keyword-fx="GIGA"]')).toBeNull();
  });
});

const boardCss = parseSheet(readSheet("src/game/board.css"));
const animCss = parseSheet(readSheet("src/game/animations.css"));

/** A unit zone's inside, which both `%` and the anchor zone's `cqw`/`cqh` read, and the lanes' gap. */
type ZoneSize = { w: number; h: number; gap: number };

/** A desktop's wide zone, an upright phone's, a portrait tablet's (each measured in a browser, rounded). */
const ZONES: readonly ZoneSize[] = [
  { w: 190, h: 93, gap: 6 },
  { w: 66, h: 75, gap: 2 },
  { w: 137, h: 127, gap: 6 },
];

/** A box in a zone: `x` from its left edge, `y` from the edge the GIGA grows away from. */
type Box = { x: number; y: number; w: number; h: number };

function declared(decls: Map<string, string>, name: string): string {
  const value = decls.get(name);
  if (value === undefined) throw new Error(`no ${name}`);
  return value;
}

/** One of these rules' lengths or numbers, lengths in px: sums, products and brackets of `N`, `Ncqw`, `Ncqh`, `N%` (along `axis`), `var(--x)` and `tan(atan2(a, b))`, which is `a / b`. */
function px(value: string, decls: Map<string, string>, zone: ZoneSize, axis: "x" | "y"): number {
  const tokens = value.match(/--[\w-]+|[a-z]+[a-z\d]*|\d+(?:\.\d+)?(?:cqw|cqh|%)?|\S/g) ?? [];
  let at = 0;
  const eat = (expected: string): void => {
    if (tokens[at] !== expected) throw new Error(`no ${expected} at ${at} of ${value}`);
    at += 1;
  };
  const sum = (): number => {
    let total = product();
    while (tokens[at] === "+" || tokens[at] === "-") {
      const sign = tokens[at++] === "+" ? 1 : -1;
      total += sign * product();
    }
    return total;
  };
  const product = (): number => {
    let total = factor();
    while (tokens[at] === "*" || tokens[at] === "/") total = tokens[at++] === "*" ? total * factor() : total / factor();
    return total;
  };
  const factor = (): number => {
    const token = tokens[at++] ?? "";
    if (token === "calc" || token === "(") {
      if (token === "calc") eat("(");
      const inner = sum();
      eat(")");
      return inner;
    }
    if (token === "var") {
      eat("(");
      const name = tokens[at++] ?? "";
      eat(")");
      return name === "--gap" ? zone.gap : px(declared(decls, name), decls, zone, axis);
    }
    if (token === "tan") {
      for (const each of ["(", "atan2", "("]) eat(each);
      const over = sum();
      eat(",");
      const under = sum();
      eat(")");
      eat(")");
      return over / under;
    }
    const length = /^(\d+(?:\.\d+)?)(cqw|cqh|%)?$/.exec(token);
    if (length === null) throw new Error(`unread ${token} in ${value}`);
    const part = Number(length[1]);
    if (length[2] === undefined) return part;
    return (part / 100) * (length[2] === "cqw" || (length[2] === "%" && axis === "x") ? zone.w : zone.h);
  };
  const total = sum();
  if (at !== tokens.length) throw new Error(`unread ${tokens.slice(at).join(" ")} in ${value}`);
  return total;
}

/** A selector's classes, attributes and pseudo-classes: `:is`, `:not` and `:has` count their heaviest, `:where` none. */
function weight(selector: string): number {
  let total = 0;
  let rest = selector;
  for (let open = /:(is|not|has|where)\(/.exec(rest); open !== null; open = /:(is|not|has|where)\(/.exec(rest)) {
    const from = open.index + open[0].length;
    let depth = 1;
    let to = from;
    for (; depth > 0; to += 1) depth += rest[to] === "(" ? 1 : rest[to] === ")" ? -1 : 0;
    if (open[1] !== "where") total += Math.max(...splitTop(rest.slice(from, to - 1), ",").map(weight));
    rest = rest.slice(0, open.index) + rest.slice(to);
  }
  return total + (rest.match(/\.[\w-]+|\[[^[\]]*\]|(?<!:):[a-z-]+/g) ?? []).length;
}

/** What `sheet` declares on `el` in the layout whose media query is `media` (`null`: in every one), the winning rule's last. */
function cascade(el: Element, sheet: Sheet, media: string | null): Map<string, string> {
  const hits = sheet.rules.flatMap((rule, order) => {
    if (rule.media !== null && rule.media !== media) return [];
    const weights = rule.selectors.filter((selector) => !selector.includes("::") && !selector.includes(":has(") && el.matches(selector)).map(weight);
    return weights.length === 0 ? [] : [{ rule, order, weight: Math.max(...weights) }];
  });
  hits.sort((one, other) => one.weight - other.weight || one.order - other.order);
  return new Map(hits.flatMap(({ rule }) => [...rule.decls]));
}

/** The media query of the layout whose rule for `selector` sizes a field card. */
function layoutOf(selector: string): string {
  const media = boardCss.rules.find((rule) => rule.media !== null && rule.selectors.includes(selector) && rule.decls.has("width"))?.media;
  if (media === undefined || media === null) throw new Error(`no layout sizes ${selector}`);
  return media;
}

/** Every layout: the base sheet, a desktop's rows and an upright phone's, which each size a field card their own way. */
const LAYOUTS = [null, layoutOf('.zone[data-row="units"] > .card.cf-host--minion'), layoutOf(".zone > .card")] as const;

type Stands = { side: "you" | "opponent"; row: "units" | "backrow"; position: "ATK" | "DEF"; turning?: true };

const SIZES = [
  { name: "a GIGA", mark: { giga: true }, lanes: 2, rows: 2 },
  { name: "a wide Unit", mark: { wide: true }, lanes: 3, rows: 1 },
  { name: "a wide GIGA", mark: { giga: true, wide: true }, lanes: 5, rows: 2 },
] as const;

/** The anchor's card on a rendered board, its zone's own declarations under its own. */
function declsOfCard(mark: { giga?: true; wide?: true }, { side, row, position, turning }: Stands, media: string | null): Map<string, string> {
  const owner = side === "you" ? "p1" : "p2";
  const held = row === "units" ? { units: [unit(owner, { ...mark, position }), null, null, null, null] } : { backrow: [faceUpBackrow(owner, mark), null, null, null, null] };
  const board = renderBoard(baseView({ [side]: { ...emptySide(owner), ...held } }));
  const zone = board.querySelector(`[data-testid="${testid.zone(side, row, 1)}"]`);
  const card = zone?.querySelector(":scope > .card");
  if (zone === null || card === null || card === undefined) throw new Error(`no card in ${side} ${row} 1`);
  if (turning === true) card.setAttribute("data-animating", "positionSwitched");
  const decls = new Map([...cascade(zone, boardCss, media), ...cascade(card, boardCss, media), ...(turning === true ? cascade(card, animCss, null) : [])]);
  cleanup();
  return decls;
}

/** The card's own box, its `y` from the edge its span grows away from. */
function boxOf(decls: Map<string, string>, zone: ZoneSize): Box {
  const edge = declared(decls, "top") === "auto" ? "bottom" : "top";
  const read = (name: string, axis: "x" | "y"): number => px(declared(decls, name), decls, zone, axis);
  return { x: read("left", "x"), y: read(edge, "y"), w: read("width", "x"), h: read("height", "y") };
}

/** Where `box` shows under `scale(sx, sy)` and then a turn of `quarter` (0 or 90deg), about its centre. */
function shown(box: Box, quarter: boolean, sx = 1, sy = 1): Box {
  const w = box.w * sx;
  const h = box.h * sy;
  const [across, down] = quarter ? [h, w] : [w, h];
  return { x: box.x + box.w / 2 - across / 2, y: box.y + box.h / 2 - down / 2, w: across, h: down };
}

function expectSameBox(actual: Box, expected: Box): void {
  for (const key of ["x", "y", "w", "h"] as const) expect(actual[key], key).toBeCloseTo(expected[key], 6);
}

function footprintOf(size: (typeof SIZES)[number], zone: ZoneSize): Box {
  return { x: 0, y: 0, w: size.lanes * zone.w + (size.lanes - 1) * zone.gap, h: size.rows * zone.h + (size.rows - 1) * zone.gap };
}

const UNIT_SIDES = ["you", "opponent"] as const;

function transformAt(name: string, at: "0%" | "100%"): string | undefined {
  const body = keyframeBodies(animCss).get(name) ?? "";
  for (const chunk of body.split("}")) {
    const [stop, decls] = chunk.split("{");
    if (stop?.trim() === at) return parseDecls(decls ?? "").get("transform");
  }
  return undefined;
}

describe("R9762003 a card of more than one zone is drawn over exactly the zones it fills, in every layout", () => {
  for (const size of SIZES) {
    it(`R9762003 R3546004 R8389009 ${size.name} in Attack Position, on either side and in either row it may stand in`, () => {
      const rows = size.rows === 1 ? (["units"] as const) : (["units", "backrow"] as const);
      for (const media of LAYOUTS) {
        for (const side of UNIT_SIDES) {
          for (const row of rows) {
            const decls = declsOfCard(size.mark, { side, row, position: "ATK" }, media);
            expect(declared(decls, "position")).toBe("absolute");
            expect(declared(decls, "max-width")).toBe("none");
            expect(declared(decls, "aspect-ratio")).toBe("auto");
            // The span grows toward its side's other row: down for your units and the enemy backrow.
            expect(declared(decls, "top"), `${side} ${row}`).toBe((side === "you") === (row === "units") ? "0" : "auto");
            for (const zone of ZONES) expectSameBox(boxOf(decls, zone), footprintOf(size, zone));
          }
        }
      }
    });

    it(`R5053000 R9762003 ${size.name} in Defense Position, turned a quarter at full size`, () => {
      for (const media of LAYOUTS) {
        for (const side of UNIT_SIDES) {
          const def = declsOfCard(size.mark, { side, row: "units", position: "DEF" }, media);
          // Card.tsx turns a DEF card `rotate(90deg) scale(var(--def-scale, 1))`: a pure quarter turn here.
          expect(declared(def, "--def-scale")).toBe("1");
          for (const zone of ZONES) expectSameBox(shown(boxOf(def, zone), true), footprintOf(size, zone));
        }
      }
    });

    it(`R5053000 R9762003 the switch turns ${size.name} from one resting box onto the other, ending inside its zones`, () => {
      for (const side of UNIT_SIDES) {
        for (const zone of ZONES) {
          const toDef = declsOfCard(size.mark, { side, row: "units", position: "ATK", turning: true }, null);
          const toAtk = declsOfCard(size.mark, { side, row: "units", position: "DEF", turning: true }, null);
          expect(toDef.get("animation-name")).toBe("jk-rotate-def-giga");
          expect(toAtk.get("animation-name")).toBe("jk-rotate-atk-giga");
          const scaled = (decls: Map<string, string>, quarter: boolean): Box =>
            shown(boxOf(decls, zone), quarter, px("var(--giga-turn-x)", decls, zone, "x"), px("var(--giga-turn-y)", decls, zone, "x"));
          expectSameBox(scaled(toDef, true), footprintOf(size, zone));
          expectSameBox(scaled(toAtk, false), footprintOf(size, zone));
        }
      }
    });
  }

  it("R5053000 the anchor zone answers its size to its card while the card is on its side or turning, in every layout", () => {
    const container = boardCss.rules.find((rule) =>
      rule.selectors.some((s) => s.startsWith('.zone:is([data-giga="anchor"], [data-wide="anchor"]):has(') && s.includes('[data-position="DEF"]') && s.includes('[data-animating="positionSwitched"]')),
    );
    expect(container?.media).toBeNull();
    expect(container?.decls.get("container-type")).toBe("size");
  });

  it("R5053000 each turn starts on its card's resting transform and ends stretched onto the footprint", () => {
    // ATK rests on none, DEF on a quarter turn at `--def-scale: 1`.
    expect(transformAt("jk-rotate-def-giga", "0%")).toBe("rotate(0deg) scale(1)");
    expect(transformAt("jk-rotate-atk-giga", "0%")).toBe("rotate(90deg) scale(1)");
    expect(transformAt("jk-rotate-def-giga", "100%")).toBe("rotate(90deg) scale(var(--giga-turn-x), var(--giga-turn-y))");
    expect(transformAt("jk-rotate-atk-giga", "100%")).toBe("rotate(0deg) scale(var(--giga-turn-x), var(--giga-turn-y))");
  });

  it("R5053000 on a landscape phone the one-tile gem cap passes a GIGA's anchor by, so its gems keep the face's own size", () => {
    const caps = boardCss.rules.filter(
      (rule) => rule.media?.includes("(orientation: landscape) and (max-height: 500px)") === true && rule.decls.get("min-width") === "13px" && rule.selectors.some((s) => s.endsWith(" .stat")),
    );
    expect(caps.length).toBeGreaterThan(0);
    for (const cap of caps) expect(cap.selectors).toEqual(['.zone:where(:not([data-giga="anchor"])) .stat']);
  });
});

function wideOf(board: HTMLElement, side: "you" | "opponent", row: "units" | "backrow", lane: number): string | null {
  const zone = board.querySelector(`[data-testid="${testid.zone(side, row, lane)}"]`);
  if (zone === null) throw new Error(`no zone ${side} ${row} ${lane}`);
  return zone.getAttribute("data-wide");
}

describe("R8389009 a wide Unit drawn across its three unit zones", () => {
  it("R8389009 your wide Unit's zone is the anchor and the next two unit zones are covered", () => {
    const board = renderBoard(
      baseView({
        you: { ...emptySide("p1"), units: [null, unit("p1", { wide: true }), null, null, null] },
      }),
    );
    expect(wideOf(board, "you", "units", 1)).toBeNull();
    expect(wideOf(board, "you", "units", 2)).toBe("anchor");
    expect(wideOf(board, "you", "units", 3)).toBe("covered");
    expect(wideOf(board, "you", "units", 4)).toBe("covered");
    expect(wideOf(board, "you", "units", 5)).toBeNull();
    expect(wideOf(board, "you", "backrow", 2)).toBeNull();
    expect(wideOf(board, "you", "backrow", 3)).toBeNull();
  });

  it("R8389009 an enemy wide Unit covers its own side's zones alone", () => {
    const board = renderBoard(
      baseView({
        opponent: { ...emptySide("p2"), units: [unit("p2", { wide: true }), null, null, null, null] },
      }),
    );
    expect(wideOf(board, "opponent", "units", 1)).toBe("anchor");
    expect(wideOf(board, "opponent", "units", 2)).toBe("covered");
    expect(wideOf(board, "opponent", "units", 3)).toBe("covered");
    expect(wideOf(board, "you", "units", 1)).toBeNull();
  });
});

describe("R10308004 a wide Unit's picture is stretched over its zones", () => {
  /** What the sheet declares on the portrait and the art of the card a zone holds, on a unit row of `side`. */
  function pictureOf(mark: { giga?: true; wide?: true }, side: "you" | "opponent", media: string | null): { portrait: Map<string, string>; art: Map<string, string> } {
    const owner = side === "you" ? "p1" : "p2";
    const board = renderBoard(baseView({ [side]: { ...emptySide(owner), units: [unit(owner, mark), null, null, null, null] } }));
    const art = board.querySelector(`[data-testid="${testid.zone(side, "units", 1)}"] > .card .cf-portrait > .cf-art`);
    if (art?.parentElement == null) throw new Error(`no art in ${side} units 1`);
    const decls = { portrait: cascade(art.parentElement, boardCss, media), art: cascade(art, boardCss, media) };
    cleanup();
    return decls;
  }

  it("R10308004 a square of the portrait's height, pulled sideways alone, covers a wide portrait and a wide GIGA's exactly, in every layout", () => {
    for (const { mark, lanes, rows } of SIZES.filter((size) => "wide" in size.mark)) {
      for (const side of UNIT_SIDES) {
        for (const media of LAYOUTS) {
          const { portrait, art } = pictureOf(mark, side, media);
          expect(portrait.get("container-type")).toBe("size");
          for (const zone of ZONES) {
            // The art's percent units read the portrait, its container: the card's box.
            const box: ZoneSize = { w: lanes * zone.w + (lanes - 1) * zone.gap, h: rows * zone.h + (rows - 1) * zone.gap, gap: zone.gap };
            const read = (name: string, axis: "x" | "y"): number => px(declared(art, name), art, box, axis);
            const square: Box = { x: read("left", "x"), y: read("top", "y"), w: read("width", "x"), h: read("height", "y") };
            expect(square.w).toBeCloseTo(square.h, 6);
            const pull = /^(tan\(.*\)) 1$/.exec(declared(art, "scale"))?.[1];
            if (pull === undefined) throw new Error("the scale pulls the picture both ways");
            expectSameBox(shown(square, false, px(pull, art, box, "x")), { x: 0, y: 0, w: box.w, h: box.h });
          }
        }
      }
    }
  });

  it("R10308004 a GIGA that is not wide and a Unit of one zone keep their picture's shape", () => {
    for (const mark of [{ giga: true } as const, {}]) {
      const { portrait, art } = pictureOf(mark, "you", null);
      expect(portrait.has("container-type")).toBe(false);
      expect(art.has("scale")).toBe(false);
    }
  });
});

describe("R9762003 a wide GIGA drawn across its whole side", () => {
  const LANES = [1, 2, 3, 4, 5];

  it("R9762003 one unit covers its ten zones and none across the board, and so does a face-down card", () => {
    const boards: { side: "you" | "opponent"; row: "units" | "backrow"; view: Partial<PlayerView> }[] = [
      { side: "you", row: "units", view: { you: { ...emptySide("p1"), units: [unit("p1", { giga: true, wide: true }), null, null, null, null] } } },
      { side: "opponent", row: "backrow", view: { opponent: { ...emptySide("p2"), backrow: [{ faceDown: true, giga: true, wide: true }, null, null, null, null] } } },
    ];
    for (const { side, row, view } of boards) {
      const board = renderBoard(baseView(view));
      const across = side === "you" ? "opponent" : "you";
      for (const each of ["units", "backrow"] as const) {
        for (const lane of LANES) {
          expect(gigaOf(board, side, each, lane), `${side} ${each} ${lane}`).toBe(each === row && lane === 1 ? "anchor" : "covered");
          expect(gigaOf(board, across, each, lane)).toBeNull();
        }
      }
      cleanup();
    }
  });

  it("R9762003 R8389009 the covered zones of a wide card draw no outline", () => {
    const covered = boardCss.rules.find((rule) => rule.media === null && rule.selectors.includes('.zone:is([data-giga="covered"], [data-wide="covered"])'));
    expect(covered?.decls.get("background")).toBe("transparent");
    expect(covered?.decls.get("border-color")).toBe("transparent");
  });
});
