// #9906 (R3768000): a press on a greyed Buy shows the engine's reason word for word without moving any
// offer tile. The reason is an overlay just above its Buy, out of the grid's flow, so the row never stretches,
// on a phone's two-per-row layout or a desktop's, and it is seen whole in the shop's scroll box in every row. jsdom lays nothing out (Marketplace.test.tsx
// pins the words, the timing and `role="status"` there), so this mounts the shop in a browser at both widths
// and measures every tile's box before and after the press, and the reason's against the shop's, as finish-row.cy.tsx and card-sizes.cy.tsx do.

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

/** Four lots, so a phone lays two rows of two; each is refused, so any row's Buy can be pressed. */
const MARKET: MarketplaceView = {
  offers: [
    { offer: 0, defId: "core-008", price: 40, left: 2, reason: REASON },
    { offer: 1, defId: "core-080", radiant: true, price: 60, left: 1, reason: REASON },
    { offer: 2, defId: "core-005", price: 38, left: 1, reason: REASON },
    { offer: 3, defId: "core-002", price: 25, left: 3, reason: REASON },
  ],
  sales: [],
};

const LEGAL: readonly ActionBody[] = [{ type: "endTurn" }];

function view(): PlayerView {
  return baseView({
    you: emptySide("p1", { marketCredits: 45 }),
    marketplace: MARKET,
  });
}

function mountShop(): void {
  cy.mount(
    <CatalogContext.Provider value={lookup}>
      <Game view={view()} legal={LEGAL} onAction={() => undefined} />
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

/** Lots of the first row and of the last, on a phone; a desktop's four lots are one row. On its side a phone's
    shop is so short that a first-row Buy scrolls to its top, the reason's place above it out of sight. */
const CASES = [
  { label: "phone", width: 390, height: 844, twoPerRow: true, pressed: 1 },
  { label: "phone", width: 390, height: 844, twoPerRow: true, pressed: 3 },
  { label: "short phone", width: 360, height: 560, twoPerRow: true, pressed: 3 },
  { label: "phone on its side", width: 667, height: 375, twoPerRow: true, pressed: 1 },
  { label: "desktop", width: 1280, height: 720, twoPerRow: false, pressed: 1 },
] as const;

/** Where a press finds the Buy in the shop's scroll box: at its foot, or at its top with no room above. */
const SCROLLS = ["bottom", "top"] as const;

/** The reason lies whole inside the shop's visible box (inside its borders), and nothing is drawn over it. */
function expectSeenWhole(doc: Document, offer: number): void {
  const reason = must(doc.querySelector(ts(testid.marketReason(offer))), "the reason");
  const panel = must(doc.querySelector(ts(testid.marketplacePanel)), "the shop");
  const line = reason.getBoundingClientRect();
  const outer = panel.getBoundingClientRect();
  const top = outer.top + panel.clientTop;
  const left = outer.left + panel.clientLeft;
  expect(line.height, "the reason's height").to.be.greaterThan(0);
  expect(line.top, "the reason's top").to.be.at.least(top - SLACK_PX);
  expect(line.bottom, "the reason's foot").to.be.at.most(top + panel.clientHeight + SLACK_PX);
  expect(line.left, "the reason's left").to.be.at.least(left - SLACK_PX);
  expect(line.right, "the reason's right").to.be.at.most(left + panel.clientWidth + SLACK_PX);
  const middle = (line.left + line.right) / 2;
  for (const y of [line.top + 2, (line.top + line.bottom) / 2, line.bottom - 2]) {
    expect(doc.elementFromPoint(middle, y), `what is drawn at ${String(y)}`).to.equal(reason);
  }
}

describe("#9906 R3768000 the greyed Buy's reason moves no offer tile and is seen whole", () => {
  beforeEach(() => {
    __resetSettingsForTests();
  });

  for (const { size, scroll } of CASES.flatMap((size) => SCROLLS.map((scroll) => ({ size, scroll })))) {
    it(`R3768000 lot ${size.pressed}'s reason moves no offer tile and is seen whole at ${size.label} ${size.width}x${size.height}, its Buy at the shop's ${scroll}`, () => {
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
      cy.get(ts(testid.marketBuy(size.pressed))).click({ scrollBehavior: scroll });
      // The reason is the engine's, word for word, with role="status", as Marketplace.test.tsx pins.
      cy.get(ts(testid.marketReason(size.pressed))).should("have.attr", "role", "status").and("have.text", REASON);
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
        expectSeenWhole(doc, size.pressed);
      });
    });
  }
});
