// 59 — the Infinite Assault (issue #4585, part G of #4576; docs/infinite-assault.md IA7, IA10): on the e2e
// build with no server, open `/assault`, take the week's Assault deck, Start, read level 1's briefing and
// open its fight, win level 1, reach level 2's briefing, reload and find the week's record and the open
// attempt kept on the device, then abandon and find the attempt ended and the record standing.
//
// The win reaches the attempt the way a finished fight's report does (R4733000): the fight's
// `fightOver`, held beside the kept attempt keyed to its attempt and level, is applied once on the next
// load. Playing a whole game to a win against the AI would make the spec long and tie it to one deal;
// the fight screen's own report is covered by `FightScreen.test.tsx`. Daily only, as every spec outside
// scripts/shard-specs.mjs's SMOKE.
//
// #8948: and the Tower's layout. On a phone the height line sits above a tower as wide as its block, every
// floor's name readable; on a desktop the panel is wider than the sign-in board's; no screen overflows
// sideways; and the next screen opens at its top.

import {
  ASSAULT_ATTEMPT_KEY,
  ASSAULT_HELD_KEY,
  ASSAULT_RECORDS_KEY,
  ASSAULT_STORAGE_VERSION,
} from "../../../apps/web/src/assault/config.ts";
import { assaultFightTestid } from "../../../apps/web/src/assault/fight/testids.ts";
import { assaultTestid } from "../../../apps/web/src/assault/testids.ts";
import { expectNoHorizontalOverflow, must, rectOf } from "../../support/layout.ts";
import { ts } from "../../support/testids.ts";
import { stored } from "../../support/ux.ts";

/** Mirrors `paths.tower` in apps/web/src/net/navigate.ts: the version picker. */
const TOWER = "/tower";

/** Mirrors `paths.towerInfiniteAssault` in apps/web/src/net/navigate.ts (#8350; `/assault` redirects to it). */
const ASSAULT = "/tower/infinite-assault";

/** The worker loads the engine, the card scripts and the AI before the fight's first board. */
const BOOT_TIMEOUT = 60_000;

/** A fresh device's first attempt of the week. */
const FIRST_ATTEMPT = 1;
const FIRST_LEVEL = 1;
const SECOND_LEVEL = 2;

/** The turns the held report says level 1 took; any count the attempt accepts. */
const WON_IN_TURNS = 9;

/** #8948's windows. The small phone is short, so the screen a press opens is itself long enough to stay scrolled. */
const SMALL_PHONE = { width: 360, height: 480 };
const LARGE_PHONE = { width: 390, height: 844 };
const DESKTOP = { width: 1440, height: 900 };

/** The least width an enemy's name takes on a phone's floor, in CSS pixels. */
const NAME_MIN_WIDTH = 150;

/** The sign-in board's cap (auth/tavern.css), which the Tower's panel outgrows, and the panel's own, in rem. */
const SIGN_IN_PANEL_WIDTH = 440;
const PANEL_MAX_REM = 64;

/** The day screen's ladder row opens with `Level {n}: `, then the level's enemy. */
const LADDER_PREFIX = /^Level \d+: /;

type StoredAttempt = {
  v: number;
  file: { setup: { date: string; source: string; startLevel: number; attempt: number }; actions: { kind: string }[] };
};
type StoredRecord = { date: string; best: number; checkpoints: number[]; attempts: number };
type StoredRecords = { v: number; days: Record<string, StoredRecord> };

function storedAttempt(): Cypress.Chainable<StoredAttempt | null> {
  return stored<StoredAttempt>(ASSAULT_ATTEMPT_KEY);
}

/** The one week this device has played. */
function storedRecord(date: string): Cypress.Chainable<StoredRecord | undefined> {
  return stored<StoredRecords>(ASSAULT_RECORDS_KEY).then((records) => {
    expect(records?.v).to.equal(ASSAULT_STORAGE_VERSION);
    return cy.wrap<StoredRecord | undefined>(records?.days[date], { log: false });
  });
}

