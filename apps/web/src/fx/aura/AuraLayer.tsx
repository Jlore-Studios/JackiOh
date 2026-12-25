// R2787000: the aura layer, the standing look of every Field Spell, Field Trap and lasting modifier the
// shown view holds (plan.ts), over the zone, lane, side or board it covers: sparse motes per aura on one
// canvas driven by one frame loop (loop.ts) that runs only while an aura shows and never while the page
// is hidden. Each aura begins and ends with the shown view, so nothing begins at mount. Reduced motion
// leaves the edge still at rest, with no canvas and no loop; the effects intensity `off` draws nothing.
// Components take the view and nothing else (CLAUDE.md rule 7): no definition reaches the page (R202).
//
// R7602000: no aura paints a fill over its box. The edge glow rests at a hairline (AURA_EDGE_REST_OPACITY)
// and flares to the look's own only while the drift's pulse fires (`data-aura-pulse`), which the loop
// writes onto each aura's div every frame; at rest the divs carry the rest opacity, pulseless.
//
// R9199000: an `arena` aura is a marked line, not a glow: its edge rests at AURA_BOUNDARY_REST_OPACITY, its
// drift runs energy along it, and it draws at most AURA_BOUNDARY_SPARKS motes.
//
// R3337003: an Anomaly's backdrop is a side aura that also carries its board's code (`data-anomaly`) and
// its faint picture, the card art's own (cards/art `CardArt`, never an image of this layer's, B27), both
// public (R202); reduced motion plans none.

import { useLayoutEffect, useRef, useState, useSyncExternalStore, type CSSProperties, type ReactElement } from "react";

import type { PlayerId, PlayerView, Tag } from "@jackioh/shared";

import { ANOMALIES, ANOMALY_FOUND_ID, type AnomalyCode } from "../../cards/anomalies.ts";
import { CardArt } from "../../cards/art/CardArt.tsx";
import { pointerFrames } from "../../cards/pointerFrame.ts";
import { newEventsSince, reducedMotionNow } from "../../game/animations.ts";
import { byTestid } from "../../game/contract.ts";
import { useSetting } from "../../settings/store.ts";
import { FX_CARD_TABLE, type FxCardEntry } from "../cards/tables.ts";
import { AURA_BOUNDARY_LINE_PX, AURA_BOUNDARY_SPARKS, AURA_FADE_IN_MS, AURA_FADE_OUT_MS, FX_DEFAULT_SEED, FX_INTENSITY_SCALE } from "../constants.ts";
import { BOARD_MOVED_EVENT } from "../anchors.ts";
import { capacityFor } from "../director.ts";
import { shedAuraScale, shedLevel, shedPointer, subscribeShed } from "../shed.ts";
import { defaultNow, defaultVisibility } from "../FxLayer.tsx";
import { createFrameLoop } from "../loop.ts";
import { createFxMemory } from "../memory.ts";
import { createRng } from "../rng.ts";
import { useFxSettings } from "../settings.ts";
import { createSurface, type FxSurface } from "../surface.ts";
import type { FxBox, FxFrameSource, FxMemory, FxVisibility } from "../types.ts";
import { auraEdgeOpacity, auraRestOpacity, createAuraDrift, type AuraDrift } from "./drift.ts";
import { auraLookSpec } from "./looks.ts";
import {
  attributeModifiers,
  auraBudget,
  auraTestid,
  auraZones,
  NO_AURAS,
  noteAnomalies,
  planAuras,
  reconcileAuras,
  settleAuras,
  stackAuras,
  type AuraSources,
  type AuraTrack,
  type TrackedAura,
} from "./plan.ts";
import "./aura.css";

export type AuraSeams = {
  now: () => number;
  frames: FxFrameSource;
  visibility: FxVisibility;
  surface: (canvas: HTMLCanvasElement) => FxSurface | null;
  /** The box that spans the zones `testids` names, or null while one is missing. */
  measure: (testids: readonly string[]) => FxBox | null;
  viewportWidth: () => number;
  seed: number;
  table: ReadonlyMap<string, FxCardEntry>;
};

