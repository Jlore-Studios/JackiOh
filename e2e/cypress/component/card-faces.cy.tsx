// Polish 6: the pixel half of the card faces (https://github.com/Jlore-Studios/JackiOh/blob/6d2a8ce687c8b72771ce77d1dd2c4516ea3f955f/docs/polish/6-cards.md, behaviors B15 and B21). jsdom has no layout, so
// apps/web/src/cards/CardFace.test.tsx can only check the DOM; whether a name and a rules box fit their boxes, and
// whether the board fits BUILD M5-T1's two viewports with the real catalog's names, is measured here, in Chrome:
//   B15  every catalog card, base and radiant face, as a full CardFace 270 px and 170 px wide.
//   R1017002  every card the homescreen's hand can deal (`rotationPool`, the widest pool).
//   §10.10  faces in play (the live card, `faceModel` with `inPlay`), and #82's Discover of numbers (R247).
//   B21  `Game` rendering `fullBoardView()` with the real catalog in `CatalogContext`; board-layout.cy.tsx
//        measures the same board with no catalog, where every name is a short def id.
// R3343001: a Mythic's Default prints Full art while the Full-art cards setting is on, as a hero portrait's card does,
// so B15 and R1017002 hold it to a full-art face's boxes then, and measure its normal face, words and all, with the
// setting off; a Legendary's Extended art keeps its words whatever the setting and is measured as any face. The faces
// in play are measured with it off, since a Heroic Power's rolled power is a Mythic's rules text.
// Every measurement sits inside `.should()`, so it retries while `useFitText` settles, and carries a control, because
// "fits" is satisfied by a box that collapsed to nothing. The catalog comes from `@jackioh/cards`, which the client's
// aliases resolve to its wire layer's reader of crates/cards/catalog.json (e2e/cypress.config.ts). Client code comes
// from apps/web/src, and from outside apps/web/src/cards only through its barrel, cards/index.ts.

import { CATALOG } from "@jackioh/cards";
import {
  CardFace,
  FACE_ASPECT,
  LONG_FACES,
  POWER_WORDS,
  faceModel,
  faceText,
  type FaceModel,
} from "../../../apps/web/src/cards/index.ts";
import { FIT_FLOOR_PX } from "../../../apps/web/src/cards/constants.ts";
import { FullArtAllowed, fullArtSource, showsFullArt } from "../../../apps/web/src/cards/fullArt.ts";
import { CARD_SETTINGS_DEFAULTS, readCardSettings, writeCardSettings } from "../../../apps/web/src/cards/settings.ts";
import { defaultLookOf, isFullBleed } from "../../../apps/web/src/cards/versions.ts";
import { CatalogContext, lookupFromDefs } from "../../../apps/web/src/game/catalog.ts";
import Game from "../../../apps/web/src/game/Game.tsx";
import { FAN_CARD_MAX_PX, rotationPool } from "../../../apps/web/src/routes/landingFan.ts";
import { baseView, card, emptySide, fullBoardView, fusedDef, pendingFor } from "../../../apps/web/src/test/fixtures.ts";

type CardDef = (typeof CATALOG)[string];

const DEFS: readonly CardDef[] = Object.values(CATALOG);

/** Retries cover `useFitText`'s binary search and the ResizeObserver passes behind it. */
const SETTLE_TIMEOUT_MS = 15_000;

/**
 * #5491: how many faces one mount holds. A document of the whole catalog (1,466 entries, about 570,000 DOM nodes) spent
 * its time in style and layout and ran this spec past its shard's 40-minute timeout; 150 at a time measured all eight
 * B15 checks in about 12 minutes, each face still measured once in each check.
 */
const FACES_PER_MOUNT = 150;

/** `items` in runs of `size`, the last one shorter. */
function chunksOf<T>(items: readonly T[], size: number): T[][] {
  const runs: T[][] = [];
  for (let at = 0; at < items.length; at += size) runs.push(items.slice(at, at + size));
  return runs;
}

/**
 * R3343001: whether `def`'s Default prints Full art, a Mythic's (a token's by its printed rarity, a listed token's its
 * parent's, R2655002), which the Full-art cards setting decides on it.
 */
function defaultsToFullArt(def: CardDef): boolean {
  return isFullBleed(defaultLookOf(fullArtSource(def.id)));
}

/**
 * The Full-art cards setting a catalog check runs under (R3343001): on, the default, over every face it measures; off,
 * over the faces whose look it changes, every Mythic's, which then prints its normal face with its words.
 */
const FULL_ART_SETTINGS = [
  { fullArt: true, label: "", measures: (_def: CardDef): boolean => true },
  { fullArt: false, label: " with Full-art cards off, every Mythic's normal face", measures: defaultsToFullArt },
] as const;

// Each check starts at the default settings; one that needs Full-art cards off says so.
beforeEach(() => {
  writeCardSettings({ ...CARD_SETTINGS_DEFAULTS });
});

after(() => {
  writeCardSettings({ ...CARD_SETTINGS_DEFAULTS });
});

/* B15 */

type FitBox = { width: number; clampAllowed: boolean };

