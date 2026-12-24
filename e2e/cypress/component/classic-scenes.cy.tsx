// R3352000: Classic's scenes (apps/web/src/cards/art/sceneRecipesClassic1.ts to sceneRecipesClassic3.ts) in a real
// browser, at a desktop size (1280x720) and a phone's (390x844). apps/web's vitest suite proves each scene's recipe,
// floor, ceiling, colours and geometry (cards/art/classicScenes.test.ts); here every Epic, Legendary and Mythic Classic
// scene is drawn at hand size and every other Classic scene on a contact sheet at board size, base and Radiant, each
// picture paints, each Radiant face's differs from its base face's, and the pictures `--expose shots=1` takes are
// what the scenes were tuned against by eye. The Glitch's window draws no picture (glitch.css), so its scene is
// drawn on the contact sheet as its picture alone. Each set of faces is shown a page at a time, each page fitting
// the viewport (as core-scenes.cy.tsx's are), and the faces draw flat (Reduce motion), as scene-proofs.cy.tsx's do.
// Run: E2E_COMPONENT_PORT=5291 pnpm --dir e2e test:component --spec cypress/component/classic-scenes.cy.tsx

import { CATALOG } from "@jackioh/cards";
import { GLITCH_DEF_ID } from "@jackioh/engine/config";
import { proceduralCardArtUri } from "../../../apps/web/src/patches/cardArt.ts";
import { CardFace, FACE_ASPECT, MinionFace, faceModel } from "../../../apps/web/src/cards/index.ts";
import { CARD_SETTINGS_DEFAULTS, writeCardSettings } from "../../../apps/web/src/cards/settings.ts";
import { __resetSettingsForTests, writeSettings } from "../../../apps/web/src/settings/index.ts";
import { unit } from "../../../apps/web/src/test/fixtures.ts";
import { evidenceShot } from "../../support/evidence.ts";
import { MIN_CHANGED_SHARE, changedShare, pixelsOf } from "../../support/pixels.ts";
import { GAP_PX } from "../../support/artPages.tsx";
import { Hand, VIEWPORTS, nameOf, radiantDiffers, settle, viewportPagesOf } from "../../support/artPages.tsx";

/** Corpse Plantation, #3331's proof card, whose scene scene-proofs.cy.tsx shows. */
const PROOF = "classic-074";
/** Every Classic face this pass draws a scene for: all but Corpse Plantation, and the Glitch apart (its window draws none). */
const CLASSIC = Object.values(CATALOG)
  .filter((card) => card.set === "Classic" && card.id !== PROOF && card.id !== GLITCH_DEF_ID)
  .map((card) => card.id);
/** The Classic scenes with a foreground, a middle and a background: every Epic, Legendary and Mythic. */
const DEEP = CLASSIC.filter((id) => ["Epic", "Legendary", "Mythic"].includes(CATALOG[id]?.rarity ?? ""));
/** Every other Classic scene. */
const REST = CLASSIC.filter((id) => !DEEP.includes(id));
/** The Glitch's picture on the contact sheet, at a board minion's width. */
const GLITCH_PX = 81;

/** A board minion's box (card-cosmetics.cy.tsx's). */
const MINION_BOX = { width: 81, height: 113 } as const;
/** A face-up backrow card's box on the board. */
const BACKROW_BOX = { width: 71, height: 100 } as const;

