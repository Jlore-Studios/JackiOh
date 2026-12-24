// Result-panel rematch offers are responsive at 1280x800 and 390x844 (R672), and a ranked result's rank moves
// fit and move no button when they arrive (R2388000). jsdom cannot measure layout, so this mounts the result
// panel in a browser with status fetches stubbed and motion reduced.

import type { ReactElement } from "react";

import Game from "../../../apps/web/src/game/Game.tsx";
import RematchButtons from "../../../apps/web/src/routes/Rematch.tsx";
import RankMoves from "../../../apps/web/src/rank/RankMoves.tsx";
import type { MatchRanksResponse, RematchStatusResponse, VisibleRank } from "../../../apps/web/src/net/api.ts";
import { writeSettings, __resetSettingsForTests } from "../../../apps/web/src/settings/index.ts";
import { baseView } from "../../../apps/web/src/test/fixtures.ts";
import { evidenceShot } from "../../support/evidence.ts";
import { ts } from "../../support/testids.ts";

/** S11 touch-target floor. */
const TOUCH_PX = 44;
/** Fractional-pixel edge slack. */
const EPSILON = 0.5;
/** Browser-computed `--primary-ink` from `index.css`. */
const PRIMARY_INK = "rgb(43, 24, 0)";

const VIEWPORTS = [
  { label: "desktop", width: 1280, height: 800, oneRow: true },
  { label: "phone", width: 390, height: 844, oneRow: false },
] as const;

const IDLE: RematchStatusResponse = { youOffered: null, opponentOffer: null, opponentHere: true, matchId: null };

const STATES = [
  { label: "a ranked match, nothing offered", ranked: true, status: IDLE, lines: 0 },
  { label: "an unranked match, with its note", ranked: false, status: IDLE, lines: 1 },
  {
    label: "their double-or-nothing in, our rematch waiting",
    ranked: true,
    status: { ...IDLE, youOffered: 1, opponentOffer: 2 },
    lines: 2,
  },
] as const;

function stubRematchStatus(status: RematchStatusResponse): void {
  cy.window({ log: false }).then((win) => {
    const passThrough = win.fetch.bind(win);
    cy.stub(win, "fetch").callsFake((input: RequestInfo | URL, init?: RequestInit) => {
      const url = input instanceof win.Request ? input.url : String(input);
      if (!url.includes("/rematch")) return passThrough(input, init);
      return Promise.resolve(
        new win.Response(JSON.stringify(status), { status: 200, headers: { "content-type": "application/json" } }),
      );
    });
  });
}

function panel(ranked: boolean, moves?: ReactElement): ReactElement {
  return (
    <div className="app-shell app-shell--wide">
      <Game
        view={baseView({ result: { winner: "p1", reason: "hero-death" } })}
        legal={[]}
        onAction={() => undefined}
        resultUnderReason={moves}
        resultActions={
          <>
            <RematchButtons token="token-1" matchId="match-1" connection="open" ranked={ranked} />
            <button type="button" data-testid="result-back">
              Back to lobby
            </button>
          </>
        }
      />
    </div>
  );
}

function mountPanel(ranked: boolean): void {
  writeSettings({ reduceMotion: true });
  cy.mount(panel(ranked));
}

function rectOf(doc: Document, selector: string): DOMRect {
  const element = doc.querySelector(selector);
  expect(element, selector).to.not.eq(null);
  return (element as Element).getBoundingClientRect();
}

function styleOf(doc: Document, selector: string): CSSStyleDeclaration {
  const element = doc.querySelector(selector);
  const win = doc.defaultView;
  expect(element, selector).to.not.eq(null);
  expect(win, "the window").to.not.eq(null);
  return (win as Window).getComputedStyle(element as Element);
}

function inside(inner: DOMRect, outer: DOMRect, what: string): void {
  expect(inner.left, `${what}: left edge`).to.be.at.least(outer.left - EPSILON);
  expect(inner.right, `${what}: right edge`).to.be.at.most(outer.right + EPSILON);
  expect(inner.top, `${what}: top edge`).to.be.at.least(outer.top - EPSILON);
  expect(inner.bottom, `${what}: bottom edge`).to.be.at.most(outer.bottom + EPSILON);
}

