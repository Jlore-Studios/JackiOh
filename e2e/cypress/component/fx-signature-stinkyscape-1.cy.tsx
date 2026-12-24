// R3395000: Stinkyscape 001 to 090's 24 signatures (apps/web/src/fx/cards/stinkyscape/) through the real
// board's effects layer, as the /dev/fx gallery plays them: each card over its gallery board, its entrance or
// its own cast and its text's beat drawing on the canvas, at desktop size and on a phone. apps/web's vitest
// suite proves the cues (fx/cards/stinkyscape/signatures.test.ts) and their budget (fx/cards/tiers.test.ts);
// what only a browser can say is that each scene draws, and (R3395001) a Mythic's takeover its own art,
// checked here. With `--expose shots=1` each is pictured too; every
// scene is checked to draw before any is captured: once a spec has taken a screenshot, the page's frames
// run about once a second for the rest of it, and a burst due after a takeover's hold would fire already spent.
// Run: E2E_COMPONENT_PORT=5281 pnpm --dir e2e test:component --spec cypress/component/fx-signature-stinkyscape-1.cy.tsx

import { CATALOG } from "@jackioh/cards";

import { FX_CARD_TABLE, isSignature } from "../../../apps/web/src/fx/cards/tables.ts";
import { FX_SETTINGS_KEY, FX_SPEED_MIN } from "../../../apps/web/src/fx/constants.ts";
import { takeoverLookOf } from "../../../apps/web/src/fx/takeover.ts";
import { galleryBoardOf, galleryCardEvents, galleryFieldView, galleryPlayOf } from "../../../apps/web/src/fx/motifs/gallery.ts";
import { DEFAULT_FX_SETTINGS, setFxSettings } from "../../../apps/web/src/fx/settings.ts";
import { fullBoardView, withEvents } from "../../../apps/web/src/test/fixtures.ts";
import { SHOTS, evidenceShot } from "../../support/evidence.ts";
import { mountShown, waitLit } from "../../support/fxLayer.tsx";


/** Every signature of Stinkyscape 001 to 090, in catalog order. */
const STINKYSCAPE_SIGNATURES = [...FX_CARD_TABLE].flatMap(([defId, entry]) => (/^stinkyscape-0\d\d$/.test(defId) && isSignature(entry) ? [defId] : []));
const GAME = '[data-testid="game"]';
const FX_DOM = '[data-testid="fx-dom"]';
const VIEWPORTS = [
  { width: 1280, height: 720 },
  { width: 390, height: 844 },
] as const;

describe("R3395000 Stinkyscape 001 to 090's signatures in a real browser", () => {
  // Software rendering stretches commits and frames past the default command timeout; restored after.
  before(() => {
    Cypress.config("defaultCommandTimeout", 20_000);
  });
  after(() => {
    Cypress.config("defaultCommandTimeout", 4_000);
  });
  // The effects speed is the settings store's; put back after every test, a failed one included.
  afterEach(() => {
    setFxSettings({ ...DEFAULT_FX_SETTINGS });
    window.localStorage.removeItem(FX_SETTINGS_KEY);
  });

  it("R3395000 Stinkyscape 001 to 090 has 24 signatures to capture", () => {
    expect(STINKYSCAPE_SIGNATURES).to.have.length(24);
  });

  // Each play is new to the board, as the gallery's n-th play is (`galleryPlayId`).
  let plays = 0;
  /** Plays `defId`'s gallery play at `w`x`h`, at the slowest effects speed, and waits for it to be in flight. */
  const playOut = (defId: string, name: string, w: number, h: number): void => {
    cy.viewport(w, h);
    // At the slowest effects speed the scene outlasts the command queue, so a capture is mid-flight.
    cy.then(() => {
      setFxSettings({ speed: FX_SPEED_MIN });
    });
    const entry = FX_CARD_TABLE.get(defId);
    const play = entry === undefined ? null : galleryPlayOf(defId, entry);
    if (play === null) throw new Error(`${name} has no gallery play`);
    // Its own recipe, or (Paragon mk2's, Paragon-X's) its entrance alone.
    expect(["recipe", "entrance"]).to.include(play.kind);
    const board = galleryBoardOf(defId, fullBoardView());
    plays += 1;
    mountShown(board, withEvents(galleryFieldView(defId, board), galleryCardEvents(defId, play, board, plays)));
    cy.get(GAME).find("[data-animating]").should("exist");
    // R3395001: a Mythic's takeover wears its own look and draws its own art over the dark.
    if (CATALOG[defId]?.rarity === "Mythic") {
      cy.get(`${FX_DOM} [data-fx="takeover"]`).should("have.attr", "data-look", takeoverLookOf(defId));
      cy.get(`${FX_DOM} [data-fx="takeover"] .takeover-art`).should("have.attr", "data-look", takeoverLookOf(defId));
    }
  };

  // Every scene draws, each checked before the first capture.
  for (const defId of STINKYSCAPE_SIGNATURES) {
    const name = CATALOG[defId]?.name ?? defId;
    for (const { width: w, height: h } of VIEWPORTS) {
      it(`R3395000 ${name}'s signature draws at ${String(w)}x${String(h)}`, () => {
        playOut(defId, name, w, h);
        waitLit().then((lit) => {
          expect(lit, `${name}'s signature draws on the canvas`).to.eq(true);
        });
      });
    }
  }

  // Then, with `--expose shots=1`, each is captured mid-flight.
  if (SHOTS) {
    for (const defId of STINKYSCAPE_SIGNATURES) {
      const name = CATALOG[defId]?.name ?? defId;
      for (const { width: w, height: h } of VIEWPORTS) {
        it(`R3395000 ${name}'s signature at ${String(w)}x${String(h)}`, () => {
          playOut(defId, name, w, h);
          evidenceShot(`fx-signature-${defId}-${String(w)}x${String(h)}`, { capture: "viewport", overwrite: true });
        });
      }
    }
  }
});
