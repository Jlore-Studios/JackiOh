// B15, B37, B39: landing and invite-code layout at four viewport widths, which jsdom cannot measure.
// `should` retries through relayout and the fan's animation.

import { useState, type ReactElement } from "react";

import {
  CODE_ALPHABET,
  INVITE_CODE_GROUP_SIZE,
  INVITE_CODE_LENGTH,
  INVITE_CODE_SEPARATOR,
} from "@jackioh/server-config";
import CodeField from "../../../apps/web/src/auth/CodeField.tsx";
import { holdRecoverySession, releaseRecoverySession } from "../../../apps/web/src/auth/redirect.ts";
import {
  codeFieldSegmentTestid,
  codeFieldTestid,
  inviteTestid,
  landingTestid,
  loginTestid,
  resetTestid,
} from "../../../apps/web/src/auth/testids.ts";
import LandingRoute from "../../../apps/web/src/routes/landing.tsx";
import { PLAYER_STATS_KEY, PLAYER_STATS_VERSION } from "../../../apps/web/src/stats/config.ts";
import { dropPlayerStatsCache } from "../../../apps/web/src/stats/store.ts";
import LoginRoute from "../../../apps/web/src/routes/login.tsx";
import ResetPasswordRoute from "../../../apps/web/src/routes/reset-password.tsx";
import { expectNoFocusZoom } from "../../support/focusZoom.ts";
import { ts as byTestid } from "../../support/testids.ts";

import "../../../apps/web/src/auth/auth.css";
import "../../../apps/web/src/auth/tavern.css";

/** B39's four viewports. */
const VIEWPORTS = [
  { label: "small phone", width: 360, height: 740 },
  { label: "phone", width: 390, height: 844 },
  { label: "tablet", width: 768, height: 1024 },
  { label: "desktop", width: 1280, height: 720 },
] as const;

type Viewport = (typeof VIEWPORTS)[number];

/** B37's CTAs: the three doors, plus the corner slot with no session. */
const LANDING_CTAS = [
  landingTestid.play,
  landingTestid.collection,
  landingTestid.shop,
  landingTestid.signIn,
] as const;

const GROUPS = INVITE_CODE_LENGTH / INVITE_CODE_GROUP_SIZE;

/** A full code over R104's alphabet, built from config. */
const LETTERS = CODE_ALPHABET.replace(/[0-9]/g, "");
const BARE_CODE = LETTERS.slice(0, INVITE_CODE_LENGTH);
function grouped(characters: string): string {
  const groups: string[] = [];
  for (let index = 0; index < characters.length; index += INVITE_CODE_GROUP_SIZE) {
    groups.push(characters.slice(index, index + INVITE_CODE_GROUP_SIZE));
  }
  return groups.join(INVITE_CODE_SEPARATOR);
}
const FULL_CODE = grouped(BARE_CODE);

function where(viewport: Viewport): string {
  return `${viewport.label} ${String(viewport.width)}x${String(viewport.height)}`;
}

function expectNoHorizontalOverflow(viewport: Viewport): void {
  cy.window({ log: false }).should((win) => {
    expect(win.innerWidth, "the viewport is the one asked for").to.eq(viewport.width);
    expect(win.document.documentElement.scrollWidth, `the document fits ${where(viewport)}`).to.be.at.most(
      win.innerWidth,
    );
    expect(win.document.body.scrollWidth, `the body fits ${where(viewport)}`).to.be.at.most(win.innerWidth);
  });
}

function expectOnScreen(testid: string, viewport: Viewport): void {
  cy.get(byTestid(testid)).should("be.visible");
  cy.get(byTestid(testid)).should(($element) => {
    const element = $element[0];
    expect(element, `${testid} is mounted`).to.not.eq(undefined);
    if (element === undefined) return;
    const win = element.ownerDocument.defaultView;
    const box = element.getBoundingClientRect();
    expect(box.width, `${testid} has width at ${where(viewport)}`).to.be.greaterThan(0);
    expect(box.height, `${testid} has height at ${where(viewport)}`).to.be.greaterThan(0);
    expect(Math.floor(box.left), `${testid} starts on screen at ${where(viewport)}`).to.be.at.least(0);
    expect(Math.ceil(box.right), `${testid} ends on screen at ${where(viewport)}`).to.be.at.most(
      win?.innerWidth ?? viewport.width,
    );
  });
}

