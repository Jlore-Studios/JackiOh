// R8394000: the Death and Durability icons (apps/web/src/cards/BoardMarks.tsx) laid out in a real browser. vitest proves
// which faces wear them (cards/keywordVisuals.test.tsx); what only a layout engine can say is measured here: at the
// board minion's zone sizes the Durability mark draws inside the face and clears every part, the summoning-sick zzz, the
// Vanilla stamp, the keyword chips, the name plate, the stats, the crest and the cost gem, on a unit that wears all of
// them, and on a face-up backrow card's compact face, where it stands with or without a Death icon beside it.
// R9491000: the Death icon is a skull on the card's bottom edge that hangs past it, over the Armor plate, covering no
// number and no name (nor does the plate, raised for the skull, cover the name), and painted past the face on a whole board (read off a screenshot: boxes cannot show clipping),
// over the next row's cards, and with nothing of a Flying face beside it.

import { CATALOG } from "@jackioh/cards";
import type { Keyword, UnitView } from "@jackioh/shared";
import { CardFace, MinionFace, faceModel } from "../../../apps/web/src/cards/index.ts";
import { writeCardSettings } from "../../../apps/web/src/cards/settings.ts";
import Game from "../../../apps/web/src/game/Game.tsx";
import { __resetSettingsForTests } from "../../../apps/web/src/settings/index.ts";
import { faceUpBackrow, fullBoardView, unit } from "../../../apps/web/src/test/fixtures.ts";
import { boxes, must, overlaps, rectOf } from "../../support/layout.ts";
import { CHANNEL_SLACK, PIXEL_DELTA_MIN, pixelAt, screenshot, type Point, type Shot } from "../../support/pixels.ts";

/** Unit boxes on the board (keyword-visuals.cy.tsx's). */
const SIZES = [
  { width: 43, height: 60 },
  { width: 58, height: 80 },
  { width: 81, height: 113 },
  { width: 120, height: 150 },
] as const;

/** A card that prints no full art, and Gary the Gambler, a full-art Unit (the art lies under every part). */
const DEFS = ["core-002", "core-004"] as const;

/** A backrow card, face-up. */
const BACKROW = "core-020";

/** Every part a mark must clear (the mark is `.board-marks`'s own children). */
const PARTS = [".cost-gem", ".cf-crest", ".card-name", ".stat-attack", ".stat-health", ".keywords .keyword", ".cf-sick", ".cf-vanilla", ".cf-states", ".cf-gem", ".cf-set", ".cf-element", ".card-type", ".card-text", ".cf-tags"] as const;

/** A sick, Vanilla unit with three chips, a Death ability, Durability and several attacks (R9659001): every mark a minion can wear at once. */
const BUSY: Partial<UnitView> = {
  keywords: [{ kind: "Poisonous" }, { kind: "Lifesteal" }, { kind: "Charge" }, { kind: "Durability", n: 3 }],
  sick: true,
  vanilla: true,
  hasDeath: true,
  attacks: { left: 6, of: 6 },
};

/** Sub-pixel rounding. */
const SLACK_PX = 0.5;

function Minion({ defId, width, height, over = BUSY, tag = "minion" }: { defId: string; width: number; height: number; over?: Partial<UnitView>; tag?: string }) {
  const u = unit("p1", { defId, attack: 3, health: 4, maxHealth: 4, ...over });
  const face = faceModel({ defId, def: CATALOG[defId], radiant: false, live: { attack: u.attack, health: u.health, maxHealth: u.maxHealth, keywords: u.keywords } });
  return (
    <div data-where={`${tag} ${defId} ${String(width)}x${String(height)}`} style={{ width, height, flex: "none", position: "relative" }}>
      <MinionFace face={face} unit={u} />
    </div>
  );
}

