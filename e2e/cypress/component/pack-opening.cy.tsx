// Issue #1308: the pack-opening scene (`packs/PackOpening.tsx`) measured in a real browser, from the fixture
// answer `POST /api/packs/open` gives (`packs/fixtures.ts`): a Mythic, an Epic, a cosmetic, a bar and a
// card. Only a layout engine can say these (jsdom has none; PackOpening.test.tsx holds the rest). The scene
// mounts in a portal on the body, so no page is built around it; the clock is the spec's own (`cy.clock`)
// where the tear is waited on.

import { useState } from "react";

import { CATALOG } from "@jackioh/cards";
import { PACK_SLOTS } from "@jackioh/server-config";

import type { OpenedPackResponse } from "../../../apps/web/src/net/api.ts";
import { PackScene } from "../../../apps/web/src/packs/PackOpening.tsx";
import { openedPack } from "../../../apps/web/src/packs/fixtures.ts";
import {
  PACK_CHARGE_SETTLE_MS,
  PACK_CHARGE_TICK_MS,
  PACK_SLOT_LIFT_PX,
  PACK_TEAR_COMMIT_FRACTION,
  PACK_TEAR_FEEDBACK_STEP,
  PACK_TEAR_MS,
  packTestid,
} from "../../../apps/web/src/packs/packs.ts";
import { __resetSettingsForTests, writeSettings } from "../../../apps/web/src/settings/index.ts";
import { ts } from "../../support/testids.ts";

/** A face is 5:7, as every card is: the height over the width is 1.4. */
const FACE_RATIO = 1.4;
/** Subpixel slack for edges the browser rounds. */
const RATIO_TOLERANCE = 0.05;
const EDGE_EPSILON = 0.5;
/** The smallest tap target a phone's thumb finds without hunting, in CSS pixels. */
const TOUCH_PX = 44;
/** #1999: a compact HUD takes at most this share of a phone's height. */
const HUD_MAX_SHARE = 0.1;

const PHONES = [
  { width: 375, height: 667 },
  { width: 360, height: 640 },
] as const;

const VIEWPORTS = [{ width: 1280, height: 720 }, { width: 390, height: 844 }, ...PHONES] as const;

function mountScene(opened: OpenedPackResponse | null = openedPack()): void {
  cy.mount(
    <PackScene
      pack="Core"
      opened={opened}
      busy={false}
      error={null}
      left={0}
      batch={[]}
      onTear={() => undefined}
      onNext={() => undefined}
      onClose={() => undefined}
    />,
  );
}

function TrackedScene(): React.JSX.Element {
  const [opened, setOpened] = useState<OpenedPackResponse | null>(null);
  return (
    <PackScene
      pack="Core"
      opened={opened}
      busy={false}
      error={null}
      left={0}
      batch={[]}
      onTear={() => {
        setOpened(openedPack());
      }}
      onNext={() => undefined}
      onClose={() => undefined}
    />
  );
}

function edgeOverlaps(a: DOMRect, b: DOMRect): boolean {
  return a.left < b.right - EDGE_EPSILON && b.left < a.right - EDGE_EPSILON && a.top < b.bottom - EDGE_EPSILON && b.top < a.bottom - EDGE_EPSILON;
}

function onScreen(rect: DOMRect, win: Window): boolean {
  return rect.left >= -EDGE_EPSILON && rect.top >= -EDGE_EPSILON && rect.right <= win.innerWidth + EDGE_EPSILON && rect.bottom <= win.innerHeight + EDGE_EPSILON;
}

/** The scene on the haul of three openings of the fixture, reached by Skip to haul. */
function mountHaul(): void {
  const batch = [openedPack(), openedPack(), openedPack()];
  cy.mount(
    <PackScene
      pack="Core"
      opened={batch[0]!}
      busy={false}
      error={null}
      left={1}
      batch={batch}
      onTear={() => undefined}
      onNext={() => undefined}
      onClose={() => undefined}
    />,
  );
  cy.get(ts(packTestid.skipHaul)).click({ scrollBehavior: false });
  cy.get(".pack-haul__face").should("have.length", 3 * PACK_SLOTS);
}

