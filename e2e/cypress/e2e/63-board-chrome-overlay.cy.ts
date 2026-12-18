// Spec 63 — in-game chrome takes no board space (issue #7906, after #3868's notices, spec 56).
// The result chip, the opponent's revealed hand (R434), a card mid-resolution, "AI is thinking…", the board's status
// line, the route's board rail and a hero's aside each come and go, and the board never resizes for them: the field,
// both seats, both hands and End turn stay put to within a pixel, at every size the board is laid out for.
//
// The result chip and the revealed hand are real: a concede, then the panel folded to the chip. The rest are added
// with their real markup and classes in their real place and removed again (the routes that draw them are not the
// hotseat's), as the audit that opened the issue measured them.

import { seedFor } from "../../support/config.ts";
import { BOX_KEYS, expectBoxesUnchanged, measureBoxes, overlaps, toRect, type BoardBoxes, type Rect } from "../../support/boardBoxes.ts";
import { ts } from "../../support/testids.ts";
import { TUTORIAL_BOOT_TIMEOUT, lessonUrl, visitTutorial } from "../../support/tutorial.ts";
import type { PlayerId } from "../../support/types.ts";
import { testid as gameTestid } from "../../../apps/web/src/game/contract.ts";
import { tutorialTestid } from "../../../apps/web/src/tutorial/testids.ts";

const SEED = seedFor("32-tribute-18");

const VIEWPORTS = [
  { label: "desktop", width: 1280, height: 720 },
  { label: "tablet-portrait", width: 768, height: 1024 },
  { label: "phone-portrait", width: 390, height: 844 },
  { label: "phone-landscape", width: 844, height: 390 },
] as const;

type Viewport = (typeof VIEWPORTS)[number];

function ensureSeat(player: PlayerId): void {
  cy.jackioh().then((handle) => {
    if (handle.seat !== player) cy.handOver();
  });
}

function seedBoard(): void {
  cy.seedGame({ seed: SEED, a: "32-tribute-a", b: "30-quiet-b" });
  ensureSeat("p1");
  cy.settled();
}

/** A line wide enough to wrap in any column the board has, the longest note a rail or a status line carries. */
const LONG_NOTE = "Watching: 12 · This game started on an older catalog, so some cards read differently here than in the lobby";

type Chrome = {
  name: string;
  /** Before the baseline is measured: what the board has already (a route's rail, one row of it). */
  prepare?: (doc: Document, viewport: Viewport) => void;
  /** The layouts it is checked on, where not all four: the rail's one row (board.css) holds on the two upright ones item 9 measured. */
  layouts?: (viewport: Viewport) => boolean;
  /** Draw the element, with the real markup and classes it has in its real place. */
  show: (doc: Document) => void;
  /** Take it away again. */
  hide: (doc: Document) => void;
  /** The selector of what `show` drew, for the visibility checks. */
  selector: string;
  /** An element that moved into an overlay: visible, inside the viewport, over the field, clear of End turn and your hand. */
  overlay: boolean | ((viewport: Viewport) => boolean);
  /**
   * False where the row belongs to a practice game, whose tablet budget keeps it (practice.css `practiceTablet`): this
   * hotseat board has no such budget, so the kept row can run the content a few pixels past the board here. A phone
   * held upright has no row for it: it floats there, over the opponent's hand and clear of both hero plates, and the board's content is the
   * same with it or without.
   */
  budgeted?: boolean | ((viewport: Viewport) => boolean);
  /** A line that lies over no hero plate, an attack target that shows its health (the cards beside a plate do, by design). */
  offHeroes?: boolean;
  /** Blind to the pointer: a click on what is under it reaches that (a card under the resolving card). */
  passThrough?: boolean;
  /** A control of the element that takes clicks: the point at its center hits it, not something laid over it. */
  clickable?: string;
};

function el(doc: Document, html: string): HTMLElement {
  const holder = doc.createElement("div");
  holder.innerHTML = html.trim();
  return holder.firstElementChild as HTMLElement;
}

