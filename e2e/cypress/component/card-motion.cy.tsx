// #3347: cards that move like cards, through the real board in a browser: a card played from the hand
// flies to its tile (the effects layer's stand-in, turned toward it), the deck riffles when it is
// shuffled, the opening hand is dealt a card at a time, and a dragged card leans with its speed. R10185000:
// your drawn card is shown large on its way to your hand. R10186000: several copies of one card land as one
// and then all the rest, and a win grays the board under the winner's own portrait. All of
// it is client-side presentation keyed on public events and the player's own input, so apps/web's vitest
// suite proves the numbers (game/opening.test.ts, game/drag/tilt.test.ts, test/ux/drag-layer.test.tsx,
// game/animations.riffle.test.ts, game/unitCharge.test.ts); what only a browser can say is that each one draws, checked here at
// desktop size and on a phone (`--expose shots=1` pictures each).
// Run: E2E_COMPONENT_PORT=5281 pnpm --dir e2e test:component --spec cypress/component/card-motion.cy.tsx

import { CATALOG } from "@jackioh/cards";
import type { ActionBody, CardView, GameEvent } from "@jackioh/shared";

import { FX_SPEED_MIN } from "../../../apps/web/src/fx/constants.ts";
import { DEFAULT_FX_SETTINGS, setFxSettings } from "../../../apps/web/src/fx/settings.ts";
import { CatalogContext, lookupFromDefs } from "../../../apps/web/src/game/catalog.ts";
import Game from "../../../apps/web/src/game/Game.tsx";
import { card, fullBoardView, withEvents } from "../../../apps/web/src/test/fixtures.ts";
import { evidenceShot } from "../../support/evidence.ts";
import { realTimePasses } from "../../support/noFixedWait.ts";

type PlayerView = ReturnType<typeof fullBoardView>;

const GAME = '[data-testid="game"]';
const FX_LAYER = '[data-testid="fx-layer"]';
const VIEWPORTS = [
  { width: 1280, height: 720 },
  { width: 390, height: 844 },
] as const;

/** fullBoardView's ids: your hand is c11 to c14, and lane 3 of your units is open. */
const HAND_CARD = "c11";
const PLAY: ActionBody = { type: "play", instanceId: HAND_CARD, zone: { row: "units", lane: 3 } };

const played: GameEvent[] = [
  { type: "cardPlayed", player: "p1", instanceId: HAND_CARD, defId: "core-019", costPaid: 3 },
  { type: "summoned", player: "p1", instanceId: HAND_CARD, defId: "core-019", row: "units", lane: 3 },
];
const shuffled: GameEvent[] = [
  { type: "traded", player: "p1" },
  { type: "shuffledIn", player: "p1", instanceId: "c99", defId: "core-070", position: 2 },
  { type: "drawn", player: "p1", instanceId: "c98", defId: "core-055" },
];

const DRAWN_CARD = "c98";
const DRAW: GameEvent[] = [{ type: "drawn", player: "p1", instanceId: DRAWN_CARD, defId: "core-055" }];
const REVEAL = '[data-testid="draw-reveal"]';

/** R10186000: three copies one card summons into the opponent's open lanes. */
const COPIES: GameEvent[] = [1, 2, 3].map((lane) => ({
  type: "summoned",
  player: "p2",
  instanceId: `w${String(lane)}`,
  defId: "core-004",
  row: "units",
  lane,
  sourceId: "u10",
}));

const slowly = (): void => {
  // At the slowest effects speed each motion outlasts the command queue, so a capture lands mid-flight.
  setFxSettings({ speed: FX_SPEED_MIN });
};

/** Mounts the board on `initial`, then shows `next` (when given) as the board's next view. */
function mount(initial: PlayerView, next?: PlayerView, legal: readonly ActionBody[] = []): void {
  const lookup = lookupFromDefs(CATALOG);
  const noop = (): void => undefined;
  const board = (view: PlayerView) => (
    <CatalogContext.Provider value={lookup}>
      <div className="app-shell app-shell--wide">
        <Game view={view} legal={legal} onAction={noop} />
      </div>
    </CatalogContext.Provider>
  );
  cy.mount(board(initial)).then(({ rerender }) => {
    if (next === undefined) return;
    // The board's effects layer is up before the next view arrives, as battleship.cy.tsx waits for it:
    // a view that lands on a board still mounting plays no entry.
    cy.get(FX_LAYER).should("have.attr", "data-fx", "on");
    cy.then(() => rerender(board(next)));
  });
}

