// The pointer drag layer (`./DragLayer.tsx`, S9, R384, R510, R658): presses become drags
// past the threshold and releases travel the usual target path. The drags themselves are
// proved through `<Game/>` in `test/ux/drag-layer.test.tsx`, `test/ux/drag-continue.test.tsx`
// and `test/ux/drag-blocked.test.tsx`; here the layer's idle mount is pinned, so a layer
// that renders where none belongs fails colocated with the source, and so is what the layer
// measures (the reticle, the arrow's origin, the ghost's place), which needs boxes jsdom does
// not lay out.

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { CATALOG } from "@jackioh/cards";
import type { ActionBody, PlayerView } from "@jackioh/shared";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState, type ReactElement } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { CHINESE } from "../../cards/chinese.ts";
import { __resetSettingsForTests } from "../../settings/index.ts";
import { baseView, card, emptySide, unit } from "../../test/fixtures.ts";
import { IDLE, type Interaction } from "../actions.ts";
import { CatalogContext, lookupFromDefs } from "../catalog.ts";
import { gigaTargetTestid } from "../giga.ts";
import DragLayer from "./DragLayer.tsx";
import { currentLanding, dropPointOfTestid } from "./landing.ts";

afterEach(() => {
  cleanup();
  document.documentElement.removeAttribute("data-dragging");
});

describe("DragLayer idle", () => {
  it("mounts with no drag drawn", () => {
    render(
      <DragLayer
        view={baseView()}
        legal={[]}
        interaction={IDLE}
        onInteraction={() => undefined}
        onAction={vi.fn()}
      />,
    );
    expect(screen.queryByTestId("drag-layer")).toBeNull();
    expect(screen.queryByTestId("drag-blocked")).toBeNull();
  });
});

/**
 * h1 plays in lanes 3 or 4; s1 is a spell dropped anywhere on the board; g1 is a GIGA unit for lanes 1 or
 * 3; u1 attacks e1 or the hero; `q"2`, whose id holds a quote, attacks e1.
 */
function dragView(): PlayerView {
  return baseView({
    you: emptySide("p1", {
      hand: [
        card({ instanceId: "h1", defId: "core-008", cost: 3 }),
        card({ instanceId: "s1", defId: "core-005", cost: 1 }),
        card({ instanceId: "g1", defId: "core-008", cost: 3, keywords: [{ kind: "GIGA" }] }),
      ],
      units: [unit("p1", { instanceId: "u1" }), unit("p1", { instanceId: 'q"2' }), null, null, null],
    }),
    opponent: emptySide("p2", {
      hand: { count: 3 },
      units: [unit("p2", { instanceId: "e1" }), null, null, null, null],
    }),
  });
}

const LEGAL: readonly ActionBody[] = [
  { type: "play", instanceId: "h1", zone: { row: "units", lane: 3 } },
  { type: "play", instanceId: "h1", zone: { row: "units", lane: 4 } },
  { type: "play", instanceId: "s1" },
  { type: "play", instanceId: "g1", zone: { row: "units", lane: 1 } },
  { type: "play", instanceId: "g1", zone: { row: "units", lane: 3 } },
  { type: "attack", attackerId: "u1", targetId: "e1" },
  { type: "attack", attackerId: "u1", targetId: "hero-p2" },
  { type: "attack", attackerId: 'q"2', targetId: "e1" },
];

function zone(row: "units" | "backrow", lane: number, child?: ReactElement): ReactElement {
  return (
    <div data-testid={`zone-you-${row}-${String(lane)}`} data-side="you" data-row={row} data-lane={String(lane)}>
      {child}
    </div>
  );
}

