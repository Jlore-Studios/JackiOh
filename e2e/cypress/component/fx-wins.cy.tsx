// R7053000: each game-winning card's win piece through the real board's effects layer. Every one plays at
// desktop size and on a phone (390x844): the `gameOver` naming its card holds the board for its own piece,
// its cue stands over the board in its own shape, the result overlay waits for it, and once it ends the
// overlay shows and nothing of the piece is left. `--expose shots=1` pictures each piece.
// Run: E2E_COMPONENT_PORT=5282 pnpm --dir e2e test:component --spec cypress/component/fx-wins.cy.tsx


import { WIN_CARDS, WIN_PIECES } from "../../../apps/web/src/fx/wins/index.ts";
import { fullBoardView, withEvents } from "../../../apps/web/src/test/fixtures.ts";
import { evidenceShot } from "../../support/evidence.ts";
import { mountShown } from "../../support/fxLayer.tsx";

type GameEvent = Parameters<typeof withEvents>[1][number];

const FX_DOM = '[data-testid="fx-dom"]';
const GAME = '[data-testid="game"]';
const RESULT = '[data-testid="result-overlay"]';

const VIEWPORTS = [
  { label: "1280x720", width: 1280, height: 720 },
  { label: "390x844", width: 390, height: 844 },
] as const;

/** Each card's real ending: "its controller loses" is the other seat's win. */
const LOSES = new Set(["stinkyscape-004-4", "stinkyscapeplus-t-alnilam", "felinorsvshumans-082"]);
const REASONS: Readonly<Record<string, "won-by-effect" | "alt-win" | "fled">> = { "meditative-020": "alt-win", "stinkyscape-148-1": "fled" };

describe("R7053000 the win pieces play at desktop size and on a phone", () => {
  for (const viewport of VIEWPORTS) {
    for (const [id, key] of WIN_CARDS) {
      it(`R7053000 ${id}'s win piece at ${viewport.label}`, () => {
        cy.viewport(viewport.width, viewport.height);
        const view = fullBoardView();
        const winner = LOSES.has(id) ? "p2" : "p1";
        const reason = REASONS[id] ?? "won-by-effect";
        const over: GameEvent = { type: "gameOver", winner, reason, wonBy: id };
        mountShown(withEvents(view, [{ type: "turnStarted", player: "p1", turn: 5 }]), { ...withEvents(view, [over]), result: { winner, reason } });
        const shape = WIN_PIECES[key].shape;
        cy.get(GAME, { timeout: 6_000 }).should("have.attr", "data-set-piece", key);
        cy.get(GAME).should("have.attr", "data-set-piece-shape", shape);
        cy.get(`${FX_DOM} [data-fx="setPiece"][data-shape="${shape}"]`).should("exist");
        cy.get(RESULT).should("not.exist");
        evidenceShot(`win-${key}-${viewport.label}-mid`, { capture: "viewport", overwrite: true });
        cy.get(RESULT, { timeout: 8_000 }).should("exist");
        cy.get(GAME).should("not.have.attr", "data-set-piece");
        cy.get(`${FX_DOM} [data-fx="setPiece"]`, { timeout: 4_000 }).should("not.exist");
      });
    }
  }
});