/** B15's two widths. At 270 px nothing may clamp; at 170 px only a face that prints less may (R1017000). */
const FIT_BOXES: readonly FitBox[] = [
  { width: 270, clampAllowed: false },
  { width: 170, clampAllowed: true },
];

/**
 * R1017000: only a face that prints less than its whole text (a short form, or its text clamped, the face model's `short` and `clamp`)
 * may clamp, at 170 px. #98 Heroic Power's face prints the header over its thirteen powers: no clamp (#1017).
 */
function clampAllowedFor(def: CardDef, box: FitBox, radiant: boolean): boolean {
  return box.clampAllowed && faceText(faceModel({ defId: def.id, def, radiant })).less;
}

const FACES = [
  { label: "base", radiant: false },
  { label: "radiant", radiant: true },
] as const;

function heightFor(width: number): number {
  return Math.round(width / FACE_ASPECT);
}

/** What the face prints: its whole text, a radiant face's included (R277). */
function printedLength(def: CardDef, radiant: boolean): number {
  return faceModel({ defId: def.id, def, radiant }).text.full.length;
}

function FaceGrid({ defs, width, radiant }: { defs: readonly CardDef[]; width: number; radiant: boolean }) {
  const height = heightFor(width);
  return (
    <div style={{ display: "flex", flexWrap: "wrap", alignItems: "flex-start", gap: 8, padding: 8 }}>
      {defs.map((def) => (
        <div key={def.id} data-fit-box={def.id} style={{ width, height, flex: "none" }}>
          <CardFace face={faceModel({ defId: def.id, def, radiant })} layout="full" />
        </div>
      ))}
    </div>
  );
}

/** Every way one face fails B15, as readable lines. Empty means it fits. */
function fitProblems(doc: Document, def: CardDef, box: FitBox, radiant: boolean): string[] {
  const problems: string[] = [];
  const where = `${def.id} (${def.name}) ${radiant ? "radiant" : "base"} at ${box.width}px`;
  const cell = doc.querySelector(`[data-fit-box="${def.id}"]`);
  const cf = cell?.querySelector<HTMLElement>(":scope > .cf") ?? null;
  if (cf === null) return [`${where}: no .cf in its box`];

  // Control: the face fills its 5:7 box, so a collapsed face cannot "fit" by being empty.
  const rect = cf.getBoundingClientRect();
  const height = heightFor(box.width);
  if (Math.abs(rect.width - box.width) > 1 || Math.abs(rect.height - height) > 1) {
    problems.push(`${where}: .cf is ${rect.width}x${rect.height}, not ${box.width}x${height}`);
  }

  // R1017001: a hero portrait's card prints its art across the face and no words, so its name is
  // all it has to fit, and it has no rules box at all. R3343001: so does every Mythic, whose Default
  // prints Full art, while the Full-art cards setting is on.
  const fullArt = showsFullArt(faceModel({ defId: def.id, def, radiant })) || (readCardSettings().fullArt && defaultsToFullArt(def));
  if ((cf.getAttribute("data-full-art") === "true") !== fullArt) {
    problems.push(`${where}: data-full-art is ${cf.getAttribute("data-full-art") ?? "unset"}, expected ${fullArt ? "true" : "unset"}`);
  }
  if (fullArt && cf.querySelector(".card-text") !== null) problems.push(`${where}: a full-art face prints a rules box`);

  for (const selector of fullArt ? [".card-name"] : [".card-name", ".card-text"]) {
    const el = cf.querySelector<HTMLElement>(selector);
    if (el === null) {
      problems.push(`${where}: no ${selector}`);
      continue;
    }
    // A rules box that may clamp and did is cut at a line with an ellipsis, by design: the rest of
    // its text is scrollable overflow it never paints (fit.ts). It must still stay inside the face
    // and print at the reading floor, which is what is checked for it instead.
    if (selector === ".card-text" && el.getAttribute("data-clamped") === "true" && clampAllowedFor(def, box, radiant)) {
      const face = cf.getBoundingClientRect();
      const own = el.getBoundingClientRect();
      if (own.bottom > face.bottom + 1 || own.top < face.top - 1) problems.push(`${where}: a clamped .card-text runs off the face`);
      const px = parseFloat(getComputedStyle(el).fontSize);
      if (px < FIT_FLOOR_PX - 0.05) problems.push(`${where}: a clamped .card-text prints at ${px.toFixed(2)}px, under the floor`);
      continue;
    }
    if (el.scrollHeight > el.clientHeight + 1) {
      problems.push(`${where}: ${selector} scrollHeight ${el.scrollHeight} > clientHeight ${el.clientHeight} + 1`);
    }
    if (el.scrollWidth > el.clientWidth + 1) {
      problems.push(`${where}: ${selector} scrollWidth ${el.scrollWidth} > clientWidth ${el.clientWidth} + 1`);
    }
  }

  // Controls: the name is there and has a box; a card with text shows its rules box (both
  // widths are well above FACE_TEXT_MIN_HEIGHT_PX, so the container query hides nothing).
  const name = cf.querySelector<HTMLElement>(".card-name");
  if (name !== null) {
    if (name.textContent !== def.name) problems.push(`${where}: .card-name reads "${name.textContent ?? ""}"`);
    if (name.clientWidth === 0 || name.clientHeight === 0) problems.push(`${where}: .card-name has no box`);
  }
  const text = cf.querySelector<HTMLElement>(".card-text");
  if (text !== null && def.base.text !== "" && (text.clientWidth === 0 || text.clientHeight === 0)) {
    problems.push(`${where}: .card-text has no box`);
  }

  // R1017000: no face gives its art's room to its words.
  if (cf.hasAttribute("data-long")) problems.push(`${where}: takes the long layout (printed text is ${printedLength(def, radiant)} characters, premise-long: ${String(LONG_FACES.includes(`${def.id} ${radiant ? "radiant" : "base"}`))})`);

  const clamped = [...cf.querySelectorAll<HTMLElement>("[data-clamped]")];
  const mayClamp = clampAllowedFor(def, box, radiant);
  if (clamped.length > 0 && !mayClamp) {
    const which = clamped.map((el) => `.${(el.getAttribute("class") ?? "").split(/\s+/).join(".")}`).join(", ");
    problems.push(`${where}: data-clamped on ${which} (printed text is ${printedLength(def, radiant)} characters)`);
  }
  for (const el of clamped) {
    if (el.getAttribute("data-clamped") !== "true") problems.push(`${where}: data-clamped="${el.getAttribute("data-clamped") ?? ""}"`);
  }
  return problems;
}

