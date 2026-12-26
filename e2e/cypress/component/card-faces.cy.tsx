// Polish 6, the pixel half of the card faces (B15 of https://github.com/Jlore-Studios/JackiOh/blob/6d2a8ce687c8b72771ce77d1dd2c4516ea3f955f/docs/polish/6-cards.md):
// jsdom has no layout, so CardFace.test.tsx checks the DOM and this spec measures, in Chrome, that names and
// rules boxes fit:
//   B15  every catalog card, base and radiant, as a CardFace 270 px and 170 px wide.
//   R1017002  every card the homescreen's hand can deal (`rotationPool`).
// R3343001: with the Full-art cards setting on, a Mythic's Default prints Full art, so B15 and R1017002 hold it to a
// full-art face's boxes then and measure its normal face with the setting off.
// These sweeps draw the whole catalog, too slow for a pull request's component budget; the board, prompt and in-play
// checks a pull request can run are card-faces-board.cy.tsx's (#9391).
// Each measurement sits in `.should()`, so it retries while `useFitText` settles, and carries a control, since a
// collapsed box also "fits". Client code comes through apps/web/src/cards' barrel, cards/index.ts.

import { CATALOG } from "@jackioh/cards";
import { CardFace, LONG_FACES, faceModel, faceText } from "../../../apps/web/src/cards/index.ts";
import { FIT_FLOOR_PX } from "../../../apps/web/src/cards/constants.ts";
import { fullArtSource, showsFullArt } from "../../../apps/web/src/cards/fullArt.ts";
import { CARD_SETTINGS_DEFAULTS, readCardSettings, writeCardSettings } from "../../../apps/web/src/cards/settings.ts";
import { defaultLookOf, isFullBleed } from "../../../apps/web/src/cards/versions.ts";
import { FAN_CARD_MAX_PX, rotationPool } from "../../../apps/web/src/routes/landingFan.ts";
import { heightFor } from "../../support/artPages.tsx";
import { FIT_BOXES, FIT_SETTLE_TIMEOUT_MS, type FitBox } from "../../support/layout.ts";

type CardDef = (typeof CATALOG)[string];

const DEFS: readonly CardDef[] = Object.values(CATALOG);

/**
 * #5491: faces per mount. The whole catalog in one document ran past the shard's 40-minute timeout; 150 at a time
 * runs all eight B15 checks in about 12 minutes.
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

  // R1017001: a hero portrait's card prints art and no words, so only its name must fit. R3343001: so does every
  // Mythic while the Full-art cards setting is on.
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
    // A clamped rules box is cut with an ellipsis by design (fit.ts); it must still stay inside the face and print
    // at the reading floor.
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
            cy.document({ log: false, timeout: FIT_SETTLE_TIMEOUT_MS }).should((doc) => {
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
          cy.document({ log: false, timeout: FIT_SETTLE_TIMEOUT_MS }).should((doc) => {
            const problems = run.flatMap((def) => fitProblems(doc, def, fanBox, face.radiant));
            expect(problems, `R1017002 ${face.label} fan faces at ${String(FAN_CARD_MAX_PX)}px${setting.label}`).to.deep.equal([]);
          });
        }
      });
    }
  }
});
