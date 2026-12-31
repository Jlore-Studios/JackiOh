// #10510: a Jlards game's shop, purse and premove strip come in chunks of their own, and one that arrives moves
// nothing on the board. The chunks are held back, the board is measured at each size behind the slots' fallbacks,
// then the chunks are let in and it is measured again. One test, since a page fetches each chunk once.
// Run: E2E_COMPONENT_PORT=5282 pnpm --dir e2e test:component --spec cypress/component/jlards-slots.cy.tsx

import { CATALOG } from "@jackioh/cards";

import { CatalogContext, lookupFromDefs } from "../../../apps/web/src/game/catalog.ts";
import Board from "../../../apps/web/src/game/Board.tsx";
import { PremoveContext, type PremoveBoard } from "../../../apps/web/src/jlards/usePremoves.ts";
import { fullBoardView, jlardsView } from "../../../apps/web/src/test/fixtures.ts";

const SIZES = [
  [1280, 720],
  [1024, 768],
  [800, 1000],
  [390, 844],
  [844, 390],
] as const;
/** The board's rows, and what stands beside a slot in the seats, the control bar and the field. */
const PLACES = ".board > *, .control-bar > *, .turn-mechanism > .control, .seat > *, .lane";
const ENTRY_CHUNK = /\/jlards\/(?:Shop|Purse|Premoves)\.tsx/u;

const QUEUE: PremoveBoard = {
  queue: { moves: [], ran: 0, last: null, sent: null, since: 0, stop: null },
  queuing: true,
  marks: new Map(),
  short: () => false,
  onTakeBack: () => undefined,
  onClear: () => undefined,
};

type Places = Record<string, string[]>;

function measure(into: Places): void {
  for (const [width, height] of SIZES) {
    cy.viewport(width, height);
    cy.get(".board").should("have.attr", "data-shop", width >= 900 && height > 500 ? "docked" : "sheet");
    cy.get(PLACES).then(($places) => {
      into[`${String(width)}x${String(height)}`] = [...$places].map((place) => {
        const { x, y, width: wide, height: high } = place.getBoundingClientRect();
        const name = (place.getAttribute("class") ?? "").replace(" jl-slot", "");
        return `${name}: ${[x, y, wide, high].map((side) => side.toFixed(0)).join(" ")}`;
      });
    });
  }
}

describe("#10510 the Jlards slots", () => {
  it("an entry that arrives moves no row, at any size", () => {
    let release = (): void => undefined;
    const held = new Promise<void>((resolve) => {
      release = resolve;
    });
    cy.intercept(ENTRY_CHUNK, async (request) => {
      await held;
      request.continue();
    });
    const before: Places = {};
    const after: Places = {};
    cy.mount(
      <CatalogContext.Provider value={lookupFromDefs(CATALOG)}>
        <div className="app-shell app-shell--wide">
          <PremoveContext.Provider value={QUEUE}>
            <Board view={fullBoardView({ jlards: jlardsView() })} />
          </PremoveContext.Provider>
        </div>
      </CatalogContext.Provider>,
    );
    cy.get(".seat-you > .jl-purse").should("have.attr", "aria-hidden", "true");
    measure(before);
    cy.get(".jl-premoves").should("have.attr", "aria-hidden", "true").then(() => release());
    cy.get('[aria-hidden="true"]:is(.jl-purse, .jl-shop-toggle, .jl-premoves, .jl-dock)').should("not.exist");
    measure(after);
    cy.wrap(null).then(() => {
      for (const [size, places] of Object.entries(before)) expect(after[size], size).to.deep.equal(places);
    });
  });
});
