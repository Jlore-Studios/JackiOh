// R2787000: Field Spells' auras over a real board. Two stand at once over the zones they cover and light
// the aura canvas; four on a phone keep within their share of the phone's particle cap and the frame budget.
// R7602000: no aura paints a fill over its box: no tint layer, the edge resting at a hairline.
// R9199000: The Gauntlet's boundary spans exactly the unit zones it traps, its line in the gap around them.
// Run: E2E_COMPONENT_PORT=5282 pnpm --dir e2e test:component --spec cypress/component/aura-layer.cy.tsx

import { AURA_BOUNDARY_LINE_PX, AURA_EDGE_REST_OPACITY, AURA_PARTICLE_SHARE, FX_ADAPT_SLOW_FACTOR, FX_ADAPT_SLOW_MS, FX_PARTICLE_CAP_MOBILE } from "../../../apps/web/src/fx/constants.ts";
import { auraLookSpec } from "../../../apps/web/src/fx/aura/looks.ts";
import Game from "../../../apps/web/src/game/Game.tsx";
import { faceUpBackrow, fullBoardView } from "../../../apps/web/src/test/fixtures.ts";
import { GAUNTLET_LANES } from "../../../apps/web/src/wire/engineConfig.ts";
import { evidenceShot, SHOTS } from "../../support/evidence.ts";
import { overlaps } from "../../support/layout.ts";

type PlayerView = ReturnType<typeof fullBoardView>;
type Seat = PlayerView["you"];

const LAYER = '[data-testid="aura-layer"]';
const CANVAS = '[data-testid="aura-canvas"]';
const AURA = ".aura";
/** The rAF intervals the frame check averages. */
const FRAMES = 90;
/** How far an aura's box may sit from the zones it covers (sub-pixel layout). */
const NEAR_PX = 1;
const FRAMES_TIMEOUT_MS = 10_000;

const noop = (): void => undefined;

/** `fields` (lane → defId) put face-up in a seat's backrow, over whatever stood there. */
function place(seat: Seat, fields: Readonly<Record<number, string>>): Seat {
  return {
    ...seat,
    backrow: seat.backrow.map((slot, index) => {
      const defId = fields[index + 1];
      return defId === undefined ? slot : faceUpBackrow(seat.player, { defId, type: "Field Spell" });
    }),
  };
}

function boardWith(you: Readonly<Record<number, string>>, opponent: Readonly<Record<number, string>>): PlayerView {
  const view = fullBoardView();
  return { ...view, you: place(view.you, you), opponent: place(view.opponent, opponent) };
}

/** The box spanning every zone whose testid starts with `prefix`. */
function zonesBox(doc: Document, prefix: string): DOMRect {
  const rects = [...doc.querySelectorAll(`[data-testid^="${prefix}"]`)].map((zone) => zone.getBoundingClientRect());
  expect(rects.length, `zones ${prefix}*`).to.be.greaterThan(0);
  const left = Math.min(...rects.map((rect) => rect.left));
  const top = Math.min(...rects.map((rect) => rect.top));
  const right = Math.max(...rects.map((rect) => rect.right));
  const bottom = Math.max(...rects.map((rect) => rect.bottom));
  return new DOMRect(left, top, right - left, bottom - top);
}

function expectCovers(aura: Element, box: DOMRect, what: string): void {
  const rect = aura.getBoundingClientRect();
  expect(rect.left, `${what}: left`).to.be.closeTo(box.left, NEAR_PX);
  expect(rect.top, `${what}: top`).to.be.closeTo(box.top, NEAR_PX);
  expect(rect.width, `${what}: width`).to.be.closeTo(box.width, NEAR_PX);
  expect(rect.height, `${what}: height`).to.be.closeTo(box.height, NEAR_PX);
}

function anyLit(canvas: HTMLCanvasElement): boolean {
  const ctx = canvas.getContext("2d");
  if (ctx === null || canvas.width === 0 || canvas.height === 0) return false;
  const data = ctx.getImageData(0, 0, canvas.width, canvas.height).data;
  for (let i = 3; i < data.length; i += 4) {
    if ((data[i] ?? 0) > 0) return true;
  }
  return false;
}

/** The next FRAMES intervals between animation frames, in ms. */
function frameIntervals(win: Window): Promise<number[]> {
  return new Promise((resolve) => {
    const stamps: number[] = [];
    const tick = (t: number): void => {
      stamps.push(t);
      if (stamps.length > FRAMES) resolve(stamps.slice(1).map((stamp, i) => stamp - (stamps[i] ?? stamp)));
      else win.requestAnimationFrame(tick);
    };
    win.requestAnimationFrame(tick);
  });
}

