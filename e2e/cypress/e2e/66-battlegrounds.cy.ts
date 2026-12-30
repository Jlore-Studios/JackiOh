// 66 — Battlegrounds' screens (issues #9260, #9261; SPEC §18), with no server: `/dev/battlegrounds` on the e2e build, a game of
// one person against seven bots, the same each time from a seed the page finds (`fits`). The hero pick, the first shop, a find, an augment
// pick and a late shop each fit one screen at every one of `MENU_SIZES`, their controls taking a tap across 44x44 px
// (R2122000) and axe finding nothing serious at the two `viewports`, and at a phone held on its side. There and on two
// more such phones (#9527) every Pick is reached, no two of the shop's controls overlap, a card is at least 44 px wide,
// and nothing lies under a notch or a home bar. The first shop's header names its clock and keeps one row on three
// upright phones (#9977). Its counter's row is whole on the first layout and a later one (#10156). On the way, on an upright phone, a card is bought by a drag and played by one onto a lane
// (#10225), and a refusal read. A whole game, its cards played by taps,
// is then played from the hero pick to the places: a fight watched to its end and the rest skipped, the damage's sum and
// the last screen held to the same checks. The hero pick and a late shop are held to them again with everyone in
// cosmetics, the backdrop filling both, and a fight wears each side's own (#9962). With `--expose shots=1` each screen is pictured, desktop and phone.

import { E2E_BUYING_ROUNDS, E2E_HERO, E2E_LATE_ROUND, E2E_WATCHED_ROUND } from "../../../apps/web/src/battlegrounds/e2eSeed.ts";
import { bgTestid } from "../../../apps/web/src/battlegrounds/testids.ts";
import { expectNoBlockingViolations } from "../../support/a11y.ts";
import { MENU_SIZES, viewports } from "../../support/config.ts";
import { evidenceShot } from "../../support/evidence.ts";
import { emulateTouch, expectHitAreas, HIT_MIN_PX } from "../../support/hitAreas.ts";
import { ts } from "../../support/testids.ts";
import { dragTo } from "../../support/ux.ts";

/** Mirrors `paths.battlegroundsDev` in apps/web/src/net/navigate.ts. */
const ROUTE = "/dev/battlegrounds";

/** The page loads the engine, then plays the bots' turns on its main thread. */
const BOOT_TIMEOUT = 60_000;

/** More rounds than a game of eight goes to. */
const ROUNDS_MOST = 30;

/** The most a fight's playback takes, or the bots' rounds once the person is out. */
const WATCH_TIMEOUT = 120_000;

/** A rounded pixel. */
const SLACK_PX = 1;

/** A phone on its side (#9527): `checkScreen` runs it, and the sideways measures run it with the other two. */
const SIDEWAYS = { width: 844, height: 390 };
const PHONES_SIDEWAYS = [{ width: 667, height: 375 }, { width: 932, height: 430 }, SIDEWAYS];

/** Upright phones, narrowest first, whose shop header is one row (#9977). It ends at the size later steps drag and tap at. */
const PHONES_UPRIGHT = [{ width: 360, height: 740 }, { width: 375, height: 667 }, viewports.phone];

/** The narrowest phones either way up, and three more, for the counter's row (#10156). It ends at the size later steps drag and tap at. */
const COUNTER_SIZES = [{ width: 320, height: 568 }, { width: 568, height: 320 }, SIDEWAYS, { width: 440, height: 956 }, viewports.phone];

/** The most a round control of the counter is across, in CSS px (shop.css's `.bg-control`). */
const CONTROL_MOST_PX = 84;

/** A sideways iPhone's home bar and notch, in CSS px. */
const INSETS = { bottom: 34, left: 59 };

