// R438: MinionFace keyword treatments, laid out in a browser at board sizes.
// The stylesheet test covers DOM and CSS; this, legibility, overlap, animation and reduced motion.

import { CATALOG } from "@jackioh/cards";
import { KEYWORD_KINDS, type Keyword, type KeywordKind, type UnitView } from "@jackioh/shared";
import { isFullArtCard } from "../../../apps/web/src/cards/fullArt.ts";
import { MinionFace, faceModel } from "../../../apps/web/src/cards/index.ts";
import { AMBIENT_MAX, KEYWORD_VISUALS } from "../../../apps/web/src/cards/keywordVisuals.ts";
import { CARD_SETTINGS_DEFAULTS, writeCardSettings } from "../../../apps/web/src/cards/settings.ts";
import { writeSettings, __resetSettingsForTests } from "../../../apps/web/src/settings/index.ts";
import { unit } from "../../../apps/web/src/test/fixtures.ts";

const SHOTS = ["1", "true"].includes(String(Cypress.expose("shots") ?? ""));

/** Unit boxes on the board (board.css `--card-h`, the zone's 5:7-ish shape). */
const SIZES = [
  { label: "desktop", width: 43, height: 60 },
  { label: "tablet", width: 58, height: 80 },
  { label: "large", width: 81, height: 113 },
] as const;

/** A glyph disc's floor (keywords.css `--kw-glyph`). */
const GLYPH_MIN_PX = 12;

/** The zone-corner switch target, kept clear of glyphs. */
const SWITCH = { min: 14, share: 0.28, max: 18, inset: 2 } as const;

/** Overhang a box may have past the card; the card clips it. */
const EDGE_SLACK_PX = 1;

/** A card that prints no full art, so the treatments are drawn over its picture (#3341: up to the frame; R438 laid them out round an oval). */
const DEF_ID = "core-002";

/** Gary the Gambler, a full-art card: R3046000 draws a Unit's art across its face, which the same treatments must clear. */
const FULL_ART_DEF_ID = "core-004";

/** #3341: the treatment that stands behind a unit's picture, which the picture now covers: it is not drawn (R5358000: Taunt's shield is a ring over the art, so it is drawn). */
const UNDER_THE_PICTURE: readonly KeywordKind[] = ["Stack"];

/** R2577000: the kinds a unit on the field draws; the rest have no treatment there. */
const FIELD_KINDS = KEYWORD_KINDS.filter((kind) => KEYWORD_VISUALS[kind].onField);

function keywordOf(kind: KeywordKind): Keyword {
  switch (kind) {
    case "Armor":
    case "Lucky":
    case "Brittle":
    case "Spell Damage":
    case "Burn":
    case "Toxic":
    case "Woozy":
    case "Durability":
    case "Unlucky":
      // R5264500: Durability's uses left and Unlucky's number sit on Lucky's corner badge too.
      return { kind, n: 2 };
    default:
      return { kind } as Keyword;
  }
}

type Row = { id: string; unit: Partial<UnitView> };

const ROWS: readonly Row[] = [
  ...KEYWORD_KINDS.map((kind) => ({
    id: kind,
    unit: { keywords: [keywordOf(kind)], armor: kind === "Armor" ? 2 : 0 },
  })),
  { id: "every keyword", unit: { keywords: KEYWORD_KINDS.map(keywordOf), armor: 2, counters: { plague: 2, grade: 3 } } },
  { id: "Poisonous Lifesteal Charge", unit: { keywords: [{ kind: "Poisonous" }, { kind: "Lifesteal" }, { kind: "Charge" }] } },
  { id: "Taunt Reborn Pierce Cleave", unit: { keywords: [{ kind: "Taunt" }, { kind: "Reborn" }, { kind: "Pierce" }, { kind: "Cleave" }] } },
  { id: "Brittle 1", unit: { keywords: [{ kind: "Brittle", n: 3 }], brittle: 1 } },
  { id: "Stack, 2 buried", unit: { keywords: [{ kind: "Stack" }], buried: 2 } },
];