function CodeFieldHarness(): ReactElement {
  const [value, setValue] = useState("");
  return (
    <div className="app-shell invite-screen tavern">
      <div className="panel panel--auth">
        <label htmlFor="invite-code">Invite code</label>
        <CodeField
          id="invite-code"
          value={value}
          onChange={(next) => {
            setValue(next.formatted);
          }}
        />
      </div>
    </div>
  );
}

beforeEach(() => {
  // No session: the corner slot settles on `landing-sign-in` with no request.
  cy.window({ log: false }).then((win) => {
    win.localStorage.clear();
  });
});

describe("B39 the landing page fits 360, 390, 768 and 1280 px", () => {
  for (const viewport of VIEWPORTS) {
    it(`B39 no horizontal overflow, and every CTA on screen, at ${where(viewport)}`, () => {
      cy.viewport(viewport.width, viewport.height);
      cy.mount(<LandingRoute />);

      cy.get(byTestid(landingTestid.root)).should("be.visible");
      cy.get(byTestid(landingTestid.root)).should("have.attr", "data-account", "anonymous");
      for (const cta of LANDING_CTAS) expectOnScreen(cta, viewport);
      // B38: the fan must fit too.
      cy.get(byTestid(landingTestid.fan)).should("exist");

      expectNoHorizontalOverflow(viewport);
    });

    // #1577: title, fan and the three doors fit the first screen unscrolled; the stats floor stays below.
    it(`B39 the hero ends inside the first screen at ${where(viewport)}`, () => {
      cy.viewport(viewport.width, viewport.height);
      cy.mount(<LandingRoute />);

      cy.get(byTestid(landingTestid.root)).should("be.visible");
      cy.get(".landing .landing-hero").should(($hero) => {
        const hero = $hero[0];
        expect(hero, "the hero is mounted").to.not.eq(undefined);
        if (hero === undefined) return;
        const box = hero.getBoundingClientRect();
        const height = hero.ownerDocument.defaultView?.innerHeight ?? viewport.height;
        expect(Math.ceil(box.bottom), `the hero ends inside the first screen at ${where(viewport)}`).to.be.at.most(
          height,
        );
      });
    });

    // R1584000: the stats floor is one screen holding the showcase and footer, with no scrolling inside.
    // R1743000: the showcase has no arrow or dot to fit.
    it(`B39 R1584000 R1743000 the stats floor fits one screen below the hero at ${where(viewport)}`, () => {
      cy.viewport(viewport.width, viewport.height);
      cy.window({ log: false }).then((win) => {
        win.localStorage.setItem(
          PLAYER_STATS_KEY,
          JSON.stringify({
            v: PLAYER_STATS_VERSION,
            games: 12,
            wins: 7,
            losses: 5,
            draws: 0,
            cards: { "core-004": { seen: 12, played: 9, defeated: 4 } },
          }),
        );
        dropPlayerStatsCache();
      });
      cy.mount(<LandingRoute />);

      cy.get(byTestid(landingTestid.showcase)).should("have.attr", "role", "button");
      cy.get(byTestid(landingTestid.showcase)).find("button").should("not.exist");
      cy.get(".landing .landing-floor").should(($floor) => {
        const floor = $floor[0];
        expect(floor, "the floor is mounted").to.not.eq(undefined);
        if (floor === undefined) return;
        const win = floor.ownerDocument.defaultView;
        const box = floor.getBoundingClientRect();
        expect(box.height, `the floor is one screen at ${where(viewport)}`).to.be.at.most((win?.innerHeight ?? viewport.height) + 1);
        const stats = floor.querySelector(".landing-stats");
        expect(stats, "the stats are in the floor").to.not.eq(null);
        if (stats === null) return;
        expect(stats.scrollHeight, `the stats do not scroll at ${where(viewport)}`).to.be.at.most(stats.clientHeight + 1);
        const footer = floor.querySelector(".site-footer");
        expect(footer, "the footer is in the floor").to.not.eq(null);
        if (footer !== null) {
          expect(footer.getBoundingClientRect().bottom, `the footer ends in the floor at ${where(viewport)}`).to.be.at.most(box.bottom + 1);
        }
        for (const testid of [landingTestid.showcase]) {
          const inside = floor.querySelector(byTestid(testid));
          expect(inside, `${testid} is in the floor`).to.not.eq(null);
          if (inside === null) continue;
          const at = inside.getBoundingClientRect();
          expect(at.top, `${testid} starts in the floor at ${where(viewport)}`).to.be.at.least(box.top - 1);
          expect(at.bottom, `${testid} ends in the floor at ${where(viewport)}`).to.be.at.most(box.bottom + 1);
        }
      });
      expectNoHorizontalOverflow(viewport);
    });
  }
});

