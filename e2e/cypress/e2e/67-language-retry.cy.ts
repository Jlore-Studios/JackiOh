// 67 — a start whose Chinese does not load (issue #9564; R9564000), against `build:e2e` with no server: the dictionary and
// the card tables are cut off while the page opens, so the landing draws in English; once the connection lets them through, a
// later try asks the network for them again and the page turns Chinese with no reload. jsdom cannot say whether a browser
// remembers a failed `import()` (Chrome 154 does), so this is asked of a real one.

import { landingTestid } from "../../../apps/web/src/auth/testids.ts";
import { ts } from "../../support/testids.ts";

/** Mirrors `LOCALE_STORAGE_KEY` in apps/web/src/i18n/i18n.ts. */
const LOCALE_STORAGE_KEY = "jackioh.locale";

/** The built files of `i18n/zh-CN.json` and the two card tables, as chunks (`.js`) and as JSON, under the names the build gives them. */
const CHINESE_FILES = /\/assets\/(?:zh-CN|chinese|chinese-terms)-[\w-]+\.(?:js|json)$/u;

/** Past every timed try (`START_RETRY_WAITS_MS`, net/addressLanguage.ts), with room for the files to arrive. */
const RETRIES_TIMEOUT = 60_000;

/** A property a reload would lose. */
type Marked = Cypress.AUTWindow & { sameDocument?: boolean };

describe("R9564000 a start whose Chinese does not load", () => {
  it("R9564000 a blocked dictionary is asked for again and the page turns Chinese with no reload", () => {
    // A flag, not "the first request": a browser may resend a dropped connection by itself.
    let blocked = true;
    let refused = 0;
    let served = 0;
    cy.intercept({ url: CHINESE_FILES }, (request) => {
      if (blocked) {
        refused += 1;
        request.reply({ forceNetworkError: true });
      } else {
        served += 1;
        request.continue();
      }
    });

    cy.visit("/", {
      onBeforeLoad(win) {
        win.localStorage.setItem(LOCALE_STORAGE_KEY, "zh-CN");
      },
    });
    cy.get(ts(landingTestid.play)).should("contain.text", "Play");
    cy.get("html").should("have.attr", "lang", "en");
    cy.window().then((win) => {
      (win as Marked).sameDocument = true;
      expect(refused, "requests for the Chinese files that were cut off").to.be.greaterThan(0);
      blocked = false;
    });

    cy.get(ts(landingTestid.play), { timeout: RETRIES_TIMEOUT }).should("contain.text", "开始游戏");
    cy.get("html").should("have.attr", "lang", "zh-CN");
    cy.window().then((win) => {
      expect(served, "requests for the Chinese files after the block").to.be.greaterThan(0);
      expect((win as Marked).sameDocument, "the page was not reloaded").to.eq(true);
    });
  });
});
