// Settings-dialog coverage (R633, R634). The shared account changes only background music and ends off.

import { SESSION_STORAGE_KEY, accounts, routes, server, timeouts } from "../../support/config.ts";
import { ts } from "../../support/testids.ts";
import {
  SETTINGS_CLOSE,
  SETTINGS_OPEN_NAV,
  SETTINGS_PANEL,
  SETTINGS_RESET,
  SETTINGS_RESET_TAB,
  SETTINGS_TABLIST,
  settingId,
  settingsSectionId,
  settingsTabId,
  type SettingsSection,
} from "../../support/ux.ts";
import { WORKSHOP } from "../../../apps/web/src/game/deckbuilder/testids.ts";

/** In the dialog's order (SECTIONS in apps/web/src/settings/SettingsPanel.tsx). */
const TABS: readonly SettingsSection[] = ["gameplay", "visuals", "audio", "emotes"];

/** From MUSIC_FLAGS in apps/web/src/audio/AudioControls.tsx. */
const MUSIC_BACKGROUND = "audio-music-background";

/** `AUDIO_SETTINGS_KEY` in apps/web/src/audio/constants.ts. */
const AUDIO_SETTINGS_KEY = "jackioh.audio.v1";

const SYNC_TIMEOUT = 20_000;

type AccountCopy = { groups: Record<string, { at: number; values: Record<string, unknown> }> };

const account = accounts.p1;

function headers(): Record<string, string> {
  return { authorization: `Bearer ${account().token}` };
}

function readAccount(): Cypress.Chainable<AccountCopy> {
  return cy
    .request<{ settings: AccountCopy }>({ method: "GET", url: `${server.http()}/api/settings`, headers: headers() })
    .its("body.settings");
}

/** Keeps background music off without overwriting existing audio settings. */
function backgroundOffOnTheAccount(): void {
  readAccount().then((copy) => {
    const audio = copy.groups.audio;
    if (audio === undefined) return;
    cy.request({
      method: "PUT",
      url: `${server.http()}/api/settings`,
      headers: headers(),
      body: { groups: { audio: { at: Date.now(), values: { ...audio.values, playMusicInBackground: false } } } },
    });
  });
}

/** Spies on, rather than answers, the page's account requests. */
function spyOnTheAccount(): void {
  cy.intercept("GET", "**/api/settings").as("load");
  cy.intercept("PUT", "**/api/settings").as("save");
}

/**
 * R3228000: `/decks` draws its gear while it waits, and a dialog opened from that gear closes when the decks land
 * (the loading frame and the workshop are different trees), so the specs open it on the loaded workshop.
 */
function waitForDecks(): void {
  cy.get(ts(WORKSHOP), { timeout: timeouts.view }).should("exist");
}

function openSettings(): void {
  cy.get(ts(SETTINGS_OPEN_NAV)).click();
  cy.get(ts(SETTINGS_PANEL)).should("be.visible");
  cy.get(ts(SETTINGS_TABLIST)).should("be.visible");
}

function closeSettings(): void {
  cy.get(ts(SETTINGS_CLOSE)).click();
  cy.get(ts(SETTINGS_PANEL)).should("not.exist");
}

function expectOpenTab(tab: SettingsSection): void {
  for (const other of TABS) {
    const open = other === tab;
    cy.get(ts(settingsTabId(other))).should("have.attr", "aria-selected", String(open));
    cy.get(ts(settingsSectionId(other))).should(open ? "be.visible" : "not.be.visible");
  }
}

function openTab(tab: SettingsSection): void {
  cy.get(ts(settingsTabId(tab))).click();
  expectOpenTab(tab);
}

/** R9368000: the button an option's name is, on the open tab. */
function optionName(name: string): Cypress.Chainable<JQuery<HTMLElement>> {
  return cy.contains("button[aria-controls]:visible", name);
}

/** The explanation the name opens. */
function explanationOf(name: string): Cypress.Chainable<JQuery<HTMLElement>> {
  return optionName(name)
    .invoke("attr", "aria-controls")
    .then((id) => cy.get(`[id="${String(id)}"]`));
}