/** The screen, and a window over it, show all they hold: no page scroll, nothing cut off, nothing past the edge. */
function expectFits(): void {
  cy.window().should((win) => {
    const { document: doc } = win;
    expect(doc.documentElement.scrollHeight, "the page's height").to.be.at.most(win.innerHeight);
    expect(doc.documentElement.scrollWidth, "the page's width").to.be.at.most(win.innerWidth);
    for (const selector of [ts(bgTestid.screen), ".bg-hero", ".dialog"]) {
      for (const box of doc.querySelectorAll(selector)) {
        expect(box.scrollHeight, `${selector}'s height`).to.be.at.most(box.clientHeight + SLACK_PX);
        expect(box.scrollWidth, `${selector}'s width`).to.be.at.most(box.clientWidth + SLACK_PX);
      }
    }
    // The hand alone scrolls, sideways, inside itself.
    for (const control of doc.querySelectorAll(`${ts(bgTestid.screen)} :is(button, .zone, .bg-tavern .bg-card)`)) {
      const box = control.getBoundingClientRect();
      const name = control.getAttribute("data-testid") ?? control.className;
      expect(box.width * box.height, `${name} is drawn`).to.be.greaterThan(0);
      expect(Math.min(box.left, box.top), `${name} starts inside the window`).to.be.at.least(-SLACK_PX);
      expect(box.right, `${name} ends inside the window`).to.be.at.most(win.innerWidth + SLACK_PX);
      expect(box.bottom, `${name} ends inside the window`).to.be.at.most(win.innerHeight + SLACK_PX);
    }
  });
}

/** Every animation that ends has ended: a fight's result fades in line by line, and axe reads a half-faded line as dim. */
function expectStill(): void {
  cy.document().should((doc) => {
    const moving = doc
      .getAnimations()
      .filter((animation) => animation.playState === "running" && animation.effect?.getComputedTiming().endTime !== Infinity);
    expect(moving, "the animations still running").to.have.length(0);
  });
}

/** One screen at every size: it fits, its controls take a finger, and axe passes it at the two `viewports`. */
function checkScreen(name: string): void {
  // The sideways phone first: later steps drag and tap at the last size, which stays the upright phone.
  for (const size of [SIDEWAYS, ...MENU_SIZES]) {
    cy.viewport(size.width, size.height);
    expectFits();
    expectHitAreas(size);
    const shown = Object.values(viewports).find((viewport) => viewport.width === size.width && viewport.height === size.height);
    if (shown === undefined) continue;
    expectStill();
    expectNoBlockingViolations(ROUTE);
    evidenceShot(`battlegrounds-${name}-${shown.label}`, { capture: "viewport", overwrite: true });
  }
}

/** On each sideways phone every hero shows a portrait, and every Pick can be scrolled to and takes the tap. */
function checkHeroesSideways(): void {
  for (const { width, height } of PHONES_SIDEWAYS) {
    cy.viewport(width, height);
    cy.window().should((win) => {
      expect([win.innerWidth, win.innerHeight], "the viewport asked for").to.deep.eq([width, height]);
      const heroes = [...win.document.querySelectorAll(".bg-hero")];
      expect(heroes, "the heroes offered").to.have.length(4);
      for (const hero of heroes) {
        const portrait = hero.querySelector(".bg-portrait")?.getBoundingClientRect();
        expect(Math.min(portrait?.width ?? 0, portrait?.height ?? 0), "a portrait's size").to.be.greaterThan(0);
        const pick = hero.querySelector("button");
        pick?.scrollIntoView({ block: "nearest" });
        const box = pick?.getBoundingClientRect() ?? new DOMRect();
        expect(box.height, "a Pick's height").to.be.at.least(HIT_MIN_PX - SLACK_PX);
        expect(Math.min(box.left, box.top), "a Pick starts inside the window").to.be.at.least(-SLACK_PX);
        expect(box.right, "a Pick ends inside the window").to.be.at.most(win.innerWidth + SLACK_PX);
        expect(box.bottom, "a Pick ends inside the window").to.be.at.most(win.innerHeight + SLACK_PX);
        expect(win.document.elementFromPoint((box.left + box.right) / 2, (box.top + box.bottom) / 2), "what a tap on Pick reaches").to.eq(pick);
      }
    });
  }
}

