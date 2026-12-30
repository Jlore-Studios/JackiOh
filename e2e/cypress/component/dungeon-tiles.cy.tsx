// #9338: the shop and the campfire draw the deck once, under a control of three actions that must fit a phone.
// jsdom lays nothing out, so this mounts the run's screen in a browser, with the tavern's and the run's sheets,
// at 390x844 under a finger, and measures the control under each action in both languages.
// R1581000 (#9508): at a phone's and a desktop's size, the screens between fights are one screen, so the HUD and
// the refusal stay in view while the body under them scrolls, and the map still opens where the player stands.
// #9526: the row that finishes a run screen stays at the foot of what scrolls, above the shell's tab bar, and no
// card or button ends up behind it.
// #9524: a card to choose fills its button, a picked one is ringed in --selected without moving anything, and
// the packs still take a finger.
// R10190000: a tearing pack swells and bursts in the whole window, not cut off by the run's scrolling body.
// R2617000: a card's preview draws over the Your run dialog, and a disabled card's pointer reaches its wrapper.

import type { RunContent, RunNode, RunPhase, RunState } from "@jackioh/run";

import { loadCardTables } from "../../../apps/web/src/cards/chinese.ts";
import { INSPECT_FACE, INSPECT_HOVER } from "../../../apps/web/src/cards/inspect/testids.ts";
import { EMPTY_RUN_STATS } from "../../../apps/web/src/dungeon/emptyStats.ts";
import { RunScreen } from "../../../apps/web/src/dungeon/map/RunScreen.tsx";
import { dungeonMapTestid } from "../../../apps/web/src/dungeon/map/testids.ts";
import type { Dungeon } from "../../../apps/web/src/dungeon/store.ts";
import { resetLocaleForTests, setLocaleForTests } from "../../../apps/web/src/i18n/i18n.ts";
import chinese from "../../../apps/web/src/i18n/zh-CN.json";
import "../../../apps/web/src/shell/menu-shell.css";
import { menuShellTestid } from "../../../apps/web/src/shell/testids.ts";
import { emulateTouch, HIT_MIN_PX } from "../../support/hitAreas.ts";
import { EDGE_SLACK_PX, expectInside, expectInView, footOf, one } from "../../support/layout.ts";
import { ts } from "../../support/testids.ts";
import { PACK_TEAR_MS, packBurstDelayMs, packWrapTestid } from "../../../apps/web/src/packs/packs.ts";

const PHONE = { width: 390, height: 844 };
/** A phone's scrollbars lie over the page and take no width; a desktop Chrome's would. */
const OVERLAY_SCROLLBARS = "* { scrollbar-width: none; }";
/** A deck after six opened packs. */
const DECK_SIZE = 28;
/** A phone and a desktop (R1581000). */
const ONE_SCREEN_SIZES = [PHONE, { width: 1280, height: 720 }] as const;
/** Relics enough to wrap the HUD onto several rows. */
const MANY_RELICS = 12;
/** The most of the window the HUD's relics take: about two rows of them (run.css). */
const RELICS_MAX_PX = 68;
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

