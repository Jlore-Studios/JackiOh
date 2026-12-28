// R9712000 (#9712): the button that moves a player on stays at the foot of the Infinite Assault's screens and the
// Dungeon's setup, saved run and run over, while the rest scrolls behind it. jsdom lays nothing out, so this mounts
// them in a browser inside the menu shell's markup, with the tavern's and the Assault's sheets, at a phone's and a
// desktop's size, over the engine's own week and run content.

import type { ReactElement } from "react";

import type { AssaultDay, AssaultRecord, RunState } from "@jackioh/run";

import { Briefing } from "../../../apps/web/src/assault/day/Briefing.tsx";
import { DayScreen } from "../../../apps/web/src/assault/day/DayScreen.tsx";
import {
  AbandonedScreen,
  AfterLevelScreen,
  LostScreen,
  RepelledScreen,
} from "../../../apps/web/src/assault/day/ResultScreens.tsx";
import type { Assault } from "../../../apps/web/src/assault/store.ts";
import { assaultTestid } from "../../../apps/web/src/assault/testids.ts";
import { EMPTY_RUN_STATS } from "../../../apps/web/src/dungeon/emptyStats.ts";
import { RunScreen } from "../../../apps/web/src/dungeon/map/RunScreen.tsx";
import { dungeonMapTestid } from "../../../apps/web/src/dungeon/map/testids.ts";
import { StartScreen } from "../../../apps/web/src/dungeon/start/StartScreen.tsx";
import type { Dungeon } from "../../../apps/web/src/dungeon/store.ts";
import { dungeonTestid } from "../../../apps/web/src/dungeon/testids.ts";
import { menuShellTestid } from "../../../apps/web/src/shell/testids.ts";
import { assaultConstants, assaultContent, assaultDay, runConstants, runContent } from "../../../apps/web/src/wasm/index.ts";
import "../../../apps/web/src/assault/assault.css";
import "../../../apps/web/src/auth/tavern.css";
import "../../../apps/web/src/shell/menu-shell.css";
import { emulateTouch } from "../../support/hitAreas.ts";
import { EDGE_SLACK_PX, expectInView, footOf, must, one } from "../../support/layout.ts";
import { ts } from "../../support/testids.ts";

type Size = { readonly width: number; readonly height: number };

const PHONE = { width: 390, height: 844 };
const SIZES: readonly Size[] = [PHONE, { width: 1280, height: 720 }];
/** A phone on its side, without the tab bar and then narrow enough to have it. */
const SIDEWAYS_SIZES: readonly Size[] = [
  { width: 844, height: 390 },
  { width: 568, height: 320 },
];
/** A phone's scrollbars lie over the page and take no width; a desktop Chrome's would. */
const OVERLAY_SCROLLBARS = "* { scrollbar-width: none; }";
/** How far above the window's usable foot a control's own foot is put, to hide it behind the row. */
const BEHIND_PX = 4;
const WEEK = "2026-11-23";
/** Earlier weeks, so that History is a list to scroll past. */
const PAST_WEEKS = 8;
const REFUSAL = "A new week's Assault has begun. Look it over and start again.";

function record(date: string): AssaultRecord {
  return { date, best: 3, checkpoints: [2], attempts: 4, repelledOn: null };
}

function weekBefore(weeks: number): string {
  const day = new Date(`${WEEK}T00:00:00.000Z`);
  day.setUTCDate(day.getUTCDate() - weeks * 7);
  return day.toISOString().slice(0, 10);
}

function week(): { day: AssaultDay; assault: Assault } {
  const content = assaultContent();
  const day = assaultDay(WEEK, content);
  const records = Object.fromEntries(
    [WEEK, ...Array.from({ length: PAST_WEEKS }, (_, place) => weekBefore(place + 1))].map((date) => [date, record(date)]),
  );
  const assault: Assault = {
    constants: assaultConstants(),
    content,
    day,
    state: null,
    record: record(WEEK),
    records,
    looks: null,
    unkept: false,
    start: () => null,
    act: () => null,
    hold: () => undefined,
    tryAgain: () => null,
    dismiss: () => undefined,
  };
  return { day, assault };
}

/** An attempt standing on level 2, which is all the week screen reads of it. */
const OPEN_ATTEMPT = { level: 2, phase: "fight" } as unknown as NonNullable<Assault["state"]>;

function dungeonOf(over: Partial<Dungeon> = {}): Dungeon {
  return {
    content: runContent(),
    progress: { unlocks: { level: 1, cards: [], artifacts: [], owned: null }, embers: 0 },
    run: null,
    elapsedMs: null,
    resumedAt: null,
    timeMs: null,
    trail: [],
    notice: null,
    start: () => null,
    act: () => null,
    holdReport: () => undefined,
    abandon: () => undefined,
    buyLevel: () => null,
    ...over,
  };
}

