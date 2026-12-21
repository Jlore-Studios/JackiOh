// R5391000 (issue #5391): a looping effect costs a small fixed number of animations. apps/web's vitest suite
// (perf/layerBudgets.test.tsx) counts them from the sheets, jsdom having no `getAnimations`; this counts the real
// ones in Chromium, per effect, against the same constants. Behind the `shots` env it also takes the before and
// after screenshots of each effect at 1280x720 and 390x844.

import { CATALOG } from "@jackioh/cards";
import { KEYWORD_KINDS, type Keyword, type KeywordKind } from "@jackioh/shared";
import { MinionFace, faceModel } from "../../../apps/web/src/cards/index.ts";
import CardMarks from "../../../apps/web/src/cards/CardMarks.tsx";
import { DRAWN_BY_MINION } from "../../../apps/web/src/cards/KeywordFx.tsx";
import { KEYWORD_VISUALS } from "../../../apps/web/src/cards/keywordVisuals.ts";
import { PortraitArt } from "../../../apps/web/src/emotes/PortraitArt.tsx";
import Backdrop from "../../../apps/web/src/game/Backdrop.tsx";
import { BACKDROP_PARTICLE_MAX } from "../../../apps/web/src/game/config.ts";
import "../../../apps/web/src/game/table.css";
import { resetShedForTests, setShedLevel, SHED_FULL, SHED_LOOPS } from "../../../apps/web/src/fx/shed.ts";
import {
  KEYWORD_ANIMATIONS_MAX,
  KEYWORD_COGS_ANIMATIONS_MAX,
  MARKS_AURA_ANIMATIONS_MAX,
  MARKS_BADGE_ANIMATIONS_MAX,
  PORTRAIT_ANIMATIONS_MAX,
} from "../../../apps/web/src/perf/layerBudgets.ts";
import { unit } from "../../../apps/web/src/test/fixtures.ts";

const SHOTS = ["1", "true"].includes(String(Cypress.expose("shots") ?? ""));

/** The two viewports the screenshots are taken at. */
const VIEWPORTS = [
  { label: "desktop", width: 1280, height: 720 },
  { label: "phone", width: 390, height: 844 },
] as const;

/** A card that prints no full art, so the treatments are drawn over its picture. */
const DEF_ID = "core-002";

/** The kinds a unit on the field draws, and that the unit itself does not. */
const FIELD_KINDS: KeywordKind[] = KEYWORD_KINDS.filter(
  (kind) => KEYWORD_VISUALS[kind].onField && !DRAWN_BY_MINION.includes(kind),
);

function keywordOf(kind: KeywordKind): Keyword {
  return { kind, n: 2 } as Keyword;
}

function Minion({ kind }: { kind: KeywordKind }) {
  const u = unit("p1", { defId: DEF_ID, attack: 3, health: 4, maxHealth: 4, keywords: [keywordOf(kind)] });
  const face = faceModel({
    defId: DEF_ID,
    def: CATALOG[DEF_ID],
    radiant: false,
    live: { attack: u.attack, health: u.health, maxHealth: u.maxHealth, keywords: u.keywords },
  });
  return (
    <div data-kind={kind} style={{ width: 81, height: 113, position: "relative" }}>
      <MinionFace face={face} unit={u} />
    </div>
  );
}

/** The running animations at or under `root`, as the browser counts them. */
function running(root: Element): number {
  return root.getAnimations({ subtree: true }).filter((animation) => animation.playState === "running").length;
}

