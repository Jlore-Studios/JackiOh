// #10134: a tap on a greyed Confirm draws the count words in a row of their own over the prompt's buttons.
// Beside the buttons the line was squeezed to a letter a line in a phone's 186 px side dock, and stretched
// Confirm and Cancel to its height. jsdom lays nothing out (Prompt.test.tsx and PromptBare.test.tsx pin the
// words and when they clear), so this measures the line and the buttons in a browser, in each shape the bar takes.

import { CATALOG } from "@jackioh/cards";
import type { ActionBody, PlayerView } from "@jackioh/shared";

import type { Interaction } from "../../../apps/web/src/game/actions.ts";
import { CatalogContext, lookupFromDefs } from "../../../apps/web/src/game/catalog.ts";
import Prompt from "../../../apps/web/src/game/Prompt.tsx";
import { baseView, card, emptySide, pendingFor, unit } from "../../../apps/web/src/test/fixtures.ts";
import { evidenceShot } from "../../support/evidence.ts";
import { must, rectOf } from "../../support/layout.ts";
import { ts } from "../../support/testids.ts";

const lookup = lookupFromDefs(CATALOG);
const WORDS = "Choose 2: 0 chosen";
/** Subpixel slack for edges the browser rounds. */
const SLACK_PX = 1;

const LINE = ts("prompt-count-tap");
const BUTTONS = ".prompt-actions button";

const HAND = [
  card({ instanceId: "h1", defId: "core-002" }),
  card({ instanceId: "h2", defId: "core-019" }),
  card({ instanceId: "h3", defId: "core-004" }),
];

/** A play that costs two Tributes: a list in a dock, a sheet, or the slim bar of a phone with drag to play on. */
const TRIBUTES: readonly ActionBody[] = [
  { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 }, tributes: ["u1", "u2"] },
  { type: "play", instanceId: "h1", zone: { row: "units", lane: 1 }, tributes: ["u1", "e1"] },
];

function tributeView(): PlayerView {
  return baseView({
    you: emptySide("p1", { hand: HAND, units: [unit("p1", { instanceId: "u1" }), unit("p1", { instanceId: "u2" }), null, null, null] }),
    opponent: emptySide("p2", { units: [unit("p2", { instanceId: "e1" }), null, null, null, null] }),
  });
}

/** Two cards of your hand (Radiant Pattern Recognition): bare cards, with no count line at all. */
function bareView(): PlayerView {
  const options = HAND.map((held) => ({ key: `instance:${held.instanceId}`, label: held.instanceId, instanceId: held.instanceId }));
  return baseView({ you: emptySide("p1", { hand: HAND }), pending: pendingFor("pick", options, { min: 2, max: 2 }) });
}

/** Two zones, picked on the board: the pill. */
function zonesView(): PlayerView {
  const options = [1, 2, 3].map((lane) => ({
    key: `zone:p1:units:${String(lane)}`,
    label: `Lane ${String(lane)}`,
    player: "p1" as const,
    row: "units" as const,
    lane,
  }));
  return baseView({ you: emptySide("p1", { hand: HAND }), pending: pendingFor("cell", options, { min: 2, max: 2 }) });
}

type Shape = { readonly view: () => PlayerView; readonly play: boolean; readonly mark: string };

const TRIBUTE: Shape = { view: tributeView, play: true, mark: '[data-prompt-kind="tribute"]' };
const BARE: Shape = { view: bareView, play: false, mark: "[data-bare]" };
const PILL: Shape = { view: zonesView, play: false, mark: "[data-board-pick]" };

const CASES: readonly { label: string; shape: Shape; width: number; height: number; drag: "on" | "off" }[] = [
  { label: "the side dock of a phone on its side", shape: TRIBUTE, width: 844, height: 393, drag: "on" },
  { label: "the side dock of a short phone on its side", shape: TRIBUTE, width: 667, height: 375, drag: "on" },
  { label: "a desktop's dock", shape: TRIBUTE, width: 1280, height: 713, drag: "on" },
  { label: "a tablet's dock", shape: TRIBUTE, width: 768, height: 1024, drag: "on" },
  { label: "a phone's slim bar", shape: TRIBUTE, width: 390, height: 844, drag: "on" },
  { label: "a phone's sheet", shape: TRIBUTE, width: 390, height: 844, drag: "off" },
  { label: "bare cards on a phone", shape: BARE, width: 390, height: 844, drag: "on" },
  { label: "bare cards on a phone on its side", shape: BARE, width: 844, height: 393, drag: "on" },
  { label: "bare cards on a desktop", shape: BARE, width: 1280, height: 713, drag: "on" },
  { label: "a board pick's pill on a phone", shape: PILL, width: 390, height: 844, drag: "on" },
  { label: "a board pick's pill on a phone on its side", shape: PILL, width: 844, height: 393, drag: "on" },
];