/** Item 3: a card mid-resolution, a hand card's markup in the seat's `.resolving`. */
function resolvingChrome(side: "you" | "opponent"): Chrome {
  const selector = `[data-testid="resolving-${side}"]`;
  return {
    name: `a card mid-resolution (${side})`,
    selector,
    overlay: true,
    passThrough: true,
    show(doc) {
      const source = doc.querySelector<HTMLElement>(".hand-you .card");
      if (source === null) throw new Error("no hand card to copy");
      const card = source.cloneNode(true) as HTMLElement;
      card.removeAttribute("data-testid");
      card.classList.remove("card-hand");
      card.classList.add("card-resolving");
      const wrap = el(doc, `<span class="resolving" data-testid="resolving-${side}"></span>`);
      wrap.append(card);
      doc.querySelector(`.seat-${side}`)!.append(wrap);
    },
    hide(doc) {
      doc.querySelector(selector)?.remove();
    },
  };
}

/** A phone held upright floats the turn note and the status line over the opponent's hand; elsewhere the row is reserved. */
function isPhonePortrait(viewport: Viewport): boolean {
  return viewport.label === "phone-portrait";
}

/** Where Board.tsx draws the two lines on a phone held upright: `.board-float`, the board's child before the control bar. */
function floatLayer(doc: Document): HTMLElement {
  const found = doc.querySelector<HTMLElement>(".board > .board-float");
  if (found !== null) return found;
  const layer = el(doc, '<div class="board-float"></div>');
  doc.querySelector(".board")!.insertBefore(layer, doc.querySelector(".board > .control-bar"));
  return layer;
}

function holds(flag: boolean | ((viewport: Viewport) => boolean) | undefined, viewport: Viewport): boolean {
  return typeof flag === "function" ? flag(viewport) : (flag ?? true);
}

const CHROME: readonly Chrome[] = [
  resolvingChrome("you"),
  resolvingChrome("opponent"),
  {
    // Item 4: practice's turn note, the turn plate's last line. A route whose note comes and goes keeps the line, empty.
    name: '"AI is thinking…" in the turn plate',
    selector: ".turn-plate-note .practice-thinking",
    offHeroes: true,
    overlay: isPhonePortrait,
    budgeted: isPhonePortrait,
    prepare(doc, viewport) {
      (isPhonePortrait(viewport) ? floatLayer(doc) : doc.querySelector(".turn-plate")!).append(el(doc, '<span class="turn-plate-note"></span>'));
    },
    show(doc) {
      doc.querySelector(".turn-plate-note")!.append(el(doc, '<span class="practice-thinking" role="status">AI is thinking…</span>'));
    },
    hide(doc) {
      doc.querySelector(".turn-plate-note .practice-thinking")?.remove();
    },
  },
  {
    // Item 5: practice's modifier chip, in the control bar's status row (a match's connection line is the same row).
    name: "the board status line",
    selector: ".board-status .modifier-list",
    offHeroes: true,
    overlay: isPhonePortrait,
    budgeted: isPhonePortrait,
    prepare(doc, viewport) {
      // A route whose status comes and goes keeps the row, empty (`matchStatus={null}`).
      const status = el(doc, '<div class="board-status" data-empty="true"></div>');
      if (isPhonePortrait(viewport)) floatLayer(doc).prepend(status);
      else doc.querySelector(".control-bar")!.insertBefore(status, doc.querySelector(".turn-mechanism"));
    },
    show(doc) {
      const status = doc.querySelector(".board-status")!;
      status.removeAttribute("data-empty");
      status.append(el(doc, '<span class="modifier-list"><button type="button" class="modifier-list__chip" data-count="1" style="min-height:32px;padding:4px 10px">1 modifier</button></span>'));
    },
    hide(doc) {
      const status = doc.querySelector(".board-status")!;
      status.querySelector(".modifier-list")?.remove();
      status.setAttribute("data-empty", "true");
    },
  },
  {
    // Item 9: a route's board rail: Back, the series line, then a watcher count, a daily game's catalog note.
    // The rail holds no rematch offer: `RematchWatcher` (routes/Rematch.tsx) renders nothing (Rematch.test.tsx says so), and the
    // offer's block (`.rematch`) is in the result panel's row of ways on (#8289).
    name: "a board rail that wraps",
    layouts: (viewport) => viewport.label === "tablet-portrait" || viewport.label === "phone-portrait",
    selector: ".board-rail .zz-extra",
    overlay: false,
    clickable: ".board-rail .screen-nav",
    prepare(doc) {
      doc.querySelector(".control-bar")!.prepend(el(doc, '<div class="board-rail"><a class="screen-nav" href="#">Back</a><span class="series-banner">Best of 3</span></div>'));
    },
    show(doc) {
      doc.querySelector(".board-rail")!.append(el(doc, `<span class="zz-extra">${LONG_NOTE}</span>`), el(doc, `<span class="zz-extra">${LONG_NOTE}</span>`));
    },
    hide(doc) {
      doc.querySelectorAll(".board-rail .zz-extra").forEach((node) => {
        node.remove();
      });
    },
  },
  {
    // Item 10: a dungeon run's relics beside each hero (`heroAside`).
    name: "a hero's aside",
    selector: ".hero-aside",
    overlay: true,
    clickable: ".hero-aside button",
    show(doc) {
      const pill =
        '<div class="artifact-tray" style="position:relative;display:inline-flex;flex:none"><button type="button" style="display:inline-flex;align-items:center;gap:4px;min-height:32px;padding:4px 10px;border:1px solid #888;border-radius:999px;background:#222;color:#eee">●●●</button></div>';
      for (const side of ["you", "opponent"] as const) {
        const aside = el(doc, `<div class="hero-aside" data-side="${side}">${pill}</div>`);
        doc.querySelector(`.seat-${side} .hero`)!.after(aside);
      }
    },
    hide(doc) {
      doc.querySelectorAll(".hero-aside").forEach((node) => {
        node.remove();
      });
    },
  },
];

