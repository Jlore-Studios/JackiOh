// #8946: a tap on the dungeon map goes to the node tapped. jsdom lays nothing out, so this mounts the run's
// screen in a browser, with the tavern's and the map's sheets, on a map whose first rows fill all seven
// columns under long enemy names, and asks the browser which node each point of each badge reaches.

import type { RunContent, RunNode, RunNodeKind, RunState } from "@jackioh/run";

import { EMPTY_RUN_STATS } from "../../../apps/web/src/dungeon/emptyStats.ts";
import { RunScreen } from "../../../apps/web/src/dungeon/map/RunScreen.tsx";
import { dungeonMapTestid } from "../../../apps/web/src/dungeon/map/testids.ts";
import type { Dungeon } from "../../../apps/web/src/dungeon/store.ts";
import { emulateTouch } from "../../support/hitAreas.ts";
import { ts } from "../../support/testids.ts";

const SIZES = [
  { label: "a 360x740 phone under a finger", width: 360, height: 740, touch: true },
  { label: "a 1440x900 desktop", width: 1440, height: 900, touch: false },
] as const;

type Size = (typeof SIZES)[number];

/** Seven, as `RUN_MAP_COLUMNS` (crates/run/src/config.rs). */
const COLUMNS = [0, 1, 2, 3, 4, 5, 6];
/** The smallest tap target each way, `--hit-min`. */
const HIT_MIN_PX = 44;
/** px between the points asked of a badge's circle. */
const GRID_PX = 2;
/** Subpixel rounding between two boxes that start on the same line. */
const EDGE_SLACK_PX = 0.5;
/** An open tip is a few words a line, not one. */
const TIP_MIN_PX = 120;

/** A 13-letter enemy name, the longest word a phone's caption had to hold. */
const ENEMY = "Hallucination";

const NODES = '[data-testid^="dungeon-run-map-node-"]';
const CAPTIONS = ":scope > span:not(.dungeon-run-map__badge, .dungeon-run-map__tip)";
/** A phone's scrollbars lie over the page and take no width; a desktop Chrome's would. */
const OVERLAY_SCROLLBARS = "* { scrollbar-width: none; }";

const CONTENT: RunContent = { pool: [], starterAccess: [], enemies: [], passives: [], events: [], curses: [] };

function node(kind: RunNodeKind, column: number): RunNode {
  const fights = kind === "fight" || kind === "elite" || kind === "ghost" || kind === "miniBoss";
  return {
    kind,
    enemy: fights ? { id: `enemy-${String(column)}`, name: ENEMY, tier: 1, deck: [], artifacts: [] } : null,
    event: null,
    artifact: null,
    column,
    next: [0],
  };
}

/** The second row's outer columns hold enemies, so their tips are the long ones. */
const SECOND_ROW: RunNodeKind[] = ["ghost", "elite", "campfire", "event", "shrine", "fight", "elite"];

/** Before the first step: the whole first row is live, and every other node only opens its details. */
const RUN: RunState = {
  seed: "ABCDEF",
  rngCursor: 0,
  map: [
    COLUMNS.map((column) => node("fight", column)),
    SECOND_ROW.map((kind, column) => node(kind, column)),
    [node("miniBoss", 3)],
  ],
  row: null,
  col: 0,
  hp: 20,
  maxHpBonus: 0,
  deck: [],
  artifacts: [],
  blessings: [],
  curses: [],
  coins: 0,
  tickets: 0,
  extractedCards: [],
  extractedArtifacts: [],
  phase: { phase: "map" },
  stats: EMPTY_RUN_STATS,
};

/** The run past a first step onto `col`, standing on that fight. */
function steppedOnto(col: number): Dungeon {
  return { ...DUNGEON, run: { ...RUN, row: 0, col }, trail: [col] };
}

const DUNGEON = {
  content: CONTENT,
  run: RUN,
  trail: [],
  elapsedMs: null,
  resumedAt: null,
  timeMs: null,
  act: () => null,
  abandon: () => undefined,
} as unknown as Dungeon;

function mountMap(size: Size, dungeon: Dungeon = DUNGEON): void {
  emulateTouch(size.touch);
  cy.viewport(size.width, size.height);
  cy.mount(
    <>
      {size.touch ? <style>{OVERLAY_SCROLLBARS}</style> : null}
      <RunScreen dungeon={dungeon} />
    </>,
  );
  cy.get(ts(dungeonMapTestid.mapGraph)).should("be.visible");
  cy.window().should((win) => {
    expect([win.innerWidth, win.innerHeight], "the viewport asked for").to.deep.eq([size.width, size.height]);
    expect(win.matchMedia("(pointer: coarse)").matches, "under a finger").to.eq(size.touch);
  });
}

function nodesOf(doc: Document): HTMLElement[] {
  return Array.from(doc.querySelectorAll<HTMLElement>(NODES));
}

function badgeOf(button: HTMLElement): HTMLElement {
  const badge = button.querySelector<HTMLElement>(".dungeon-run-map__badge");
  if (badge === null) throw new Error("a node with no badge");
  return badge;
}

