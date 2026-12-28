// The card faces' daily sweep body, once for the card-faces thirds (#9918, split from card-faces.cy.tsx): every
// catalog face, base and radiant, measured in Chrome at 270 px and 170 px wide. Each part spec holds the B15 and
// R1017002 describes over its third of the sorted catalog ids (support/sweepParts.ts) and calls back here.
// Each measurement sits in `.should()`, so it retries while `useFitText` settles, and carries a control, since a
// collapsed box also "fits". Client code comes through apps/web/src/cards' barrel, cards/index.ts.

import { CATALOG } from "@jackioh/cards";
import { CardFace, LONG_FACES, faceModel, faceText } from "../../apps/web/src/cards/index.ts";
import { FIT_FLOOR_PX } from "../../apps/web/src/cards/constants.ts";
import { fullArtSource, showsFullArt } from "../../apps/web/src/cards/fullArt.ts";
import { CARD_SETTINGS_DEFAULTS, readCardSettings, writeCardSettings } from "../../apps/web/src/cards/settings.ts";
import { defaultLookOf, isFullBleed } from "../../apps/web/src/cards/versions.ts";
import { heightFor } from "./artPages.tsx";
import { FIT_SETTLE_TIMEOUT_MS, type FitBox } from "./layout.ts";

export type CardDef = (typeof CATALOG)[string];

/**
 * #5491: faces per mount. The whole catalog in one document ran past the shard's 40-minute timeout; 150 at a time
 * runs all eight B15 checks in about 12 minutes.
 */
export const FACES_PER_MOUNT = 150;

/** `items` in runs of `size`, the last one shorter. */
export function chunksOf<T>(items: readonly T[], size: number): T[][] {
  const runs: T[][] = [];
  for (let at = 0; at < items.length; at += size) runs.push(items.slice(at, at + size));
  return runs;
}

/**
 * R3343001: whether `def`'s Default prints Full art, a Mythic's (a token's by its printed rarity, a listed token's its
 * parent's, R2655002), which the Full-art cards setting decides on it.
 */
export function defaultsToFullArt(def: CardDef): boolean {
  return isFullBleed(defaultLookOf(fullArtSource(def.id)));
}

/**
 * The Full-art cards setting a catalog check runs under (R3343001): on, the default, over every face it measures; off,
 * over the faces whose look it changes, every Mythic's, which then prints its normal face with its words.
 */
export const FULL_ART_SETTINGS = [
  { fullArt: true, label: "", measures: (_def: CardDef): boolean => true },
  { fullArt: false, label: " with Full-art cards off, every Mythic's normal face", measures: defaultsToFullArt },
] as const;

/** Each part starts its checks at the default settings; one that needs Full-art cards off says so. */
export function resetFaceSettings(): void {
  writeCardSettings({ ...CARD_SETTINGS_DEFAULTS });
}

/* B15 */

/**
 * R1017000: only a face that prints less than its whole text (a short form, or its text clamped, the face model's `short` and `clamp`)
 * may clamp, at 170 px. #98 Heroic Power's face prints the header over its thirteen powers: no clamp (#1017).
 */
export function clampAllowedFor(def: CardDef, box: FitBox, radiant: boolean): boolean {
  return box.clampAllowed && faceText(faceModel({ defId: def.id, def, radiant })).less;
}

export const FACES = [
  { label: "base", radiant: false },
  { label: "radiant", radiant: true },
] as const;

/** What the face prints: its whole text, a radiant face's included (R277). */
export function printedLength(def: CardDef, radiant: boolean): number {
  return faceModel({ defId: def.id, def, radiant }).text.full.length;
}

export function FaceGrid({ defs, width, radiant }: { defs: readonly CardDef[]; width: number; radiant: boolean }) {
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
export function fitProblems(doc: Document, def: CardDef, box: FitBox, radiant: boolean): string[] {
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

/** One run of FACES_PER_MOUNT faces at a time, each mount replacing the last (#5491). */
export function measureRuns(defs: readonly CardDef[], box: FitBox, radiant: boolean, label: string): void {
  for (const run of chunksOf(defs, FACES_PER_MOUNT)) {
    cy.mount(<FaceGrid defs={run} width={box.width} radiant={radiant} />);
    cy.get("[data-fit-box] > .cf").should("have.length", run.length);
    cy.document({ log: false, timeout: FIT_SETTLE_TIMEOUT_MS }).should((doc) => {
      const problems = run.flatMap((def) => fitProblems(doc, def, box, radiant));
      expect(problems, label).to.deep.equal([]);
    });
  }
}