function mountPrompt(shape: Shape, drag: "on" | "off", onAction: (action: ActionBody) => void): void {
  const interaction: Interaction = { stage: "playing", instanceId: "h1", candidates: [...TRIBUTES], picked: {} };
  cy.mount(
    <CatalogContext.Provider value={lookup}>
      <div className="app-shell app-shell--wide">
        <div className="game" data-drag={drag}>
          <Prompt view={shape.view()} onAction={onAction} {...(shape.play ? { interaction, legal: TRIBUTES, onCancel: () => undefined } : {})} />
        </div>
      </div>
    </CatalogContext.Provider>,
  );
}

function buttonSizes(doc: Document): { width: number; height: number }[] {
  return [...doc.querySelectorAll(BUTTONS)].map((button) => {
    const box = rectOf(button);
    return { width: box.width, height: box.height };
  });
}

describe("#10134 a greyed Confirm's count words are read whole and stretch no button", () => {
  for (const { label, shape, width, height, drag } of CASES) {
    it(`#10134 in ${label} at ${String(width)}x${String(height)}, drag to play ${drag}`, () => {
      cy.viewport(width, height);
      const onAction = cy.stub();
      mountPrompt(shape, drag, onAction);
      cy.get(`${ts("prompt-modal")}${shape.mark}`).should("be.visible");
      const before: { sizes?: { width: number; height: number }[] } = {};
      cy.document().then((doc) => {
        before.sizes = buttonSizes(doc);
      });
      cy.get(ts("prompt-submit")).click();
      cy.get(LINE).should("have.attr", "role", "status").and("have.text", WORDS);
      cy.document().should((doc) => {
        const line = must(doc.querySelector(LINE), "the count words");
        const own = rectOf(line);
        const range = doc.createRange();
        range.selectNodeContents(line);
        // One box a line of text: the whole sentence on one row, or two in the pill, whose bar is one button wide.
        const rows = new Set([...range.getClientRects()].map((box) => Math.round(box.top))).size;
        expect(rows, "rows of words").to.be.at.most(shape === PILL ? 2 : 1);

        const modal = must(doc.querySelector(ts("prompt-modal")), "the prompt");
        const panel = rectOf(modal);
        // The words' top right corner is clear of the panel's rounded one, which clips what it cuts.
        const words = range.getBoundingClientRect();
        const radius = Math.min(parseFloat(getComputedStyle(modal).borderTopRightRadius), panel.height / 2);
        const past = Math.max(words.right - (panel.right - radius), 0);
        const over = Math.max(panel.top + radius - words.top, 0);
        expect(Math.hypot(past, over), "the words' corner from the rounded corner's center").to.be.at.most(radius);

        expect(own.top, "the line's top").to.be.at.least(Math.max(panel.top, 0) - SLACK_PX);
        expect(own.bottom, "the line's foot").to.be.at.most(Math.min(panel.bottom, height) + SLACK_PX);
        expect(own.left, "the line's left").to.be.at.least(Math.max(panel.left, 0) - SLACK_PX);
        expect(own.right, "the line's right").to.be.at.most(Math.min(panel.right, width) + SLACK_PX);

        const was = must(before.sizes, "the buttons before the tap");
        const now = buttonSizes(doc);
        expect(now.length, "buttons").to.equal(was.length);
        for (const [index, size] of now.entries()) {
          const old = must(was[index], `button ${String(index)} before the tap`);
          expect(size.width, `button ${String(index)} width`).to.be.closeTo(old.width, SLACK_PX);
          expect(size.height, `button ${String(index)} height`).to.be.closeTo(old.height, SLACK_PX);
        }
        for (const button of doc.querySelectorAll(BUTTONS)) {
          expect(rectOf(button).top, "a button under the line").to.be.at.least(own.bottom - SLACK_PX);
        }
      });
      cy.then(() => {
        expect(onAction.callCount, "actions sent").to.equal(0);
      });
      evidenceShot(`tap-${label.replaceAll(/[^a-z]+/g, "-")}`, { capture: "viewport" });
    });
  }
});