function Board(props: { onAction?: (body: ActionBody) => void; view?: PlayerView; queuing?: boolean }): ReactElement {
  // One view for the whole test, as a board shows until the next arrives (a landed card waits for a newer one).
  const [view] = useState(() => props.view ?? dragView());
  const [interaction, setInteraction] = useState<Interaction>(IDLE);
  return (
    <div data-testid="board">
      <div data-testid="hand-card-h1">h1</div>
      <div data-testid="hand-card-s1">s1</div>
      <div data-testid="hand-card-g1">g1</div>
      {zone("units", 1, <div data-testid="card-u1"><span className="name">u1</span></div>)}
      {zone("units", 2, <div data-testid='card-q"2'><span className="name">q2</span></div>)}
      {zone("units", 3)}
      {zone("units", 4)}
      {zone("backrow", 1)}
      {zone("backrow", 2)}
      <div data-testid={gigaTargetTestid("units", 1)} />
      <div data-testid="zone-opponent-units-1" data-side="opponent" data-row="units" data-lane="1">
        <div data-testid="card-e1">e1</div>
      </div>
      <div data-testid="hero-opponent">
        <span className="hero-health">30</span>
      </div>
      <DragLayer
        view={view}
        legal={LEGAL}
        interaction={interaction}
        onInteraction={setInteraction}
        onAction={props.onAction ?? (() => undefined)}
        queuing={props.queuing}
      />
    </div>
  );
}

const POINTER = 1;
let under: Element[] = [];

const el = (testid: string): HTMLElement => screen.getByTestId(testid);

/** Lays `element` out at this box while it is on the page; off it, a browser gives a zero box, as jsdom always does. */
function boxed(element: Element, left: number, top: number, width: number, height: number): void {
  element.getBoundingClientRect = () => {
    const box = element.isConnected ? { left, top, width, height } : { left: 0, top: 0, width: 0, height: 0 };
    return { ...box, right: box.left + box.width, bottom: box.top + box.height, x: box.left, y: box.top, toJSON: () => ({}) };
  };
}

function nameOf(card: Element): Element {
  const name = card.querySelector(".name");
  if (name === null) throw new Error("the card has no name");
  return name;
}

function gemOf(hero: Element): Element {
  const gem = hero.querySelector(".hero-health");
  if (gem === null) throw new Error("the hero has no health gem");
  return gem;
}

/** Presses `source` and moves past the threshold over the bare board. */
function lift(source: Element): void {
  under = [source];
  fireEvent.pointerDown(source, { pointerId: POINTER, button: 0, clientX: 200, clientY: 400 });
  under = [el("board")];
  fireEvent.pointerMove(window, { pointerId: POINTER, clientX: 200, clientY: 380 });
}

/** One move of the lifted pointer with `stack` under it (nothing: off the board). */
function moveOver(stack: readonly Element[], x = 200, y = 360): void {
  under = [...stack];
  fireEvent.pointerMove(window, { pointerId: POINTER, clientX: x, clientY: y });
}

function hover(source: Element, target: Element): void {
  lift(source);
  moveOver([target]);
}

function release(x = 200, y = 360): void {
  fireEvent.pointerUp(window, { pointerId: POINTER, button: 0, clientX: x, clientY: y });
}

function reticleBox(): { left: string; top: string; translate: string; width: string; height: string } {
  const { left, top, translate, width, height } = el("drag-reticle").style;
  return { left, top, translate, width, height };
}

function arrowOrigin(): { cx: string | null; cy: string | null } {
  const origin = el("drag-arrow").querySelector(".drag-arrow-origin");
  return { cx: origin?.getAttribute("cx") ?? null, cy: origin?.getAttribute("cy") ?? null };
}

beforeEach(() => {
  under = [];
  document.elementsFromPoint = (() => under) as Document["elementsFromPoint"];
});

afterEach(() => {
  delete (document as Partial<Document>).elementsFromPoint;
  localStorage.clear();
  __resetSettingsForTests();
});

