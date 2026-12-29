// Issue #10041: the collected emotes and their picker in a real browser (R10041001, R10041003). The sheet draws every one
// as the collection does and as a game shows it, a Legendary's and a Mythic's bigger; the picker, on the Collection's own
// route and in the Settings panel, fits a desktop and a phone with every target a finger's size. `--expose shots=1` takes both for a person to see.

import type { ReactElement } from "react";

import { AccountCosmeticsOwned } from "../../../apps/web/src/cards/cosmetics.ts";
import { collectionTestid } from "../../../apps/web/src/collection/collection.ts";
import { chaseRarityOf, emoteCosmeticId } from "../../../apps/web/src/emotes/collected.ts";
import { collectedName } from "../../../apps/web/src/emotes/collectedName.ts";
import { EmojiArt } from "../../../apps/web/src/emotes/EmojiArt.tsx";
import { EMOTE_SLOTS, resetPickedEmotesForTests } from "../../../apps/web/src/emotes/picked.ts";
import { EmoteShow } from "../../../apps/web/src/emotes/ui.tsx";
import SettingsPanel from "../../../apps/web/src/settings/SettingsPanel.tsx";
import CollectionRoute from "../../../apps/web/src/routes/collection.tsx";
import { ownedCosmeticsOf, walletInfo } from "../../../apps/web/src/shop/fixtures.ts";
import { COLLECTED_EMOTE_IDS, type CollectedEmoteId } from "../../../apps/web/src/wire/emotes.ts";
import { evidenceShot } from "../../support/evidence.ts";
import { expectNoHorizontalOverflow, expectNoPageScroll, one } from "../../support/layout.ts";
import { EMOTE_BUBBLE, ts } from "../../support/testids.ts";
import { settingsTabId } from "../../support/ux.ts";

const VIEWPORTS = [
  { name: "desktop", width: 1280, height: 720 },
  { name: "phone", width: 390, height: 844 },
] as const;

/** B29's floor for a touch target. */
const TOUCH_PX = 44;
/** Subpixel rounding. */
const EPSILON = 0.5;
/** Far longer than a test: a sticker held on screen while it is measured and pictured. */
const HELD_UNTIL = Date.now() + 600_000;

const SHEET = "emote-sheet";

function Tile({ emote, held }: { emote: CollectedEmoteId; held: boolean }): ReactElement {
  return (
    <figure data-emote={emote} style={{ margin: 0, textAlign: "center", fontSize: "12px" }}>
      <div style={{ position: "relative", width: "104px", height: "132px", margin: "0 auto" }}>
        {held ? (
          <EmoteShow show={{ key: 1, emote, text: null, until: HELD_UNTIL }} />
        ) : (
          <div style={{ position: "absolute", left: "16px", top: "30px", width: "72px", height: "72px" }}>
            <EmojiArt emoji={emote} />
          </div>
        )}
      </div>
      <figcaption>{collectedName(emote)}</figcaption>
    </figure>
  );
}

function Sheet({ held }: { held: boolean }): ReactElement {
  return (
    <div className="app-shell app-shell--wide">
      <div data-testid={SHEET} style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(112px, 1fr))", gap: "8px" }}>
        {COLLECTED_EMOTE_IDS.map((emote) => (
          <Tile key={emote} emote={emote} held={held} />
        ))}
      </div>
    </div>
  );
}

/** Answers the route's reads; `null` for one the picker does not need, which that part of the screen shows as failed. */
function serveFixtures(): void {
  const bodies: Record<string, unknown> = { "/api/wallet": walletInfo(), "/api/cosmetics": ownedCosmeticsOf() };
  cy.window({ log: false }).then((win) => {
    const passThrough = win.fetch.bind(win);
    cy.stub(win, "fetch").callsFake((input: RequestInfo | URL, init?: RequestInit) => {
      const url = input instanceof win.Request ? input.url : String(input);
      const path = new URL(url, win.location.href).pathname;
      if (!path.startsWith("/api/")) return passThrough(input, init);
      const body = bodies[path];
      return Promise.resolve(
        new win.Response(JSON.stringify(body ?? {}), {
          status: body === undefined ? 404 : 200,
          headers: { "content-type": "application/json" },
        }),
      );
    });
  });
}

