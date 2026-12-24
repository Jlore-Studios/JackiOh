// R3401000: every Meditative entry, tokens included, drawn from its scene recipe (apps/web/src/cards/art/
// meditativeRecipes1.ts to meditativeRecipes5.ts), base and Radiant, in a real browser, at desktop size and at
// 390x844. Every Epic, Legendary and Mythic entry is shown at hand size, the rest as a contact sheet at a smaller
// size, a page at a time, each page fitting the viewport. apps/web's vitest suite proves each scene's shapes,
// floors, geometry and colours (cards/art/meditativeScenes.test.ts, artRichness.test.ts); here every picture
// paints, each Radiant face's picture differs from its base face's pixel by pixel, and the pictures `--expose
// shots=1` takes are what the pass was tuned against by eye.
//
//   E2E_COMPONENT_PORT=5281 pnpm --dir e2e test:component --spec cypress/component/meditative-scenes.cy.tsx

import { CATALOG } from "@jackioh/cards";
import type { CardDef } from "@jackioh/shared";
import { CARD_SETTINGS_DEFAULTS, writeCardSettings } from "../../../apps/web/src/cards/settings.ts";
import { evidenceShot } from "../../support/evidence.ts";
import { MIN_CHANGED_SHARE, changedShare, pixelsOf } from "../../support/pixels.ts";
import { Page, pagesOf, pictureOf } from "../../support/artPages.tsx";
import type { Box, Screen } from "../../support/artPages.tsx";

/** Every Meditative entry, in id order. */
const ENTRIES: readonly CardDef[] = Object.values(CATALOG)
  .filter((card) => card.set === "Meditative")
  .sort((a, b) => (a.id < b.id ? -1 : 1));
/** The Epic, Legendary and Mythic entries, each shown at hand size. */
const DEEP: readonly string[] = ENTRIES.filter((card) => ["Epic", "Legendary", "Mythic"].includes(card.rarity)).map((card) => card.id);
/** Every other entry, shown on the contact sheet. */
const REST: readonly string[] = ENTRIES.filter((card) => !DEEP.includes(card.id)).map((card) => card.id);

const DESKTOP: Screen = { label: "desktop", width: 1280, height: 720, hand: { width: 150, height: 210 }, sheet: { width: 75, height: 105 } };
const PHONE: Screen = { label: "phone", width: 390, height: 844, hand: { width: 110, height: 154 }, sheet: { width: 60, height: 84 } };

/** How long the faces may take to settle before their art must be painted. */
const SETTLE_TIMEOUT_MS = 20_000;

/** Mounts each page of `ids` at `box`, checks every face paints and every Radiant picture differs, and screenshots it. */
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
        for (const { id, share } of shares) expect(share, `${id}'s Radiant picture differs from its base one`).to.be.at.least(MIN_CHANGED_SHARE);
      });
    evidenceShot(`meditative-scenes-${screen.label}-${kind}-${n + 1}`, { capture: "viewport", overwrite: true });
  });
}

describe("R3401000 every Meditative entry drawn as a scene", () => {
  beforeEach(() => {
    writeCardSettings({ ...CARD_SETTINGS_DEFAULTS, animatedFoil: false });
  });

  after(() => {
    writeCardSettings({ ...CARD_SETTINGS_DEFAULTS });
  });

  it("R3401000 the set holds its 133 entries, 44 of them Epic or rarer", () => {
    // 132 until #8190 added the hidden Cosmic Jade token (R8190008), which is no Epic: its rarity is Token.
    expect(ENTRIES).to.have.length(133);
    expect(DEEP).to.have.length(44);
    expect(REST).to.have.length(89);
  });

  for (const screen of [DESKTOP, PHONE]) {
    it(`R3401000 every Epic, Legendary and Mythic Meditative entry at hand size, base and Radiant, on the ${screen.label} screen`, () => {
      showPages(screen, DEEP, screen.hand, "deep");
    });

    it(`R3401000 a contact sheet of every other Meditative entry, base and Radiant, on the ${screen.label} screen`, () => {
      showPages(screen, REST, screen.sheet, "sheet");
    });
  }
});