/** An overlay is visible, in the viewport, over the field's edge and clear of End turn and your hand. */
function expectOverlayPlaced(chrome: Chrome, viewport: Viewport, boxes: BoardBoxes): void {
  cy.document().then((doc) => {
    const nodes = [...doc.querySelectorAll<HTMLElement>(chrome.selector)];
    expect(nodes.length, `${chrome.name} is drawn`).to.be.greaterThan(0);
    for (const node of nodes) {
      const rect: Rect = toRect(node.getBoundingClientRect());
      expect(rect.width, `${chrome.name} has a box`).to.be.greaterThan(0);
      expect(rect.top, `${chrome.name} top is in the viewport`).to.be.at.least(0);
      expect(rect.left, `${chrome.name} left is in the viewport`).to.be.at.least(0);
      expect(rect.bottom, `${chrome.name} bottom is in the viewport`).to.be.at.most(viewport.height);
      expect(rect.right, `${chrome.name} right is in the viewport`).to.be.at.most(viewport.width);
      expect(overlaps(rect, boxes.endTurn), `${chrome.name} stays off End turn`).to.eq(false);
      expect(overlaps(rect, boxes.handYou), `${chrome.name} stays off your hand`).to.eq(false);
      if (chrome.offHeroes === true) {
        for (const hero of doc.querySelectorAll<HTMLElement>('[data-testid="hero-you"], [data-testid="hero-opponent"]')) {
          expect(overlaps(rect, toRect(hero.getBoundingClientRect())), `${chrome.name} stays off ${hero.dataset.testid}`).to.eq(false);
        }
      }
      const style = doc.defaultView!.getComputedStyle(node);
      expect(style.visibility, `${chrome.name} is drawn`).to.not.eq("hidden");
    }
  });
}

/** The element's center hits the element or what it holds, nothing laid over it. */
function expectTakesClicks(selector: string): void {
  cy.document().then((doc) => {
    const nodes = [...doc.querySelectorAll<HTMLElement>(selector)];
    expect(nodes.length, `${selector} is drawn`).to.be.greaterThan(0);
    for (const node of nodes) {
      const rect = node.getBoundingClientRect();
      const hit = doc.elementFromPoint(rect.left + rect.width / 2, rect.top + rect.height / 2);
      expect(hit !== null && node.contains(hit), `${selector} takes a click at its center`).to.eq(true);
    }
  });
}

/** A click meant for what is under the overlay (a card of the field's edge row, or your hand's) is not caught by it. */
function expectPassesThrough(selector: string): void {
  cy.document().then((doc) => {
    const node = doc.querySelector<HTMLElement>(selector)!;
    expect(doc.defaultView!.getComputedStyle(node).pointerEvents, `${selector} is blind to the pointer`).to.eq("none");
    const rect = node.getBoundingClientRect();
    const hit = doc.elementFromPoint(rect.left + rect.width / 2, rect.top + rect.height / 2);
    expect(hit !== null && node.contains(hit), `${selector} catches no click`).to.eq(false);
  });
}

