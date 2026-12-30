// R1580000: the Shop screen fits one screen. jsdom cannot measure layout, so this mounts the route in
// a browser, its reads served from fixtures: at 360, 390 and 1280 px nothing is wider than the viewport
// and only the body scrolls. The pack opening still covers the window, from a portal on the body.

import type { ReactElement } from "react";
import {
  collectionOf,
  cosmeticPacksFull,
  cosmeticPacksInfo,
  openedCosmeticPack,
  ownedCosmeticsOf,
  shopInfo,
  tokenBars,
  walletInfo,
} from "../../../apps/web/src/shop/fixtures.ts";
import { packsInfo } from "../../../apps/web/src/packs/fixtures.ts";
import type { BoughtCosmeticsResponse } from "../../../apps/web/src/net/api.ts";
import { packTestid } from "../../../apps/web/src/packs/packs.ts";
import ShopRoute, { shopRouteTestid } from "../../../apps/web/src/routes/shop.tsx";
import { grantTestid } from "../../../apps/web/src/economy/GrantReveal.tsx";
import { packRows, shopPacks, shopTestid } from "../../../apps/web/src/shop/shop.ts";
import { jlorePillTestid } from "../../../apps/web/src/economy/JlorePill.tsx";
import { clearSession, writeSession } from "../../../apps/web/src/net/session.ts";
import { featuredHeroTestid } from "../../../apps/web/src/shop/FeaturedHero.tsx";
import { storefrontTopBarTestid } from "../../../apps/web/src/shop/StorefrontTopBar.tsx";
import { newestShippedSet } from "../../../apps/web/src/wire/catalog.ts";
import { resetTrayForTests } from "../../../apps/web/src/packs/HeldPacksTray.tsx";
import {
  COSMETIC_CHASE_GRID,
  NAV_BACK,
  PACKS_TRAY_ENTRY,
  SHOP_ASK,
  SHOP_BOUGHT,
  SHOP_CANCEL,
  SHOP_CATEGORY_COSMETICS,
  SHOP_CATEGORY_FEATURED,
  SHOP_CATEGORY_PACKS,
  SHOP_CATEGORY_TOKENS,
  SHOP_CONFIRM,
  SHOP_DETAIL,
  SHOP_DETAIL_OBJECT,
  SHOP_DETAIL_ODDS,
  SHOP_GRID,
  SHOP_KEEP_SHOPPING,
  SHOP_QTY,
  SHOP_STOREFRONT,
  SHOP_TOTAL,
  TOKEN_CARD_CARD,
  TOKEN_COSMETIC_CARD,
  packsStackId,
  shopBuyId,
  shopHeldId,
  shopPriceId,
  shopTileId,
  ts as byTestid,
} from "../../support/testids.ts";
import { resetLocaleForTests, setLocaleForTests, useLocale } from "../../../apps/web/src/i18n/i18n.ts";
import { speakStretched } from "../../../apps/web/src/test/stretched.ts";
import { SHOTS, evidenceShot } from "../../support/evidence.ts";
import { expectNoHorizontalOverflow, expectNoPageScroll, running } from "../../support/layout.ts";
import { expectRoomInStretched } from "../../support/room.ts";

const VIEWPORTS = [
  { width: 360, height: 740 },
  { width: 390, height: 844 },
  { width: 1280, height: 800 },
] as const;

/** #1999: the two phones, portrait. */
const PHONES = [
  { width: 375, height: 667 },
  { width: 360, height: 640 },
] as const;

/** #6203: a desktop, where the bars are drawn over the middle of the Shop's top bar. */
const DESKTOP = { width: 1280, height: 800 } as const;
/** #6203: the sizes the bars are measured against the Shop's top bar at. */
const OPENING_VIEWPORTS = [...PHONES, DESKTOP] as const;


/** A browser rounds a fixed box's edges to a device pixel. */
const EDGE_TOLERANCE_PX = 1;
/** #1999: a compact HUD takes at most this share of a phone's height. */
const HUD_MAX_SHARE = 0.1;

/** The storefront's top bar: BackLink's `nav.screen-nav` (routes/nav.tsx), with Back, the title, the badge and the Jlore pill. */
const TOP_BAR = `${byTestid(SHOP_STOREFRONT)} > nav.screen-nav`;

/** Gary's bundle bought whole, at the fixture's price. */
function boughtBundle(): BoughtCosmeticsResponse {
  const { jlore, bundles } = shopInfo();
  const { pieces, price } = bundles[0]!;
  return { granted: pieces.map((piece) => piece.cosmeticId), jlore: jlore - price };
}

