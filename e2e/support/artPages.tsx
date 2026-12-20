// The pages of card faces the art specs mount and measure: the Alt art restaging's (`*-alt-scenes.cy.tsx`, a page of
// eight cards, each in its normal look beside its Alt art look, base and Radiant) and the scene passes' (`*-scenes.cy.tsx`,
// each card's base face beside its Radiant one). Each was kept once per spec that mounted it and is kept here instead (#8493).

import { CATALOG } from "@jackioh/cards";
import { CardFace, FACE_ASPECT, faceModel } from "../../apps/web/src/cards/index.ts";
import { resetCosmeticsForTests } from "../../apps/web/src/cards/cosmetics.ts";
import { FULL_ARTS_OF_CARD, FullArtAllowed, FullArtShown, OwnCopy, fullArtPickOf, fullArtSource, type FullArtTier } from "../../apps/web/src/cards/fullArt.ts";
import { CARD_SETTINGS_DEFAULTS, writeCardSettings } from "../../apps/web/src/cards/settings.ts";
import { __resetSettingsForTests } from "../../apps/web/src/settings/index.ts";
import { VERSION_ALT_ART_ID } from "../../apps/web/src/cards/versions.ts";
import { MIN_CHANGED_SHARE, changedShare, pixelsOf } from "./pixels.ts";

type CardDef = (typeof CATALOG)[string];
/** A face's size, 5:7. */
export type Box = { readonly width: number; readonly height: number };
/** A screen size, its hand-sized face and its contact sheet's face, each 5:7. */
export type Screen = { readonly label: string; readonly width: number; readonly height: number; readonly hand: Box; readonly sheet: Box };

/** The face a page of Alt art restagings shows each card at: small enough that a page's 32 faces fit a 1280x720 screen, four rows of ten. */
export const FACE_WIDTH = 110;
/** The space round a page and between its faces. */
export const GAP_PX = 8;

/** The two looks each card shows: the normal frame itself, and Alt art's first level. */
export const LOOKS = [
  { name: "normal", pick: false, plain: true },
  { name: "alt", pick: VERSION_ALT_ART_ID, plain: false },
] as const;

export function heightFor(width: number): number {
  return Math.round(width / FACE_ASPECT);
}

/** Each of `ids` in each of LOOKS, base and Radiant, as the viewer's own copy, `data-face`d `<id>-<look>-<base|radiant>`. */
export function Faces({ ids }: { ids: readonly string[] }) {
  return (
    <OwnCopy own>
      <div style={{ display: "flex", flexWrap: "wrap", gap: GAP_PX, padding: GAP_PX, background: "#1b1f2b" }}>
        {ids.flatMap((id) =>
          LOOKS.flatMap((look) =>
            [false, true].map((radiant) => (
              <div key={`${id}-${look.name}-${String(radiant)}`} data-face={`${id}-${look.name}-${radiant ? "radiant" : "base"}`} style={{ width: FACE_WIDTH, height: heightFor(FACE_WIDTH), flex: "none" }}>
                <FullArtAllowed allowed={!look.plain}>
                  <FullArtShown defId={id} pick={look.pick} augments={[]}>
                    <CardFace face={faceModel({ defId: id, def: CATALOG[id] as CardDef, radiant })} layout="full" worn />
                  </FullArtShown>
                </FullArtAllowed>
              </div>
            )),
          ),
        )}
      </div>
    </OwnCopy>
  );
}

/** The art window of the face showing `id` in `look`, on its Radiant face or its base one. */
export function windowOf(doc: Document, id: string, look: string, radiant: boolean): DOMRect {
  const art = doc.querySelector<HTMLElement>(`[data-face="${id}-${look}-${radiant ? "radiant" : "base"}"] .cf-art-frame > .cf-art`);
  if (art === null) throw new Error(`no art window for ${id} ${look}`);
  return art.getBoundingClientRect();
}

/** The ids of each page: as many base and Radiant pairs as fit the screen at `box`. */
export function pagesOf(ids: readonly string[], screen: Screen, box: Box): string[][] {
  const pairsPerRow = Math.max(1, Math.floor((screen.width - GAP_PX) / (2 * (box.width + GAP_PX))));
  const rows = Math.max(1, Math.floor((screen.height - GAP_PX) / (box.height + GAP_PX)));
  const perPage = pairsPerRow * rows;
  const pages: string[][] = [];
  for (let at = 0; at < ids.length; at += perPage) pages.push(ids.slice(at, at + perPage));
  return pages;
}

/** One page: each id's base face beside its Radiant face. */
export function Page({ ids, box }: { ids: readonly string[]; box: Box }) {
  return (
    <div style={{ display: "flex", flexWrap: "wrap", gap: GAP_PX, padding: GAP_PX / 2, background: "#1b1f2b" }}>
      {ids.flatMap((id) =>
        [false, true].map((radiant) => {
          const name = `${id}-${radiant ? "radiant" : "base"}`;
          return (
            <div key={name} data-face={name} style={{ ...box, flex: "none", position: "relative" }}>
              <CardFace face={faceModel({ defId: id, def: CATALOG[id], radiant })} layout="full" />
            </div>
          );
        }),
      )}
    </div>
  );
}

/** The painted art URI of the face with this name, or "" when it has none yet: its window's, not one of the depth planes #3383 stacks over an Epic and up. */
export function pictureOf(doc: Document, name: string): string {
  const art = doc.querySelector(`[data-face="${name}"] .cf-art-frame > .cf-art`);
  if (art === null || !(art instanceof HTMLElement)) return "";
  return /^url\("(data:image\/svg\+xml,[^"]*)"\)$/.exec(getComputedStyle(art).backgroundImage)?.[1] ?? "";
}