describe("B36 B37 the reticle sits on what it targets", () => {
  it("B36 a zone's pad is centred on the zone and spans its box", () => {
    render(<Board />);
    boxed(el("zone-you-units-3"), 100, 50, 80, 120);
    hover(el("hand-card-h1"), el("zone-you-units-3"));
    expect(el("drag-reticle")).toHaveAttribute("data-shape", "pad");
    expect(reticleBox()).toEqual({ left: "0px", top: "0px", translate: "140px 110px", width: "80px", height: "120px" });
  });

  it("B37 an enemy unit's frame is centred on its card and stands RETICLE_FRAME_OUTSET_PX outside it", () => {
    render(<Board />);
    boxed(el("card-e1"), 500, 40, 90, 130);
    hover(el("card-u1"), el("card-e1"));
    expect(el("drag-reticle")).toHaveAttribute("data-shape", "frame");
    expect(reticleBox()).toEqual({ left: "0px", top: "0px", translate: "545px 105px", width: "102px", height: "142px" });
  });

  it("B37 a hero is ringed at its health gem, the gem's longer side plus RETICLE_GEM_MARGIN_PX across", () => {
    render(<Board />);
    boxed(el("hero-opponent"), 300, 20, 120, 160);
    boxed(gemOf(el("hero-opponent")), 340, 150, 30, 28);
    hover(el("card-u1"), el("hero-opponent"));
    expect(el("drag-reticle")).toHaveAttribute("data-shape", "ring");
    expect(reticleBox()).toEqual({ left: "0px", top: "0px", translate: "355px 164px", width: "40px", height: "40px" });
  });

  it("B37 a hero's ring is never under RETICLE_GEM_MIN_PX across, however small its gem", () => {
    render(<Board />);
    boxed(el("hero-opponent"), 300, 20, 120, 160);
    boxed(gemOf(el("hero-opponent")), 340, 150, 16, 20);
    hover(el("card-u1"), el("hero-opponent"));
    expect(reticleBox()).toEqual({ left: "0px", top: "0px", translate: "348px 160px", width: "36px", height: "36px" });
  });

  it("B37 a hero drawn with no gem is ringed at its centre, as wide as its shorter side and never under RETICLE_MIN_PX", () => {
    render(<Board />);
    gemOf(el("hero-opponent")).remove();
    boxed(el("hero-opponent"), 300, 20, 100, 60);
    hover(el("card-u1"), el("hero-opponent"));
    expect(reticleBox()).toEqual({ left: "0px", top: "0px", translate: "350px 50px", width: "60px", height: "60px" });
    cleanup();

    render(<Board />);
    gemOf(el("hero-opponent")).remove();
    boxed(el("hero-opponent"), 300, 20, 30, 100);
    hover(el("card-u1"), el("hero-opponent"));
    expect(reticleBox()).toEqual({ left: "0px", top: "0px", translate: "315px 70px", width: "44px", height: "44px" });
  });

  it("#4995 a GIGA card's pad is centred on its 2x2 block and spans all four zones", () => {
    render(<Board />);
    boxed(el("zone-you-units-1"), 100, 120, 80, 50);
    boxed(el("zone-you-units-2"), 190, 120, 80, 50);
    boxed(el("zone-you-backrow-1"), 100, 180, 80, 50);
    boxed(el("zone-you-backrow-2"), 190, 180, 80, 50);
    hover(el("hand-card-g1"), el(gigaTargetTestid("units", 1)));
    expect(el("drag-reticle")).toHaveAttribute("data-target", gigaTargetTestid("units", 1));
    expect(el("drag-reticle")).toHaveAttribute("data-shape", "pad");
    expect(reticleBox()).toEqual({ left: "0px", top: "0px", translate: "185px 175px", width: "170px", height: "110px" });
  });

  it("#4995 a GIGA pad with a zone of its block missing from the page draws no reticle", () => {
    render(<Board />);
    el("zone-you-backrow-2").remove();
    hover(el("hand-card-g1"), el(gigaTargetTestid("units", 1)));
    expect(el("drag-reticle")).toHaveAttribute("data-target", gigaTargetTestid("units", 1));
    expect(el("drag-reticle").style.display).toBe("none");
  });
});

describe("JJ9 a play dropped to be queued", () => {
  it("JJ9 is handed on, and its card does not land: it is in the hand still", () => {
    for (const queuing of [false, true]) {
      const onAction = vi.fn();
      render(<Board onAction={onAction} queuing={queuing} />);
      hover(el("hand-card-h1"), el("zone-you-units-3"));
      release();
      expect(onAction.mock.calls).toEqual([[LEGAL[0]]]);
      expect(screen.queryByTestId("drag-landing") === null).toBe(queuing);
      cleanup();
    }
  });
});

