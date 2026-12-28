// R3350000 (#3350): every Mythic's diorama in a real browser, part 1 of 2. apps/web's vitest suite proves which
// faces draw one, what each slice holds and how far each turns (cards/diorama.test.tsx,
// cards/art/dioramas/dioramas.test.ts); what only a layout and style engine can say is measured here, at a desktop
// size (1280x720) and a phone's (390x844): this half's dioramas in inspect's drag, base then Radiant, their slices
// stacked in the art window's box, turned by the pointer at the face's left edge, its middle and its right edge to
// -DIORAMA_TURN_MAX_DEG, level and DIORAMA_TURN_MAX_DEG; and Reduce motion, which draws the flat picture, still,
// with no diorama and no plane. The two halves cover every diorama exactly once (support/sweepParts.ts), so a new
// Mythic is measured without editing the split. `--expose shots=1` pictures each angle.
// Run: E2E_COMPONENT_PORT=5282 pnpm --dir e2e test:component --spec cypress/component/card-diorama-1.cy.tsx

import { DIORAMAS } from "../../../apps/web/src/cards/art/dioramas/index.ts";
import { DIORAMA_TURN_MAX_DEG } from "../../../apps/web/src/cards/constants.ts";
import { reset } from "../../support/artPages.tsx";
import { sweepDiorama, sweepReducedMotion, VIEWPORTS, type Diorama } from "../../support/dioramaSweep.tsx";
import { partOf } from "../../support/sweepParts.ts";

const PART = 1;
const OF = 2;

/** This part's half of the dioramas, by sorted id. */
const DIORAMAS_PART: readonly Diorama[] = partOf([...DIORAMAS.keys()].sort(), PART, OF).map((id) => {
  const diorama = DIORAMAS.get(id);
  if (diorama === undefined) throw new Error(`no diorama for ${id}`);
  return diorama;
});

for (const viewport of VIEWPORTS) {
  describe(`R3350000 every Mythic's diorama at ${viewport.label} size (${String(viewport.width)}x${String(viewport.height)}, part 1 of 2)`, () => {
    beforeEach(() => {
      reset();
      cy.viewport(viewport.width, viewport.height);
    });

    afterEach(() => {
      reset();
    });

    for (const diorama of DIORAMAS_PART) {
      for (const radiant of [false, true]) {
        const face = radiant ? "radiant" : "base";
        it(`R3350000 ${diorama.id}'s diorama, ${face}, turns to ${String(DIORAMA_TURN_MAX_DEG)} degrees each way`, () => {
          sweepDiorama(diorama, radiant, viewport);
        });
      }
    }

    it("R3350000 under reduced motion a Mythic draws its flat picture, still: no diorama and no plane", () => {
      sweepReducedMotion(viewport);
    });
  });
}