/** The boxes of an element's text: a full-row paragraph's own box is wider than what it says. */
function textRects(element: Element): DOMRect[] {
  const range = element.ownerDocument.createRange();
  range.selectNodeContents(element);
  return Array.from(range.getClientRects());
}

/** #1999: neither the scene nor the page scrolls sideways. */
function expectNoSidewaysScroll(): void {
  cy.get(ts(packTestid.scene)).should(($scene) => {
    const scene = $scene[0]!;
    const win = scene.ownerDocument.defaultView!;
    expect(scene.scrollWidth, "the scene's width").to.be.at.most(scene.clientWidth);
    expect(scene.ownerDocument.documentElement.scrollWidth, "the page's width").to.be.at.most(win.innerWidth);
  });
}

/** #1999: `selector` is a tap target at least `TOUCH_PX` square, wholly on the screen without a scroll. */
function expectInReach(selector: string): void {
  cy.get(selector).should(($target) => {
    const rect = $target[0]!.getBoundingClientRect();
    expect(rect.width, `${selector}'s width`).to.be.at.least(TOUCH_PX);
    expect(rect.height, `${selector}'s height`).to.be.at.least(TOUCH_PX);
    expect(onScreen(rect, $target[0]!.ownerDocument.defaultView!), `${selector} is on the screen`).to.equal(true);
  });
}

/** #1999: the pinned HUD is compact and covers none of the five cards. */
function expectHudClearOfSlots(): void {
  cy.get(ts(packTestid.bars)).should(($hud) => {
    const hud = $hud[0]!.getBoundingClientRect();
    const win = $hud[0]!.ownerDocument.defaultView!;
    expect(hud.height, "the HUD's height").to.be.at.most(win.innerHeight * HUD_MAX_SHARE);
    const slots = Array.from($hud[0]!.ownerDocument.querySelectorAll(".pack-slot"));
    expect(slots, "five cards").to.have.length(5);
    for (const [index, slot] of slots.entries()) {
      expect(edgeOverlaps(hud, slot.getBoundingClientRect()), `the HUD covers card ${String(index)}`).to.equal(false);
    }
  });
}

