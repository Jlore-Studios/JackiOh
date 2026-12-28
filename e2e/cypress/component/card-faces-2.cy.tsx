// Polish 6, the pixel half of the card faces (B15 of https://github.com/Jlore-Studios/JackiOh/blob/6d2a8ce687c8b72771ce77d1dd2c4516ea3f955f/docs/polish/6-cards.md),
// part 2 of 3: jsdom has no layout, so CardFace.test.tsx checks the DOM and this spec measures, in Chrome, that
// names and rules boxes fit:
//   B15  every catalog card, base and radiant, as a CardFace 270 px and 170 px wide.
//   R1017002  every card the homescreen's hand can deal (`rotationPool`).
// R3343001: with the Full-art cards setting on, a Mythic's Default prints Full art, so B15 and R1017002 hold it to a
// full-art face's boxes then and measure its normal face with the setting off.
// This third draws a third of the sorted catalog, too slow for a pull request's component budget like the other two;
// the board, prompt and in-play checks a pull request can run are card-faces-board.cy.tsx's (#9391). The three parts
// cover every id exactly once (support/sweepParts.ts), so a new set is measured without editing the split.

import { CATALOG } from "@jackioh/cards";
import { CARD_SETTINGS_DEFAULTS, writeCardSettings } from "../../../apps/web/src/cards/settings.ts";
import { FAN_CARD_MAX_PX, rotationPool } from "../../../apps/web/src/routes/landingFan.ts";
import { FACES, FULL_ART_SETTINGS, measureRuns, resetFaceSettings, type CardDef } from "../../support/faceSweep.tsx";
import { FIT_BOXES, type FitBox } from "../../support/layout.ts";
import { partOf } from "../../support/sweepParts.ts";

const PART = 2;
const OF = 3;

/** This part's third of the catalog, by sorted id. */
const DEFS: readonly CardDef[] = partOf(Object.keys(CATALOG).sort(), PART, OF).map((id) => CATALOG[id] as CardDef);
/** Their ids, for the fan pool's filter below. */
const IN_PART = new Set(DEFS.map((def) => def.id));

// Each check starts at the default settings; one that needs Full-art cards off says so.
beforeEach(() => {
  resetFaceSettings();
});

after(() => {
  resetFaceSettings();
});

/* B15 */

describe("B15: every catalog face fits its name and rules text at 270 px and 170 px (part 2 of 3)", () => {
  // The premise this run assumes — every face over 260 printed characters prints a short form —
  // is pinned per pull request in apps/web/src/cards/textLimit.test.ts against LONG_FACES.
  for (const setting of FULL_ART_SETTINGS) {
    for (const box of FIT_BOXES) {
      for (const face of FACES) {
        const rule = box.clampAllowed ? "only a face that prints less may clamp" : "nothing clamps";
        it(`B15 every ${face.label} face at ${box.width}px wide${setting.label}: name and text within their boxes, ${rule}`, () => {
          writeCardSettings({ ...CARD_SETTINGS_DEFAULTS, fullArt: setting.fullArt });
          const defs = DEFS.filter(setting.measures);
          // Control: an empty catalog fits trivially.
          expect(defs.length, "faces to measure").to.be.greaterThan(0);
          measureRuns(defs, box, face.radiant, `B15 ${face.label} faces at ${box.width}px${setting.label}`);
        });
      }
    }
  }
});

/* R1017002 */

describe("R1017002: every card the homescreen's hand can deal prints whole on a fan card (part 2 of 3)", () => {
  // Worked out through the face model, so only once the module is loaded (support/component.tsx): the widest pool, and
  // the one the fan deals from with Full-art cards off (landing.tsx's `rotationPool(fullArt)`).
  let FAN_DEFS: { readonly on: ReturnType<typeof rotationPool>; readonly off: ReturnType<typeof rotationPool> } = { on: [], off: [] };
  before(() => {
    FAN_DEFS = { on: rotationPool(true), off: rotationPool(false) };
  });
  const fanBox: FitBox = { width: FAN_CARD_MAX_PX, clampAllowed: false };

  for (const setting of FULL_ART_SETTINGS) {
    for (const face of FACES) {
      it(`R1017002 every ${face.label} face the fan can deal, at ${FAN_CARD_MAX_PX}px wide${setting.label}, keeps its art's room and its whole text`, () => {
        writeCardSettings({ ...CARD_SETTINGS_DEFAULTS, fullArt: setting.fullArt });
        const defs = FAN_DEFS[setting.fullArt ? "on" : "off"].filter((def) => IN_PART.has(def.id)).filter(setting.measures);
        // Control: an empty pool fits trivially.
        expect(defs.length, "faces to measure").to.be.greaterThan(0);
        measureRuns(defs, fanBox, face.radiant, `R1017002 ${face.label} fan faces at ${String(FAN_CARD_MAX_PX)}px${setting.label}`);
      });
    }
  }
});
