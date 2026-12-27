// #9625 (R9625000): a replay on an upright phone. The real `ReplayPlayer` over a dense fixture board, in a
// browser, at the three phone sizes the issue names, on the first, a middle and the last step, bare and with every
// optional part, in both languages: nothing overlaps or runs off the screen, the transport is one row under the
// board, the page does not scroll, and no End turn is drawn. jsdom lays nothing out, so it is measured here.
// Run: pnpm --dir e2e test:component --spec cypress/component/replay-phone.cy.tsx (--expose shots=1 for its pictures)

import type { ReplayStep } from "@jackioh/engine";
import type { PlayerView } from "@jackioh/shared";

import { loadCardTables } from "../../../apps/web/src/cards/chinese.ts";
import { DuosReplayBack, DuosReplayPlayer, type DuosReplaySteps } from "../../../apps/web/src/duos/DuosReplay.tsx";
import { duosTestid } from "../../../apps/web/src/duos/testids.ts";
import { testid } from "../../../apps/web/src/game/contract.ts";
import Game from "../../../apps/web/src/game/Game.tsx";
import { modifierListTestid } from "../../../apps/web/src/game/ModifierList.tsx";
import { LOCALES, resetLocaleForTests, setLocale } from "../../../apps/web/src/i18n/i18n.ts";
import chinese from "../../../apps/web/src/i18n/zh-CN.json";
import { gifTestid } from "../../../apps/web/src/replay/ShareGif.tsx";
import ReplayPlayer, { replayTestid } from "../../../apps/web/src/replay/ReplayPlayer.tsx";
import { memoryReplaySource, type ReplaySource } from "../../../apps/web/src/replay/source.ts";
import { BackLink } from "../../../apps/web/src/routes/nav.tsx";
import { __resetSettingsForTests, writeSettings } from "../../../apps/web/src/settings/index.ts";
import "../../../apps/web/src/practice/practice.css";
import { duosView, fullBoardView, pendingFor } from "../../../apps/web/src/test/fixtures.ts";
import { ShareWithFriend } from "../../../apps/web/src/together/ShareReplay.tsx";
import { evidenceShot } from "../../support/evidence.ts";
import { HIT_MIN_PX } from "../../support/hitAreas.ts";
import { must, overlaps, rectOf } from "../../support/layout.ts";
import { handRegionId, ts } from "../../support/testids.ts";

type Size = { width: number; height: number };

const PHONE: Size = { width: 390, height: 844 };
/** An iPhone, Safari with its bars showing, and the narrowest phone held upright. */
const SIZES: readonly Size[] = [PHONE, { width: 393, height: 660 }, { width: 320, height: 568 }];
const LOCALE_NAMES = ["en", "zh-CN"] as const;
/** Subpixel slack for edges the browser rounds. */
const EPSILON = 0.5;

const STEPS = 82;
const LAST = STEPS - 1;
const STEPS_PER_TURN = 6;
/** Presses of "Forward a turn" that reach the middle step. */
const MIDDLE_TURNS = 6;
const MIDDLE = MIDDLE_TURNS * STEPS_PER_TURN;
const LONG_NAME = "Bartholomew_Featherstonehaugh_the_Third";

type Variant = { name: "bare" | "full"; full: boolean };
const VARIANTS: readonly Variant[] = [
  { name: "bare", full: false },
  { name: "full", full: true },
];

/** The dense fixture board on every step; `full` gives both sides live modifiers, which `bare` empties. */
function view(index: number, full: boolean, over: Partial<PlayerView> = {}): PlayerView {
  const turn = 1 + Math.floor(index / STEPS_PER_TURN);
  const board = fullBoardView({ turn, ...(index === LAST ? { result: { winner: "p1", reason: "concede" } } : {}), ...over });
  if (full) return { ...board, randomTargets: true };
  return { ...board, you: { ...board.you, modifiers: [] }, opponent: { ...board.opponent, modifiers: [] } };
}

function source(full: boolean, over: (index: number) => Partial<PlayerView> = () => ({})): ReplaySource {
  const steps: ReplayStep[] = Array.from({ length: STEPS }, (_, index) => {
    const shown = view(index, full, over(index));
    return { step: index, turn: shown.turn, view: shown };
  });
  const memory = memoryReplaySource(steps);
  return full ? { ...memory, automated: () => ({ p1: true, p2: true }) } : memory;
}

type Mounting = { full?: boolean; start?: "first" | "last"; nested?: boolean; over?: (index: number) => Partial<PlayerView> };