/** R636/R637: grid height follows the row count, so new keywords stay reachable. */
const GRID_ROW_PX = 131;
const GRID_SLACK_PX = 100;
/** Cap: the hit test scrolls each cell into view. */
const VIEWPORT_MAX_PX = 4000;
const GRID_VIEWPORT = { width: 1000, height: Math.min(VIEWPORT_MAX_PX, ROWS.length * GRID_ROW_PX + GRID_SLACK_PX) } as const;

function Minion({ row, width, height, defId }: { row: Row; width: number; height: number; defId: string }) {
  const u = unit("p1", { defId, attack: 3, health: 4, maxHealth: 4, ...row.unit });
  const face = faceModel({
    defId,
    def: CATALOG[defId],
    radiant: false,
    live: { attack: u.attack, health: u.health, maxHealth: u.maxHealth, keywords: u.keywords },
  });
  return (
    <div data-row={row.id} data-size={`${width}x${height}`} style={{ width, height, flex: "none", position: "relative" }}>
      <MinionFace face={face} unit={u} />
    </div>
  );
}

type GridProps = { zoom?: number; rows?: readonly Row[]; sizes?: readonly (typeof SIZES)[number][]; defId?: string };

function Grid({ zoom = 1, rows = ROWS, sizes = SIZES, defId = DEF_ID }: GridProps) {
  return (
    <div style={{ background: "#1b1f2b", padding: 8, zoom }}>
      {rows.map((row) => (
        <div key={row.id} style={{ display: "flex", alignItems: "flex-start", gap: 6, marginBottom: 6 }}>
          <div style={{ width: 110, color: "#dfe4ee", font: "9px sans-serif" }}>{row.id}</div>
          {sizes.map((size) => (
            <Minion key={size.label} row={row} width={size.width} height={size.height} defId={defId} />
          ))}
        </div>
      ))}
    </div>
  );
}

/** Hit tests need the face to take the pointer; in the app it never does. */
function HitTestable() {
  return <style>{".cf, .cf * { pointer-events: auto !important; }"}</style>;
}

const overlap = (a: DOMRect, b: DOMRect): number =>
  Math.max(0, Math.min(a.right, b.right) - Math.max(a.left, b.left)) * Math.max(0, Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top));

