// Polish 6: B39 measures the real deck workshop at phone and desktop widths, and B29 its detail faces,
// on `/decks`'s bare `DeckWorkshop` with its heaviest data (SPEC §9.4, R250–R256): jsdom cannot measure layout.

import { DECK_SIZE } from "@jackioh/engine/config";
import { DECK_NAME_MAX_LENGTH, MAX_SAVED_DECKS, MAX_SAVED_TRIOS } from "@jackioh/server-config";
import DeckWorkshop, { type WorkshopOpen } from "../../../apps/web/src/game/deckbuilder/DeckWorkshop.tsx";
import { poolFrom } from "../../../apps/web/src/game/deckbuilder/loadout.ts";
import type { DeckSyncInput, DecksResponse } from "../../../apps/web/src/net/api.ts";
import { CATALOG, CATALOG_VERSION } from "@jackioh/cards";
import { loadWasm } from "../../../apps/web/src/wasm/index.ts";
import { FIT_FLOOR_PX } from "../../../apps/web/src/cards/constants.ts";
import { faceText } from "../../../apps/web/src/cards/CardFace.tsx";
import { faceModel } from "../../../apps/web/src/cards/model.ts";
import { showsFullArt } from "../../../apps/web/src/cards/fullArt.ts";
import { readCardSettings } from "../../../apps/web/src/cards/settings.ts";
import { isFullBleed, lookOn } from "../../../apps/web/src/cards/versions.ts";
import {
  CARD_POOL,
  DB_DETAIL_ADD,
  DB_FILTERS,
  DB_SEARCH,
  DB_SIDEBAR,
  DB_SORT,
  DECK_CARDS,
  DECK_COSMETICS_BUTTON,
  DECK_EDITOR,
  DECK_HISTORY_BUTTON,
  DECK_HISTORY_PANEL,
  DECK_NAME_INPUT,
  DECK_VERDICT,
  LOADOUT_ERRORS,
  WORKSHOP,
} from "../../../apps/web/src/game/deckbuilder/testids.ts";
import { NAV_BACK, deckRowId, poolCardId, ts } from "../../support/testids.ts";
import { DESKTOP_FIELD_FONT_PX, expectFontPx, expectNoFocusZoom } from "../../support/focusZoom.ts";
import {
  INSPECT_CLOSE,
  INSPECT_DETAIL,
  INSPECT_FACE_BASE,
  INSPECT_FACE_RADIANT,
} from "../../../apps/web/src/cards/inspect/testids.ts";

const VIEWPORTS = [
  { label: "phone", width: 390, height: 844 },
  { label: "desktop", width: 1280, height: 720 },
] as const;

/** WCAG 2.5.5 / Apple HIG, the floor B29 sets for every touch target. */
const TOUCH_PX = 44;

/** The cards the pool offers, read from the pool's own `poolFrom` (no Token, R251; no card only a rule makes, R5497000;
    none of a set not shipped yet, R1420), kept in catalog order so `FULL_DECKS` and `DECKABLE[0]` stay the cards they
    were. #5543: a copy of that rule here missed R5497000's Dormant Starship and waited for 997 pool cards of 996. */
const POOL_IDS: ReadonlySet<string> = new Set(poolFrom({ version: CATALOG_VERSION, cards: CATALOG }, null));
const DECKABLE = Object.values(CATALOG).filter((def) => POOL_IDS.has(def.id));

const COLLECTION: Record<string, number> = Object.fromEntries(DECKABLE.map((def) => [def.id, 1]));

const SAVED_AT = 0;
const DECK_IDS = [
  "00000000-0000-4000-8000-000000000001",
  "00000000-0000-4000-8000-000000000002",
  "00000000-0000-4000-8000-000000000003",
] as const;
const TRIO_ID = "00000000-0000-4000-8000-000000000004";

/** R3956000: names of the length a player gives a deck, short of DECK_NAME_MAX_LENGTH, as the rail must show them whole. */
const DECK_NAMES = ["Pyre Control", "Tide Pool", "Quick Draw"] as const;

