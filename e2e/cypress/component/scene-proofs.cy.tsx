// R3331000: the five proof cards drawn from scene recipes (apps/web/src/cards/art/sceneRecipes.ts), at hand
// size and at board size, base and Radiant, in a real browser. apps/web's vitest suite proves each scene's
// shapes, floors and colours (cards/art/scene.test.ts, artRichness.test.ts); here every proof's picture paints,
// each Radiant face's differs from its base face's pixel by pixel, and the two pictures `--expose shots=1` takes
// are the bar each set's picture pass is tuned against by eye. R3392000: the faces draw flat (Reduce motion), since
// an Epic or rarer face draws its picture as depth planes too (R3344000), which would multiply the windows counted
// here. R5865552 (#10012): the nine Heroic cards stand side by side the same way, at both sizes in one picture, to
// show that each hero is told from the others.

import { CATALOG } from "@jackioh/cards";
import { CardFace, MinionFace, faceModel } from "../../../apps/web/src/cards/index.ts";
import { CARD_SETTINGS_DEFAULTS, writeCardSettings } from "../../../apps/web/src/cards/settings.ts";
import { __resetSettingsForTests, writeSettings } from "../../../apps/web/src/settings/index.ts";
import { unit } from "../../../apps/web/src/test/fixtures.ts";
import { evidenceShot } from "../../support/evidence.ts";
import { faceArtOf, radiantDiffers } from "../../support/artPages.tsx";

/** The proof cards, the order of each row. */
const PROOFS = ["classic-074", "core-002", "core-098", "core-100", "stinkyscape-015"] as const;

/** Every Heroic card, in catalog order. */
const HEROIC = [
  "vainglorious-038",
  "vainglorious-044",
  "vainglorious-054",
  "vainglorious-069",
  "vainglorious-096-1",
  "vainglorious-096-2",
  "vainglorious-106",
  "vainglorious-177",
  "vaingloriousplus-011",
] as const;

/** A hand-sized full face, 5:7. */
const HAND_BOX = { width: 150, height: 210 } as const;
/** A board minion's box (card-cosmetics.cy.tsx's). */
const MINION_BOX = { width: 81, height: 113 } as const;
/** A face-up backrow card's box on the board. */
const BACKROW_BOX = { width: 71, height: 100 } as const;

/** How long the faces may take to settle before their art must be painted. */
const SETTLE_TIMEOUT_MS = 20_000;

/** Room for the nine Heroic cards in a row and their four rows. */
const HEROIC_VIEWPORT = { width: 1480, height: 720 } as const;

type Size = "hand" | "board";

function boxOf(id: string, size: Size): { width: number; height: number } {
  if (size === "hand") return HAND_BOX;
  return CATALOG[id]?.type === "Unit" ? MINION_BOX : BACKROW_BOX;
}

/** A card's name at `size`; its two faces are `<that>-base` and `<that>-radiant`, as `radiantDiffers` reads them. */
function sized(size: Size, id: string): string {
  return `${size}:${id}`;
}

function faceName(id: string, radiant: boolean, size: Size): string {
  return `${sized(size, id)}-${radiant ? "radiant" : "base"}`;
}

/** One row of `ids` at `size`, base faces first, then a row of their Radiant faces. */
function Rows({ ids, size }: { ids: readonly string[]; size: Size }) {
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 12, padding: 12, background: "#1b1f2b" }}>
      {[false, true].map((radiant) => (
        <div key={String(radiant)} style={{ display: "flex", gap: 12 }}>
          {ids.map((id) => {
            const face = faceModel({ defId: id, def: CATALOG[id], radiant });
            const name = faceName(id, radiant, size);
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

/** Mounts `ids` at each of `sizes`; every window paints, and each Radiant face's picture is not its base one's. */
function settle(ids: readonly string[], sizes: readonly Size[]): void {
  cy.mount(
    <>
      {sizes.map((size) => (
        <Rows key={size} ids={ids} size={size} />
      ))}
    </>,
  );
  cy.get("[data-face] .cf-art", { timeout: SETTLE_TIMEOUT_MS }).should("have.length", ids.length * 2 * sizes.length);
  cy.get("[data-face] .cf-art[data-art-pending]", { timeout: SETTLE_TIMEOUT_MS }).should("not.exist");
  cy.document().its("fonts.status").should("eq", "loaded");
  cy.document().should((doc) => {
    for (const size of sizes) {
      for (const id of ids) {
        for (const radiant of [false, true]) {
          const name = faceName(id, radiant, size);
          const box = doc.querySelector(`[data-face="${name}"] .cf-art`)?.getBoundingClientRect();
          expect(box?.width ?? 0, `${name} has a window`).to.be.greaterThan(0);
          expect(faceArtOf(doc, name), `${name} paints`).not.to.equal("");
        }
        expect(faceArtOf(doc, faceName(id, true, size)), `${id}'s two faces`).not.to.equal(faceArtOf(doc, faceName(id, false, size)));
      }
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
    settle(PROOFS, ["hand"]);
    evidenceShot("scene-proofs-hand", { capture: "viewport", overwrite: true });
    radiantDiffers(PROOFS.map((id) => sized("hand", id)));
    settle(PROOFS, ["board"]);
    evidenceShot("scene-proofs-board", { capture: "viewport", overwrite: true });
  });

  it("R5865552 the nine Heroic cards side by side at hand and board size, base and Radiant", () => {
    cy.viewport(HEROIC_VIEWPORT.width, HEROIC_VIEWPORT.height);
    settle(HEROIC, ["hand", "board"]);
    radiantDiffers(HEROIC.map((id) => sized("hand", id)));
    evidenceShot("vainglorious-heroic-cards", { capture: "viewport", overwrite: true });
  });
});