describe("#477 the rematch offers in the result panel", () => {
  afterEach(() => {
    __resetSettingsForTests();
  });

  for (const viewport of VIEWPORTS) {
    for (const state of STATES) {
      const where = `${state.label} at ${viewport.label} ${viewport.width}x${viewport.height}`;

      it(`renders cleanly: ${where}`, () => {
        cy.viewport(viewport.width, viewport.height);
        stubRematchStatus(state.status);
        mountPanel(state.ranked);

        cy.get(ts("result-overlay")).should("have.attr", "data-revealed", "true");
        cy.get(ts("rematch-offer")).should("be.visible");

        cy.document({ log: false }).should((doc) => {
          const offer = rectOf(doc, ts("rematch-offer"));
          const double = rectOf(doc, ts("rematch-double"));
          const back = rectOf(doc, ts("result-back"));
          const view = rectOf(doc, ts("result-view-board"));
          const panel = rectOf(doc, ts("result-overlay"));
          const actions = rectOf(doc, ".result-overlay__actions");

          for (const [name, box] of [
            ["Rematch", offer],
            ["Double or nothing", double],
            ["Back to the lobby", back],
            ["View the board", view],
          ] as const) {
            expect(box.height, `${name} is a touch target`).to.be.at.least(TOUCH_PX - EPSILON);
            expect(box.height, `${name} is as tall as Back to lobby`).to.be.closeTo(back.height, EPSILON);
            inside(box, panel, `${name} inside the panel`);
          }

          expect(double.top, "the two offers share a row").to.be.closeTo(offer.top, EPSILON);
          expect(view.top, "Back to lobby and View the board share a row").to.be.closeTo(back.top, EPSILON);
          if (viewport.oneRow) {
            expect(back.top, "the four ways on share one row").to.be.closeTo(offer.top, EPSILON);
            const gap = Number.parseFloat(styleOf(doc, ".result-overlay__actions").columnGap) || 0;
            expect(actions.width, "the incoming line and the wait do not widen the panel").to.be.at.most(
              view.right - offer.left + state.lines * gap + EPSILON,
            );
          } else {
            expect(back.top, "the route's ways on sit below the offers").to.be.greaterThan(offer.bottom);
          }

          expect(styleOf(doc, ".result-overlay__actions > .rematch").display, "the block draws no box").to.eq("contents");
          const rematchStyle = styleOf(doc, ts("rematch-offer"));
          expect(rematchStyle.backgroundImage, "Rematch wears the primary face").to.contain("linear-gradient");
          expect(rematchStyle.color, "Rematch's ink").to.eq(PRIMARY_INK);
          const doubleStyle = styleOf(doc, ts("rematch-double"));
          const backStyle = styleOf(doc, ts("result-back"));
          expect(doubleStyle.color, "Double or nothing reads like Back to lobby").to.eq(backStyle.color);
          expect(doubleStyle.backgroundImage, "Double or nothing has no primary face").to.eq(backStyle.backgroundImage);
          expect(doubleStyle.backgroundColor, "Double or nothing's face").to.eq(backStyle.backgroundColor);

          const incoming = doc.querySelector(ts("rematch-incoming"));
          if (incoming !== null) {
            const box = incoming.getBoundingClientRect();
            inside(box, panel, "the incoming offer inside the panel");
            expect(box.bottom, "the incoming offer is above the buttons").to.be.at.most(offer.top + EPSILON);
          }
          for (const line of doc.querySelectorAll(".rematch-status, .rematch-note")) {
            const box = line.getBoundingClientRect();
            inside(box, panel, "the wait or the note inside the panel");
            expect(box.top, "the wait or the note is below the buttons").to.be.at.least(Math.max(offer.bottom, view.bottom) - EPSILON);
          }
          expect(doc.querySelectorAll(".rematch-incoming, .rematch-status, .rematch-note").length, "the state's lines").to.eq(state.lines);

          expect(panel.left, "the panel's left edge").to.be.at.least(-EPSILON);
          expect(panel.right, "the panel's right edge").to.be.at.most(viewport.width + EPSILON);
          expect(doc.documentElement.scrollWidth, "the document fits").to.be.at.most(viewport.width);
        });
      });
    }
  }
});