// #9230: what the game is, between the hero and the floor, for a visitor with no session.
describe("R9230000 the About section fits below the hero", () => {
  for (const viewport of VIEWPORTS.filter(({ label }) => label === "phone" || label === "desktop")) {
    it(`R9230000 the About section and the footer fit one screen below the hero at ${where(viewport)}`, () => {
      cy.viewport(viewport.width, viewport.height);
      cy.mount(<LandingRoute />);

      cy.get(byTestid(landingTestid.about)).should("be.visible");
      cy.get(byTestid(landingTestid.about)).should(($about) => {
        const about = $about[0];
        expect(about, "the section is mounted").to.not.eq(undefined);
        if (about === undefined) return;
        const win = about.ownerDocument.defaultView;
        const hero = about.ownerDocument.querySelector(".landing .landing-hero");
        const footer = about.ownerDocument.querySelector(".site-footer");
        expect(hero, "the hero is mounted").to.not.eq(null);
        expect(footer, "the footer is mounted").to.not.eq(null);
        if (hero === null || footer === null) return;
        const top = about.getBoundingClientRect().top;
        expect(Math.floor(top), "the section is below the hero").to.be.at.least(Math.floor(hero.getBoundingClientRect().bottom));
        expect(
          Math.ceil(footer.getBoundingClientRect().bottom - top),
          `the section and the footer fit one screen at ${where(viewport)}`,
        ).to.be.at.most(win?.innerHeight ?? viewport.height);
      });
      expectNoHorizontalOverflow(viewport);
    });
  }
});

// R2122000: the narrowest label a language gives these links is two Chinese characters, so each link's band has to
// widen it to --hit-min. The text is set here: the geometry is what is held. Spec 47 measures the English.
describe("R9230000 the About section's and the footer's links under a finger", () => {
  it("R9230000 R2122000 a two-character label takes --hit-min both ways at phone 390x844", () => {
    cy.viewport(390, 844);
    cy.mount(<LandingRoute />);
    for (const holder of [landingTestid.about, "site-footer"]) {
      cy.get(`${byTestid(holder)} a`).should("have.length.greaterThan", 0).then(($links) => {
        for (const link of $links.toArray()) link.textContent = "教程";
      });
      cy.get(`${byTestid(holder)} a`).should(($links) => {
        for (const link of $links.toArray()) {
          const win = link.ownerDocument.defaultView!;
          const hitMin = parseFloat(win.getComputedStyle(link.ownerDocument.documentElement).getPropertyValue("--hit-min"));
          const band = win.getComputedStyle(link, "::before");
          expect(parseFloat(band.width), `${holder}: the band's width`).to.be.at.least(hitMin);
          expect(parseFloat(band.height), `${holder}: the band's height`).to.be.at.least(hitMin);
        }
      });
    }
  });
});

describe("B39 the invite code field fits 360, 390, 768 and 1280 px", () => {
  for (const viewport of VIEWPORTS) {
    it(`B39 no horizontal overflow, empty and full, and the input on screen, at ${where(viewport)}`, () => {
      cy.viewport(viewport.width, viewport.height);
      cy.mount(<CodeFieldHarness />);

      expectOnScreen(inviteTestid.input, viewport);
      cy.get(byTestid(codeFieldTestid.root)).should("have.attr", "data-complete", "false");
      expectNoHorizontalOverflow(viewport);

      // As spec 10 types it, with no `force`: a segment drawn over the input fails here.
      cy.get(byTestid(inviteTestid.input)).type(BARE_CODE.toLowerCase());
      cy.get(byTestid(inviteTestid.input)).should("have.value", FULL_CODE);
      cy.get(byTestid(codeFieldTestid.root)).should("have.attr", "data-complete", "true");

      // B15.
      for (let index = 0; index < GROUPS; index += 1) {
        cy.get(byTestid(codeFieldSegmentTestid(index))).should("have.attr", "data-state", "complete");
        cy.get(byTestid(codeFieldSegmentTestid(index))).should(($segment) => {
          const segment = $segment[0];
          expect(segment, `segment ${String(index)} is mounted`).to.not.eq(undefined);
          if (segment === undefined) return;
          const box = segment.getBoundingClientRect();
          expect(Math.floor(box.left), `segment ${String(index)} starts on screen`).to.be.at.least(0);
          expect(Math.ceil(box.right), `segment ${String(index)} ends on screen`).to.be.at.most(viewport.width);
        });
      }
      cy.get(byTestid(codeFieldSegmentTestid(GROUPS))).should("not.exist");
      cy.get(byTestid(codeFieldTestid.progress)).should("be.visible");

      expectOnScreen(inviteTestid.input, viewport);
      expectNoHorizontalOverflow(viewport);
    });
  }

  it("B39 a refused character's hint fits the narrowest viewport too", () => {
    const narrowest = VIEWPORTS[0];
    cy.viewport(narrowest.width, narrowest.height);
    cy.mount(<CodeFieldHarness />);

    // An excluded character: the hint is the longest line the field ever shows.
    cy.get(byTestid(inviteTestid.input)).type(`${BARE_CODE.slice(0, INVITE_CODE_GROUP_SIZE)}0`);
    cy.get(byTestid(codeFieldTestid.hint)).should("have.attr", "data-kind", "excluded");
    expectOnScreen(codeFieldTestid.hint, narrowest);
    expectOnScreen(inviteTestid.input, narrowest);
    expectNoHorizontalOverflow(narrowest);
  });
});

