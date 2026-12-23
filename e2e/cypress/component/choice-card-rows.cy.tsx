// R7962000: up to six options are drawn as cards (DISCOVER_OPTION_LIMIT), and a picker of five or six cards stands
// three to a row. On a phone (360x780, 390x844) five or six choice cards stand three to a row on a taller face, every
// card's box inside the sheet with nothing scrolling, and no card's words clipped: #87 Pocket Chaos's five Choose one
// options in its own words, and six rewards carrying those words and the longest way to play a card (R783004), the
// play-time picker the limit now always draws as cards. Four choice cards stay two by two. At 1280x720
// six choice cards and a six-card Discover of real cards stand three to a row inside the field, clear of the sidebar.
// The mount is mobile-ux.cy.tsx's, with the real catalog, so a choice card reads its words off the asking card.

import { CATALOG } from "@jackioh/cards";
import type { PendingOption, PlayerView } from "@jackioh/shared";

import { CatalogContext, lookupFromDefs } from "../../../apps/web/src/game/catalog.ts";
import { DISCOVER_OPTION_LIMIT } from "../../../apps/web/src/game/contract.ts";
import Game from "../../../apps/web/src/game/Game.tsx";
import { MODE_TEXT } from "../../../apps/web/src/game/modeText.ts";
import { baseView, card, emptySide, pendingFor } from "../../../apps/web/src/test/fixtures.ts";
import { ts } from "../../support/testids.ts";
import { must, rectOf } from "../../support/layout.ts";

/** Subpixel slack for edges the browser rounds. */
const EPSILON = 0.5;

const PHONES = [
  { width: 360, height: 780 },
  { width: 390, height: 844 },
] as const;

const PROMPT = '[data-testid="prompt-modal"]';
const OPTION = '[data-testid^="prompt-option-"]';
const POCKET_CHAOS = "core-087";

/** #87's Choose one options and their words, as the client draws them (modeText.ts). */
const CHAOS = Object.entries(must(MODE_TEXT[POCKET_CHAOS], "Pocket Chaos's words"));

function mount(view: PlayerView): void {
  cy.mount(
    <CatalogContext.Provider value={lookupFromDefs(CATALOG)}>
      <div className="app-shell app-shell--wide">
        <Game view={view} legal={[]} onAction={() => undefined} />
      </div>
    </CatalogContext.Provider>,
  );
}

/** An engine Choose one Pocket Chaos asks, of its first `count` options. */
function chaosView(count: number): PlayerView {
  const options: PendingOption[] = CHAOS.slice(0, count).map(([key, text]) => ({ key: `mode:${key}`, label: text.label }));
  return baseView({
    you: emptySide("p1", { hand: [card({ instanceId: "h0", defId: "core-002" })] }),
    opponent: emptySide("p2", { hand: { count: 3 } }),
    pending: pendingFor("mode", options, { prompt: "Choose one", sourceDefId: POCKET_CHAOS, sourceRadiant: false }),
  });
}

/** A quest's six rewards (R404), each a choice card whose words are one of #87's or a way to play a card. */
function rewardsView(): PlayerView {
  const words = [...CHAOS.map(([, text]) => must(text.detail, "Pocket Chaos's words")), "Set face-down: reveal at the start of your next turn"];
  expect(words).to.have.length(DISCOVER_OPTION_LIMIT);
  return baseView({
    you: emptySide("p1", { hand: [card({ instanceId: "h0", defId: "core-002" })] }),
    opponent: emptySide("p2", { hand: { count: 3 } }),
    pending: pendingFor(
      "reward",
      words.map((label, at) => ({ key: `mode:r${String(at)}`, label })),
      { prompt: "Quest complete!" },
    ),
  });
}

/** A six-card Discover of real cards. */
function discoverView(): PlayerView {
  const ids = ["core-043", "core-055", "core-066", "core-002", "core-019", "core-004"];
  expect(ids).to.have.length(DISCOVER_OPTION_LIMIT);
  return baseView({
    you: emptySide("p1", { hand: [card({ instanceId: "h0", defId: "core-002" })] }),
    opponent: emptySide("p2", { hand: { count: 3 } }),
    pending: pendingFor(
      "discover",
      ids.map((defId) => ({ key: `mode:${defId}`, label: defId, defId })),
    ),
  });
}

/** How many options stand in each row, top to bottom. */
function rows(doc: Document): number[] {
  const tops: number[] = [];
  const counts: number[] = [];
  for (const option of doc.querySelectorAll<HTMLElement>(`${PROMPT} ${OPTION}`)) {
    const top = Math.round(rectOf(option).top);
    const at = tops.findIndex((seen) => Math.abs(seen - top) <= 1);
    if (at < 0) {
      tops.push(top);
      counts.push(1);
    } else counts[at] = (counts[at] ?? 0) + 1;
  }
  return tops.map((top, at) => ({ top, count: counts[at] ?? 0 })).sort((a, b) => a.top - b.top).map((row) => row.count);
}

