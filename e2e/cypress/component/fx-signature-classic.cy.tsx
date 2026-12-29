// R3389001: Classic's twelve signatures (apps/web/src/fx/cards/classic/) through the real board's effects
// layer, as the /dev/fx gallery plays them: each card over its gallery board, its entrance or its own cast
// and its text's beat drawing on the canvas, at desktop size and on a phone. apps/web's vitest suite proves
// the cues (fx/cards/classic/signatures.test.ts) and their budget (fx/cards/tiers.test.ts); what only a
// browser can say is that each scene draws, and a Mythic's takeover its own art, checked here. With `--expose
// shots=1` each is pictured too; every scene is checked to draw before any is captured: once a spec has taken a
// screenshot, the page's frames run about once a second for the rest of it, and a burst due after a takeover's hold
// (In Too Deep's) would fire already spent.
// Run: E2E_COMPONENT_PORT=5281 pnpm --dir e2e test:component --spec cypress/component/fx-signature-classic.cy.tsx

import { CATALOG } from "@jackioh/cards";

import { FX_CARD_TABLE, isSignature } from "../../../apps/web/src/fx/cards/tables.ts";
import { FX_SETTINGS_KEY, FX_SPEED_MIN } from "../../../apps/web/src/fx/constants.ts";
import { takeoverLookOf } from "../../../apps/web/src/fx/takeover.ts";
import { galleryBoardOf, galleryCardEvents, galleryFieldView, galleryPlayOf } from "../../../apps/web/src/fx/motifs/gallery.ts";
import { DEFAULT_FX_SETTINGS, setFxSettings } from "../../../apps/web/src/fx/settings.ts";
import { fullBoardView, withEvents } from "../../../apps/web/src/test/fixtures.ts";
import { SHOTS, evidenceShot } from "../../support/evidence.ts";
import { mountShown, waitLit } from "../../support/fxLayer.tsx";


/** Every Classic signature, in catalog order. */
const CLASSIC_SIGNATURES = [...FX_CARD_TABLE].flatMap(([defId, entry]) => (defId.startsWith("classic-") && isSignature(entry) ? [defId] : []));
const GAME = '[data-testid="game"]';
const FX_DOM = '[data-testid="fx-dom"]';
const VIEWPORTS = [
  { width: 1280, height: 720 },
  { width: 390, height: 844 },
] as const;

describe("R3389001 Classic's signatures in a real browser", () => {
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

  it("R3389001 Classic has twelve signatures to capture, the Glitch's among them (R9997000)", () => {
    expect(CLASSIC_SIGNATURES).to.have.length(12);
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
    expect(play.kind).to.eq("recipe");
    const board = galleryBoardOf(defId, fullBoardView());
    plays += 1;
    mountShown(board, withEvents(galleryFieldView(defId, board), galleryCardEvents(defId, play, board, plays)));
    cy.get(GAME).find("[data-animating]").should("exist");
    // A Mythic's takeover draws its own art (R3389000: In Too Deep's abyss).
    if (CATALOG[defId]?.rarity === "Mythic") cy.get(`${FX_DOM} [data-fx="takeover"]`).should("have.attr", "data-look", takeoverLookOf(defId));
  };

  // Every scene draws, each checked before the first capture.
  for (const defId of CLASSIC_SIGNATURES) {
    const name = CATALOG[defId]?.name ?? defId;
    for (const { width: w, height: h } of VIEWPORTS) {
      it(`R3389001 ${name}'s signature draws at ${String(w)}x${String(h)}`, () => {
        playOut(defId, name, w, h);
        waitLit().then((lit) => {
          expect(lit, `${name}'s signature draws on the canvas`).to.eq(true);
        });
      });
    }
  }

  // Then, with `--expose shots=1`, each is captured mid-flight.
  if (SHOTS) {
    for (const defId of CLASSIC_SIGNATURES) {
      const name = CATALOG[defId]?.name ?? defId;
      for (const { width: w, height: h } of VIEWPORTS) {
        it(`R3389001 ${name}'s signature at ${String(w)}x${String(h)}`, () => {
          playOut(defId, name, w, h);
          evidenceShot(`fx-signature-${defId}-${String(w)}x${String(h)}`, { capture: "viewport", overwrite: true });
        });
      }
    }
  }
});