function decksResponse(decks: readonly (readonly string[])[], names: readonly string[] = []): DecksResponse {
  return {
    catalogVersion: CATALOG_VERSION,
    decks: decks.map((cards, at) => ({
      id: DECK_IDS[at] ?? DECK_IDS[0],
      name: names[at] ?? `Deck ${String(at + 1)}`,
      cards: [...cards],
      portrait: null,
      catalogVersion: CATALOG_VERSION,
      createdAt: SAVED_AT + at,
      updatedAt: SAVED_AT + at,
    })),
    trios:
      decks.length === DECK_IDS.length
        ? [{ id: TRIO_ID, name: "Trio 1", deckIds: [DECK_IDS[0], DECK_IDS[1], DECK_IDS[2]], createdAt: SAVED_AT, updatedAt: SAVED_AT }]
        : [],
    limits: { decks: MAX_SAVED_DECKS, trios: MAX_SAVED_TRIOS, nameLength: DECK_NAME_MAX_LENGTH },
  };
}

const FULL_DECKS: string[][] = [0, 1, 2].map((deck) =>
  DECKABLE.slice(deck * DECK_SIZE, (deck + 1) * DECK_SIZE).map((def) => def.id),
);

function mountWorkshop(decks: readonly (readonly string[])[], names: readonly string[] = []): void {
  const open: WorkshopOpen = { kind: "deck", id: DECK_IDS[0] };
  const api = {
    // R3212001: every item of a sync lands.
    syncDecks: cy.stub().callsFake((input: DeckSyncInput) =>
      Promise.resolve({
        decks: input.decks.map(({ id }) => ({ id })),
        trios: input.trios.map(({ id }) => ({ id })),
        deletedTrios: input.deletedTrios.map((id) => ({ id })),
        deletedDecks: input.deletedDecks.map((id) => ({ id })),
      }),
    ),
    importTrio: cy.stub().resolves({}),
    getDeckVersions: cy.stub().resolves({ versions: [] }),
    restoreDeckVersion: cy.stub().resolves({}),
  };
  cy.mount(
    <DeckWorkshop
      catalog={{ version: CATALOG_VERSION, cards: CATALOG }}
      collection={COLLECTION}
      data={decksResponse(decks, names)}
      profileId="component-spec"
      api={api}
      storage={null}
      initialOpen={open}
    />,
  );
}

const POOL_ITEMS = `${ts(CARD_POOL)} .db-item`;
const POOL_TEXTS = `${ts(CARD_POOL)} .card-text`;
/** #5447: the pool draws its first 48 cards (`POOL_FIRST_CARDS`) at once and the rest in a background render (PoolGrid's
    StagedPool, #2266), which outran Cypress's 4 s default on a slow runner once the deckable pool reached 997 cards with
    Felinors vs Humans (v0.7.0): the daily run found 48. So the wait for the whole pool has a time of its own. */
const POOL_MOUNT_TIMEOUT_MS = 30_000;

/** Every deckable card is in the pool, the background render done. */
function poolMounted(): void {
  cy.get(POOL_ITEMS, { timeout: POOL_MOUNT_TIMEOUT_MS }).should("have.length", DECKABLE.length);
}
/** The row stops one walk command takes, inside its 60 s timeout whatever the pool's size (#4079: one walk of every
    row reached 60 s at 799 cards; #2226). */
const ROWS_PER_WALK = 40;

function fitted(text: HTMLElement): boolean {
  return text.style.getPropertyValue("--cf-fit") !== "";
}

/** #263: off-screen faces fit only after nearing the screen; visit each grid row before checking. */
function fitEveryPoolCard(): void {
  poolMounted();
  cy.document().then((doc) => {
    const view = doc.defaultView;
    if (view === null) return;
    const frame = (): Promise<void> =>
      new Promise((resolve) => {
        view.requestAnimationFrame(() => {
          resolve();
        });
      });
    const items = [...doc.querySelectorAll<HTMLElement>(POOL_ITEMS)];
    // One stop per row: a row's items share its top and near the screen together (#2226: one stop per
    // item outran the 60 s timeout once the pool passed 570 cards).
    const rows = items.filter((item, index) => index === 0 || item.offsetTop !== items[index - 1]?.offsetTop);
    const stops = [...rows, ...rows.slice(0, 1)];
    // Each command walks ROWS_PER_WALK stops, so no one of them nears its timeout as the pool grows.
    for (let start = 0; start < stops.length; start += ROWS_PER_WALK) {
      const chunk = stops.slice(start, start + ROWS_PER_WALK);
      cy.wrap(null, { log: false }).then({ timeout: 60_000 }, async () => {
        for (const item of chunk) {
          item.scrollIntoView({ block: "center" });
          await frame();
          await frame();
        }
      });
    }
  });
  cy.get(POOL_TEXTS).should(($texts) => {
    const waiting = [...$texts].filter((text) => !fitted(text)).length;
    expect(waiting, "pool faces still waiting for their fit").to.eq(0);
  });
}