/** The shop's buttons, each inside the window and none over another. */
function expectButtonsApart(win: Window): void {
  const buttons = [...win.document.querySelectorAll(`${ts(bgTestid.shop)} button`)];
  const boxes = buttons.map((button) => ({ name: button.getAttribute("data-testid") ?? button.textContent, box: button.getBoundingClientRect() }));
  const problems: string[] = [];
  boxes.forEach(({ name, box }, index) => {
    if (box.left < -SLACK_PX || box.top < -SLACK_PX || box.right > win.innerWidth + SLACK_PX || box.bottom > win.innerHeight + SLACK_PX) problems.push(`${name} leaves the window`);
    for (const other of boxes.slice(index + 1)) {
      const across = Math.min(box.right, other.box.right) - Math.max(box.left, other.box.left);
      const down = Math.min(box.bottom, other.box.bottom) - Math.max(box.top, other.box.top);
      if (across > SLACK_PX && down > SLACK_PX) problems.push(`${name} is over ${other.name}`);
    }
  });
  expect(problems, "the shop's buttons").to.deep.eq([]);
}

/** On each sideways phone the shop's buttons keep apart, with a card for sale chosen and not, its cards are wide enough and its icons take a finger. */
function checkShopSideways(): void {
  const rows = [`${ts(bgTestid.tavern)} .bg-card`, '.bg-row[data-area="units"] .bg-card', `${ts(bgTestid.hand)} .bg-card`];
  for (const { width, height } of PHONES_SIDEWAYS) {
    cy.viewport(width, height);
    cy.window().should((win) => {
      expect([win.innerWidth, win.innerHeight], "the viewport asked for").to.deep.eq([width, height]);
      expectButtonsApart(win);
      for (const selector of rows) {
        const widths = [...win.document.querySelectorAll(selector)].map((card) => card.getBoundingClientRect().width);
        expect(widths, selector).to.not.deep.eq([]);
        expect(Math.min(...widths), `${selector} at ${String(width)}x${String(height)}`).to.be.at.least(HIT_MIN_PX);
      }
    });
    expectHitAreas({ width, height });
    // Chosen, a card for sale puts Buy in the bar; chosen again, it is put down.
    cy.get(`${ts(bgTestid.tavern)} .bg-card`).first().click();
    cy.get(ts(bgTestid.buy)).should("be.visible");
    cy.window().should(expectButtonsApart);
    cy.get(`${ts(bgTestid.tavern)} .bg-card`).first().click();
    cy.get(ts(bgTestid.buy)).should("not.exist");
  }
}

/**
 * The shop's header with its clock named (#9977): one row on an upright phone, inside its strip on a sideways one, no
 * item over another, and the clock's words centered with the rest on a desktop.
 */