describe("R2787000 auras over a real board", () => {
  it("R2787000 two auras stand at once over the zones they cover and light the canvas", () => {
    cy.viewport(1280, 720);
    const view = boardWith({ 1: "core-046" }, { 3: "core-014" });
    cy.mount(
      <div className="app-shell app-shell--wide">
        <Game view={view} legal={[]} onAction={noop} />
      </div>,
    );
    cy.get(LAYER).should("have.attr", "data-aura", "on");
    cy.get(AURA).should("have.length", 2);
    cy.get(`${AURA}[data-aura-look="void"]`).should("have.attr", "data-aura-scope", "board").and("have.attr", "data-aura-phase", "standing");
    cy.get(`${AURA}[data-aura-look="storm"]`).should("have.attr", "data-aura-scope", "side").and("have.attr", "data-aura-phase", "standing");
    cy.document().should((doc) => {
      const board = doc.querySelector(`${AURA}[data-aura-look="void"]`);
      const side = doc.querySelector(`${AURA}[data-aura-look="storm"]`);
      expect(board, "Suppressive Aura's aura").to.not.eq(null);
      expect(side, "Jlockeed's Weapons' aura").to.not.eq(null);
      if (board === null || side === null) return;
      expectCovers(board, zonesBox(doc, "zone-"), "the board aura spans every zone");
      expectCovers(side, zonesBox(doc, "zone-opponent-"), "the side aura spans the opponent's zones");
    });
    cy.get(CANVAS).should(($canvas) => {
      expect(anyLit($canvas[0] as HTMLCanvasElement), "a lit pixel on the aura canvas").to.eq(true);
    });
    cy.document().should((doc) => {
      expect(doc.documentElement.scrollWidth, "the auras add no scrollable width").to.be.at.most(doc.defaultView?.innerWidth ?? 0);
      expect(doc.querySelector(LAYER)?.innerHTML ?? "", "no definition on the page").not.to.match(/core-\d{3}/);
    });
    // R7602000: no tint layer on any aura, and the edge rests at the hairline until a pulse fires.
    cy.get(AURA).should(($auras) => {
      for (const aura of $auras) {
        const el = aura as HTMLElement;
        expect(el.style.getPropertyValue("--aura-tint"), "no tint var").to.eq("");
        expect(el.hasAttribute("data-aura-pulse"), "pulse wiring").to.eq(true);
      }
    });
    // The two auras on the board: Suppressive Aura's void and Jlockeed's Weapons' storm.
    const peak = Math.max(auraLookSpec("void").edge, auraLookSpec("storm").edge);
    cy.get(AURA).then(($auras) => {
      for (const aura of $auras) {
        const el = aura as HTMLElement;
        const edge = Number(el.style.getPropertyValue("--aura-edge"));
        expect(edge, "the edge rests at the hairline or flares on a pulse").to.be.at.most(peak);
        expect(edge, "the edge rests at the hairline or flares on a pulse").to.be.at.least(AURA_EDGE_REST_OPACITY);
      }
    });
    cy.document().then((doc) => {
      for (const aura of doc.querySelectorAll(AURA)) {
        // No tint layer paints a fill over the box: the ::before is gone.
        const before = doc.defaultView?.getComputedStyle(aura, "::before");
        expect(before?.getPropertyValue("background-image"), "no fill layer").to.eq("none");
      }
    });
  });

  it("R2787000 four auras at the phone's particle cap stay within the frame budget", () => {
    cy.viewport(390, 844);
    const view = boardWith({ 1: "classicplus-034", 2: "stinkyscape-155" }, { 4: "stinkyscape-046", 5: "traininggrounds-019" });
    cy.mount(
      <div className="app-shell">
        <Game view={view} legal={[]} onAction={noop} />
      </div>,
    );
    cy.get(AURA).should("have.length", 4);
    cy.get(LAYER).should(($layer) => {
      const motes = Number($layer.attr("data-aura-motes"));
      expect(motes, "motes drawn").to.be.greaterThan(0);
      expect(motes, "within the auras' share of the phone's cap").to.be.at.most(Math.floor(AURA_PARTICLE_SHARE * FX_PARTICLE_CAP_MOBILE));
    });
    cy.get(CANVAS).should(($canvas) => {
      expect(anyLit($canvas[0] as HTMLCanvasElement), "a lit pixel on the aura canvas").to.eq(true);
    });
    cy.window().then((win) => {
      cy.wrap(frameIntervals(win), { timeout: FRAMES_TIMEOUT_MS }).then((intervals) => {
        const list = intervals as number[];
        expect(list).to.have.length(FRAMES);
        const mean = list.reduce((sum, ms) => sum + ms, 0) / list.length;
        const budget = Math.max(FX_ADAPT_SLOW_MS, Math.min(...list) * FX_ADAPT_SLOW_FACTOR);
        expect(mean, `the mean of ${String(FRAMES)} frame intervals`).to.be.at.most(budget);
      });
    });
  });
});

