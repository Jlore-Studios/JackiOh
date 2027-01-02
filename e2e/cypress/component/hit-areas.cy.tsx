// R2122000 (#2122, #7439): the hit-area measure itself (support/hitAreas.ts), which spec 47 and friends-screen.cy.tsx
// hold every menu to. A tap band (a link's ::before) that a scrolling region clips at its edge takes no tap past that
// edge, so it covers nothing there: /login's footer, at the foot of its region over a phone's tab bar, read as
// covering the tab bar until the measure clipped the band as the browser does. The root's and the body's overflow
// is the window's and clips no box of theirs: a control a scrolled page shows is measured (#9230).
// And the tap band of a link in a tight column's prose (auth/tavern.css's `--prose-reach`, #9428) on the two screens
// whose columns shorten it: practice's deck hint covers no picker next to it, and the Puzzles hub's sign-in line
// covers no card or difficulty button next to it (#9714).

import type { ReactElement } from "react";

import { PracticeSetup, type SavedDecks } from "../../../apps/web/src/practice/PracticeSetup.tsx";
import { practiceTestid } from "../../../apps/web/src/practice/testids.ts";
import { PICKED_TIERS } from "../../../apps/web/src/puzzles/config.ts";
import { Hub } from "../../../apps/web/src/puzzles/Hub.tsx";
import { puzzlesTestid } from "../../../apps/web/src/puzzles/testids.ts";
import { hitAreaProblems, measuredControls } from "../../support/hitAreas.ts";
import "../../../apps/web/src/puzzles/puzzles.css";
// Last, as main.tsx loads it: it draws the band.
import "../../../apps/web/src/auth/tavern.css";

const LINK = "probe-link";
const BELOW = "probe-below";
/** The region's height, the link's line and the band past it each way: the band reaches this far under the region. */
const REGION_PX = 120;
const LINE_PX = 14;
const BAND_PX = 15;

const STYLE = `
  .probe-region { height: ${String(REGION_PX)}px; overflow-y: auto; }
  .probe-region[data-open] { overflow: visible; }
  .probe-spacer { height: ${String(REGION_PX - LINE_PX)}px; }
  .probe-link { position: relative; display: block; width: 120px; height: ${String(LINE_PX)}px; font-size: 12px; line-height: ${String(LINE_PX)}px; }
  .probe-link::before { content: ""; position: absolute; left: 0; right: 0; top: -${String(BAND_PX)}px; bottom: -${String(BAND_PX)}px; }
  .probe-below { display: block; width: 200px; height: 44px; margin: 0; }
`;

/** A region whose last line is a link with a tap band, and a button right under the region. */
function mountProbe(clips: boolean): void {
  cy.viewport(390, 844);
  cy.mount(
    <div>
      <style>{STYLE}</style>
      <div className="probe-region" {...(clips ? {} : { "data-open": "" })}>
        <div className="probe-spacer" />
        <a className="probe-link" data-testid={LINK} href="#probe">
          Footer link
        </a>
      </div>
      <button className="probe-below" data-testid={BELOW} type="button">
        Tab
      </button>
    </div>,
  );
  cy.get(`[data-testid="${LINK}"]`).should("be.visible");
}

const covers = (win: Window) => hitAreaProblems(win).filter((problem) => problem.startsWith(`${LINK}: its hit area covers`));

const FAR = "probe-far";

/** index.css's shape: a root and a body one window tall, the body hiding sideways overflow, and a narrow button below the first window. */
function mountScrolledProbe(): void {
  cy.viewport(390, 844);
  cy.mount(
    <div>
      <style>{`html, body { height: 100%; margin: 0; } body { overflow-x: hidden; } [data-testid="${FAR}"]::before { content: none; }`}</style>
      <div style={{ height: "1500px" }} />
      <button data-testid={FAR} type="button" style={{ width: "20px", height: "20px", padding: 0 }}>
        x
      </button>
    </div>,
  );
  cy.get(`[data-testid="${FAR}"]`).scrollIntoView().should("be.visible");
}

describe("the hit-area measure (R2122000)", () => {
  it("R2122000 a control scrolled to, past the body's one window, is measured", () => {
    mountScrolledProbe();
    cy.window().should((win) => {
      expect(win.scrollY, "the page is scrolled").to.be.greaterThan(0);
      expect(hitAreaProblems(win), "what the measure says of the probe").to.include(`${FAR}: its hit area is 20.0x20.0 px, short of 44 px down`);
    });
  });

  it("R2122000 a band its scrolling region clips covers nothing past the region's edge", () => {
    mountProbe(true);
    cy.window().then((win) => {
      expect(covers(win), "the clipped band's covers").to.deep.eq([]);
    });
  });

  it("R2122000 the same band, unclipped, covers the button under it", () => {
    mountProbe(false);
    cy.window().then((win) => {
      expect(covers(win), "the unclipped band's covers").to.deep.eq([`${LINK}: its hit area covers ${BELOW}`]);
    });
  });
});

/** A phone, whose width alone draws the bands (tavern.css's `max-width: 600px`), so no touch is emulated. */
function mountOnPhone(screen: ReactElement): void {
  cy.viewport(390, 844);
  cy.mount(screen);
}