function checkShopHead(): void {
  const items = (win: Window): { name: string; box: DOMRect }[] =>
    [...win.document.querySelectorAll(".bg-head > :is(h1, span, button)")].map((item) => {
      // What is drawn: a button's own box, and the words of the rest, whose boxes may be wider or narrower.
      const words = win.document.createRange();
      words.selectNodeContents(item);
      return { name: item.textContent, box: (item.tagName === "BUTTON" ? item : words).getBoundingClientRect() };
    });
  const { desktop } = viewports;
  for (const { width, height } of [desktop, ...PHONES_SIDEWAYS, ...PHONES_UPRIGHT]) {
    cy.viewport(width, height);
    cy.window().should((win) => {
      expect([win.innerWidth, win.innerHeight], "the viewport asked for").to.deep.eq([width, height]);
      const at = `at ${String(width)}x${String(height)}`;
      const head = win.document.querySelector(".bg-head")?.getBoundingClientRect() ?? new DOMRect();
      expect(win.document.querySelector(ts(bgTestid.clock))?.textContent, "the clock's words").to.match(/^Time left \d/);
      const drawn = items(win);
      drawn.forEach(({ name, box }, index) => {
        expect(box.left, `${name} starts inside the header ${at}`).to.be.at.least(head.left - SLACK_PX);
        expect(box.right, `${name} ends inside the header ${at}`).to.be.at.most(head.right + SLACK_PX);
        expect(box.top, `${name} starts under the header's top ${at}`).to.be.at.least(head.top - SLACK_PX);
        expect(box.bottom, `${name} ends over the header's foot ${at}`).to.be.at.most(head.bottom + SLACK_PX);
        for (const other of drawn.slice(index + 1)) {
          const across = Math.min(box.right, other.box.right) - Math.max(box.left, other.box.left);
          const down = Math.min(box.bottom, other.box.bottom) - Math.max(box.top, other.box.top);
          expect(Math.min(across, down), `${name} over ${other.name} ${at}`).to.be.at.most(SLACK_PX);
        }
      });
      if (width === desktop.width) {
        const clock = drawn.find(({ name }) => name.startsWith("Time left"))?.box ?? new DOMRect();
        expect((clock.left + clock.right) / 2, "the clock's middle").to.be.closeTo((head.left + head.right) / 2, SLACK_PX);
      }
      if (width > height) return;
      const title = win.document.querySelector(".bg-head h1");
      const words = win.document.createRange();
      if (title !== null) words.selectNodeContents(title);
      expect(words.getClientRects(), `the title's lines ${at}`).to.have.length(1);
      expect(head.height, `the header's height ${at}`).to.be.at.most(HIT_MIN_PX + SLACK_PX);
    });
  }
}

/** The counter's row: Tier up, the keeper, Refresh and Freeze whole inside the window, apart, and the buttons round. */
function expectCounter(win: Window, at: string): void {
  const boxOf = (selector: string): DOMRect => win.document.querySelector(selector)?.getBoundingClientRect() ?? new DOMRect();
  const row = boxOf(".bg-counter");
  const side = Math.min(row.height, CONTROL_MOST_PX);
  const buttons = [bgTestid.tierUp, bgTestid.refresh, bgTestid.freeze].map((id) => ({ name: id, box: boxOf(ts(id)) }));
  const parts = [...buttons, { name: "keeper", box: boxOf(".bg-keeper") }];
  for (const { name, box } of [...parts, { name: "face", box: boxOf(".bg-keeper .bg-bartender__face") }]) {
    expect(box.width * box.height, `${name} is drawn ${at}`).to.be.greaterThan(0);
    expect(Math.min(box.left, box.top), `${name} starts inside the window ${at}`).to.be.at.least(-SLACK_PX);
    expect(box.right, `${name} ends inside the window ${at}`).to.be.at.most(win.innerWidth + SLACK_PX);
    expect(box.bottom, `${name} ends inside the window ${at}`).to.be.at.most(win.innerHeight + SLACK_PX);
  }
  for (const { name, box } of buttons) {
    expect(box.width, `${name}'s width ${at}`).to.be.closeTo(side, SLACK_PX);
    expect(box.height, `${name}'s height ${at}`).to.be.closeTo(side, SLACK_PX);
    for (const other of parts) {
      if (other.name === name) continue;
      const across = Math.min(box.right, other.box.right) - Math.max(box.left, other.box.left);
      const down = Math.min(box.bottom, other.box.bottom) - Math.max(box.top, other.box.top);
      expect(Math.min(across, down), `${name} over ${other.name} ${at}`).to.be.at.most(SLACK_PX);
    }
  }
}

/**
 * The counter's row on the first layout and on a later one (#10156). WebKit's fault does not show in Chromium, so this
 * guards the sizes; battlegrounds/layout.test.ts holds the rules that keep WebKit right.
 */
function checkCounter(): void {
  for (const { width, height } of COUNTER_SIZES) {
    const at = `at ${String(width)}x${String(height)}`;
    cy.viewport(width, height);
    cy.window().should((win) => {
      expect([win.innerWidth, win.innerHeight], "the viewport asked for").to.deep.eq([width, height]);
      expectCounter(win, at);
    });
    cy.get(".bg-counter").then(($row) => {
      const row = $row[0] as HTMLElement;
      row.style.display = "none";
      void row.offsetWidth;
      row.style.display = "";
    });
    cy.window().should((win) => {
      expectCounter(win, `${at}, laid out again`);
    });
  }
}