describe("B37 the arrow starts at the card it lifted", () => {
  it("B37 the arrow's origin is its attacker's centre, pressed anywhere on the card", () => {
    render(<Board />);
    boxed(el("card-u1"), 100, 500, 80, 100);
    // A press on the card's name, inside it: the card itself is what the arrow starts from.
    lift(nameOf(el("card-u1")));
    expect(arrowOrigin()).toEqual({ cx: "140", cy: "550" });
  });

  it("B37 a card whose id holds a quote is still the card the arrow starts from", () => {
    render(<Board />);
    boxed(el('card-q"2'), 190, 500, 80, 100);
    lift(nameOf(el('card-q"2')));
    expect(el("drag-arrow")).toHaveAttribute("data-from", 'card-q"2');
    expect(arrowOrigin()).toEqual({ cx: "230", cy: "550" });
  });

  it("B37 a card that leaves the page mid-drag keeps the arrow where it last stood", () => {
    render(<Board />);
    boxed(el("card-u1"), 100, 500, 80, 100);
    lift(el("card-u1"));
    el("card-u1").remove();
    moveOver([el("hero-opponent")], 260, 300);
    expect(el("drag-reticle")).toHaveAttribute("data-target", "hero-opponent");
    expect(arrowOrigin()).toEqual({ cx: "140", cy: "550" });
  });
});

describe("B38 a drag holds the pointer it lifted with until it ends", () => {
  it("B38 Escape lets go of the pointer the drag captured, and of none it does not hold", () => {
    for (const holds of [true, false]) {
      render(<Board />);
      const source = el("card-u1");
      let captured: number | null = null;
      const releasePointerCapture = vi.fn();
      source.setPointerCapture = (pointerId: number) => {
        // A capture the browser refused (the pointer already gone) leaves none held.
        if (holds) captured = pointerId;
      };
      source.hasPointerCapture = (pointerId: number) => captured === pointerId;
      source.releasePointerCapture = releasePointerCapture;
      lift(source);
      fireEvent.keyDown(window, { key: "Escape" });
      expect(screen.queryByTestId("drag-layer")).toBeNull();
      if (holds) expect(releasePointerCapture).toHaveBeenCalledWith(POINTER);
      else expect(releasePointerCapture).not.toHaveBeenCalled();
      cleanup();
    }
  });
});

describe("#3347 a card goes home, or lands, from where its ghost is", () => {
  it("#3347 a card let go over nothing springs back from its ghost's centre to its slot's centre", () => {
    render(<Board />);
    boxed(el("hand-card-h1"), 10, 600, 60, 80);
    lift(el("hand-card-h1"));
    // The ghost rides above the pointer (a finger), so where it is is not where the pointer is.
    boxed(el("drag-ghost"), 380, 150, 80, 100);
    moveOver([], 500, 300);
    release(500, 300);
    const home = el("drag-returning-card");
    expect(home.style.left).toBe("40px");
    expect(home.style.top).toBe("640px");
    expect(home.style.translate).toBe("");
    expect(home.style.getPropertyValue("--return-dx")).toBe("380px");
    expect(home.style.getPropertyValue("--return-dy")).toBe("-440px");
  });

  it("#7502 the spring-home ghost keeps left/top and no inline translate", () => {
    render(<Board />);
    boxed(el("hand-card-h1"), 10, 600, 60, 80);
    lift(el("hand-card-h1"));
    expect(el("drag-ghost").style.left).toBe("");
    moveOver([], 500, 300);
    release(500, 300);
    const home = el("drag-returning-card");
    expect(home.style.left).not.toBe("");
    expect(home.style.top).not.toBe("");
    expect(home.style.translate).toBe("");
  });

  it("#7502 .drag-ghost sits at the origin and will-change names translate, not left/top", () => {
    const css = readFileSync(join(dirname(fileURLToPath(import.meta.url)), "drag.css"), "utf8");
    const rule = /\n\.drag-ghost \{([^}]*)\}/.exec(css)?.[1] ?? "";
    expect(rule).toMatch(/left:\s*0;/);
    expect(rule).toMatch(/top:\s*0;/);
    expect(rule).toMatch(/will-change:\s*translate;/);
    expect(rule).not.toMatch(/will-change:[^;]*(left|top)/);
  });

  it("#3347 a card played lands from its ghost's centre, not the pointer's", () => {
    const onAction = vi.fn();
    render(<Board onAction={onAction} />);
    lift(el("hand-card-h1"));
    boxed(el("drag-ghost"), 380, 150, 80, 100);
    moveOver([el("zone-you-units-3")], 500, 300);
    release(500, 300);
    expect(onAction).toHaveBeenCalledWith(LEGAL[0]);
    expect(dropPointOfTestid("hand-card-h1")).toEqual({ x: 420, y: 200 });

    // A layer that goes (the game left) takes its landing with it, so no hand keeps the card out.
    cleanup();
    expect(currentLanding()).toBeNull();
  });
});