describe("R438 keyword visuals on the board minion", () => {
  beforeEach(() => {
    __resetSettingsForTests();
    cy.viewport(GRID_VIEWPORT.width, GRID_VIEWPORT.height);
  });

  after(() => {
    __resetSettingsForTests();
    writeCardSettings({ ...CARD_SETTINGS_DEFAULTS });
  });

  it("R438 every keyword's treatment is drawn inside its card at every size, and a glyph is legible", () => {
    cy.mount(<Grid />);
    cy.get("[data-row] .cf").should("have.length", ROWS.length * SIZES.length);
    cy.document().should((doc) => {
      const problems: string[] = [];
      for (const kind of FIELD_KINDS) {
        for (const size of SIZES) {
          const cell = doc.querySelector<HTMLElement>(`[data-row="${kind}"][data-size="${size.width}x${size.height}"]`);
          const fx = cell?.querySelector<HTMLElement>(`[data-keyword-fx="${kind}"]`) ?? null;
          const where = `${kind} at ${size.label}`;
          if (cell === null || fx === null) {
            problems.push(`${where}: no treatment`);
            continue;
          }
          // #3341: a unit's picture runs up to the frame, and covers what stood behind the oval: the Stack's card edges
          // stay in the face, undrawn (R5358000: Taunt's shield is a ring over the art, so it is drawn).
          if (UNDER_THE_PICTURE.includes(kind)) {
            if (getComputedStyle(fx).display !== "none") problems.push(`${where}: drawn behind the picture`);
            continue;
          }
          const box = fx.getBoundingClientRect();
          const card = cell.getBoundingClientRect();
          if (box.width < 4 || box.height < 4) problems.push(`${where}: ${box.width}x${box.height}`);
          if (box.left < card.left - EDGE_SLACK_PX || box.right > card.right + EDGE_SLACK_PX) problems.push(`${where}: outside the card`);
          if (fx.getAttribute("data-kw-layer") === "glyph") {
            if (box.width < GLYPH_MIN_PX - 0.5) problems.push(`${where}: glyph ${box.width}px wide`);
            const gem = cell.querySelector(".cost-gem")?.getBoundingClientRect();
            if (gem !== undefined && overlap(box, gem) > 1) problems.push(`${where}: glyph on the cost gem`);
          }
        }
      }
      for (const cell of doc.querySelectorAll<HTMLElement>("[data-row]")) {
        const card = cell.getBoundingClientRect();
        const switchLeft = card.right - SWITCH.inset - Math.min(SWITCH.max, Math.max(SWITCH.min, card.width * SWITCH.share));
        for (const glyph of cell.querySelectorAll<HTMLElement>(".kw-glyphs > .kw-fx")) {
          if (getComputedStyle(glyph).display === "none") continue;
          const box = glyph.getBoundingClientRect();
          if (box.right > switchLeft + EDGE_SLACK_PX) {
            problems.push(`${cell.getAttribute("data-row") ?? "?"} at ${cell.getAttribute("data-size") ?? "?"}: ${glyph.getAttribute("data-keyword-fx") ?? "?"} under the switch button`);
          }
        }
      }
      expect(problems).to.deep.equal([]);
    });
  });

  it("R438 no treatment covers the attack, the health or the name, whatever keywords the unit has", () => {
    cy.mount(
      <>
        <HitTestable />
        <Grid />
      </>,
    );
    cy.get("[data-row] .cf").should("have.length", ROWS.length * SIZES.length);
    cy.document().should((doc) => {
      const problems: string[] = [];
      for (const cell of doc.querySelectorAll<HTMLElement>("[data-row]")) {
        const where = `${cell.getAttribute("data-row") ?? "?"} at ${cell.getAttribute("data-size") ?? "?"}`;
        for (const selector of [".stat-attack", ".stat-health", ".card-name"]) {
          const el = cell.querySelector<HTMLElement>(selector);
          if (el === null) {
            problems.push(`${where}: no ${selector}`);
            continue;
          }
          // elementFromPoint misses points outside the viewport.
          el.scrollIntoView({ block: "center", inline: "center" });
          const r = el.getBoundingClientRect();
          const hit = doc.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
          if (hit === null || !(hit === el || el.contains(hit))) {
            const cover = hit?.closest("[data-keyword-fx]")?.getAttribute("data-keyword-fx") ?? hit?.className ?? "nothing";
            problems.push(`${where}: ${selector} is covered by ${String(cover)}`);
          }
        }
      }
      expect(problems).to.deep.equal([]);
    });
  });

  it(`R438 loops run, at most ${String(AMBIENT_MAX)} treatments of a unit at once`, () => {
    cy.mount(<Grid />);
    cy.get("[data-row] .cf").should("have.length", ROWS.length * SIZES.length);
    cy.document().should((doc) => {
      let running = 0;
      for (const cell of doc.querySelectorAll<HTMLElement>("[data-row]")) {
        const moving = [...cell.querySelectorAll<HTMLElement>("[data-keyword-fx]")].filter((fx) =>
          fx.getAnimations({ subtree: true }).some((animation) => animation.playState === "running"),
        );
        running += moving.length;
        expect(moving.length, `${cell.getAttribute("data-row") ?? "?"} loops`).to.be.at.most(AMBIENT_MAX);
        for (const fx of moving) expect(fx.getAttribute("data-kw-motion")).to.equal("on");
      }
      expect(running, "loops on the grid").to.be.greaterThan(0);
    });
  });

  it("R438 the settings panel's Reduce motion stops every loop and keeps every mark", () => {
    writeSettings({ reduceMotion: true });
    cy.mount(<Grid />);
    cy.get("html").should("have.attr", "data-reduce-motion", "true");
    cy.document().should((doc) => {
      const moving = [...doc.querySelectorAll<HTMLElement>("[data-keyword-fx]")].filter((fx) =>
        fx.getAnimations({ subtree: true }).some((animation) => animation.playState === "running"),
      );
      expect(moving.map((fx) => fx.getAttribute("data-keyword-fx"))).to.deep.equal([]);
      for (const kind of FIELD_KINDS) {
        expect(doc.querySelector(`[data-row="${kind}"] [data-keyword-fx="${kind}"]`), kind).to.not.equal(null);
      }
    });
  });

  // R5358000: Taunt's shield is the art's box with a shield-shaped ring as its silhouette, on every minion layout.
  const ART_FIRST_DEF_ID = Object.values(CATALOG).find((def) => def.type === "Unit" && def.rarity === "Legendary" && !isFullArtCard(def.id))?.id;
  const TAUNT_LAYOUTS: readonly { look: string; id: string | undefined; names: "always" | undefined }[] = [
    { look: "oval", id: DEF_ID, names: undefined },
    { look: "full art with its band", id: FULL_ART_DEF_ID, names: "always" },
    { look: "full art, art first", id: FULL_ART_DEF_ID, names: undefined },
    { look: "art first", id: ART_FIRST_DEF_ID, names: undefined },
  ];
  for (const { look, id, names } of TAUNT_LAYOUTS) {
    it(`R5358000 Taunt's shield is the art's box on the ${look} face, and its ring is the silhouette`, () => {
      if (id === undefined) throw new Error("the catalog has no art-first unit");
      cy.then(() => {
        writeCardSettings({ ...CARD_SETTINGS_DEFAULTS, ...(names === undefined ? {} : { boardNames: names }) });
      });
      cy.mount(
        <>
          <HitTestable />
          <Grid rows={[{ id: "Taunt", unit: { keywords: [{ kind: "Taunt" }] } }]} sizes={[SIZES[2]]} defId={id} />
        </>,
      );
      cy.get('[data-row="Taunt"] .cf').should("have.length", 1);
      cy.document().should((doc) => {
        const cell = doc.querySelector<HTMLElement>('[data-row="Taunt"]');
        const fx = cell?.querySelector<HTMLElement>('[data-keyword-fx="Taunt"]') ?? null;
        const shield = fx?.querySelector<HTMLElement>(".kw-taunt-shield") ?? null;
        const portrait = cell?.querySelector<HTMLElement>(".cf-portrait") ?? null;
        if (cell === null || fx === null || shield === null || portrait === null) throw new Error("no Taunt treatment");
        expect(getComputedStyle(fx).display, "drawn").to.not.eq("none");
        expect(getComputedStyle(shield).clipPath, "a shield-shaped clip").to.contain("polygon");
        const r = fx.getBoundingClientRect();
        const art = portrait.getBoundingClientRect();
        for (const side of ["left", "top", "right", "bottom"] as const) {
          expect(r[side], `the shield's ${side} is the art's`).to.be.closeTo(art[side], 1.5);
        }
        cell.scrollIntoView({ block: "center", inline: "center" });
        for (const selector of [".cost-gem", ".stat-attack", ".stat-health", ".card-name"]) {
          const el = cell.querySelector<HTMLElement>(selector);
          if (el === null) throw new Error(`no ${selector}`);
          const box = el.getBoundingClientRect();
          const hit = doc.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
          expect(hit !== null && fx.contains(hit), `${selector} is not covered by the shield`).to.eq(false);
        }
        const at = (x: number, y: number): Element | null => {
          const box = fx.getBoundingClientRect();
          return doc.elementFromPoint(box.left + x * box.width, box.top + y * box.height);
        };
        // The ring's band, midway between the outer and the inner outline on the side and, where no legendary's crest
        // stands over the top, on the top's slope; the hollow shows the art.
        if (look !== "art first") expect(at(0.765, 0.075)?.className, "the top's slope").to.contain("kw-taunt-shield");
        expect(at(0.933, 0.3)?.className, "the right side").to.contain("kw-taunt-shield");
        expect(at(0.928, 0.45)?.className, "the right side, lower").to.contain("kw-taunt-shield");
        expect(at(0.5, 0.3)?.classList.contains("kw-taunt-shield"), "the hollow").to.eq(false);
      });
      cy.then(() => {
        writeCardSettings({ ...CARD_SETTINGS_DEFAULTS });
      });
    });
  }

  it("R5358000 Taunt's shield is a still mark under the reduce setting", () => {
    writeSettings({ reduceMotion: true });
    cy.mount(<Grid rows={[{ id: "Taunt", unit: { keywords: [{ kind: "Taunt" }] } }]} sizes={[SIZES[2]]} />);
    cy.get("html").should("have.attr", "data-reduce-motion", "true");
    cy.document().should((doc) => {
      const fx = doc.querySelector<HTMLElement>('[data-keyword-fx="Taunt"]');
      expect(fx, "drawn").to.not.eq(null);
      expect(fx?.getAnimations({ subtree: true }).filter((animation) => animation.playState === "running")).to.have.length(0);
    });
  });

  if (SHOTS) {
    const CHUNK = 2;
    const ZOOM = 3;
    for (let start = 0; start < ROWS.length; start += CHUNK) {
      it(`R438 pictures: rows ${String(start + 1)} to ${String(Math.min(ROWS.length, start + CHUNK))}, three times larger`, () => {
        const rows = ROWS.slice(start, start + CHUNK);
        const sizes = [SIZES[0], SIZES[2]];
        cy.viewport(800, 720);
        cy.mount(<Grid zoom={ZOOM} rows={rows} sizes={sizes} />);
        cy.get("[data-row] .cf").should("have.length", rows.length * sizes.length);
        cy.screenshot(`keyword-visuals-3x-${String(start / CHUNK + 1)}`, { capture: "viewport" });
      });
    }
  }
});

