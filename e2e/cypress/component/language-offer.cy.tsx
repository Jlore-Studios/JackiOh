// R9600000: the language offer in a real browser, which jsdom cannot measure: on the landing and under a page's bar,
// on a phone and a desktop, it covers no control, scrolls nothing sideways, and its two answers are a thumb's size.

import type { ReactElement } from "react";

import { languageOfferTestid } from "../../../apps/web/src/i18n/LanguageOffer.tsx";
import { initLocale, resetLocaleForTests } from "../../../apps/web/src/i18n/i18n.ts";
import { askForLanguageOffer, resetLanguageOfferForTests } from "../../../apps/web/src/net/languageOffer.ts";
import { paths } from "../../../apps/web/src/net/navigate.ts";
import LandingRoute from "../../../apps/web/src/routes/landing.tsx";
import PrivacyRoute from "../../../apps/web/src/routes/privacy.tsx";
import { MenuShell } from "../../../apps/web/src/shell/MenuShell.tsx";
import { evidenceShot } from "../../support/evidence.ts";
import { ts as byTestid } from "../../support/testids.ts";

const VIEWPORTS = [
  { label: "small phone", width: 320, height: 640 },
  { label: "phone", width: 390, height: 844 },
  { label: "desktop", width: 1280, height: 720 },
] as const;

/** The smallest a thumb's target may be. */
const TARGET_PX = 44;

/** The most two neighbors in the row stand apart (the row's gap is 16px). */
const BESIDE_PX = 20;

const CONTROLS = 'a[href], button, input, select, textarea, [role="button"]';

const SCREENS: readonly { name: string; path: string; screen: () => ReactElement }[] = [
  { name: "the landing", path: paths.landing, screen: () => <LandingRoute /> },
  { name: "a page's header", path: paths.privacy, screen: () => <PrivacyRoute /> },
];

beforeEach(() => {
  cy.window({ log: false }).then((win) => {
    win.localStorage.clear();
    Object.defineProperty(win.navigator, "languages", { configurable: true, get: () => ["en-US"] });
  });
  cy.intercept("GET", "**/api/country", { body: { country: "CN" } });
  cy.then(async () => {
    resetLocaleForTests();
    resetLanguageOfferForTests();
    await initLocale();
    await askForLanguageOffer();
  });
});

/** Every control on the page but the offer's own, against the offer's box. */
function expectCoversNothing(where: string): void {
  cy.get(byTestid(languageOfferTestid.row)).should(($row) => {
    const row = $row[0];
    expect(row, `the offer is drawn ${where}`).to.not.eq(undefined);
    if (row === undefined) return;
    const offer = row.getBoundingClientRect();
    const win = row.ownerDocument.defaultView;
    expect(offer.left, `the offer starts on screen ${where}`).to.be.at.least(0);
    expect(offer.right, `the offer ends on screen ${where}`).to.be.at.most(win?.innerWidth ?? 0);
    const others = [...row.ownerDocument.querySelectorAll(CONTROLS)].filter((control) => !row.contains(control));
    expect(others.length, `there are controls to cover ${where}`).to.be.greaterThan(1);
    for (const control of others) {
      const box = control.getBoundingClientRect();
      if (box.width === 0 || box.height === 0) continue;
      const overlaps = box.left < offer.right && box.right > offer.left && box.top < offer.bottom && box.bottom > offer.top;
      expect(overlaps, `the offer covers no control ${where}: ${control.outerHTML.slice(0, 120)}`).to.eq(false);
    }
  });
}

describe("R9600000 the offer covers no control", () => {
  for (const viewport of VIEWPORTS) {
    for (const { name, path, screen } of SCREENS) {
      it(`R9600000 the offer covers no control on ${name} at ${viewport.label} ${String(viewport.width)}x${String(viewport.height)}`, () => {
        const where = `on ${name} at ${String(viewport.width)} px`;
        cy.viewport(viewport.width, viewport.height);
        cy.mount(<MenuShell path={path}>{screen()}</MenuShell>);

        cy.get(byTestid(languageOfferTestid.row)).should("be.visible").and("have.attr", "lang", "zh-CN");
        expectCoversNothing(where);
        for (const testid of [languageOfferTestid.yes, languageOfferTestid.no]) {
          cy.get(byTestid(testid)).should(($button) => {
            const box = $button[0]?.getBoundingClientRect();
            expect(box?.height, `${testid} is tall enough ${where}`).to.be.at.least(TARGET_PX);
            expect(box?.width, `${testid} is wide enough ${where}`).to.be.at.least(TARGET_PX);
          });
        }
        // The ✕ ends the words' line, past Yes where that shares it.
        cy.get(byTestid(languageOfferTestid.row)).should(($row) => {
          const [words, yes, close] = ["p", byTestid(languageOfferTestid.yes), byTestid(languageOfferTestid.no)].map((at) => $row[0]?.querySelector(at)?.getBoundingClientRect());
          if (words === undefined || yes === undefined || close === undefined) throw new Error(`the offer has its parts ${where}`);
          expect(close.left, `the ✕ is right of the words ${where}`).to.be.at.least(words.right);
          expect(close.top, `the ✕ shares the words' line ${where}`).to.be.lessThan(words.bottom);
          expect(close.right, `the ✕ ends the row ${where}`).to.be.at.least(yes.right - 1);
          // On a row of their own two buttons stand together, whatever width a screen gives its paragraphs.
          if (yes.top < close.bottom) expect(close.left - yes.right, `Yes stands beside the ✕ ${where}`).to.be.within(0, BESIDE_PX);
        });
        cy.window({ log: false }).should((win) => {
          expect(win.innerWidth, "the viewport is the one asked for").to.eq(viewport.width);
          expect(win.document.documentElement.scrollWidth, `nothing scrolls sideways ${where}`).to.be.at.most(win.innerWidth);
        });
        evidenceShot(`language-offer-${path === paths.landing ? "landing" : "page"}-${String(viewport.width)}`);
      });
    }
  }
});