/** Stops the stand-in's own animations `ms` into them, so a frame of the charge can be read. */
function seek(hold: Element, ms: number): void {
  for (const animation of hold.getAnimations({ subtree: true })) {
    animation.pause();
    animation.currentTime = ms;
  }
}

/** What of `el` reaches the screen: its own opacity times every ancestor's, 0 if it is hidden. */
function seen(el: Element, win: Window): number {
  if (win.getComputedStyle(el).visibility !== "visible") return 0;
  let opacity = 1;
  for (let node: Element | null = el; node !== null; node = node.parentElement) opacity *= Number(win.getComputedStyle(node).opacity);
  return opacity;
}

/** Everything a hand face draws around its picture. */
const CHROME = [".cf", ".cf-scale", ".cost-gem", ".card-name", ".card-type", ".card-text"] as const;

/**
 * R10183000: the card swells and lights up from where it rests, and its picture comes out of it:
 * by the charge's end only the art and the Attack and Health are left of the stand-in.
 */
function chargeSwellsAndSheds(hold: HTMLElement, win: Window): void {
  const chargeMs = parseFloat(hold.style.getPropertyValue("--fx-charge-ms"));
  const picture = hold.querySelector(".fx-hold-picture");
  const frame = hold.querySelector(".fx-hold-frame");
  expect(picture, "picture copy").to.not.equal(null);
  expect(frame, "fading copy").to.not.equal(null);
  const part = (scope: Element | null, selector: string): Element => {
    const found = scope?.querySelector(selector) ?? null;
    expect(found, selector).to.not.equal(null);
    return found as Element;
  };
  const brightness = (): number => Number(/brightness\(([\d.]+)\)/u.exec(win.getComputedStyle(hold).filter)?.[1]);

  seek(hold, 0);
  const rest = hold.getBoundingClientRect().height;
  expect(brightness(), "starts unlit").to.be.closeTo(1, 0.01);
  for (const selector of CHROME) expect(seen(part(frame, selector), win), `${selector} at the start`).to.be.closeTo(1, 0.01);

  seek(hold, chargeMs - 1);
  expect(hold.getBoundingClientRect().height, "swells").to.be.greaterThan(rest * 1.08);
  expect(brightness(), "lights up").to.be.greaterThan(1.4);
  for (const selector of CHROME) {
    expect(seen(part(frame, selector), win), `${selector} faded`).to.be.lessThan(0.05);
    expect(seen(part(picture, selector), win), `${selector} not in the picture copy`).to.equal(0);
  }
  expect(seen(part(picture, ".cf-art-frame"), win), "the art stays").to.be.closeTo(1, 0.01);
  expect(seen(part(picture, ".cf-art"), win), "the art stays").to.be.closeTo(1, 0.01);
  expect(seen(part(picture, ".cf-stats"), win), "Attack and Health stay").to.be.closeTo(1, 0.01);
}