describe("R3046000 keyword visuals on a full-art board minion", () => {
  beforeEach(() => {
    __resetSettingsForTests();
    cy.viewport(GRID_VIEWPORT.width, GRID_VIEWPORT.height);
  });

  after(() => {
    __resetSettingsForTests();
  });

  it("R3046000 every keyword's treatment is drawn inside the card at every size, the art filling the face", () => {
    cy.mount(<Grid defId={FULL_ART_DEF_ID} />);
    cy.get("[data-row] .cf").should("have.length", ROWS.length * SIZES.length);
    cy.document().should((doc) => {
      const problems: string[] = [];
      for (const cell of doc.querySelectorAll<HTMLElement>("[data-row]")) {
        const where = `${cell.getAttribute("data-row") ?? "?"} at ${cell.getAttribute("data-size") ?? "?"}`;
        const card = cell.getBoundingClientRect();
        if (cell.querySelector(".cf")?.getAttribute("data-full-art") !== "true") problems.push(`${where}: not full art`);
        for (const fx of cell.querySelectorAll<HTMLElement>("[data-keyword-fx]")) {
          if (getComputedStyle(fx).display === "none") continue;
          const box = fx.getBoundingClientRect();
          if (box.left < card.left - EDGE_SLACK_PX || box.right > card.right + EDGE_SLACK_PX) {
            problems.push(`${where}: ${fx.getAttribute("data-keyword-fx") ?? "?"} outside the card`);
          }
        }
      }
      expect(problems).to.deep.equal([]);
    });
  });

  it("R3046000 no treatment covers the attack, the health or the name of a full-art unit", () => {
    cy.mount(
      <>
        <HitTestable />
        <Grid defId={FULL_ART_DEF_ID} />
      </>,
    );
    cy.get("[data-row] .cf").should("have.length", ROWS.length * SIZES.length);
    cy.document().should((doc) => {
      const problems: string[] = [];
      for (const cell of doc.querySelectorAll<HTMLElement>("[data-row]")) {
        const where = `${cell.getAttribute("data-row") ?? "?"} at ${cell.getAttribute("data-size") ?? "?"}`;
        for (const selector of [".stat-attack", ".stat-health", ".card-name"]) {
          const el = cell.querySelector<HTMLElement>(selector);
          if (el === null) {
            problems.push(`${where}: no ${selector}`);
            continue;
          }
          el.scrollIntoView({ block: "center", inline: "center" });
          const r = el.getBoundingClientRect();
          const hit = doc.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2);
          if (hit === null || !(hit === el || el.contains(hit))) {
            const cover = hit?.closest("[data-keyword-fx]")?.getAttribute("data-keyword-fx") ?? hit?.className ?? "nothing";
            problems.push(`${where}: ${selector} is covered by ${String(cover)}`);
          }
        }
      }
      expect(problems).to.deep.equal([]);
    });
  });
});
