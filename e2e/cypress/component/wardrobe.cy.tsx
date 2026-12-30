// The wardrobe in a browser (issue #10043, R10043002), on the Collection's own route: on a desktop the preview stands beside
// the tiles, on a phone above them, nothing is wider than the screen, and every star is a finger's size.
// `--expose shots=1` takes the pictures in docs/wardrobe/.

import { AccountCosmeticsOwned, resetCosmeticsForTests, writeCosmetics } from "../../../apps/web/src/cards/cosmetics.ts";
import { WARDROBE_KINDS, collectionTestid as T, type WardrobeKind } from "../../../apps/web/src/collection/collection.ts";
import CollectionRoute from "../../../apps/web/src/routes/collection.tsx";
import { decksResponse, savedDeck } from "../../../apps/web/src/game/deckbuilder/testkit.ts";
import { evidenceShot } from "../../support/evidence.ts";
import { expectNoHorizontalOverflow, expectNoPageScroll } from "../../support/layout.ts";
import { ts } from "../../support/testids.ts";

const VIEWPORTS = [
  { name: "desktop", width: 1280, height: 800 },
  { name: "phone", width: 390, height: 844 },
] as const;

/** The star's side in wardrobe.css. */
const STAR_PX = 40;
/** What an account that has opened some packs owns. */
const OWNED = new Set(["portrait-timmy", "portrait-zephrys", "picture-galaxy", "frame-ink", "table-astral", "card-back-starfield", "card-back-lacquer"]);

const BODIES: Record<string, unknown> = {
  "/api/profile": {
    id: "p1",
    email: null,
    status: "active",
    record: { wins: 7, losses: 2, draws: 1 },
    winRate: 0.7,
    face: { picture: "picture-galaxy", frame: "frame-ink" },
  },
  "/api/decks": decksResponse([{ ...savedDeck("d-1", "Aggro", [], 1), cardBackCosmetic: "card-back-lacquer" }], [], "v"),
  "/api/cosmetics/favorites": { favorites: { cardBack: ["card-back-lacquer", "card-back-starfield"] } },
  "/api/tokens": {},
};

function serveFixtures(): void {
  cy.window({ log: false }).then((win) => {
    const passThrough = win.fetch.bind(win);
    cy.stub(win, "fetch").callsFake((input: RequestInfo | URL, init?: RequestInit) => {
      const path = new URL(input instanceof win.Request ? input.url : String(input), win.location.href).pathname;
      if (!path.startsWith("/api/")) return passThrough(input, init);
      const body = BODIES[path];
      return Promise.resolve(
        new win.Response(JSON.stringify(body ?? {}), { status: body === undefined ? 404 : 200, headers: { "content-type": "application/json" } }),
      );
    });
  });
}

/** Sets only `?section=` and `?kind=`: the runner keeps its own parameters there. */
function openAt(kind: WardrobeKind | null): void {
  cy.window({ log: false }).then((win) => {
    const url = new URL(win.location.href);
    if (kind === null) {
      url.searchParams.delete("section");
      url.searchParams.delete("kind");
    } else {
      url.searchParams.set("section", "cosmetics");
      url.searchParams.set("kind", kind);
    }
    win.history.replaceState(null, "", url);
  });
}

describe("R10043002 the wardrobe", () => {
  beforeEach(() => {
    cy.window({ log: false }).then((win) => {
      win.localStorage.clear();
      resetCosmeticsForTests();
      writeCosmetics({ portrait: "portrait-zephrys", table: "table-astral", field: "field-rain", cardBack: "card-back-lacquer" });
    });
  });
  afterEach(() => {
    openAt(null);
  });

  for (const viewport of VIEWPORTS) {
    it(`R10043002 every tab fits a ${viewport.name}, with what the opponent sees ${viewport.name === "phone" ? "above" : "beside"} the tiles`, () => {
      cy.viewport(viewport.width, viewport.height);
      openAt("cardBack");
      serveFixtures();
      cy.mount(
        <AccountCosmeticsOwned owned={OWNED}>
          <CollectionRoute token="token-1" />
        </AccountCosmeticsOwned>,
      );
      cy.get(ts(T.tiles("cardBack"))).should("exist");
      cy.get(ts(T.wardrobePreview)).then((preview) => {
        cy.get(ts(T.tiles("cardBack"))).should((tiles) => {
          const from = preview[0]?.getBoundingClientRect();
          const to = tiles[0]?.getBoundingClientRect();
          if (from === undefined || to === undefined) throw new Error("no preview or no tiles");
          if (viewport.name === "phone") expect(to.top, "the tiles follow the preview").to.be.at.least(from.bottom);
          else expect(to.left, "the tiles stand beside the preview").to.be.at.least(from.right);
        });
      });
      cy.get('[data-testid^="collection-tile-star-"]').should((stars) => {
        for (const star of stars) expect(star.getBoundingClientRect().width, "a star's width").to.be.at.least(STAR_PX);
      });
      // The hero stands on its own ground, clear of the card back beside it.
      cy.get(`${ts(T.previewHero)} [data-portrait-art]`).should("be.visible");
      cy.get(".face-art svg").should("exist");
      evidenceShot(`wardrobe-${viewport.name}`, { overwrite: true, capture: "viewport" });
      for (const kind of WARDROBE_KINDS) {
        cy.get(ts(T.cosmeticsTab(kind))).scrollIntoView();
        cy.get(ts(T.cosmeticsTab(kind))).click();
        cy.get(ts(T.cosmeticsTab(kind))).should("have.attr", "aria-selected", "true");
        expectNoHorizontalOverflow(viewport);
        expectNoPageScroll(viewport);
        cy.get(ts(T.body)).should((body) => {
          expect(body[0]?.scrollWidth ?? 0, `${kind}: the panel's own width`).to.be.at.most(body[0]?.clientWidth ?? 0);
        });
        if (kind === "portrait") {
          cy.get(ts(T.tiles("portrait"))).scrollIntoView();
          evidenceShot(`wardrobe-heroes-${viewport.name}`, { overwrite: true, capture: "viewport" });
        }
      }
    });
  }
});