// The Core and Classic scene passes (`core-scenes.cy.tsx`, `classic-scenes.cy.tsx`): each page fits a viewport, and its
// faces settle and paint before they are measured.

/** The two viewports a player holds the game at, and the width a hand card is drawn at in each (card-depth.cy.tsx's). */
export const VIEWPORTS = [
  { label: "desktop", width: 1280, height: 720, face: 220 },
  { label: "phone", width: 390, height: 844, face: 150 },
] as const;

export type Viewport = (typeof VIEWPORTS)[number];

/** How long the faces may take to settle before their art must be painted. */
export const SETTLE_TIMEOUT_MS = 30_000;

export const FACES = ["base", "radiant"] as const;

export function nameOf(id: string, radiant: boolean): string {
  return `${id}-${radiant ? "radiant" : "base"}`;
}

/** The ids of each page: as many base and Radiant pairs as fit the viewport, each face `width` by `height`. */
export function viewportPagesOf(ids: readonly string[], viewport: Viewport, width: number, height: number): string[][] {
  const pairsPerRow = Math.max(1, Math.floor((viewport.width - GAP_PX) / (2 * (width + GAP_PX))));
  const rows = Math.max(1, Math.floor((viewport.height - GAP_PX) / (height + GAP_PX)));
  const perPage = pairsPerRow * rows;
  const pages: string[][] = [];
  for (let at = 0; at < ids.length; at += perPage) pages.push(ids.slice(at, at + perPage));
  return pages;
}

/** A page of Epic, Legendary and Mythic scenes at hand size, each card's base face beside its Radiant one. */
export function Hand({ ids, width }: { ids: readonly string[]; width: number }) {
  return (
    <div style={{ display: "flex", flexWrap: "wrap", gap: GAP_PX, padding: GAP_PX / 2, background: "#1b1f2b" }}>
      {ids.flatMap((id) =>
        [false, true].map((radiant) => (
          <div key={nameOf(id, radiant)} data-face={nameOf(id, radiant)} style={{ width, height: Math.round(width / FACE_ASPECT), flex: "none", position: "relative" }}>
            <CardFace face={faceModel({ defId: id, def: CATALOG[id], radiant })} layout="full" />
          </div>
        )),
      )}
    </div>
  );
}

/** The painted art URI of the face with this name, or "" when it has none yet. */
export function faceArtOf(doc: Document, name: string): string {
  const art = doc.querySelector(`[data-face="${name}"] .cf-art`);
  if (art === null || !(art instanceof HTMLElement)) return "";
  return /^url\("(data:image\/svg\+xml,[^"]*)"\)$/.exec(getComputedStyle(art).backgroundImage)?.[1] ?? "";
}

/** Waits for every face of `ids` to have a window that paints inside the viewport, each Radiant picture another than its base one. */
export function settle(ids: readonly string[], where: string, viewport: Viewport): void {
  cy.get("[data-face] .cf-art", { timeout: SETTLE_TIMEOUT_MS }).should("have.length", ids.length * FACES.length);
  cy.get("[data-face] .cf-art[data-art-pending]", { timeout: SETTLE_TIMEOUT_MS }).should("not.exist");
  cy.document().its("fonts.status").should("eq", "loaded");
  cy.document().should((doc) => {
    for (const id of ids) {
      for (const face of FACES) {
        const name = `${id}-${face}`;
        const box = doc.querySelector(`[data-face="${name}"] .cf-art`)?.getBoundingClientRect();
        expect(box?.width ?? 0, `${name} at ${where} has a window`).to.be.greaterThan(0);
        expect(box?.bottom ?? Infinity, `${name} at ${where} fits the ${viewport.label} screen`).to.be.at.most(viewport.height);
        expect(faceArtOf(doc, name), `${name} at ${where} paints`).not.to.equal("");
      }
      expect(faceArtOf(doc, nameOf(id, true)), `${id}'s two faces at ${where}`).not.to.equal(faceArtOf(doc, nameOf(id, false)));
    }
  });
}

/** Each of `ids`' Radiant pictures differs from its base one pixel by pixel. */
export function radiantDiffers(ids: readonly string[]): void {
  cy.document()
    .then((doc) =>
      Promise.all(
        ids.map((id) => Promise.all([pixelsOf(faceArtOf(doc, nameOf(id, false))), pixelsOf(faceArtOf(doc, nameOf(id, true)))]).then(([a, b]) => ({ id, share: changedShare(a, b) }))),
      ),
    )
    .then((shares) => {
      for (const { id, share } of shares) expect(share, `${id}'s Radiant picture differs from its base one`).to.be.at.least(MIN_CHANGED_SHARE);
    });
}

// What the specs that restage a card's looks share: the card, the pick of a full art, and a clean slate.

export function defOf(id: string): CardDef {
  const def = CATALOG[id];
  if (def === undefined) throw new Error(`no ${id}`);
  return def;
}

/** The pick that shows `tier` of the full art the card `id` prints (its parent's, for a token). */
export function pickFor(id: string, tier: FullArtTier): boolean | string {
  const source = fullArtSource(id);
  const fullArt = FULL_ARTS_OF_CARD.get(source)?.get(tier);
  if (fullArt === undefined) throw new Error(`no ${tier} full art for ${source}`);
  return fullArtPickOf(source, fullArt);
}

/** Puts the settings and the cosmetics back to their defaults. */
export function reset(): void {
  __resetSettingsForTests();
  resetCosmeticsForTests();
  writeCardSettings({ ...CARD_SETTINGS_DEFAULTS });
}
