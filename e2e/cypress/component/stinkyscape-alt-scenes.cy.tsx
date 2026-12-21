// R3394000: every card of #3394's table, Stinkyscape's cards 1 to 90 offered Alt art and the Dormant Starship, its
// normal face beside its Alt art face, base and Radiant, in a real browser, a page of eight cards at a time. Each Alt
// art window paints its alt recipe's picture (apps/web/src/cards/art/stinkyscapeAltRecipes1.ts to
// stinkyscapeAltRecipes3.ts) and changes at least ALT_PICTURE_CHANGE_MIN of the normal window's sampled points,
// measured on card-versions.cy.tsx's grid with its threshold for a point that differs, and the screenshots are what
// the pass was tuned against by eye. apps/web's vitest suite proves each recipe's structure, every Alt art level and
// the Radiant marks (cards/art/stinkyscapeAltScenes.test.tsx). stinkyscape91-alt-scenes.cy.tsx is Stinkyscape's later
// cards' (R3406000).
//
// Each face is the viewer's own copy (`worn`, below an `OwnCopy`) shown in a look by `FullArtShown`, as card-versions.cy.tsx
// shows them: the normal frame itself (`FullArtAllowed` false, so a Legendary's or a Mythic's default look does not stand
// in for it) and Alt art's first level.
//
//   E2E_COMPONENT_PORT=5281 pnpm --dir e2e test:component --spec cypress/component/stinkyscape-alt-scenes.cy.tsx

import { ALT_PICTURE_CHANGE_MIN, STINKYSCAPE_ALT_RECIPES } from "../../../apps/web/src/cards/art/sceneRecipes.ts";
import { CARD_SETTINGS_DEFAULTS, writeCardSettings } from "../../../apps/web/src/cards/settings.ts";
import { differingShare, screenshot, windowOffsets } from "../../support/pixels.ts";
import { Faces, windowOf } from "../../support/artPages.tsx";

/** Every card of #3394's table, in id order. */
const IDS: readonly string[] = Object.keys(STINKYSCAPE_ALT_RECIPES).sort();
/** The cards a page shows: each four faces, all inside the viewport. */
const CARDS_PER_PAGE = 8;
const PAGES: readonly (readonly string[])[] = Array.from({ length: Math.ceil(IDS.length / CARDS_PER_PAGE) }, (_, n) => IDS.slice(n * CARDS_PER_PAGE, (n + 1) * CARDS_PER_PAGE));
/** The screen, and a face small enough that a page's 32 faces fit inside it: four rows of ten. */
const VIEWPORT = { width: 1280, height: 720 } as const;
/** Enough room for the faces to mount and the art to draw. */
const SETTLE_TIMEOUT_MS = 20_000;

describe("R3394000 every Alt art of Stinkyscape's cards 1 to 90 and the Dormant Starship restaged", () => {
  beforeEach(() => {
    cy.viewport(VIEWPORT.width, VIEWPORT.height);
    // Animated foil off holds every picture still, so one screenshot compares the pictures alone.
    writeCardSettings({ ...CARD_SETTINGS_DEFAULTS, animatedFoil: false });
  });

  after(() => {
    writeCardSettings({ ...CARD_SETTINGS_DEFAULTS });
  });

  it("R3394000 the pass restages the 48 cards of #3394's table, eight a page", () => {
    expect(IDS).to.have.length(48);
    expect(PAGES).to.have.length(6);
  });

  PAGES.forEach((page, n) => {
    it(`R3394000 page ${n + 1}: each Alt art window changes at least ALT_PICTURE_CHANGE_MIN of its normal window, base and Radiant`, () => {
      cy.mount(<Faces ids={page} />);
      cy.get("[data-face] .cf-art-frame > .cf-art", { timeout: SETTLE_TIMEOUT_MS }).should("have.length", page.length * 4);
      cy.get("[data-face] .cf-art[data-art-pending]", { timeout: SETTLE_TIMEOUT_MS }).should("not.exist");
      cy.get('[data-face] .cf-art-frame > .cf-art[data-art-picture="alt"]').should("have.length", page.length * 2);
      cy.document().its("fonts.status").should("eq", "loaded");
      const taken: { windows?: Map<string, { normal: DOMRect; alt: DOMRect }> } = {};
      cy.document().then((doc) => {
        const windows = new Map<string, { normal: DOMRect; alt: DOMRect }>();
        for (const id of page) {
          for (const radiant of [false, true]) windows.set(`${id} ${radiant ? "Radiant" : "base"}`, { normal: windowOf(doc, id, "normal", radiant), alt: windowOf(doc, id, "alt", radiant) });
        }
        taken.windows = windows;
      });
      screenshot(`stinkyscape-alt-scenes-${n + 1}`).then((shot) => {
        const shares: Record<string, number> = {};
        for (const [where, { normal, alt }] of taken.windows ?? new Map<string, { normal: DOMRect; alt: DOMRect }>()) {
          // Every window sampled lies inside what the screenshot captured, and the two match.
          for (const box of [normal, alt]) expect(Math.ceil(box.bottom * shot.scale), `${where}: inside the shot`).to.be.at.most(shot.height);
          expect(Math.round(normal.width), `${where}: the windows match`).to.eq(Math.round(alt.width));
          const offsets = windowOffsets(normal);
          expect(offsets.length, `${where}: sampled points`).to.be.greaterThan(20);
          const share = differingShare(shot, normal, alt, offsets);
          shares[where] = Math.round(share * 100) / 100;
          expect(share, `${where}: the Alt art window differs`).to.be.at.least(ALT_PICTURE_CHANGE_MIN);
        }
        expect(Object.keys(shares).length, "every card and face sampled").to.eq(page.length * 2);
        cy.task("layout:report", { spec: `stinkyscape-alt-scenes-${n + 1}`, shares });
      });
    });
  });
});