describe("#1308 the pack-opening scene", () => {
  beforeEach(() => {
    __resetSettingsForTests();
    cy.viewport(1280, 720);
  });

  after(() => {
    __resetSettingsForTests();
  });

  it("the pack glows in its best rarity before the reveal", () => {
    cy.clock();
    mountScene();
    cy.get(ts(packTestid.pack)).should(($pack) => {
      const doc = $pack[0]!.ownerDocument;
      const win = doc.defaultView!;
      const glow = win.getComputedStyle($pack[0]!).getPropertyValue("--pack-glow").trim();
      const mythic = win.getComputedStyle(doc.documentElement).getPropertyValue("--rarity-mythic").trim();
      expect(mythic, "the mythic color is defined").not.to.equal("");
      expect(glow).to.equal(mythic);
    });
    cy.get(ts(packTestid.slots)).should("not.exist");

    cy.tick(PACK_TEAR_MS);
    // R3349000: the fixture's Mythic pull tears into its takeover first; a tap moves on to the grid.
    cy.get(ts(packTestid.takeover)).should("have.attr", "data-card", "core-096");
    // The takeover has no box of its own: its full-screen view is fixed, so the tap lands there and bubbles up.
    cy.get(`${ts(packTestid.takeover)} [data-testid="fullscreen-art"]`).click();
    cy.get(ts(packTestid.pack)).should("not.exist");
    cy.get(".pack-slot").should("have.length", 5);
    cy.get(ts(packTestid.slot(0))).should("have.attr", "data-rarity", "Mythic");
  });

  it("R5572000 a Common pack and a Mythic pack carry their best on the scene and the seam", () => {
    cy.clock();
    const common: OpenedPackResponse = {
      ...openedPack(),
      slots: openedPack().slots.map((slot) => ({ ...slot, rarity: "Common" as const, grant: { kind: "card" } as const })),
    };
    cy.mount(
      <PackScene
        pack="Core"
        opened={common}
        busy={false}
        error={null}
        left={0}
        batch={[]}
        onTear={() => undefined}
        onNext={() => undefined}
        onClose={() => undefined}
      />,
    );
    cy.get(ts(packTestid.scene)).should("have.attr", "data-best", "Common");
    // A browser's computed custom property has its var() substituted, so the seam is held to the token's own color.
    cy.get(ts(packTestid.object)).should(($object) => {
      const doc = $object[0]!.ownerDocument;
      const win = doc.defaultView!;
      const common = win.getComputedStyle(doc.documentElement).getPropertyValue("--rarity-common").trim();
      expect(common, "the common color is defined").not.to.equal("");
      expect(win.getComputedStyle($object[0]!).getPropertyValue("--tear-glow").trim()).to.equal(common);
    });
    // No takeover for a Common best: the tear deals the grid.
    cy.tick(PACK_TEAR_MS);
    cy.get(ts(packTestid.slots)).should("exist");

    cy.mount(
      <PackScene
        pack="Core"
        opened={openedPack()}
        busy={false}
        error={null}
        left={0}
        batch={[]}
        onTear={() => undefined}
        onNext={() => undefined}
        onClose={() => undefined}
      />,
    );
    cy.get(ts(packTestid.scene)).should("have.attr", "data-best", "Mythic");
    cy.get(ts(packTestid.object)).should(($object) => {
      const win = $object[0]!.ownerDocument.defaultView!;
      expect(win.getComputedStyle($object[0]!).getPropertyValue("--tear-glow").trim()).to.contain("linear-gradient");
    });
  });

  it("R5571000 a new card stamps NEW and moves the set's progress line", () => {
    cy.clock();
    const total = Object.values(CATALOG).filter((def) => def.set === "Core" && !def.token).length;
    cy.mount(
      <PackScene
        pack="Core"
        opened={openedPack()}
        collection={{ catalogVersion: "v1", entries: [] }}
        busy={false}
        error={null}
        left={0}
        batch={[]}
        onTear={() => undefined}
        onNext={() => undefined}
        onClose={() => undefined}
      />,
    );
    // The canned tear's timer is set by an effect after the mount renders: tick only once the pack shows, as the first test does.
    cy.get(ts(packTestid.pack)).should("exist");
    cy.tick(PACK_TEAR_MS);
    // R3349000: the fixture's Mythic pull tears into its takeover first; a tap moves on to the grid.
    cy.get(`${ts(packTestid.takeover)} [data-testid="fullscreen-art"]`).click();
    cy.get(ts(packTestid.flip(4))).click({ scrollBehavior: false });
    cy.get(ts(packTestid.stamp(4))).should("have.attr", "aria-label", "New card");
    cy.get(ts(packTestid.stamp(4))).should("have.text", "NEW");
    cy.get(ts(packTestid.progressLine("Core"))).should("have.text", `Core: 0 → 1 / ${String(total)}`);
  });

  it("R5573000 a held Epic back keeps its lift when the charge starts and eases back when let go early", () => {
    const back = ts(packTestid.flip(1));
    const slot = ts(packTestid.slot(1));
    const layer = ts(packTestid.charge(1));
    const lifted = `matrix(1, 0, 0, 1, 0, -${String(PACK_SLOT_LIFT_PX)})`;
    const style = (el: Element): CSSStyleDeclaration => el.ownerDocument.defaultView!.getComputedStyle(el);
    const named = (el: Element, name: string): CSSAnimation | undefined =>
      el.getAnimations().find((animation): animation is CSSAnimation => (animation as CSSAnimation).animationName === name);
    cy.clock();
    mountScene();
    // The tear's timer starts once the answered scene is drawn, so the clock moves only after it.
    cy.get(ts(packTestid.pack)).should("have.attr", "data-state", "tearing");
    cy.tick(PACK_TEAR_MS);
    // R3349000: the fixture's Mythic pull tears into its takeover first; a tap moves on to the grid.
    cy.get(`${ts(packTestid.takeover)} [data-testid="fullscreen-art"]`).click();
    cy.get(back).should("have.attr", "data-glow", "Epic");
    cy.get(back).then(($back) => {
      ($back[0] as HTMLElement & { focus(options?: { focusVisible?: boolean }): void }).focus({ focusVisible: true });
    });
    let before = 0;
    // The lift's transition runs in real time, so this retries until it lands.
    cy.get(back).should(($back) => {
      expect($back[0]!.matches(":focus-visible"), "the back has keyboard focus").to.eq(true);
      expect(style($back[0]!).transform, "the focused Epic back is lifted").to.equal(lifted);
      before = $back[0]!.getBoundingClientRect().top;
    });

    cy.get(back).trigger("pointerdown", { scrollBehavior: false });
    cy.tick(PACK_CHARGE_TICK_MS * 2);
    cy.get(slot).should("have.attr", "data-holding", "true");
    cy.get(back).should(($back) => {
      expect(style($back[0]!).transform, "the charging back keeps its lift").to.equal(lifted);
      expect(Math.abs($back[0]!.getBoundingClientRect().top - before), "the back's top holds").to.be.at.most(EDGE_EPSILON);
    });
    cy.get(layer).should(($layer) => {
      expect(named($layer[0]!, "pack-charge"), "the layer shakes").not.to.equal(undefined);
    });

    cy.get(back).trigger("pointerup", { scrollBehavior: false });
    cy.get(slot).should("have.attr", "data-settling", "true");
    cy.get(layer).should(($layer) => {
      const settle = named($layer[0]!, "pack-charge-settle");
      expect(settle, "the layer settles").not.to.equal(undefined);
      // The settle runs in real time, so the spec pins its first frame: the last charge's swell.
      settle?.pause();
      if (settle !== undefined) settle.currentTime = 0;
      expect(style($layer[0]!).transform, "the settle starts from the charge").not.to.equal("none");
    });

    cy.tick(PACK_CHARGE_SETTLE_MS);
    cy.get(slot).should("not.have.attr", "data-settling");
    cy.get(slot).should("have.attr", "data-revealed", "false");
    cy.get(layer).should(($layer) => {
      expect(style($layer[0]!).transform, "the layer rests").to.equal("none");
    });
  });

  it("R5570000 Skip to haul shows every pull of the batch, rarest first, with its tally", () => {
    const fixture = openedPack();
    const legendary: OpenedPackResponse = {
      ...fixture,
      slots: fixture.slots.map((slot) => ({ ...slot, rarity: "Legendary" as const, grant: { kind: "card" } as const })),
    };
    const rare: OpenedPackResponse = {
      ...fixture,
      slots: fixture.slots.map((slot) => ({ ...slot, rarity: "Rare" as const, grant: { kind: "card" } as const })),
    };
    cy.mount(
      <PackScene
        pack="Core"
        opened={legendary}
        busy={false}
        error={null}
        left={1}
        batch={[fixture, legendary, rare]}
        onTear={() => undefined}
        onNext={() => undefined}
        onClose={() => undefined}
      />,
    );
    // The second pack of a batch shows its skip control; the haul answers from the batch in hand.
    cy.get(ts(packTestid.skipHaul)).click();
    cy.get(ts(packTestid.haul)).should("exist");
    cy.get(".pack-haul__face").should("have.length", 3 * PACK_SLOTS);
    // The fixture's Mythic leads, enlarged at the front, the tally counting the batch.
    cy.get(ts(packTestid.haulSlot(0))).should("have.attr", "data-rarity", "Mythic");
    cy.get(ts(packTestid.haulSlot(0))).should("have.attr", "data-best-pull", "true");
    cy.get(ts(packTestid.haulTally)).should("exist");
  });

  for (const { width, height } of VIEWPORTS) {
    it(`R5570000 the haul's tally sits under the title, clear of the HUD and the ✕, at ${String(width)}x${String(height)}`, () => {
      cy.viewport(width, height);
      mountHaul();
      cy.get(ts(packTestid.haul)).should(($haul) => {
        const doc = $haul[0]!.ownerDocument;
        const tally = doc.querySelector(ts(packTestid.haulTally))!;
        const line = doc.querySelector(".pack-haul > .pack-slot__outcome")!;
        const title = doc.querySelector(".pack-scene__title")!.getBoundingClientRect();
        const face = doc.querySelector(ts(packTestid.haulSlot(0)))!.getBoundingClientRect();
        expect(tally.getBoundingClientRect().top, "the tally starts under the title").to.be.at.least(title.bottom - EDGE_EPSILON);
        const covers = [ts(packTestid.bars), ts(packTestid.close)].map((selector) => ({
          selector,
          rect: doc.querySelector(selector)!.getBoundingClientRect(),
        }));
        for (const said of [tally, line]) {
          for (const { selector, rect } of covers) {
            for (const words of textRects(said)) {
              expect(edgeOverlaps(rect, words), `${selector} covers "${said.textContent ?? ""}"`).to.equal(false);
            }
          }
        }
        expect(line.getBoundingClientRect().bottom, "the line ends above the faces").to.be.at.most(face.top + EDGE_EPSILON);
      });
      expectNoSidewaysScroll();
    });
  }

  it("R5570000 under Reduce motion the haul shows every face with no animation", () => {
    writeSettings({ reduceMotion: true });
    mountHaul();
    cy.get(".pack-haul__face").should(($faces) => {
      const win = $faces[0]!.ownerDocument.defaultView!;
      for (const [index, face] of $faces.toArray().entries()) {
        const style = win.getComputedStyle(face);
        expect(style.animationName, `face ${String(index)}'s animation`).to.equal("none");
        expect(style.opacity, `face ${String(index)}'s opacity`).to.equal("1");
      }
    });
  });

  it("R5568000 dragging the top strip past commit opens the pack", () => {
    const progress = PACK_TEAR_COMMIT_FRACTION + PACK_TEAR_FEEDBACK_STEP;
    cy.clock();
    cy.mount(<TrackedScene />);
    cy.get(ts(packTestid.tear)).should("be.visible").then(($tear) => {
      const rect = $tear[0]!.closest(ts(packTestid.object))!.getBoundingClientRect();
      expect(rect.width, "the pack has a tracked width").to.be.greaterThan(0);
      const start = rect.left;
      cy.wrap($tear)
        .trigger("pointerdown", { pointerId: 1, clientX: start })
        .trigger("pointermove", { pointerId: 1, clientX: start + rect.width * progress })
        .trigger("pointerup", { pointerId: 1, clientX: start + rect.width * progress });
    });
    cy.get(ts(packTestid.pack)).should("have.attr", "data-state", "tearing");
    cy.tick(PACK_TEAR_MS * (1 - progress));
    cy.get(ts(packTestid.takeover)).should("have.attr", "data-card", "core-096");
    cy.get(`${ts(packTestid.takeover)} [data-testid="fullscreen-art"]`).click();
    cy.get(ts(packTestid.slots)).should("exist");
  });

  for (const { width, height } of VIEWPORTS) {
    it(`skip-all lays out five whole faces, apart and on screen, at ${String(width)}x${String(height)}`, () => {
      cy.viewport(width, height);
      mountScene();
      cy.get(ts(packTestid.skipAll)).click();
      cy.get(".pack-slot .cf").should(($faces) => {
        expect($faces, "five faces").to.have.length(5);
        const win = $faces[0]!.ownerDocument.defaultView!;
        const rects = $faces.toArray().map((face) => face.getBoundingClientRect());
        for (const [index, rect] of rects.entries()) {
          expect(rect.width, `face ${String(index)} has a width`).to.be.greaterThan(0);
          expect(rect.height / rect.width, `face ${String(index)}'s height over its width`).to.be.closeTo(FACE_RATIO, RATIO_TOLERANCE);
          expect(rect.left, `face ${String(index)}'s left edge`).to.be.at.least(-EDGE_EPSILON);
          expect(rect.right, `face ${String(index)}'s right edge`).to.be.at.most(win.innerWidth + EDGE_EPSILON);
        }
        for (let a = 0; a < rects.length; a += 1) {
          for (let b = a + 1; b < rects.length; b += 1) {
            expect(edgeOverlaps(rects[a]!, rects[b]!), `faces ${String(a)} and ${String(b)} overlap`).to.equal(false);
          }
        }
      });
      cy.get(ts(packTestid.close)).should("have.attr", "aria-label", "Close");
    });
  }

  it("under Reduce motion the results show at once with no animation", () => {
    writeSettings({ reduceMotion: true });
    mountScene();
    cy.get(ts(packTestid.scene)).should("have.attr", "data-motion", "reduce");
    cy.get(ts(packTestid.pack)).should("not.exist");
    cy.get(ts(packTestid.fx)).should("not.exist");
    cy.get(".pack-slot .cf").should("have.length", 5);
    cy.get(ts(packTestid.scene)).should(($scene) => {
      const win = $scene[0]!.ownerDocument.defaultView!;
      const everything = [$scene[0]!, ...Array.from($scene[0]!.querySelectorAll("*"))];
      for (const element of everything) {
        for (const pseudo of [null, "::before", "::after"]) {
          expect(win.getComputedStyle(element, pseudo).animationName, `${element.tagName}.${element.className.toString()} ${pseudo ?? ""}`).to.equal("none");
        }
      }
    });
  });
});