function runAt(phase: RunState["phase"]): RunState {
  return {
    seed: "ABCDEF",
    rngCursor: 0,
    map: [[{ kind: "shop", enemy: null, event: null, artifact: null, column: 0, next: [] }]],
    row: 0,
    col: 0,
    hp: 20,
    maxHpBonus: 0,
    deck: [],
    artifacts: [],
    blessings: [],
    curses: [],
    coins: 0,
    tickets: 0,
    extractedCards: [],
    extractedArtifacts: [],
    phase,
    stats: EMPTY_RUN_STATS,
  };
}

const NOTHING = (): void => undefined;

/** The button a screen's finishing row holds that moves the player on: by test id, else by its words. */
type Way = { readonly testid: string } | { readonly words: string };

type Screen = { readonly name: string; readonly element: () => ReactElement; readonly way: Way };

const WEEK_NEW: Screen = {
  name: "the week, new",
  element: () => <DayScreen assault={week().assault} saved={{ kind: "none" }} />,
  way: { testid: assaultTestid.start },
};

const WEEK_RESUMED: Screen = {
  name: "the week, resumed",
  element: () => <DayScreen assault={{ ...week().assault, state: OPEN_ATTEMPT }} saved={{ kind: "none" }} onResume={NOTHING} />,
  way: { testid: assaultTestid.resume },
};

const BRIEFING: Screen = {
  name: "the briefing",
  element: () => {
    const { day, assault } = week();
    return <Briefing content={assault.content} level={must(day.levels[1], "level 2")} onFight={NOTHING} onAbandon={NOTHING} />;
  },
  way: { testid: assaultTestid.fightStart },
};

function towerOf(): Parameters<typeof LostScreen>[0]["tower"] {
  const { day, assault } = week();
  return { day, content: assault.content, constants: assault.constants, record: assault.record };
}

const RESULTS: readonly Screen[] = [
  {
    name: "a beaten level",
    element: () => <AfterLevelScreen beaten={1} next={2} tower={towerOf()} onContinue={NOTHING} />,
    way: { words: "Continue" },
  },
  {
    name: "a lost attempt",
    element: () => <LostScreen record={record(WEEK)} tower={towerOf()} onTryAgain={NOTHING} onBack={NOTHING} />,
    way: { words: "Try again" },
  },
  {
    name: "a repelled week",
    element: () => <RepelledScreen record={record(WEEK)} turns={4} tower={towerOf()} onBack={NOTHING} />,
    way: { words: "Back to this week" },
  },
  {
    name: "an abandoned attempt",
    element: () => <AbandonedScreen record={record(WEEK)} onBack={NOTHING} />,
    way: { words: "Back to this week" },
  },
];

const SETUP: Screen = {
  name: "the Dungeon's setup",
  element: () => <StartScreen dungeon={dungeonOf()} onEnter={NOTHING} />,
  way: { testid: dungeonTestid.startRun },
};

const SAVED_RUN: Screen = {
  name: "the Dungeon's saved run",
  element: () => <StartScreen dungeon={dungeonOf({ run: runAt({ phase: "map" }) })} onEnter={NOTHING} />,
  way: { testid: dungeonTestid.continueRun },
};

const RUN_OVER: Screen = {
  name: "the Dungeon's run over",
  element: () => <RunScreen dungeon={dungeonOf({ run: runAt({ phase: "won" }) })} />,
  way: { testid: dungeonMapTestid.newRun },
};

const SCREENS: readonly Screen[] = [WEEK_NEW, WEEK_RESUMED, BRIEFING, ...RESULTS, SETUP, SAVED_RUN, RUN_OVER];

/** The screen inside the menu shell, so a phone draws the real tab bar and `--shell-bottom` is set. */
function mountInShell(size: Size, element: () => ReactElement): void {
  cy.viewport(size.width, size.height);
  cy.then(() => {
    cy.mount(
      <>
        {size.width < 1000 ? <style>{OVERLAY_SCROLLBARS}</style> : null}
        <div className="menu-shell">
          <div className="menu-shell__main">{element()}</div>
          <nav className="menu-shell__nav" data-testid={menuShellTestid.nav} aria-label="Menu" />
        </div>
      </>,
    );
  });
}

function wayOf(doc: Document, way: Way): HTMLElement {
  if ("testid" in way) return one(doc, ts(way.testid));
  const found = Array.from(doc.querySelectorAll<HTMLElement>(".finish-row button")).find(
    (button) => button.textContent === way.words,
  );
  return must(found, `button "${way.words}" in the row`);
}

const regionOf = (doc: Document): HTMLElement => one(doc, ".one-screen__body");
const rowOf = (doc: Document): HTMLElement => one(doc, ".finish-row");

