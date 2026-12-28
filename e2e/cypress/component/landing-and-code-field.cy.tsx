// B15, B37, B39: landing and invite-code layout at four viewport widths, which jsdom cannot measure.
// `should` retries through relayout and the fan's animation.

import { useState, type ReactElement } from "react";

import { CATALOG } from "@jackioh/cards";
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
import { FAN_CARD_MAX_PX } from "../../../apps/web/src/routes/landingFan.ts";
import { bgFanFace, bgFanPool, fitsTheBgFan } from "../../../apps/web/src/battlegrounds/landingFan.ts";
import { CardFace } from "../../../apps/web/src/cards/CardFace.tsx";
import { resetCardPicksSyncForTests } from "../../../apps/web/src/cards/cardPicksSync.ts";
import { resetProficiencySyncForTests } from "../../../apps/web/src/cards/proficiencySync.ts";
import { clearReadCache } from "../../../apps/web/src/net/readCache.ts";
import { E2E_SESSION_STORAGE_KEY } from "../../../apps/web/src/net/session.ts";
import { noteBattlegroundsOpen } from "../../../apps/web/src/net/battlegroundsOpen.ts";
import { BATTLEGROUNDS_TALLY_KEY, BATTLEGROUNDS_TALLY_VERSION, PLAYER_STATS_KEY, PLAYER_STATS_VERSION } from "../../../apps/web/src/stats/config.ts";
import { MenuShell } from "../../../apps/web/src/shell/MenuShell.tsx";
import { seeded } from "../../../apps/web/src/test/random.ts";
import { dropPlayerStatsCache } from "../../../apps/web/src/stats/store.ts";
import LoginRoute from "../../../apps/web/src/routes/login.tsx";
import ResetPasswordRoute from "../../../apps/web/src/routes/reset-password.tsx";
import { evidenceShot, SHOTS } from "../../support/evidence.ts";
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