function expectBriefing(level: number): void {
  cy.get(ts(assaultTestid.briefing), { timeout: BOOT_TIMEOUT })
    .should("be.visible")
    .and("contain.text", `Level ${String(level)}`);
  cy.get(ts(assaultTestid.fightStart)).should("be.visible").and("be.enabled");
}

/** #8948: the height line above the tower, the tower as wide as its block, and every floor's name readable. */
function expectPhoneTower(): void {
  cy.get(ts(assaultTestid.towerHeight)).should(($height) => {
    const height = must($height[0], "height line");
    const wrap = must(height.parentElement, "tower block");
    const frame = must(wrap.querySelector(".assault-tower-frame"), "tower frame");
    expect(rectOf(height).bottom, "the height line sits above the tower").to.be.at.most(rectOf(frame).top);
    expect(rectOf(frame).width, "the tower is as wide as its block").to.be.closeTo(rectOf(wrap).width, 1);
    const names = [...frame.querySelectorAll(".assault-floor__name")];
    expect(names.length, "the floors' names").to.be.greaterThan(0);
    for (const name of names) {
      expect(rectOf(name).width, name.textContent ?? "").to.be.at.least(NAME_MIN_WIDTH);
    }
  });
}

function expectWidePanel(): void {
  cy.get(".assault-panel").should(($panel) => {
    const panel = must($panel[0], "panel");
    const rem = Number.parseFloat(getComputedStyle(panel.ownerDocument.documentElement).fontSize);
    expect(rectOf(panel).width).to.be.greaterThan(SIGN_IN_PANEL_WIDTH).and.at.most(PANEL_MAX_REM * rem);
  });
}

/** The screen that is up, at a desktop's width and then a phone's: nothing runs past the side. */
function expectFitsBothWidths(): void {
  cy.viewport(DESKTOP.width, DESKTOP.height);
  expectWidePanel();
  expectNoHorizontalOverflow(DESKTOP);
  cy.viewport(SMALL_PHONE.width, SMALL_PHONE.height);
  expectNoHorizontalOverflow(SMALL_PHONE);
}

/** Presses `target` from as far down the page as it sits, and finds the screen it opens at its top. */
function pressLowAndExpectTop(target: () => Cypress.Chainable<JQuery>, opened: () => void): void {
  target().scrollIntoView();
  cy.window().its("scrollY").should("be.greaterThan", 0);
  target().click({ scrollBehavior: false });
  opened();
  cy.window().its("scrollY").should("equal", 0);
}