describe("B15: every catalog face fits its name and rules text at 270 px and 170 px", () => {
  // The premise this run assumes — every face over 260 printed characters prints a short form —
  // is pinned per pull request in apps/web/src/cards/textLimit.test.ts against LONG_FACES.
  for (const setting of FULL_ART_SETTINGS) {
    for (const box of FIT_BOXES) {
      for (const face of FACES) {
        const rule = box.clampAllowed ? "only a face that prints less may clamp" : "nothing clamps";
        it(`B15 every ${face.label} face at ${box.width}px wide${setting.label}: name and text within their boxes, ${rule}`, () => {
          writeCardSettings({ ...CARD_SETTINGS_DEFAULTS, fullArt: setting.fullArt });
          const defs = DEFS.filter(setting.measures);
          // Control: an empty catalog fits trivially.
          expect(defs.length, "faces to measure").to.be.greaterThan(0);
          // #5491: a run of FACES_PER_MOUNT faces at a time, each mount replacing the last.
          for (const run of chunksOf(defs, FACES_PER_MOUNT)) {
            cy.mount(<FaceGrid defs={run} width={box.width} radiant={face.radiant} />);
            cy.get("[data-fit-box] > .cf").should("have.length", run.length);
            cy.document({ log: false, timeout: SETTLE_TIMEOUT_MS }).should((doc) => {
              const problems = run.flatMap((def) => fitProblems(doc, def, box, face.radiant));
              expect(problems, `B15 ${face.label} faces at ${box.width}px${setting.label}`).to.deep.equal([]);
            });
          }
        });
      }
    }
  }
});

/* R1017002 */

describe("R1017002: every card the homescreen's hand can deal prints whole on a fan card", () => {
  // Worked out through the face model, so only once the module is loaded (support/component.tsx): the widest pool, and
  // the one the fan deals from with Full-art cards off (landing.tsx's `rotationPool(fullArt)`).
  let FAN_DEFS: { readonly on: ReturnType<typeof rotationPool>; readonly off: ReturnType<typeof rotationPool> } = { on: [], off: [] };
  before(() => {
    FAN_DEFS = { on: rotationPool(true), off: rotationPool(false) };
  });
  const fanBox: FitBox = { width: FAN_CARD_MAX_PX, clampAllowed: false };

  for (const setting of FULL_ART_SETTINGS) {
    for (const face of FACES) {
      it(`R1017002 every ${face.label} face the fan can deal, at ${FAN_CARD_MAX_PX}px wide${setting.label}, keeps its art's room and its whole text`, () => {
        writeCardSettings({ ...CARD_SETTINGS_DEFAULTS, fullArt: setting.fullArt });
        const defs = FAN_DEFS[setting.fullArt ? "on" : "off"].filter(setting.measures);
        // Control: an empty pool fits trivially.
        expect(defs.length, "faces to measure").to.be.greaterThan(0);
        // #5491: a run of FACES_PER_MOUNT faces at a time, each mount replacing the last.
        for (const run of chunksOf(defs, FACES_PER_MOUNT)) {
          cy.mount(<FaceGrid defs={run} width={FAN_CARD_MAX_PX} radiant={face.radiant} />);
          cy.get("[data-fit-box] > .cf").should("have.length", run.length);
          cy.document({ log: false, timeout: SETTLE_TIMEOUT_MS }).should((doc) => {
            const problems = run.flatMap((def) => fitProblems(doc, def, fanBox, face.radiant));
            expect(problems, `R1017002 ${face.label} fan faces at ${String(FAN_CARD_MAX_PX)}px${setting.label}`).to.deep.equal([]);
          });
        }
      });
    }
  }
});

/* Radiant frames, B13/B14 */