function where(viewport: { readonly label: string; readonly width: number; readonly height: number }): string {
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

/** The reads of an active account that has a foil, finish, border and stamp on every card, so whatever is dealt wears them. */
function serveEquippedAccount(): void {
  const ids = Object.keys(CATALOG);
  const bodies: Record<string, unknown> = {
    "/api/auth/me": {
      profile: { id: "profile-1", status: "active" },
      needsInviteCode: false,
      emailVerified: true,
      currentMatchId: null,
      email: "player@example.test",
    },
    "/api/card-picks": { cards: ids.map((cardId) => ({ cardId, foil: "foil-rainbow", finish: "finish-gilded-edge", border: "border-circuit" })) },
    "/api/proficiency": { cards: ids.map((cardId) => ({ cardId, plays: 999, level: 5, stamp: 3 })) },
  };
  cy.window({ log: false }).then((win) => {
    win.localStorage.setItem(E2E_SESSION_STORAGE_KEY, JSON.stringify({ accessToken: "e2e-token" }));
    const passThrough = win.fetch.bind(win);
    cy.stub(win, "fetch").callsFake((input: RequestInfo | URL, init?: RequestInit) => {
      const url = input instanceof win.Request ? input.url : String(input);
      const body = bodies[new URL(url, win.location.href).pathname];
      if (body === undefined) return passThrough(input, init);
      return Promise.resolve(new win.Response(JSON.stringify(body), { status: 200, headers: { "content-type": "application/json" } }));
    });
  });
}

/** The sizes issue #9506 measured the home page at. */
const FIRST_FRAME_VIEWPORTS = [VIEWPORTS[1], { label: "desktop", width: 1280, height: 800 }] as const;

/** What a player reads and presses first, and how far it may move when the client draws over the static page. */
const STAYS_PUT = [".landing .landing-wordmark", ".landing a.landing-cta--primary"] as const;
const MOVES_AT_MOST_PX = 2;

function placeOf(doc: Document, selector: string): { x: number; y: number } {
  const element = doc.querySelector(selector);
  expect(element, `${selector} is drawn`).to.not.eq(null);
  const { x, y } = element!.getBoundingClientRect();
  return { x, y };
}

// R9506000: index.html's `#root` is the client's own first frame. jsdom has no layout, so it is measured here: the
// static markup under the same styles, then the route in its shell, drawn where that markup was.
describe("R9506000 the static home page and the drawn one", () => {
  for (const viewport of FIRST_FRAME_VIEWPORTS) {
    it(`R9506000 the wordmark and Play stay put when the client draws, at ${where(viewport)}`, () => {
      cy.viewport(viewport.width, viewport.height);
      const before = new Map<string, { x: number; y: number }>();
      cy.readFile("../apps/web/index.html").then((html: string) => {
        const root = new DOMParser().parseFromString(html, "text/html").getElementById("root");
        expect(root, "index.html has a #root").to.not.eq(null);
        cy.document().then((doc) => {
          doc.querySelector("[data-cy-root]")!.innerHTML = root!.innerHTML;
          return doc.fonts.ready.then(() => {
            for (const selector of STAYS_PUT) before.set(selector, placeOf(doc, selector));
            doc.querySelector("[data-cy-root]")!.innerHTML = "";
          });
        });
      });
      cy.then(() => {
        cy.mount(
          <MenuShell path="/">
            <LandingRoute />
          </MenuShell>,
        );
      });
      cy.get(byTestid(landingTestid.root)).should("have.attr", "data-account", "anonymous");
      cy.get(byTestid(landingTestid.fan)).find(".cf").should("have.length.greaterThan", 0);
      cy.document().should((doc) => {
        for (const selector of STAYS_PUT) {
          const was = before.get(selector)!;
          const now = placeOf(doc, selector);
          expect(now.x, `${selector} x at ${where(viewport)}`).to.be.closeTo(was.x, MOVES_AT_MOST_PX);
          expect(now.y, `${selector} y at ${where(viewport)}`).to.be.closeTo(was.y, MOVES_AT_MOST_PX);
        }
      });
    });
  }
});

// Pictures of the fan for the pull request (issue #9366), taken only with `--expose shots=1`: the same hand,
// signed out and signed in with cosmetics equipped.
if (SHOTS) {
  describe("R9366000 the fan with and without equipped cosmetics", () => {
    // A new page each time: the account's syncs and kept reads outlive a mount.
    beforeEach(() => {
      resetCardPicksSyncForTests();
      resetProficiencySyncForTests();
      clearReadCache();
    });
    for (const viewport of [VIEWPORTS[3], VIEWPORTS[1]]) {
      for (const equipped of [false, true]) {
        it(`R9366000 ${equipped ? "equipped" : "bare"} at ${where(viewport)}`, () => {
          cy.viewport(viewport.width, viewport.height);
          if (equipped) serveEquippedAccount();
          cy.mount(<LandingRoute random={seeded(5)} cosmeticsGated={false} />);
          cy.get(byTestid(landingTestid.fan)).find(".cf").should("have.length", 4);
          if (equipped) cy.get(`${byTestid(landingTestid.fan)} .cf[data-finish] [data-stamp]`).should("exist");
          // Cypress jumps the deal's animation to its end for the capture.
          evidenceShot(`landing-fan-${equipped ? "equipped" : "bare"}-${String(viewport.width)}x${String(viewport.height)}`, {
            capture: "viewport",
            overwrite: true,
          });
        });
      }
    }
  });
}

// R9961000: a device whose finished games were all Battlegrounds, on a server with the mode on. Pictures of the hand
// for the pull request (issue #9961) with `--expose shots=1`.
describe("R9961000 the Battlegrounds fan", () => {
  afterEach(() => {
    noteBattlegroundsOpen(null);
  });
  for (const viewport of [VIEWPORTS[1], VIEWPORTS[3]]) {
    it(`R9961000 the Battlegrounds fan at ${where(viewport)}`, () => {
      cy.viewport(viewport.width, viewport.height);
      cy.window({ log: false }).then((win) => {
        win.localStorage.setItem(BATTLEGROUNDS_TALLY_KEY, JSON.stringify({ v: BATTLEGROUNDS_TALLY_VERSION, games: 7, open: [] }));
        dropPlayerStatsCache();
        noteBattlegroundsOpen(true);
      });
      cy.mount(<LandingRoute random={seeded(5)} />);
      cy.get(byTestid(landingTestid.fan)).should("have.attr", "data-kind", "battlegrounds");
      cy.get(byTestid(landingTestid.fan)).find(".cf").should("have.length", 4);
      expectNoHorizontalOverflow(viewport);
      if (SHOTS) {
        // Cypress jumps the deal's animation to its end for the capture.
        evidenceShot(`landing-fan-battlegrounds-${String(viewport.width)}x${String(viewport.height)}`, { capture: "viewport", overwrite: true });
      }
    });
  }
});

// R9961000, R1017002: every face the Battlegrounds hand can deal prints whole at the widest fan card. Its words are the
// mode's, and a tribe's chip takes room the card game's faces do not.
describe("R9961000: every Unit the Battlegrounds hand can deal prints whole on a fan card", () => {
  for (const radiant of [false, true]) {
    it(`R9961000 every ${radiant ? "radiant" : "base"} face, at ${String(FAN_CARD_MAX_PX)}px wide`, () => {
      // Asked inside the test: a face is worked out by the module, which the support file loads first.
      cy.wrap(null, { log: false }).then(() => {
        const ids = bgFanPool().filter(fitsTheBgFan);
        // Control: an empty pool fits trivially.
        expect(ids.length, "faces to measure").to.be.greaterThan(0);
        cy.mount(
          <div style={{ display: "flex", flexWrap: "wrap", alignItems: "flex-start", gap: 8 }}>
            {ids.map((id) => (
              <div key={id} data-fit-box={id} style={{ width: FAN_CARD_MAX_PX, aspectRatio: "5 / 7", flex: "none" }}>
                <CardFace face={bgFanFace({ id, radiant })} layout="full" />
              </div>
            ))}
          </div>,
        );
        cy.get("[data-fit-box] > .cf").should("have.length", ids.length);
        cy.document({ log: false }).should((doc) => {
          const problems = ids.flatMap((id) => {
            const cf = doc.querySelector(`[data-fit-box="${id}"] > .cf`)!;
            // A Unit with no words has no rules box.
            const boxes = bgFanFace({ id, radiant }).text.full === "" ? [".card-name"] : [".card-name", ".card-text"];
            const cut = boxes.flatMap((selector) => {
              const el = cf.querySelector<HTMLElement>(selector);
              if (el === null) return [`${id}: no ${selector}`];
              const over = el.scrollHeight > el.clientHeight + 1 || el.scrollWidth > el.clientWidth + 1;
              return over ? [`${id}: ${selector} overflows`] : [];
            });
            const shrunk = cf.hasAttribute("data-long") || cf.querySelector("[data-clamped]") !== null;
            return shrunk ? [...cut, `${id}: takes the long layout or clamps`] : cut;
          });
          expect(problems.join("; ")).to.equal("");
        });
      });
    });
  }
});

// R2122000: the narrowest label a language gives the footer's links is two Chinese characters, so each link's band has
// to widen it to --hit-min. The text is set here: the geometry is what is held. Spec 47 measures the English.
describe("R2122000 the footer's links under a finger", () => {
  it("R2122000 a two-character label takes --hit-min both ways at phone 390x844", () => {
    cy.viewport(390, 844);
    cy.mount(<LandingRoute />);
    cy.get(`${byTestid("site-footer")} a`).should("have.length.greaterThan", 0).then(($links) => {
      for (const link of $links.toArray()) link.textContent = "教程";
    });
    cy.get(`${byTestid("site-footer")} a`).should(($links) => {
      for (const link of $links.toArray()) {
        const win = link.ownerDocument.defaultView!;
        const hitMin = parseFloat(win.getComputedStyle(link.ownerDocument.documentElement).getPropertyValue("--hit-min"));
        const band = win.getComputedStyle(link, "::before");
        expect(parseFloat(band.width), "the band's width").to.be.at.least(hitMin);
        expect(parseFloat(band.height), "the band's height").to.be.at.least(hitMin);
      }
    });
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