describe("the auth fields do not make iOS zoom the page", () => {
  const phone = VIEWPORTS[1];

  it("sign-in's email and password are 16px or larger on a phone", () => {
    cy.viewport(phone.width, phone.height);
    cy.mount(<LoginRoute />);
    expectNoFocusZoom(byTestid(loginTestid.email));
    expectNoFocusZoom(byTestid(loginTestid.password));
  });

  it("the reset form's password fields are 16px or larger on a phone", () => {
    cy.viewport(phone.width, phone.height);
    holdRecoverySession({ accessToken: "a.b.c", refreshToken: "r", expiresAt: 4_000_000_000_000 }, "p@example.com");
    cy.mount(<ResetPasswordRoute />);
    expectNoFocusZoom(byTestid(resetTestid.password));
    expectNoFocusZoom(byTestid(resetTestid.confirm));
    cy.then(() => {
      releaseRecoverySession();
    });
  });

  it("the invite code field is 16px or larger on a phone", () => {
    cy.viewport(phone.width, phone.height);
    cy.mount(<CodeFieldHarness />);
    expectNoFocusZoom(byTestid(inviteTestid.input));
  });
});

// Landscape phones leave little room above the keyboard, so auth submits must be above the fold.

const LANDSCAPE_PHONE = { label: "phone on its side", width: 844, height: 390 } as const;

/** Its whole box is in the first screen, the page scrolled to the top. */
function expectAboveTheFold(testid: string): void {
  cy.window({ log: false }).then((win) => {
    win.scrollTo(0, 0);
  });
  cy.get(byTestid(testid)).should(($element) => {
    const element = $element[0];
    expect(element, `${testid} is mounted`).to.not.eq(undefined);
    if (element === undefined) return;
    const win = element.ownerDocument.defaultView;
    const box = element.getBoundingClientRect();
    expect(Math.ceil(box.bottom), `${testid} ends inside the first screen`).to.be.at.most(
      win?.innerHeight ?? LANDSCAPE_PHONE.height,
    );
  });
}

describe("a phone on its side reaches each auth form's button without scrolling", () => {
  it("sign-in, then create-account", () => {
    cy.viewport(LANDSCAPE_PHONE.width, LANDSCAPE_PHONE.height);
    cy.mount(<LoginRoute />);
    expectAboveTheFold(loginTestid.submit);
    cy.get(byTestid(loginTestid.mode)).click();
    cy.get(byTestid(loginTestid.form)).should("have.attr", "data-mode", "signUp");
    expectAboveTheFold(loginTestid.submit);
    cy.window({ log: false }).should((win) => {
      expect(win.document.documentElement.scrollWidth, "no horizontal scroll").to.be.at.most(win.innerWidth);
    });
  });

  it("the reset form", () => {
    cy.viewport(LANDSCAPE_PHONE.width, LANDSCAPE_PHONE.height);
    holdRecoverySession({ accessToken: "a.b.c", refreshToken: "r", expiresAt: 4_000_000_000_000 }, "p@example.com");
    cy.mount(<ResetPasswordRoute />);
    expectAboveTheFold(resetTestid.submit);
    cy.then(() => {
      releaseRecoverySession();
    });
  });
});
