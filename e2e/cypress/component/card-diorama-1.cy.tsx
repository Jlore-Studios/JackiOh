// R3350000 (#3350): every Mythic's diorama in a real browser. apps/web's vitest suite proves which faces draw one,
// what each slice holds and how far each turns (cards/diorama.test.tsx, cards/art/dioramas/dioramas.test.ts); what
// only a layout and style engine can say is measured here, at a desktop size (1280x720) and a phone's (390x844): every
// third of the dioramas by sorted id (support/sweepParts.ts, #9918) in inspect's drag, base then Radiant, their
// slices stacked in the art window's box, turned by the pointer at the face's left edge, its middle and its right
// edge to -DIORAMA_TURN_MAX_DEG, level and DIORAMA_TURN_MAX_DEG. card-diorama.cy.tsx turns the rest and holds Reduce
// motion. `--expose shots=1` pictures each angle. Glitch is left out: its face is blank and draws no diorama
// (`facedDioramaIds`).
// Run: E2E_COMPONENT_PORT=5282 pnpm --dir e2e test:component --spec cypress/component/card-diorama-1.cy.tsx

import { DIORAMAS } from "../../../apps/web/src/cards/art/dioramas/index.ts";
import { DIORAMA_TURN_MAX_DEG } from "../../../apps/web/src/cards/constants.ts";
import { reset } from "../../support/artPages.tsx";
import { sweepDiorama, VIEWPORTS, type Diorama } from "../../support/dioramaSweep.tsx";
import { everyNth, facedDioramaIds } from "../../support/sweepParts.ts";

/** Every third of the dioramas a face draws, by sorted id. */
const DIORAMAS_PART: readonly Diorama[] = everyNth(facedDioramaIds([...DIORAMAS.keys()]), 3).map((id) => {
  const diorama = DIORAMAS.get(id);
  if (diorama === undefined) throw new Error(`no diorama for ${id}`);
  return diorama;
});

for (const viewport of VIEWPORTS) {
  describe(`R3350000 every Mythic's diorama at ${viewport.label} size (${String(viewport.width)}x${String(viewport.height)}, every third)`, () => {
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
  });
}