// A radiant face is gold foil, but gilds its frame rather than replacing it: the type's panel
// color and the rarity's edge still show, so a radiant Trap and a radiant Field Trap, or a radiant
// Common and a radiant Rare, never draw the same frame.
describe("radiant frames keep their type and rarity", () => {
  const RADIANT = [
    { id: "core-041", what: "Trap" },
    { id: "core-018", what: "Field Trap" },
    { id: "core-005", what: "Common Spell" },
    { id: "core-017", what: "Rare Spell" },
  ] as const;

  it("the radiant Trap and Field Trap panels differ, and so do the radiant Common and Rare edges", () => {
    cy.mount(
      <div style={{ display: "flex", gap: 8, padding: 8 }}>
        {RADIANT.map(({ id }) => {
          const def = CATALOG[id] as CardDef;
          return (
            <div key={id} data-frame={id} style={{ width: 150, height: heightFor(150) }}>
              <CardFace face={faceModel({ defId: id, def, radiant: true })} layout="full" />
            </div>
          );
        })}
      </div>,
    );
    cy.document().should((doc) => {
      const panel = (id: string): string =>
        getComputedStyle(doc.querySelector(`[data-frame="${id}"] .cf-scale`) as Element).backgroundImage;
      const edge = (id: string): string => getComputedStyle(doc.querySelector(`[data-frame="${id}"] .cf`) as Element).backgroundImage;
      const art = (id: string): string =>
        getComputedStyle(doc.querySelector(`[data-frame="${id}"] .cf-art`) as Element).clipPath;
      expect(panel("core-041"), "radiant Trap vs Field Trap panel").to.not.eq(panel("core-018"));
      expect(art("core-041"), "Trap vs Field Trap window").to.not.eq(art("core-018"));
      expect(edge("core-005"), "radiant Common vs Rare edge").to.not.eq(edge("core-017"));
    });
  });
});

/* R503 */

describe("R503: the set mark, printed rarity and the new families on real faces", () => {
  /** One card per set, and the frames that crowd the band the mark sits in. */
  const MARKED = [
    { id: "core-020", why: "a Core Unit (stats in the bottom corners)" },
    { id: "classic-043", why: "a Classic Spell" },
    { id: "classicplus-043", why: "a Classic+ Legendary Spell (crest)" },
    { id: "classicplus-019-1", why: "a Classic+ token printed Legendary" },
    { id: "classic-038", why: "a Classic Field Trap" },
    { id: "core-093", why: "a short form (a dense rules box ending in …)" },
    { id: "core-004", why: "a full-art hero card (R1017001: the gem and mark in the top-right corner)" },
  ] as const;

  /** What the mark must never cover. */
  const CLEAR_OF = [".cost-gem", ".card-name", ".cf-gem", ".card-text", ".cf-atk", ".cf-hp", ".cf-crest"] as const;

  function overlaps(a: DOMRect, b: DOMRect): boolean {
    const SLACK = 0.5;
    return a.left < b.right - SLACK && b.left < a.right - SLACK && a.top < b.bottom - SLACK && b.top < a.bottom - SLACK;
  }

  function Faces({ width, radiant = false }: { width: number; radiant?: boolean }) {
    return (
      <div style={{ display: "flex", flexWrap: "wrap", gap: 8, padding: 8 }}>
        {MARKED.map(({ id }) => {
          const def = CATALOG[id] as CardDef;
          return (
            <div key={id} data-marked={id} style={{ width, height: heightFor(width), flex: "none" }}>
              {/* R2655002: this token prints its parent's full art now; the row reads its printed-rarity frame. */}
              <FullArtAllowed allowed={id !== "classicplus-019-1"}>
                <CardFace face={faceModel({ defId: id, def, radiant })} layout="full" />
              </FullArtAllowed>
            </div>
          );
        })}
      </div>
    );
  }

  for (const { width, radiant, least } of [
    { width: 270, radiant: false, least: 14 },
    { width: 170, radiant: true, least: 10 },
    { width: 100, radiant: false, least: 8 },
  ] as const) {
    it(`R503 the mark is on the face, at least ${least}px, and clear of the gems, name, text, stats and crest at ${width}px`, () => {
      cy.mount(<Faces width={width} radiant={radiant} />);
      cy.document().should((doc) => {
        for (const { id, why } of MARKED) {
          const cf = doc.querySelector<HTMLElement>(`[data-marked="${id}"] > .cf`);
          const mark = cf?.querySelector<HTMLElement>(".cf-set") ?? null;
          expect(mark, `${id}: ${why}`).to.not.eq(null);
          if (cf === null || mark === null) continue;
          const face = cf.getBoundingClientRect();
          const own = mark.getBoundingClientRect();
          expect(own.width, `${id} mark width`).to.be.at.least(least);
          expect(own.left, `${id} inside`).to.be.at.least(face.left);
          expect(own.right, `${id} inside`).to.be.at.most(face.right);
          expect(own.top, `${id} inside`).to.be.at.least(face.top);
          expect(own.bottom, `${id} inside`).to.be.at.most(face.bottom);
          for (const selector of CLEAR_OF) {
            for (const other of cf.querySelectorAll<HTMLElement>(selector)) {
              if (getComputedStyle(other).display === "none") continue;
              expect(overlaps(own, other.getBoundingClientRect()), `${id} (${why}) at ${width}px: the mark covers ${selector}`).to.eq(false);
            }
          }
        }
      });
    });
  }

  it("R503 the smallest faces drop the mark", () => {
    cy.mount(<Faces width={60} />);
    cy.document().should((doc) => {
      const marks = [...doc.querySelectorAll<HTMLElement>(".cf-set")];
      expect(marks, "every face still carries it in the DOM").to.have.length(MARKED.length);
      for (const mark of marks) expect(getComputedStyle(mark).display).to.eq("none");
    });
  });

  it("R503 a Legendary-printed token's frame and gem are Legendary's, not Token's grey", () => {
    cy.mount(<Faces width={170} />);
    cy.document().should((doc) => {
      const token = doc.querySelector<HTMLElement>('[data-marked="classicplus-019-1"] .cf-gem');
      const legendary = doc.querySelector<HTMLElement>('[data-marked="classicplus-043"] .cf-gem');
      expect(token, "the token has a gem").to.not.eq(null);
      if (token === null || legendary === null) return;
      expect(getComputedStyle(token).backgroundImage).to.eq(getComputedStyle(legendary).backgroundImage);
    });
  });

  it("R503 the Book, Pancake and AI families draw their own pictures, each with its motif", () => {
    const FAMILY = [
      { id: "classic-016", theme: "book", motif: "flames" },
      { id: "classicplus-012-6", theme: "pancake", motif: "frost" },
      { id: "classicplus-t-ai-06", theme: "ai", motif: "flames" },
      { id: "classicplus-t-ai-05", theme: "ai", motif: null },
    ] as const;
    cy.mount(
      <div style={{ display: "flex", gap: 8, padding: 8 }}>
        {FAMILY.map(({ id }) => {
          const def = CATALOG[id] as CardDef;
          return (
            <div key={id} data-family={id} style={{ width: 200, height: heightFor(200) }}>
              <CardFace face={faceModel({ defId: id, def, radiant: false })} layout="full" />
            </div>
          );
        })}
      </div>,
    );
    cy.document().should((doc) => {
      const pictures = new Set<string>();
      for (const { id, theme, motif } of FAMILY) {
        const art = doc.querySelector<HTMLElement>(`[data-family="${id}"] .cf-art`);
        expect(art, id).to.not.eq(null);
        if (art === null) continue;
        expect(art.getAttribute("data-art-theme"), id).to.eq(theme);
        expect(art.getAttribute("data-art-motif"), id).to.eq(motif);
        const picture = getComputedStyle(art).backgroundImage;
        expect(picture, id).to.contain("data:image/svg+xml");
        pictures.add(picture);
        expect(art.getBoundingClientRect().height, `${id} art has a box`).to.be.greaterThan(40);
      }
      expect(pictures.size).to.eq(FAMILY.length);
    });
  });
});