function mountReplay({ full = false, start = "first", nested = false, over }: Mounting = {}): void {
  const player = (
    <ReplayPlayer
      source={source(full, over)}
      start={start}
      onLeave={() => undefined}
      {...(full ? { opponentLabel: LONG_NAME, actions: <ShareWithFriend matchId="m-1" /> } : {})}
    />
  );
  // Practice's and an Assault fight's own shell around the player (practice.tsx `Shell`, `FightShell`).
  cy.mount(nested ? <div className="app-shell app-shell--wide practice practice--game">{player}</div> : player);
  cy.get(ts(replayTestid.scrubber)).should("exist");
}

/** Mounts at the first, a middle or the last step, and waits for it. */
function mountAt(step: "first" | "middle" | "last", mounting: Mounting = {}): void {
  mountReplay({ ...mounting, start: step === "last" ? "last" : "first" });
  if (step === "middle") for (let at = 0; at < MIDDLE_TURNS; at += 1) cy.get(ts(replayTestid.forwardTurn)).click();
  const index = step === "first" ? 0 : step === "middle" ? MIDDLE : LAST;
  cy.get(ts(replayTestid.player)).should("have.attr", "data-step", String(index));
}

/** What a player presses: the board's top row, the transport, the GIF panel and the result chip's buttons. */
const CONTROLS = [
  ".control-bar button",
  ".replay-transport button",
  ".replay-transport input",
  ".replay-transport select",
  `${ts(testid.result)} button`,
].join(", ");

function shown(element: Element): boolean {
  const box = rectOf(element);
  return box.width > 0 && box.height > 0 && element.closest("[hidden]") === null && getComputedStyle(element).visibility !== "hidden";
}

function controlsOf(root: ParentNode): HTMLElement[] {
  return [...root.querySelectorAll<HTMLElement>(CONTROLS)].filter(shown);
}

function nameOf(element: Element): string {
  return element.getAttribute("data-testid") ?? element.getAttribute("aria-label") ?? element.textContent ?? element.tagName;
}

/** No two controls overlap, each is inside the screen and at least 44 px both ways. */
function expectWholeControls(root: ParentNode, size: Size): void {
  const controls = controlsOf(root);
  expect(controls.length, "controls").to.be.at.least(5);
  for (const [at, control] of controls.entries()) {
    const box = rectOf(control);
    const what = nameOf(control);
    expect(box.width, `${what}'s width`).to.be.at.least(HIT_MIN_PX - EPSILON);
    expect(box.height, `${what}'s height`).to.be.at.least(HIT_MIN_PX - EPSILON);
    expect(box.left, `${what}'s left edge`).to.be.at.least(-EPSILON);
    expect(box.top, `${what}'s top edge`).to.be.at.least(-EPSILON);
    expect(box.right, `${what}'s right edge`).to.be.at.most(size.width + EPSILON);
    expect(box.bottom, `${what}'s foot`).to.be.at.most(size.height + EPSILON);
    for (const other of controls.slice(at + 1)) {
      expect(overlaps(box, rectOf(other)), `${what} overlaps ${nameOf(other)}`).to.equal(false);
    }
  }
}

function one(doc: Document, selector: string): HTMLElement {
  return must(doc.querySelector<HTMLElement>(selector), selector);
}

/** One row of transport buttons under the board, a whole title, scrubber and readout. */
function expectTransport(doc: Document, size: Size): void {
  const buttons = [...doc.querySelectorAll<HTMLElement>(".replay-buttons > button")].filter(shown);
  // Under 344 px of row, "To the start" and "To the end" are left out: the scrubber reaches both.
  expect(buttons.length, "transport buttons").to.equal(size.width < 360 ? 5 : 7);
  const tops = buttons.map((button) => Math.round(rectOf(button).top + rectOf(button).height / 2));
  expect(Math.max(...tops) - Math.min(...tops), "one row: the buttons' middles").to.be.at.most(1);
  const play = buttons.findIndex((button) => button.getAttribute("data-testid") === replayTestid.play);
  expect(play, "Play in the middle").to.equal((buttons.length - 1) / 2);

  const board = rectOf(one(doc, ts(testid.board)));
  expect(rectOf(one(doc, ".replay-transport")).top, "the transport is under the board").to.be.at.least(board.bottom - EPSILON);

  const readout = one(doc, ts(replayTestid.readout));
  const scrubber = rectOf(one(doc, ts(replayTestid.scrubber)));
  expect(rectOf(readout).right, "readout's right edge").to.be.at.most(size.width + EPSILON);
  expect(rectOf(readout).left, "readout's left edge").to.be.at.least(-EPSILON);
  expect(overlaps(rectOf(readout), scrubber), "readout overlaps the scrubber").to.equal(false);
  expect(scrubber.width, "the scrubber's width").to.be.at.least(size.width / 3);

  const title = one(doc, ".board-rail .page-title");
  expect(title.scrollWidth, "the title is whole").to.be.at.most(title.clientWidth);
  expect(rectOf(title).right, "the title's right edge").to.be.at.most(rectOf(one(doc, ts("log-toggle"))).left + EPSILON);
}

