// R8394000: the Death and Durability icons (apps/web/src/cards/BoardMarks.tsx) laid out in a real browser. vitest proves
// which faces wear them (cards/keywordVisuals.test.tsx); what only a layout engine can say is measured here: at the
// board minion's zone sizes the marks draw inside the face and clear every part, the summoning-sick zzz, the Vanilla
// stamp, the keyword chips, the name plate, the stats, the crest and the cost gem, on a unit that wears all of them,
// and on a face-up backrow card's compact face.

import { CATALOG } from "@jackioh/cards";
import type { Keyword, UnitView } from "@jackioh/shared";
import { CardFace, MinionFace, faceModel } from "../../../apps/web/src/cards/index.ts";
import { __resetSettingsForTests } from "../../../apps/web/src/settings/index.ts";
import { unit } from "../../../apps/web/src/test/fixtures.ts";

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

/** A sick, Vanilla unit with three chips, a Death ability and Durability: every mark a minion can wear at once. */
const BUSY: Partial<UnitView> = {
  keywords: [{ kind: "Poisonous" }, { kind: "Lifesteal" }, { kind: "Charge" }, { kind: "Durability", n: 3 }],
  sick: true,
  vanilla: true,
  hasDeath: true,
};

/** Sub-pixel rounding. */
const SLACK_PX = 0.5;

const overlaps = (a: DOMRect, b: DOMRect): boolean => a.left < b.right - SLACK_PX && b.left < a.right - SLACK_PX && a.top < b.bottom - SLACK_PX && b.top < a.bottom - SLACK_PX;

function boxes(cf: HTMLElement, selector: string): DOMRect[] {
  return [...cf.querySelectorAll<HTMLElement>(selector)]
    .filter((element) => getComputedStyle(element).display !== "none" && element.getBoundingClientRect().width > 0)
    .map((element) => element.getBoundingClientRect());
}

function Minion({ defId, width, height }: { defId: string; width: number; height: number }) {
  const u = unit("p1", { defId, attack: 3, health: 4, maxHealth: 4, ...BUSY });
  const face = faceModel({ defId, def: CATALOG[defId], radiant: false, live: { attack: u.attack, health: u.health, maxHealth: u.maxHealth, keywords: u.keywords } });
  return (
    <div data-where={`minion ${defId} ${String(width)}x${String(height)}`} style={{ width, height, flex: "none", position: "relative" }}>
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
      {SIZES.flatMap(({ width, height }) => [...DEFS.map((defId) => <Minion key={`${defId}-${String(width)}`} defId={defId} width={width} height={height} />), <Backrow key={`b-${String(width)}`} width={width} height={height} />])}
    </div>
  );
}

describe("R8394000 the Death and Durability icons on a board face", () => {
  beforeEach(() => {
    __resetSettingsForTests();
    cy.viewport(1000, 700);
  });

  it("R8394000 the marks draw inside the face and clear the zzz, the chips, the name, the stats, the crest and the gem at every board size", () => {
    cy.mount(<Faces />);
    cy.get("[data-where] .cf").should("have.length", SIZES.length * (DEFS.length + 1));
    cy.document().should((doc) => {
      const problems: string[] = [];
      for (const cell of doc.querySelectorAll<HTMLElement>("[data-where]")) {
        const where = cell.getAttribute("data-where") ?? "?";
        const cf = cell.querySelector<HTMLElement>(".cf");
        if (cf === null) continue;
        const face = cf.getBoundingClientRect();
        const marks = boxes(cf, ".board-mark");
        if (where.startsWith("minion")) for (const selector of [".cf-sick", ".cf-vanilla", ".keywords .keyword"]) if (boxes(cf, selector).length === 0) problems.push(`${where}: no ${selector} to clear`);
        const expected = where.startsWith("minion") ? 2 : 1;
        if (marks.length !== expected) problems.push(`${where}: ${String(marks.length)} marks, wanted ${String(expected)}`);
        for (const mark of marks) {
          if (mark.left < face.left - SLACK_PX || mark.right > face.right + SLACK_PX || mark.top < face.top - SLACK_PX || mark.bottom > face.bottom + SLACK_PX) problems.push(`${where}: a mark outside the face`);
          for (const selector of PARTS) {
            for (const other of boxes(cf, selector)) if (overlaps(mark, other)) problems.push(`${where}: a mark ${String(Math.round(mark.top - face.top))}-${String(Math.round(mark.bottom - face.top))} covers ${selector} ${String(Math.round(other.top - face.top))}-${String(Math.round(other.bottom - face.top))} of ${String(Math.round(face.height))}`);
          }
        }
        for (let i = 0; i < marks.length; i++) for (let j = i + 1; j < marks.length; j++) if (overlaps(marks[i] as DOMRect, marks[j] as DOMRect)) problems.push(`${where}: the marks overlap`);
      }
      expect(problems).to.deep.equal([]);
    });
  });
});