/** Answers each read the screen makes; other requests go on to the network. */
function serveFixtures(over: { wallet?: unknown; buy?: unknown; shardFull?: boolean } = {}): void {
  const bodies: Record<string, unknown> = {
    "/api/packs": packsInfo(),
    "/api/wallet": over.wallet ?? walletInfo(),
    "/api/tokens": tokenBars(),
    "/api/collection": collectionOf(),
    "/api/cosmetics": ownedCosmeticsOf(),
    "/api/cosmetic-packs": over.shardFull === true ? cosmeticPacksFull() : cosmeticPacksInfo(),
    "/api/cosmetic-packs/open": openedCosmeticPack(),
    "/api/shop": shopInfo(),
    "/api/shop/bundle": boughtBundle(),
  };
  if (over.buy !== undefined) bodies["/api/packs/buy"] = over.buy;
  cy.window({ log: false }).then((win) => {
    const passThrough = win.fetch.bind(win);
    cy.stub(win, "fetch").callsFake((input: RequestInfo | URL, init?: RequestInit) => {
      const url = input instanceof win.Request ? input.url : String(input);
      const body = bodies[new URL(url, win.location.href).pathname];
      if (body === undefined) return passThrough(input, init);
      return Promise.resolve(
        new win.Response(JSON.stringify(body), { status: 200, headers: { "content-type": "application/json" } }),
      );
    });
  });
}

/** #6203: what a tap at the middle of `control` lands on: the control or something in it, not a box drawn over it. */
function expectTappable(control: Element, what: string): void {
  const box = control.getBoundingClientRect();
  const hit = control.ownerDocument.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
  expect(hit !== null && control.contains(hit), `a tap on ${what} lands on it, not on a box over it`).to.eq(true);
}

/** #6203: the reveal's scene covers the window until the player moves on; Skip ends it, and the bars stay. */
function skipGrantScene(): void {
  cy.get(byTestid(grantTestid.skip)).click();
  cy.get(byTestid(grantTestid.scene)).should("not.exist");
}

/** One category tab, opened from wherever the storefront stands. */
function openCategory(tab: string): void {
  cy.get(byTestid(tab)).click();
}

/** The Featured tab has read: the hero names its pack and price, the badge holds the packs, and the foot links out. */
function waitForFeatured(): void {
  cy.get(byTestid(SHOP_STOREFRONT)).should("exist");
  // A previous test's tab press stays in the address; open Featured again, which is a no-op when there.
  openCategory(SHOP_CATEGORY_FEATURED);
  cy.get(byTestid(SHOP_CATEGORY_FEATURED)).should("have.attr", "aria-selected", "true");
  cy.get(byTestid(storefrontTopBarTestid.badge)).should("exist");
  cy.get(byTestid(featuredHeroTestid.name)).should("exist");
  cy.get(byTestid(featuredHeroTestid.price)).should("contain.text", "Jlore");
  cy.get(byTestid(featuredHeroTestid.buy(newestShippedSet()))).should("exist");
  // R1665000: the odds and the pity are on /purchases; the Shop's foot links there.
  cy.get(byTestid(shopRouteTestid.purchases)).should("exist");
}

/** Each mount starts with the tray closed: the store outlives a mount, but not this reset. */
beforeEach(() => {
  resetTrayForTests();
});

/** The Card Packs tab has read: the Shop's wallet and shelf, and the tray with Core brought forward. */
function waitForPacks(): void {
  openCategory(SHOP_CATEGORY_PACKS);
  cy.get(byTestid(shopTestid.wallet)).should("contain.text", "Jlore");
  cy.get(byTestid(PACKS_TRAY_ENTRY)).click();
  cy.get(byTestid(packsStackId("Core"))).click();
  cy.get(byTestid(packTestid.open("Core"))).should("exist");
  cy.get(byTestid(shopTestid.panel)).should("exist");
}

/** The Cosmetics tab has read: the cosmetic packs panel and its unopened count. */
function waitForCosmetics(): void {
  openCategory(SHOP_CATEGORY_COSMETICS);
  cy.get(byTestid(shopTestid.packsPanel)).should("exist");
  cy.get(byTestid(shopTestid.unopened)).should("exist");
}

/** The Tokens tab has read: the token bars. */
function waitForTokens(): void {
  openCategory(SHOP_CATEGORY_TOKENS);
  cy.get(byTestid(shopTestid.cardBar)).should("exist");
}

describe("R1580000 the Shop fits one screen", () => {
  for (const viewport of VIEWPORTS) {
    const size = `${String(viewport.width)}x${String(viewport.height)}`;

    it(`R1580000 the Shop fits one screen at ${size}`, () => {
      cy.viewport(viewport.width, viewport.height);
      serveFixtures();
      cy.mount(<ShopRoute token="token-1" />);

      waitForFeatured();
      waitForPacks();
      waitForCosmetics();
      waitForTokens();
      openCategory(SHOP_CATEGORY_PACKS);
      cy.get(byTestid(shopTestid.body)).should("have.css", "overflow-y", "auto");
      cy.get(byTestid(shopTestid.body)).should("have.css", "overflow-x", "hidden");
      expectNoHorizontalOverflow(viewport);
      expectNoPageScroll(viewport);
    });

    it(`R1580000 the pack opening covers the screen at ${size}`, () => {
      cy.viewport(viewport.width, viewport.height);
      serveFixtures();
      cy.mount(<ShopRoute token="token-1" />);

      waitForPacks();
      cy.get(byTestid(packTestid.open("Core"))).click();
      cy.window({ log: false }).then((win) => {
        cy.get(byTestid(packTestid.scene)).should(($scene) => {
          const rect = $scene[0]?.getBoundingClientRect();
          expect(rect, "the scene is drawn").to.not.eq(undefined);
          if (rect === undefined) return;
          expect(rect.left, "its left edge").to.be.closeTo(0, EDGE_TOLERANCE_PX);
          expect(rect.top, "its top edge").to.be.closeTo(0, EDGE_TOLERANCE_PX);
          expect(rect.width, `its width over ${size}`).to.be.closeTo(win.innerWidth, EDGE_TOLERANCE_PX);
          expect(rect.height, `its height over ${size}`).to.be.closeTo(win.innerHeight, EDGE_TOLERANCE_PX);
        });
      });
    });
  }
});