function Backrow({ width, height }: { width: number; height: number }) {
  const keywords: Keyword[] = [{ kind: "Durability", n: 2 }];
  const face = faceModel({ defId: BACKROW, def: CATALOG[BACKROW], radiant: false, live: { attack: 0, health: 0, maxHealth: 0, keywords } });
  return (
    <div data-where={`backrow ${String(width)}x${String(height)}`} style={{ width, height, flex: "none", position: "relative" }}>
      <CardFace face={face} layout="compact" worn onBoard />
    </div>
  );
}

function Faces() {
  return (
    <div style={{ display: "flex", flexWrap: "wrap", gap: 8, padding: 8, background: "#1b1f2b" }}>
      {SIZES.flatMap(({ width, height }) => [
        ...DEFS.map((defId) => <Minion key={`${defId}-${String(width)}`} defId={defId} width={width} height={height} />),
        ...DEFS.map((defId) => <Minion key={`twin-${defId}-${String(width)}`} defId={defId} width={width} height={height} over={{ ...BUSY, hasDeath: undefined }} tag="no-death" />),
        <Backrow key={`b-${String(width)}`} width={width} height={height} />,
      ])}
    </div>
  );
}

describe("R8394000 the Death and Durability icons on a board face", () => {
  beforeEach(() => {
    __resetSettingsForTests();
    cy.viewport(1000, 700);
  });

  it("R8394000 R9659001 the Durability and attacks marks draw inside the face and clear the zzz, the chips, the name, the stats, the crest and the gem at every board size", () => {
    cy.mount(<Faces />);
    cy.get("[data-where] .cf").should("have.length", SIZES.length * (2 * DEFS.length + 1));
    cy.document().should((doc) => {
      const problems: string[] = [];
      for (const cell of doc.querySelectorAll<HTMLElement>("[data-where]")) {
        const where = cell.getAttribute("data-where") ?? "?";
        const cf = cell.querySelector<HTMLElement>(".cf");
        if (cf === null) continue;
        const face = cf.getBoundingClientRect();
        const marks = boxes(cf, '.board-mark[data-mark="durability"]');
        const deaths = boxes(cf, '.board-mark[data-mark="death"]');
        // R9659001: the attacks left, on every unit here.
        const attacks = boxes(cf, '.board-mark[data-mark="attacks"]');
        if (attacks.length !== (where.startsWith("backrow") ? 0 : 1)) problems.push(`${where}: ${String(attacks.length)} attacks marks`);
        for (const count of attacks) for (const mark of [...marks, ...deaths]) if (overlaps(count, mark)) problems.push(`${where}: the attacks mark covers another`);
        if (where.startsWith("minion")) for (const selector of [".cf-sick", ".cf-vanilla", ".keywords .keyword"]) if (boxes(cf, selector).length === 0) problems.push(`${where}: no ${selector} to clear`);
        if (marks.length !== 1) problems.push(`${where}: ${String(marks.length)} Durability marks, wanted 1`);
        if (deaths.length !== (where.startsWith("minion") ? 1 : 0)) problems.push(`${where}: ${String(deaths.length)} Death marks`);
        for (const death of deaths) for (const mark of marks) if (overlaps(death, mark)) problems.push(`${where}: the marks overlap`);
        if (where.startsWith("no-death")) {
          // R9491000: the Durability mark is where it was: a Death icon beside it does not move it.
          const twin = must(doc.querySelector<HTMLElement>(`[data-where="${where.replace("no-death", "minion")}"] .cf`), `the unit with a Death icon, ${where}`);
          const [here] = marks;
          const [there] = boxes(twin, '.board-mark[data-mark="durability"]');
          if (here !== undefined && there !== undefined) {
            const beside = twin.getBoundingClientRect();
            if (Math.abs(here.left - face.left - (there.left - beside.left)) > SLACK_PX || Math.abs(here.top - face.top - (there.top - beside.top)) > SLACK_PX) problems.push(`${where}: the Durability mark moved with a Death icon`);
          }
        }
        for (const mark of [...marks, ...attacks]) {
          if (mark.left < face.left - SLACK_PX || mark.right > face.right + SLACK_PX || mark.top < face.top - SLACK_PX || mark.bottom > face.bottom + SLACK_PX) problems.push(`${where}: a mark outside the face`);
          for (const selector of PARTS) {
            for (const other of boxes(cf, selector)) if (overlaps(mark, other)) problems.push(`${where}: a mark ${String(Math.round(mark.top - face.top))}-${String(Math.round(mark.bottom - face.top))} covers ${selector} ${String(Math.round(other.top - face.top))}-${String(Math.round(other.bottom - face.top))} of ${String(Math.round(face.height))}`);
          }
        }
      }
      expect(problems).to.deep.equal([]);
    });
  });

  it("R9491000 the Death icon is centered, hangs below the card with most of it on it, and is larger than it was", () => {
    cy.mount(<Faces />);
    cy.get('[data-where] .board-mark[data-mark="death"]').should("have.length", SIZES.length * DEFS.length);
    cy.document().should((doc) => {
      const problems: string[] = [];
      for (const cell of doc.querySelectorAll<HTMLElement>('[data-where^="minion"]')) {
        const where = cell.getAttribute("data-where") ?? "?";
        const face = rectOf(must(cell.querySelector(".cf"), `a face, ${where}`));
        const skull = rectOf(must(cell.querySelector('.board-mark[data-mark="death"]'), `a skull, ${where}`));
        const off = (skull.left + skull.right) / 2 - (face.left + face.right) / 2;
        const hang = skull.bottom - face.bottom;
        if (Math.abs(off) > SLACK_PX) problems.push(`${where}: ${off.toFixed(1)}px off center`);
        if (hang < 1) problems.push(`${where}: it does not hang below the card (${hang.toFixed(1)}px)`);
        if (hang >= skull.height / 2) problems.push(`${where}: ${hang.toFixed(1)} of ${skull.height.toFixed(1)}px below the card, most of it should be on it`);
        // Today's was a pill one `max(7px, 8cqmin)` high and a quarter wider than that, its skull about half of it.
        const em = Math.max(7, 0.08 * Math.min(face.width, face.height));
        if (skull.width <= 1.25 * em || skull.height <= em) problems.push(`${where}: ${skull.width.toFixed(1)}x${skull.height.toFixed(1)}px is not larger than the old ${(1.25 * em).toFixed(1)}x${em.toFixed(1)}px`);
      }
      expect(problems).to.deep.equal([]);
    });
  });

  it("R9491000 it is over the Armor plate, which stays partly visible, and covers no number or name, nor does the plate cover the name", () => {
    writeCardSettings({ boardNames: "always" });
    // One- and two-digit attack, health and Armor, with a full-art unit (DEFS) whose name is a band at the foot.
    const variants: { name: string; over: Partial<UnitView> }[] = [
      { name: "small", over: { attack: 3, health: 4, maxHealth: 4, armor: 3 } },
      { name: "large", over: { attack: 10, health: 10, maxHealth: 12, armor: 12 } },
    ];
    cy.mount(
      <div style={{ display: "flex", flexWrap: "wrap", gap: 16, padding: 8, background: "#1b1f2b" }}>
        {SIZES.flatMap(({ width, height }) =>
          DEFS.flatMap((defId) =>
            variants.map(({ name, over }) => (
              <Minion key={`${defId}-${name}-${String(width)}`} tag={name} defId={defId} width={width} height={height} over={{ ...over, keywords: [{ kind: "Armor", n: over.armor ?? 0 }, { kind: "Poisonous" }, { kind: "Lifesteal" }, { kind: "Charge" }], hasDeath: true }} />
            )),
          ),
        )}
      </div>,
    );
    cy.get("[data-where] .stat-armor").should("have.length", SIZES.length * DEFS.length * variants.length);
    cy.document().should((doc) => {
      const problems: string[] = [];
      let overlapping = 0;
      /** The box of what an element prints, cut to the element's own box (a clamped name's runs past it). */
      const printed = (element: Element): DOMRect => {
        const range = doc.createRange();
        range.selectNodeContents(element);
        const text = range.getBoundingClientRect();
        const box = element.getBoundingClientRect();
        const left = Math.max(text.left, box.left);
        const top = Math.max(text.top, box.top);
        return new DOMRect(left, top, Math.min(text.right, box.right) - left, Math.min(text.bottom, box.bottom) - top);
      };
      for (const cell of doc.querySelectorAll<HTMLElement>("[data-where]")) {
        const where = cell.getAttribute("data-where") ?? "?";
        const skullElement = must(cell.querySelector<HTMLElement>('.board-mark[data-mark="death"]'), `a skull, ${where}`);
        const skull = rectOf(skullElement);
        for (const selector of [".stat-attack", ".stat-health", ".stat-armor", ".card-name"]) {
          if (overlaps(skull, printed(must(cell.querySelector(selector), `${selector}, ${where}`)))) problems.push(`${where}: the skull covers ${selector}'s text`);
        }
        const armorElement = must(cell.querySelector<HTMLElement>(".stat-armor"), `an Armor plate, ${where}`);
        const armor = rectOf(armorElement);
        // The plate is raised for the skull, so the name plate stands clear above it, and the chips clear of that.
        const name = must(cell.querySelector(".card-name"), `a name plate, ${where}`);
        if (overlaps(armor, printed(name))) problems.push(`${where}: the Armor plate covers the name's text`);
        if (overlaps(armor, rectOf(name))) problems.push(`${where}: the Armor plate covers the name plate`);
        for (const chip of boxes(cell, ".keywords .keyword")) if (overlaps(chip, rectOf(name))) problems.push(`${where}: a chip covers the name plate`);
        const width = Math.max(0, Math.min(skull.right, armor.right) - Math.max(skull.left, armor.left));
        const height = Math.max(0, Math.min(skull.bottom, armor.bottom) - Math.max(skull.top, armor.top));
        if (width * height > 0.6 * armor.width * armor.height) problems.push(`${where}: the skull hides most of the Armor plate`);
        if (width > 1 && height > 1) {
          overlapping += 1;
          // Hit testing follows paint order: let both take the point where they cross, and the skull is on top.
          skullElement.style.pointerEvents = "auto";
          armorElement.style.pointerEvents = "auto";
          const stack = doc.elementsFromPoint(Math.max(skull.left, armor.left) + width / 2, Math.max(skull.top, armor.top) + height / 2);
          const above = stack.findIndex((element) => skullElement.contains(element));
          const below = stack.indexOf(armorElement);
          if (above === -1 || below === -1 || above > below) problems.push(`${where}: the skull is not drawn above the Armor plate`);
        }
      }
      expect(problems).to.deep.equal([]);
      expect(overlapping, "faces whose skull overlaps the plate").to.be.greaterThan(0);
    });
  });
});