/** The board's content fits the board: nothing is drawn past it (390x844 once ran 46px past with a card resolving). */
function expectNoOverflow(context: string): void {
  cy.get(".board").then(($board) => {
    const board = $board[0]!;
    expect(board.scrollHeight - board.clientHeight, `the board's content fits it ${context}`).to.be.at.most(1);
  });
}

describe("63 — in-game chrome takes no board space (#7906)", () => {
  for (const viewport of VIEWPORTS) {
    describe(`viewport: ${viewport.label} (${viewport.width}x${viewport.height})`, () => {
      beforeEach(() => {
        cy.viewport(viewport.width, viewport.height);
      });

      for (const chrome of CHROME.filter((each) => each.layouts?.(viewport) ?? true)) {
        it(`${chrome.name} leaves the board's boxes where they were, showing and gone`, () => {
          seedBoard();
          if (chrome.prepare !== undefined) {
            cy.document().then((doc) => {
              chrome.prepare?.(doc, viewport);
            });
          }
          measureBoxes().then((baseline) => {
            cy.document().then((doc) => {
              chrome.show(doc);
            });
            cy.get(chrome.selector).should("exist");
            measureBoxes().then((showing) => {
              expectBoxesUnchanged(showing, baseline, `while ${chrome.name} shows`);
            });
            // A landscape phone's board already has 38px of content past its box before anything shows: not this issue's.
            if (holds(chrome.budgeted, viewport) && viewport.label !== "phone-landscape") expectNoOverflow(`while ${chrome.name} shows`);
            if (holds(chrome.overlay, viewport)) expectOverlayPlaced(chrome, viewport, baseline);
            if (chrome.passThrough === true) expectPassesThrough(chrome.selector);
            if (chrome.clickable !== undefined) expectTakesClicks(chrome.clickable);
            cy.document().then((doc) => {
              chrome.hide(doc);
            });
            cy.get(chrome.selector).should("not.exist");
            measureBoxes().then((after) => {
              expectBoxesUnchanged(after, baseline, `after ${chrome.name} goes`);
            });
          });
        });
      }

      it("a status that stays (a dungeon fight's, a watch's) is a row of the control bar: the opponent's hand, its count and its reveal are uncovered (#8289)", () => {
        seedBoard();
        // Board.tsx draws it so when its route says `matchStatusStays` (sideColumn.test.tsx): in the bar, beside End turn, not
        // in `.board-float` over the opponent's hand, which it would cover all game. Here its markup in that place.
        cy.document().then((doc) => {
          const status = el(
            doc,
            `<div class="board-status"><span class="modifier-list"><button type="button" class="modifier-list__chip" data-count="1" style="min-height:32px;padding:4px 10px">1 modifier</button></span><span class="dungeon-fight__status" style="display:flex;flex-wrap:wrap;gap:4px 8px"><strong>The Hungry Hungry Goblin King</strong><span>12:34</span><span>Thinking</span></span></div>`,
          );
          doc.querySelector(".control-bar")!.insertBefore(status, doc.querySelector(".turn-mechanism"));
        });
        measureBoxes().then((boxes) => {
          cy.document().then((doc) => {
            expect(doc.querySelector(".board > .board-float"), "nothing floats over the opponent's hand").to.eq(null);
            const rect = toRect(doc.querySelector(".control-bar > .board-status")!.getBoundingClientRect());
            expect(rect.width, "the status has a box").to.be.greaterThan(0);
            expect(overlaps(rect, boxes.handOpponent), "the status stays off the opponent's hand").to.eq(false);
            expect(overlaps(rect, boxes.endTurn), "the status stays off End turn").to.eq(false);
            expect(overlaps(rect, boxes.handYou), "the status stays off your hand").to.eq(false);
            for (const hero of doc.querySelectorAll<HTMLElement>('[data-testid="hero-you"], [data-testid="hero-opponent"]')) {
              expect(overlaps(rect, toRect(hero.getBoundingClientRect())), `the status stays off ${hero.dataset.testid}`).to.eq(false);
            }
          });
          if (isPhonePortrait(viewport)) expectNoOverflow("with a status that stays");
        });
      });

      it("⋯'s menu opens beside its toggle and inside the screen, with the status line and the note showing", () => {
        seedBoard();
        cy.document().then((doc) => {
          // The two lines as a practice game draws them: on a phone held upright they float in `.board-float`.
          for (const chrome of CHROME.filter((each) => each.selector.includes("board-status") || each.selector.includes("turn-plate-note"))) {
            chrome.prepare?.(doc, viewport);
            chrome.show(doc);
          }
        });
        cy.get(ts(gameTestid.matchMenu)).click();
        cy.get(ts(gameTestid.matchMenuPanel)).should("be.visible");
        cy.document().then((doc) => {
          const toggle = toRect(doc.querySelector(ts(gameTestid.matchMenu))!.getBoundingClientRect());
          const panel = toRect(doc.querySelector(ts(gameTestid.matchMenuPanel))!.getBoundingClientRect());
          expect(panel.top, "the menu's top is on the screen").to.be.at.least(0);
          expect(panel.bottom, "the menu's bottom is on the screen").to.be.at.most(viewport.height);
          expect(panel.left, "the menu's left is on the screen").to.be.at.least(0);
          expect(panel.right, "the menu's right is on the screen").to.be.at.most(viewport.width);
          // A few pixels off the toggle's edge or the control bar's, whichever it opens from (the bar is its box, never the
          // board: a phone held upright once opened it 730px above its toggle, half off the screen).
          const bar = toRect(doc.querySelector(".board > .control-bar")!.getBoundingClientRect());
          const gapTo = (edge: Rect): number => Math.max(edge.top - panel.bottom, panel.top - edge.bottom);
          expect(Math.min(gapTo(toggle), gapTo(bar)), "the menu opens next to its toggle or its bar").to.be.within(-1, 16);
        });
        cy.get(ts(gameTestid.concede)).should("be.visible");
      });

      it("the result chip and the revealed hand take no board space: the boxes are the last live frame's", () => {
        seedBoard();
        measureBoxes().then((live) => {
          cy.concede();
          // The panel first: fixed over the screen, so the board under it has not moved.
          cy.get(ts(gameTestid.result)).should("be.visible").and("have.attr", "data-form", "panel");
          measureBoxes().then((panel) => {
            expectBoxesUnchanged(panel, live, "while the result panel shows");
          });
          // R434: the opponent's hand is face up where it lay, in the row the backs had.
          cy.get(".hand-opponent").should("have.attr", "data-revealed", "true");
          cy.get(".hand-opponent .hand-flip-face .card-hand").should("have.length.greaterThan", 0);
          cy.get('[data-testid="result-view-board"]').click();
          cy.get(`${ts(gameTestid.result)}[data-form="chip"]`).should("be.visible");
          cy.settled();
          measureBoxes().then((chip) => {
            expectBoxesUnchanged(chip, live, "while the result chip shows");
            // The chip is drawn in the board's chrome: inside the viewport, clear of your hand and your seat.
            cy.get(ts(gameTestid.result)).then(($chip) => {
              const rect = toRect($chip[0]!.getBoundingClientRect());
              expect(rect.top).to.be.at.least(0);
              expect(rect.left).to.be.at.least(0);
              expect(rect.bottom).to.be.at.most(viewport.height);
              expect(rect.right).to.be.at.most(viewport.width);
              expect(overlaps(rect, chip.handYou), "the chip stays off your hand").to.eq(false);
              // Over the turn plate where the plate shows, over End turn on a phone (which has none): clear of every control left.
              expect(overlaps(rect, chip.seatYou), "the chip stays off your seat").to.eq(false);
            });
            // The control bar's other controls are still reachable: nothing under the chip answers to them.
            cy.document().then((doc) => {
              const chipRect = toRect(doc.querySelector(ts(gameTestid.result))!.getBoundingClientRect());
              doc.querySelectorAll<HTMLElement>(".control-bar button").forEach((button) => {
                if (button.closest(".turn-mechanism") !== null || button.closest(ts(gameTestid.result)) !== null) return;
                const style = doc.defaultView!.getComputedStyle(button);
                if (style.display === "none" || style.visibility === "hidden") return;
                const rect = toRect(button.getBoundingClientRect());
                if (rect.width === 0) return;
                expect(overlaps(rect, chipRect), `${button.dataset["testid"] ?? button.className} stays clear of the chip`).to.eq(false);
              });
            });
          });
          // The chip's own buttons take clicks: Their hand opens the list, Result's reopen folds the panel back.
          cy.get('[data-testid="result-their-hand-open"]').click();
          cy.get("body").type("{esc}");
          cy.get('[data-testid="result-reopen"]').click();
          cy.get(`${ts(gameTestid.result)}[data-form="panel"]`).should("be.visible");
          measureBoxes().then((again) => {
            expectBoxesUnchanged(again, live, "with the panel reopened");
          });
          cy.get('[data-testid="result-view-board"]').click();
          cy.get(`${ts(gameTestid.result)}[data-form="chip"]`).should("be.visible");
          measureBoxes().then((after) => {
            expectBoxesUnchanged(after, live, "with the chip back");
          });
          expect(BOX_KEYS.length).to.eq(6);
        });
      });
    });
  }
});