describe("#3347 cards that move like cards, in a real browser", () => {
  before(() => {
    Cypress.config("defaultCommandTimeout", 20_000);
  });
  after(() => {
    Cypress.config("defaultCommandTimeout", 4_000);
  });
  afterEach(() => {
    setFxSettings({ ...DEFAULT_FX_SETTINGS });
  });

  for (const { width: w, height: h } of VIEWPORTS) {
    const size = `${String(w)}x${String(h)}`;

    it(`#3347 a card played from the hand flies to its tile at ${size}`, () => {
      cy.viewport(w, h);
      cy.then(slowly);
      const before = fullBoardView();
      mount(before, withEvents(before, played));
      cy.get(`${GAME} .fx-hold`).should("exist");
      evidenceShot(`card-motion-flight-${size}`, { capture: "viewport", overwrite: true });
    });

    // R10183000: a played Unit charges before it flies: the card swells and lights up while its
    // picture comes out of the frame, then lands on the slam beat. A cheap Small one (core-077)
    // and an expensive Large one (classicplus-064), neither Legendary nor Mythic. The played card
    // stands mid-hand: the phone's edge card already peeks past the viewport, charge or no charge.
    for (const { name, a, defId, cost } of [
      { name: "cheap", a: "a", defId: "core-077", cost: 2 },
      { name: "expensive", a: "an", defId: "classicplus-064", cost: 6 },
    ] as const) {
      it(`R10183000 ${a} ${name} Unit charges and lands at ${size}`, () => {
        cy.viewport(w, h);
        cy.then(slowly);
        const before = fullBoardView();
        const hand: CardView[] = Array.isArray(before.you.hand) ? [...before.you.hand] : [];
        const at = hand.findIndex((c) => c.defId === defId);
        const dealt: CardView = at < 0 ? card({ defId, cost }) : (hand.splice(at, 1)[0] as CardView);
        hand.splice(1, 0, dealt);
        before.you.hand = hand;
        const charge: GameEvent[] = [
          { type: "cardPlayed", player: "p1", instanceId: dealt.instanceId, defId, costPaid: cost },
          { type: "summoned", player: "p1", instanceId: dealt.instanceId, defId, row: "units", lane: 3 },
        ];
        mount(before, withEvents(before, charge));
        cy.get(`${GAME} .fx-hold`).should("exist").and("have.attr", "data-charge", "true");
        cy.window().then((win) => {
          cy.get(`${GAME} .fx-hold`).then(($hold) => {
            const hold = $hold[0] as HTMLElement;
            chargeSwellsAndSheds(hold, win);
            // On the phone, the swollen card stays on screen (the animations still stand at the peak).
            if (w >= 500) return;
            const rect = hold.getBoundingClientRect();
            expect(rect.left, "swollen card on screen").to.be.greaterThan(-2);
            expect(rect.top, "swollen card on screen").to.be.greaterThan(-2);
            expect(rect.right, "swollen card on screen").to.be.lessThan(w + 2);
            expect(rect.bottom, "swollen card on screen").to.be.lessThan(h + 2);
          });
        });
        // Cypress switches CSS animations off for a screenshot unless told not to, which would draw no charge.
        evidenceShot(`card-motion-charge-${name}-${size}`, { capture: "viewport", overwrite: true, disableTimersAndAnimations: false });
      });
    }

    it(`#3347 the deck riffles when it is shuffled at ${size}`, () => {
      cy.viewport(w, h);
      cy.then(slowly);
      const before = fullBoardView();
      mount(before, withEvents(before, shuffled));
      cy.get(GAME).should("have.attr", "data-riffle", "you");
      cy.get('[data-testid="library-you"] .pile-riffle').should("have.css", "display", "block");
      evidenceShot(`card-motion-riffle-${size}`, { capture: "viewport", overwrite: true });
    });

    it(`#3347 the opening hand is dealt a card at a time at ${size}`, () => {
      cy.viewport(w, h);
      cy.then(slowly);
      mount(fullBoardView({ phase: "mulligan" }));
      cy.get(GAME).should("have.attr", "data-dealing", "true");
      cy.get(GAME).should("have.attr", "data-riffle", "you opponent");
      evidenceShot(`card-motion-deal-${size}`, { capture: "viewport", overwrite: true });
    });

    it(`R10185000 a drawn card is shown large inside the window and lands in its slot at ${size}`, () => {
      cy.viewport(w, h);
      cy.then(slowly);
      const before = fullBoardView();
      const hand = Array.isArray(before.you.hand) ? before.you.hand : [];
      const after = {
        ...before,
        you: { ...before.you, hand: [...hand, card({ instanceId: DRAWN_CARD, defId: "core-055" })] },
      };
      mount(before, withEvents(after, DRAW));
      cy.get(REVEAL).should(($reveal) => {
        const box = $reveal[0]?.getBoundingClientRect();
        const flying = $reveal[0]?.querySelector(".draw-reveal-card")?.getBoundingClientRect();
        if (box === undefined || flying === undefined) throw new Error("no reveal");
        expect(flying.height, "arrived at its read size").to.be.closeTo(box.height, 1);
        expect(box.height, "large enough to read").to.be.at.least(Math.min(180, h - 90));
        expect(box.left, "inside the left edge").to.be.at.least(0);
        expect(box.right, "inside the right edge").to.be.at.most(w);
        expect(box.top, "inside the top edge").to.be.at.least(0);
        expect(box.bottom, "inside the bottom edge").to.be.at.most(h);
      });
      evidenceShot(`card-motion-draw-${size}`, { capture: "viewport", overwrite: true });
      cy.get(REVEAL).should("not.exist");
      cy.get(`[data-testid="hand-card-${DRAWN_CARD}"]`).should("be.visible");
      cy.get("[data-draw-reveal]").should("not.exist");
    });

    it(`R10186000 a wave of copies lands together at ${size}`, () => {
      cy.viewport(w, h);
      cy.then(slowly);
      const before = fullBoardView();
      before.opponent.units = [null, null, null, null, before.opponent.units[4] ?? null];
      mount(before, withEvents(before, COPIES));
      // The first copy flies in alone, then both the others at once, each to its own zone.
      cy.get(`${GAME} .fx-hold`).should("have.length", 1);
      cy.get(`${GAME} [data-testid="zone-opponent-units-2"][data-animating="summoned"]`).should("exist");
      cy.get(`${GAME} [data-testid="zone-opponent-units-3"][data-animating="summoned"]`).should("exist");
      evidenceShot(`card-motion-wave-${size}`, { capture: "viewport", overwrite: true });
    });

    it(`R10186000 the win panel fits at ${size}`, () => {
      cy.viewport(w, h);
      mount({ ...fullBoardView(), result: { winner: "p1", reason: "hero-death" } });
      cy.get('[data-testid="result-overlay"]').should("have.attr", "data-revealed", "true").and("have.attr", "data-outcome", "win");
      cy.get('[data-testid="result-winner"]').should("be.visible");
      cy.get('[data-testid="result-overlay"]').should(($panel) => {
        const box = $panel[0]?.getBoundingClientRect();
        if (box === undefined) throw new Error("no panel");
        expect(box.left, "inside the left edge").to.be.at.least(0);
        expect(box.right, "inside the right edge").to.be.at.most(w);
        expect(box.top, "inside the top edge").to.be.at.least(0);
        expect(box.bottom, "inside the bottom edge").to.be.at.most(h);
      });
      cy.get('[data-testid="result-view-board"]').should("be.visible");
      cy.window().then((win) => {
        const scrim = win.document.querySelector(".result-scrim");
        if (scrim === null) throw new Error("no scrim");
        const filter = win.getComputedStyle(scrim).backdropFilter;
        expect(filter, "the board is gray").to.contain("grayscale");
        expect(filter.includes("blur"), "out of focus only where there is room").to.equal(w >= 601);
      });
      evidenceShot(`card-motion-win-${size}`, { capture: "viewport", overwrite: true });
      cy.get('[data-testid="result-view-board"]').click();
      cy.get(".result-scrim").should("not.exist");
    });

    it(`#3347 a dragged card leans with its speed at ${size}`, () => {
      cy.viewport(w, h);
      // The settle timer would flatten the ghost before the capture: hold it, as a pointer that keeps moving does.
      cy.clock(Date.now(), ["setTimeout", "clearTimeout"]);
      mount(fullBoardView(), undefined, [PLAY]);
      const pointer = (type: "pointerdown" | "pointermove", x: number, y: number): Cypress.Chainable =>
        cy.window().then((win) => {
          const target = type === "pointerdown" ? win.document.querySelector(`[data-testid="hand-card-${HAND_CARD}"]`) : win;
          target?.dispatchEvent(
            new win.PointerEvent(type, { pointerId: 1, button: 0, clientX: x, clientY: y, bubbles: true, cancelable: true }),
          );
        });
      cy.get(`[data-testid="hand-card-${HAND_CARD}"]`).then(($card) => {
        const rect = $card[0]?.getBoundingClientRect();
        const x = (rect?.left ?? 0) + (rect?.width ?? 0) / 2;
        const y = (rect?.top ?? 0) + (rect?.height ?? 0) / 2;
        pointer("pointerdown", x, y);
        pointer("pointermove", x, y - 20);
        // The lean is the step over the time between the moves (performance.now): let that clock move first.
        realTimePasses(1);
        pointer("pointermove", x + 120, y - 60);
      });
      cy.get('[data-testid="drag-ghost"]').should(($ghost) => {
        const tilt = Number.parseFloat($ghost[0]?.style.getPropertyValue("--drag-tilt") ?? "0");
        expect(tilt, "the ghost leans").not.to.eq(0);
      });
      evidenceShot(`card-motion-drag-${size}`, { capture: "viewport", overwrite: true });
    });
  }
});