/** Every way the open sheet's cards fail at this phone size, as readable lines. */
function sheetProblems(doc: Document, width: number, height: number, label: string): string[] {
  const modal = doc.querySelector<HTMLElement>(PROMPT);
  if (modal === null) return [`${label}: no prompt-modal`];
  const problems: string[] = [];
  const sheet = rectOf(modal);
  if (sheet.top < -EPSILON) problems.push(`${label}: the sheet's top is above the screen (${String(sheet.top)})`);
  if (modal.scrollHeight > modal.clientHeight + 1) problems.push(`${label}: the sheet scrolls (${String(modal.scrollHeight)} > ${String(modal.clientHeight)})`);
  if (doc.documentElement.scrollWidth > width + 1) problems.push(`${label}: the page scrolls sideways`);
  for (const option of modal.querySelectorAll<HTMLElement>(OPTION)) {
    const name = option.getAttribute("data-testid") ?? "an option";
    const box = rectOf(option);
    if (box.left < sheet.left - EPSILON || box.right > sheet.right + EPSILON || box.top < sheet.top - EPSILON || box.bottom > Math.min(sheet.bottom, height) + EPSILON) {
      problems.push(`${label}: ${name} (${box.left.toFixed(1)}..${box.right.toFixed(1)}, ${box.top.toFixed(1)}..${box.bottom.toFixed(1)}) is not inside the sheet`);
    }
    const text = option.querySelector<HTMLElement>(".choice-card-text");
    if (text !== null && text.scrollHeight > text.clientHeight + 1) {
      problems.push(`${label}: ${name}'s words are clipped (${String(text.scrollHeight)} > ${String(text.clientHeight)})`);
    }
  }
  return problems;
}

describe("R7962000 five or six choice cards stand three to a row on a phone", () => {
  for (const phone of PHONES) {
    const size = `${String(phone.width)}x${String(phone.height)}`;

    it(`R7962000 six choice cards stand three to a row inside the sheet at ${size}, no text clipped`, () => {
      cy.viewport(phone.width, phone.height);
      const cases: { label: string; open: () => void; rows: number[] }[] = [
        { label: `#87's five at ${size}`, open: () => mount(chaosView(5)), rows: [3, 2] },
        { label: `six rewards at ${size}`, open: () => mount(rewardsView()), rows: [3, 3] },
      ];
      for (const entry of cases) {
        entry.open();
        cy.get(`${PROMPT} ${ts("prompt-cards")}`).should("have.attr", "data-per-row", "3");
        cy.get(`${PROMPT} ${OPTION} .choice-card`).should("have.length", entry.rows.reduce((sum, n) => sum + n, 0));
        cy.document().should((doc) => {
          expect(rows(doc), `${entry.label}: cards per row`).to.deep.equal(entry.rows);
          expect(sheetProblems(doc, phone.width, phone.height, entry.label)).to.deep.equal([]);
        });
      }
    });
  }

  it("R7962000 four choice cards stay two by two", () => {
    for (const phone of PHONES) {
      cy.viewport(phone.width, phone.height);
      mount(chaosView(4));
      cy.get(`${PROMPT} ${ts("prompt-cards")}`).should("not.have.attr", "data-per-row");
      cy.get(`${PROMPT} ${OPTION} .choice-card`).should("have.length", 4);
      cy.document().should((doc) => {
        expect(rows(doc), `four at ${String(phone.width)}x${String(phone.height)}`).to.deep.equal([2, 2]);
      });
    }
  });
});

describe("R7962000 five or six cards stand three to a row inside the field on a desktop", () => {
  it("R7962000 six choice cards and six Discover cards stay within the field at 1280x720", () => {
    cy.viewport(1280, 720);
    for (const [label, view] of [
      ["six choice cards", rewardsView],
      ["a six-card Discover", discoverView],
    ] as const) {
      mount(view());
      cy.get(`${PROMPT} ${OPTION}`).should("have.length", DISCOVER_OPTION_LIMIT);
      cy.document().should((doc) => {
        const field = rectOf(must(doc.querySelector('[data-testid="board"] .field'), "the field"));
        expect(rows(doc), `${label}: cards per row`).to.deep.equal([3, 3]);
        for (const option of doc.querySelectorAll<HTMLElement>(`${PROMPT} ${OPTION}`)) {
          const box = rectOf(option);
          const name = `${label}: ${option.getAttribute("data-testid") ?? "an option"}`;
          expect(box.left, `${name} starts inside the field`).to.be.at.least(field.left - EPSILON);
          expect(box.right, `${name} ends inside the field`).to.be.at.most(field.right + EPSILON);
        }
      });
    }
  });
});