/**
 * The notch and the home bar, stood in for by the screen's own padding (the sheet's `env()` insets, which
 * battlegrounds/layout.test.ts holds, are 0 here): no control lies under them.
 */
function checkInsets(): void {
  cy.viewport(SIDEWAYS.width, SIDEWAYS.height);
  cy.get(ts(bgTestid.screen)).invoke("css", { paddingBottom: `${String(INSETS.bottom)}px`, paddingLeft: `${String(INSETS.left)}px` });
  cy.window().should((win) => {
    const controls = [...win.document.querySelectorAll(`${ts(bgTestid.screen)} :is(button, .zone, .bg-card, .bg-standing)`)];
    expect(controls, "the shop's controls").to.not.deep.eq([]);
    // The hand scrolls sideways inside itself: what it holds past its edge is not under anything.
    const under = controls.filter((control) => {
      const box = control.getBoundingClientRect();
      return box.left < INSETS.left - SLACK_PX || box.bottom > win.innerHeight - INSETS.bottom + SLACK_PX;
    });
    expect(under.map((control) => control.getAttribute("data-testid") ?? control.className), "controls under the insets").to.deep.eq([]);
  });
  cy.get(ts(bgTestid.screen)).invoke("css", { paddingBottom: "", paddingLeft: "" });
}

/** R9962002: the backdrop the viewer wears covers all of `screen`, at both `viewports`. */
function expectBackdropFills(screen: string): void {
  for (const { width, height } of Object.values(viewports)) {
    cy.viewport(width, height);
    cy.window().should((win) => {
      const whole = win.document.querySelector(screen)?.getBoundingClientRect() ?? new DOMRect();
      const drawn = win.document.querySelector(`${screen} > .board-backdrop`)?.getBoundingClientRect() ?? new DOMRect();
      expect(whole.height, `${screen} is drawn`).to.be.greaterThan(0);
      for (const side of ["left", "top", "right", "bottom"] as const) {
        expect(drawn[side], `the backdrop's ${side} at ${String(width)}x${String(height)}`).to.be.closeTo(whole[side], SLACK_PX);
      }
    });
  }
}

/** The two `viewports`, pictured while something moves on them. */
function picture(name: string): void {
  for (const { label, width, height } of Object.values(viewports)) {
    cy.viewport(width, height);
    evidenceShot(`battlegrounds-${name}-${label}`, { capture: "viewport", overwrite: true });
  }
}

/** The first Unit for sale, bought and stood on `lane`: itself, or the Radiant copy it completes, which gives a find (R9249002). */
function buyFor(lane: number): void {
  cy.get(`${ts(bgTestid.tavern)} .bg-card`)
    .first()
    .invoke("attr", "data-testid")
    .then((card = "") => {
      cy.get(ts(card)).click();
      cy.get(ts(bgTestid.buy)).click();
      cy.get(`${ts(bgTestid.tavern)} ${ts(card)}`).should("not.exist");
    });
  cy.get(`${ts(bgTestid.hand)} .bg-card`).last().click();
  cy.get(ts(bgTestid.zone("units", lane))).click();
  cy.get(`${ts(bgTestid.zone("units", lane))} .bg-card`).should("exist");
  cy.get("body").then(($body) => {
    if ($body.find(ts(bgTestid.find)).length === 0) return;
    cy.get(`${ts(bgTestid.find)} .bg-card`).first().click();
    cy.get(ts(bgTestid.find)).should("not.exist");
  });
}