/** #5819: the grid and the detail at a desktop and a phone size. */
const GRID_VIEWPORTS = [
  { width: 1280, height: 800 },
  { width: 390, height: 844 },
] as const;

describe("#5819 the Card Packs grid and its product detail", () => {
  for (const viewport of GRID_VIEWPORTS) {
    const size = `${String(viewport.width)}x${String(viewport.height)}`;
    const phone = viewport.width <= 600;

    it(`#5819 the grid shows one tile per shipped pack kind at ${size}`, () => {
      cy.viewport(viewport.width, viewport.height);
      serveFixtures();
      cy.mount(<ShopRoute token="token-1" />);

      waitForPacks();
      cy.get(byTestid(SHOP_GRID)).should("exist");
      for (const pack of shopPacks()) {
        cy.get(byTestid(shopTileId(pack))).should("have.attr", "type", "button");
        cy.get(byTestid(shopPriceId(pack))).should("contain.text", `${String(packsInfo().price)} Jlore`);
      }
      for (const entry of packsInfo().unopened) {
        cy.get(byTestid(shopHeldId(entry.pack))).should("contain.text", `${String(entry.count)} owned`);
      }
      expectNoHorizontalOverflow(viewport);
    });

    it(`#5819 tapping a tile opens its product detail at ${size}`, () => {
      cy.viewport(viewport.width, viewport.height);
      serveFixtures();
      cy.mount(<ShopRoute token="token-1" />);

      waitForPacks();
      cy.get(byTestid(shopTileId("Core"))).click();
      cy.get(byTestid(SHOP_DETAIL)).should("exist");
      cy.get(byTestid(SHOP_DETAIL_OBJECT)).should("exist");
      cy.get(byTestid(SHOP_DETAIL)).should(
        "contain.text",
        `${String(packsInfo().slots)} cards, at least one Rare or better`,
      );
      cy.get(byTestid(SHOP_DETAIL_ODDS)).should("exist");
      cy.get(byTestid(SHOP_QTY)).should("have.text", "1");
      cy.get(byTestid(SHOP_TOTAL)).should("contain.text", `${String(packsInfo().price)} Jlore`);
      if (phone) {
        cy.get(byTestid(SHOP_DETAIL)).closest("[data-sheet]").should("exist");
      } else {
        cy.get(byTestid(SHOP_DETAIL)).closest("[data-sheet]").should("not.exist");
      }
      expectNoHorizontalOverflow(viewport);
    });

    it(`#5819 the detail's Buy asks first at ${size}`, () => {
      cy.viewport(viewport.width, viewport.height);
      serveFixtures({ wallet: { jlore: 250 }, buy: { pack: "Core", jlore: 150, unopened: 3 } });
      // Another account than the earlier tests': its reads are fresh, not their kept 37 Jlore.
      cy.mount(<ShopRoute token="token-ask" />);

      waitForPacks();
      cy.get(byTestid(shopTestid.wallet)).should("contain.text", "250 Jlore");
      cy.get(byTestid(shopTileId("Core"))).click();
      cy.get(byTestid(shopBuyId("Core"))).click();
      cy.get(byTestid(SHOP_ASK)).should("exist");
      cy.get(byTestid(SHOP_CANCEL)).click();
      cy.get(byTestid(SHOP_ASK)).should("not.exist");
      cy.get(byTestid(shopBuyId("Core"))).click();
      cy.get(byTestid(SHOP_CONFIRM)).click();
      cy.get(byTestid(SHOP_BOUGHT)).should("exist");
      cy.get(byTestid(SHOP_KEEP_SHOPPING)).click();
      cy.get(byTestid(SHOP_DETAIL)).should("not.exist");
      expectNoHorizontalOverflow(viewport);
    });
  }
});

describe("#1999 a cosmetic pack opening on a phone", () => {
  for (const viewport of PHONES) {
    const size = `${String(viewport.width)}x${String(viewport.height)}`;

    it(`the Shop's body starts below the opening's compact HUD at ${size}`, () => {
      cy.viewport(viewport.width, viewport.height);
      serveFixtures();
      cy.mount(<ShopRoute token="token-1" />);

      waitForCosmetics();
      cy.get(byTestid(shopTestid.open)).click();
      cy.get(byTestid(shopTestid.reveal)).should("exist");
      cy.get(byTestid(shopTestid.openingBars)).should(($hud) => {
        const hud = $hud[0]!.getBoundingClientRect();
        const body = $hud[0]!.ownerDocument.querySelector(byTestid(shopTestid.body))!.getBoundingClientRect();
        expect(hud.height, `the HUD's height at ${size}`).to.be.at.most(viewport.height * HUD_MAX_SHARE);
        expect(body.top, `the body's top under the HUD's bottom at ${size}`).to.be.at.least(hud.bottom - EDGE_TOLERANCE_PX);
      });
      // The reveal fills the Chase Shard bar, whose burst rides past its end: the body clips it and
      // scrolls only up and down.
      cy.get(byTestid(shopTestid.body)).should("have.css", "overflow-x", "hidden");
      expectNoHorizontalOverflow(viewport);
    });
  }
});