// The lesson coach on a phone (issue #7906, items 6-8): a step, the next step, More and Less change no box on the board.
// 390x664 is a phone's visible viewport in Safari with its toolbars: the one where the first step's text is clamped and More shows.
// #8289: 320x568 (the narrowest, whose HUD column is 100px) and 568x320 (a landscape phone under 600px wide) hold the HUD too.
const PHONES = [
  ...VIEWPORTS.filter((viewport) => viewport.label.startsWith("phone")),
  { label: "phone-short", width: 390, height: 664 },
  { label: "phone-narrow", width: 320, height: 568 },
  { label: "phone-landscape-short", width: 568, height: 320 },
] as const;
const COACH = ts(tutorialTestid.coach);

const HUD = ts(tutorialTestid.hud);

/**
 * The HUD and the panel are drawn over the board (out of the page's flow, `fixed`), in the viewport, clear of each other,
 * of End turn and of the viewer's hand, and the panel covers none of the elements it points at.
 */
function expectOverlaysClear(boxes: BoardBoxes, viewport: { width: number; height: number }, context: string): void {
  cy.get(HUD).then(($hud) => {
    expect($hud.css("position"), `the HUD is out of the page's flow (${context})`).to.eq("fixed");
    expect($hud.css("pointer-events"), `the HUD takes no click but its buttons' (${context})`).to.eq("none");
    const hud = toRect($hud[0]!.getBoundingClientRect());
    cy.get(COACH).then(($coach) => {
      const coach = toRect($coach[0]!.getBoundingClientRect());
      expect($coach.css("position"), `the coach is out of the page's flow (${context})`).to.eq("fixed");
      // Folded, it takes no click but its buttons': a card under it answers. Expanded, its text scrolls.
      expect($coach.css("pointer-events"), `the coach's pointer events (${context})`).to.eq($coach.attr("data-expanded") === "true" ? "auto" : "none");
      for (const [name, rect] of [["HUD", hud], ["coach", coach]] as const) {
        expect(rect.top, `the ${name} is in the viewport (${context})`).to.be.at.least(0);
        expect(rect.bottom, `the ${name} is in the viewport (${context})`).to.be.at.most(viewport.height);
        expect(overlaps(rect, boxes.handYou), `the ${name} covers your hand (${context})`).to.eq(false);
        expect(overlaps(rect, boxes.endTurn), `the ${name} covers End turn (${context})`).to.eq(false);
      }
      expect(overlaps(hud, coach), `the coach covers the HUD (${context})`).to.eq(false);
      const anchors = ($coach.attr("data-coach-anchor") ?? "").split(" ").filter((id) => id.length > 0);
      cy.document().then((doc) => {
        // #8289: the HUD is drawn over the board's top right, the opponent's hand, and never over a hero plate (an attack
        // target, and what the coach's attack steps point at), a seat, the field or an element the coach points at.
        for (const id of ["hero-you", "hero-opponent", ...anchors]) {
          for (const target of doc.querySelectorAll(`[data-testid="${id}"]`)) {
            const box = toRect(target.getBoundingClientRect());
            if (box.width === 0 || box.height === 0) continue;
            expect(overlaps(hud, box), `the HUD covers ${id} (${context})`).to.eq(false);
          }
        }
        for (const [name, box] of [["your seat", boxes.seatYou], ["the opponent's seat", boxes.seatOpponent], ["the field", boxes.field]] as const) {
          expect(overlaps(hud, box), `the HUD covers ${name} (${context})`).to.eq(false);
        }
        for (const button of $hud[0]!.querySelectorAll<HTMLElement>("button")) {
          const rect = button.getBoundingClientRect();
          if (rect.width === 0) continue;
          expect(rect.height, `${button.dataset["testid"] ?? button.className} is a 44px target (${context})`).to.be.at.least(44);
          expect(rect.width, `${button.dataset["testid"] ?? button.className} is a 44px target (${context})`).to.be.at.least(44);
          expect(rect.left >= hud.left - 1 && rect.right <= hud.right + 1, `${button.dataset["testid"] ?? button.className} is inside the HUD (${context})`).to.eq(true);
        }
        for (const id of anchors) {
          const target = doc.querySelector(`[data-testid="${id}"]`);
          if (target === null) continue;
          const box = toRect(target.getBoundingClientRect());
          if (box.width === 0 || box.height === 0) continue;
          expect(overlaps(coach, box), `the coach covers ${id}, which it points at (${context})`).to.eq(false);
        }
      });
    });
  });
}