/** A page of the other Classic scenes at board size, as scene-proofs.cy.tsx draws its board row, and, on the first page, the Glitch's picture. */
function Sheet({ ids, glitch }: { ids: readonly string[]; glitch: boolean }) {
  const def = CATALOG[GLITCH_DEF_ID];
  return (
    <div style={{ display: "flex", flexWrap: "wrap", gap: GAP_PX, padding: GAP_PX / 2, background: "#1b1f2b" }}>
      {ids.flatMap((id) =>
        [false, true].map((radiant) => {
          const face = faceModel({ defId: id, def: CATALOG[id], radiant });
          const minion = CATALOG[id]?.type === "Unit";
          return (
            <div key={nameOf(id, radiant)} data-face={nameOf(id, radiant)} style={{ ...(minion ? MINION_BOX : BACKROW_BOX), flex: "none", position: "relative" }}>
              {minion ? <MinionFace face={face} unit={unit("p1", { defId: id, radiant })} /> : <CardFace face={face} layout="compact" />}
            </div>
          );
        }),
      )}
      {glitch && def !== undefined
        ? [false, true].map((radiant) => (
            <img key={nameOf(GLITCH_DEF_ID, radiant)} data-picture={nameOf(GLITCH_DEF_ID, radiant)} alt="" width={GLITCH_PX} height={GLITCH_PX} src={proceduralCardArtUri(def, radiant)} />
          ))
        : null}
    </div>
  );
}

/** The Glitch's two pictures load and differ pixel by pixel. */
function glitchPaints(): void {
  cy.get(`[data-picture="${nameOf(GLITCH_DEF_ID, false)}"]`).should(($img) => expect(($img[0] as HTMLImageElement).naturalWidth).to.be.greaterThan(0));
  cy.get(`[data-picture="${nameOf(GLITCH_DEF_ID, true)}"]`).should(($img) => expect(($img[0] as HTMLImageElement).naturalWidth).to.be.greaterThan(0));
  cy.document()
    .then((doc) => {
      const src = (radiant: boolean): string => doc.querySelector<HTMLImageElement>(`[data-picture="${nameOf(GLITCH_DEF_ID, radiant)}"]`)?.src ?? "";
      expect(src(true), "the Glitch's two pictures").not.to.equal(src(false));
      return Promise.all([pixelsOf(src(false)), pixelsOf(src(true))]);
    })
    .then(([a, b]) => {
      expect(changedShare(a, b), "the Glitch's Radiant picture differs from its base one").to.be.at.least(MIN_CHANGED_SHARE);
    });
}

for (const viewport of VIEWPORTS) {
  describe(`R3352000 Classic's scenes at ${viewport.label} size (${String(viewport.width)}x${String(viewport.height)})`, () => {
    beforeEach(() => {
      __resetSettingsForTests();
      writeSettings({ reduceMotion: true });
      writeCardSettings({ ...CARD_SETTINGS_DEFAULTS, animatedFoil: false, fullArt: false });
      cy.viewport(viewport.width, viewport.height);
    });

    after(() => {
      __resetSettingsForTests();
      writeCardSettings({ ...CARD_SETTINGS_DEFAULTS });
    });

    it("R3352000 every Epic, Legendary and Mythic scene at hand size, base and Radiant", () => {
      expect(DEEP).to.have.length(28);
      const height = Math.round(viewport.face / FACE_ASPECT);
      viewportPagesOf(DEEP, viewport, viewport.face, height).forEach((page, n) => {
        cy.mount(<Hand ids={page} width={viewport.face} />);
        settle(page, `${viewport.label} hand size`, viewport);
        radiantDiffers(page);
        evidenceShot(`classic-scenes-${viewport.label}-deep-${String(n + 1)}`, { capture: "viewport", overwrite: true });
      });
    });

    it("R3352000 a contact sheet of every other Classic scene and the Glitch's picture, base and Radiant", () => {
      expect(REST).to.have.length(61);
      viewportPagesOf([...REST, GLITCH_DEF_ID], viewport, MINION_BOX.width, MINION_BOX.height).forEach((all, n) => {
        const glitch = all.includes(GLITCH_DEF_ID);
        const page = all.filter((id) => id !== GLITCH_DEF_ID);
        cy.mount(<Sheet ids={page} glitch={glitch} />);
        settle(page, `${viewport.label} board size`, viewport);
        radiantDiffers(page);
        if (glitch) glitchPaints();
        evidenceShot(`classic-scenes-${viewport.label}-sheet-${String(n + 1)}`, { capture: "viewport", overwrite: true });
      });
    });
  });
}