/** The narrowest phone, a phone on its side and a desktop. */
const MOVE_VIEWPORTS = [
  { label: "narrow phone", width: 320, height: 568 },
  { label: "phone on its side", width: 844, height: 390 },
  { label: "desktop", width: 1280, height: 800 },
] as const;

const PRESENT: Readonly<Record<"p1" | "p2", VisibleRank>> = {
  p1: { tier: "raisin", placementsPlayed: 4, placementGames: 5 },
  p2: { tier: "jlorious", position: 100 },
};
/** Each move's rank after, with a longer caption than the rank the kept room was drawn with, or a shorter one. */
const AFTER: Readonly<Record<"p1" | "p2", VisibleRank>> = {
  p1: { tier: "golden", division: 3, pips: 0, pipsPerDivision: 5, floor: "golden" },
  p2: { tier: "mythic", division: 3, pips: 4, pipsPerDivision: 5, floor: "mythic" },
};

/** The ranks read before the record lands, and after. */
function seats(landed: boolean): MatchRanksResponse["seats"] {
  const seat = (side: "p1" | "p2", username: string) => ({
    profileId: side,
    username,
    streak: 0,
    you: side === "p1",
    rank: PRESENT[side],
    ...(landed ? { rankBefore: PRESENT[side], rankAfter: AFTER[side] } : {}),
  });
  return {
    p1: seat("p1", "Bartholomew_Featherstonehaugh_the_Magnificent#1234"),
    p2: seat("p2", "Wilhelmina_Grapevine_of_the_Long_Vineyard#5678"),
  };
}

function buttonBoxes(doc: Document): string[] {
  return [...doc.querySelectorAll(`${ts("result-overlay")} button`)].map((button) => {
    const box = button.getBoundingClientRect();
    return [button.textContent, box.left, box.top, box.width, box.height].join(" ");
  });
}

function fits(doc: Document, width: number): void {
  const overlay = doc.querySelector(ts("result-overlay")) as HTMLElement;
  const outer = overlay.getBoundingClientRect();
  expect(overlay.scrollWidth, "the panel does not overflow sideways").to.be.at.most(overlay.clientWidth);
  expect(outer.left, "the panel's left edge").to.be.at.least(-EPSILON);
  expect(outer.right, "the panel's right edge").to.be.at.most(width + EPSILON);
  for (const part of doc.querySelectorAll(".rank-move .rank-crest, .rank-move__caption, .rank-move .username")) {
    const box = part.getBoundingClientRect();
    expect(box.left, "a move's left edge").to.be.at.least(outer.left - EPSILON);
    expect(box.right, "a move's right edge").to.be.at.most(outer.right + EPSILON);
  }
}

describe("R2388000 the rank moves in the result panel", () => {
  afterEach(() => {
    __resetSettingsForTests();
  });

  for (const viewport of MOVE_VIEWPORTS) {
    it(`R2388000 the rank moves fit and move no button: ${viewport.label} ${viewport.width}x${viewport.height}`, () => {
      cy.viewport(viewport.width, viewport.height);
      stubRematchStatus(IDLE);
      writeSettings({ reduceMotion: true });
      let waiting: string[] = [];

      cy.mount(panel(true, <RankMoves seats={seats(false)} waiting />)).then(({ rerender }) => {
        cy.get(ts("result-overlay")).should("have.attr", "data-revealed", "true");
        cy.get(ts("rematch-offer")).should("be.visible");
        cy.get(ts("match-rank-moves-waiting")).should("not.be.visible");
        cy.document({ log: false }).then((doc) => {
          waiting = buttonBoxes(doc);
          expect(waiting.length, "the panel's buttons").to.be.at.least(4);
          fits(doc, viewport.width);
        });
        cy.then(() => rerender(panel(true, <RankMoves seats={seats(true)} />)));
      });

      cy.get(ts("match-rank-move")).should("have.length", 2).first().should("contain.text", "Golden Grape III");
      cy.document({ log: false }).should((doc) => {
        expect(buttonBoxes(doc), "no button moved").to.deep.eq(waiting);
        fits(doc, viewport.width);
      });
      evidenceShot(`rank-moves-${viewport.width}x${viewport.height}`, { capture: "viewport" });
    });
  }
});