/* B21 */

/** BUILD M5-T1's two viewports. */
const VIEWPORTS = [
  { label: "desktop", width: 1280, height: 720 },
  { label: "phone", width: 390, height: 844 },
] as const;

/** `[data-testid="board"]`: apps/web/src/game/contract.ts `testid.board`. */
const BOARD = '[data-testid="board"]';
/** 10 units and 10 backrow cards: `.card` is on faces and backs alike, `.field` holds only lanes. */
const FIELD_CARDS = `${BOARD} .field .card`;
const FIELD_CARD_COUNT = 20;

describe("B21: the full board with the real catalog fits 1280x720 and 390x844", () => {
  beforeEach(() => {
    cy.mount(
      <CatalogContext.Provider value={lookupFromDefs(CATALOG)}>
        <div className="app-shell app-shell--wide">
          <Game view={fullBoardView()} legal={[]} onAction={() => undefined} />
        </div>
      </CatalogContext.Provider>,
    );
  });

  for (const viewport of VIEWPORTS) {
    const where = `${viewport.label} ${viewport.width}x${viewport.height}`;

    it(`B21 all 20 field cards are visible and nothing overflows horizontally at ${where}`, () => {
      cy.viewport(viewport.width, viewport.height);
      cy.get(BOARD).should("be.visible");

      // Control: the catalog really is in, so the board carries full names, not def ids.
      cy.get(`${BOARD} .field .card-name`).should(($names) => {
        const names = $names.toArray().map((el) => el.textContent ?? "");
        expect(names, "catalog names on the field").to.include.members([
          "Gary the Gambler",
          "Echoes of the Forgotten",
          "Jlockeed Shredder-10",
        ]);
        expect(names.filter((name) => /^core-\d/.test(name)), "def ids standing in for names").to.deep.equal([]);
      });

      // Card by card: the collection form of be.visible passes if ANY card is visible.
      cy.get(FIELD_CARDS)
        .should("have.length", FIELD_CARD_COUNT)
        .each(($card) => {
          cy.wrap($card, { log: false }).should("be.visible");
        });

      cy.document({ log: false }).should((doc) => {
        const board = doc.querySelector(BOARD);
        expect(board, "the board is mounted").to.not.eq(null);
        if (board === null) return;
        const box = board.getBoundingClientRect();

        expect(doc.documentElement.scrollWidth, `the document fits ${where}`).to.be.at.most(viewport.width);
        expect(doc.body.scrollWidth, `the body fits ${where}`).to.be.at.most(viewport.width);
        expect(board.scrollWidth, `the board's contents fit ${where}`).to.be.at.most(viewport.width);
        expect(Math.ceil(box.right), `the board's right edge is inside ${where}`).to.be.at.most(viewport.width);
        // Control: a collapsed board trivially fits; `.app-shell--wide` costs it 24px and no more.
        expect(Math.round(box.width), `the board spans ${where}`).to.be.at.least(viewport.width - 40);
      });
    });

    // Keyword chips are legible (an 8px floor, where scaling with a 59px minion alone gave 4.8px),
    // and the badges beside the face (the switch button, the counters, a Stack's buried count)
    // cover neither the cost gem nor the name plate.
    it(`B21 minion keyword chips are at least 8px, and no badge covers a cost gem or a name at ${where}`, () => {
      cy.viewport(viewport.width, viewport.height);
      // #2932: on a phone a unit with only a state-drawn keyword (Taunt's frame, a Divine Shield) hangs
      // nothing, so it is the chips that are counted, not their `.keywords` wrappers.
      cy.get(`${BOARD} .field .keywords > :is(.keyword, .cf-kw-more)`).should("have.length.at.least", 3);

      cy.document({ log: false }).should((doc) => {
        const chips = [...doc.querySelectorAll<HTMLElement>(`${BOARD} .field .keywords > :is(.keyword, .cf-kw-more)`)].filter(
          (chip) => getComputedStyle(chip).display !== "none",
        );
        expect(chips.length, "visible keyword chips").to.be.at.least(3);
        for (const chip of chips) {
          expect(parseFloat(getComputedStyle(chip).fontSize), `chip ${chip.textContent ?? ""} font`).to.be.at.least(8);
          expect(chip.getBoundingClientRect().height, `chip ${chip.textContent ?? ""} height`).to.be.at.least(10);
        }

        const overlap = (a: DOMRect, b: DOMRect): number =>
          Math.max(0, Math.min(a.right, b.right) - Math.max(a.left, b.left)) *
          Math.max(0, Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top));
        const problems: string[] = [];
        for (const card of doc.querySelectorAll<HTMLElement>(`${BOARD} .field .card.cf-host`)) {
          const name = card.querySelector(".cf .card-name")?.getBoundingClientRect();
          const gem = card.querySelector(".cf .cost-gem")?.getBoundingClientRect();
          // #258: the switch's glyph sits beside the card, in its zone, and is held to the same rule.
          const badges = [
            ...card.querySelectorAll<HTMLElement>(":scope > .counter, :scope > .buried-badge"),
            ...(card.parentElement?.querySelectorAll<HTMLElement>(":scope > .switch-button > .switch-glyph") ?? []),
          ];
          for (const badge of badges) {
            const box = badge.getBoundingClientRect();
            const label = `${card.getAttribute("data-testid") ?? "?"} ${badge.className}`;
            if (name !== undefined && overlap(box, name) > 1) problems.push(`${label} covers the name`);
            if (gem !== undefined && overlap(box, gem) > 1) problems.push(`${label} covers the cost gem`);
          }
        }
        // #2932, #3257: a phone's Activate controls and keyword marks stand in their own zone's top-left
        // corner (game/FieldBadges.tsx), the switch's zone being its own too, at the top-right: no mark covers
        // any switch's glyph, whichever zone it is in.
        const glyphs = [...doc.querySelectorAll<HTMLElement>(`${BOARD} .field .zone > .switch-button > .switch-glyph`)];
        for (const mark of doc.querySelectorAll<HTMLElement>(`${BOARD} .field .field-badges :is(.activate-control, .keyword, .cf-kw-more)`)) {
          const box = mark.getBoundingClientRect();
          if (box.width === 0 || box.height === 0) continue;
          for (const glyph of glyphs) {
            if (overlap(box, glyph.getBoundingClientRect()) > 1) problems.push(`a ${mark.className} covers a switch glyph`);
          }
        }
        expect(problems, `badges over a name or a cost gem at ${where}`).to.deep.equal([]);

        // A damaged or reduced stat reads red, as Hearthstone draws it, not a pale tint of white.
        const toned = [...doc.querySelectorAll<HTMLElement>(`${BOARD} .field .stat:is([data-tone="damaged"], [data-tone="reduced"])`)];
        expect(toned.length, "damaged or reduced stats on the fixture board").to.be.at.least(1);
        for (const stat of toned) {
          const [r = 0, g = 0, b = 0] = (getComputedStyle(stat).color.match(/\d+/g) ?? []).map(Number);
          expect(r - Math.max(g, b), `${stat.className} ${stat.textContent ?? ""} is red`).to.be.at.least(100);
        }
      });
    });

    // Cypress (and a player) clicks a card at its center. Every field unit carries a switch-position
    // <button>, disabled unless switching is legal, and a disabled button swallows the click, so a
    // badge drawn over the center makes the card unclickable.
    it(`B21 the center of every field card hits the card itself, not a control inside it, at ${where}`, () => {
      cy.viewport(viewport.width, viewport.height);
      cy.get(`${BOARD} .field [data-testid^="card-"]`).should("have.length.at.least", 10);

      cy.document({ log: false }).should((doc) => {
        const cards = [...doc.querySelectorAll<HTMLElement>(`${BOARD} .field [data-testid^="card-"]`)];
        const covered = cards.flatMap((card) => {
          const rect = card.getBoundingClientRect();
          const hit = doc.elementFromPoint(rect.left + rect.width / 2, rect.top + rect.height / 2);
          const owner = hit?.closest("[data-testid]") ?? null;
          return owner === card ? [] : [`${card.getAttribute("data-testid") ?? "?"} → ${owner?.getAttribute("data-testid") ?? hit?.tagName ?? "nothing"}`];
        });
        expect(covered, `field cards whose center is covered at ${where}`).to.deep.equal([]);
      });
    });
  }
});