export type AuraLayerProps = {
  /** The view the board is SHOWING (Game's `shown`): every aura begins and ends with it. */
  view: PlayerView;
  /** The newest view (Game's `view`), whose events say which play added a modifier. Absent: `view`. */
  latest?: PlayerView;
  /** Test seams; production passes none. */
  seams?: Partial<AuraSeams>;
};

export const AURA_LAYER_TESTID = "aura-layer";
export const AURA_CANVAS_TESTID = "aura-canvas";
/** R3337003: an Anomaly's backdrop draws its board, which no tag details. */
const NO_TAGS: readonly Tag[] = [];

/** R3351000: whether the pointer sits over the aura's box: the aura nearest the pointer. */
function holdsPointer(box: FxBox, pointer: { x: number; y: number }): boolean {
  return pointer.x >= box.x && pointer.x <= box.x + box.width && pointer.y >= box.y && pointer.y <= box.y + box.height;
}

/** #3674: `nearAuras` below shed stage 2, where every aura draws whole, or with no pointer known, where every one counts as far. */
const NEAR_NONE = "none";

/**
 * R3351000 (#3674): the auras whose boxes hold the pointer at a stage that halves the far ones, as one string (their keys,
 * in `boxes`' order), so the snapshot holds still while the pointer moves inside the same auras; NEAR_NONE below that stage
 * or with no pointer known.
 */
function nearAuras(boxes: ReadonlyMap<string, FxBox>): string {
  const pointer = shedPointer();
  if (shedAuraScale(shedLevel()) === 1 || pointer === null) return NEAR_NONE;
  return JSON.stringify([...boxes].filter(([, box]) => holdsPointer(box, pointer)).map(([key]) => key));
}

/** #8427: joins the shown auras' keys and zones into the string the measuring effects key on. */
const KEY_JOIN = "\u0000";
const ZONE_JOIN = "|";

/** The union of the zones' boxes, or null while one of them is not on the page or it is empty. */
export function measureZones(testids: readonly string[]): FxBox | null {
  let left = Infinity;
  let top = Infinity;
  let right = -Infinity;
  let bottom = -Infinity;
  for (const id of testids) {
    const zone = byTestid(id);
    if (zone === null) return null;
    const rect = zone.getBoundingClientRect();
    left = Math.min(left, rect.left);
    top = Math.min(top, rect.top);
    right = Math.max(right, rect.right);
    bottom = Math.max(bottom, rect.bottom);
  }
  if (!(right > left && bottom > top)) return null;
  return { x: left, y: top, width: right - left, height: bottom - top };
}

function measureAll(auras: readonly TrackedAura[], measure: AuraSeams["measure"]): Map<string, FxBox> {
  const out = new Map<string, FxBox>();
  for (const aura of auras) {
    const box = measure(auraZones(aura.spec));
    if (box !== null) out.set(aura.spec.key, box);
  }
  return out;
}

function sameBoxes(a: ReadonlyMap<string, FxBox>, b: ReadonlyMap<string, FxBox>): boolean {
  if (a.size !== b.size) return false;
  for (const [key, box] of a) {
    const other = b.get(key);
    if (other === undefined || other.x !== box.x || other.y !== box.y || other.width !== box.width || other.height !== box.height) return false;
  }
  return true;
}

type Engine = { drift: AuraDrift; wake: () => void };

