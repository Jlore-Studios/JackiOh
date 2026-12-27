// #9507: a co-op match's concede offer and its answer button, on a phone. The rail's row took the full
// length of its words and could not wrap, so a standing offer pushed the button off the right edge.
// jsdom lays nothing out, so the boxes are read in a browser, on the board with the chrome a route hangs
// on it (the back arrow and the teammate's strip, without which the rail is shorter than the real one).
// Run: pnpm --dir e2e test:component --spec cypress/component/duos-rail-phone.cy.tsx

import { DuosChromeContext } from "../../../apps/web/src/duos/context.ts";
import { DuosBoard } from "../../../apps/web/src/duos/DuosBoard.tsx";
import { duosTestid } from "../../../apps/web/src/duos/testids.ts";
import { testid } from "../../../apps/web/src/game/contract.ts";
import { modifierListTestid } from "../../../apps/web/src/game/ModifierList.tsx";
import { BackLink } from "../../../apps/web/src/routes/nav.tsx";
import { __resetSettingsForTests, writeSettings } from "../../../apps/web/src/settings/index.ts";
import { duosView, fullBoardView, yourModifiers } from "../../../apps/web/src/test/fixtures.ts";
import { must, overlaps, rectOf } from "../../support/layout.ts";
import { handRegionId, ts } from "../../support/testids.ts";

type DuosView = ReturnType<typeof duosView>;

const PHONE = { width: 390, height: 844 };
const PHONES = [{ width: 360, height: 740 }, PHONE, { width: 430, height: 932 }];
const DESKTOP = { width: 1280, height: 720 };

/** WCAG 2.5.5 / Apple HIG's touch target. */
const TOUCH_PX = 44;
/** Subpixel slack for edges the browser rounds. */
const EPSILON = 0.5;
/** duos.css's phone budget for the rail with no offer standing. */
const RAIL_BUDGET_NO_OFFER = "132px";

/** The offer's four states, by what the seat (a1) reads. */
const NO_OFFER = { name: "with no offer", offeredBy: null, confirm: false } as const;
const OFFER_STATES = [
  { name: "after you offered", offeredBy: "a1", confirm: false },
  { name: "when your teammate offered", offeredBy: "a2", confirm: false },
  { name: "on the second press", offeredBy: "a2", confirm: true },
] as const;
type State = typeof NO_OFFER | (typeof OFFER_STATES)[number];

const BADGES = [
  { name: "no badge", modifiers: false },
  { name: "the modifier badge", modifiers: true },
];

function view(state: State, modifiers: boolean): DuosView {
  const own = fullBoardView();
  // The badge counts both sides' modifiers, so the badge-free rail empties both.
  return {
    ...duosView(3),
    own: {
      ...own,
      you: { ...own.you, modifiers: modifiers ? yourModifiers : [] },
      opponent: { ...own.opponent, modifiers: modifiers ? own.opponent.modifiers : [] },
    },
    concedeOfferedBy: state.offeredBy,
  };
}

function mount(state: State, modifiers: boolean): void {
  cy.mount(
    <div className="app-shell app-shell--wide">
      <DuosChromeContext.Provider
        value={{
          back: <BackLink to="/together" label="Back to Friends" showSettings={false} />,
          teammate: { connected: true, aiPlaying: false },
        }}
      >
        <DuosBoard
          view={view(state, modifiers)}
          legal={[{ kind: "concede" }, { kind: "duel", body: { type: "endTurn" } }]}
          onAction={() => undefined}
          pings={[]}
          onPing={() => undefined}
          jloreCapped={false}
        />
      </DuosChromeContext.Provider>
    </div>,
  );
  cy.get(".duos-rail__row").find(ts(modifierListTestid.chip)).should("have.length", modifiers ? 1 : 0);
  if (state.confirm) {
    cy.get(ts(duosTestid.concede)).click();
    cy.get(ts(duosTestid.concede)).should("have.attr", "data-armed", "true");
  }
}

function one(root: Element, selector: string): HTMLElement {
  return must(root.querySelector<HTMLElement>(selector), selector);
}

beforeEach(() => {
  writeSettings({ reduceMotion: true });
});

afterEach(() => {
  __resetSettingsForTests();
});