/** The page neither scrolls nor overflows, and the board, both heroes and your hand are on the screen. */
function expectOnScreen(doc: Document, size: Size): void {
  expect(doc.documentElement.scrollWidth, "the page's width").to.be.at.most(size.width);
  expect(doc.documentElement.scrollHeight, "the page's height").to.be.at.most(size.height);
  const parts = [ts(testid.board), ".hero-opponent", ".hero-you", ts(handRegionId("you"))];
  for (const selector of parts) {
    const box = rectOf(one(doc, selector));
    expect(box.height, `${selector}'s height`).to.be.greaterThan(0);
    expect(box.top, `${selector}'s top`).to.be.at.least(-EPSILON);
    expect(box.left, `${selector}'s left`).to.be.at.least(-EPSILON);
    expect(box.right, `${selector}'s right`).to.be.at.most(size.width + EPSILON);
    expect(box.bottom, `${selector}'s foot`).to.be.at.most(size.height + EPSILON);
  }
  // The hand's cards are whole, over no transport.
  const transportTop = rectOf(one(doc, ".replay-transport")).top;
  for (const card of doc.querySelectorAll(`${ts(handRegionId("you"))} .card`)) {
    expect(rectOf(card).bottom, "a hand card ends above the transport").to.be.at.most(transportTop + EPSILON);
  }
}

beforeEach(() => {
  writeSettings({ reduceMotion: true });
  // This server serves a `.json` import as a JavaScript module, which Chrome refuses under the loader's
  // `type: "json"`: hand the switch the same dictionary and card tables by a plain import.
  cy.stub(LOCALES["zh-CN"], "load").callsFake(async () => {
    await loadCardTables();
    return chinese;
  });
});

afterEach(() => {
  __resetSettingsForTests();
  cy.then(() => {
    resetLocaleForTests();
    window.localStorage.clear();
  });
});

