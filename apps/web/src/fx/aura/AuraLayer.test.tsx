// R2787000: the aura layer over the shown view. Every browser API comes in through `seams`: a fixed box
// for every aura, a frame source the test runs by hand and a visibility it toggles. R3337003: an
// Anomaly's backdrop on the page.

import type { BackrowView, GameEvent, PlayerId, PlayerView } from "@jackioh/shared";
import { act, cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import { anomalyArtUri } from "../../cards/art/svg.ts";
import { baseView, emptySide, faceDownBackrow, faceUpBackrow, resetIds, unit } from "../../test/fixtures.ts";
import { CATALOG } from "../../wire/cards.ts";
import { setReducedMotion } from "../../test/setup.ts";
import { __resetSettingsForTests, writeSettings } from "../../settings/store.ts";
import { entryAura, FX_CARD_TABLE } from "../cards/tables.ts";
import { parseFxCardText } from "../cards/test/tableText.ts";
import { AURA_LOOK_NAMES, AURA_SIGNATURE_LOOK_NAMES, auraLookSpec } from "./looks.ts";
import { AURA_BOUNDARY_REST_OPACITY, AURA_BOUNDARY_SPARKS, AURA_EDGE_REST_OPACITY, AURA_FADE_IN_MS, AURA_FADE_OUT_MS, AURA_PARTICLE_SHARE, AURA_PULSE_ACTIVE_MS, AURA_PULSE_MAX_MS, AURA_PULSE_MIN_MS, FX_PARTICLE_CAP_MOBILE } from "../constants.ts";
import { resetFxSettingsForTests, setFxSettings } from "../settings.ts";
import { resetShedForTests, setShedLevel, setShedPointer, SHED_AURAS, SHED_FULL } from "../shed.ts";
import type { FxSurface } from "../surface.ts";
import type { FxBox, FxFrameSource, FxVisibility } from "../types.ts";
import AuraLayer, { AURA_CANVAS_TESTID, AURA_LAYER_TESTID, type AuraSeams } from "./AuraLayer.tsx";
import { BOARD_MOVED_EVENT } from "../anchors.ts";
import { auraTestid, auraZones, planAuras } from "./plan.ts";
import { played, resolved } from "../../test/fxPlan.ts";

beforeEach(() => {
  localStorage.clear();
  resetFxSettingsForTests();
  __resetSettingsForTests();
});

afterEach(() => {
  cleanup();
  setReducedMotion(false);
  resetFxSettingsForTests();
  __resetSettingsForTests();
  resetShedForTests();
  localStorage.clear();
});

/** plan.test.ts's table: every look and every scope once. */
const TABLE = parseFxCardText(
  "aura.json5",
  `{
    "core-014": { aura: { look: "storm", scope: "side" } },
    "core-046": { aura: { look: "void", scope: "board" } },
    "classic-042": { aura: { look: "toxic", scope: "zone" } },
    "classic-075": { aura: { look: "holy", palette: "Fire", scope: "lane" } },
    "meditative-040": { aura: { look: "bloom", scope: "board" } },
    "meditativeplus-009": { aura: { look: "arcane", scope: "side" } },
    "stinkyscape-155": { aura: { look: "drift", scope: "side" } },
    "core-018": { aura: { look: "frost", scope: "zone" } },
    "core-035": { aura: { look: "ember", scope: "side" } },
  }`,
);

/** A 2D context with every method and property; FxLayer.test.tsx's. */
function recordingContext(canvas: HTMLCanvasElement): CanvasRenderingContext2D {
  const state: Record<string, unknown> = {
    canvas,
    globalAlpha: 1,
    globalCompositeOperation: "source-over",
    fillStyle: "#000000",
  };
  return new Proxy(state, {
    get(target, key) {
      if (typeof key !== "string") return undefined;
      if (key in target) return target[key];
      return (): undefined => undefined;
    },
    set(target, key, value) {
      if (typeof key === "string") target[key] = value;
      return true;
    },
  }) as unknown as CanvasRenderingContext2D;
}

function stubSurface(canvas: HTMLCanvasElement): FxSurface {
  return {
    canvas,
    ctx: recordingContext(canvas),
    dpr: () => 1,
    width: () => 1280,
    height: () => 720,
    resize: () => undefined,
    clear: () => undefined,
    dispose: () => undefined,
  };
}

const BOX: FxBox = { x: 300, y: 200, width: 90, height: 126 };

function fakeSeams(width = 1280) {
  let t = 50_000;
  let nextHandle = 1;
  let hidden = false;
  const pending = new Map<number, (timestampMs: number) => void>();
  const requested: number[] = [];
  const cancelled: number[] = [];
  const listeners = new Set<() => void>();
  const frames: FxFrameSource = {
    request(callback) {
      const handle = nextHandle;
      nextHandle += 1;
      pending.set(handle, callback);
      requested.push(handle);
      return handle;
    },
    cancel(handle) {
      cancelled.push(handle);
      pending.delete(handle);
    },
  };
  const visibility: FxVisibility = {
    hidden: () => hidden,
    subscribe: (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
  };
  const seams: Partial<AuraSeams> = {
    now: () => t,
    frames,
    visibility,
    surface: stubSurface,
    measure: () => BOX,
    viewportWidth: () => width,
    seed: 11,
    table: TABLE,
  };
  const runFrames = (): void => {
    const due = [...pending.values()];
    pending.clear();
    for (const callback of due) callback(t);
  };
  return {
    seams,
    requested,
    cancelled,
    pending: (): number => pending.size,
    setHidden(next: boolean): void {
      hidden = next;
      act(() => {
        for (const listener of listeners) listener();
      });
    },
    pump(ms: number, step = 10): void {
      act(() => {
        const end = t + ms;
        runFrames();
        while (t + step <= end) {
          t += step;
          runFrames();
        }
      });
    },
  };
}

type Fx = ReturnType<typeof fakeSeams>;
type Slot = BackrowView | null;

function field(owner: PlayerId, defId: string, over: Partial<Extract<BackrowView, { faceDown: false }>> = {}): Extract<BackrowView, { faceDown: false }> {
  return faceUpBackrow(owner, { defId, type: defId === "core-018" ? "Field Trap" : "Field Spell", ...over }) as Extract<BackrowView, { faceDown: false }>;
}

function board(you: readonly Slot[], opponent: readonly Slot[], viewer: PlayerId = "p1", over: Partial<PlayerView> = {}): PlayerView {
  const other: PlayerId = viewer === "p1" ? "p2" : "p1";
  const pad = (slots: readonly Slot[]): Slot[] => [...slots, null, null, null, null, null].slice(0, 5);
  return baseView({
    viewer,
    active: viewer,
    you: emptySide(viewer, { backrow: pad(you) }),
    opponent: emptySide(other, { hand: { count: 4 }, backrow: pad(opponent) }),
    ...over,
  });
}

const fieldKey = (slot: { instanceId: string }): string => `field-${slot.instanceId}`;

function mount(view: PlayerView, fx: Fx, latest?: PlayerView) {
  const tree = (shown: PlayerView, newest?: PlayerView) => (
    <div className="game">
      <AuraLayer view={shown} latest={newest} seams={fx.seams} />
    </div>
  );
  const utils = render(tree(view, latest));
  const game = utils.container.firstElementChild as HTMLElement;
  return {
    show: (next: PlayerView, newest?: PlayerView): void => {
      utils.rerender(tree(next, newest));
    },
    layer: (): HTMLElement | null => game.querySelector<HTMLElement>(`[data-testid="${AURA_LAYER_TESTID}"]`),
    canvas: (): HTMLElement | null => game.querySelector<HTMLElement>(`[data-testid="${AURA_CANVAS_TESTID}"]`),
    aura: (key: string): HTMLElement | null => game.querySelector<HTMLElement>(`[data-testid="${auraTestid(key)}"]`),
    auras: (): HTMLElement[] => [...game.querySelectorAll<HTMLElement>(".aura")],
  };
}

const modifierAdded = (player: PlayerId, modifierId: string): GameEvent => ({ type: "modifierChanged", player, modifierId, added: true });

describe("R2787000 the aura layer", () => {
  it("R2787000 a Field Spell's arrival begins its aura and it stands after AURA_FADE_IN_MS; its leaving ends it and it is gone after AURA_FADE_OUT_MS", () => {
    resetIds();
    const fx = fakeSeams();
    const empty = board([], []);
    const m = mount(empty, fx);
    expect(m.layer()).toBeNull();
    const suppressive = field("p1", "core-046");
    m.show(board([suppressive], []));
    const aura = m.aura(fieldKey(suppressive));
    expect(aura).toHaveAttribute("data-aura-phase", "begin");
    expect(aura).toHaveAttribute("data-aura-look", "void");
    expect(aura).toHaveAttribute("data-aura-scope", "board");
    expect(m.canvas()).not.toBeNull();
    expect(fx.pending()).toBe(1);
    fx.pump(AURA_FADE_IN_MS - 20);
    expect(m.aura(fieldKey(suppressive))).toHaveAttribute("data-aura-phase", "begin");
    fx.pump(20);
    expect(m.aura(fieldKey(suppressive))).toHaveAttribute("data-aura-phase", "standing");
    m.show(empty);
    expect(m.aura(fieldKey(suppressive))).toHaveAttribute("data-aura-phase", "end");
    fx.pump(AURA_FADE_OUT_MS);
    expect(m.aura(fieldKey(suppressive))).toBeNull();
    expect(m.layer()).toBeNull();
    expect(fx.pending()).toBe(0);
  });

  it("R2787000 auras the first view already shows stand without a begin, two at once, in their looks and scopes, and no definition reaches the page", () => {
    resetIds();
    const fx = fakeSeams();
    const suppressive = field("p1", "core-046");
    const weapons = field("p2", "core-014");
    const m = mount(board([suppressive], [null, null, weapons]), fx);
    expect(m.auras()).toHaveLength(2);
    expect(m.aura(fieldKey(suppressive))).toHaveAttribute("data-aura-phase", "standing");
    expect(m.aura(fieldKey(weapons))).toHaveAttribute("data-aura-phase", "standing");
    expect(m.aura(fieldKey(weapons))).toHaveAttribute("data-aura-look", "storm");
    expect(m.aura(fieldKey(weapons))).toHaveAttribute("data-aura-scope", "side");
    // R7602000: no tint layer; the edge rests at the rest opacity, pulseless until the loop fires.
    expect(m.aura(fieldKey(suppressive))?.style.getPropertyValue("--aura-tint")).toBe("");
    expect(m.aura(fieldKey(suppressive))?.style.getPropertyValue("--aura-edge")).toBe(String(AURA_EDGE_REST_OPACITY));
    expect(m.aura(fieldKey(suppressive))).toHaveAttribute("data-aura-pulse", "off");
    expect(m.aura(fieldKey(suppressive))?.style.left).toBe(`${String(BOX.x)}px`);
    expect(m.layer()).toHaveAttribute("data-aura", "on");
    expect(m.layer()).toHaveAttribute("aria-hidden", "true");
    expect(document.body.innerHTML).not.toMatch(/core-\d{3}/);
  });

  it("R2787000 a face-down card wears no aura, for the viewer p1 and for p2", () => {
    resetIds();
    const fx = fakeSeams();
    const m = mount(board([field("p1", "core-018", { unrevealed: true })], [faceDownBackrow, faceDownBackrow]), fx);
    expect(m.layer()).toBeNull();
    m.show(board([field("p2", "core-018", { unrevealed: true })], [faceDownBackrow, faceDownBackrow], "p2"));
    expect(m.layer()).toBeNull();
    const revealed = field("p2", "core-018");
    m.show(board([revealed], [faceDownBackrow], "p2"));
    expect(m.aura(fieldKey(revealed))).toHaveAttribute("data-aura-look", "frost");
  });

  it("R2787000 auras stack by the ruling: a zone and its lane bury a side and a board aura over the same zone", () => {
    resetIds();
    const fx = fakeSeams();
    const toxins = field("p1", "classic-042");
    const argusland = field("p2", "classic-075");
    const weapons = field("p1", "core-014");
    const suppressive = field("p1", "core-046");
    const m = mount(board([toxins, null, weapons, null, suppressive], [argusland]), fx);
    expect(m.auras().map((aura) => aura.dataset.testid).sort()).toEqual([auraTestid(fieldKey(toxins)), auraTestid(fieldKey(argusland))].sort());
    // The nearest is drawn last, on top.
    expect(m.auras().at(-1)).toBe(m.aura(fieldKey(toxins)));
  });

  it("R2787000 the frame loop runs while an aura shows, stops while the tab is hidden and asks again when it comes back", () => {
    resetIds();
    const fx = fakeSeams();
    mount(board([field("p1", "core-046")], []), fx);
    expect(fx.pending()).toBe(1);
    fx.pump(100);
    expect(fx.pending()).toBe(1);
    const asked = fx.requested.length;
    fx.setHidden(true);
    expect(fx.pending()).toBe(0);
    expect(fx.cancelled.length).toBeGreaterThan(0);
    fx.pump(100);
    expect(fx.requested.length).toBe(asked);
    fx.setHidden(false);
    expect(fx.pending()).toBe(1);
    expect(fx.requested.length).toBe(asked + 1);
  });

  it("R2787000 without a 2D context the loop runs only until every aura has settled", () => {
    resetIds();
    const fx = fakeSeams();
    fx.seams.surface = () => null;
    const m = mount(board([], []), fx);
    const suppressive = field("p1", "core-046");
    m.show(board([suppressive], []));
    expect(fx.pending()).toBe(1);
    fx.pump(AURA_FADE_IN_MS + 20);
    expect(m.aura(fieldKey(suppressive))).toHaveAttribute("data-aura-phase", "standing");
    expect(fx.pending()).toBe(0);
  });

  it("R2787000 under reduced motion an aura is a still edge: no canvas, no frame, no fill and no begin", () => {
    resetIds();
    setReducedMotion(true);
    const fx = fakeSeams();
    const suppressive = field("p1", "core-046");
    const m = mount(board([suppressive], []), fx);
    expect(m.layer()).toHaveAttribute("data-aura", "still");
    expect(m.layer()).toHaveAttribute("data-aura-motes", "0");
    expect(m.canvas()).toBeNull();
    // R7602000: a faint edge, never a fill and never a loop.
    expect(m.aura(fieldKey(suppressive))?.style.getPropertyValue("--aura-tint")).toBe("");
    expect(m.aura(fieldKey(suppressive))?.style.getPropertyValue("--aura-edge")).toBe(String(AURA_EDGE_REST_OPACITY));
    const weapons = field("p1", "core-014");
    m.show(board([suppressive, weapons], []));
    expect(m.aura(fieldKey(weapons))).toHaveAttribute("data-aura-phase", "standing");
    m.show(board([weapons], []));
    expect(m.aura(fieldKey(suppressive))).toBeNull();
    expect(fx.requested).toEqual([]);
  });

  it("R2787000 the settings panel's Reduce motion stills it too", () => {
    resetIds();
    writeSettings({ reduceMotion: true });
    const fx = fakeSeams();
    const m = mount(board([field("p1", "core-046")], []), fx);
    expect(m.layer()).toHaveAttribute("data-aura", "still");
    expect(m.canvas()).toBeNull();
    expect(fx.requested).toEqual([]);
  });

  it("R2787000 with the effects intensity off there is no aura at all, and turning them on begins none", () => {
    resetIds();
    setFxSettings({ intensity: "off" });
    const fx = fakeSeams();
    const suppressive = field("p1", "core-046");
    const m = mount(board([suppressive], []), fx);
    expect(m.layer()).toBeNull();
    expect(fx.requested).toEqual([]);
    act(() => {
      setFxSettings({ intensity: "normal" });
    });
    expect(m.aura(fieldKey(suppressive))).toHaveAttribute("data-aura-phase", "standing");
  });

  it("R2787000 at the phone's particle cap eight auras together keep within AURA_PARTICLE_SHARE of it", () => {
    resetIds();
    const fx = fakeSeams(390);
    const toxins = (owner: PlayerId) => field(owner, "classic-042");
    const m = mount(board([toxins("p1"), toxins("p1"), toxins("p1"), toxins("p1"), toxins("p1")], [toxins("p2"), toxins("p2"), toxins("p2")]), fx);
    expect(m.auras()).toHaveLength(8);
    const motes = Number(m.layer()?.dataset.auraMotes);
    expect(motes).toBeGreaterThan(0);
    expect(motes).toBeLessThanOrEqual(Math.floor(AURA_PARTICLE_SHARE * FX_PARTICLE_CAP_MOBILE));
  });

  it("R2787000 a modifier a readable play added wears that card's aura once the shown view lists it, and a viewer change forgets its source", () => {
    resetIds();
    const fx = fakeSeams();
    const before = board([], []);
    const events = [played("p1", "c9", "core-035"), modifierAdded("p1", "m5"), resolved("p1", "c9", "core-035")];
    const after = board([], [], "p1", { events });
    after.you.modifiers = [{ id: "m5", label: "Your Spells cost (1) less" }];
    const m = mount(before, fx);
    // The newest view has the modifier; the board still shows the one before it.
    m.show(before, after);
    expect(m.layer()).toBeNull();
    m.show(after, after);
    expect(m.aura("mod-p1-m5")).toHaveAttribute("data-aura-phase", "begin");
    expect(m.aura("mod-p1-m5")).toHaveAttribute("data-aura-look", "ember");
    expect(m.aura("mod-p1-m5")).toHaveAttribute("data-aura-scope", "side");
    // The other seat takes over: its window never saw the play.
    const handedOver = board([], [], "p2");
    handedOver.opponent.modifiers = [{ id: "m5", label: "Your Spells cost (1) less" }];
    m.show(handedOver, handedOver);
    expect(m.aura("mod-p1-m5")).toHaveAttribute("data-aura-phase", "end");
    fx.pump(AURA_FADE_OUT_MS);
    expect(m.layer()).toBeNull();
  });
});

describe("R7602000 sparse auras without a fill", () => {
  const ALL_LOOKS = [...AURA_LOOK_NAMES, ...AURA_SIGNATURE_LOOK_NAMES];

  it("R7602000 no aura paints a fill over its box: no tint layer for every shared and signature look", () => {
    // Shared looks: real catalog defIds wearing one look each in the test table, one aura per mount
    // (side auras over the same zones stack to AURA_MAX_PER_ZONE).
    const sharedIds = Object.keys(CATALOG).slice(0, AURA_LOOK_NAMES.length);
    expect(sharedIds).toHaveLength(AURA_LOOK_NAMES.length);
    const table = parseFxCardText(
      "all-looks.json5",
      JSON.stringify(Object.fromEntries(sharedIds.map((defId, i) => [defId, { aura: { look: AURA_LOOK_NAMES[i], scope: "side" } }]))),
      CATALOG,
    );
    const unitBoard = (defId: string): PlayerView =>
      baseView({
        viewer: "p1",
        active: "p1",
        you: emptySide("p1", { units: [unit("p1", { defId })] }),
        opponent: emptySide("p2", { hand: { count: 4 } }),
      });
    ALL_LOOKS.forEach((look, i) => {
      resetIds();
      const fx = fakeSeams();
      let m: ReturnType<typeof mount>;
      if (i < AURA_LOOK_NAMES.length) {
        fx.seams.table = table;
        m = mount(board([field("p1", sharedIds[i]!)], []), fx);
      } else {
        // A signature's own look, worn by its card alone (R3389000) in the real table
        // (fakeSeams carries the shared test table, which knows no signature).
        fx.seams.table = FX_CARD_TABLE;
        const wearer = [...FX_CARD_TABLE].find(([, entry]) => entryAura(entry)?.look === look)?.[0];
        expect(wearer, look).toBeDefined();
        if (wearer === undefined) return;
        const aura = entryAura(FX_CARD_TABLE.get(wearer));
        const defType = CATALOG[wearer]?.type;
        if (aura?.scope === "tile") {
          m = mount(unitBoard(wearer), fx);
        } else if (defType === "Field Spell" || defType === "Field Trap") {
          m = mount(board([field("p1", wearer, { type: defType })], []), fx);
        } else {
          // Any other card's aura stands with what its play installed (R2787000).
          const before = board([], []);
          const events = [played("p1", "c9", wearer), modifierAdded("p1", "m5"), resolved("p1", "c9", wearer)];
          const after = board([], [], "p1", { events });
          after.you.modifiers = [{ id: "m5", label: "A lasting modifier" }];
          m = mount(before, fx);
          m.show(after, after);
        }
      }
      expect(m.auras(), look).toHaveLength(1);
      const el = m.auras()[0]!;
      expect(el, look).toHaveAttribute("data-aura-look", look);
      expect(el.style.getPropertyValue("--aura-tint"), look).toBe("");
      expect(Number(el.style.getPropertyValue("--aura-edge")), look).toBeLessThanOrEqual(AURA_EDGE_REST_OPACITY);
      cleanup();
    });
  });

  it("R7602000 a pulse flares the edge from rest and fades back, between the named interval", () => {
    resetIds();
    const fx = fakeSeams();
    const suppressive = field("p1", "core-046");
    const m = mount(board([suppressive], []), fx);
    const aura = (): HTMLElement | null => m.aura(fieldKey(suppressive));
    expect(aura()).toHaveAttribute("data-aura-pulse", "off");
    // The loop writes the pulse onto the div: pump until it flares, inside the longest interval.
    let flaredAt: number | null = null;
    for (let t = 0; t < AURA_PULSE_MAX_MS; t += 250) {
      fx.pump(250);
      if (aura()?.dataset.auraPulse === "on") {
        flaredAt = t + 250;
        break;
      }
    }
    expect(flaredAt).not.toBeNull();
    expect(flaredAt ?? Infinity).toBeGreaterThanOrEqual(AURA_PULSE_MIN_MS - 250);
    expect(aura()?.style.getPropertyValue("--aura-edge")).toBe(String(auraLookSpec("void").edge));
    fx.pump(AURA_PULSE_ACTIVE_MS + 500);
    expect(aura()).toHaveAttribute("data-aura-pulse", "off");
    expect(aura()?.style.getPropertyValue("--aura-edge")).toBe(String(AURA_EDGE_REST_OPACITY));
  });

  it("R7602000 under reduced motion there is no canvas, no loop and no fill", () => {
    resetIds();
    setReducedMotion(true);
    const fx = fakeSeams();
    const m = mount(board([field("p1", "core-046")], []), fx);
    expect(m.canvas()).toBeNull();
    expect(fx.requested).toEqual([]);
    expect(m.auras()).toHaveLength(1);
    expect(m.auras()[0]?.style.getPropertyValue("--aura-tint")).toBe("");
    expect(m.auras()[0]).toHaveAttribute("data-aura-pulse", "off");
  });
});

describe("R3337003 an Anomaly's backdrop", () => {
  const wormhole: GameEvent = { type: "boardReplaced", player: "p1", anomaly: "WH" };

  it("R3337003 an Anomaly's backdrop stands over its caster's side with its code and picture until the side is replaced again, and none under reduced motion", () => {
    resetIds();
    const fx = fakeSeams();
    const before = board([], []);
    const laid = board([], [], "p1", { events: [wormhole] });
    const m = mount(before, fx);
    // The newest view has the lay; the board still shows the one before it.
    m.show(before, laid);
    expect(m.layer()).toBeNull();
    m.show(laid, laid);
    const backdrop = m.aura("anomaly-p1");
    expect(backdrop).toHaveAttribute("data-anomaly", "WH");
    expect(backdrop).toHaveAttribute("data-aura-look", "void");
    expect(backdrop).toHaveAttribute("data-aura-scope", "side");
    expect(backdrop).toHaveAttribute("data-aura-phase", "begin");
    // Its picture is the card art's own, the board's (B27: the layer itself draws no image).
    const picture = backdrop?.querySelector(".aura-picture");
    expect(picture).toHaveAttribute("data-art-anomaly", "WH");
    expect((picture as HTMLElement | null)?.style.backgroundImage).toContain(anomalyArtUri("WH", false));
    // A Field Spell's aura carries neither.
    const weapons = field("p2", "core-014");
    const both = board([], [weapons], "p1", { events: [wormhole] });
    m.show(both, both);
    expect(m.aura(fieldKey(weapons))).not.toHaveAttribute("data-anomaly");
    expect(m.aura(fieldKey(weapons))?.querySelector(".aura-picture")).toBeNull();
    // Replaced again with no Anomaly, it ends.
    const cleared = board([], [], "p1", { events: [wormhole, { type: "boardReplaced", player: "p1" }] });
    m.show(cleared, cleared);
    expect(m.aura("anomaly-p1")).toHaveAttribute("data-aura-phase", "end");
    fx.pump(AURA_FADE_OUT_MS);
    expect(m.layer()).toBeNull();
  });

  it("R3337003 reduced motion, the media query's or the panel's, lays no backdrop", () => {
    resetIds();
    setReducedMotion(true);
    const laid = board([], [], "p1", { events: [wormhole] });
    const still = mount(laid, fakeSeams());
    expect(still.aura("anomaly-p1")).toBeNull();
    expect(still.layer()).toBeNull();
    cleanup();
    setReducedMotion(false);
    writeSettings({ reduceMotion: true });
    const panel = mount(laid, fakeSeams());
    expect(panel.aura("anomaly-p1")).toBeNull();
    act(() => {
      writeSettings({ reduceMotion: false });
    });
    expect(panel.aura("anomaly-p1")).toHaveAttribute("data-anomaly", "WH");
  });
});

describe("R3351000 the living game's shared shed order", () => {
  it("R3351000 at the far auras stage the auras far from the pointer halve their motes and the one under it keeps them", () => {
    resetIds();
    resetShedForTests();
    // Two auras in different boxes: the zone aura near, the side aura far.
    const near: FxBox = { x: 0, y: 0, width: 100, height: 100 };
    const far: FxBox = { x: 500, y: 500, width: 100, height: 100 };
    const fx = fakeSeams();
    fx.seams.measure = (testids) => (testids.length > 2 ? far : near);
    const view = board([field("p1", "core-014")], [field("p2", "classic-042")]);
    const m = mount(view, fx);
    expect(m.auras()).toHaveLength(2);
    // Each aura draws its whole budget of 24 motes (AURA_MOTES_PER_AURA at normal intensity).
    expect(m.layer()).toHaveAttribute("data-aura-motes", "48");
    // Shed to the far auras stage with the pointer over the zone aura: the side aura halves.
    act(() => {
      setShedLevel(SHED_AURAS);
      setShedPointer({ x: 50, y: 50 });
    });
    expect(m.layer()).toHaveAttribute("data-aura-motes", "36");
    // With no pointer known every aura counts as far.
    act(() => {
      setShedPointer(null);
    });
    expect(m.layer()).toHaveAttribute("data-aura-motes", "24");
    // Recovery draws whole again.
    act(() => {
      setShedLevel(SHED_FULL);
    });
    expect(m.layer()).toHaveAttribute("data-aura-motes", "48");
  });

  it("#8427 ten re-renders with the same view read the zones zero times", () => {
    resetIds();
    resetShedForTests();
    const fx = fakeSeams();
    let measures = 0;
    fx.seams.measure = () => {
      measures += 1;
      return { x: 0, y: 0, width: 100, height: 100 };
    };
    const view = board([field("p1", "core-014")], []);
    const m = mount(view, fx);
    expect(m.auras()).toHaveLength(1);
    expect(measures).toBeGreaterThan(0);
    const measured = measures;
    for (let i = 0; i < 10; i += 1) m.show(view);
    expect(measures).toBe(measured);
  });

  it("#8427 a view that adds or removes an aura measures again", () => {
    resetIds();
    resetShedForTests();
    const fx = fakeSeams();
    let measures = 0;
    fx.seams.measure = () => {
      measures += 1;
      return { x: 0, y: 0, width: 100, height: 100 };
    };
    const first = field("p1", "core-014");
    const m = mount(board([first], []), fx);
    let measured = measures;
    m.show(board([first, field("p1", "core-046")], []));
    expect(m.auras()).toHaveLength(2);
    expect(measures).toBeGreaterThan(measured);
    measured = measures;
    // A removed aura stays in the layer while it fades out, so the zones it covered are measured when it is gone.
    m.show(board([first], []));
    fx.pump(AURA_FADE_OUT_MS + 100);
    expect(m.auras()).toHaveLength(1);
    expect(measures).toBeGreaterThan(measured);
  });

  it("#8427 a resize, a scroll and BOARD_MOVED_EVENT each measure again", () => {
    resetIds();
    resetShedForTests();
    const fx = fakeSeams();
    let measures = 0;
    fx.seams.measure = () => {
      measures += 1;
      return { x: 0, y: 0, width: 100, height: 100 };
    };
    mount(board([field("p1", "core-014")], []), fx);
    for (const event of [new Event("resize"), new Event("scroll"), new Event(BOARD_MOVED_EVENT)]) {
      const measured = measures;
      act(() => {
        window.dispatchEvent(event);
      });
      expect(measures, event.type).toBeGreaterThan(measured);
    }
  });

  it("#8427 a phase change of a standing aura alone does not measure", () => {
    resetIds();
    resetShedForTests();
    const fx = fakeSeams();
    let measures = 0;
    fx.seams.measure = () => {
      measures += 1;
      return { x: 0, y: 0, width: 100, height: 100 };
    };
    const arriving = field("p1", "core-014");
    const m = mount(board([], []), fx);
    m.show(board([arriving], []));
    expect(m.aura(fieldKey(arriving))).toHaveAttribute("data-aura-phase", "begin");
    const measured = measures;
    fx.pump(AURA_FADE_IN_MS + 100);
    expect(m.aura(fieldKey(arriving))).toHaveAttribute("data-aura-phase", "standing");
    expect(measures).toBe(measured);
  });

  it("#8427 a resize of the board's own box measures again", () => {
    resetIds();
    resetShedForTests();
    const observed: Element[] = [];
    let fire: () => void = () => undefined;
    let disconnected = 0;
    class FakeResizeObserver {
      constructor(callback: () => void) {
        fire = callback;
      }
      observe(target: Element): void {
        observed.push(target);
      }
      unobserve(): void {}
      disconnect(): void {
        disconnected += 1;
      }
    }
    vi.stubGlobal("ResizeObserver", FakeResizeObserver);
    try {
      const view = board([field("p1", "core-014")], []);
      const zones = auraZones(planAuras(view, new Map(), TABLE, new Map())[0]!);
      // A board holding the first zone the aura covers, outside the layer's own `.game`.
      const boardEl = document.createElement("div");
      boardEl.className = "board";
      const zone = document.createElement("div");
      zone.setAttribute("data-testid", zones[0]!);
      boardEl.appendChild(zone);
      document.body.appendChild(boardEl);
      try {
        const fx = fakeSeams();
        let measures = 0;
        fx.seams.measure = () => {
          measures += 1;
          return { x: 0, y: 0, width: 100, height: 100 };
        };
        const m = mount(view, fx);
        expect(m.auras()).toHaveLength(1);
        expect(observed).toEqual([boardEl]);
        const measured = measures;
        act(() => {
          fire();
        });
        expect(measures).toBeGreaterThan(measured);
        cleanup();
        expect(disconnected).toBeGreaterThan(0);
      } finally {
        boardEl.remove();
      }
    } finally {
      vi.unstubAllGlobals();
    }
  });

  it("R3351000 pointer moves below the far auras stage re-render and re-measure nothing", () => {
    resetIds();
    resetShedForTests();
    // Two auras in different boxes: the zone aura near, the side aura far.
    const near: FxBox = { x: 0, y: 0, width: 100, height: 100 };
    const far: FxBox = { x: 500, y: 500, width: 100, height: 100 };
    const fx = fakeSeams();
    let measures = 0;
    fx.seams.measure = (testids) => {
      measures += 1;
      return testids.length > 2 ? far : near;
    };
    const view = board([field("p1", "core-014")], [field("p2", "classic-042")]);
    const m = mount(view, fx);
    expect(m.auras()).toHaveLength(2);
    expect(m.layer()).toHaveAttribute("data-aura-motes", "48");
    const measured = measures;
    // Pointer moves at stage 0 change no snapshot: no re-render, no new measure, no mote change.
    act(() => {
      setShedPointer({ x: 10, y: 10 });
    });
    act(() => {
      setShedPointer({ x: 600, y: 600 });
    });
    act(() => {
      setShedPointer({ x: 50, y: 50 });
    });
    expect(measures).toBe(measured);
    expect(m.layer()).toHaveAttribute("data-aura-motes", "48");
  });

  it("R3351000 at the far-auras stage a pointer moving inside one aura re-renders nothing; crossing to another does", () => {
    resetIds();
    resetShedForTests();
    // Two auras in different boxes: the zone aura near, the side aura far.
    const near: FxBox = { x: 0, y: 0, width: 100, height: 100 };
    const far: FxBox = { x: 500, y: 500, width: 100, height: 100 };
    const fx = fakeSeams();
    let measures = 0;
    fx.seams.measure = (testids) => {
      measures += 1;
      return testids.length > 2 ? far : near;
    };
    const m = mount(board([field("p1", "core-014")], [field("p2", "classic-042")]), fx);
    act(() => {
      setShedLevel(SHED_AURAS);
      setShedPointer({ x: 50, y: 50 });
    });
    expect(m.layer()).toHaveAttribute("data-aura-motes", "36");
    // #3674: moves inside the near aura leave the auras under the pointer as they were: no re-render, no new measure.
    const measured = measures;
    act(() => {
      setShedPointer({ x: 10, y: 10 });
    });
    act(() => {
      setShedPointer({ x: 90, y: 90 });
    });
    expect(measures).toBe(measured);
    expect(m.layer()).toHaveAttribute("data-aura-motes", "36");
    // Leaving it re-renders: every aura is far, and each halves. #8427: the same auras are not measured again.
    act(() => {
      setShedPointer({ x: 300, y: 300 });
    });
    expect(measures).toBe(measured);
    expect(m.layer()).toHaveAttribute("data-aura-motes", "24");
    // Crossing into the other: it draws whole.
    const left = measures;
    act(() => {
      setShedPointer({ x: 550, y: 550 });
    });
    expect(measures).toBe(left);
    expect(m.layer()).toHaveAttribute("data-aura-motes", "36");
  });

  it("R3351000 at the far-auras stage every aura whose box holds the pointer keeps its whole budget", () => {
    resetIds();
    resetShedForTests();
    // Two auras over one box (a side's and a zone's overlap on the board): the pointer is over both.
    const box: FxBox = { x: 0, y: 0, width: 100, height: 100 };
    const fx = fakeSeams();
    fx.seams.measure = () => box;
    const m = mount(board([field("p1", "core-014")], [field("p2", "classic-042")]), fx);
    act(() => {
      setShedLevel(SHED_AURAS);
      setShedPointer({ x: 50, y: 50 });
    });
    expect(m.layer()).toHaveAttribute("data-aura-motes", "48");
    act(() => {
      setShedPointer({ x: 300, y: 300 });
    });
    expect(m.layer()).toHaveAttribute("data-aura-motes", "24");
  });
});

describe("R9199000 The Gauntlet's boundary on the layer", () => {
  const boundaryFx = (width = 1280): Fx => {
    const fx = fakeSeams(width);
    fx.seams.table = FX_CARD_TABLE;
    return fx;
  };
  const gauntlet = (owner: PlayerId) => field(owner, "stinkyscape-157");
  const edgeOf = (el: HTMLElement | null): number => Number(el?.style.getPropertyValue("--aura-edge"));

  it("R9199000 the boundary begins, stands and ends with the shown view, and stands on a first view", () => {
    resetIds();
    const fx = boundaryFx();
    const empty = board([], []);
    const m = mount(empty, fx);
    const out = board([], [gauntlet("p2")]);
    m.show(out);
    expect(m.aura("arena")).toHaveAttribute("data-aura-phase", "begin");
    expect(m.aura("arena")).toHaveAttribute("data-aura-scope", "arena");
    expect(m.aura("arena")).toHaveAttribute("data-aura-look", "storm");
    fx.pump(AURA_FADE_IN_MS);
    expect(m.aura("arena")).toHaveAttribute("data-aura-phase", "standing");
    expect(m.layer()?.innerHTML ?? "").not.toMatch(/stinkyscape|Gauntlet/i);
    m.show(empty);
    expect(m.aura("arena")).toHaveAttribute("data-aura-phase", "end");
    fx.pump(AURA_FADE_OUT_MS);
    expect(m.layer()).toBeNull();

    cleanup();
    const loaded = mount(out, boundaryFx());
    expect(loaded.aura("arena")).toHaveAttribute("data-aura-phase", "standing");
  });

  it("R9199000 its line rests at AURA_BOUNDARY_REST_OPACITY after a frame and between pulses, and other auras still rest at AURA_EDGE_REST_OPACITY", () => {
    resetIds();
    const fx = boundaryFx();
    const suppressive = field("p1", "core-046");
    const m = mount(board([suppressive], [gauntlet("p2")]), fx);
    const peak = auraLookSpec("storm").edge;
    expect(AURA_BOUNDARY_REST_OPACITY).toBeLessThan(peak);
    expect(edgeOf(m.aura("arena"))).toBe(AURA_BOUNDARY_REST_OPACITY);
    expect(edgeOf(m.aura(fieldKey(suppressive)))).toBe(AURA_EDGE_REST_OPACITY);
    fx.pump(10);
    expect(edgeOf(m.aura("arena"))).toBe(AURA_BOUNDARY_REST_OPACITY);
    expect(edgeOf(m.aura(fieldKey(suppressive)))).toBe(AURA_EDGE_REST_OPACITY);
    // Until a pulse flares it, then once that pulse is over.
    let waited = 0;
    while (m.aura("arena")?.getAttribute("data-aura-pulse") !== "on" && waited <= AURA_PULSE_MAX_MS) {
      fx.pump(50);
      waited += 50;
    }
    expect(m.aura("arena")).toHaveAttribute("data-aura-pulse", "on");
    expect(edgeOf(m.aura("arena"))).toBe(peak);
    fx.pump(AURA_PULSE_ACTIVE_MS + 50);
    expect(m.aura("arena")).toHaveAttribute("data-aura-pulse", "off");
    expect(edgeOf(m.aura("arena"))).toBe(AURA_BOUNDARY_REST_OPACITY);
  });

  it("R9199000 reduced motion draws the line still with no canvas, and intensity off or Low graphics draws nothing", () => {
    resetIds();
    const view = board([gauntlet("p1")], []);
    setReducedMotion(true);
    const still = boundaryFx();
    const m = mount(view, still);
    expect(m.layer()).toHaveAttribute("data-aura", "still");
    expect(m.canvas()).toBeNull();
    expect(still.requested).toHaveLength(0);
    expect(edgeOf(m.aura("arena"))).toBe(AURA_BOUNDARY_REST_OPACITY);
    cleanup();
    setReducedMotion(false);

    setFxSettings({ intensity: "off" });
    expect(mount(view, boundaryFx()).layer()).toBeNull();
    cleanup();
    resetFxSettingsForTests();

    act(() => {
      writeSettings({ lowGraphics: true });
    });
    expect(mount(view, boundaryFx()).layer()).toBeNull();
  });

  it("R9199000 its sparks keep within their cap and the auras' particle share", () => {
    resetIds();
    const alone = mount(board([gauntlet("p1")], []), boundaryFx());
    expect(alone.layer()).toHaveAttribute("data-aura-motes", String(AURA_BOUNDARY_SPARKS));
    cleanup();
    // Both seats' Gauntlets and seven other auras on a phone.
    const others = ["core-014", "core-046", "classic-042", "classic-075"];
    const crowded = mount(board([gauntlet("p1"), ...others.map((id) => field("p1", id))], [gauntlet("p2"), ...others.slice(1).map((id) => field("p2", id))]), boundaryFx(390));
    expect(crowded.aura("arena")).not.toBeNull();
    const motes = Number(crowded.layer()?.getAttribute("data-aura-motes"));
    expect(motes).toBeGreaterThan(0);
    expect(motes).toBeLessThanOrEqual(Math.floor(AURA_PARTICLE_SHARE * FX_PARTICLE_CAP_MOBILE));
  });
});
