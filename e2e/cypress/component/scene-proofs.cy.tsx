// R3331000: the five proof cards drawn from scene recipes (apps/web/src/cards/art/sceneRecipes.ts), at hand
// size and at board size, base and Radiant, in a real browser. apps/web's vitest suite proves each scene's
// shapes, floors and colours (cards/art/scene.test.ts, artRichness.test.ts); here every proof's picture paints,
// each Radiant face's differs from its base face's pixel by pixel, and the two pictures `--expose shots=1` takes
// are the bar each set's picture pass is tuned against by eye. R3392000: the faces draw flat (Reduce motion), since
// an Epic or rarer face draws its picture as depth planes too (R3344000), which would multiply the windows counted
// here.

import { CATALOG } from "@jackioh/cards";
import { CardFace, MinionFace, faceModel } from "../../../apps/web/src/cards/index.ts";
import { CARD_SETTINGS_DEFAULTS, writeCardSettings } from "../../../apps/web/src/cards/settings.ts";
import { __resetSettingsForTests, writeSettings } from "../../../apps/web/src/settings/index.ts";
import { unit } from "../../../apps/web/src/test/fixtures.ts";
import { evidenceShot } from "../../support/evidence.ts";
import { MIN_CHANGED_SHARE, changedShare, pixelsOf } from "../../support/pixels.ts";
import { faceArtOf } from "../../support/artPages.tsx";

/** The proof cards, the order of each row. */
const PROOFS = ["classic-074", "core-002", "core-098", "core-100", "stinkyscape-015"] as const;

/** A hand-sized full face, 5:7. */
const HAND_BOX = { width: 150, height: 210 } as const;
/** A board minion's box (card-cosmetics.cy.tsx's). */
const MINION_BOX = { width: 81, height: 113 } as const;
/** A face-up backrow card's box on the board. */
const BACKROW_BOX = { width: 71, height: 100 } as const;

/** How long the faces may take to settle before their art must be painted. */
const SETTLE_TIMEOUT_MS = 20_000;

type Size = "hand" | "board";

function boxOf(id: string, size: Size): { width: number; height: number } {
  if (size === "hand") return HAND_BOX;
  return CATALOG[id]?.type === "Unit" ? MINION_BOX : BACKROW_BOX;
}

/** One row of the five proofs at `size`, base faces first, then a row of their Radiant faces. */
function Rows({ size }: { size: Size }) {
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 12, padding: 12, background: "#1b1f2b" }}>
      {[false, true].map((radiant) => (
        <div key={String(radiant)} style={{ display: "flex", gap: 12 }}>
          {PROOFS.map((id) => {
            const face = faceModel({ defId: id, def: CATALOG[id], radiant });
            const name = `${id}-${radiant ? "radiant" : "base"}`;
            return (
              <div key={name} data-face={name} style={{ ...boxOf(id, size), flex: "none", position: "relative" }}>
                {size === "hand" ? (
                  <CardFace face={face} layout="full" />
                ) : CATALOG[id]?.type === "Unit" ? (
                  <MinionFace face={face} unit={unit("p1", { defId: id, radiant })} />
                ) : (
                  <CardFace face={face} layout="compact" />
                )}
              </div>
            );
          })}
        </div>
      ))}
    </div>
  );
}

function settle(size: Size): void {
  cy.mount(<Rows size={size} />);
  cy.get("[data-face] .cf-art", { timeout: SETTLE_TIMEOUT_MS }).should("have.length", PROOFS.length * 2);
  cy.get("[data-face] .cf-art[data-art-pending]", { timeout: SETTLE_TIMEOUT_MS }).should("not.exist");
  cy.document().its("fonts.status").should("eq", "loaded");
  cy.document().should((doc) => {
    for (const id of PROOFS) {
      for (const face of ["base", "radiant"]) {
        const name = `${id}-${face}`;
        const box = doc.querySelector(`[data-face="${name}"] .cf-art`)?.getBoundingClientRect();
        expect(box?.width ?? 0, `${name} at ${size} size has a window`).to.be.greaterThan(0);
        expect(faceArtOf(doc, name), `${name} at ${size} size paints`).not.to.equal("");
      }
      expect(faceArtOf(doc, `${id}-radiant`), `${id}'s two faces`).not.to.equal(faceArtOf(doc, `${id}-base`));
    }
  });
}

describe("R3331000 the proof cards' scenes", () => {
  beforeEach(() => {
    __resetSettingsForTests();
    writeSettings({ reduceMotion: true });
    writeCardSettings({ ...CARD_SETTINGS_DEFAULTS, animatedFoil: false });
    cy.viewport(900, 520);
  });

  after(() => {
    __resetSettingsForTests();
    writeCardSettings({ ...CARD_SETTINGS_DEFAULTS });
  });

  it("R3331000 the five proof cards' scenes at hand and board size, base and Radiant", () => {
    settle("hand");
    evidenceShot("scene-proofs-hand", { capture: "viewport", overwrite: true });
    cy.document().then((doc) =>
      Promise.all(PROOFS.map((id) => Promise.all([pixelsOf(faceArtOf(doc, `${id}-base`)), pixelsOf(faceArtOf(doc, `${id}-radiant`))]).then(([a, b]) => ({ id, share: changedShare(a, b) })))),
    ).then((shares) => {
      for (const { id, share } of shares) expect(share, `${id}'s Radiant picture differs from its base one`).to.be.at.least(MIN_CHANGED_SHARE);
    });
    settle("board");
    evidenceShot("scene-proofs-board", { capture: "viewport", overwrite: true });
  });
});
