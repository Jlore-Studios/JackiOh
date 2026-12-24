// R3393000, R3393001: every Meditative+ and Training Grounds entry, tokens and Legacy cards included, drawn from its
// scene recipe (apps/web/src/cards/art/sceneRecipesMeditativePlus.ts and …2.ts, sceneRecipesTrainingGrounds.ts and
// …2.ts, sceneRecipesLegacy.ts), base and Radiant, in a real browser, at desktop size and at 390x844. Every Epic, Legendary
// and Mythic entry is shown at hand size, the rest as a contact sheet at a smaller size, a page at a time, each page
// fitting the viewport. apps/web's vitest suite proves each scene's shapes, floors, geometry and colours
// (cards/art/setScenes.test.ts, artRichness.test.ts); here every picture paints, each Radiant face's picture differs
// from its base face's pixel by pixel, and the pictures `--expose shots=1` takes are what the pass was tuned
// against by eye.
//
//   E2E_COMPONENT_PORT=5281 pnpm --dir e2e test:component --spec cypress/component/set-scenes.cy.tsx

import type { CardDef } from "@jackioh/shared";
import { CARD_SETTINGS_DEFAULTS, writeCardSettings } from "../../../apps/web/src/cards/settings.ts";
import { SCENE_PASS, SCENE_PASS_DEEP_RARITIES, SCENE_PASS_DEEP_SIZE, SCENE_PASS_SIZE } from "../../../apps/web/src/test/scenePass.ts";
import { evidenceShot } from "../../support/evidence.ts";
import { MIN_CHANGED_SHARE, changedShare, pixelsOf } from "../../support/pixels.ts";
import { Page, pagesOf, pictureOf } from "../../support/artPages.tsx";
import type { Box, Screen } from "../../support/artPages.tsx";

/** Every Meditative+ and Training Grounds entry, in id order: the pass setScenes.test.ts holds to the catalog (#6208). */
const ENTRIES: readonly CardDef[] = SCENE_PASS;
/** The Epic, Legendary and Mythic entries, each shown at hand size. */
const DEEP: readonly string[] = ENTRIES.filter((card) => SCENE_PASS_DEEP_RARITIES.includes(card.rarity)).map((card) => card.id);
/** Every other entry, shown on the contact sheet. */
const REST: readonly string[] = ENTRIES.filter((card) => !DEEP.includes(card.id)).map((card) => card.id);

const DESKTOP: Screen = { label: "desktop", width: 1280, height: 720, hand: { width: 150, height: 210 }, sheet: { width: 75, height: 105 } };
const PHONE: Screen = { label: "phone", width: 390, height: 844, hand: { width: 110, height: 154 }, sheet: { width: 60, height: 84 } };

/** How long the faces may take to settle before their art must be painted. */
const SETTLE_TIMEOUT_MS = 20_000;

/** Mounts each page of `ids` at `box`, checks every face paints and every Radiant picture differs, and pictures it when asked. */
function showPages(screen: Screen, ids: readonly string[], box: Box, kind: "deep" | "sheet"): void {
  cy.viewport(screen.width, screen.height);
  pagesOf(ids, screen, box).forEach((page, n) => {
    cy.mount(<Page ids={page} box={box} />);
    cy.get("[data-face] .cf-art-frame > .cf-art", { timeout: SETTLE_TIMEOUT_MS }).should("have.length", page.length * 2);
    cy.get("[data-face] .cf-art[data-art-pending]", { timeout: SETTLE_TIMEOUT_MS }).should("not.exist");
    cy.document().its("fonts.status").should("eq", "loaded");
    cy.document().should((doc) => {
      for (const id of page) {
        for (const face of ["base", "radiant"]) {
          const name = `${id}-${face}`;
          const shown = doc.querySelector(`[data-face="${name}"] .cf-art-frame > .cf-art`)?.getBoundingClientRect();
          expect(shown?.width ?? 0, `${name} has a window`).to.be.greaterThan(0);
          expect(shown?.bottom ?? Infinity, `${name} fits the ${screen.label} screen`).to.be.at.most(screen.height);
          expect(pictureOf(doc, name), `${name} paints`).not.to.equal("");
        }
        expect(pictureOf(doc, `${id}-radiant`), `${id}'s two faces`).not.to.equal(pictureOf(doc, `${id}-base`));
      }
    });
    cy.document()
      .then((doc) =>
        Promise.all(
          page.map((id) => Promise.all([pixelsOf(pictureOf(doc, `${id}-base`)), pixelsOf(pictureOf(doc, `${id}-radiant`))]).then(([a, b]) => ({ id, share: changedShare(a, b) }))),
        ),
      )
      .then((shares) => {
        // Every face of the page that differs too little, named at once.
        const flat = shares.filter(({ share }) => share < MIN_CHANGED_SHARE).map(({ id, share }) => `${id}: ${share.toFixed(3)}`);
        expect(flat, "the Radiant pictures that differ from their base ones by less than MIN_CHANGED_SHARE").to.deep.equal([]);
      });
    evidenceShot(`set-scenes-${screen.label}-${kind}-${n + 1}`, { capture: "viewport", overwrite: true });
  });
}

describe("R3393000 every Meditative+ and Training Grounds entry drawn as a scene", () => {
  beforeEach(() => {
    writeCardSettings({ ...CARD_SETTINGS_DEFAULTS, animatedFoil: false });
  });

  after(() => {
    writeCardSettings({ ...CARD_SETTINGS_DEFAULTS });
  });

  it("R3393000 R3393001 the two sets hold the pass's SCENE_PASS_SIZE entries, SCENE_PASS_DEEP_SIZE of them Epic or rarer", () => {
    expect(ENTRIES).to.have.length(SCENE_PASS_SIZE);
    expect(DEEP).to.have.length(SCENE_PASS_DEEP_SIZE);
    expect(REST).to.have.length(SCENE_PASS_SIZE - SCENE_PASS_DEEP_SIZE);
  });

  for (const screen of [DESKTOP, PHONE]) {
    it(`R3393000 every Epic, Legendary and Mythic entry at hand size, base and Radiant, on the ${screen.label} screen`, () => {
      showPages(screen, DEEP, screen.hand, "deep");
    });

    it(`R3393000 a contact sheet of every other entry, base and Radiant, on the ${screen.label} screen`, () => {
      showPages(screen, REST, screen.sheet, "sheet");
    });
  }
});