describe("#6203 a cosmetic pack opening's token bars and the Shop's top bar", () => {
  for (const viewport of OPENING_VIEWPORTS) {
    const size = `${String(viewport.width)}x${String(viewport.height)}`;

    it(`the top bar starts below the token bars, and Back and the badge can be tapped, at ${size}`, () => {
      cy.viewport(viewport.width, viewport.height);
      serveFixtures();
      cy.mount(<ShopRoute token="token-1" />);

      waitForCosmetics();
      cy.get(byTestid(shopTestid.open)).click();
      cy.get(byTestid(shopTestid.reveal)).should("exist");
      cy.get(byTestid(shopTestid.openingBars)).should(($hud) => {
        const hud = $hud[0]!.getBoundingClientRect();
        const bar = $hud[0]!.ownerDocument.querySelector(TOP_BAR)!.getBoundingClientRect();
        expect(bar.top, `the top bar's top under the token bars' bottom at ${size}`).to.be.at.least(hud.bottom - EDGE_TOLERANCE_PX);
      });
      skipGrantScene();
      cy.get(byTestid(shopTestid.openingBars)).should("exist");
      cy.get(byTestid(NAV_BACK)).should(($back) => {
        expectTappable($back[0]!, `Back at ${size}`);
      });
      cy.get(byTestid(storefrontTopBarTestid.badge)).should(($badge) => {
        expectTappable($badge[0]!, `the held-packs badge at ${size}`);
      });
      expectNoHorizontalOverflow(viewport);
      expectNoPageScroll(viewport);
    });

    it(`the room above the top bar goes when the Card Packs tab shows at ${size}`, () => {
      cy.viewport(viewport.width, viewport.height);
      serveFixtures();
      cy.mount(<ShopRoute token="token-1" />);

      waitForCosmetics();
      let restTop = 0;
      cy.get(TOP_BAR).then(($bar) => {
        restTop = $bar[0]!.getBoundingClientRect().top;
      });
      cy.get(byTestid(shopTestid.open)).click();
      cy.get(byTestid(shopTestid.openingBars)).should(($hud) => {
        const top = $hud[0]!.ownerDocument.querySelector(TOP_BAR)!.getBoundingClientRect().top;
        expect(top, `the top bar moved down for the token bars at ${size}`).to.be.greaterThan(restTop + EDGE_TOLERANCE_PX);
      });
      skipGrantScene();
      openCategory(SHOP_CATEGORY_PACKS);
      cy.get(TOP_BAR).should(($bar) => {
        expect($bar[0]!.getBoundingClientRect().top, `the top bar's top with no bars on screen at ${size}`).to.be.closeTo(
          restTop,
          EDGE_TOLERANCE_PX,
        );
      });
    });
  }
});

describe("#5821 the Cosmetics and Tokens categories as storefront sections", () => {
  for (const viewport of GRID_VIEWPORTS) {
    const size = `${String(viewport.width)}x${String(viewport.height)}`;

    it(`#5821 the Cosmetics section shows its held pack and the Chase Shard banner at ${size}`, () => {
      cy.viewport(viewport.width, viewport.height);
      serveFixtures();
      cy.mount(<ShopRoute token="token-1" />);

      waitForCosmetics();
      cy.get(byTestid(shopTestid.cosmeticPackObject)).should("be.visible");
      cy.get(byTestid(shopTestid.open)).should("be.visible");
      cy.get(byTestid(shopTestid.shardBar)).should("be.visible");
      cy.get(byTestid(shopTestid.body)).should("have.css", "overflow-x", "hidden");
      expectNoHorizontalOverflow(viewport);
      expectNoPageScroll(viewport);
    });

    it(`#5821 a full Chase Shard bar shows its chases as a grid of tiles at ${size}`, () => {
      cy.viewport(viewport.width, viewport.height);
      serveFixtures({ shardFull: true });
      cy.mount(<ShopRoute token="token-1" />);

      waitForCosmetics();
      cy.get(byTestid(COSMETIC_CHASE_GRID)).should("be.visible");
      cy.get(byTestid(COSMETIC_CHASE_GRID)).should("have.css", "display", "grid");
      cy.get(byTestid(COSMETIC_CHASE_GRID)).find("button").should("have.length.at.least", 1);
      cy.get(byTestid(shopTestid.body)).should("have.css", "overflow-x", "hidden");
      expectNoHorizontalOverflow(viewport);
      expectNoPageScroll(viewport);
    });

    it(`#5821 the Tokens section shows two cards, each with its link to the Collection at ${size}`, () => {
      cy.viewport(viewport.width, viewport.height);
      serveFixtures();
      cy.mount(<ShopRoute token="token-1" />);

      waitForTokens();
      cy.get(byTestid(TOKEN_CARD_CARD)).should("be.visible");
      cy.get(byTestid(TOKEN_COSMETIC_CARD)).should("be.visible");
      cy.get(byTestid(shopTestid.cosmeticSpend)).should("have.attr", "href", "/collection?section=cosmetics");
      cy.get(byTestid(shopTestid.body)).should("have.css", "overflow-x", "hidden");
      expectNoHorizontalOverflow(viewport);
      expectNoPageScroll(viewport);
    });
  }
});