/**
 * The boards the hanging part is read on: a wide screen and a phone held upright. Each is no taller than the headless
 * window shows (about 633 px, cypress.config.ts `launchAtWindowSize`), or the screenshot would lay the board out again
 * at the window's height and its pixels would not be where the measured boxes are.
 */
const BOARDS = [
  { width: 1280, height: 620 },
  { width: 390, height: 620 },
] as const;

/** At least this share of the points sampled on the part past the face must show the skull. */
const PAINTED_SHARE_MIN = 0.6;

/** Both seats' units, every one in `position`, with a Death ability or without: your second is Radiant, so foiled. */
function boardView(position: "ATK" | "DEF", withDeath: boolean, over: Partial<UnitView> = {}) {
  const base = fullBoardView();
  const dressed = (units: typeof base.you.units): typeof base.you.units => units.map((each) => (each === null ? each : { ...each, position, hasDeath: withDeath ? (true as const) : undefined, ...over }));
  return { ...base, you: { ...base.you, units: dressed(base.you.units) }, opponent: { ...base.opponent, units: dressed(base.opponent.units) } };
}

/** Every zone of the board a Unit with a Death ability can stand in, a Flying one's backrow (R1081000) included, with one in each. */
function crowdedView() {
  const base = boardView("ATK", true);
  const flyers = (owner: "p1" | "p2") =>
    base.you.units.map((_, i) => {
      const bird = unit(owner, { instanceId: `bird-${owner}-${String(i)}`, defId: "core-004", keywords: [{ kind: "Flying" }], hasDeath: true });
      return faceUpBackrow(owner, { instanceId: bird.instanceId, defId: bird.defId, type: "Unit", unit: bird });
    });
  const locked = [true, false, false, false, false];
  return {
    ...base,
    you: { ...base.you, backrow: flyers("p1"), locks: { units: locked, backrow: locked } },
    opponent: { ...base.opponent, backrow: flyers("p2"), locks: { units: locked, backrow: locked } },
  };
}

