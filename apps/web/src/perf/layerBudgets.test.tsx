// R5391000 (issue #5391): a looping effect costs a small fixed number of animations, however many pieces it draws. Each animated element is a
// compositor layer, so each effect's mounted DOM is held to the named budget. jsdom has no `getAnimations`: `test/animationCount.ts` reads the
// sheets' cascade; the component spec `e2e/cypress/component/layer-budgets.cy.tsx` counts the real ones.

import { cleanup, render } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";

import { CATALOG } from "@jackioh/cards";
import { KEYWORD_KINDS, PORTRAIT_IDS, type Keyword, type KeywordKind } from "@jackioh/shared";

import CardMarks from "../cards/CardMarks.tsx";
import { DRAWN_BY_MINION, KeywordFx } from "../cards/KeywordFx.tsx";
import { MOTION_LOOP_COSTS, MOTION_LOOP_MAX } from "../cards/constants.ts";
import { KEYWORD_VISUALS } from "../cards/keywordVisuals.ts";
import { MARK_MOTE_PHASES } from "../cards/marks.ts";
import { MinionFace } from "../cards/MinionFace.tsx";
import { faceModel } from "../cards/model.ts";
import { PORTRAIT_MOTE_PHASES } from "../emotes/config.ts";
import { HeroDressing } from "../emotes/heroes/HeroDressing.tsx";
import { hasEntrance, isMythicHero } from "../emotes/heroes/index.ts";
import { PORTRAIT_LOOPS, PortraitArt } from "../emotes/PortraitArt.tsx";
import AuraLayer from "../fx/aura/AuraLayer.tsx";
import { FX_CARD_TABLE } from "../fx/cards/tables.ts";
import { cardLoops } from "../game/cardLoops.ts";
import { baseView, emptySide, faceUpBackrow, unit } from "../test/fixtures.ts";
import { animatedElements } from "../test/animationCount.ts";
import { parseSheet } from "../test/cssSheet.ts";
import { readSheet } from "../test/setup.ts";
import {
  HERO_ANIMATIONS_MAX,
  KEYWORD_ANIMATIONS_MAX,
  KEYWORD_COGS_ANIMATIONS_MAX,
  MARKS_AURA_ANIMATIONS_MAX,
  MARKS_BADGE_ANIMATIONS_MAX,
  PORTRAIT_ANIMATIONS_MAX,
} from "./layerBudgets.ts";

const PORTRAIT = parseSheet(readSheet("src/emotes/portrait.css"));
const HEROES = parseSheet(readSheet("src/emotes/heroes/heroes.css"));
const MARKS = parseSheet(readSheet("src/cards/marks.css"));
const KEYWORDS = parseSheet(readSheet("src/cards/keywords.css"));
const AURA = parseSheet(readSheet("src/fx/aura/aura.css"));

afterEach(() => {
  cleanup();
  document.documentElement.removeAttribute("data-reduce-motion");
  document.documentElement.removeAttribute("data-low-graphics");
});

const DEF_ID = "core-002";

const DRAWN_KINDS: KeywordKind[] = KEYWORD_KINDS.filter(
  (kind) => KEYWORD_VISUALS[kind].onField && !DRAWN_BY_MINION.includes(kind),
);

function renderUnit(kind: KeywordKind): HTMLElement {
  const u = unit("p1", { defId: DEF_ID, keywords: [{ kind, n: 2 } as Keyword] });
  const face = faceModel({
    defId: DEF_ID,
    def: CATALOG[DEF_ID],
    radiant: false,
    live: { attack: u.attack, health: u.health, maxHealth: u.maxHealth, keywords: u.keywords },
  });
  const { container } = render(<MinionFace face={face} unit={u} />);
  const cf = container.querySelector<HTMLElement>(".cf");
  if (cf === null) throw new Error("MinionFace rendered no .cf");
  return cf;
}

function portraitCount(root: Element): number {
  return animatedElements([PORTRAIT], root).length;
}