describe("#9625 a replay on an upright phone", () => {
  for (const size of SIZES) {
    const at = `${String(size.width)}x${String(size.height)}`;
    for (const variant of VARIANTS) {
      for (const locale of LOCALE_NAMES) {
        it(`R9625000 controls are whole, in one transport row, on a locked page at ${at}, ${variant.name}, ${locale}`, () => {
          cy.viewport(size.width, size.height);
          cy.then(() => setLocale(locale)).should("eq", locale);
          for (const step of ["first", "middle", "last"] as const) {
            mountAt(step, { full: variant.full });
            cy.document().should((doc) => {
              expectWholeControls(doc, size);
              expectTransport(doc, size);
              expectOnScreen(doc, size);
              expect(doc.querySelector(ts(testid.endTurn)), "no End turn").to.equal(null);
              expect(doc.querySelector(ts(testid.result)) !== null, "the result chip on the last step alone").to.equal(step === "last");
            });
            evidenceShot(`after-${at}-${variant.name}-${locale}-${step}`, { capture: "viewport", overwrite: true });
          }
        });
      }
    }

    it(`R9625000 practice's outer shell takes no room from the player at ${at}`, () => {
      cy.viewport(size.width, size.height);
      mountAt("middle", { full: true, nested: true });
      cy.document().should((doc) => {
        expectWholeControls(doc, size);
        expectTransport(doc, size);
        expectOnScreen(doc, size);
      });
    });

    it(`R9625000 ⋯'s rows are 44px, on screen, and stay open over the ones that open in place at ${at}`, () => {
      cy.viewport(size.width, size.height);
      mountAt("middle", { full: true });
      cy.get(ts(testid.matchMenu)).click();
      cy.get(ts(testid.matchMenuPanel)).should(($menu) => {
        const menu = must($menu[0], "menu");
        const box = rectOf(menu);
        expect(box.top, "the menu's top").to.be.at.least(0);
        expect(box.bottom, "the menu's foot").to.be.at.most(size.height + EPSILON);
        expect(box.left, "the menu's left").to.be.at.least(0);
        expect(box.right, "the menu's right").to.be.at.most(size.width + EPSILON);
        for (const row of [...menu.querySelectorAll<HTMLElement>("button")].filter(shown)) {
          expect(rectOf(row).height, `${nameOf(row)}'s height`).to.be.at.least(HIT_MIN_PX - EPSILON);
        }
      });
      evidenceShot(`after-${at}-menu`, { capture: "viewport", overwrite: true });
      cy.get(ts(modifierListTestid.chip)).click();
      cy.get(ts(modifierListTestid.panel)).should("be.visible");
      cy.get(ts(testid.matchMenuPanel)).should("be.visible");
    });
  }

  it("R9625000 cards are no smaller than a live match's at 390x844", () => {
    cy.viewport(PHONE.width, PHONE.height);
    const heights = (doc: Document): { field: number; hand: number } => ({
      field: Math.min(...[...doc.querySelectorAll<HTMLElement>(`${ts(testid.board)} .field .card`)].map((card) => card.offsetHeight)),
      hand: one(doc, `${ts(handRegionId("you"))} .card`).offsetHeight,
    });
    // A live match on a phone: Back and its rank line in the top strip (routes/match.tsx).
    cy.mount(
      <div className="app-shell app-shell--wide">
        <Game
          view={view(MIDDLE, false)}
          legal={[]}
          onAction={() => undefined}
          phoneRailTop
          boardRail={
            <>
              <BackLink onPress={() => undefined} showSettings={false} />
              <p className="match-ranks">Ranked</p>
            </>
          }
        />
      </div>,
    );
    const live: { value?: { field: number; hand: number } } = {};
    cy.get(`${ts(testid.board)} .field .card`).should("have.length", 20);
    cy.document().then((doc) => {
      live.value = heights(doc);
    });
    for (const nested of [false, true]) {
      mountAt("middle", { nested });
      cy.document().then((doc) => {
        cy.task("layout:report", { nested, live: live.value, replay: heights(doc) }, { log: false });
      });
      cy.document().should((doc) => {
        const before = must(live.value, "the live match");
        const replay = heights(doc);
        expect(replay.field, "a field card").to.be.at.least(before.field);
        expect(replay.hand, "a hand card").to.be.at.least(before.hand);
      });
    }
  });

  for (const size of SIZES) {
    const at = `${String(size.width)}x${String(size.height)}`;

    it(`R9625000 the GIF panel leaves the board and transport in place, fits and closes at ${at}`, () => {
      cy.viewport(size.width, size.height);
      mountAt("middle", { full: true });
      const before: { board?: DOMRect; transport?: DOMRect } = {};
      cy.document().then((doc) => {
        before.board = rectOf(one(doc, ts(testid.board)));
        before.transport = rectOf(one(doc, ".replay-transport .replay-controls"));
      });
      cy.get(ts(testid.matchMenu)).click();
      cy.get(ts(gifTestid.toggle)).click();
      cy.get(ts(gifTestid.panel)).should("be.visible");
      cy.get(ts(testid.matchMenuPanel)).should("not.be.visible");
      cy.document().should((doc) => {
        const panel = rectOf(one(doc, ts(gifTestid.panel)));
        expect(panel.top, "the panel's top").to.be.at.least(0);
        expect(panel.left, "the panel's left").to.be.at.least(0);
        expect(panel.right, "the panel's right").to.be.at.most(size.width + EPSILON);
        const transport = rectOf(one(doc, ".replay-transport .replay-controls"));
        expect(panel.bottom, "the panel stops above the transport").to.be.at.most(transport.top + EPSILON);
        expect(rectOf(one(doc, ts(testid.board))).toJSON(), "the board did not move").to.deep.equal(must(before.board, "board").toJSON());
        expect(transport.toJSON(), "the transport did not move").to.deep.equal(must(before.transport, "transport").toJSON());
        for (const control of one(doc, ts(gifTestid.panel)).querySelectorAll<HTMLElement>("button, select")) {
          expect(rectOf(control).height, `${nameOf(control)}'s height`).to.be.at.least(HIT_MIN_PX - EPSILON);
          expect(rectOf(control).width, `${nameOf(control)}'s width`).to.be.at.least(HIT_MIN_PX - EPSILON);
        }
      });
      // Stepping still works while it is open.
      cy.get(ts(replayTestid.forwardStep)).click();
      cy.get(ts(replayTestid.player)).should("have.attr", "data-step", String(MIDDLE + 1));
      evidenceShot(`after-${at}-gif`, { capture: "viewport", overwrite: true });
      cy.get(ts(gifTestid.close)).click();
      cy.get(ts(gifTestid.panel)).should("not.exist");
    });

    it(`R9625000 the folded prompt and the open log cover no control at ${at}`, () => {
      cy.viewport(size.width, size.height);
      const pending = pendingFor("discover", [
        { key: "a", label: "A", defId: "core-002" },
        { key: "b", label: "B", defId: "core-019" },
      ]);
      mountAt("first", { full: true, over: () => ({ pending }) });
      cy.get(ts("prompt-modal")).should("have.attr", "data-read-only");
      const clear = (selector: string): void => {
        cy.document().should((doc) => {
          const cover = rectOf(one(doc, selector));
          for (const control of controlsOf(doc).filter((found) => found.closest(".control-bar, .replay-transport") !== null)) {
            expect(overlaps(cover, rectOf(control)), `${selector} covers ${nameOf(control)}`).to.equal(false);
          }
        });
      };
      clear(ts("prompt-modal"));
      cy.get(ts("log-toggle")).click({ force: true });
      cy.get(".log").should("be.visible");
      clear(".log");
    });

    it(`R9625000 stepping, a turn jump and a scrub do not move the controls at ${at}`, () => {
      cy.viewport(size.width, size.height);
      mountAt("first");
      const boxesNow = (doc: Document): unknown =>
        controlsOf(doc)
          .filter((found) => found.closest(".control-bar, .replay-transport") !== null)
          .map((found) => [nameOf(found), rectOf(found).toJSON()]);
      const before: { value?: unknown } = {};
      cy.document().then((doc) => {
        before.value = boxesNow(doc);
      });
      const unmoved = (step: number): void => {
        cy.get(ts(replayTestid.player)).should("have.attr", "data-step", String(step));
        cy.document().should((doc) => {
          expect(boxesNow(doc)).to.deep.equal(before.value);
        });
      };
      cy.get(ts(replayTestid.forwardStep)).click();
      unmoved(1);
      cy.get(ts(replayTestid.forwardTurn)).click();
      unmoved(STEPS_PER_TURN);
      // The board was mounted afresh by the jump, and the pressed control keeps the focus.
      cy.focused().should("have.attr", "data-testid", replayTestid.forwardTurn);
      cy.get(ts(replayTestid.scrubber)).then(($scrubber) => {
        // React reads a range's value through its own setter.
        const input = must($scrubber[0], "scrubber") as HTMLInputElement;
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(input, String(MIDDLE));
        input.dispatchEvent(new Event("input", { bubbles: true }));
      });
      unmoved(MIDDLE);
    });

    it(`R9625000 the co-op toolbar is one row of 44px controls at ${at}`, () => {
      cy.viewport(size.width, size.height);
      const steps = Array.from({ length: STEPS }, (_, index) => duosView(1 + Math.floor(index / STEPS_PER_TURN))) as unknown as DuosReplaySteps;
      for (const locale of LOCALE_NAMES) {
        cy.then(() => setLocale(locale)).should("eq", locale);
        cy.mount(
          <DuosReplayPlayer
            steps={steps}
            back={<DuosReplayBack onLeave={() => undefined} />}
            actions={
              <button type="button" data-testid={duosTestid.replayDownload}>
                Download JSON
              </button>
            }
          />,
        );
        cy.get(ts(replayTestid.controls)).should(($toolbar) => {
          const toolbar = must($toolbar[0], "toolbar");
          const controls = [...toolbar.querySelectorAll<HTMLElement>("button, input")].filter(shown);
          for (const [at, control] of controls.entries()) {
            const box = rectOf(control);
            expect(box.width, `${nameOf(control)}'s width`).to.be.at.least(HIT_MIN_PX - EPSILON);
            expect(box.height, `${nameOf(control)}'s height`).to.be.at.least(HIT_MIN_PX - EPSILON);
            expect(box.left, `${nameOf(control)}'s left`).to.be.at.least(-EPSILON);
            expect(box.right, `${nameOf(control)}'s right`).to.be.at.most(size.width + EPSILON);
            for (const other of controls.slice(at + 1)) {
              expect(overlaps(box, rectOf(other)), `${nameOf(control)} overlaps ${nameOf(other)}`).to.equal(false);
            }
          }
          const buttons = [...toolbar.querySelectorAll<HTMLElement>(".replay-buttons > button")].filter(shown);
          expect(buttons.length, "transport buttons").to.equal(size.width < 360 ? 5 : 7);
          const middles = buttons.map((button) => Math.round(rectOf(button).top + rectOf(button).height / 2));
          expect(Math.max(...middles) - Math.min(...middles), "one row").to.be.at.most(1);
        });
        evidenceShot(`after-${at}-duos-${locale}`, { capture: "viewport", overwrite: true });
      }
    });
  }
});