describe("#7125 a move re-renders exactly when what it draws changes", () => {
  it("#7125 a spell dropped anywhere turns invalid off the board and valid back on it", () => {
    render(<Board />);
    lift(el("hand-card-s1"));
    expect(el("drag-ghost")).toHaveAttribute("data-valid", "true");
    moveOver([]);
    expect(el("drag-ghost")).toHaveAttribute("data-valid", "false");
    moveOver([el("board")]);
    expect(el("drag-ghost")).toHaveAttribute("data-valid", "true");
  });

  it("#7125 the reticle follows the pointer from one zone onto the next, boxes alike", () => {
    render(<Board />);
    hover(el("hand-card-h1"), el("zone-you-units-3"));
    expect(el("drag-reticle")).toHaveAttribute("data-target", "zone-you-units-3");
    moveOver([el("zone-you-units-4")]);
    expect(el("drag-reticle")).toHaveAttribute("data-target", "zone-you-units-4");
  });

  it("#7125 a hovered zone that moves or resizes takes its reticle with it, one side at a time", () => {
    render(<Board />);
    const target = el("zone-you-units-3");
    // Wider than tall, so the reticle's size (the shorter side) holds while the width changes.
    boxed(target, 100, 50, 80, 60);
    hover(el("hand-card-h1"), target);
    expect(reticleBox()).toEqual({ left: "0px", top: "0px", translate: "140px 80px", width: "80px", height: "60px" });

    boxed(target, 110, 50, 80, 60);
    moveOver([target]);
    expect(reticleBox()).toEqual({ left: "0px", top: "0px", translate: "150px 80px", width: "80px", height: "60px" });

    boxed(target, 110, 60, 80, 60);
    moveOver([target]);
    expect(reticleBox()).toEqual({ left: "0px", top: "0px", translate: "150px 90px", width: "80px", height: "60px" });

    // As wide again, about the same centre.
    boxed(target, 100, 60, 100, 60);
    moveOver([target]);
    expect(reticleBox()).toEqual({ left: "0px", top: "0px", translate: "150px 90px", width: "100px", height: "60px" });

    // Taller than wide now, so the size (the width) holds while the height changes next.
    boxed(target, 100, 40, 60, 100);
    moveOver([target]);
    expect(reticleBox()).toEqual({ left: "0px", top: "0px", translate: "130px 90px", width: "60px", height: "100px" });

    boxed(target, 100, 30, 60, 120);
    moveOver([target]);
    expect(reticleBox()).toEqual({ left: "0px", top: "0px", translate: "130px 90px", width: "60px", height: "120px" });
  });

  it("#7125 a hero's ring grows with its gem about the same centre", () => {
    render(<Board />);
    boxed(el("hero-opponent"), 300, 20, 120, 160);
    boxed(gemOf(el("hero-opponent")), 340, 150, 30, 28);
    hover(el("card-u1"), el("hero-opponent"));
    expect(reticleBox()).toEqual({ left: "0px", top: "0px", translate: "355px 164px", width: "40px", height: "40px" });

    boxed(gemOf(el("hero-opponent")), 335, 145, 40, 38);
    moveOver([el("hero-opponent")]);
    expect(reticleBox()).toEqual({ left: "0px", top: "0px", translate: "355px 164px", width: "50px", height: "50px" });
  });

  it("#7125 a hovered zone that leaves the page takes its reticle with it", () => {
    render(<Board />);
    const target = el("zone-you-units-3");
    boxed(target, 100, 50, 80, 120);
    hover(el("hand-card-h1"), target);
    expect(el("drag-reticle").style.display).toBe("");
    target.remove();
    moveOver([target]);
    expect(el("drag-reticle").style.display).toBe("none");

    // And back: the reticle with it.
    el("board").append(target);
    moveOver([target]);
    expect(reticleBox()).toEqual({ left: "0px", top: "0px", translate: "140px 110px", width: "80px", height: "120px" });
  });
});