describe("R5391000 a looping effect's animation budget", () => {
  it("R5391000 a hero portrait runs at most PORTRAIT_ANIMATIONS_MAX animations, and no mote animates on its own", () => {
    for (const id of PORTRAIT_IDS) {
      const { container, unmount } = render(<PortraitArt portrait={id} />);
      const animated = animatedElements([PORTRAIT], container);
      expect(animated.length, `${id} animates`).toBeGreaterThan(0);
      expect(animated.length, `${id}'s animations`).toBeLessThanOrEqual(PORTRAIT_ANIMATIONS_MAX);
      expect(animated.filter((el) => el.classList.contains("portrait-art-mote"))).toHaveLength(0);
      expect(animated.filter((el) => el.classList.contains("portrait-art-mote-group")).length).toBeLessThanOrEqual(
        PORTRAIT_MOTE_PHASES,
      );
      unmount();
    }
  });

  it("R10040002 a hero's movement and dressing cost what they claim, HERO_ANIMATIONS_MAX a hero at most", () => {
    for (const id of PORTRAIT_IDS) {
      const { container, unmount } = render(
        <>
          <HeroDressing portrait={id} mood="idle" />
          <PortraitArt portrait={id} />
        </>,
      );
      const animated = animatedElements([PORTRAIT, HEROES], container).length;
      const moves = hasEntrance(id) ? MOTION_LOOP_COSTS.portraitMove : 0;
      const dressing = isMythicHero(id) ? MOTION_LOOP_COSTS.heroDressing : 0;
      expect(animated, id).toBe(PORTRAIT_LOOPS + moves + dressing);
      expect(animated, id).toBeLessThanOrEqual(HERO_ANIMATIONS_MAX);
      unmount();
    }
    expect(2 * HERO_ANIMATIONS_MAX, "two Mythic heroes fit the board's budget").toBeLessThanOrEqual(MOTION_LOOP_MAX);
  });

  it("R5391000 a keyword treatment runs at most KEYWORD_ANIMATIONS_MAX animations, Animated's cogs KEYWORD_COGS_ANIMATIONS_MAX", () => {
    let total = 0;
    for (const kind of DRAWN_KINDS) {
      const cf = renderUnit(kind);
      const count = animatedElements([KEYWORDS], cf.querySelector("[data-keyword-fx]") ?? cf).length;
      const max = kind === "Animated" ? KEYWORD_COGS_ANIMATIONS_MAX : KEYWORD_ANIMATIONS_MAX;
      expect(count, `${kind}'s animations`).toBeLessThanOrEqual(max);
      total += count;
      cleanup();
    }
    expect(total).toBeGreaterThan(0);
  });

  it("R5391000 Stack's two edges move as one animation", () => {
    const { container } = render(
      <div className="cf">
        <KeywordFx plan={[{ kind: "Stack", visual: KEYWORD_VISUALS.Stack, motion: "on" }]} />
      </div>,
    );
    const animated = animatedElements([KEYWORDS], container);
    expect(animated).toHaveLength(1);
    expect(animated[0]).toHaveClass("kw-edges");
    expect(animated[0]?.querySelectorAll(".kw-edge")).toHaveLength(2);
  });

  it("R5391000 a card with a mark runs at most MARKS_AURA_ANIMATIONS_MAX animations in its aura and MARKS_BADGE_ANIMATIONS_MAX per badge, its motes none of their own", () => {
    const { container } = render(<CardMarks marks={[{ mark: "steal", color: "purple" }]} instanceId="m1" />);
    const aura = container.querySelector(".card-marks__aura") as HTMLElement;
    const inAura = animatedElements([MARKS], aura);
    expect(inAura.length).toBeGreaterThan(0);
    expect(inAura.length).toBeLessThanOrEqual(MARKS_AURA_ANIMATIONS_MAX);
    expect(inAura.filter((el) => el.classList.contains("card-marks__mote"))).toHaveLength(0);
    expect(inAura.filter((el) => el.classList.contains("card-marks__motes")).length).toBeLessThanOrEqual(MARK_MOTE_PHASES);
    for (const badge of container.querySelectorAll(".card-mark-badge")) {
      expect(animatedElements([MARKS], badge).length).toBeLessThanOrEqual(MARKS_BADGE_ANIMATIONS_MAX);
    }
  });

  it("R5391000 the shared loop budget (R5389000) charges a portrait and a mark what their mounted DOM animates", () => {
    // The budget counts the `infinite` rules a host runs at once, so a cost that drifts from the stylesheets
    // would hold loops still that fit, or let ones past the limit run.
    const portrait = render(<PortraitArt portrait="vanilla" />);
    expect(PORTRAIT_LOOPS).toBe(animatedElements([PORTRAIT], portrait.container).length);
    cleanup();
    const marks = render(<CardMarks marks={[{ mark: "steal", color: "purple" }]} instanceId="m1" />);
    const mounted = animatedElements([MARKS], marks.container).length;
    const claim = cardLoops({
      glow: false,
      shield: false,
      aura: true,
      marks: 1,
      spent: false,
      sick: false,
      mythicInHand: false,
      faceDown: null,
      countered: false,
      dormant: false,
    });
    expect(claim.cost).toBe(mounted);
    expect(claim.cost).toBe(MOTION_LOOP_COSTS.aura + MARK_MOTE_PHASES + 1);
  });

  it("R5391000 Reduce motion and Low graphics (R5128000) still hold every rebuilt effect", () => {
    const portrait = render(<PortraitArt portrait="vanilla" />);
    const marks = render(<CardMarks marks={[{ mark: "steal", color: "purple" }]} instanceId="m1" />);
    const cogs = renderUnit("Animated");
    const keywordCount = (): number => animatedElements([KEYWORDS], cogs).length;

    // With neither set the counter sees each effect move, so a zero below is the setting's doing.
    expect(portraitCount(portrait.container)).toBeGreaterThan(0);
    expect(animatedElements([MARKS], marks.container).length).toBeGreaterThan(0);
    expect(keywordCount()).toBeGreaterThan(0);

    document.documentElement.setAttribute("data-reduce-motion", "true");
    expect(portraitCount(portrait.container)).toBe(0);
    expect(animatedElements([MARKS], marks.container)).toHaveLength(0);
    expect(keywordCount()).toBe(0);

    document.documentElement.removeAttribute("data-reduce-motion");
    document.documentElement.setAttribute("data-low-graphics", "true");
    expect(portraitCount(portrait.container)).toBe(0);

    document.documentElement.removeAttribute("data-low-graphics");
    expect(portraitCount(portrait.container)).toBeGreaterThan(0);
  });
});