// R10187000: the cabinet. Its frame, rail and foot are measured across the sections, on a desktop, a phone and the
// narrowest phone; the tests behind `SHOTS` take the pull request's pictures and, with `--config video=true`, its film.
const CABINET_VIEWPORTS = [
  { width: 1280, height: 800 },
  { width: 390, height: 844 },
  { width: 320, height: 640 },
] as const;
/** A phone on its side, where the page scrolls (R1581000). */
const SIDEWAYS = { width: 740, height: 360 } as const;
/** R2122000 (index.css's --hit-min). */
const HIT_MIN_PX = 44;
/** The least a pack stands out of its tile by. */
const OVERHANG_MIN_PX = 16;
/** The room left over a pack scrolled to, so that what stands over it on the cloth is in view with it. */
const SCROLL_ROOM_PX = 80;
/** Long enough on each section to read it in the film. */
const FILM_HOLD_MS = 900;

/** The top bar reads its balance for a signed-in player alone. */
const CABINET_SESSION = { accessToken: "token-cabinet" };

const CABINET_TABS = [SHOP_CATEGORY_FEATURED, SHOP_CATEGORY_PACKS, SHOP_CATEGORY_COSMETICS, SHOP_CATEGORY_TOKENS] as const;

/** The parts of the cabinet that stand still, by name. */
const CABINET_PARTS = {
  "the frame": byTestid(SHOP_STOREFRONT),
  "the title plate": TOP_BAR,
  "the rail": `${byTestid(SHOP_STOREFRONT)} [role="tablist"]`,
  "the cloth": byTestid(shopTestid.body),
  "the foot": ".storefront-foot",
} as const;

function cabinetBoxes(doc: Document): Record<string, number[]> {
  return Object.fromEntries(
    Object.entries(CABINET_PARTS).map(([name, selector]) => {
      const box = doc.querySelector(selector)!.getBoundingClientRect();
      return [name, [box.left, box.top, box.width, box.height]];
    }),
  );
}

/** Every animation on the cabinet has ended: the section is whole. */
function settledCabinet(): void {
  cy.get(byTestid(SHOP_STOREFRONT)).should(($root) => {
    expect(running($root[0]!), "nothing moves").to.eq(false);
  });
}

/** Mounts the Shop signed in, so that the top bar's Jlore pill reads its balance. */
function mountCabinet(viewport: { width: number; height: number }): void {
  cy.viewport(viewport.width, viewport.height);
  serveFixtures({ wallet: { jlore: 250 } });
  cy.then(() => {
    writeSession(CABINET_SESSION);
  });
  cy.mount(<ShopRoute token={CABINET_SESSION.accessToken} />);
  waitForFeatured();
}