describe("#9507 the co-op rail on a phone", () => {
  for (const size of PHONES) {
    for (const state of [NO_OFFER, ...OFFER_STATES]) {
      for (const badge of BADGES) {
        const at = `${String(size.width)}x${String(size.height)}`;
        it(`#9507 the row, the sentence and the button end inside the rail at ${at}, ${state.name}, ${badge.name}`, () => {
          cy.viewport(size.width, size.height);
          mount(state, badge.modifiers);
          cy.get(".duos-rail").should(($rail) => {
            const rail = must($rail[0], "rail");
            const railRight = rectOf(rail).right;
            expect(railRight, "the rail's right edge").to.be.at.most(size.width + EPSILON);
            expect(rectOf(one(rail, ".duos-rail__row")).right, "the row's right edge").to.be.at.most(railRight + EPSILON);

            const sentence = rail.querySelector<HTMLElement>(ts(duosTestid.concedeStatus));
            const button = rail.querySelector<HTMLElement>(ts(duosTestid.concede));
            expect(sentence === null, "no sentence").to.equal(state.offeredBy === null);
            expect(button === null, "no button").to.equal(state.offeredBy === "a1");
            for (const [what, element] of [["the sentence", sentence], ["the button", button]] as const) {
              if (element === null) continue;
              const box = rectOf(element);
              expect(box.width, `${what}'s width`).to.be.greaterThan(0);
              expect(box.right, `${what}'s right edge`).to.be.at.most(railRight + EPSILON);
              expect(element.scrollWidth, `${what}'s text fits its box`).to.be.at.most(element.clientWidth);
            }
            if (button !== null) {
              expect(rectOf(button).height, "the button's height").to.be.at.least(TOUCH_PX - EPSILON);
              if (sentence !== null) expect(overlaps(rectOf(sentence), rectOf(button)), "the two overlap").to.equal(false);
            }
          });
        });
      }
    }
  }

  for (const state of OFFER_STATES) {
    for (const badge of BADGES) {
      it(`#9507 End turn and the hand are on the screen at 390x844, ${state.name}, ${badge.name}`, () => {
        cy.viewport(PHONE.width, PHONE.height);
        mount(state, badge.modifiers);
        cy.get(ts(duosTestid.board)).should(($board) => {
          const board = must($board[0], "board");
          for (const id of [testid.endTurn, handRegionId("you")]) {
            const box = rectOf(one(board, ts(id)));
            expect(box.height, `${id}'s height`).to.be.greaterThan(0);
            expect(box.top, `${id}'s top`).to.be.at.least(0);
            expect(box.bottom, `${id}'s bottom`).to.be.at.most(PHONE.height + EPSILON);
          }
        });
      });
    }
  }

  it("#9507 with no offer, the phone row keeps its place beside the teammate strip", () => {
    cy.viewport(PHONE.width, PHONE.height);
    mount(NO_OFFER, false);
    cy.get(".duos-rail").should(($rail) => {
      const rail = must($rail[0], "rail");
      const row = rectOf(one(rail, ".duos-rail__row"));
      const strip = rectOf(one(rail, ts(duosTestid.teammateStrip)));
      expect(row.left, "the row is right of the strip").to.be.at.least(strip.right - EPSILON);
      expect(row.top, "the two share a line").to.be.lessThan(strip.bottom);
      expect(strip.top, "the two share a line").to.be.lessThan(row.bottom);
      const board = must(rail.closest<HTMLElement>(ts(testid.board)), "game board");
      expect(getComputedStyle(board).getPropertyValue("--duos-rail-phone-h").trim()).to.equal(RAIL_BUDGET_NO_OFFER);
    });
  });
});

describe("#9507 the desktop co-op rail", () => {
  /** The styles the phone rules change, on the row and, where there is one, the button. */
  function styles(rail: Element): { flex: string; whiteSpace: string | null } {
    const button = rail.querySelector(ts(duosTestid.concede));
    return {
      flex: getComputedStyle(one(rail, ".duos-rail__row")).flex,
      whiteSpace: button === null ? null : getComputedStyle(button).whiteSpace,
    };
  }

  it("#9507 the desktop rail is unchanged with an offer standing", () => {
    cy.viewport(DESKTOP.width, DESKTOP.height);
    mount(NO_OFFER, false);
    cy.get(".duos-rail").then(($rail) => {
      const before = styles(must($rail[0], "rail"));
      for (const state of OFFER_STATES) {
        mount(state, false);
        cy.get(ts(duosTestid.concedeStatus)).should("be.visible");
        cy.get(".duos-rail").should(($now) => {
          const now = styles(must($now[0], "rail"));
          expect(now.flex, `${state.name}: the row's flex`).to.equal(before.flex);
          if (now.whiteSpace !== null) expect(now.whiteSpace, `${state.name}: the button's white-space`).to.equal(before.whiteSpace);
        });
      }
    });
  });
});