describe("#1999 the pack-opening scene on a phone", () => {
  beforeEach(() => {
    __resetSettingsForTests();
  });

  after(() => {
    __resetSettingsForTests();
  });

  for (const { width, height } of PHONES) {
    const size = `${String(width)}x${String(height)}`;

    it(`sealed, the pack and the actions are taps in reach at ${size}`, () => {
      cy.viewport(width, height);
      mountScene(null);
      cy.get(ts(packTestid.pack)).should("have.attr", "data-state", "sealed");
      expectInReach(ts(packTestid.pack));
      expectInReach(ts(packTestid.skipAll));
      expectInReach(ts(packTestid.close));
      expectNoSidewaysScroll();
    });

    it(`mid-reveal, every card is on one screen clear of the HUD at ${size}`, () => {
      cy.viewport(width, height);
      cy.clock();
      mountScene();
      // The tear's timer starts once the answered scene is drawn, so the clock moves only after it.
      cy.get(ts(packTestid.pack)).should("have.attr", "data-state", "tearing");
      cy.tick(PACK_TEAR_MS);
      // R3349000: the fixture's Mythic pull tears into its takeover first; a tap moves on to the grid.
      cy.get(`${ts(packTestid.takeover)} [data-testid="fullscreen-art"]`).click();
      // The Common and the Rare turn on a tap; the Mythic and the Epic wait for a hold.
      cy.get(ts(packTestid.flip(4))).click({ scrollBehavior: false });
      cy.get(ts(packTestid.flip(3))).click({ scrollBehavior: false });
      cy.get(ts(packTestid.outcome(3))).should("exist");
      cy.get(".pack-slot").should(($slots) => {
        expect($slots, "five cards").to.have.length(5);
        const win = $slots[0]!.ownerDocument.defaultView!;
        for (const [index, slot] of $slots.toArray().entries()) {
          expect(onScreen(slot.getBoundingClientRect(), win), `card ${String(index)} is on the screen`).to.equal(true);
        }
      });
      expectHudClearOfSlots();
      for (const index of [0, 1, 2]) expectInReach(ts(packTestid.flip(index)));
      expectInReach(ts(packTestid.skipAll));
      expectInReach(ts(packTestid.close));
      expectNoSidewaysScroll();
    });

    it(`all revealed, the HUD is clear of every card and of the ✕, which is in reach at ${size}`, () => {
      cy.viewport(width, height);
      mountScene();
      cy.get(ts(packTestid.skipAll)).click({ scrollBehavior: false });
      cy.get(".pack-slot .cf").should("have.length", 5);
      expectNoSidewaysScroll();
      expectHudClearOfSlots();
      cy.get(ts(packTestid.close)).should("have.attr", "aria-label", "Close");
      expectInReach(ts(packTestid.close));
      // R3221000: the ✕ steps down under the HUD, which spans a phone's width (packs.css).
      cy.get(ts(packTestid.close)).should(($close) => {
        const hud = $close[0]!.ownerDocument.querySelector(ts(packTestid.bars))!.getBoundingClientRect();
        expect(edgeOverlaps(hud, $close[0]!.getBoundingClientRect()), "the HUD covers the ✕").to.equal(false);
      });
    });
  }
});
