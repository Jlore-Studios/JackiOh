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
import { grantTestid } from "../../../apps/web/src/economy/GrantReveal.tsx";
import { openedPack } from "../../../apps/web/src/packs/fixtures.ts";
import {
  PACK_ALTAR_REST_MS,
  PACK_CHARGE_SETTLE_MS,
  PACK_CHARGE_TICK_MS,
  PACK_DEAL_MS,
  PACK_HEAP_MS,
  PACK_HOLD_LEGENDARY_MS,
  PACK_HOLD_MS,
  PACK_HOLD_MYTHIC_MS,
  PACK_RARE_CHARGE_MS,
  PACK_RARE_COOL_MS,
  PACK_RARE_EDGE_MS,
  PACK_RARE_FACE_MS,
  PACK_RARE_TURN_MS,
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

/** R10189000: how long the whole opening's stand-in server takes: longer than the rest, so the rest covers it. */
const SLOW_ANSWER_MS = PACK_ALTAR_REST_MS * 1.5;
/** The five backs in the order the whole opening turns them, the Mythic last. */
const TURN_ORDER = [4, 3, 2, 1, 0] as const;

/** R10189000: one held pack from the tray to the empty altar, as the panel steps the scene, its answer slow. */
function WholeOpening(): React.JSX.Element {
  const [opened, setOpened] = useState<OpenedPackResponse | null>(null);
  const [busy, setBusy] = useState(false);
  const [empty, setEmpty] = useState(false);
  return (
    <PackScene
      key={empty ? "empty" : "pack"}
      pack={empty ? null : "Core"}
      held={opened === null ? 1 : 0}
      opened={empty ? null : opened}
      busy={busy}
      error={null}
      left={0}
      batch={[]}
      onTear={() => {
        setBusy(true);
        window.setTimeout(() => {
          setBusy(false);
          setOpened({ ...openedPack(), unopened: 0 });
        }, SLOW_ANSWER_MS);
      }}
      onNext={() => undefined}
      onDone={() => {
        setEmpty(true);
      }}
      onClose={() => undefined}
    />
  );
}

/** Drags the pack from its place in the tray to the middle of the altar, in steps the eye can follow. */
function dragPackToAltar(): void {
  cy.get(ts(packTestid.altar)).then(($altar) => {
    const altar = $altar[0]!.getBoundingClientRect();
    const to = { x: altar.left + altar.width / 2, y: altar.top + altar.height / 2 };
    cy.get(ts(packTestid.pack)).then(($pack) => {
      const pack = $pack[0]!.getBoundingClientRect();
      const from = { x: pack.left + pack.width / 2, y: pack.top + pack.height / 2 };
      const at = (share: number): object => ({
        pointerId: 1,
        button: 0,
        clientX: from.x + (to.x - from.x) * share,
        clientY: from.y + (to.y - from.y) * share,
        force: true,
        scrollBehavior: false,
      });
      cy.wrap($pack).trigger("pointerdown", at(0));
      for (const share of [0.2, 0.4, 0.6, 0.8, 1]) cy.wrap($pack).trigger("pointermove", at(share));
      cy.get(ts(packTestid.altar)).should("have.attr", "data-lit", "true");
      cy.wrap($pack).trigger("pointerup", at(1));
    });
  });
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

  it("R5572000 a Common pack and a Mythic pack light the seam over the same neutral backdrop", () => {
    cy.clock();
    const common: OpenedPackResponse = {
      ...openedPack(),
      slots: openedPack().slots.map((slot) => ({ ...slot, rarity: "Common" as const, grant: { kind: "card" } as const })),
    };
    // The three layers of the backdrop: the scene, the room's wall and the dimming over it.
    const backdrop = (then: (colors: string[]) => void): void => {
      cy.get(ts(packTestid.scene)).should("exist");
      cy.document().then((doc) => {
        const win = doc.defaultView!;
        const style = (selector: string): CSSStyleDeclaration => win.getComputedStyle(doc.querySelector(selector)!);
        then([
          style(ts(packTestid.scene)).backgroundColor,
          style(".pack-room__stone").fill,
          style(".pack-room__dim").backgroundColor,
        ]);
      });
    };
    let commonBackdrop: string[] = [];
    mountScene(common);
    cy.get(ts(packTestid.pack)).should("have.attr", "data-best", "Common");
    backdrop((colors) => {
      commonBackdrop = colors;
    });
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

    mountScene(openedPack());
    cy.get(ts(packTestid.pack)).should("have.attr", "data-best", "Mythic");
    backdrop((colors) => {
      expect(colors, "a Mythic pack's backdrop is a Common one's").to.deep.equal(commonBackdrop);
    });
    cy.get(ts(packTestid.object)).should(($object) => {
      const win = $object[0]!.ownerDocument.defaultView!;
      expect(win.getComputedStyle($object[0]!).getPropertyValue("--tear-glow").trim()).to.contain("linear-gradient");
    });

    mountScene(null);
    backdrop((colors) => {
      expect(colors, "and both are an unanswered pack's").to.deep.equal(commonBackdrop);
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
    // R10191000: every back grows by the hover scale under focus; an Epic one keeps its lift in the same transform.
    const lifted = `matrix(1.04, 0, 0, 1.04, 0, -${String(PACK_SLOT_LIFT_PX)})`;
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
    // R10189000: the cards fly out to their places first.
    cy.get(ts(packTestid.slots)).should("have.attr", "data-dealing", "true");
    cy.tick(PACK_DEAL_MS);
    cy.get(ts(packTestid.slots)).should("not.have.attr", "data-dealing");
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

  for (const { width, height } of VIEWPORTS) {
    it(`R10191000 the heap and its total are on screen, clear of the HUD and the ✕, at ${String(width)}x${String(height)}`, () => {
      cy.viewport(width, height);
      cy.clock();
      mountHaul();
      // An Open all of three packs lands as a heap of fifteen with its total in front.
      cy.get(ts(packTestid.heap)).should("exist");
      cy.get(ts(packTestid.heapTotal)).should("have.text", `${String(3 * PACK_SLOTS)} cards`);
      cy.get(".pack-heap__card").should("have.length", 3 * PACK_SLOTS);
      cy.get(ts(packTestid.heap)).should(($heap) => {
        const doc = $heap[0]!.ownerDocument;
        const win = doc.defaultView!;
        const total = doc.querySelector(ts(packTestid.heapTotal))!;
        expect(onScreen(total.getBoundingClientRect(), win), "the total is on the screen").to.equal(true);
        const covers = [ts(packTestid.bars), ts(packTestid.close)].map((selector) => ({
          selector,
          rect: doc.querySelector(selector)!.getBoundingClientRect(),
        }));
        for (const words of textRects(total)) {
          for (const { selector, rect } of covers) {
            expect(edgeOverlaps(rect, words), `${selector} covers "${total.textContent ?? ""}"`).to.equal(false);
          }
        }
      });
      expectNoSidewaysScroll();
      // The heap deals into the haul on its clock, the whole haul already underneath.
      cy.get(ts(packTestid.haul)).should("have.attr", "data-heaped", "true");
      cy.tick(PACK_HEAP_MS);
      cy.get(ts(packTestid.heap)).should("not.exist");
      cy.get(ts(packTestid.haul)).should("not.have.attr", "data-heaped");
      cy.get(".pack-haul__face").should("have.length", 3 * PACK_SLOTS);
    });
  }

  it("R10191000 the heap stays pinned on a scrolled 844x390 scene", () => {
    cy.viewport(844, 390);
    cy.clock();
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
    // A short landscape screen scrolls to reach Skip to haul; the scroll stays when the haul mounts.
    cy.get(ts(packTestid.pack)).should("exist");
    cy.tick(PACK_TEAR_MS);
    // R3349000: the fixture's Mythic pull tears into its takeover first; a tap moves on to the grid.
    cy.get(`${ts(packTestid.takeover)} [data-testid="fullscreen-art"]`).click();
    cy.get(ts(packTestid.slots)).should("exist");
    cy.get(ts(packTestid.scene)).then(($scene) => {
      $scene[0]!.scrollTop = $scene[0]!.scrollHeight;
    });
    cy.get(ts(packTestid.scene)).should(($scene) => {
      expect($scene[0]!.scrollTop, "the scene is scrolled").to.be.greaterThan(0);
    });
    cy.get(ts(packTestid.skipHaul)).click({ scrollBehavior: false });
    cy.get(ts(packTestid.heap)).should("exist");
    cy.get(ts(packTestid.heapTotal)).should("have.text", `${String(3 * PACK_SLOTS)} cards`);
    cy.get(ts(packTestid.heap)).should(($heap) => {
      const doc = $heap[0]!.ownerDocument;
      const win = doc.defaultView!;
      const total = doc.querySelector(ts(packTestid.heapTotal))!;
      expect(onScreen(total.getBoundingClientRect(), win), "the total is on the screen").to.equal(true);
      const covers = [ts(packTestid.bars), ts(packTestid.close)].map((selector) => ({
        selector,
        rect: doc.querySelector(selector)!.getBoundingClientRect(),
      }));
      for (const words of textRects(total)) {
        for (const { selector, rect } of covers) {
          expect(edgeOverlaps(rect, words), `${selector} covers "${total.textContent ?? ""}"`).to.equal(false);
        }
      }
    });
    expectNoSidewaysScroll();
    // A press skips the heap into the haul, whole underneath with no hold left.
    cy.get(ts(packTestid.heap)).click();
    cy.get(ts(packTestid.heap)).should("not.exist");
    cy.get(ts(packTestid.haul)).should("not.have.attr", "data-heaped");
    cy.get(".pack-haul__face").should("have.length", 3 * PACK_SLOTS);
  });

  it("R10191000 a Rare's back charges and turns away in plain sight, and the white comes in with its face", () => {
    // On the real clock: the turn's layers stay mounted after it, so nothing here races its timer.
    mountScene({ ...openedPack(), slots: openedPack().slots.map((slot) => ({ ...slot, rarity: "Rare", grant: { kind: "card" } })) });
    cy.get(ts(packTestid.slots)).should("not.have.attr", "data-dealing");
    cy.get(ts(packTestid.flip(0))).click({ scrollBehavior: false });
    cy.get(ts(packTestid.slot(0))).should(($slot) => {
      const slot = $slot[0]!;
      const layer = (name: string): HTMLElement => slot.querySelector<HTMLElement>(`.pack-slot__${name}`)!;
      const [past, white, face] = [layer("past"), layer("white"), layer("face")];
      const width = (el: HTMLElement): number => el.getBoundingClientRect().width;
      const opacity = (el: HTMLElement): number => Number(el.ownerDocument.defaultView!.getComputedStyle(el).opacity);
      // Each moment of the turn is set by hand.
      const at = (ms: number): void => {
        for (const animation of [past, white, face].flatMap((el) => el.getAnimations())) {
          animation.pause();
          animation.currentTime = ms;
        }
      };
      const full = slot.clientWidth;
      const edge = PACK_RARE_CHARGE_MS + PACK_RARE_EDGE_MS;
      const cool = edge + PACK_RARE_FACE_MS;
      for (const ms of [0, PACK_RARE_CHARGE_MS / 2, PACK_RARE_CHARGE_MS, PACK_RARE_CHARGE_MS + PACK_RARE_EDGE_MS / 2, edge - 1]) {
        at(ms);
        expect(opacity(white), `no white at ${String(ms)} ms`).to.equal(0);
        expect(opacity(past), `the back shows at ${String(ms)} ms`).to.equal(1);
      }
      at(PACK_RARE_CHARGE_MS);
      expect(width(past), "the back swells as it charges").to.be.greaterThan(full);
      at(PACK_RARE_CHARGE_MS + PACK_RARE_EDGE_MS / 2);
      expect(width(past), "the back is turning").to.be.within(1, full);
      at(edge);
      expect(width(past), "the back is edge-on").to.be.lessThan(full * 0.02);
      at(edge + PACK_RARE_FACE_MS / 4);
      expect(opacity(white), "the face turns in white").to.equal(1);
      expect(width(face), "the face is turning").to.be.within(1, full - 1);
      expect(width(white), "the white turns with it").to.be.closeTo(width(face), EDGE_EPSILON);
      at(cool);
      expect(opacity(white), "the face arrives white-hot").to.equal(1);
      expect(width(white), "over the whole face").to.be.closeTo(full, EDGE_EPSILON);
      at(cool + PACK_RARE_COOL_MS / 2);
      expect(opacity(white), "the white cools").to.be.within(0.01, 0.99);
      at(PACK_RARE_TURN_MS);
      expect(opacity(white), "the picture is left").to.equal(0);
      expect(width(face)).to.be.closeTo(full, EDGE_EPSILON);
      // With its animation taken away, as reduced motion does, neither layer covers the face.
      // Read, then put back before anything is asserted, so a retry finds the turn's animations again.
      const atRest = [past, white].map((el) => {
        el.style.animation = "none";
        const rest = opacity(el);
        el.style.animation = "";
        return rest;
      });
      expect(atRest, "no old back and no white at rest").to.deep.equal([0, 0]);
    });
  });

  it("R5568000 dragging the top strip past commit opens the pack", () => {
    const progress = PACK_TEAR_COMMIT_FRACTION + PACK_TEAR_FEEDBACK_STEP;
    cy.clock();
    cy.mount(<TrackedScene />);
    // R10189000: placed on the altar first, which spends; the crimp then tears under the finger as the pack rests.
    cy.get(ts(packTestid.pack)).click();
    cy.get(ts(packTestid.pack)).should("have.attr", "data-spot", "altar").and("have.attr", "data-state", "sealed");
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

  it("R10189000 the five cards ring the finish button, apart and on screen, at 1280x720", () => {
    mountScene();
    cy.get(ts(packTestid.skipAll)).click();
    cy.get(ts(packTestid.equip(2))).should("exist");
    cy.get(".pack-slot .cf").should("have.length", 5);
    cy.get(ts(packTestid.done)).should(($done) => {
      const doc = $done[0]!.ownerDocument;
      const win = doc.defaultView!;
      const done = $done[0]!.getBoundingClientRect();
      const hud = doc.querySelector(ts(packTestid.bars))!.getBoundingClientRect();
      const close = doc.querySelector(ts(packTestid.close))!.getBoundingClientRect();
      const slots = Array.from(doc.querySelectorAll(".pack-slot"), (slot) => slot.getBoundingClientRect());
      expect(slots, "five cards").to.have.length(5);
      for (const [index, slot] of slots.entries()) {
        expect(onScreen(slot, win), `card ${String(index)} is on the screen`).to.equal(true);
        for (const [what, box] of [["the HUD", hud], ["the ✕", close], ["Done", done]] as const) {
          expect(edgeOverlaps(slot, box), `${what} and card ${String(index)} overlap`).to.equal(false);
        }
        for (let other = index + 1; other < slots.length; other += 1) {
          expect(edgeOverlaps(slot, slots[other]!), `cards ${String(index)} and ${String(other)} overlap`).to.equal(false);
        }
      }
      // Clockwise from the upper left, the button inside them.
      const [upperLeft, upperRight, lowerRight, foot, lowerLeft] = slots as [DOMRect, DOMRect, DOMRect, DOMRect, DOMRect];
      for (const left of [upperLeft, lowerLeft]) expect(left.right).to.be.at.most(done.left);
      for (const right of [upperRight, lowerRight]) expect(right.left).to.be.at.least(done.right);
      expect(lowerLeft.top).to.be.greaterThan(upperLeft.top);
      expect(lowerRight.top).to.be.greaterThan(upperRight.top);
      expect(foot.top, "the last card closes the ring under the button").to.be.at.least(done.bottom);
      expect(hud.bottom, "the button is clear of the HUD").to.be.at.most(done.top);
    });
  });

  for (const { width, height } of [{ width: 1280, height: 720 }, { width: 390, height: 844 }] as const) {
    // On the real clock, so `--config video=true` records an opening as a player sees it.
    it(`R10189000 a whole opening, from the tray to the empty altar, at ${String(width)}x${String(height)}`, () => {
      cy.viewport(width, height);
      cy.mount(<WholeOpening />);
      cy.get(ts(packTestid.pack)).should("have.attr", "data-spot", "tray");
      dragPackToAltar();
      cy.get(ts(packTestid.pack)).should("have.attr", "data-spot", "altar").and("have.attr", "data-state", "sealed");
      // The pack sits in the socket, once it has slid there, in full color though it takes no press.
      cy.get(ts(packTestid.pack)).should(($pack) => {
        expect($pack.attr("aria-disabled"), "resting").to.equal("true");
        expect($pack[0]!.ownerDocument.defaultView!.getComputedStyle($pack[0]!).opacity, "not faded").to.equal("1");
        const pack = $pack[0]!.getBoundingClientRect();
        const altar = $pack[0]!.ownerDocument.querySelector(ts(packTestid.altar))!.getBoundingClientRect();
        expect(Math.abs(pack.left + pack.width / 2 - (altar.left + altar.width / 2)), "centered across").to.be.at.most(1);
        expect(Math.abs(pack.top + pack.height / 2 - (altar.top + altar.height / 2)), "centered down").to.be.at.most(1);
      });
      cy.get(`${ts(packTestid.takeover)} [data-testid="fullscreen-art"]`).click();
      cy.get(ts(packTestid.slots)).should("not.have.attr", "data-dealing");
      for (const index of TURN_ORDER) {
        const back = ts(packTestid.flip(index));
        cy.get(back).trigger("pointerdown", { scrollBehavior: false });
        cy.get(back).then(($back) => {
          // The Common and the Rare turn on the click, the held ones when their charge is full.
          if (index > 1) $back[0]!.click();
        });
        cy.get(ts(packTestid.slot(index))).should("have.attr", "data-revealed", "true");
        // The dropped cosmetic's own reveal plays over the scene (R3349000); taps move it on.
        if (index === 2) {
          cy.get(ts(grantTestid.scene)).click();
          cy.get(ts(grantTestid.scene)).click();
          cy.get(ts(grantTestid.scene)).should("not.exist");
        }
      }
      cy.get(ts(packTestid.done)).click({ scrollBehavior: false });
      cy.get(ts(packTestid.scene)).should("have.attr", "data-dissolving", "true");
      cy.get(ts(packTestid.altarEmpty)).should("be.visible");
      cy.get(ts(packTestid.roomShop)).should("be.visible");
    });
  }

  for (const { width, height } of [{ width: 1280, height: 720 }, { width: 390, height: 844 }] as const) {
    // On the real clock, so `--config video=true` records each rarity's turn as a player sees it.
    it(`R10191000 a pack of every rarity, turned by hand, at ${String(width)}x${String(height)}`, () => {
      cy.viewport(width, height);
      const fixture = openedPack();
      // The shared fixture has no Legendary pull, so this pack names one slot of each rarity.
      const every: OpenedPackResponse = {
        ...fixture,
        slots: (["Common", "Rare", "Epic", "Legendary", "Mythic"] as const).map((rarity, index) => ({
          ...fixture.slots[index]!,
          rarity,
          grant: { kind: "card" } as const,
        })),
      };
      cy.mount(
        <PackScene
          pack="Core"
          opened={every}
          busy={false}
          error={null}
          left={0}
          batch={[]}
          onTear={() => undefined}
          onNext={() => undefined}
          onClose={() => undefined}
        />,
      );
      // A Mythic pull tears into its takeover first; a tap moves on to the grid.
      cy.get(`${ts(packTestid.takeover)} [data-testid="fullscreen-art"]`).click();
      cy.get(ts(packTestid.slots)).should("not.have.attr", "data-dealing");
      // The Common and the Rare turn on a tap; the Epic, the Legendary and the Mythic wait for a hold.
      cy.get(ts(packTestid.flip(0))).click({ scrollBehavior: false });
      cy.get(ts(packTestid.stamp(0))).should("exist");
      cy.get(ts(packTestid.flip(1))).click({ scrollBehavior: false });
      cy.get(ts(packTestid.slot(1))).should("have.attr", "data-rare-turn", "true");
      cy.get(ts(packTestid.stamp(1))).should("exist");
      for (const [index, hold] of [
        [2, PACK_HOLD_MS],
        [3, PACK_HOLD_LEGENDARY_MS],
        [4, PACK_HOLD_MYTHIC_MS],
      ] as const) {
        expect(hold, `slot ${String(index)} holds for ${String(hold)} ms`).to.be.greaterThan(0);
        cy.get(ts(packTestid.flip(index))).trigger("pointerdown", { scrollBehavior: false });
        cy.get(ts(packTestid.slot(index))).should("have.attr", "data-revealed", "true");
      }
      // Every flipped card keeps its outline once its stamp lands.
      cy.get(".pack-slot .pack-slot__new").should("have.length", 5);
    });

    // On the real clock, so `--config video=true` records an Open all from its heap to its haul.
    it(`R10191000 an Open all from its heap to its haul, at ${String(width)}x${String(height)}`, () => {
      cy.viewport(width, height);
      const batch = [openedPack(), openedPack()];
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
      cy.get(ts(packTestid.heap)).should("exist");
      cy.get(ts(packTestid.heapTotal)).should("have.text", `${String(2 * PACK_SLOTS)} cards`);
      cy.get(ts(packTestid.heap)).should("not.exist");
      cy.get(ts(packTestid.haul)).should("exist");
      cy.get(".pack-haul__face").should("have.length", 2 * PACK_SLOTS);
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

    it(`R10189000 sealed, the altar, the pack and the actions are in reach at ${size}`, () => {
      cy.viewport(width, height);
      cy.mount(
        <PackScene
          pack="Core"
          held={3}
          others={[
            { pack: "global", count: 1 },
            { pack: "Classic", count: 2 },
            { pack: "Meditative", count: 12 },
          ]}
          opened={null}
          busy={false}
          error={null}
          left={0}
          batch={[]}
          onTear={() => undefined}
          onNext={() => undefined}
          onClose={() => undefined}
        />,
      );
      for (const testid of [packTestid.altar, packTestid.pack, packTestid.roomStack("global"), packTestid.skipAll, packTestid.close]) {
        expectInReach(ts(testid));
      }
      cy.get(ts(packTestid.pack)).should(($pack) => {
        const doc = $pack[0]!.ownerDocument;
        const box = (testid: string): DOMRect => doc.querySelector(ts(testid))!.getBoundingClientRect();
        const pack = $pack[0]!.getBoundingClientRect();
        expect(edgeOverlaps(pack, box(packTestid.altar)), "the pack starts off the altar").to.equal(false);
        expect(edgeOverlaps(pack, box(packTestid.skipAll)), "the actions are clear of the pack").to.equal(false);
        expect(edgeOverlaps(box(packTestid.roomCount), box(packTestid.skipAll)), "and of its count").to.equal(false);
      });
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
      // R10191000: the Rare's line waits for its turn to cool.
      cy.tick(PACK_RARE_TURN_MS);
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