/** Follow the coach a few steps with "Got it", opening and folding More where a step has one: no step moves a box. */
function walkCoach(baseline: BoardBoxes, viewport: { width: number; height: number }, remaining: number): void {
  cy.get(COACH).then(($coach) => {
    const more = $coach.find(".coach__more");
    if (more.length > 0) {
      cy.get(`${COACH} .coach__more`).click();
      cy.get(COACH).should("have.attr", "data-expanded", "true");
      measureBoxes().then((expanded) => {
        expectBoxesUnchanged(expanded, baseline, "with the coach expanded");
        expectOverlaysClear(expanded, viewport, "with the coach expanded");
      });
      // Expanded, the text is drawn over the board: in the viewport, and its Less still takes the click.
      cy.get(COACH).then(($open) => {
        const rect = toRect($open[0]!.getBoundingClientRect());
        expect(rect.top, "the coach is in the viewport").to.be.at.least(0);
        expect(rect.bottom, "the coach is in the viewport").to.be.at.most(viewport.height);
      });
      cy.get(`${COACH} .coach__more`).click();
      cy.get(COACH).should("have.attr", "data-expanded", "false");
      measureBoxes().then((folded) => {
        expectBoxesUnchanged(folded, baseline, "with the coach folded again");
      });
    }
    const ack = $coach.find(ts(tutorialTestid.coachAck));
    if (ack.length === 0 || remaining === 0) return;
    const step = $coach.attr("data-coach-step") ?? "";
    cy.get(ts(tutorialTestid.coachAck)).click();
    cy.get(COACH).should("not.have.attr", "data-coach-step", step);
    measureBoxes().then((next) => {
      expectBoxesUnchanged(next, baseline, `on the coach's step after ${step}`);
      expectOverlaysClear(next, viewport, `on the coach's step after ${step}`);
    });
    walkCoach(baseline, viewport, remaining - 1);
  });
}

describe("63 — the lesson coach takes no board space on /practice (#7906)", () => {
  for (const viewport of PHONES) {
    it(`moving between steps and More / Less move no box at ${viewport.width}x${viewport.height}`, () => {
      cy.viewport(viewport.width, viewport.height);
      visitTutorial(lessonUrl("basics"), { progress: null, reducedMotion: true });
      cy.get(COACH, { timeout: TUTORIAL_BOOT_TIMEOUT }).should("be.visible").and("have.attr", "data-coach-dock", "panel");
      measureBoxes().then((baseline) => {
        expectOverlaysClear(baseline, viewport, "on the first step");
        // The board has the whole screen: nothing of the page's column is above it (#7906, items 7 and 8).
        cy.get(".practice-table").then(($table) => {
          expect($table[0]!.getBoundingClientRect().top, "the board starts at the top of the screen").to.be.at.most(24);
        });
        walkCoach(baseline, viewport, 4);
      });
    });
  }
});