const ARENA = '[data-testid="aura-arena"]';
/** The lanes of the board (§3.1). */
const BOARD_LANES = [1, 2, 3, 4, 5] as const;
const SIZES = [
  { label: "desktop", width: 1280, height: 720, shell: "app-shell app-shell--wide" },
  { label: "phone", width: 390, height: 844, shell: "app-shell" },
] as const;

function zoneRect(doc: Document, side: "you" | "opponent", row: "units" | "backrow", lane: number): DOMRect {
  const zone = doc.querySelector(`[data-testid="zone-${side}-${row}-${String(lane)}"]`);
  expect(zone, `zone-${side}-${row}-${String(lane)}`).to.not.eq(null);
  return (zone as Element).getBoundingClientRect();
}

/** `rect` grown by `by` px a side. */
function grown(rect: DOMRect, by: number): DOMRect {
  return new DOMRect(rect.left - by, rect.top - by, rect.width + 2 * by, rect.height + 2 * by);
}

function mountGauntlet(size: (typeof SIZES)[number]): void {
  cy.viewport(size.width, size.height);
  const view = boardWith({ 1: "stinkyscape-157" }, {});
  cy.mount(
    <div className={size.shell}>
      <Game view={view} legal={[]} onAction={noop} />
    </div>,
  );
  cy.get(ARENA).should("have.attr", "data-aura-scope", "arena").and("have.attr", "data-aura-phase", "standing");
}

describe("R9199000 The Gauntlet's boundary over a real board", () => {
  for (const size of SIZES) {
    it(`R9199000 the boundary spans exactly the middle six unit zones (${size.label})`, () => {
      mountGauntlet(size);
      cy.document().should((doc) => {
        const arena = doc.querySelector(ARENA) as Element;
        const sides = ["you", "opponent"] as const;
        const inside = sides.flatMap((side) => GAUNTLET_LANES.map((lane) => zoneRect(doc, side, "units", lane)));
        const left = Math.min(...inside.map((rect) => rect.left));
        const top = Math.min(...inside.map((rect) => rect.top));
        const box = new DOMRect(left, top, Math.max(...inside.map((rect) => rect.right)) - left, Math.max(...inside.map((rect) => rect.bottom)) - top);
        expectCovers(arena, box, "the middle six unit zones");

        // Not the box nor the line outside it reaches a zone of another lane, or a backrow zone.
        const rect = arena.getBoundingClientRect();
        const reach = grown(rect, AURA_BOUNDARY_LINE_PX);
        for (const side of sides) {
          for (const lane of BOARD_LANES) {
            if (!(GAUNTLET_LANES as readonly number[]).includes(lane)) {
              expect(overlaps(reach, zoneRect(doc, side, "units", lane)), `${side} units ${String(lane)}`).to.eq(false);
            }
            expect(overlaps(reach, zoneRect(doc, side, "backrow", lane)), `${side} backrow ${String(lane)}`).to.eq(false);
          }
        }

        // One crisp line outside the box: no glow inward or outward, no fill.
        const line = doc.defaultView?.getComputedStyle(arena, "::after");
        expect([line?.outlineStyle, line?.outlineWidth, line?.outlineOffset]).to.deep.eq(["solid", `${String(AURA_BOUNDARY_LINE_PX)}px`, "0px"]);
        expect(line?.boxShadow).to.eq("none");

        // Clicks and drags pass through it, on the line and inside it.
        const off = AURA_BOUNDARY_LINE_PX / 2;
        for (const along of [0.1, 0.5, 0.9]) {
          const x = rect.left + rect.width * along;
          const y = rect.top + rect.height * along;
          for (const [px, py] of [
            [x, rect.top - off],
            [x, rect.bottom + off],
            [rect.left - off, y],
            [rect.right + off, y],
            [x, y],
          ] as const) {
            expect(doc.elementFromPoint(px, py)?.closest(".aura-layer") ?? null, `at ${String(px)}, ${String(py)}`).to.eq(null);
          }
        }
      });
      cy.get(CANVAS).should(($canvas) => {
        expect(anyLit($canvas[0] as HTMLCanvasElement), "a lit pixel on the aura canvas").to.eq(true);
      });
    });

    if (SHOTS) {
      it(`R9199000 picture: the board with The Gauntlet out (${size.label})`, () => {
        mountGauntlet(size);
        // Standing, with its energy drawn.
        cy.get(CANVAS).should(($canvas) => {
          expect(anyLit($canvas[0] as HTMLCanvasElement), "a lit pixel on the aura canvas").to.eq(true);
        });
        evidenceShot(`9199-gauntlet-${size.label}`, { capture: "viewport", overwrite: true });
      });
    }
  }
});