function setSection(section: string | null): void {
  cy.window({ log: false }).then((win) => {
    const url = new URL(win.location.href);
    if (section === null) url.searchParams.delete("section");
    else url.searchParams.set("section", section);
    win.history.replaceState(null, "", url);
  });
}

/** Every element `selector` finds is at least a finger wide and high. */
function expectTouchSized(selector: string): void {
  cy.get(selector).should((found) => {
    expect(found.length, `${selector} is on the screen`).to.be.greaterThan(0);
    for (const element of found) {
      const box = element.getBoundingClientRect();
      expect(Math.min(box.width, box.height), `${element.getAttribute("aria-label") ?? selector}'s size`).to.be.at.least(TOUCH_PX - EPSILON);
    }
  });
}

describe("R10041003 the collected emotes", () => {
  for (const viewport of VIEWPORTS) {
    it(`R10041003 every one is drawn, still and as a game shows it, on a ${viewport.name}`, () => {
      cy.viewport(viewport.width, viewport.height);
      cy.mount(<Sheet held={false} />);
      cy.get(`${ts(SHEET)} svg.emote-collected-svg`).should("have.length", COLLECTED_EMOTE_IDS.length);
      evidenceShot(`emotes-sheet-${viewport.name}`, undefined, ts(SHEET));

      cy.mount(<Sheet held />);
      cy.get(ts(EMOTE_BUBBLE)).should("have.length", COLLECTED_EMOTE_IDS.length);
      // The entrance ends on the sticker at its own size: `offsetWidth` is the layout's, whatever the transform.
      cy.get(ts(SHEET)).should((sheet) => {
        const width = (emote: CollectedEmoteId): number =>
          one(sheet[0]?.ownerDocument ?? document, `[data-emote="${emote}"] ${ts(EMOTE_BUBBLE)}`).offsetWidth;
        const widths = (rarity: string | null): number[] =>
          COLLECTED_EMOTE_IDS.filter((emote) => chaseRarityOf(emote) === rarity).map(width);
        expect(Math.min(...widths("Legendary")), "a Legendary sticker is bigger than an Epic one").to.be.greaterThan(Math.max(...widths(null)));
        expect(Math.min(...widths("Mythic")), "a Mythic sticker is bigger than a Legendary one").to.be.greaterThan(
          Math.max(...widths("Legendary")),
        );
      });
    });
  }
});

