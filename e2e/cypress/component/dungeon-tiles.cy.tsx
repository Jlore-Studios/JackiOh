// #9338: the shop and the campfire draw the deck once, under a control of three actions that must fit a phone.
// jsdom lays nothing out, so this mounts the run's screen in a browser, with the tavern's and the run's sheets,
// at 390x844 under a finger, and measures the control under each action in both languages.

import type { RunContent, RunPhase, RunState } from "@jackioh/run";

import { loadCardTables } from "../../../apps/web/src/cards/chinese.ts";
import { EMPTY_RUN_STATS } from "../../../apps/web/src/dungeon/emptyStats.ts";
import { RunScreen } from "../../../apps/web/src/dungeon/map/RunScreen.tsx";
import { dungeonMapTestid } from "../../../apps/web/src/dungeon/map/testids.ts";
import type { Dungeon } from "../../../apps/web/src/dungeon/store.ts";
import { LOCALES, resetLocaleForTests, setLocale } from "../../../apps/web/src/i18n/i18n.ts";
import chinese from "../../../apps/web/src/i18n/zh-CN.json";
import { emulateTouch, HIT_MIN_PX } from "../../support/hitAreas.ts";
import { ts } from "../../support/testids.ts";

const PHONE = { width: 390, height: 844 };
/** Subpixel rounding between two boxes that start on the same line. */
const EDGE_SLACK_PX = 0.5;
/** A phone's scrollbars lie over the page and take no width; a desktop Chrome's would. */
const OVERLAY_SCROLLBARS = "* { scrollbar-width: none; }";
/** A deck after six opened packs. */
const DECK_SIZE = 28;
const ACTIONS = ["remove", "radiant", "buff"] as const;

const CARD_IDS = ["core-001", "core-002", "core-003", "core-004"];

const CONTENT: RunContent = {
  pool: CARD_IDS.map((id) => ({
    id,
    name: id,
    rarity: "Common",
    set: "Core",
    cardType: "Unit",
    tags: [],
    immutable: false,
    immutableRadiant: false,
  })),
  starterAccess: CARD_IDS,
  enemies: [],
  passives: [
    {
      id: "test-relic",
      name: "Might Relic",
      kind: "economic",
      text: "Gain 1 more Coin after each fight.",
      tier: "silver",
      effect: { type: "coinsPerFight", n: 1 },
      starter: true,
      unobtainable: false,
      god: null,
    },
  ],
  events: [],
  curses: [],
};

function dungeonAt(phase: RunPhase): Dungeon {
  const run: RunState = {
    seed: "ABCDEF",
    rngCursor: 0,
    map: [[{ kind: "shop", enemy: null, event: null, artifact: null, column: 0, next: [] }]],
    row: 0,
    col: 0,
    hp: 20,
    maxHpBonus: 0,
    deck: Array.from({ length: DECK_SIZE }, (_, place) => ({
      id: CARD_IDS[place % CARD_IDS.length] ?? "core-001",
      radiant: false,
      buffs: 0,
    })),
    artifacts: [{ id: "test-relic", level: 1 }],
    blessings: [],
    curses: [],
    coins: 900,
    tickets: 90,
    extractedCards: [],
    extractedArtifacts: [],
    phase,
    stats: EMPTY_RUN_STATS,
  };
  return {
    content: CONTENT,
    run,
    trail: [],
    elapsedMs: null,
    resumedAt: null,
    timeMs: null,
    act: () => null,
    abandon: () => undefined,
  } as unknown as Dungeon;
}

const SHOP: RunPhase = { phase: "shop", stock: [{ good: { type: "card", id: "core-004" }, price: 50, sold: false }] };
const CAMPFIRE: RunPhase = { phase: "campfire" };