/** Scrolls the region `share` of the way down. */
function scrollRegion(share: number): void {
  cy.document().then((doc) => {
    const region = regionOf(doc);
    region.scrollTop = (region.scrollHeight - region.clientHeight) * share;
  });
}

/** Presses `testid` or the button worded `words` where it is, moving nothing. */
function press(way: Way): void {
  if ("testid" in way) {
    cy.get(ts(way.testid)).click({ scrollBehavior: false });
  } else {
    cy.contains("button", way.words).click({ scrollBehavior: false });
  }
}

/** Puts the control's foot behind the row and focuses it: it is in the window, so only the scroll padding moves it. */
function focusBehindRow(testid: string): void {
  cy.document().then((doc) => {
    const control = one(doc, ts(testid));
    const region = regionOf(doc);
    region.scrollTop += control.getBoundingClientRect().bottom - (footOf(doc) - BEHIND_PX);
    expect(control.getBoundingClientRect().bottom, "behind the row first").to.be.greaterThan(rowOf(doc).getBoundingClientRect().top);
    control.focus();
  });
  cy.document().should((doc) => {
    const box = one(doc, ts(testid)).getBoundingClientRect();
    expect(box.bottom, `${testid}'s foot`).to.be.at.most(rowOf(doc).getBoundingClientRect().top + EDGE_SLACK_PX);
    expect(box.top, `${testid}'s top`).to.be.at.least(-EDGE_SLACK_PX);
  });
}

/** Both answers of the question the row has open, in view. */
function expectAnswersInView(answers: readonly Way[], where: string): void {
  cy.document().should((doc) => {
    expect(rowOf(doc).querySelector('[role="alertdialog"]'), `${where}: asked in place`).not.to.eq(null);
    for (const answer of answers) {
      const button =
        "testid" in answer
          ? one(doc, ts(answer.testid))
          : must(
              Array.from(doc.querySelectorAll<HTMLElement>('.finish-row [role="alertdialog"] button')).find(
                (candidate) => candidate.textContent === answer.words,
              ),
              `answer "${answer.words}"`,
            );
      expectInView(doc, button, `${where}: ${button.textContent}`);
    }
  });
}

const QUESTIONS: readonly { screen: Screen; offer: Way; answers: readonly Way[] }[] = [
  {
    screen: BRIEFING,
    offer: { words: "Abandon attempt" },
    answers: [{ words: "Cancel" }, { words: "Abandon attempt" }],
  },
  {
    screen: SAVED_RUN,
    offer: { testid: dungeonTestid.abandonRun },
    answers: [{ testid: dungeonTestid.abandonCancel }, { testid: dungeonTestid.abandonConfirm }],
  },
];

/** A start that is refused, and what it takes to press it. */
const REFUSED: readonly { name: string; element: () => ReactElement; button: string; reason: string; pick?: () => string }[] = [
  {
    name: "the week",
    element: () => (
      <DayScreen assault={{ ...week().assault, start: () => ({ say: () => REFUSAL }) }} saved={{ kind: "none" }} />
    ),
    button: assaultTestid.start,
    reason: assaultTestid.startRefusal,
  },
  {
    name: "the Dungeon's setup",
    element: () => <StartScreen dungeon={dungeonOf({ start: () => ({ say: () => REFUSAL }) })} onEnter={NOTHING} />,
    button: dungeonTestid.startRun,
    reason: dungeonTestid.setupRefusal,
    // Start the run waits for a starting deck.
    pick: () => dungeonTestid.preset(must(runConstants().presets[0], "a preset").id),
  },
];

function refuse(refused: (typeof REFUSED)[number]): void {
  if (refused.pick !== undefined) {
    cy.then(() => {
      cy.get(ts(must(refused.pick, "a pick")())).click();
    });
    scrollRegion(0);
  }
  cy.get(ts(refused.button)).click({ scrollBehavior: false });
  cy.get(ts(refused.reason)).should("have.text", REFUSAL);
}