describe("R10041001 the emote hand picker", () => {
  beforeEach(() => {
    cy.window({ log: false }).then((win) => {
      win.localStorage.clear();
      resetPickedEmotesForTests();
    });
  });
  afterEach(() => {
    setSection(null);
  });

  for (const viewport of VIEWPORTS) {
    it(`R10041001 fits a ${viewport.name}: every slot and emote a finger's size, nothing wider than the screen`, () => {
      const owned = new Set(COLLECTED_EMOTE_IDS.filter((_, at) => at % 2 === 0).map(emoteCosmeticId));
      const pick = COLLECTED_EMOTE_IDS[0];
      cy.viewport(viewport.width, viewport.height);
      setSection("cosmetics");
      serveFixtures();
      cy.mount(
        <AccountCosmeticsOwned owned={owned}>
          <CollectionRoute token="token-1" />
        </AccountCosmeticsOwned>,
      );
      cy.get(ts(collectionTestid.cosmeticsTab("emotes"))).click();
      cy.get(ts(collectionTestid.emoteHand)).should("be.visible");
      for (const slot of EMOTE_SLOTS) expectTouchSized(ts(collectionTestid.emoteSlot(slot)));
      expectTouchSized(`${ts(collectionTestid.emoteHand)} .emote-hand__voice`);
      expectNoHorizontalOverflow(viewport);
      expectNoPageScroll(viewport);
      evidenceShot(`emote-picker-voice-${viewport.name}`);

      cy.get(ts(collectionTestid.emoteSlot("emoji1"))).click();
      cy.get(`${ts(collectionTestid.emoteOption(pick))} button`).click();
      cy.get(ts(collectionTestid.emoteSlot("emoji1"))).should("have.attr", "data-emote", pick);
      expectTouchSized(`${ts(collectionTestid.emoteHand)} .emote-option button`);
      expectNoHorizontalOverflow(viewport);
      expectNoPageScroll(viewport);
      cy.get(ts(collectionTestid.emoteSlot("emoji1"))).scrollIntoView();
      evidenceShot(`emote-picker-emoji-${viewport.name}`);

      // A locked one's press opens its preview, where Play shows it as a game does.
      cy.get(`${ts(collectionTestid.emoteOption(COLLECTED_EMOTE_IDS[23]))} button`).scrollIntoView();
      evidenceShot(`emote-picker-locked-${viewport.name}`);
      cy.get(`${ts(collectionTestid.emoteOption(COLLECTED_EMOTE_IDS[23]))} button`).click();
      expectTouchSized(ts(collectionTestid.emotePlay));
      cy.get(ts(collectionTestid.emotePlay)).click();
      cy.get(ts(EMOTE_BUBBLE)).should("have.attr", "data-rarity", "Mythic");
      evidenceShot(`emote-picker-preview-${viewport.name}`);
    });

    it(`R10041001 the Settings panel's tab fits a ${viewport.name}, and its preview opens over the panel`, () => {
      cy.viewport(viewport.width, viewport.height);
      cy.mount(<SettingsPanel onClose={() => undefined} initialTab="gameplay" />);
      cy.get(ts(settingsTabId("emotes"))).click();
      cy.get(ts(collectionTestid.emoteHand)).should("be.visible");
      cy.get(ts(collectionTestid.emoteSlot("emoji1"))).click();
      for (const slot of EMOTE_SLOTS) expectTouchSized(ts(collectionTestid.emoteSlot(slot)));
      expectTouchSized(`${ts(collectionTestid.emoteHand)} .emote-option button`);
      expectNoHorizontalOverflow(viewport);
      // The body scrolls down, never sideways.
      cy.get(".settings-body").should((body) => {
        const box = one(body[0]?.ownerDocument ?? document, ".settings-body");
        expect(box.scrollWidth, "the panel's own width").to.be.at.most(box.clientWidth);
      });
      evidenceShot(`emote-settings-${viewport.name}`);
      cy.get(`${ts(collectionTestid.emoteOption(COLLECTED_EMOTE_IDS[23]))} button`).scrollIntoView();
      evidenceShot(`emote-settings-collected-${viewport.name}`);

      cy.get(`${ts(collectionTestid.emoteOption(COLLECTED_EMOTE_IDS[23]))} button`).trigger("keydown", { key: "i" });
      cy.get(ts(collectionTestid.preview)).should("be.visible").and((preview) => {
        const box = preview[0]?.getBoundingClientRect();
        const middle = box === undefined ? null : preview[0]?.ownerDocument.elementFromPoint(box.left + box.width / 2, box.top + 12);
        expect(preview[0]?.contains(middle ?? null), "the preview is drawn over the panel").to.eq(true);
      });
      expectTouchSized(ts(collectionTestid.emotePlay));
      cy.get(ts(collectionTestid.emotePlay)).click();
      cy.get(ts(EMOTE_BUBBLE)).should("have.attr", "data-rarity", "Mythic");
      evidenceShot(`emote-settings-preview-${viewport.name}`);
    });
  }
});