const SCREENS = [
  {
    name: "shop",
    phase: SHOP,
    control: dungeonMapTestid.shopActions,
    segment: dungeonMapTestid.shopAction,
    card: { remove: dungeonMapTestid.shopRemove, radiant: dungeonMapTestid.shopRadiant, buff: dungeonMapTestid.shopBuff },
  },
  {
    name: "campfire",
    phase: CAMPFIRE,
    control: dungeonMapTestid.campfireActions,
    segment: dungeonMapTestid.campfireAction,
    card: {
      remove: dungeonMapTestid.campfireRemoveCard,
      radiant: dungeonMapTestid.campfireRadiant,
      buff: dungeonMapTestid.campfireBuff,
    },
  },
] as const;

/** That nothing on the screen runs off a side, and every segment of `control` is whole and takes a finger. */
function expectFits(doc: Document, control: string): void {
  expect(doc.documentElement.scrollWidth, "the page's width").to.be.at.most(PHONE.width);
  // The body scrolls by itself, so what runs past it never shows in the page's width. (The screen's own
  // scroll width counts tavern.css's backdrop, laid past both sides on purpose and clipped.)
  const body = doc.querySelector<HTMLElement>(ts(dungeonMapTestid.body));
  if (body === null) throw new Error("no run body");
  expect(body.scrollWidth, "the body's width").to.be.at.most(body.clientWidth);
  const group = doc.querySelector<HTMLElement>(ts(control));
  const section = group?.closest("section");
  if (group === null || section === null || section === undefined) throw new Error(`no ${control} in a section`);
  const edges = section.getBoundingClientRect();
  const segments = Array.from(group.querySelectorAll("button"));
  expect(segments).to.have.length(ACTIONS.length);
  for (const segment of segments) {
    const name = segment.textContent;
    const box = segment.getBoundingClientRect();
    expect(box.left, `${name}'s left edge`).to.be.at.least(edges.left - EDGE_SLACK_PX);
    expect(box.right, `${name}'s right edge`).to.be.at.most(edges.right + EDGE_SLACK_PX);
    expect(box.height, `${name}'s height`).to.be.at.least(HIT_MIN_PX - EDGE_SLACK_PX);
    // The words' own boxes: a 44 px button's scroll size counts index.css's unseen hit band too.
    const words = doc.createRange();
    words.selectNodeContents(segment);
    for (const line of Array.from(words.getClientRects())) {
      expect(line.left, `${name}'s text, left`).to.be.at.least(box.left - EDGE_SLACK_PX);
      expect(line.right, `${name}'s text, right`).to.be.at.most(box.right + EDGE_SLACK_PX);
      expect(line.top, `${name}'s text, top`).to.be.at.least(box.top - EDGE_SLACK_PX);
      expect(line.bottom, `${name}'s text, foot`).to.be.at.most(box.bottom + EDGE_SLACK_PX);
    }
  }
}

describe("#9338 the dungeon's shop and campfire on a phone", () => {
  beforeEach(() => {
    emulateTouch(true);
    cy.viewport(PHONE.width, PHONE.height);
    // This server serves a `.json` import as a JavaScript module, which Chrome refuses under the loader's
    // `type: "json"`: hand the switch the same dictionary and card tables by a plain import.
    cy.stub(LOCALES["zh-CN"], "load").callsFake(async () => {
      await loadCardTables();
      return chinese;
    });
  });

  afterEach(() => {
    emulateTouch(false);
    cy.then(() => {
      resetLocaleForTests();
      window.localStorage.clear();
    });
  });

  it("#9338 the shop and the campfire fit a 390 px phone in English and Chinese", () => {
    for (const screen of SCREENS) {
      for (const locale of ["en", "zh-CN"] as const) {
        cy.then(() => setLocale(locale)).should("eq", locale);
        cy.document().its("documentElement.lang").should("eq", locale);
        cy.mount(
          <>
            <style>{OVERLAY_SCROLLBARS}</style>
            <RunScreen dungeon={dungeonAt(screen.phase)} />
          </>,
        );
        for (const action of ACTIONS) {
          cy.get(ts(screen.segment(action))).click();
          cy.get(ts(screen.card[action](DECK_SIZE - 1))).should("exist");
          cy.document().should((doc) => {
            expect(doc.documentElement.lang, "the language asked for").to.eq(locale);
            expectFits(doc, screen.control);
          });
        }
      }
    }
  });
});