/** The rows of a lane from the top of the screen down, as `data-side` and `data-row` name them. */
const ROWS = [
  ["opponent", "backrow"],
  ["opponent", "units"],
  ["you", "units"],
  ["you", "backrow"],
] as const;

/** How far onto the next row's card the order test hangs a skull: the hang itself fits the gap in a small window. */
const REACH_PX = 4;

/** The card-width shares beside the skull, clear of it on both sides, and how far past the card's edges they are read: short of the next row's card. */
const BESIDE = [
  [0.27, 0.36],
  [0.64, 0.73],
] as const;
const BESIDE_PX = 5;

/** The grid, a pixel apart, over the part of `skull` past the card's own bottom edge: the screen's left in DEF. */
function hanging(position: "ATK" | "DEF", face: DOMRect, skull: DOMRect): Point[] {
  const points: Point[] = [];
  if (position === "ATK") {
    for (let y = face.bottom + 1; y <= skull.bottom - 1; y += 1) for (let x = skull.left + skull.width * 0.3; x <= skull.right - skull.width * 0.3; x += 1) points.push({ x, y });
  } else {
    for (let x = skull.left + 1; x <= face.left - 1; x += 1) for (let y = skull.top + skull.height * 0.3; y <= skull.bottom - skull.height * 0.3; y += 1) points.push({ x, y });
  }
  return points;
}

