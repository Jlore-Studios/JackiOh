// 70 — a public page whose engine does not load (issue #10434; R10434000), against `build:e2e` with no server: every request
// for the WebAssembly module answers one cut short, as Google's renderer is given it, and each page still shows its own title
// and the words its static page was served with. jsdom runs neither the page's own boot nor its stylesheets, so this asks a
// real browser that the words are taken out of `#root` in time and can be seen.

import { landingTestid, shellTestid } from "../../../apps/web/src/auth/testids.ts";
import { ts } from "../../support/testids.ts";

/** The module's built file, whatever its hash. */
const MODULE = /jackioh_wasm_bg[\w.-]*\.br(?:\?.*)?$/u;

/** A module's header, then a code section that says it is longer than what follows. */
const CUT_SHORT = new Uint8Array([0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00, 0x0a, 0xff, 0xff, 0x7f]);

/** `vite preview` answers a screen's own static page only at its folder's address, with the slash; production does at either. */
const PAGES = [
  { path: "/practice/", title: "Practice · JackiOh", words: "A practice game runs in your browser" },
  { path: "/tutorial/", title: "Tutorial · JackiOh", words: "The lessons teach the game one step at a time" },
  { path: "/almanac/", title: "Almanac · JackiOh", words: "Your Units in Defense Position have +2 Attack" },
  { path: "/almanac/core-001", title: "Big D-fender · JackiOh card", words: "Your Units in Defense Position have +2 Attack" },
] as const;

describe("R10434000 a public page whose engine does not load", () => {
  beforeEach(() => {
    cy.intercept({ url: /\/api\// }, { statusCode: 401, body: { code: "unauthenticated", message: "signed out" } });
    cy.intercept({ url: MODULE }, (request) => {
      request.reply({ statusCode: 200, headers: { "content-type": "application/wasm" }, body: CUT_SHORT.buffer });
    }).as("module");
  });

  for (const { path, title, words } of PAGES) {
    it(`R10434000 ${path} keeps its title and its words`, () => {
      cy.visit(path);
      cy.wait("@module");
      cy.get(ts(shellTestid.engineFailed)).within(() => {
        cy.get("h1").should("be.visible");
        cy.contains("p", words).scrollIntoView().should("be.visible");
        cy.get(ts(shellTestid.retry)).should("exist");
      });
      cy.title().should("eq", title);
    });
  }

  it("R10434000 / keeps its title and its ways in", () => {
    cy.visit("/");
    cy.wait("@module");
    cy.get(ts(shellTestid.engineNotice)).should("exist");
    cy.get(ts(landingTestid.play)).should("be.visible");
    cy.title().should("eq", "JackiOh: 1v1 card game in your browser");
  });
});