describe("R5391000 a looping effect's animation budget, in a browser", () => {
  beforeEach(() => {
    cy.viewport(1280, 720);
  });

  afterEach(() => {
    resetShedForTests();
  });

  it("R5391000 a hero portrait runs at most PORTRAIT_ANIMATIONS_MAX animations", () => {
    cy.mount(
      <div data-effect="portrait" style={{ width: 88, height: 96, position: "relative" }}>
        <PortraitArt portrait="vanilla" className="hero-portrait-art" />
      </div>,
    );
    cy.get('[data-effect="portrait"]').should(($el) => {
      const count = running($el[0] as HTMLElement);
      expect(count).to.be.greaterThan(0);
      expect(count).to.be.at.most(PORTRAIT_ANIMATIONS_MAX);
    });
  });

  it("R5391000 a card with one animated keyword runs at most KEYWORD_ANIMATIONS_MAX animations, Animated's cogs KEYWORD_COGS_ANIMATIONS_MAX", () => {
    for (const kind of FIELD_KINDS) {
      cy.mount(<Minion kind={kind} />);
      const max = kind === "Animated" ? KEYWORD_COGS_ANIMATIONS_MAX : KEYWORD_ANIMATIONS_MAX;
      cy.get("[data-kind]").should(($el) => {
        const fx = $el[0]?.querySelector("[data-keyword-fx]");
        expect(fx, `${kind}'s treatment`).not.to.equal(null);
        expect(running(fx as Element), `${kind}'s animations`).to.be.at.most(max);
      });
    }
  });

  it("R5391000 a card with Radiant/buff marks runs at most MARKS_AURA_ANIMATIONS_MAX animations in its aura and MARKS_BADGE_ANIMATIONS_MAX per badge", () => {
    cy.mount(
      <div data-effect="marks" style={{ width: 120, height: 168, position: "relative" }}>
        <CardMarks marks={[{ mark: "steal", color: "purple" }]} instanceId="m1" />
      </div>,
    );
    cy.get('[data-effect="marks"]').should(($el) => {
      const root = $el[0] as HTMLElement;
      const aura = root.querySelector(".card-marks__aura") as Element;
      const badge = root.querySelector(".card-mark-badge") as Element;
      expect(running(aura)).to.be.greaterThan(0);
      expect(running(aura)).to.be.at.most(MARKS_AURA_ANIMATIONS_MAX);
      expect(running(badge)).to.be.at.most(MARKS_BADGE_ANIMATIONS_MAX);
    });
  });

  it("R8601000 a field backdrop drifts BACKDROP_PARTICLE_MAX animations at full and holds them still past the loops stage", () => {
    resetShedForTests();
    cy.mount(
      <div data-effect="backdrop" style={{ width: 800, height: 600, position: "relative" }}>
        <Backdrop field="field-snow" />
      </div>,
    );
    cy.get('[data-effect="backdrop"] .board-backdrop').should(($el) => {
      const root = $el[0] as HTMLElement;
      expect(root.querySelectorAll(".board-backdrop-particle")).to.have.length(BACKDROP_PARTICLE_MAX);
      expect(running(root), "running animations at full").to.equal(BACKDROP_PARTICLE_MAX);
    });
    cy.then(() => {
      setShedLevel(SHED_LOOPS);
    });
    cy.get('[data-effect="backdrop"] .board-backdrop').should(($el) => {
      const root = $el[0] as HTMLElement;
      expect(root.getAttribute("data-shed")).to.equal("");
      expect(running(root), "running animations past the loops stage").to.equal(0);
      const held = root.getAnimations({ subtree: true }).filter((animation) => animation.playState === "paused");
      expect(held, "paused animations past the loops stage").to.have.length(BACKDROP_PARTICLE_MAX);
    });
    cy.then(() => {
      setShedLevel(SHED_FULL);
    });
    cy.get('[data-effect="backdrop"] .board-backdrop').should(($el) => {
      const root = $el[0] as HTMLElement;
      expect(root.hasAttribute("data-shed")).to.equal(false);
      expect(running(root), "running animations again at full").to.equal(BACKDROP_PARTICLE_MAX);
    });
  });

  if (SHOTS) {
    for (const viewport of VIEWPORTS) {
      it(`R5391000 screenshots of each rebuilt effect at ${viewport.label}`, () => {
        cy.viewport(viewport.width, viewport.height);
        cy.mount(
          <div style={{ display: "flex", gap: 16, padding: 16, background: "#1b1f2b" }}>
            <div style={{ width: 88, height: 96, position: "relative" }}>
              <PortraitArt portrait="vanilla" className="hero-portrait-art" />
            </div>
            <Minion kind="Charge" />
            <div style={{ width: 120, height: 168, position: "relative" }}>
              <CardMarks marks={[{ mark: "steal", color: "purple" }]} instanceId="m1" />
            </div>
          </div>,
        );
        cy.screenshot(`layer-budgets-${viewport.label}`, { capture: "viewport" });
      });
    }
  }
});