export function AuraLayer({ view, latest, seams }: AuraLayerProps): ReactElement | null {
  const [settings] = useFxSettings();
  // The panel's "Reduce motion" is read through its hook so a change re-renders the layer, as FxLayer's.
  const panelReduces = useSetting("reduceMotion");
  const off = settings.intensity === "off";
  const still = panelReduces || reducedMotionNow(settings);
  const intensity: number = FX_INTENSITY_SCALE[settings.intensity];
  // What the effects read: a ref, so a seam object made each render restarts nothing.
  const live = useRef(seams ?? {});
  useLayoutEffect(() => {
    live.current = seams ?? {};
  }, [seams]);
  const now = (): number => (live.current.now ?? defaultNow)();
  const measure = (testids: readonly string[]): FxBox | null => (live.current.measure ?? measureZones)(testids);

  // Which play added each modifier, and (R3337003) which Anomaly each side stands as, read off the newest
  // view's events as they arrive. A viewer change starts over from the new viewer's window, as the
  // board's runner does (Game.tsx).
  const memory = useRef<FxMemory | null>(null);
  if (memory.current === null) memory.current = createFxMemory();
  const sources = useRef<AuraSources>(new Map());
  const anomalies = useRef(new Map<PlayerId, AnomalyCode>());
  const seenLatest = useRef<PlayerView | null>(null);
  const newest = latest ?? view;
  useLayoutEffect(() => {
    const previous = seenLatest.current;
    if (previous === newest) return;
    seenLatest.current = newest;
    const remembered = memory.current!;
    if (previous === null || previous.viewer !== newest.viewer) {
      remembered.clear();
      sources.current.clear();
      anomalies.current.clear();
      attributeModifiers(newest.events, remembered, sources.current);
      noteAnomalies(newest.events, anomalies.current);
    } else {
      const events = newEventsSince(previous.events, newest.events);
      attributeModifiers(events, remembered, sources.current);
      noteAnomalies(events, anomalies.current);
    }
  }, [newest]);

  // The auras of the shown view, against the ones already up. The effects off forget them all, so turning
  // the effects back on begins nothing.
  const [track, setTrack] = useState<AuraTrack>(NO_AURAS);
  // What the frame loop reads and settles between renders: the committed track.
  const trackRef = useRef(track);
  useLayoutEffect(() => {
    trackRef.current = track;
  }, [track]);
  // The effects off forget the auras as the layer renders (React's adjust-state-while-rendering), so no
  // effect sets state for it.
  if (off && track !== NO_AURAS) setTrack(NO_AURAS);
  useLayoutEffect(() => {
    if (off) return;
    // R3337003: an Anomaly's backdrop is off under reduced motion.
    const planned = planAuras(view, sources.current, live.current.table ?? FX_CARD_TABLE, still ? new Map() : anomalies.current);
    const t = now();
    setTrack((prev) => reconcileAuras(settleAuras(prev, t), planned, t, !still));
    // `now` reads a ref only, so the plan depends on the view and the two switches alone.
  }, [view, still, off]);

  // A fresh array each render, so the measuring effects below key on `shownKey`, its value, instead.
  const shown = stackAuras(off ? [] : track.auras);
  const whole = auraBudget(shown.length, intensity, capacityFor((seams?.viewportWidth ?? (() => window.innerWidth))()));

  // The boxes are measured when the auras that show change (what `shownKey` joins), not after every render:
  // each read of a zone's place forces a layout, and the match re-renders this layer on every socket
  // frame (#8427). The board can move under the auras without that: a resize, a
  // scroll, the fx layer's board shake and a size change of the board itself (its card height reads the
  // board's own height, `board.css`), so those measure too. Boxes are set only when one moved.
  const [boxes, setBoxes] = useState<ReadonlyMap<string, FxBox>>(() => new Map());
  // R3351000: the shed stage's aura scale and the auras under the pointer it tells far auras by
  // (shed.ts). #3674: each snapshot is a value that holds still until it changes what this layer
  // draws: a shed to motes or to faces leaves the scale, and below stage 2, with no pointer known or
  // while the pointer moves inside the same auras, the auras under it hold, so React bails out: no
  // re-render, no measureAll forced layout, no drift re-sync.
  const auraScale = useSyncExternalStore(subscribeShed, () => shedAuraScale(shedLevel()), () => 1);
  const near = useSyncExternalStore(subscribeShed, () => nearAuras(boxes), () => NEAR_NONE);
  const underPointer: ReadonlySet<string> | null = near === NEAR_NONE ? null : new Set(JSON.parse(near) as string[]);
  // What `measureAll` reads is each aura's key and zones, so a phase change alone measures nothing.
  const shownKey = shown.map((aura) => [aura.spec.key, ...auraZones(aura.spec)].join(ZONE_JOIN)).join(KEY_JOIN);
  const shownRef = useRef(shown);
  useLayoutEffect(() => {
    shownRef.current = shown;
  });
  useLayoutEffect(() => {
    const auras = shownRef.current;
    const next = auras.length === 0 ? new Map<string, FxBox>() : measureAll(auras, live.current.measure ?? measureZones);
    setBoxes((prev) => (sameBoxes(prev, next) ? prev : next));
  }, [shownKey]);
  const measuring = shown.length > 0;
  useLayoutEffect(() => {
    if (!measuring) return undefined;
    const update = (): void => {
      const next = measureAll(shownRef.current, measure);
      setBoxes((prev) => (sameBoxes(prev, next) ? prev : next));
    };
    window.addEventListener("resize", update);
    window.addEventListener("scroll", update, true);
    window.addEventListener(BOARD_MOVED_EVENT, update);
    // The board's own size moves its zones with no window event (`--card-h` reads the board's `cqh`), so
    // watch the board that holds the first aura's first zone. No ResizeObserver (jsdom): events alone.
    const zone = shownRef.current.length === 0 ? null : byTestid(auraZones(shownRef.current[0]!.spec)[0] ?? "");
    const board = zone?.closest(".board") ?? null;
    const observer = board !== null && typeof ResizeObserver !== "undefined" ? new ResizeObserver(update) : null;
    if (board !== null) observer?.observe(board);
    return () => {
      window.removeEventListener("resize", update);
      window.removeEventListener("scroll", update, true);
      window.removeEventListener(BOARD_MOVED_EVENT, update);
      observer?.disconnect();
    };
    // `measure` reads a ref only; the board is looked up again when the auras that show change.
  }, [measuring, shownKey]);

  // The motes and their loop live exactly as long as the canvas, which stands while an aura shows and
  // motion is on. Each frame steps and draws them, settles a begun or ended aura's phase, and writes
  // each aura's pulse onto its div (R7602000). A standing aura's trickle, burst and pulse timers need
  // frames even when every mote has died at once, so the loop stays busy while one stands.
  const canvasRef = useRef<HTMLCanvasElement | null>(null);
  const engine = useRef<Engine | null>(null);
  // R7602000: each aura's div, so the frame loop can flare its edge while its pulse fires.
  const edges = useRef(new Map<string, HTMLDivElement>());
  const moving = !off && !still && shown.length > 0;
  useLayoutEffect(() => {
    if (!moving) return undefined;
    const s = live.current;
    const surface = (s.surface ?? createSurface)(canvasRef.current!);
    const drift = createAuraDrift({ rng: createRng(s.seed ?? FX_DEFAULT_SEED) });
    // Motes to draw, a phase to settle, or timers to run. Without a canvas (no 2D context) only the
    // phases are work.
    const busy = (current: AuraTrack): boolean =>
      current.auras.some((aura) => aura.phase !== "standing") ||
      (surface !== null && current.auras.some((aura) => aura.phase === "standing"));
    const loop = createFrameLoop({
      frames: s.frames ?? pointerFrames(),
      visibility: s.visibility ?? defaultVisibility(),
      now: s.now ?? defaultNow,
      onFrame: ({ dt, now: t }) => {
        drift.step(dt);
        if (surface !== null) {
          surface.clear();
          drift.draw(surface.ctx);
        }
        const current = trackRef.current;
        for (const aura of current.auras) {
          const el = edges.current.get(aura.spec.key);
          if (el === null || el === undefined) continue;
          const pulsing = drift.pulseActive(aura.spec.key);
          el.dataset.auraPulse = pulsing ? "on" : "off";
          el.style.setProperty("--aura-edge", String(auraEdgeOpacity(aura.spec.look, pulsing, aura.spec.scope)));
        }
        const settled = settleAuras(current, t);
        if (settled !== current) {
          trackRef.current = settled;
          setTrack((prev) => settleAuras(prev, t));
        }
        return busy(settled);
      },
      onResume: () => created.wake(),
    });
    const created: Engine = {
      drift,
      wake: () => {
        if (busy(trackRef.current)) loop.wake();
      },
    };
    engine.current = created;
    return () => {
      if (engine.current === created) engine.current = null;
      loop.dispose();
      drift.clear();
      surface?.dispose();
    };
  }, [moving]);

  // R3351000: each aura's mote budget. At shed stage 2 the auras far from the pointer halve
  // theirs; the one under it keeps its whole budget, and with no pointer known every aura counts
  // as far. A box not measured yet keeps its whole budget until the measure lands.
  const budgetFor = ({ spec }: TrackedAura): number => {
    const { key, scope } = spec;
    // R9199000: a boundary's sparks are few, however much of the board its box spans.
    const most = scope === "arena" ? Math.min(whole, AURA_BOUNDARY_SPARKS) : whole;
    if (auraScale === 1) return most;
    if (underPointer !== null && (!boxes.has(key) || underPointer.has(key))) return most;
    return Math.floor(most * auraScale);
  };
  const motes = shown.reduce((sum, aura) => sum + budgetFor(aura), 0);

  // What the motes cover follows every render: the auras that show, their boxes, budget and phase.
  useLayoutEffect(() => {
    const current = engine.current;
    if (current === null) return;
    current.drift.sync(
      shown.flatMap((aura) => {
        const box = boxes.get(aura.spec.key);
        if (box === undefined) return [];
        return [{ key: aura.spec.key, box, look: aura.spec.look, colors: aura.spec.colors, budget: budgetFor(aura), phase: aura.phase, boundary: aura.spec.scope === "arena" }];
      }),
    );
    current.wake();
  });

  if (off || shown.length === 0) return null;
  return (
    <div className="aura-layer" data-testid={AURA_LAYER_TESTID} data-aura={still ? "still" : "on"} data-aura-motes={still ? 0 : motes} aria-hidden="true">
      {still ? null : <canvas ref={canvasRef} className="aura-canvas" data-testid={AURA_CANVAS_TESTID} />}
      {[...shown].reverse().map((aura) => {
        const box = boxes.get(aura.spec.key);
        if (box === undefined) return null;
        const look = auraLookSpec(aura.spec.look);
        const [, body, glow] = aura.spec.colors;
        const { anomaly } = aura.spec;
        const key = aura.spec.key;
        const style = {
          left: box.x,
          top: box.y,
          width: box.width,
          height: box.height,
          // R7602000: no tint layer; the edge rests at the rest opacity until the loop flares a pulse.
          "--aura-glow": glow ?? body,
          "--aura-edge": String(auraRestOpacity(aura.spec.scope)),
          "--aura-glow-px": `${String(look.glow)}px`,
          "--aura-line-px": `${String(AURA_BOUNDARY_LINE_PX)}px`,
          "--aura-in-ms": `${String(AURA_FADE_IN_MS)}ms`,
          "--aura-out-ms": `${String(AURA_FADE_OUT_MS)}ms`,
        } as CSSProperties;
        return (
          <div
            key={key}
            ref={(el) => {
              if (el === null) edges.current.delete(key);
              else edges.current.set(key, el);
            }}
            className="aura"
            data-testid={auraTestid(key)}
            data-aura-look={aura.spec.look}
            data-aura-scope={aura.spec.scope}
            data-aura-phase={aura.phase}
            data-aura-pulse="off"
            data-anomaly={anomaly}
            style={style}
          >
            {anomaly === undefined ? null : (
              <CardArt className="aura-picture" defId={ANOMALY_FOUND_ID} anomaly={anomaly} radiant={ANOMALIES[anomaly].rich} tags={NO_TAGS} type="Spell" shape="full" />
            )}
          </div>
        );
      })}
    </div>
  );
}

export default AuraLayer;