for (const size of SIZES) {
  describe(`R9712000 the finishing row at ${String(size.width)}x${String(size.height)}`, () => {
    it("R9712000 the primary button is in view before any scrolling", () => {
      for (const screen of SCREENS) {
        mountInShell(size, screen.element);
        cy.document().should((doc) => {
          expect(doc.documentElement.scrollTop, `${screen.name}: the page is not scrolled`).to.eq(0);
          expectInView(doc, wayOf(doc, screen.way), screen.name);
        });
      }
    });

    it("R9712000 the row stays on the region's foot half way down, and the last line clears it at the end", () => {
      for (const screen of SCREENS) {
        mountInShell(size, screen.element);
        cy.document().should((doc) => {
          wayOf(doc, screen.way);
        });
        scrollRegion(0.5);
        cy.document().should((doc) => {
          const region = regionOf(doc);
          const room = region.scrollHeight - region.clientHeight;
          if (room > 0) {
            expect(rowOf(doc).getBoundingClientRect().bottom, `${screen.name}: the row's foot`).to.be.closeTo(
              region.getBoundingClientRect().bottom,
              EDGE_SLACK_PX,
            );
          }
          expectInView(doc, wayOf(doc, screen.way), `${screen.name}, half way down`);
        });
        scrollRegion(1);
        cy.document().should((doc) => {
          const row = rowOf(doc);
          const last = must(row.previousElementSibling, `${screen.name}: what the row follows`);
          expect(last.getBoundingClientRect().bottom, `${screen.name}: the last line's foot`).to.be.at.most(
            row.getBoundingClientRect().top + EDGE_SLACK_PX,
          );
          expectInView(doc, wayOf(doc, screen.way), `${screen.name}, at the end`);
        });
      }
    });

    it("R9712000 a refused start shows its reason beside the button", () => {
      for (const refused of REFUSED) {
        mountInShell(size, refused.element);
        refuse(refused);
        cy.document().should((doc) => {
          const reason = one(doc, ts(refused.reason));
          const button = one(doc, ts(refused.button));
          expectInView(doc, reason, `${refused.name}: the reason`);
          expectInView(doc, button, `${refused.name}: the button`);
          expect(reason.getBoundingClientRect().bottom, `${refused.name}: the reason above the button`).to.be.at.most(
            button.getBoundingClientRect().top + EDGE_SLACK_PX,
          );
        });
        cy.document().then((doc) => {
          cy.task("layout:report", { what: "refused row", screen: refused.name, size, height: rowOf(doc).getBoundingClientRect().height }, { log: false });
        });
      }
    });

    it("R9712000 a control focused behind the row scrolls clear of it", () => {
      const [weekRefused, setupRefused] = REFUSED;
      mountInShell(size, must(weekRefused, "the week's case").element);
      refuse(must(weekRefused, "the week's case"));
      focusBehindRow(assaultTestid.option("preset", 0));
      mountInShell(size, must(setupRefused, "the setup's case").element);
      refuse(must(setupRefused, "the setup's case"));
      cy.then(() => {
        focusBehindRow(dungeonTestid.relic(must(runContent().passives.find((passive) => passive.starter), "a relic").id));
      });
    });
  });
}

describe("R9712000 an abandon question", () => {
  it("R9712000 an abandon question opens in place with both answers in view", () => {
    for (const size of [...SIZES, ...SIDEWAYS_SIZES]) {
      const where = `${String(size.width)}x${String(size.height)}`;
      for (const question of QUESTIONS) {
        mountInShell(size, question.screen.element);
        // Under 501 px tall the page scrolls, and the row sticks to the window's foot once its region is on screen.
        if (size.height <= 500) {
          cy.document().then((doc) => {
            doc.documentElement.scrollTop = (doc.documentElement.scrollHeight - size.height) / 2;
          });
        }
        press(question.offer);
        expectAnswersInView(question.answers, `${question.screen.name} at ${where}`);
        cy.document().then((doc) => {
          cy.task("layout:report", { what: "question row", screen: question.screen.name, size, height: rowOf(doc).getBoundingClientRect().height }, { log: false });
        });
      }
    }
  });
});

describe("R9712000 the finishing row on a phone on its side", () => {
  it("R9712000 on a phone on its side the row stays above the tab bar while the page scrolls", () => {
    for (const size of SIDEWAYS_SIZES) {
      const name = `${String(size.width)}x${String(size.height)}`;
      for (const screen of [WEEK_NEW, SETUP]) {
        emulateTouch(true);
        mountInShell(size, screen.element);
        cy.document().should((doc) => {
          wayOf(doc, screen.way);
        });
        cy.document().then((doc) => {
          doc.documentElement.scrollTop = (doc.documentElement.scrollHeight - size.height) / 2;
        });
        cy.document().should((doc) => {
          const page = doc.documentElement;
          expect(page.scrollTop, `${name}: part-way down`).to.be.greaterThan(0);
          const region = regionOf(doc);
          expect(region.scrollHeight, `${name}: the region does not scroll`).to.be.at.most(region.clientHeight);
          expectInView(doc, wayOf(doc, screen.way), `${screen.name} at ${name}`);
          expect(rowOf(doc).getBoundingClientRect().bottom, `${screen.name} at ${name}: the row's foot`).to.be.closeTo(
            footOf(doc),
            EDGE_SLACK_PX,
          );
        });
        cy.then(() => {
          emulateTouch(false);
        });
      }
    }
  });
});