describe("R9199000 The Gauntlet's boundary", () => {
  it("R9199000 a standing boundary runs no CSS animation of its own", () => {
    const gauntlet = faceUpBackrow("p1", { defId: "stinkyscape-157", type: "Field Spell" });
    const view = baseView({ you: emptySide("p1", { backrow: [gauntlet, null, null, null, null] }) });
    const box = { x: 0, y: 0, width: 300, height: 200 };
    // Its energy runs on the aura layer's one canvas, which the frame loop draws: no element loops.
    const { container } = render(<AuraLayer view={view} seams={{ measure: () => box, surface: () => null, table: FX_CARD_TABLE }} />);
    const layer = container.querySelector<HTMLElement>(".aura-layer");
    expect(layer?.querySelector('.aura[data-aura-scope="arena"][data-aura-phase="standing"]')).not.toBeNull();
    expect(animatedElements([AURA], layer as HTMLElement)).toHaveLength(0);
    const lineRules = AURA.rules.filter((rule) => rule.selectors.some((selector) => selector.includes('data-aura-scope="arena"')));
    expect(lineRules.length).toBeGreaterThan(0);
    for (const rule of lineRules) expect([rule.decls.get("animation"), rule.decls.get("animation-name")]).toEqual([undefined, undefined]);
  });
});
