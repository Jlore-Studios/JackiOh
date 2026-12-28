// #9906 (R3768000): a press on a greyed Buy shows the engine's reason word for word without moving any
// offer tile. The reason is an overlay anchored to its tile's foot, out of the grid's flow, so the row never
// stretches — on a phone's two-per-row layout or a desktop's. jsdom lays nothing out (Marketplace.test.tsx
// pins the words, the timing and `role="status"` there), so this mounts the shop in a browser at both widths
// and measures every tile's box before and after the press, as finish-row.cy.tsx and card-sizes.cy.tsx do.

import { CATALOG } from "@jackioh/cards";
import type { ActionBody, MarketplaceView, PlayerView } from "@jackioh/shared";

import Game from "../../../apps/web/src/game/Game.tsx";
import { CatalogContext, lookupFromDefs } from "../../../apps/web/src/game/catalog.ts";
import { testid } from "../../../apps/web/src/game/contract.ts";
import { __resetSettingsForTests } from "../../../apps/web/src/settings/index.ts";
import { baseView, emptySide } from "../../../apps/web/src/test/fixtures.ts";
import { must } from "../../support/layout.ts";
import { ts } from "../../support/testids.ts";

const lookup = lookupFromDefs(CATALOG);

const REASON = "Zao Gao costs 60 Credits and you have 45";

/** Four lots, the second refused, so a phone lays two rows of two. */
const MARKET: MarketplaceView = {
  offers: [
    { offer: 0, defId: "core-008", price: 40, left: 2 },
    { offer: 1, defId: "core-080", radiant: true, price: 60, left: 1, reason: REASON },
    { offer: 2, defId: "core-005", price: 38, left: 1 },
    { offer: 3, defId: "core-002", price: 25, left: 3 },
  ],
  sales: [],
};

const BUYS: readonly ActionBody[] = [
  { type: "marketBuy", offer: 0 },
  { type: "marketBuy", offer: 2 },
  { type: "marketBuy", offer: 3 },
  { type: "endTurn" },
];

function view(): PlayerView {
  return baseView({
    you: emptySide("p1", { marketCredits: 45 }),
    marketplace: MARKET,
  });
}

function mountShop(): void {
  cy.mount(
    <CatalogContext.Provider value={lookup}>
      <Game view={view()} legal={BUYS} onAction={() => undefined} />
    </CatalogContext.Provider>,
  );
  cy.get(ts(testid.marketplace)).click();
  cy.get(ts(testid.marketplacePanel)).should("be.visible");
}

type Box = { readonly top: number; readonly left: number; readonly width: number; readonly height: number };

/** Every offer tile's box, against the offers grid's own box, so a scroll of the panel moves none. */
function tileBoxes(doc: Document): Box[] {
  const grid = must(doc.querySelector(".marketplace-offers"), "the offers grid");
  const origin = grid.getBoundingClientRect();
  return [...doc.querySelectorAll(".marketplace-offer")].map((tile) => {
    const box = tile.getBoundingClientRect();
    return {
      top: box.top - origin.top,
      left: box.left - origin.left,
      width: box.width,
      height: box.height,
    };
  });
}

/** Subpixel slack for edges the browser rounds, too small to hide a stretched row. */
const SLACK_PX = 1;

const SIZES = [
  { label: "phone", width: 390, height: 844, twoPerRow: true },
  { label: "desktop", width: 1280, height: 720, twoPerRow: false },
] as const;

describe("#9906 R3768000 the greyed Buy's reason moves no offer tile", () => {
  beforeEach(() => {
    __resetSettingsForTests();
  });

  for (const size of SIZES) {
    it(`R3768000 showing the reason moves no offer tile at ${size.label} ${size.width}x${size.height}`, () => {
      cy.viewport(size.width, size.height);
      mountShop();
      cy.get(".marketplace-offer").should("have.length", MARKET.offers.length);
      if (size.twoPerRow) {
        cy.document().should((doc) => {
          const boxes = tileBoxes(doc);
          const first = must(boxes[0], "the first lot");
          const second = must(boxes[1], "the second lot");
          const third = must(boxes[2], "the third lot");
          // Two lots a row: the first two share a row and the third starts the next one.
          expect(first.top, "the first lot's row").to.be.closeTo(second.top, SLACK_PX);
          expect(third.top, "the second row").to.be.greaterThan(second.top + second.height - SLACK_PX);
        });
      }
      const before: { boxes?: Box[] } = {};
      cy.document().then((doc) => {
        before.boxes = tileBoxes(doc);
      });
      cy.get(ts(testid.marketBuy(1))).click();
      // The reason is the engine's, word for word, with role="status", as Marketplace.test.tsx pins.
      cy.get(ts(testid.marketReason(1))).should("have.attr", "role", "status").and("have.text", REASON);
      cy.document().should((doc) => {
        const first = must(before.boxes, "the lots before the press");
        const after = tileBoxes(doc);
        expect(after.length, "lots drawn").to.equal(first.length);
        for (const [index, box] of after.entries()) {
          const was = must(first[index], `lot ${String(index)} before the press`);
          expect(box.top, `lot ${String(index)} top`).to.be.closeTo(was.top, SLACK_PX);
          expect(box.left, `lot ${String(index)} left`).to.be.closeTo(was.left, SLACK_PX);
          expect(box.width, `lot ${String(index)} width`).to.be.closeTo(was.width, SLACK_PX);
          expect(box.height, `lot ${String(index)} height`).to.be.closeTo(was.height, SLACK_PX);
        }
      });
    });
  }
});