/** From `round`'s shop to the person's place. */
function playFrom(round: number): void {
  expect(round, "the round").to.be.at.most(ROUNDS_MOST);
  cy.get(`${ts(bgTestid.shop)}, ${ts(bgTestid.place)}`, { timeout: BOOT_TIMEOUT }).then(($screen) => {
    if ($screen.is(ts(bgTestid.place))) return;
    cy.get(`${ts(bgTestid.shop)} h1`).should("have.text", `Round ${String(round)}`);
    cy.get("body").then(($body) => {
      if ($body.find(ts(bgTestid.augments)).length > 0) cy.get(`${ts(bgTestid.augments)} .button-primary`).first().click();
    });
    if (round <= E2E_BUYING_ROUNDS) buyFor(round);
    cy.get(ts(bgTestid.ready)).click();
    if (round === E2E_WATCHED_ROUND) {
      cy.get(`${ts(bgTestid.battle)}[data-step="2"]`, { timeout: BOOT_TIMEOUT }).should("be.visible");
      picture("fight");
      cy.get(ts(bgTestid.fight), { timeout: WATCH_TIMEOUT }).should("be.visible");
      checkScreen("fight-result");
    } else {
      cy.get(ts(bgTestid.skip), { timeout: BOOT_TIMEOUT }).click();
    }
    cy.get(ts(bgTestid.next)).click();
    playFrom(round + 1);
  });
}