/** With `link` mid-screen, it has its band, `neighbors` are measured beside it, and it covers no control. */
function expectLinkCoversNothing(link: string, neighbors: readonly string[]): void {
  cy.get(link).should("have.length", 1).then(($link) => {
    $link[0]?.scrollIntoView({ block: "center" });
  });
  cy.window().should((win) => {
    const el = win.document.querySelector(link);
    if (el === null) throw new Error(`${link} is not drawn`);
    expect(win.getComputedStyle(el, "::before").position, "the link's band is drawn").to.eq("absolute");
    const measured = measuredControls(win);
    expect(measured, "the measured controls").to.include(el);
    for (const id of neighbors) expect(measured.some((control) => control.getAttribute("data-testid") === id), `${id} is measured`).to.eq(true);
    const name = el.getAttribute("data-testid") ?? `<a> "${el.textContent}"`;
    const covered = hitAreaProblems(win).filter((problem) => problem.startsWith(name));
    expect(covered, "what the link's hit area covers").to.deep.eq([]);
  });
}

const DECK_HINT_LINK = `[data-testid="${practiceTestid.deckHint}"] a`;

describe("a link in a tight column's prose (R2122000, #9428)", () => {
  it("R2122000 the practice deck hint's link covers neither the deck picker nor the Format picker", () => {
    const hints: SavedDecks[] = [{ kind: "anonymous" }, { kind: "none" }];
    for (const saved of hints) {
      mountOnPhone(
        <div className="app-shell tavern one-screen practice practice--lobby">
          <div className="one-screen__body one-screen__stack">
            <PracticeSetup key={saved.kind} saved={saved} initial={{ difficulty: "easy", deck: "random" }} defs={null} defsFailed={false} onStart={() => undefined} />
          </div>
        </div>,
      );
      cy.get(DECK_HINT_LINK).should("have.text", saved.kind === "none" ? "Decks" : "Sign in");
      expectLinkCoversNothing(DECK_HINT_LINK, [practiceTestid.deck, practiceTestid.format]);
    }
  });

  it("R2122000 the Puzzles hub's sign-in link covers no card or difficulty button", () => {
    cy.intercept("GET", "/api/puzzles/daily*", { day: "2026-12-26", puzzles: [] });
    mountOnPhone(<Hub who="guest" battlegrounds={false} />);
    expectLinkCoversNothing(`[data-testid="${puzzlesTestid.signIn}"]`, [puzzlesTestid.infinite, ...PICKED_TIERS.map(puzzlesTestid.tier)]);
  });
});

/** A box may fall this far past its mark (a sub-pixel border, a rounded width) and still be at it. */
const BOX_SLACK_PX = 0.5;

describe("#9714 the hub's difficulty switch", () => {
  for (const width of [390, 800, 1280]) {
    it(`#9714 the hub's difficulty switch stays in Infinite's list item and covers no card (${String(width)} px)`, () => {
      cy.intercept("GET", "/api/puzzles/daily*", { day: "2026-12-26", puzzles: [] });
      cy.viewport(width, 844);
      cy.mount(<Hub who="guest" battlegrounds={false} />);
      cy.get(`[data-testid="${puzzlesTestid.hub}"]`).should("be.visible");
      cy.window().should((win) => {
        const doc = win.document;
        const infinite = doc.querySelector(`[data-testid="${puzzlesTestid.infinite}"]`);
        if (infinite === null) throw new Error("Infinite's card is not drawn");
        const item = infinite.closest("li");
        if (item === null) throw new Error("Infinite's list item is not drawn");
        const label = doc.querySelector(".puzzles-tier__label");
        if (label === null) throw new Error("the Difficulty label is not drawn");
        const tiers = PICKED_TIERS.map((tier) => {
          const button = doc.querySelector(`[data-testid="${puzzlesTestid.tier(tier)}"]`);
          if (button === null) throw new Error(`the ${tier} button is not drawn`);
          return button;
        });
        const itemBox = item.getBoundingClientRect();
        for (const piece of [label, ...tiers]) {
          const box = piece.getBoundingClientRect();
          expect(box.left, "the switch stays inside its list item across").to.be.at.least(itemBox.left - BOX_SLACK_PX);
          expect(box.right, "the switch stays inside its list item across").to.be.at.most(itemBox.right + BOX_SLACK_PX);
          expect(box.top, "the switch stays inside its list item down").to.be.at.least(itemBox.top - BOX_SLACK_PX);
          expect(box.bottom, "the switch stays inside its list item down").to.be.at.most(itemBox.bottom + BOX_SLACK_PX);
        }
        const cards = Array.from(doc.querySelectorAll(".puzzles-card"));
        expect(cards.length, "the hub's cards are drawn").to.be.greaterThan(0);
        for (const piece of [label, ...tiers]) {
          const box = piece.getBoundingClientRect();
          for (const card of cards) {
            const other = card.getBoundingClientRect();
            const across = Math.min(box.right, other.right) - Math.max(box.left, other.left);
            const down = Math.min(box.bottom, other.bottom) - Math.max(box.top, other.top);
            expect(across <= BOX_SLACK_PX || down <= BOX_SLACK_PX, "the switch overlaps no card").to.eq(true);
          }
        }
        // The hub's scrolling region is `.one-screen__body` (index.css: it scrolls inside itself while the page
        // never does, `body { overflow-x: hidden }`). The hub root is not the measure: the switch and its label
        // are contained in the lists checked above, which fit, so the root's extra width in this harness (which
        // loads neither index.css nor the shell around the hub) is not them.
        const body = doc.querySelector(".one-screen__body");
        if (body === null) throw new Error("the hub's scrolling region is not drawn");
        for (const region of [body, ...Array.from(doc.querySelectorAll(".puzzles-cards"))]) {
          expect(region.scrollWidth, "the hub scrolls no wider inside than out").to.be.at.most(region.clientWidth + BOX_SLACK_PX);
        }
      });
    });
  }
});
