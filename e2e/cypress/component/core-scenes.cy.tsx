// R3392000: Core's scenes (apps/web/src/cards/art/sceneRecipesCore1.ts to sceneRecipesCore3.ts) in a real browser,
// at a desktop size (1280x720) and a phone's (390x844). apps/web's vitest suite proves each scene's recipe, floor,
// ceiling, colours and geometry (cards/art/coreScenes.test.ts); here every Epic, Legendary and Mythic Core scene is
// drawn at hand size and every other Core scene on a contact sheet at board size, base and Radiant, each picture
// paints, each Radiant face's differs from its base face's, and the pictures `--expose shots=1` takes are what the
// scenes were tuned against by eye. Each set of faces is shown a page at a time, each page fitting the viewport (as
// classicplus-scenes.cy.tsx's are), and the faces draw flat (Reduce motion), as scene-proofs.cy.tsx's do.
// Run: E2E_COMPONENT_PORT=5291 pnpm --dir e2e test:component --spec cypress/component/core-scenes.cy.tsx

import { CATALOG } from "@jackioh/cards";
import { CardFace, FACE_ASPECT, MinionFace, faceModel } from "../../../apps/web/src/cards/index.ts";
import { CARD_SETTINGS_DEFAULTS, writeCardSettings } from "../../../apps/web/src/cards/settings.ts";
import { __resetSettingsForTests, writeSettings } from "../../../apps/web/src/settings/index.ts";
import { unit } from "../../../apps/web/src/test/fixtures.ts";
import { GAP_PX } from "../../support/artPages.tsx";
import { Hand, VIEWPORTS, nameOf, radiantDiffers, settle, viewportPagesOf } from "../../support/artPages.tsx";
import { evidenceShot } from "../../support/evidence.ts";

/** Ceaseless Void, whose picture #3338 owns. */
const VOID = "core-100";
const CORE = Object.values(CATALOG)
  .filter((card) => card.set === "Core" && card.id !== VOID)
  .map((card) => card.id);
/** The Core scenes with a foreground, a middle and a background: every Epic, Legendary and Mythic. */
const DEEP = CORE.filter((id) => ["Epic", "Legendary", "Mythic"].includes(CATALOG[id]?.rarity ?? ""));
/** Every other Core scene. */
const REST = CORE.filter((id) => !DEEP.includes(id));

/** A board minion's box (card-cosmetics.cy.tsx's). */
const MINION_BOX = { width: 81, height: 113 } as const;
/** A face-up backrow card's box on the board. */
const BACKROW_BOX = { width: 71, height: 100 } as const;

/** A page of the other Core scenes at board size, as scene-proofs.cy.tsx draws its board row. */
function Sheet({ ids }: { ids: readonly string[] }) {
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
    </div>
  );
}

for (const viewport of VIEWPORTS) {
  describe(`R3392000 Core's scenes at ${viewport.label} size (${String(viewport.width)}x${String(viewport.height)})`, () => {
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

    it("R3392000 every Epic, Legendary and Mythic scene at hand size, base and Radiant", () => {
      expect(DEEP).to.have.length(27);
      const height = Math.round(viewport.face / FACE_ASPECT);
      viewportPagesOf(DEEP, viewport, viewport.face, height).forEach((page, n) => {
        cy.mount(<Hand ids={page} width={viewport.face} />);
        settle(page, `${viewport.label} hand size`, viewport);
        radiantDiffers(page);
        evidenceShot(`core-scenes-${viewport.label}-deep-${String(n + 1)}`, { capture: "viewport", overwrite: true });
      });
    });

    it("R3392000 a contact sheet of every other Core scene, base and Radiant", () => {
      expect(REST).to.have.length(83);
      viewportPagesOf(REST, viewport, MINION_BOX.width, MINION_BOX.height).forEach((page, n) => {
        cy.mount(<Sheet ids={page} />);
        settle(page, `${viewport.label} board size`, viewport);
        radiantDiffers(page);
        evidenceShot(`core-scenes-${viewport.label}-sheet-${String(n + 1)}`, { capture: "viewport", overwrite: true });
      });
    });
  });
}