describe("R10187000 the Shop is one framed cabinet", () => {
  afterEach(() => {
    clearSession();
  });

  for (const viewport of CABINET_VIEWPORTS) {
    const size = `${String(viewport.width)}x${String(viewport.height)}`;

    it(`R10187000 the frame, the rail and the foot stand still from section to section at ${size}`, () => {
      mountCabinet(viewport);
      let first: Record<string, number[]> = {};
      cy.document().then((doc) => {
        first = cabinetBoxes(doc);
      });
      for (const tab of CABINET_TABS) {
        openCategory(tab);
        cy.get(byTestid(tab)).should("have.attr", "aria-selected", "true");
        cy.document().should((doc) => {
          expect(cabinetBoxes(doc), tab).to.deep.eq(first);
        });
      }
      expectNoHorizontalOverflow(viewport);
      expectNoPageScroll(viewport);
    });

    it(`R10187000 a pack breaks its tile's top edge and is not cut at ${size}`, () => {
      mountCabinet(viewport);
      waitForPacks();
      for (const { packs } of packRows()) {
        for (const pack of packs) {
          cy.get(byTestid(shopTestid.packObject(pack))).scrollIntoView({ offset: { top: -SCROLL_ROOM_PX, left: 0 } });
          cy.get(byTestid(shopTestid.packObject(pack))).should(($pack) => {
            const box = $pack[0]!.getBoundingClientRect();
            const tile = $pack[0]!.closest("button")!.getBoundingClientRect();
            const cloth = $pack[0]!.ownerDocument.querySelector(byTestid(shopTestid.body))!.getBoundingClientRect();
            expect(tile.top - box.top, `${pack} stands out of its tile`).to.be.at.least(OVERHANG_MIN_PX);
            expect(box.top, `${pack}'s top is on the cloth`).to.be.at.least(cloth.top);
            // The part that stands out is the pack's, not a neighbor's or the row's above, and presses the tile.
            const hit = $pack[0]!.ownerDocument.elementFromPoint(box.left + box.width / 2, box.top + 2);
            expect(hit?.closest("button")?.getAttribute("data-testid"), `${pack}'s top edge`).to.eq(shopTestid.tile(pack));
          });
        }
      }
      openCategory(SHOP_CATEGORY_FEATURED);
      cy.get(`${byTestid(featuredHeroTestid.hero)} > .pack-object`).should(($pack) => {
        const top = $pack[0]!.getBoundingClientRect().top;
        const cloth = $pack[0]!.ownerDocument.querySelector(byTestid(shopTestid.body))!.getBoundingClientRect();
        expect($pack[0]!.parentElement!.getBoundingClientRect().top - top, "the hero stands out").to.be.at.least(OVERHANG_MIN_PX);
        expect(top, "the hero's top is on the cloth").to.be.at.least(cloth.top);
      });
    });

    it(`R10187000 the medallions fit the row and clear 44 px at ${size}`, () => {
      mountCabinet(viewport);
      cy.get(CABINET_PARTS["the rail"]).should(($rail) => {
        const rail = $rail[0]!;
        expect(rail.scrollWidth, "no sideways scroll").to.be.at.most(rail.clientWidth);
        expect(rail.scrollHeight, "no scroll down").to.be.at.most(rail.clientHeight);
        const box = rail.getBoundingClientRect();
        for (const tab of rail.querySelectorAll<HTMLElement>('[role="tab"]')) {
          const name = tab.textContent ?? "";
          const own = tab.getBoundingClientRect();
          expect(Math.min(own.width, own.height), name).to.be.at.least(HIT_MIN_PX);
          expect(own.right, `${name} ends in the row`).to.be.at.most(box.right + EDGE_TOLERANCE_PX);
          expect(tab.scrollWidth, `${name} is whole`).to.be.at.most(tab.clientWidth);
          const word = tab.querySelector<HTMLElement>(".shop-medallion__word")!;
          expect(Number.parseFloat(getComputedStyle(word).fontSize), `${name}'s size`).to.be.at.least(14);
        }
      });
    });
  }

  for (const viewport of [...CABINET_VIEWPORTS, SIDEWAYS]) {
    const size = `${String(viewport.width)}x${String(viewport.height)}`;

    it(`R10187000 the balance stays in view with Card packs scrolled to its end at ${size}`, () => {
      mountCabinet(viewport);
      waitForPacks();
      const last = packRows().at(-1)!.packs.at(-1)!;
      cy.get(byTestid(shopTileId(last))).scrollIntoView();
      cy.get(byTestid(jlorePillTestid)).should(($pill) => {
        const box = $pill[0]!.getBoundingClientRect();
        expect($pill.text(), "the balance").to.eq("250");
        expect(box.top, "its top").to.be.at.least(0);
        expect(box.bottom, "its bottom").to.be.at.most(viewport.height);
        expectTappable($pill[0]!, `the balance at ${size}`);
      });
    });
  }

  it("R10187000 a phone on its side leaves a cosmetic opening's bars uncovered by the title plate", () => {
    mountCabinet(SIDEWAYS);
    cy.get(TOP_BAR).should("have.css", "position", "sticky");
    waitForCosmetics();
    cy.get(byTestid(shopTestid.open)).click();
    cy.get(byTestid(shopTestid.openingBars)).should("exist");
    cy.get(TOP_BAR).should("have.css", "position", "static");
  });

  if (SHOTS) {
    for (const [device, viewport] of [["desktop", CABINET_VIEWPORTS[0]], ["phone", CABINET_VIEWPORTS[1]]] as const) {
      it(`R10187000 pictures of every section on a ${device}`, () => {
        mountCabinet(viewport);
        for (const tab of CABINET_TABS) {
          openCategory(tab);
          settledCabinet();
          evidenceShot(`shop-cabinet/${device}-${tab}`, { capture: "viewport" });
        }
        openCategory(SHOP_CATEGORY_PACKS);
        cy.get(byTestid(shopTestid.row("Stinkyscape"))).scrollIntoView({ offset: { top: -SCROLL_ROOM_PX, left: 0 } });
        evidenceShot(`shop-cabinet/${device}-packs-family`, { capture: "viewport" });
      });

      it(`R10187000 changing between the sections on a ${device}`, () => {
        mountCabinet(viewport);
        for (const tab of [...CABINET_TABS, ...CABINET_TABS]) {
          openCategory(tab);
          let shown = 0;
          cy.then(() => {
            shown = performance.now();
          });
          cy.get(byTestid(tab)).should(() => {
            expect(performance.now() - shown, "the section's time in the film").to.be.at.least(FILM_HOLD_MS);
          });
        }
      });
    }
  }
});