/** Every point of `button`'s badge circle, its centre included, that reaches anything but `button`. */
function strays(doc: Document, button: HTMLElement): string[] {
  // `elementFromPoint` reads the viewport alone.
  button.scrollIntoView({ block: "center", inline: "nearest" });
  const badge = badgeOf(button);
  const box = badge.getBoundingClientRect();
  // The drawn centre, and the laid-out radius: a live badge's pulse scales it about that centre.
  const x = box.left + box.width / 2;
  const y = box.top + box.height / 2;
  const radius = badge.offsetWidth / 2;
  const reach = Math.floor((radius - 1) / GRID_PX) * GRID_PX;
  const found: string[] = [];
  for (let dx = -reach; dx <= reach; dx += GRID_PX) {
    for (let dy = -reach; dy <= reach; dy += GRID_PX) {
      if (Math.hypot(dx, dy) > radius - 1) continue;
      const hit = doc.elementFromPoint(x + dx, y + dy)?.closest("button");
      if (hit === button) continue;
      const other = hit?.getAttribute("data-testid") ?? "no node";
      found.push(`${button.getAttribute("data-testid") ?? ""} at ${String(dx)},${String(dy)} reaches ${other}`);
    }
  }
  return found;
}

/** Every pair of captions, from two different nodes, that share any area. */
function overprints(doc: Document): string[] {
  const captions = nodesOf(doc).flatMap((button) =>
    Array.from(button.querySelectorAll<HTMLElement>(CAPTIONS), (caption) => ({
      button,
      name: `${button.getAttribute("data-testid") ?? ""} "${caption.textContent}"`,
      box: caption.getBoundingClientRect(),
    })),
  );
  return captions.flatMap((a, index) =>
    captions
      .slice(index + 1)
      .filter(
        (b) =>
          a.button !== b.button &&
          Math.min(a.box.right, b.box.right) - Math.max(a.box.left, b.box.left) > EDGE_SLACK_PX &&
          Math.min(a.box.bottom, b.box.bottom) - Math.max(a.box.top, b.box.top) > EDGE_SLACK_PX,
      )
      .map((b) => `${a.name} over ${b.name}`),
  );
}

function scrollBox(doc: Document): HTMLElement {
  const box = doc.querySelector<HTMLElement>(".dungeon-run-map__scroll");
  if (box === null) throw new Error("no map scroll box");
  return box;
}

/** That `element` is not cut off at either side of the map's scroll box. */
function expectAcross(element: HTMLElement, box: DOMRect, name: string): void {
  const { left, right } = element.getBoundingClientRect();
  expect(left, `${name}'s left edge`).to.be.at.least(box.left - EDGE_SLACK_PX);
  expect(right, `${name}'s right edge`).to.be.at.most(box.right + EDGE_SLACK_PX);
}

for (const size of SIZES) {
  describe(`#8946 the dungeon map on ${size.label}`, () => {
    beforeEach(() => {
      mountMap(size);
    });

    afterEach(() => {
      emulateTouch(false);
    });

    it("#8946 every point inside a badge's circle, its centre included, reaches its own node", () => {
      cy.document().should((doc) => {
        const nodes = nodesOf(doc);
        expect(nodes).to.have.length(COLUMNS.length + SECOND_ROW.length + 1);
        expect(nodes.flatMap((button) => strays(doc, button))).to.deep.eq([]);
      });
    });

    it("#8946 each node's hit area is at least 44 px each way", () => {
      cy.document().should((doc) => {
        for (const button of nodesOf(doc)) {
          const { width, height } = button.getBoundingClientRect();
          expect(width, "width").to.be.at.least(HIT_MIN_PX - EDGE_SLACK_PX);
          expect(height, "height").to.be.at.least(HIT_MIN_PX - EDGE_SLACK_PX);
        }
      });
    });

    it("#8946 neighbouring captions do not overlap", () => {
      cy.document().should((doc) => {
        expect(doc.querySelectorAll(".dungeon-run-map__enemy").length, "enemy names drawn").to.be.greaterThan(COLUMNS.length);
        expect(overprints(doc)).to.deep.eq([]);
      });
    });

    it("#8946 the map fits with no sideways scroll", () => {
      cy.document().should((doc) => {
        const scroll = scrollBox(doc);
        expect(scroll.scrollWidth, "the map's own width").to.be.at.most(scroll.clientWidth);
        expect(doc.documentElement.scrollWidth, "the page's width").to.be.at.most(size.width);
        // The box hides what runs past its sides, so every node and caption is measured against it too.
        const box = scroll.getBoundingClientRect();
        for (const button of nodesOf(doc)) {
          const name = button.getAttribute("data-testid") ?? "";
          expectAcross(button, box, name);
          for (const caption of button.querySelectorAll<HTMLElement>(CAPTIONS)) expectAcross(caption, box, `${name}'s caption`);
        }
      });
    });

    it("#8946 the node stood on is scrolled into view with the captions under it", () => {
      mountMap(size, steppedOnto(2));
      cy.get(ts(dungeonMapTestid.mapCurrent)).should(($current) => {
        const current = $current[0];
        if (current === undefined) throw new Error("no current node");
        const box = scrollBox(current.ownerDocument).getBoundingClientRect();
        expect(current.getBoundingClientRect().bottom, "its last caption's foot").to.be.at.most(box.bottom + EDGE_SLACK_PX);
      });
    });

    it("#8946 an outer column's open tip lies inside the map's scroll box", () => {
      for (const col of [0, 1, 5, 6]) {
        cy.get(ts(dungeonMapTestid.mapNode(1, col))).click();
        cy.get(ts(dungeonMapTestid.mapTip(1, col))).should(($tip) => {
          const tip = $tip[0];
          if (tip === undefined) throw new Error("no tip");
          expect(tip.textContent).to.contain(`${ENEMY} · Tier 1`);
          expect(tip.offsetWidth, "the tip's width").to.be.at.least(TIP_MIN_PX);
          expectAcross(tip, scrollBox(tip.ownerDocument).getBoundingClientRect(), `column ${String(col)}'s tip`);
        });
      }
    });
  });
}