/** A touch held on `selector` until `name`'s row answers, then lifted, with the lift's click. */
function holdOn(selector: string, name: string, expanded: "true" | "false"): void {
  const touch = { pointerType: "touch", pointerId: 1, button: 0, eventConstructor: "PointerEvent" };
  cy.get(selector).trigger("pointerdown", touch);
  // The row answers at LONG_PRESS_MS: the assertion retries until it has.
  optionName(name).should("have.attr", "aria-expanded", expanded);
  cy.get(selector).trigger("pointerup", touch);
  cy.get(selector).then(($element) => {
    $element[0]?.click();
  });
}

function storedBackground(): Cypress.Chainable<unknown> {
  return cy.window().then((win) => {
    const raw = win.localStorage.getItem(AUDIO_SETTINGS_KEY);
    return raw === null ? undefined : (JSON.parse(raw) as { playMusicInBackground?: unknown }).playMusicInBackground;
  });
}

describe("35 — the settings dialog (#128, #129, R633, R634)", () => {
  describe("signed out, on the landing page", () => {
    beforeEach(() => {
      cy.visit("/");
    });

    it("has four tabs; a click or an arrow key opens one, alone, and it opens again on the last one used", () => {
      openSettings();
      cy.get(ts(SETTINGS_TABLIST))
        .find('[role="tab"]')
        .then(($tabs) => {
          expect(
            [...$tabs].map((tab) => tab.getAttribute("data-testid")),
            "the tabs, in order",
          ).to.deep.equal(TABS.map((tab) => settingsTabId(tab)));
        });
      expectOpenTab("gameplay");
      cy.get(ts(settingsSectionId("gameplay"))).find(ts(settingId("dragToPlay"))).should("exist");

      openTab("visuals");
      cy.get(ts(settingsSectionId("visuals"))).find(ts(settingId("reduceMotion"))).should("exist");
      openTab("audio");
      cy.get(ts(settingsSectionId("audio"))).find(ts(MUSIC_BACKGROUND)).should("exist");

      cy.get(ts(settingsTabId("audio"))).focus().type("{rightarrow}");
      expectOpenTab("emotes");
      cy.focused().type("{rightarrow}");
      expectOpenTab("gameplay");
      cy.focused().should("have.attr", "data-testid", settingsTabId("gameplay"));
      cy.focused().type("{leftarrow}");
      expectOpenTab("emotes");

      closeSettings();
      openSettings();
      expectOpenTab("emotes");
    });

    it("applies Reduce motion at once; Reset this tab puts back only the open tab, and Reset all every tab", () => {
      openSettings();
      cy.get(ts(settingId("dragToPlay"))).should("be.checked").uncheck({ force: true });
      cy.get(ts(settingId("dragToPlay"))).should("not.be.checked");

      openTab("visuals");
      cy.get(ts(settingId("reduceMotion"))).should("not.be.checked").check({ force: true });
      cy.get("html").should("have.attr", "data-reduce-motion", "true");

      cy.get(ts(SETTINGS_RESET_TAB)).should("be.enabled").click();
      cy.get(ts(settingId("reduceMotion"))).should("not.be.checked");
      cy.get("html").should("not.have.attr", "data-reduce-motion");
      openTab("gameplay");
      cy.get(ts(settingId("dragToPlay"))).should("not.be.checked");

      cy.get(ts(SETTINGS_RESET)).click();
      openTab("gameplay");
      cy.get(ts(settingId("dragToPlay"))).should("be.checked");
    });

    it("R9368000 an option's explanation is hidden until its name is pressed or its row held, and leaves the setting alone", () => {
      const drag = `[data-testid="${settingId("dragToPlay")}"]`;
      openSettings();
      openTab("gameplay");
      explanationOf("Drag to play").should("not.be.visible");
      optionName("Drag to play").should("have.attr", "aria-expanded", "false").click();
      explanationOf("Drag to play").should("be.visible");
      optionName("Drag to play").click();
      explanationOf("Drag to play").should("not.be.visible");
      // A button's own key, sent to the browser. Enter is SettingRow.test.tsx's: `cy.press` sends it without its
      // text, so Chrome makes no click of it.
      optionName("Drag to play").focus();
      cy.press(Cypress.Keyboard.Keys.SPACE);
      explanationOf("Drag to play").should("be.visible");
      cy.press(Cypress.Keyboard.Keys.SPACE);
      explanationOf("Drag to play").should("not.be.visible");
      cy.get(drag).should("be.checked");

      holdOn(drag, "Drag to play", "true");
      explanationOf("Drag to play").should("be.visible");
      cy.get(drag).should("be.checked");

      openTab("visuals");
      cy.get(ts(settingsSectionId("visuals"))).find('[aria-expanded="true"]').should("not.exist");
      cy.get(ts("setting-lowGraphics")).check({ force: true });
      // A held picker takes no press: what is under the finger is its row, which opens and says why.
      cy.get(ts("setting-fxIntensity"))
        .should("be.disabled")
        .scrollIntoView()
        .then(($select) => {
          const box = $select[0]?.getBoundingClientRect();
          if (box === undefined) throw new Error("no picker");
          const under = $select[0]?.ownerDocument.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2);
          expect(under?.classList.contains("settings-control"), "a press on the held picker reaches its row").to.eq(true);
          under?.setAttribute("data-e2e-under", "");
        });
      holdOn("[data-e2e-under]", "Effects intensity", "true");
      explanationOf("Effects intensity").should("be.visible").and("contain", "Off while Low graphics is on.");

      // The last option, opened at the bottom of the list, is scrolled into the body.
      optionName("Tilt with my phone").click();
      explanationOf("Effects intensity").should("not.be.visible");
      explanationOf("Tilt with my phone")
        .should("be.visible")
        .should(($text) => {
          const text = $text[0]?.getBoundingClientRect();
          const body = $text[0]?.closest(".settings-body")?.getBoundingClientRect();
          if (text === undefined || body === undefined) throw new Error("no body");
          expect(text.height, "unfolded").to.be.greaterThan(0);
          expect(text.bottom, "inside the scrolled body").to.be.at.most(body.bottom + 1);
          expect(text.top, "inside the scrolled body").to.be.at.least(body.top - 1);
        });
    });

    it("keeps the background-music switch, off by default, across a reload; Reset this tab turns it off", () => {
      openSettings();
      openTab("audio");
      cy.get(ts(MUSIC_BACKGROUND)).should("not.be.checked").check({ force: true });
      cy.get(ts(MUSIC_BACKGROUND)).should("be.checked");
      storedBackground().should("eq", true);

      cy.reload();
      openSettings();
      expectOpenTab("audio");
      cy.get(ts(MUSIC_BACKGROUND)).should("be.checked");

      cy.get(ts(SETTINGS_RESET_TAB)).click();
      cy.get(ts(MUSIC_BACKGROUND)).should("not.be.checked");
      storedBackground().should("eq", false);
    });

  });

  describe("signed in as an active account", () => {
    beforeEach(() => {
      backgroundOffOnTheAccount();
    });

    after(() => {
      backgroundOffOnTheAccount();
    });

    it("a change reaches the account, and a fresh device takes the account's copy", () => {
      spyOnTheAccount();
      cy.visitAs(account(), routes.deckbuilder());
      cy.wait("@load", { timeout: SYNC_TIMEOUT });
      waitForDecks();

      openSettings();
      openTab("audio");
      cy.get(ts(MUSIC_BACKGROUND)).should("not.be.checked").check({ force: true });
      cy.wait("@save", { timeout: SYNC_TIMEOUT }).then((save) => {
        const sent = (save.request.body as { groups?: AccountCopy["groups"] }).groups;
        expect(sent?.audio?.values.playMusicInBackground, "the audio group goes up with the switch on").to.eq(true);
        expect(save.response?.statusCode, "PUT /api/settings answered").to.eq(200);
      });
      readAccount().its("groups.audio.values.playMusicInBackground").should("eq", true);
      closeSettings();

      // Clear storage on the new page: another window's clear writes settings that eclipse the account copy.
      cy.visitAs(account(), routes.deckbuilder(), {
        onBeforeLoad(win) {
          for (const key of Object.keys(win.localStorage)) {
            if (key !== SESSION_STORAGE_KEY) win.localStorage.removeItem(key);
          }
        },
      });
      cy.wait("@load", { timeout: SYNC_TIMEOUT });
      waitForDecks();
      openSettings();
      openTab("audio");
      cy.get(ts(MUSIC_BACKGROUND)).should("be.checked");
      storedBackground().should("eq", true);

      cy.get(ts(MUSIC_BACKGROUND)).uncheck({ force: true });
      cy.wait("@save", { timeout: SYNC_TIMEOUT })
        .its("request.body.groups.audio.values.playMusicInBackground")
        .should("eq", false);
      readAccount().its("groups.audio.values.playMusicInBackground").should("eq", false);
    });
  });
});