describe("#8424 the ghost shows the card's cost and stats as the hand's face does", () => {
  /** A hand of the one card `over` describes (core-008 prints 1 mana, 4/4; core-024 costs X; core-100 costs 100), lifted. */
  function ghostOf(defId: string, over: Parameters<typeof card>[0]): HTMLElement {
    const view = dragView();
    view.you.hand = [card({ instanceId: "h1", defId, ...over })];
    render(<Board view={view} />);
    lift(el("hand-card-h1"));
    return el("drag-ghost");
  }
  const part = (ghost: HTMLElement, name: string): Element => {
    const found = ghost.querySelector(`.drag-ghost-${name}`);
    if (found === null) throw new Error(`the ghost has no ${name}`);
    return found;
  };

  it("#8424 an X-cost card reads X on its ghost, not 0", () => {
    const cost = part(ghostOf("core-024", { cost: 0 }), "cost");
    expect(cost.textContent).toBe("X");
  });

  it("#8424 a discounted card's ghost cost is data-tone down, a raised one's up", () => {
    expect(part(ghostOf("core-008", { cost: 0 }), "cost").getAttribute("data-tone")).toBe("down");
    cleanup();
    expect(part(ghostOf("core-008", { cost: 3 }), "cost").getAttribute("data-tone")).toBe("up");
    cleanup();
    expect(part(ghostOf("core-008", { cost: 1 }), "cost").getAttribute("data-tone")).toBe("base");
  });

  it("#8424 a buffed unit's ghost attack carries data-tone buffed, a reduced one's reduced", () => {
    // A hand unit's view carries its attack and health (printed plus what it gained in hand); the face compares
    // them with the printed 4/4. Only `damaged` is out of reach: a hand card has no wounds.
    const buffed = ghostOf("core-008", { attack: 6, health: 5 });
    expect(part(buffed, "attack").getAttribute("data-tone")).toBe("buffed");
    expect(part(buffed, "attack").textContent).toBe("6");
    expect(part(buffed, "health").getAttribute("data-tone")).toBe("buffed");
    expect(part(buffed, "health").textContent).toBe("5");
    cleanup();
    const reduced = ghostOf("core-008", { attack: 2, health: 3 });
    expect(part(reduced, "attack").getAttribute("data-tone")).toBe("reduced");
    expect(part(reduced, "attack").textContent).toBe("2");
    expect(part(reduced, "health").getAttribute("data-tone")).toBe("reduced");
    expect(part(reduced, "health").textContent).toBe("3");
    cleanup();
    const plain = ghostOf("core-008", {});
    expect(part(plain, "attack").getAttribute("data-tone")).toBe("base");
    expect(part(plain, "health").getAttribute("data-tone")).toBe("base");
  });

  it("#8424 a three-digit cost carries data-digits 3 on the ghost", () => {
    const cost = part(ghostOf("core-100", { cost: 100 }), "cost");
    expect(cost.textContent).toBe("100");
    expect(cost.getAttribute("data-digits")).toBe("3");
    cleanup();
    expect(part(ghostOf("core-008", { cost: 1 }), "cost").hasAttribute("data-digits")).toBe(false);
  });
});

describe("R9598000 the ghost's language", () => {
  it("R9598000 R1301 a flagged card's ghost marks its name and its text zh-CN, and an English card's does not", () => {
    const hand = (chinese: boolean): PlayerView =>
      baseView({ you: emptySide("p1", { hand: [card({ instanceId: "h1", defId: "core-002", cost: 3, ...(chinese ? { chinese } : {}) })] }) });
    const partsOf = (chinese: boolean): (string | null)[] => {
      render(
        <CatalogContext.Provider value={lookupFromDefs(CATALOG)}>
          <Board view={hand(chinese)} />
        </CatalogContext.Provider>,
      );
      lift(el("hand-card-h1"));
      const parts = [...el("drag-ghost").querySelectorAll(".drag-ghost-name, .drag-ghost-text")];
      if (chinese) expect(parts[0]?.textContent).toBe(CHINESE["core-002"]?.name);
      expect(parts).toHaveLength(2);
      cleanup();
      return parts.map((part) => part.getAttribute("lang"));
    };
    expect(partsOf(true)).toEqual(["zh-CN", "zh-CN"]);
    expect(partsOf(false)).toEqual([null, null]);
  });
});