/** R10188000: opens Core's page from a wallet of `jlore`; a buy answers with one pack gone. */
function openStage(viewport: { width: number; height: number }, account: string): void {
  const price = packsInfo().price;
  cy.viewport(viewport.width, viewport.height);
  serveFixtures({ wallet: { jlore: 10 * price }, buy: { pack: "Core", jlore: 5 * price, unopened: 5 } });
  cy.mount(<ShopRoute token={account} />);
  waitForPacks();
  cy.get(byTestid(shopTileId("Core"))).click();
  cy.get(byTestid(shopTestid.stage)).should("exist");
}

describe("R10188000 the pack's page shows the packs on a stage", () => {
  for (const viewport of CABINET_VIEWPORTS) {
    const size = `${String(viewport.width)}x${String(viewport.height)}`;

    it(`R10188000 five packs fit the stage and Buy stays in reach at ${size}`, () => {
      openStage(viewport, `token-stage-${size}`);
      cy.get(byTestid(shopTestid.quick(5))).click();
      cy.get(byTestid(shopTestid.stage)).should(($stage) => {
        const root = $stage[0]!;
        expect(running(root), "the drop has ended").to.eq(false);
        const stage = root.getBoundingClientRect();
        const packs = [...root.querySelectorAll<HTMLElement>(".pack-object")];
        expect(packs, "the packs drawn").to.have.length(5);
        for (const pack of packs) {
          const box = pack.getBoundingClientRect();
          expect(box.left, "a pack's left side").to.be.at.least(stage.left - EDGE_TOLERANCE_PX);
          expect(box.right, "a pack's right side").to.be.at.most(stage.right + EDGE_TOLERANCE_PX);
          expect(box.bottom, "a pack's foot").to.be.at.most(stage.bottom + EDGE_TOLERANCE_PX);
        }
        const dialog = root.closest<HTMLElement>(".dialog")!;
        expect(dialog.scrollWidth, "no sideways overflow in the page").to.be.at.most(dialog.clientWidth);
      });
      expectNoHorizontalOverflow(viewport);
      cy.get(byTestid(shopBuyId("Core"))).scrollIntoView();
      cy.get(byTestid(shopBuyId("Core"))).should(($buy) => {
        expectTappable($buy[0]!, `Buy at ${size}`);
      });
    });
  }

  if (SHOTS) {
    for (const [device, viewport] of [["desktop", CABINET_VIEWPORTS[0]], ["phone", CABINET_VIEWPORTS[1]]] as const) {
      it(`R10188000 choosing an amount and buying on a ${device}`, () => {
        openStage(viewport, `token-stage-film-${device}`);
        const hold = (): void => {
          let shown = 0;
          cy.then(() => {
            shown = performance.now();
          });
          cy.get(byTestid(shopTestid.stage)).should(() => {
            expect(performance.now() - shown, "the step's time in the film").to.be.at.least(FILM_HOLD_MS);
          });
        };
        hold();
        for (const id of [shopTestid.inc, shopTestid.inc, shopTestid.dec, shopTestid.quick(10), shopTestid.quick(1), shopTestid.quick(5)]) {
          cy.get(byTestid(id)).click();
          hold();
        }
        evidenceShot(`shop-stage/${device}-five`, { capture: "viewport" });
        cy.get(byTestid(shopBuyId("Core"))).click();
        hold();
        cy.get(byTestid(SHOP_CONFIRM)).click();
        cy.get(byTestid(SHOP_BOUGHT)).should("exist");
        hold();
      });
    }
  }
});

// R9598000: each tab, a pack's detail and the question before a purchase, in words about a third longer than English.
/**
 * The Shop under a root that draws again with the language, as the app's does. Another account than the earlier tests', as
 * above: it can pay, so the question before a purchase opens.
 */
function SpokenShop(): ReactElement {
  useLocale();
  return <ShopRoute token="token-stretched" />;
}

describe("R9598000 the Shop in a longer language", () => {
  afterEach(() => {
    resetLocaleForTests();
  });

  for (const viewport of GRID_VIEWPORTS) {
    const size = `${String(viewport.width)}x${String(viewport.height)}`;
    const device = viewport.width <= 600 ? "phone" : "desktop";

    it(`R9598000 the stretched language fits on a ${device} at ${size}`, () => {
      cy.viewport(viewport.width, viewport.height);
      serveFixtures({ wallet: { jlore: 250 } });
      cy.mount(<SpokenShop />);
      const holds = (what: string, selector = byTestid(SHOP_STOREFRONT)): void => {
        expectRoomInStretched(selector, speakStretched);
        expectNoHorizontalOverflow(viewport);
        evidenceShot(`languages/stretched-shop-${what}-${device}`, { capture: "viewport" });
        cy.then(() => {
          setLocaleForTests("en", {});
        });
      };
      waitForFeatured();
      holds("featured");
      openCategory(SHOP_CATEGORY_COSMETICS);
      cy.get(byTestid(shopTestid.packsPanel)).should("exist");
      holds("cosmetics");
      openCategory(SHOP_CATEGORY_TOKENS);
      cy.get(byTestid(shopTestid.cardBar)).should("exist");
      holds("tokens");
      openCategory(SHOP_CATEGORY_PACKS);
      cy.get(byTestid(SHOP_GRID)).should("exist");
      holds("packs");
      cy.get(byTestid(shopTileId("Core"))).click();
      cy.get(byTestid(SHOP_DETAIL)).should("exist");
      holds("detail", byTestid(SHOP_DETAIL));
      cy.get(byTestid(shopBuyId("Core"))).click();
      cy.get(byTestid(SHOP_ASK)).should("exist");
      holds("ask", byTestid(SHOP_ASK));
    });
  }
});