/* prompt card options */

// A prompt's card options (the mulligan's, Discover's) draw the card's face across the option box
// prompt.css gives it: index.css pads every `.app-shell button` 9px 16px, which had squeezed the
// face to 48 px of an 82 px box.
describe("a card option in a prompt draws the card's face across its box", () => {
  for (const viewport of VIEWPORTS) {
    const where = `${viewport.label} ${viewport.width}x${viewport.height}`;

    it(`the mulligan's faces fill their options at ${where}`, () => {
      cy.viewport(viewport.width, viewport.height);
      const base = fullBoardView();
      const hand = Array.isArray(base.you.hand) ? base.you.hand : [];
      const view = {
        ...base,
        pending: pendingFor(
          "mulligan",
          hand.map((card) => ({ key: card.instanceId, label: card.defId, instanceId: card.instanceId })),
          { min: 0, max: hand.length, prompt: "Keep which cards?" },
        ),
      };
      cy.mount(
        <CatalogContext.Provider value={lookupFromDefs(CATALOG)}>
          <div className="app-shell app-shell--wide">
            <Game view={view} legal={[]} onAction={() => undefined} />
          </div>
        </CatalogContext.Provider>,
      );

      cy.document({ log: false }).should((doc) => {
        const options = [...doc.querySelectorAll<HTMLElement>('[data-testid^="prompt-option-"]')];
        expect(options.length, "one option per hand card").to.eq(hand.length);
        for (const option of options) {
          const face = option.querySelector<HTMLElement>(".cf-option > .cf");
          expect(face, "the option draws a face").to.not.eq(null);
          if (face === null) continue;
          const box = option.getBoundingClientRect();
          const drawn = face.getBoundingClientRect();
          const label = option.getAttribute("data-testid") ?? "?";
          expect(drawn.width, `${label} face width`).to.be.at.least(box.width - 12);
          expect(drawn.right, `${label} inside its box`).to.be.at.most(box.right + 0.5);
          expect(face.querySelector(".card-name")?.textContent ?? "", `${label} is named`).to.not.eq("");
        }
      });
    });
  }
});