describe("B39 the deck builder fits /decks at 390x844 and 1280x720", () => {
  // The validator is Rust WebAssembly (docs/v0.3.0/SURFACE.md §10.3); load it before rendering.
  before(() => {
    cy.wrap(loadWasm(), { timeout: 30_000 });
  });

  beforeEach(() => {
    mountWorkshop(FULL_DECKS);
  });

  for (const viewport of VIEWPORTS) {
    const where = `${viewport.label} ${String(viewport.width)}x${String(viewport.height)}`;

    it(`B39 has no horizontal overflow at ${where}`, () => {
      cy.viewport(viewport.width, viewport.height);

      cy.get(ts(WORKSHOP))
        .should("be.visible")
        .and("have.class", "app-shell")
        .and("have.class", "app-shell--wide")
        .and("have.class", "deckbuilder")
        .and("have.attr", "data-view", "editor");
      cy.get(ts(DECK_EDITOR)).should("have.attr", "data-deck", DECK_IDS[0]);
      cy.get(ts(DB_FILTERS)).should("be.visible");
      cy.get(ts(DB_SIDEBAR)).should("be.visible");
      poolMounted();

      cy.document().should((doc) => {
        const builder = doc.querySelector(ts(WORKSHOP));
        expect(builder, "the builder is mounted").to.not.eq(null);
        if (builder === null) return;

        expect(doc.documentElement.scrollWidth, `the document fits ${where}`).to.be.at.most(viewport.width);
        expect(doc.body.scrollWidth, `the body fits ${where}`).to.be.at.most(viewport.width);
        expect(builder.scrollWidth, `the builder's contents fit ${where}`).to.be.at.most(viewport.width);
        expect(Math.ceil(builder.getBoundingClientRect().right), `the builder ends inside ${where}`).to.be.at.most(
          viewport.width,
        );
        expect(builder.getBoundingClientRect().width, `the builder spans ${where}`).to.be.at.least(viewport.width - 40);
      });
    });
  }

  // B29: jsdom proves DOM order only, so measure both faces in the real route layout.
  for (const viewport of VIEWPORTS) {
    const where = `${viewport.label} ${String(viewport.width)}x${String(viewport.height)}`;

    it(`B29 the detail view shows the base and radiant faces side by side at ${where}`, () => {
      cy.viewport(viewport.width, viewport.height);
      const first = DECKABLE[0];
      expect(first, "a deckable card to inspect").to.not.eq(undefined);
      if (first === undefined) return;

      cy.get(ts(poolCardId(first.id))).click();
      cy.get(ts(INSPECT_DETAIL)).should("be.visible");
      cy.document().should((doc) => {
        const base = doc.querySelector(ts(INSPECT_FACE_BASE));
        const radiant = doc.querySelector(ts(INSPECT_FACE_RADIANT));
        expect(base, "the base face").to.not.eq(null);
        expect(radiant, "the radiant face").to.not.eq(null);
        if (base === null || radiant === null) return;
        const b = base.getBoundingClientRect();
        const r = radiant.getBoundingClientRect();

        expect(b.width, `the base face has a size at ${where}`).to.be.greaterThan(0);
        expect(r.width, `the radiant face has a size at ${where}`).to.be.greaterThan(0);
        expect(Math.abs(b.top - r.top), `both faces start on one row at ${where}`).to.be.at.most(1);
        expect(b.right, `the base face ends before the radiant one starts at ${where}`).to.be.at.most(r.left + 1);
        expect(Math.floor(b.left), `the base face starts inside ${where}`).to.be.at.least(0);
        expect(Math.ceil(r.right), `the radiant face ends inside ${where}`).to.be.at.most(viewport.width);
      });
    });
  }

  // B38: the detail actions remain visible when it opens.
  for (const viewport of VIEWPORTS) {
    const where = `${viewport.label} ${String(viewport.width)}x${String(viewport.height)}`;

    it(`B38 the detail's Add to Deck and Close are on screen as it opens, for the longest card, at ${where}`, () => {
      cy.viewport(viewport.width, viewport.height);
      // Classic+ #73 has the longest base and Radiant text.
      cy.get(ts(poolCardId("classicplus-073"))).click();
      cy.get(ts(INSPECT_DETAIL)).should("be.visible");
      cy.document().should((doc) => {
        for (const id of [DB_DETAIL_ADD, INSPECT_CLOSE]) {
          const box = doc.querySelector(ts(id))?.getBoundingClientRect();
          expect(box, id).to.not.eq(undefined);
          if (box === undefined) continue;
          expect(box.height, `${id} is drawn`).to.be.greaterThan(0);
          expect(Math.floor(box.top), `${id} starts on screen at ${where}`).to.be.at.least(0);
          expect(Math.ceil(box.bottom), `${id} ends on screen at ${where}`).to.be.at.most(viewport.height);
        }
        expect(doc.activeElement?.getAttribute("data-testid"), "focus lands on Close").to.eq(INSPECT_CLOSE);
      });
    });
  }

  it("B39 at 1280x720 the pool's own bottom edge is on screen and the page itself does not scroll", () => {
    cy.viewport(1280, 720);
    poolMounted();
    cy.document().should((doc) => {
      const pool = doc.querySelector(ts(CARD_POOL));
      expect(pool, "the pool").to.not.eq(null);
      if (pool === null) return;
      expect(Math.ceil(pool.getBoundingClientRect().bottom), "the pool ends on screen").to.be.at.most(720);
      expect(pool.scrollHeight, "the pool scrolls inside itself").to.be.greaterThan(pool.clientHeight);
      expect(doc.documentElement.scrollHeight, "the page fits the screen").to.be.at.most(720 + 1);
    });
  });

  it("the pool shows two whole rows of cards at 1280x720", () => {
    cy.viewport(1280, 720);
    poolMounted();
    cy.document().should((doc) => {
      const pool = doc.querySelector(ts(CARD_POOL));
      expect(pool, "the pool").to.not.eq(null);
      if (pool === null) return;
      const bottom = pool.getBoundingClientRect().bottom;
      const items = [...pool.querySelectorAll<HTMLElement>(".db-item")];
      const tops = [...new Set(items.map((item) => Math.round(item.getBoundingClientRect().top)))].sort((a, b) => a - b);
      expect(tops.length, "rows").to.be.at.least(2);
      const second = items.find((item) => Math.round(item.getBoundingClientRect().top) === tops[1]);
      expect(second, "a card in the second row").to.not.eq(undefined);
      if (second === undefined) return;
      expect(Math.ceil(second.getBoundingClientRect().bottom), "the second row ends inside the pool").to.be.at.most(Math.ceil(bottom));
    });
  });

  // B15 with R1017000: only a face that prints less than its whole text (the face model's `short`: a short form,
  // or its text cut at the box's last line, like Meditative+ #4's) may clamp, as card-faces.cy.tsx holds.
  for (const viewport of VIEWPORTS) {
    const where = `${viewport.label} ${String(viewport.width)}x${String(viewport.height)}`;
    it(`every pool card's rules text is at least ${String(FIT_FLOOR_PX)} px at ${where}`, () => {
      cy.viewport(viewport.width, viewport.height);
      fitEveryPoolCard();
      cy.document().should((doc) => {
        const small: string[] = [];
        for (const text of doc.querySelectorAll<HTMLElement>(POOL_TEXTS)) {
          const px = parseFloat(getComputedStyle(text).fontSize);
          const id = text.closest(".db-item")?.getAttribute("data-card") ?? "?";
          if (px < FIT_FLOOR_PX - 0.05) small.push(`${id} at ${px.toFixed(2)}px`);
          if (text.getAttribute("data-clamped") === "true") {
            const def = CATALOG[id];
            const less = def === undefined ? false : faceText(faceModel({ defId: id, def, radiant: false })).less;
            expect(less, `${id} clamps only as a face that prints less than its text`).to.eq(true);
          }
        }
        expect(small, "rules text under the floor").to.deep.equal([]);
      });
    });
  }

  it("#263 a pool card off the screen is fitted when it nears the screen, not before", () => {
    cy.viewport(1280, 720);
    poolMounted();
    cy.get(POOL_ITEMS).first().find(".card-text").should(($text) => {
      expect(fitted($text[0] as HTMLElement), "the first card's text is fitted").to.eq(true);
    });
    cy.get(POOL_ITEMS).last().should(($item) => {
      expect($item.find(".db-card-face").css("content-visibility"), "the face may be skipped").to.eq("auto");
      // A face far off the screen is not drawn yet (PoolGrid's PoolFace), so it has no text to fit.
      const text = $item[0]?.querySelector<HTMLElement>(".card-text");
      expect(text === null || text === undefined ? false : fitted(text), "the last card's text waits").to.eq(false);
    });
    cy.get(POOL_ITEMS).last().scrollIntoView();
    cy.get(POOL_ITEMS).last().find(".card-text").should(($text) => {
      expect(fitted($text[0] as HTMLElement), "the last card's text is fitted once near").to.eq(true);
    });
  });

  // #85: how pool keywords print; B10 checks which terms appear.
  it("every pool card prints its keywords in bold in the rules box's ink (#85)", () => {
    cy.viewport(1280, 720);
    cy.get(ts(WORKSHOP)).should("have.class", "tavern");
    fitEveryPoolCard();
    cy.document().should((doc) => {
      const missing: string[] = [];
      const faint: string[] = [];
      const fullArt = readCardSettings().fullArt;
      for (const def of DECKABLE) {
        // R1017001: a hero portrait's card prints full art and no rules box (card-faces.cy.tsx B15); R3343001: so does a
        // Mythic, whose Default draws Full art while the Full-art cards setting is on.
        if (showsFullArt(faceModel({ defId: def.id, def, radiant: false })) || isFullBleed(lookOn(def.id, null, fullArt).version)) continue;
        const item = doc.querySelector(`${POOL_ITEMS}[data-card="${def.id}"]`);
        const terms = [...(item?.querySelectorAll<HTMLElement>(".card-text strong.cf-term") ?? [])];
        const drawn = new Set(terms.map((term) => term.dataset.term));
        for (const keyword of def.base.keywords) if (!drawn.has(keyword.kind)) missing.push(`${def.id} ${keyword.kind}`);
        for (const term of terms) {
          const box = term.closest(".card-text");
          const style = getComputedStyle(term);
          if (box === null || style.color !== getComputedStyle(box).color || style.fontWeight !== "800") {
            faint.push(`${def.id} "${term.textContent ?? ""}" ${style.color} ${style.fontWeight}`);
          }
        }
      }
      expect(missing, "keywords that print as no term").to.deep.equal([]);
      expect(faint, "terms not bold in the box's ink").to.deep.equal([]);
    });
  });

  // R256: the deck verdict stays in the sidebar, above the phone pool.
  for (const viewport of VIEWPORTS) {
    const where = `${viewport.label} ${String(viewport.width)}x${String(viewport.height)}`;
    const stacked = viewport.label === "phone";
    it(`the deck's verdict sits in its sidebar on the first screen${stacked ? ", above the pool," : ""} at ${where}`, () => {
      cy.viewport(viewport.width, viewport.height);
      // An empty deck produces the L2 verdict (0 of DECK_SIZE cards).
      mountWorkshop([[]]);
      cy.get(`${ts(DB_SIDEBAR)} ${ts(DECK_VERDICT)} ${ts(LOADOUT_ERRORS)}`).should("have.attr", "data-count", "1");
      poolMounted();
      cy.document().should((doc) => {
        const verdict = doc.querySelector(ts(DECK_VERDICT))?.getBoundingClientRect();
        const firstCard = doc.querySelector(POOL_ITEMS)?.getBoundingClientRect();
        expect(verdict, "the verdict").to.not.eq(undefined);
        expect(firstCard, "the first pool card").to.not.eq(undefined);
        if (verdict === undefined || firstCard === undefined) return;
        expect(verdict.height, "the verdict is drawn").to.be.greaterThan(0);
        expect(Math.floor(verdict.top), `the verdict starts on the first screen at ${where}`).to.be.below(viewport.height);
        if (stacked) {
          expect(verdict.top, `the verdict starts above the first pool card at ${where}`).to.be.below(firstCard.top);
        }
      });
    });
  }

  it("at 390x844 with a full deck open, the first row of the pool is on the first screen", () => {
    cy.viewport(390, 844);
    poolMounted();
    cy.document().should((doc) => {
      const first = doc.querySelector(POOL_ITEMS);
      expect(first, "the first pool card").to.not.eq(null);
      if (first === null) return;
      expect(Math.ceil(first.getBoundingClientRect().bottom), "it ends on the first screen").to.be.at.most(844);
    });
  });

  it(`B29 at 390x844 the deck cosmetics button is at least ${String(TOUCH_PX)} px square`, () => {
    cy.viewport(390, 844);
    cy.get(ts(DECK_COSMETICS_BUTTON)).should(($button) => {
      const box = ($button[0] as HTMLElement).getBoundingClientRect();
      expect(box.width, "its width").to.be.at.least(TOUCH_PX);
      expect(box.height, "its height").to.be.at.least(TOUCH_PX);
    });
  });

  // R2100000: the history button sits in the editor's head, the top bar having no room left above.
  it(`R2100000 at 390x844 the deck history button is at least ${String(TOUCH_PX)} px square`, () => {
    cy.viewport(390, 844);
    cy.get(`${ts(DB_SIDEBAR)} ${ts(DECK_HISTORY_BUTTON)}`).should(($button) => {
      const box = ($button[0] as HTMLElement).getBoundingClientRect();
      expect(box.width, "its width").to.be.at.least(TOUCH_PX);
      expect(box.height, "its height").to.be.at.least(TOUCH_PX);
    });
  });

  // #5748: iOS Safari zooms into a focused field under 16 px and stays zoomed.
  it("#5748 at 390x844 the pool's search and the sort menu are 16 px or larger", () => {
    cy.viewport(390, 844);
    cy.get(ts(DB_SEARCH)).should("be.visible");
    cy.get(ts(DB_SORT)).should("be.visible");
    expectNoFocusZoom(ts(DB_SEARCH));
    expectNoFocusZoom(ts(DB_SORT));
  });

  it("#5748 at 1280x720 the pool's search and the sort menu keep their 14 px", () => {
    cy.viewport(1280, 720);
    expectFontPx(ts(DB_SEARCH), DESKTOP_FIELD_FONT_PX);
    expectFontPx(ts(DB_SORT), DESKTOP_FIELD_FONT_PX);
  });

  // R2100000: the sidebar scrolls, so it clips what passes its sides; the history panel stays inside it.
  for (const viewport of VIEWPORTS) {
    const where = `${viewport.label} ${String(viewport.width)}x${String(viewport.height)}`;
    it(`R2100000 at ${where} the deck history panel opens inside the sidebar`, () => {
      cy.viewport(viewport.width, viewport.height);
      cy.get(ts(DECK_HISTORY_BUTTON)).click();
      cy.get(ts(DECK_HISTORY_PANEL)).should("contain.text", "No versions kept yet");
      cy.document().should((doc) => {
        const panel = doc.querySelector(ts(DECK_HISTORY_PANEL))?.getBoundingClientRect();
        const sidebar = doc.querySelector(ts(DB_SIDEBAR))?.getBoundingClientRect();
        expect(panel, "the panel").to.not.eq(undefined);
        expect(sidebar, "the sidebar").to.not.eq(undefined);
        if (panel === undefined || sidebar === undefined) return;
        expect(Math.floor(panel.left), `the panel starts inside the sidebar at ${where}`).to.be.at.least(Math.floor(sidebar.left));
        expect(Math.ceil(panel.right), `the panel ends inside the sidebar at ${where}`).to.be.at.most(Math.ceil(sidebar.right));
      });
    });
  }

  // R3734001: the rail, the pool and the deck sit side by side from 601 px, so an upright iPad shows a whole builder.
  // R3956000: an iPad mini held upright (744 px) splits too.
  for (const viewport of [
    { label: "upright iPad", width: 820, height: 1180 },
    { label: "iPad mini upright", width: 744, height: 1133 },
    { label: "iPad on its side", width: 1180, height: 820 },
  ] as const) {
    const where = `${viewport.label} ${String(viewport.width)}x${String(viewport.height)}`;
    it(`R3734001 the rail, the pool and the deck are on screen at once, left to right, inside the window, at ${where}`, () => {
      cy.viewport(viewport.width, viewport.height);
      cy.get(ts(WORKSHOP)).should("have.attr", "data-view", "editor");
      cy.get(".ws-rail").should("be.visible");
      cy.get(ts(CARD_POOL)).should("be.visible");
      cy.get(ts(DB_SIDEBAR)).should("be.visible");
      poolMounted();
      cy.document().should((doc) => {
        const box = (selector: string): DOMRect => {
          const found = doc.querySelector(selector)?.getBoundingClientRect();
          expect(found, selector).to.not.eq(undefined);
          return found ?? new DOMRect();
        };
        const rail = box(".ws-rail");
        const pool = box(ts(CARD_POOL));
        const deck = box(ts(DB_SIDEBAR));
        for (const [name, rect] of [["rail", rail], ["pool", pool], ["deck", deck]] as const) {
          expect(rect.width, `the ${name} is drawn at ${where}`).to.be.greaterThan(0);
          expect(Math.floor(rect.left), `the ${name} starts inside ${where}`).to.be.at.least(0);
          expect(Math.ceil(rect.right), `the ${name} ends inside ${where}`).to.be.at.most(viewport.width);
        }
        expect(Math.ceil(rail.right), `the rail ends before the pool begins at ${where}`).to.be.at.most(Math.ceil(pool.left) + 1);
        expect(Math.ceil(pool.right), `the pool ends before the deck begins at ${where}`).to.be.at.most(Math.ceil(deck.left) + 1);
        expect(pool.width, `the pool keeps room for two cards at ${where}`).to.be.at.least(250);
        expect(doc.documentElement.scrollWidth, `the document fits ${where}`).to.be.at.most(viewport.width);
        expect(doc.body.scrollWidth, `the body fits ${where}`).to.be.at.most(viewport.width);
        expect(doc.querySelector(ts(WORKSHOP))?.scrollWidth, `the builder fits ${where}`).to.be.at.most(viewport.width);
      });
    });
  }

  it("R3734001 at 601 px the list and the editor are both on screen, and at 600 px they take turns", () => {
    cy.viewport(601, 900);
    cy.get(".ws-rail").should("be.visible");
    cy.get(ts(DB_SIDEBAR)).should("be.visible");
    cy.document().should((doc) => {
      expect(doc.documentElement.scrollWidth, "the document fits 601 px").to.be.at.most(601);
    });
    cy.viewport(600, 900);
    cy.get(".ws-rail").should("not.be.visible");
    cy.get(ts(DB_SIDEBAR)).should("be.visible");
  });

  // R3956000: the editor's pool and deck sit side by side from 601 px, so the deck's list is not folded behind "Show list".
  it("R3956000 at 744x1133 the deck list and the pool are both visible, side by side, and no list fold is drawn", () => {
    cy.viewport(744, 1133);
    cy.get(ts(DECK_CARDS)).should("be.visible");
    cy.get(ts(CARD_POOL)).should("be.visible");
    poolMounted();
    cy.document().should((doc) => {
      const list = doc.querySelector(ts(DECK_CARDS))?.getBoundingClientRect();
      const pool = doc.querySelector(ts(CARD_POOL))?.getBoundingClientRect();
      expect(list, "the deck's list").to.not.eq(undefined);
      expect(pool, "the pool").to.not.eq(undefined);
      if (list === undefined || pool === undefined) return;
      expect(pool.right, "the pool ends before the deck's list begins").to.be.at.most(list.left + 1);
      expect(Math.min(pool.bottom, list.bottom), "they share rows of the screen").to.be.greaterThan(Math.max(pool.top, list.top));
      const fold = doc.querySelector(".db-deck-fold");
      if (fold !== null) expect(getComputedStyle(fold).display, "no list fold is drawn").to.eq("none");
    });
  });

  // R3956000: a deck's name is whole in the rail (wrapped when the column is narrow), never cut to a few letters.
  for (const viewport of [
    { label: "upright iPad", width: 820, height: 1180 },
    { label: "iPad mini upright", width: 744, height: 1133 },
  ] as const) {
    const where = `${viewport.label} ${String(viewport.width)}x${String(viewport.height)}`;
    it(`R3956000 the rail shows each deck's whole name, no ellipsis, at ${where}`, () => {
      cy.viewport(viewport.width, viewport.height);
      mountWorkshop(FULL_DECKS, DECK_NAMES);
      cy.get(".ws-rail").should("be.visible");
      cy.document().should((doc) => {
        for (const [at, name] of DECK_NAMES.entries()) {
          const label = doc.querySelector<HTMLElement>(`${ts(deckRowId(DECK_IDS[at] ?? DECK_IDS[0]))} .ws-row-name`);
          expect(label, `${name}'s name in the rail`).to.not.eq(null);
          if (label === null) continue;
          expect(label.textContent, "the name drawn").to.eq(name);
          expect(label.scrollWidth, `${name} is not cut across at ${where}`).to.be.at.most(label.clientWidth + 1);
          expect(label.scrollHeight, `${name} is not cut down at ${where}`).to.be.at.most(label.clientHeight + 1);
        }
      });
    });
  }

  // R3956000: from 601 to 1024 px the bar's title sits beside Back, the extras (Undo, Redo, History, the save status) on the row under.
  for (const viewport of [
    { label: "upright iPad", width: 820, height: 1180 },
    { label: "iPad mini upright", width: 744, height: 1133 },
  ] as const) {
    const where = `${viewport.label} ${String(viewport.width)}x${String(viewport.height)}`;
    it(`R3956000 the title sits beside Back, not above it, at ${where}`, () => {
      cy.viewport(viewport.width, viewport.height);
      cy.get(".screen-nav .page-title").should("be.visible");
      cy.document().should((doc) => {
        const box = (selector: string): DOMRect => {
          const found = doc.querySelector(selector)?.getBoundingClientRect();
          expect(found, selector).to.not.eq(undefined);
          return found ?? new DOMRect();
        };
        const back = box(`.screen-nav ${ts(NAV_BACK)}`);
        const title = box(".screen-nav .page-title");
        expect(Math.min(back.bottom, title.bottom), `the title is on Back's row at ${where}`).to.be.greaterThan(Math.max(back.top, title.top));
        expect(title.left, `the title starts after Back's right edge at ${where}`).to.be.at.least(back.right - 1);
        const extras = box(".screen-nav .screen-nav__extra");
        expect(extras.top, `the extras are on the row under the title at ${where}`).to.be.at.least(title.bottom - 1);
      });
    });
  }

  // R3956000: "Back to decks" shows its arrow alone on a phone, so the name field has the room.
  it("R3956000 at 390x844 the name field shows the whole name", () => {
    cy.viewport(390, 844);
    mountWorkshop(FULL_DECKS, DECK_NAMES);
    cy.get(ts(DECK_NAME_INPUT)).should(($input) => {
      const input = $input[0] as HTMLInputElement;
      expect(input.value, "the name held").to.eq("Pyre Control");
      expect(input.scrollWidth, "the name is not cut").to.be.at.most(input.clientWidth);
    });
  });

  // R3956000: the deck keeps room for a tile or two, so the sidebar's last action row is on a 720 px screen and it does not scroll.
  it("R3956000 at 1280x720 the editor's actions end on screen and the sidebar does not scroll", () => {
    cy.viewport(1280, 720);
    cy.get(".ws-actions").should("be.visible");
    cy.document().should((doc) => {
      const actions = doc.querySelector(".ws-actions")?.getBoundingClientRect();
      const sidebar = doc.querySelector(ts(DB_SIDEBAR));
      expect(actions, "the actions").to.not.eq(undefined);
      expect(sidebar, "the sidebar").to.not.eq(null);
      if (actions === undefined || sidebar === null) return;
      expect(Math.ceil(actions.bottom), "the actions end on screen").to.be.at.most(720);
      expect(sidebar.scrollHeight, "the sidebar does not scroll").to.be.at.most(sidebar.clientHeight + 1);
    });
  });

  it("B39 shows at least two pool columns at 390 px", () => {
    cy.viewport(390, 844);
    cy.get(POOL_ITEMS).should(($items) => {
      const firstRow = $items.toArray().slice(0, 4) as HTMLElement[];
      expect(firstRow, "at least four pool items to compare").to.have.length(4);
      const lefts = new Set(firstRow.map((item) => item.offsetLeft));
      expect(lefts.size, "distinct offsetLeft values among the first pool items").to.be.at.least(2);
    });
  });

  it("B39 keeps every pool item inside the viewport at 390 px", () => {
    cy.viewport(390, 844);
    cy.get(POOL_ITEMS).should(($items) => {
      for (const item of $items.toArray()) {
        const box = item.getBoundingClientRect();
        expect(box.width, "a pool item has a width").to.be.greaterThan(0);
        expect(Math.ceil(box.right), `${item.getAttribute("data-card") ?? "?"} ends inside 390`).to.be.at.most(390);
        expect(Math.floor(box.left), `${item.getAttribute("data-card") ?? "?"} starts inside 390`).to.be.at.least(0);
      }
    });
  });
});