/** R10042001, R10042002: Featured, read, with the cosmetics under the pack. */
function mountOffers(viewport: { width: number; height: number }, account: string): void {
  cy.viewport(viewport.width, viewport.height);
  serveFixtures({ wallet: { jlore: shopInfo().jlore } });
  cy.mount(<ShopRoute token={account} />);
  waitForFeatured();
  cy.get(byTestid(shopTestid.featuredCosmetics)).should("exist");
}

/** Every offer's picture drawn: a hero's waits for the engine's package. */
function offerArtDrawn(): void {
  cy.get(`${byTestid(shopTestid.offer("portrait-yile"))} .shop-offer__art img, ${byTestid(shopTestid.offer("portrait-yile"))} .shop-offer__art svg`).should("exist");
}

describe("R10042001 the featured cosmetics and the hero bundles", () => {
  for (const viewport of GRID_VIEWPORTS) {
    const size = `${String(viewport.width)}x${String(viewport.height)}`;
    const device = viewport.width <= 600 ? "phone" : "desktop";

    it(`R10042001 every tile fits and is read whole at ${size}`, () => {
      mountOffers(viewport, `token-offers-${device}`);
      offerArtDrawn();
      settledCabinet();
      expectNoHorizontalOverflow(viewport);
      cy.get(".shop-offer").should(($tiles) => {
        for (const tile of Array.from($tiles)) {
          const box = tile.getBoundingClientRect();
          for (const part of Array.from(tile.querySelectorAll("[class*='shop-offer__'], .shop-bundle__art"))) {
            const inside = part.getBoundingClientRect();
            const what = `${part.className.toString()} in ${tile.dataset["testid"] ?? "a tile"}`;
            expect(inside.left, `${what}, left`).to.be.at.least(box.left - EDGE_TOLERANCE_PX);
            expect(inside.right, `${what}, right`).to.be.at.most(box.right + EDGE_TOLERANCE_PX);
            expect(inside.bottom, `${what}, bottom`).to.be.at.most(box.bottom + EDGE_TOLERANCE_PX);
          }
        }
      });
      cy.get(byTestid(shopTestid.featuredCosmetics)).scrollIntoView();
      evidenceShot(`shop-cosmetics/${device}-featured`, { capture: "viewport" });
      cy.get(byTestid(shopTestid.bundles)).scrollIntoView();
      evidenceShot(`shop-cosmetics/${device}-bundles`, { capture: "viewport" });
    });

    it(`R10042002 a bundle is looked at, then bought, at ${size}`, () => {
      mountOffers(viewport, `token-bundle-${device}`);
      cy.get(byTestid(shopTestid.offer("bundle-gary"))).click();
      cy.get(byTestid(shopTestid.offerDetail)).should("be.visible");
      expectNoHorizontalOverflow(viewport);
      cy.get(byTestid(shopTestid.offerBuy)).scrollIntoView().should("be.visible");
      cy.get(byTestid(shopTestid.offerPiece("portrait-gary"))).scrollIntoView();
      evidenceShot(`shop-cosmetics/${device}-bundle-hero`, { capture: "viewport" });
      cy.get(byTestid(shopTestid.offerPiece("frame-ink"))).click();
      evidenceShot(`shop-cosmetics/${device}-bundle-frame`, { capture: "viewport" });
      cy.get(byTestid(shopTestid.offerBuy)).click();
      cy.get(byTestid(shopTestid.offerConfirm)).click();
      cy.get(byTestid(grantTestid.scene)).should("exist");
      skipGrantScene();
      cy.get(byTestid(shopTestid.offerDetail)).should("not.exist");
    });
  }

  if (SHOTS) {
    for (const viewport of GRID_VIEWPORTS) {
      const device = viewport.width <= 600 ? "phone" : "desktop";
      it(`R10042000 pictures of the cosmetic pack for sale and a featured emote on a ${device}`, () => {
        mountOffers(viewport, `token-offer-shots-${device}`);
        cy.get(byTestid(shopTestid.offer("emote-crown"))).click();
        cy.get(byTestid(shopTestid.offerDetail)).should("be.visible");
        evidenceShot(`shop-cosmetics/${device}-emote`, { capture: "viewport" });
        cy.get("body").type("{esc}");
        openCategory(SHOP_CATEGORY_COSMETICS);
        cy.get(byTestid(shopTestid.tile("cosmetic"))).should("exist");
        evidenceShot(`shop-cosmetics/${device}-cosmetics-tab`, { capture: "viewport" });
        cy.get(byTestid(shopTestid.tile("cosmetic"))).click();
        cy.get(byTestid(SHOP_DETAIL)).should("exist");
        evidenceShot(`shop-cosmetics/${device}-cosmetic-pack`, { capture: "viewport" });
      });
    }
  }
});