/* faces in play, §10.10 */

// A face in play prints the card as the view says it stands, which can be text no catalog face
// has: a fused card's ingredients a line each (R102), a Heroic Power's one rolled power (R43), ???
// for Call to Chaos, a Vanilla unit's note and the keywords it kept. Each must fit its boxes as
// B15's catalog faces do, and a fused card's lines must really break.
describe("faces in play fit their boxes (SPEC §10.10)", () => {
  function catalogDef(id: string): CardDef {
    const found = CATALOG[id];
    if (found === undefined) throw new Error(`no ${id} in the catalog`);
    return found;
  }

  type Entry = { key: string; face: FaceModel };

  const fusedPair = fusedDef([catalogDef("core-011"), catalogDef("core-020")], 1);
  const crafted = fusedDef([catalogDef("core-002"), catalogDef("core-012"), catalogDef("core-053")], 2);
  const heroic = catalogDef("core-098");
  // Worked out through the face model, so only once the module is loaded (support/component.tsx).
  let ENTRIES: readonly Entry[] = [];
  before(() => {
    ENTRIES = [
      { key: "fused-base", face: faceModel({ defId: fusedPair.id, def: fusedPair, radiant: false, inPlay: {} }) },
      { key: "fused-radiant", face: faceModel({ defId: fusedPair.id, def: fusedPair, radiant: true, inPlay: {} }) },
      { key: "crafted", face: faceModel({ defId: crafted.id, def: crafted, radiant: false, liveCost: 0, inPlay: {} }) },
      ...Object.keys(POWER_WORDS).flatMap((name) =>
        [false, true].map((radiant) => ({
          key: `power-${name}-${String(radiant)}`,
          face: faceModel({ defId: heroic.id, def: heroic, radiant, liveCost: 0, inPlay: { power: { name } } }),
        })),
      ),
      { key: "chaos", face: faceModel({ defId: "core-095", def: catalogDef("core-095"), radiant: true, inPlay: {} }) },
      {
        key: "vanilla",
        face: faceModel({
          defId: "core-056",
          def: catalogDef("core-056"),
          radiant: false,
          live: { attack: 3, health: 2, maxHealth: 2, keywords: [{ kind: "Poisonous" }, { kind: "Taunt" }, { kind: "Armor", n: 1 }] },
          inPlay: { vanilla: true },
        }),
      },
    ];
  });

  function InPlayGrid({ width }: { width: number }) {
    return (
      <div style={{ display: "flex", flexWrap: "wrap", alignItems: "flex-start", gap: 8, padding: 8 }}>
        {ENTRIES.map((entry) => (
          <div key={entry.key} data-fit-box={entry.key} style={{ width, height: heightFor(width), flex: "none" }}>
            <CardFace face={entry.face} layout="full" />
          </div>
        ))}
      </div>
    );
  }

  for (const box of FIT_BOXES) {
    it(`every face in play keeps its name and text inside their boxes at ${box.width}px`, () => {
      // R3343001: Heroic Power is a Mythic, whose Default prints Full art, no words, while the Full-art cards setting
      // is on; its rolled power's text is what is measured, so with the setting off. The other faces print the same either way.
      writeCardSettings({ ...CARD_SETTINGS_DEFAULTS, fullArt: false });
      cy.mount(<InPlayGrid width={box.width} />);
      cy.get("[data-fit-box] > .cf").should("have.length", ENTRIES.length);
      cy.document({ log: false, timeout: SETTLE_TIMEOUT_MS }).should((doc) => {
        const problems: string[] = [];
        for (const entry of ENTRIES) {
          const cf = doc.querySelector<HTMLElement>(`[data-fit-box="${entry.key}"] > .cf`);
          if (cf === null) {
            problems.push(`${entry.key}: no face`);
            continue;
          }
          for (const selector of [".card-name", ".card-text"]) {
            const el = cf.querySelector<HTMLElement>(selector);
            if (el === null) {
              problems.push(`${entry.key}: no ${selector}`);
              continue;
            }
            if (el.clientWidth === 0 || el.clientHeight === 0) problems.push(`${entry.key}: ${selector} has no box`);
            if (selector === ".card-text" && el.getAttribute("data-clamped") === "true") {
              const px = parseFloat(getComputedStyle(el).fontSize);
              if (px < FIT_FLOOR_PX - 0.05) problems.push(`${entry.key}: clamped text at ${px.toFixed(2)}px`);
              continue;
            }
            if (el.scrollHeight > el.clientHeight + 1) problems.push(`${entry.key}: ${selector} overflows its height`);
            if (el.scrollWidth > el.clientWidth + 1) problems.push(`${entry.key}: ${selector} overflows its width`);
          }
          if (cf.querySelector(".card-name")?.textContent !== entry.face.name) problems.push(`${entry.key}: wrong name`);
        }
        expect(problems, `faces in play at ${box.width}px`).to.deep.equal([]);
      });
    });
  }

  it("a fused card's text breaks a line per ingredient", () => {
    cy.mount(<InPlayGrid width={270} />);
    // R102: a line per ingredient. `crafted`'s three ingredients each print a rules line; the pair's two
    // keyword-only lines (core-011 and core-020, both "Rush, First Strike") have printed as one line since
    // R3941002 (`merged_keyword_lines`), so the pair no longer shows the break.
    cy.get('[data-fit-box="crafted"] .cf-text-base').should(($text) => {
      const el = $text[0];
      expect(el, "the fused rules text").to.not.eq(undefined);
      if (el === undefined) return;
      const style = getComputedStyle(el);
      expect(style.whiteSpace).to.eq("pre-line");
      // Three ingredients, two lines at least: the box is taller than one line of its own text.
      expect(el.getBoundingClientRect().height).to.be.greaterThan(parseFloat(style.lineHeight) * 1.5);
    });
  });

  for (const viewport of VIEWPORTS) {
    const where = `${viewport.label} ${viewport.width}x${viewport.height}`;
    it(`R247 #82's Discover draws three numbers inside their options, with no face, at ${where}`, () => {
      cy.viewport(viewport.width, viewport.height);
      const view = baseView({
        you: emptySide("p1", { hand: [card({ instanceId: "h1", defId: "core-002" })] }),
        opponent: emptySide("p2", { hand: { count: 3 } }),
        pending: pendingFor(
          "discover",
          ["7", "42", "100"].map((n) => ({ key: `mode:${n}`, label: n })),
          { prompt: "KY's Trial: Discover a number" },
        ),
      });
      cy.mount(
        <CatalogContext.Provider value={lookupFromDefs(CATALOG)}>
          <div className="app-shell app-shell--wide">
            <Game view={view} legal={[]} onAction={() => undefined} />
          </div>
        </CatalogContext.Provider>,
      );
      cy.document({ log: false }).should((doc) => {
        const options = [...doc.querySelectorAll<HTMLElement>("[data-number]")];
        expect(options.map((option) => option.getAttribute("data-number"))).to.deep.equal(["7", "42", "100"]);
        for (const option of options) {
          expect(option.querySelector(".cf"), "no face").to.eq(null);
          const value = option.querySelector<HTMLElement>(".prompt-number-value");
          expect(value, "a number").to.not.eq(null);
          if (value === null) continue;
          const box = option.getBoundingClientRect();
          const drawn = value.getBoundingClientRect();
          expect(drawn.width, "the number has a box").to.be.greaterThan(0);
          expect(drawn.left).to.be.at.least(box.left - 0.5);
          expect(drawn.right).to.be.at.most(box.right + 0.5);
          expect(parseFloat(getComputedStyle(value).fontSize), "legible").to.be.at.least(18);
        }
      });
    });
  }
});