function dungeonAt(phase: RunPhase, extra: Partial<RunState> = {}, act: Dungeon["act"] = () => null): Dungeon {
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
    ...extra,
  };
  return {
    content: CONTENT,
    run,
    trail: [],
    elapsedMs: null,
    resumedAt: null,
    timeMs: null,
    act,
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
  // #10097: this suite's page stopped for good twice in CI, waiting. The touch and the tables are set once, before the
  // tests, and the language is put in place, not switched to: nothing here is about the switch.
  before(() => {
    emulateTouch(true);
    cy.then(() => loadCardTables());
  });

  beforeEach(() => {
    cy.viewport(PHONE.width, PHONE.height);
  });

  afterEach(() => {
    resetLocaleForTests();
  });

  after(() => {
    emulateTouch(false);
  });

  it("#9338 the shop and the campfire fit a 390 px phone in English and Chinese", () => {
    for (const screen of SCREENS) {
      for (const locale of ["en", "zh-CN"] as const) {
        cy.then(() => {
          setLocaleForTests(locale, locale === "zh-CN" ? chinese : {});
        });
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

const CARD_STOCK: RunPhase = {
  phase: "shop",
  stock: Array.from({ length: 6 }, (_, place) => ({
    good: { type: "card" as const, id: CARD_IDS[place % CARD_IDS.length] ?? "core-001" },
    price: 50,
    sold: false,
  })),
};

const RELICS: RunState["artifacts"] = Array.from({ length: MANY_RELICS }, () => ({ id: "test-relic", level: 1 }));

/** The most packs a reward offers. */
const REWARD_PACKS = 4;

/**
 * Every screen between fights but the map; `long` ones hold more than a window and must really scroll, and
 * `cards` ones hold cards to choose.
 */
const ONE_SCREENS: readonly { name: string; phase: RunPhase; testid: string; long: boolean; cards?: boolean }[] = [
  { name: "shop", phase: CARD_STOCK, testid: dungeonMapTestid.shop, long: true, cards: true },
  { name: "campfire", phase: CAMPFIRE, testid: dungeonMapTestid.campfire, long: true, cards: true },
  {
    name: "opened pack",
    phase: { phase: "pack", cards: CARD_IDS, keep: 2 },
    testid: dungeonMapTestid.packScreen,
    long: false,
    cards: true,
  },
  { name: "card removal", phase: { phase: "extractCard" }, testid: dungeonMapTestid.extractCard, long: true, cards: true },
  {
    name: "reward",
    phase: { phase: "reward", artifact: null, packs: Array.from({ length: REWARD_PACKS }, () => ({ type: "random" as const })) },
    testid: dungeonMapTestid.reward,
    long: false,
  },
  { name: "run over", phase: { phase: "won" }, testid: dungeonMapTestid.runOver, long: false },
];

function mountRun(size: (typeof ONE_SCREEN_SIZES)[number], dungeon: Dungeon) {
  cy.viewport(size.width, size.height);
  return cy.mount(
    <>
      {size.width === PHONE.width ? <style>{OVERLAY_SCROLLBARS}</style> : null}
      <RunScreen dungeon={dungeon} />
    </>,
  );
}

/** The buttons that each hold a card to choose. */
function cardButtons(doc: Document): HTMLElement[] {
  return Array.from(doc.querySelectorAll<HTMLElement>("button.dungeon-run-card"));
}

function faceOf(card: HTMLElement): HTMLElement {
  const face = card.querySelector<HTMLElement>(".dungeon-run-card__face");
  if (face === null) throw new Error("a card with no face");
  return face;
}

/** That each card's face is as wide as its button, less the button's border (#9524). */
function expectFacesFill(doc: Document, name: string): void {
  const cards = cardButtons(doc);
  expect(cards.length, `${name}: cards to choose`).to.be.greaterThan(0);
  for (const card of cards) {
    const style = getComputedStyle(card);
    const room = card.getBoundingClientRect().width - parseFloat(style.borderLeftWidth) - parseFloat(style.borderRightWidth);
    const face = faceOf(card).getBoundingClientRect().width;
    expect(face, `${name}: ${card.dataset["card"] ?? ""}'s face`).to.be.closeTo(room, EDGE_SLACK_PX);
  }
}

/** The width and height of every card's button and face. */
function cardSizes(doc: Document): number[] {
  return cardButtons(doc).flatMap((card) =>
    [card, faceOf(card)].flatMap((element) => {
      const box = element.getBoundingClientRect();
      return [box.width, box.height];
    }),
  );
}

/** What `--selected` resolves to on the run's screen. */
function selectedColor(doc: Document): string {
  const probe = doc.createElement("span");
  probe.style.color = "var(--selected)";
  one(doc, ts(dungeonMapTestid.body)).append(probe);
  const { color } = getComputedStyle(probe);
  probe.remove();
  return color;
}

/** That the element `testid` names is at least a finger's size both ways. */
function expectTappable(testid: string): void {
  cy.get(ts(testid)).should((found) => {
    const box = found[0]?.getBoundingClientRect();
    expect(box?.width, `${testid}'s width`).to.be.at.least(HIT_MIN_PX - EDGE_SLACK_PX);
    expect(box?.height, `${testid}'s height`).to.be.at.least(HIT_MIN_PX - EDGE_SLACK_PX);
  });
}

/** Picks a card of the opened pack and drops it again: the pick is ringed in gold, and nothing changes size. */
function expectPickRinged(id: string): void {
  const card = ts(dungeonMapTestid.packCard(id));
  let before: number[] = [];
  cy.document().then((doc) => {
    before = cardSizes(doc);
  });
  cy.get(card).click();
  cy.document().should((doc) => {
    const button = one(doc, card);
    expect(button.dataset["selected"], "picked").to.eq("true");
    expect(getComputedStyle(button).borderTopColor, "the pick's ring").to.eq(selectedColor(doc));
    expect(cardSizes(doc), "the sizes, picked").to.deep.eq(before);
  });
  cy.get(card).click();
  cy.document().should((doc) => {
    expect(one(doc, card).dataset["selected"], "dropped").to.eq(undefined);
    expect(cardSizes(doc), "the sizes, dropped").to.deep.eq(before);
  });
}

/** That the page is no taller than the window, and the run's body is the region that scrolls. */
function expectOneScreen(doc: Document, height: number, name: string): HTMLElement {
  expect(doc.documentElement.scrollHeight, `${name}: the page's height`).to.be.at.most(height);
  const body = one(doc, ts(dungeonMapTestid.body));
  expect(doc.defaultView?.getComputedStyle(body).overflowY, `${name}: the body's overflow`).to.eq("auto");
  expect(body.getBoundingClientRect().bottom, `${name}: the body's foot`).to.be.at.most(height + EDGE_SLACK_PX);
  return body;
}

/** The nearest ancestor of `element` whose overflow cuts it: a fixed box is cut only from its containing block up. */
function clipperOf(element: HTMLElement): HTMLElement | null {
  let fixed = getComputedStyle(element).position === "fixed";
  for (let up = element.parentElement; up !== null && up !== up.ownerDocument.documentElement; up = up.parentElement) {
    const style = getComputedStyle(up);
    if (fixed && style.transform === "none" && style.filter === "none" && style.contain === "none") continue;
    if (style.overflowX !== "visible" || style.overflowY !== "visible") return up;
    fixed = style.position === "fixed";
  }
  return null;
}

/** The moments of a tear looked at: its start, two on the way, the burst's throw and the last before the cards. */
const TEAR_MOMENTS_MS = [0, 300, 500, packBurstDelayMs(PACK_TEAR_MS), PACK_TEAR_MS - 1];
/** The swell R10190000 asks for by the tear's end. */
const SWELL_MIN = 2;

/** A pack with cards enough to scroll a desktop's body: each id once, as they key the list. */
const PACK_IDS = Array.from({ length: 24 }, (_, place) => `core-${String(place + 1).padStart(3, "0")}`);
/** A phone on its side, without the tab bar and then narrow enough to have it. */
const SIDEWAYS_SIZES = [
  { width: 844, height: 390 },
  { width: 568, height: 320 },
] as const;
/** How far above the window's usable foot a card's own foot is put, to hide it behind the finishing row. */
const BEHIND_PX = 4;

/** Every screen whose finishing row follows a list, with its button and the last thing the list offers. */
const FINISHING: readonly { name: string; phase: RunPhase; finish: string; last: string }[] = [
  {
    name: "shop",
    phase: CARD_STOCK,
    finish: dungeonMapTestid.shopLeave,
    last: dungeonMapTestid.shopLevel(MANY_RELICS - 1),
  },
  {
    name: "campfire",
    phase: CAMPFIRE,
    finish: dungeonMapTestid.campfireRemove,
    last: dungeonMapTestid.campfireRemoveCard(DECK_SIZE - 1),
  },
  {
    name: "opened pack",
    phase: { phase: "pack", cards: PACK_IDS, keep: 2 },
    finish: dungeonMapTestid.packKeep,
    last: dungeonMapTestid.packCard(PACK_IDS[PACK_IDS.length - 1] ?? ""),
  },
  {
    name: "card extraction",
    phase: { phase: "extractCard" },
    finish: dungeonMapTestid.extractNone,
    last: dungeonMapTestid.extractCardChoice(DECK_SIZE - 1),
  },
  {
    name: "relic extraction",
    phase: { phase: "extractArtifact" },
    finish: dungeonMapTestid.extractNone,
    last: dungeonMapTestid.extractArtifactChoice(MANY_RELICS - 1),
  },
];

/** The run's screen inside the menu shell, so a phone draws the real tab bar and `--shell-bottom` is set. */
function mountRunInShell(size: { width: number; height: number }, dungeon: Dungeon) {
  cy.viewport(size.width, size.height);
  return cy.mount(
    <>
      {size.width < 1000 ? <style>{OVERLAY_SCROLLBARS}</style> : null}
      <div className="menu-shell">
        <div className="menu-shell__main">
          <RunScreen dungeon={dungeon} />
        </div>
        <nav className="menu-shell__nav" data-testid={menuShellTestid.nav} aria-label="Menu" />
      </div>
    </>,
  );
}

/** Mounts one of `FINISHING` with every relic, a sealed pack torn open. */
function openFinishing(size: { width: number; height: number }, screen: (typeof FINISHING)[number]): void {
  mountRunInShell(size, dungeonAt(screen.phase, { artifacts: RELICS }));
  if (screen.phase.phase === "pack") {
    cy.get(ts(dungeonMapTestid.packTear)).click();
    cy.get(ts(dungeonMapTestid.packCounter)).should("exist");
  }
  cy.get(ts(screen.finish)).should("exist");
}

function finishRow(doc: Document): DOMRect {
  return one(doc, ".finish-row").getBoundingClientRect();
}

/** That the card `testid` names ends above the finishing row. */
function expectAboveRow(testid: string): void {
  cy.document().should((doc) => {
    const box = one(doc, ts(testid)).getBoundingClientRect();
    expect(box.bottom, `${testid}'s foot`).to.be.at.most(finishRow(doc).top + EDGE_SLACK_PX);
    expect(box.top, `${testid}'s top`).to.be.at.least(-EDGE_SLACK_PX);
  });
}

/**
 * Scrolls `scroller` until the card's foot lies behind the finishing row, then focuses it: it is in the window, so
 * the browser moves it only for the scroll padding.
 */
function focusBehindRow(testid: string, scroller: (doc: Document) => HTMLElement): void {
  cy.document().then((doc) => {
    const card = one(doc, ts(testid));
    scroller(doc).scrollTop += card.getBoundingClientRect().bottom - (footOf(doc) - BEHIND_PX);
    expect(card.getBoundingClientRect().bottom, "behind the row first").to.be.greaterThan(finishRow(doc).top);
    card.focus();
  });
  expectAboveRow(testid);
}

describe("R10190000 the dungeon's tearing pack", () => {
  for (const size of [...ONE_SCREEN_SIZES, ...SIDEWAYS_SIZES]) {
    it(`R10190000 it swells whole in the window at ${String(size.width)}x${String(size.height)}, cut by no scroll box`, () => {
      mountRunInShell(size, dungeonAt({ phase: "pack", cards: CARD_IDS, keep: 2 }, { artifacts: RELICS }));
      // Under 501 px tall the page scrolls, so the player scrolls to the pack before the tap.
      cy.get(ts(dungeonMapTestid.packTear)).scrollIntoView().should("be.visible");
      cy.document().then((doc) => {
        const window_ = { top: 0, left: 0, right: size.width, bottom: footOf(doc) };
        const wrap = one(doc, ts(packWrapTestid(dungeonMapTestid.packTearObject)));
        const idle = wrap.getBoundingClientRect().width;
        const body = one(doc, ts(dungeonMapTestid.body));
        const room = body.getBoundingClientRect().height;
        one(doc, ts(dungeonMapTestid.packTear)).click();
        return new Cypress.Promise<void>((done) => {
          // React has rendered the tear by the next task; its animations are then stepped by hand.
          setTimeout(done, 0);
        }).then(() => {
          const animations = doc.getAnimations();
          expect(animations.length, "the tear is running").to.be.greaterThan(0);
          const tear = one(doc, ts(dungeonMapTestid.packTear));
          for (const at of TEAR_MOMENTS_MS) {
            for (const animation of animations) {
              animation.pause();
              animation.currentTime = at;
            }
            expectInside(wrap, window_, `the pack ${String(at)}ms into its tear`);
            expect(clipperOf(wrap.closest<HTMLElement>("button") ?? wrap), "what cuts the pack").to.eq(null);
            expect(getComputedStyle(tear).position, "lifted out of the body").to.eq("fixed");
          }
          expect(wrap.getBoundingClientRect().width, "swollen past twice").to.be.greaterThan(idle * SWELL_MIN);
          expect(body.getBoundingClientRect().height, "the page under it holds still").to.be.closeTo(room, EDGE_SLACK_PX);
          expect(doc.documentElement.scrollWidth, "the page's width").to.be.at.most(size.width);
        });
      });
    });
  }
});

for (const size of ONE_SCREEN_SIZES) {
  const window_ = { top: 0, left: 0, right: size.width, bottom: size.height };

  describe(`R1581000 the dungeon's run screens at ${String(size.width)}x${String(size.height)}`, () => {
    it("R1581000 the run's screens are one screen and their body scrolls", () => {
      for (const screen of ONE_SCREENS) {
        mountRun(size, dungeonAt(screen.phase, { artifacts: RELICS }));
        if (screen.phase.phase === "pack") {
          expectTappable(dungeonMapTestid.packTear);
          cy.get(ts(dungeonMapTestid.packTear)).click();
          cy.get(ts(dungeonMapTestid.packCounter)).should("exist");
        }
        cy.get(ts(screen.testid)).should("exist");
        cy.document().should((doc) => {
          const body = expectOneScreen(doc, size.height, screen.name);
          if (screen.long) expect(body.scrollHeight, `${screen.name}: more than its room`).to.be.greaterThan(body.clientHeight);
          if (body.scrollHeight > body.clientHeight) {
            body.scrollTop = body.scrollHeight;
            expect(body.scrollTop, `${screen.name}: the body scrolls`).to.be.greaterThan(0);
          }
          expect(body.scrollWidth, `${screen.name}: the body's width`).to.be.at.most(body.clientWidth);
          if (screen.cards === true) expectFacesFill(doc, screen.name);
        });
        if (screen.phase.phase === "pack") expectPickRinged(CARD_IDS[0] ?? "");
        if (screen.phase.phase === "reward") {
          for (let index = 0; index < REWARD_PACKS; index += 1) expectTappable(dungeonMapTestid.pack(index));
        }
      }
    });

    it("R1581000 a refused Buy at the shop's foot shows its reason and the Coins", () => {
      const refusal = "50 Coins needed, 30 held";
      mountRun(size, dungeonAt(CARD_STOCK, { artifacts: RELICS, coins: 30 }, () => ({ say: () => refusal })));
      const last = ts(dungeonMapTestid.shopBuy(5));
      cy.get(last).scrollIntoView();
      cy.get(last).click();
      cy.get(ts(dungeonMapTestid.refusal)).should("contain", refusal);
      cy.document().should((doc) => {
        expectOneScreen(doc, size.height, "shop");
        expect(one(doc, ts(dungeonMapTestid.body)).scrollTop, "scrolled to the last item").to.be.greaterThan(0);
        for (const testid of [dungeonMapTestid.refusal, dungeonMapTestid.coins, dungeonMapTestid.hp]) {
          expectInside(one(doc, ts(testid)), window_, testid);
        }
        expect(one(doc, ts(dungeonMapTestid.artifacts)).clientHeight, "the relics' rows").to.be.at.most(RELICS_MAX_PX);
      });
    });

    it("R1581000 the button that finishes a run screen stays in view while its cards scroll", () => {
      for (const screen of FINISHING) {
        openFinishing(size, screen);
        for (const share of [0, 0.5, 1]) {
          cy.document().should((doc) => {
            const where = `${screen.name}, ${String(share)} of the way down`;
            const body = expectOneScreen(doc, size.height, screen.name);
            const room = body.scrollHeight - body.clientHeight;
            expect(room, `${screen.name}: more than its room`).to.be.greaterThan(0);
            body.scrollTop = room * share;
            expectInView(doc, one(doc, ts(screen.finish)), where);
            // While the list runs on below, the row sits on the body's foot: an offset would float it over cards.
            if (share < 1) {
              expect(finishRow(doc).bottom, `${where}: the row's foot`).to.be.closeTo(
                body.getBoundingClientRect().bottom,
                EDGE_SLACK_PX,
              );
            }
          });
        }
      }
    });

    it("R1581000 the last card and the last Level up clear the finishing row", () => {
      for (const screen of FINISHING) {
        openFinishing(size, screen);
        cy.document().then((doc) => {
          const body = one(doc, ts(dungeonMapTestid.body));
          body.scrollTop = body.scrollHeight;
        });
        expectAboveRow(screen.last);
        cy.get(ts(screen.last)).click({ scrollBehavior: false });
      }
      mountRunInShell(size, dungeonAt(CARD_STOCK, { artifacts: RELICS }));
      focusBehindRow(dungeonMapTestid.shopRemove(DECK_SIZE - 1), (doc) => one(doc, ts(dungeonMapTestid.body)));
    });

    it("R1581000 the map opens on its live row or the current node", () => {
      const rows = 12;
      const map: RunState["map"] = Array.from({ length: rows }, (_, row): RunNode[] =>
        [2, 4].map((column) => ({
          kind: "campfire",
          enemy: null,
          event: null,
          artifact: null,
          column,
          next: row === rows - 1 ? [] : [0, 1],
        })),
      );
      /** Each node `testids` names lies inside both the map's own box and the body. */
      const expectShown = (testids: readonly string[]): void => {
        cy.document().should((doc) => {
          const body = expectOneScreen(doc, size.height, "map");
          const box = one(doc, ".dungeon-run-map__scroll").getBoundingClientRect();
          for (const testid of testids) {
            const node = one(doc, ts(testid));
            expectInside(node, box, `${testid} in the map's box`);
            expectInside(node, body.getBoundingClientRect(), `${testid} in the body`);
          }
        });
      };

      mountRun(size, dungeonAt({ phase: "map" }, { map, row: null, artifacts: RELICS }));
      expectShown([dungeonMapTestid.mapNode(0, 0), dungeonMapTestid.mapNode(0, 1)]);

      mountRun(size, dungeonAt(CARD_STOCK, { map, row: 5, col: 0, artifacts: RELICS })).then(({ rerender }) => {
        cy.get(ts(dungeonMapTestid.body)).scrollTo("bottom");
        cy.get(ts(dungeonMapTestid.body)).its("0.scrollTop").should("be.greaterThan", 0);
        cy.then(() => rerender(<RunScreen dungeon={dungeonAt({ phase: "map" }, { map, row: 5, col: 0, artifacts: RELICS })} />));
      });
      expectShown([dungeonMapTestid.mapNode(5, 0)]);
    });
  });
}

describe("R1581000 the dungeon's finishing row on a phone on its side", () => {
  it("R1581000 on a phone on its side the finishing row covers only its own height", () => {
    for (const size of SIDEWAYS_SIZES) {
      const name = `${String(size.width)}x${String(size.height)}`;
      mountRunInShell(size, dungeonAt(CARD_STOCK, { artifacts: RELICS }));
      cy.get(ts(dungeonMapTestid.shopLeave)).should("exist");
      cy.document().then((doc) => {
        doc.documentElement.scrollTop = (doc.documentElement.scrollHeight - size.height) / 2;
      });
      cy.document().should((doc) => {
        const page = doc.documentElement;
        expect(page.scrollHeight, `${name}: the page scrolls`).to.be.greaterThan(size.height);
        expect(page.scrollTop, `${name}: part-way down`).to.be.greaterThan(0);
        const body = one(doc, ts(dungeonMapTestid.body));
        expect(body.scrollHeight, `${name}: the body does not`).to.be.at.most(body.clientHeight);
        expectInView(doc, one(doc, ts(dungeonMapTestid.shopLeave)), name);
        const row = one(doc, ".finish-row");
        const style = getComputedStyle(row);
        const own =
          one(doc, ts(dungeonMapTestid.shopLeave)).getBoundingClientRect().height +
          parseFloat(style.paddingTop) +
          parseFloat(style.paddingBottom) +
          parseFloat(style.borderTopWidth);
        expect(row.getBoundingClientRect().height, `${name}: the row's height`).to.be.closeTo(own, EDGE_SLACK_PX);
        expect(row.getBoundingClientRect().bottom, `${name}: the row's foot`).to.be.closeTo(footOf(doc), EDGE_SLACK_PX);
      });
      focusBehindRow(dungeonMapTestid.shopRemove(DECK_SIZE - 1), (doc) => doc.documentElement);
    }
  });
});

describe("R2617000 a run card's preview on a phone", () => {
  it("R2617000 a card's preview draws over the Your run dialog", () => {
    mountRun(PHONE, dungeonAt(CARD_STOCK));
    cy.get(ts(dungeonMapTestid.yourRun)).click();
    cy.get(ts(dungeonMapTestid.panelCard(0))).trigger("pointerover", {
      eventConstructor: "PointerEvent",
      pointerType: "mouse",
      pointerId: 1,
      isPrimary: true,
    });
    cy.get(ts(INSPECT_HOVER)).then(($preview) => {
      // The preview takes no pointer, so `elementFromPoint` would pass through it: give it one to read the stack.
      $preview.css("pointer-events", "auto");
    });
    cy.document().should((doc) => {
      const face = one(doc, `${ts(INSPECT_HOVER)} ${ts(INSPECT_FACE)}`).getBoundingClientRect();
      const x = face.left + face.width / 2;
      const y = face.top + face.height / 2;
      const panel = one(doc, ".dungeon-run-panel").getBoundingClientRect();
      expect(x > panel.left && x < panel.right && y > panel.top && y < panel.bottom, "over the dialog").to.eq(true);
      expect(doc.elementFromPoint(x, y)?.closest(ts(INSPECT_HOVER)) ?? null, "the preview is on top").not.to.eq(null);
    });
  });

  it("R2617000 a disabled card's pointer reaches its wrapper", () => {
    mountRun(PHONE, dungeonAt(CARD_STOCK, { coins: 0, tickets: 0 }));
    cy.get(ts(dungeonMapTestid.shopAction("remove"))).click();
    cy.get(ts(dungeonMapTestid.shopRemove(0))).should("be.disabled").scrollIntoView();
    cy.document().should((doc) => {
      const button = one(doc, ts(dungeonMapTestid.shopRemove(0)));
      const box = button.getBoundingClientRect();
      const hit = doc.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
      expect(hit, "what the pointer hits").to.eq(button.parentElement);
      expect(button.parentElement?.getBoundingClientRect().width, "the wrapper's width").to.be.closeTo(box.width, EDGE_SLACK_PX);
    });
  });
});