describe("66 Battlegrounds", () => {
  before(() => {
    emulateTouch(true);
  });
  after(() => {
    emulateTouch(false);
  });

  it("the hero pick, the first shop and a find fit every screen", () => {
    cy.visit(`${ROUTE}?fits=opening`);
    cy.get(ts(bgTestid.heroPick), { timeout: BOOT_TIMEOUT }).should("be.visible");
    checkScreen("hero-pick");
    checkHeroesSideways();

    cy.get(ts(bgTestid.hero(E2E_HERO))).click();
    cy.get(ts(bgTestid.shop), { timeout: BOOT_TIMEOUT }).should("be.visible");
    checkScreen("early-shop");
    checkShopHead();
    checkCounter();

    // Too little gold, in words.
    cy.get(ts(bgTestid.tierUp)).click();
    cy.get(ts(bgTestid.refusal)).should("contain.text", "Not enough gold");

    // Bought by a drag; let go outside the field it stays in the hand, and let go on a lane it is played there.
    cy.get(`${ts(bgTestid.tavern)} .bg-card`)
      .first()
      .invoke("attr", "data-testid")
      .then((card = "") => {
        dragTo(ts(card), ts(bgTestid.hand));
        dragTo(ts(card), "outside");
        cy.get(`${ts(bgTestid.hand)} ${ts(card)}`).should("exist");
        cy.get(`${ts(bgTestid.shop)} .bg-row .bg-card`).should("not.exist");
        dragTo(ts(card), ts(bgTestid.zone("units", 3)));
        cy.get(`${ts(bgTestid.zone("units", 3))} ${ts(card)}`).should("exist");
      });

    // Ready, the fight skipped to its result, and the next shop.
    cy.get(ts(bgTestid.ready)).click();
    cy.get(ts(bgTestid.skip), { timeout: BOOT_TIMEOUT }).click();
    cy.get(ts(bgTestid.next), { timeout: BOOT_TIMEOUT }).click();
    cy.get(`${ts(bgTestid.shop)} h1`, { timeout: BOOT_TIMEOUT }).should("have.text", "Round 2");

    // Round 1's gold went on the Unit.
    cy.get(ts(bgTestid.power)).click();
    cy.get(ts(bgTestid.find)).should("be.visible");
    checkScreen("find");
    cy.get(ts(bgTestid.findClose)).click();
    cy.get(ts(bgTestid.find)).should("not.exist");
    cy.get(ts(bgTestid.findOpen)).click();
    cy.get(`${ts(bgTestid.find)} .bg-card`).first().click();
    cy.get(ts(bgTestid.find)).should("not.exist");
  });

  it("the augment pick and a late shop fit every screen", () => {
    cy.visit(`${ROUTE}?fits=late&skip=${String(E2E_LATE_ROUND)}`);
    cy.get(ts(bgTestid.augments), { timeout: BOOT_TIMEOUT }).should("be.visible");
    checkScreen("augment-pick");

    cy.get(`${ts(bgTestid.augments)} .button-primary`).first().click();
    cy.get(ts(bgTestid.augments)).should("not.exist");
    cy.get(`${ts(bgTestid.shop)} .bg-row[data-area="units"] .bg-card`).should("have.length", 5);
    checkScreen("late-shop");
    // The pick may give a find, which lies over the shop until it is stepped away from.
    cy.get("body").then(($body) => {
      if ($body.find(ts(bgTestid.find)).length > 0) cy.get(ts(bgTestid.findClose)).click();
    });
    cy.get(ts(bgTestid.find)).should("not.exist");
    checkShopSideways();
    checkInsets();
  });

  it("R9962002 the hero pick, a late shop and a fight wear everyone's cosmetics, and still fit", () => {
    cy.visit(`${ROUTE}?fits=opening&cosmetics=1`);
    cy.get(ts(bgTestid.heroPick), { timeout: BOOT_TIMEOUT }).should("be.visible");
    expectBackdropFills(".bg-pick");
    checkScreen("cosmetics-hero-pick");

    cy.viewport(viewports.desktop.width, viewports.desktop.height);
    cy.visit(`${ROUTE}?fits=late&skip=${String(E2E_LATE_ROUND)}&cosmetics=1`);
    cy.get(`${ts(bgTestid.augments)} .button-primary`, { timeout: BOOT_TIMEOUT }).first().click();
    cy.get(ts(bgTestid.augments)).should("not.exist");
    cy.get("body").then(($body) => {
      if ($body.find(ts(bgTestid.find)).length > 0) cy.get(`${ts(bgTestid.find)} .bg-card`).first().click();
    });
    cy.get(ts(bgTestid.find)).should("not.exist");
    cy.get(".bg-mat[data-table]").should("be.visible");
    // A Radiant copy keeps its own gold.
    const lane = `${ts(bgTestid.shop)} .bg-row[data-area="units"] .bg-card`;
    cy.get(lane).should("have.length", 5);
    cy.get(`${lane}:not([data-radiant]) .cf[data-frame]`).should("have.length.at.least", 1);
    cy.get(`${lane}:not([data-radiant]) .cf:not([data-frame])`).should("not.exist");
    cy.get(`${ts(bgTestid.tavern)} .cf[data-frame]`).should("not.exist");
    expectBackdropFills(".bg-shop");
    checkScreen("cosmetics-shop");

    cy.get(ts(bgTestid.ready)).click();
    cy.get(`${ts(bgTestid.battle)}[data-step="2"]`, { timeout: BOOT_TIMEOUT }).should("be.visible");
    // Each half its own: the two seats' outfits differ in every slot (`devLoadouts.ts`).
    cy.get(".field").then(($field) => {
      const { table, theirTable } = $field[0]?.dataset ?? {};
      expect([table, theirTable].every((worn) => worn !== undefined) && table !== theirTable, `${String(table)} and ${String(theirTable)}`).to.eq(true);
    });
    picture("cosmetics-fight");
  });

  it("a whole game, from the hero pick to the places", () => {
    cy.viewport(viewports.desktop.width, viewports.desktop.height);
    cy.visit(`${ROUTE}?fits=whole`);
    cy.get(ts(bgTestid.heroPick), { timeout: BOOT_TIMEOUT }).should("be.visible");
    cy.get(".bg-hero button").first().click();
    playFrom(1);

    // Out, with the others still playing: the page plays them on.
    cy.get(ts(bgTestid.place)).should("contain.text", "You're out");
    picture("out");
    cy.get(ts(bgTestid.places), { timeout: WATCH_TIMEOUT }).should("have.focus");
    cy.get(".bg-placed").should("have.length", 8);
    checkScreen("places");
    cy.get(ts(bgTestid.again)).click();
    cy.get(ts(bgTestid.heroPick), { timeout: BOOT_TIMEOUT }).should("be.visible");
  });
});
