// What the component specs that play a scene through the real board's effects layer share: mounting the board and
// handing it the scene, reading the effects canvas for a drawn pixel, and waiting for one. Each was kept once per
// spec that needed it (the `fx-signature*`, `fx-wins` and `fx-terminus` specs') and is kept here instead (#8493).

import { CATALOG } from "@jackioh/cards";

import { CatalogContext, lookupFromDefs } from "../../apps/web/src/game/catalog.ts";
import Game from "../../apps/web/src/game/Game.tsx";
import { type fullBoardView, withEvents } from "../../apps/web/src/test/fixtures.ts";

type PlayerView = ReturnType<typeof fullBoardView>;
type GameEvent = Parameters<typeof withEvents>[1][number];

export const LAYER = '[data-testid="fx-layer"]';
export const CANVAS = '[data-testid="fx-canvas"]';
/**
 * How often the canvas is read for a lit pixel. Reading every frame slows the frames enough that the
 * director's adaptive quality sheds the particles of a scene whose first ones land late (a Mythic's,
 * after its takeover's hold), so the reader would starve what it reads.
 */
export const LIT_POLL_MS = 200;
/** How long a scene may take to draw anything, its takeover's hold at the slowest speed included. */
export const LIT_WAIT_MS = 15_000;

/** Mounts the board, then plays the scene over it, as fx-gallery-captures.cy.tsx does. */
export function mountShown(initial: PlayerView, shown: PlayerView): void {
  const lookup = lookupFromDefs(CATALOG);
  const noop = (): void => undefined;
  const board = (view: PlayerView) => (
    <CatalogContext.Provider value={lookup}>
      <div className="app-shell app-shell--wide">
        <Game view={view} legal={[]} onAction={noop} />
      </div>
    </CatalogContext.Provider>
  );
  cy.mount(board(initial)).then(({ rerender }) => {
    cy.get(LAYER).should("have.attr", "data-fx", "on");
    cy.then(() => rerender(board(shown)));
  });
}

/** Mounts the board, then plays `events` over `shown`. */
export function mountScene(initial: PlayerView, shown: PlayerView, events: GameEvent[]): void {
  mountShown(initial, withEvents(shown, events));
}

/** True once the effects canvas has drawn anything. */
export function canvasLit(win: Window): boolean {
  const canvas = win.document.querySelector<HTMLCanvasElement>(CANVAS);
  if (canvas === null || canvas.width === 0 || canvas.height === 0) return false;
  const ctx = canvas.getContext("2d");
  if (ctx === null) return false;
  const data = ctx.getImageData(0, 0, canvas.width, canvas.height).data;
  // Every pixel's alpha: small single-target effects (a mend, a tithe) light only a few pixels.
  for (let i = 3; i < data.length; i += 4) {
    if ((data[i] ?? 0) > 0) return true;
  }
  return false;
}

/** Reads the canvas every LIT_POLL_MS until it has drawn anything, at most LIT_WAIT_MS. */
export function waitLit(): Cypress.Chainable<boolean> {
  return cy.window({ timeout: 20_000 }).then(
    (win) =>
      new Cypress.Promise<boolean>((resolve) => {
        const start = win.performance.now();
        const tick = (): void => {
          if (canvasLit(win)) {
            resolve(true);
            return;
          }
          if (win.performance.now() - start > LIT_WAIT_MS) resolve(false);
          else win.setTimeout(tick, LIT_POLL_MS);
        };
        tick();
      }),
  );
}

/**
 * Samples frames until the canvas has drawn anything. The window outlasts slow software
 * frames; the director repaints while cues live and clears right after, so a mid-flight
 * effect always lights at least one sampled frame.
 */
export function waitLitByFrame(): Cypress.Chainable<boolean> {
  return cy.window({ timeout: 20_000 }).then(
    (win) =>
      new Cypress.Promise<boolean>((resolve) => {
        const start = win.performance.now();
        const tick = (): void => {
          if (canvasLit(win)) {
            resolve(true);
            return;
          }
          if (win.performance.now() - start > 15_000) resolve(false);
          else win.requestAnimationFrame(tick);
        };
        win.requestAnimationFrame(tick);
      }),
  );
}

/** Whether the canvas holds a lit pixel within `margin` of `box`. */
export function litNear(canvas: HTMLCanvasElement, box: DOMRect, margin: number): boolean {
  const ctx = canvas.getContext("2d");
  if (ctx === null) return false;
  const rect = canvas.getBoundingClientRect();
  if (rect.width === 0 || rect.height === 0) return false;
  const sx = canvas.width / rect.width;
  const sy = canvas.height / rect.height;
  const x0 = Math.max(0, Math.floor((box.left - margin - rect.left) * sx));
  const y0 = Math.max(0, Math.floor((box.top - margin - rect.top) * sy));
  const x1 = Math.min(canvas.width, Math.ceil((box.right + margin - rect.left) * sx));
  const y1 = Math.min(canvas.height, Math.ceil((box.bottom + margin - rect.top) * sy));
  if (x1 <= x0 || y1 <= y0) return false;
  const data = ctx.getImageData(x0, y0, x1 - x0, y1 - y0).data;
  for (let i = 3; i < data.length; i += 4) {
    if ((data[i] ?? 0) > 0) return true;
  }
  return false;
}

/** How long `sampleFrames` samples the page's frames for. */
export const SAMPLE_MS = 2_000;

/** rAF deltas over SAMPLE_MS in the browser: what the player feels, as the director's adapt loop sees it. */
export function sampleFrames(): Cypress.Chainable<number[]> {
  return cy.window().then(
    (win) =>
      new Cypress.Promise<number[]>((resolve) => {
        const deltas: number[] = [];
        const start = win.performance.now();
        let last = start;
        const tick = (): void => {
          const now = win.performance.now();
          deltas.push(now - last);
          last = now;
          if (now - start < SAMPLE_MS) win.requestAnimationFrame(tick);
          else resolve(deltas);
        };
        win.requestAnimationFrame(tick);
      }),
  );
}

export function mean(values: readonly number[]): number {
  return values.reduce((a, b) => a + b, 0) / Math.max(1, values.length);
}

/** Every Unit on the board, as the removals of `type` a wipe streams. */
export function removals(view: PlayerView, type: "destroyed" | "exiled"): GameEvent[] {
  return [...view.you.units, ...view.opponent.units].flatMap((u): GameEvent[] => {
    if (u === null) return [];
    return type === "destroyed"
      ? [{ type, instanceId: u.instanceId, defId: u.defId, owner: u.owner, controller: u.controller, attack: u.attack, maxHealth: u.maxHealth, killerId: null }]
      : [{ type, instanceId: u.instanceId, defId: u.defId, owner: u.owner }];
  });
}