describe("59 Infinite Assault — the week's deck through level 1, kept over a reload, then abandoned", () => {
  beforeEach(() => {
    cy.clearLocalStorage();
  });

  it("starts on the week's deck, wins level 1, keeps the attempt over a reload and ends it on Abandon", () => {
    cy.visit(ASSAULT);
    // The page is a `display: contents` wrapper, which Cypress never counts as visible.
    cy.get(ts(assaultTestid.page), { timeout: BOOT_TIMEOUT }).should("exist");

    // The day screen: a fresh record, the tower, and the three deck sources.
    cy.get(ts(assaultTestid.record)).should("contain.text", "Best: level 0").and("contain.text", "Attempts: 0");
    cy.get(ts(assaultTestid.deckDay)).should("be.visible");
    cy.get(ts(assaultTestid.deckPreset)).should("exist");
    cy.get(ts(assaultTestid.deckSaved)).should("exist");
    cy.get(ts(assaultTestid.level(SECOND_LEVEL))).should("exist").and("not.have.attr", "data-beaten");
    // `have.attr` hands on the attribute, not the element, so the row is fetched again to read it.
    cy.get(ts(assaultTestid.level(FIRST_LEVEL))).should("not.have.attr", "data-beaten");
    cy.get(ts(assaultTestid.level(FIRST_LEVEL)))
      .find("span")
      .first()
      .invoke("text")
      .then((row) => {
        const enemy = row.replace(LADDER_PREFIX, "").trim();
        expect(enemy, `level 1's enemy in "${row}"`).to.not.equal("");
        cy.wrap(enemy).as("enemy");
      });

    // The week's Assault deck, from level 1.
    cy.get(ts(assaultTestid.option("day", 0))).check();
    cy.get(ts(assaultTestid.startLevel(FIRST_LEVEL))).should("be.checked");
    cy.get(ts(assaultTestid.start)).click();

    // Level 1's briefing names the enemy the ladder showed.
    expectBriefing(FIRST_LEVEL);
    cy.get<string>("@enemy").then((enemy) => {
      cy.get(ts(assaultTestid.briefing)).should("contain.text", enemy);
    });
    storedAttempt().then((attempt) => {
      expect(attempt?.v).to.equal(ASSAULT_STORAGE_VERSION);
      expect(attempt?.file.setup).to.include({ source: "dayDeck", startLevel: FIRST_LEVEL, attempt: FIRST_ATTEMPT });
      expect(attempt?.file.actions).to.deep.equal([]);
    });

    // The fight: the practice board against the level's enemy.
    cy.get(ts(assaultTestid.fightStart)).click();
    cy.get(ts(assaultFightTestid.screen), { timeout: BOOT_TIMEOUT }).should("be.visible");
    cy.get<string>("@enemy").then((enemy) => {
      cy.get(ts(assaultFightTestid.enemy), { timeout: BOOT_TIMEOUT }).should("contain.text", enemy);
    });
    cy.get(ts(assaultFightTestid.level)).should("contain.text", String(FIRST_LEVEL));
    storedAttempt().then((attempt) => {
      expect(attempt?.file.actions.map((action) => action.kind)).to.deep.equal(["fight"]);
    });

    // Level 1 won: its report, held beside the kept attempt (R4733000), is applied on the next load.
    cy.window().then((win) => {
      win.localStorage.setItem(
        ASSAULT_HELD_KEY,
        JSON.stringify({
          attempt: FIRST_ATTEMPT,
          level: FIRST_LEVEL,
          action: { kind: "fightOver", won: true, turns: WON_IN_TURNS },
        }),
      );
    });
    cy.reload();
    expectBriefing(SECOND_LEVEL);
    stored<unknown>(ASSAULT_HELD_KEY).should("equal", null);

    // Reloaded again: the open attempt still waits on level 2's briefing and the record holds level 1.
    cy.reload();
    expectBriefing(SECOND_LEVEL);
    storedAttempt().then((attempt) => {
      expect(attempt?.file.actions.map((action) => action.kind)).to.deep.equal(["fight", "fightOver"]);
      const date = attempt?.file.setup.date ?? "";
      storedRecord(date).should("deep.include", { best: FIRST_LEVEL, attempts: FIRST_ATTEMPT });
      cy.wrap(date).as("date");
    });

    // Abandon: the attempt ends, and the week's record stands.
    cy.get(ts(assaultTestid.briefing)).contains("button", "Abandon attempt").click();
    cy.get(ts(assaultTestid.briefing)).find('[role="alertdialog"]').contains("button", "Abandon attempt").click();
    cy.get(ts(assaultTestid.result)).should("be.visible").and("contain.text", "Attempt abandoned");
    cy.get(ts(assaultTestid.record))
      .should("contain.text", `Best: level ${String(FIRST_LEVEL)}`)
      .and("contain.text", `Attempts: ${String(FIRST_ATTEMPT)}`);
    storedAttempt().should("equal", null);
    cy.get<string>("@date").then((date) => {
      storedRecord(date).should("deep.include", { best: FIRST_LEVEL, attempts: FIRST_ATTEMPT });
    });

    // Back on the day screen, after a reload too: level 1 beaten, no attempt open, a new one may start.
    cy.get(ts(assaultTestid.result)).contains("button", "Back to this week").click();
    cy.reload();
    cy.get(ts(assaultTestid.page), { timeout: BOOT_TIMEOUT }).should("exist");
    cy.get(ts(assaultTestid.record))
      .should("contain.text", `Best: level ${String(FIRST_LEVEL)}`)
      .and("contain.text", `Attempts: ${String(FIRST_ATTEMPT)}`);
    cy.get(ts(assaultTestid.level(FIRST_LEVEL))).should("have.attr", "data-beaten", "true");
    cy.get(ts(assaultTestid.level(FIRST_LEVEL))).should("contain.text", "Beaten");
    cy.get(ts(assaultTestid.level(SECOND_LEVEL))).should("not.have.attr", "data-beaten");
    cy.get(ts(assaultTestid.level(SECOND_LEVEL))).should("not.contain.text", "Beaten");
    cy.get(ts(assaultTestid.start)).should("be.visible");
    cy.get(ts(assaultTestid.resume)).should("not.exist");
  });

  it("#8948 the Tower fits a phone and uses a desktop's width", () => {
    cy.viewport(SMALL_PHONE.width, SMALL_PHONE.height);
    cy.visit(TOWER);
    cy.get(ts(assaultTestid.picker), { timeout: BOOT_TIMEOUT }).should("be.visible");
    expectFitsBothWidths();

    // The day screen with no level beaten: the tower's list opens on level 1, the climber's floor.
    cy.visit(ASSAULT);
    cy.get(ts(assaultTestid.towerHeight), { timeout: BOOT_TIMEOUT }).should("be.visible");
    expectPhoneTower();
    cy.get(ts(assaultTestid.tower)).should(($tower) => {
      const tower = must($tower[0], "tower list");
      const floor = must(tower.querySelector(ts(assaultTestid.level(FIRST_LEVEL))), "level 1's floor");
      expect(rectOf(floor).top, "level 1's top").to.be.at.least(rectOf(tower).top);
      expect(rectOf(floor).bottom, "level 1's bottom").to.be.at.most(rectOf(tower).bottom);
    });
    cy.viewport(LARGE_PHONE.width, LARGE_PHONE.height);
    expectPhoneTower();
    expectNoHorizontalOverflow(LARGE_PHONE);
    expectFitsBothWidths();

    cy.get(ts(assaultTestid.option("day", 0))).check();
    pressLowAndExpectTop(() => cy.get(ts(assaultTestid.start)), () => { expectBriefing(FIRST_LEVEL); });
    expectFitsBothWidths();

    // Level 1 lost, as the win above is reported: the lost screen draws the tower too.
    cy.get(ts(assaultTestid.fightStart)).click();
    cy.get(ts(assaultFightTestid.screen), { timeout: BOOT_TIMEOUT }).should("be.visible");
    cy.window().then((win) => {
      win.localStorage.setItem(
        ASSAULT_HELD_KEY,
        JSON.stringify({
          attempt: FIRST_ATTEMPT,
          level: FIRST_LEVEL,
          action: { kind: "fightOver", won: false, turns: WON_IN_TURNS },
        }),
      );
    });
    cy.reload();
    cy.get(ts(assaultTestid.result), { timeout: BOOT_TIMEOUT }).should("be.visible");
    expectFitsBothWidths();
    // The climber is at the foot, under the longest of the height lines.
    cy.get(ts(assaultTestid.towerHeight)).should("have.text", "At the foot of the tower");
    cy.viewport(LARGE_PHONE.width, LARGE_PHONE.height);
    expectPhoneTower();
    cy.viewport(SMALL_PHONE.width, SMALL_PHONE.height);
    expectPhoneTower();
    pressLowAndExpectTop(
      () => cy.get(ts(assaultTestid.result)).contains<HTMLElement>("button", "Try again"),
      () => { expectBriefing(FIRST_LEVEL); },
    );

    // A result's own button keeps its words' width on the wide panel.
    cy.get(ts(assaultTestid.briefing)).contains("button", "Abandon attempt").click();
    cy.get(ts(assaultTestid.briefing)).find('[role="alertdialog"]').contains("button", "Abandon attempt").click();
    cy.viewport(DESKTOP.width, DESKTOP.height);
    cy.get(ts(assaultTestid.result))
      .contains("button", "Back to this week")
      .should(($button) => {
        const button = must($button[0], "button");
        const panel = must(button.closest(".assault-panel"), "panel");
        expect(rectOf(button).width).to.be.lessThan(rectOf(panel).width / 2);
      });
  });
});