describe("R9491000 the Death icon past the card's edge, on a whole board", () => {
  beforeEach(() => {
    __resetSettingsForTests();
    // Still pictures: a foil's sweep or a keyword's loop would differ between two shots by itself.
    cy.document().then((doc) => doc.documentElement.setAttribute("data-reduce-motion", "true"));
  });

  for (const board of BOARDS) {
    for (const position of ["ATK", "DEF"] as const) {
      const where = `${position} at ${String(board.width)}x${String(board.height)}`;
      it(`R9491000 the part past the edge is painted, for both seats, in ${where}`, () => {
        cy.viewport(board.width, board.height);
        const shots: Shot[] = [];
        const probes: { who: string; points: Point[] }[] = [];
        for (const hasDeath of [true, false]) {
          cy.mount(
            <div className="app-shell app-shell--wide">
              <Game view={boardView(position, hasDeath)} legal={[]} onAction={() => undefined} />
            </div>,
          );
          cy.get('[data-testid="board"] .field .card[data-death-mark]').should("have.length", hasDeath ? 10 : 0);
          cy.document().should((doc) => {
            expect([...doc.images].every((image) => image.complete), "the art has loaded").to.eq(true);
          });
          // Two frames, so the shot shows this mount and not the one before it.
          cy.window().then((win) => new Cypress.Promise<void>((done) => win.requestAnimationFrame(() => win.requestAnimationFrame(() => done()))));
          screenshot(`death-mark-${where.replaceAll(" ", "-")}-${hasDeath ? "with" : "without"}`).then((shot) => {
            shots.push(shot);
          });
          if (hasDeath) {
            cy.document().then((doc) => {
              for (const zone of doc.querySelectorAll<HTMLElement>('[data-testid="board"] .zone[data-row="units"]')) {
                const who = `${zone.getAttribute("data-side") ?? "?"} lane ${zone.getAttribute("data-lane") ?? "?"}`;
                const face = rectOf(must(zone.querySelector(":scope > .card .cf"), `a face, ${who}`));
                const skull = rectOf(must(zone.querySelector(':scope > .card [data-mark="death"]'), `a skull, ${who}`));
                probes.push({ who, points: hanging(position, face, skull) });
              }
            });
          }
        }
        cy.then(() => {
          const [withIcon, without] = shots as [Shot, Shot];
          expect(probes, "ten units").to.have.length(10);
          for (const { who, points } of probes) {
            expect(points.length, `points past the edge, ${who} in ${where}`).to.be.greaterThan(0);
            const painted = points.filter((point) => {
              const one = pixelAt(withIcon, point);
              const two = pixelAt(without, point);
              expect(one[0], `a point inside the shot, ${who} in ${where}`).to.be.at.least(0);
              return one.some((channel, i) => Math.abs(channel - (two[i] ?? -1)) >= PIXEL_DELTA_MIN);
            });
            expect(painted.length / points.length, `the skull past the edge, ${who} in ${where}`).to.be.at.least(PAINTED_SHARE_MIN);
          }
        });
      });
    }
  }

  for (const board of BOARDS) {
    it(`R9491000 no card of the next row covers a skull, a facing Death unit's and a Flying one's in the backrow included, and a padlock stays on top, at ${String(board.width)}x${String(board.height)}`, () => {
      cy.viewport(board.width, board.height);
      cy.mount(
        <div className="app-shell app-shell--wide">
          <Game view={crowdedView()} legal={[]} onAction={() => undefined} />
        </div>,
      );
      cy.get('[data-testid="board"] .zone > .card[data-death-mark]').should("have.length", 20);
      cy.document().then((doc) => {
        const problems: string[] = [];
        for (let lane = 1; lane <= 5; lane += 1) {
          const zones = ROWS.map(([side, row]) => must(doc.querySelector<HTMLElement>(`[data-testid="board"] .zone[data-side="${side}"][data-row="${row}"][data-lane="${String(lane)}"]`), `${side} ${row} ${String(lane)}`));
          for (const [i, zone] of zones.entries()) {
            const who = `${ROWS[i]?.join(" ") ?? "?"} lane ${String(lane)}`;
            if (lane === 1) {
              const lock = must(zone.querySelector<SVGElement>(":scope > .zone-lock"), `a padlock, ${who}`);
              const at = lock.getBoundingClientRect();
              // Hit testing follows paint order, so the padlock takes the point for the check only.
              lock.style.pointerEvents = "all";
              const standing = must(zone.querySelector(":scope > .card"), `a card, ${who}`);
              const pile = doc.elementsFromPoint(at.left + at.width / 2, at.top + at.height * 0.7);
              const lockAt = pile.findIndex((element) => lock.contains(element));
              const cardAt = pile.findIndex((element) => standing.contains(element));
              if (lockAt === -1 || (cardAt !== -1 && cardAt < lockAt)) problems.push(`${who}: the card covers the padlock`);
              lock.style.pointerEvents = "";
            }
            const below = zones[i + 1]?.querySelector<HTMLElement>(":scope > .card");
            if (below === undefined || below === null) continue;
            const skull = must(zone.querySelector<HTMLElement>(':scope > .card [data-mark="death"]'), `a skull, ${who}`);
            const edge = below.getBoundingClientRect().top + REACH_PX;
            skull.style.pointerEvents = "auto";
            skull.style.marginBottom = `${String(skull.getBoundingClientRect().bottom - edge - REACH_PX)}px`;
            const box = skull.getBoundingClientRect();
            const stack = doc.elementsFromPoint(box.left + box.width / 2, edge);
            const above = stack.findIndex((element) => skull.contains(element));
            const under = stack.findIndex((element) => below.contains(element));
            if (under === -1) problems.push(`${who}: the point is not on the next row's card`);
            if (above === -1 || above > under) problems.push(`${who}: the next row's card covers the skull`);
            skull.style.pointerEvents = "";
            skull.style.marginBottom = "";
          }
        }
        expect(problems).to.deep.equal([]);
      });
    });
  }

  it("R9491000 a Flying unit's face paints nothing past its card but the skull, which stays on the card's edge", () => {
    cy.viewport(1280, 620);
    // Only with motion on does a Flying face hover and cast a shadow.
    cy.document().then((doc) => doc.documentElement.removeAttribute("data-reduce-motion"));
    const shots: Shot[] = [];
    const probes: { who: string; points: Point[] }[] = [];
    const greyed: string[] = [];
    for (const hasDeath of [true, false]) {
      cy.mount(
        <div className="app-shell app-shell--wide">
          <Game view={boardView("ATK", hasDeath, { keywords: [{ kind: "Flying" }], radiant: false })} legal={[]} onAction={() => undefined} />
        </div>,
      );
      cy.get('[data-testid="board"] .field .card[data-death-mark]').should("have.length", hasDeath ? 10 : 0);
      cy.document().should((doc) => {
        expect([...doc.images].every((image) => image.complete), "the art has loaded").to.eq(true);
      });
      cy.window().then((win) => new Cypress.Promise<void>((done) => win.requestAnimationFrame(() => win.requestAnimationFrame(() => done()))));
      // Lane 5 of the fixture holds a unit that cannot act, whose grey is a filter too.
      cy.get('[data-testid="board"] .zone[data-side="you"][data-row="units"][data-lane="5"] > .card .cf').then(([cf]) => {
        greyed.push(getComputedStyle(must(cf, "the spent unit's face")).filter);
      });
      screenshot(`death-mark-flying-${hasDeath ? "with" : "without"}`, { freeze: true }).then((shot) => {
        shots.push(shot);
      });
      if (hasDeath) {
        cy.document().then((doc) => {
          for (const zone of doc.querySelectorAll<HTMLElement>('[data-testid="board"] .zone[data-row="units"]')) {
            const who = `${zone.getAttribute("data-side") ?? "?"} lane ${zone.getAttribute("data-lane") ?? "?"}`;
            const card = rectOf(must(zone.querySelector(":scope > .card"), `a card, ${who}`));
            const face = rectOf(must(zone.querySelector(":scope > .card .cf"), `a face, ${who}`));
            const skull = rectOf(must(zone.querySelector(':scope > .card [data-mark="death"]'), `a skull, ${who}`));
            expect(face.top, `the face hovers, ${who}`).to.be.lessThan(card.top - 1);
            expect(skull.bottom - card.bottom, `the hang below the card, ${who}`).to.be.within(1, skull.height / 2);
            const points: Point[] = [];
            for (const [from, to] of BESIDE) {
              for (let x = card.left + card.width * from; x <= card.left + card.width * to; x += 1) {
                for (let d = 1; d <= BESIDE_PX; d += 1) points.push({ x, y: card.top - 1 - d }, { x, y: card.bottom + d });
              }
            }
            probes.push({ who, points });
          }
        });
      }
    }
    cy.then(() => {
      const [withIcon, without] = shots as [Shot, Shot];
      expect(probes, "ten units").to.have.length(10);
      expect(greyed[0], "a spent unit's grey, with the Death icon").to.eq(greyed[1]).and.to.contain("saturate");
      const problems: string[] = [];
      for (const { who, points } of probes) {
        const changed = points.filter((point) => {
          const two = pixelAt(without, point);
          // More than the faint edge of a raised card's own shadow on the next zone's border.
          return pixelAt(withIcon, point).some((channel, i) => Math.abs(channel - (two[i] ?? -1)) > CHANNEL_SLACK);
        });
        for (const point of changed) problems.push(`${who}: ${point.x.toFixed(1)},${point.y.toFixed(1)} is ${pixelAt(withIcon, point).join(" ")}, not ${pixelAt(without, point).join(" ")}`);
      }
      expect(problems, "points painted past the card beside the skull").to.deep.equal([]);
    });
  });
});
