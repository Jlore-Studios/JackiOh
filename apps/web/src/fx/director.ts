// S8 effects director. R200: it only decorates; every visual stays within planned duration, FX_MAX_TAIL_MS and FX_MAX_PARTICLE_LIFE_MS.
// Cues measure anchors when firing (a frame's due effect cues read before any of them mounts, #3633) and expire from scheduled due time; frames loop only while active work remains.
// R4493001: on a phone (or a device with little memory) a due takeover takes the fullest form that keeps the layers its
// mounted and coming DOM cues hold within FX_PHONE_LAYER_BUDGET_MB (layers.ts), never dropping a main beat (R3351000).
// R5390000: given `timers`, a quiet board is sampled too: a timer opens one short window of frames every
// FX_STEADY_INTERVAL_MS, judged as a busy window is, and no frame is requested between windows.

import { createCanvasFx } from "./canvasFx.ts";
import {
  FX_ADAPT_DISPLAY_MAX_MS,
  FX_ADAPT_MIN_INTERVAL_MS,
  FX_ADAPT_MOMENT_WINDOW,
  FX_ADAPT_RECOVER_WINDOWS,
  FX_ADAPT_SLOW_FACTOR,
  FX_ADAPT_SLOW_MS,
  FX_ADAPT_WINDOW,
  FX_FLYING_LUNGE_LIFT,
  FX_LUNGE_MAX_PX,
  FX_LUNGE_MIN_PX,
  FX_LUNGE_STANDOFF,
  FX_MOBILE_WIDTH,
  FX_PARTICLE_CAP,
  FX_PARTICLE_CAP_MIN,
  FX_PARTICLE_CAP_MOBILE,
  FX_PHONE_FRAME_BUDGET_MS,
  FX_STARSHIP_RAM_TURN_DEG,
  FX_STEADY_INTERVAL_MS,
} from "./constants.ts";
import { LANDING_CARD_TESTID, LANDING_TESTID, dropPointOfTestid } from "../game/drag/landing.ts";
import { landingBox, mountDomEffect, mountHold, type DomEffect } from "./dom.ts";
import { budgetTakeover, cueScreens, hasLayerBudget, takeoverForm, TAKEOVER_DARK, type FxDevice } from "./layers.ts";
import { createFrameLoop, type FxFrame } from "./loop.ts";
import { createParticleSystem } from "./particles.ts";
import { artBoxOf, atOf, pointIn } from "./anchors.ts";
import { createRng } from "./rng.ts";
import { createShake } from "./shake.ts";
import { SHED_FULL, setShedLevel, shedEmissionScale, shedLevel as shedStage } from "./shed.ts";
import type { FxSurface } from "./surface.ts";
import type {
  FxAnchor,
  FxBox,
  FxCue,
  FxDomCue,
  FxFrameSource,
  FxShakeSink,
  FxStageCue,
  FxTimers,
  FxVisibility,
} from "./types.ts";

export function capacityFor(viewportWidth: number): number {
  return viewportWidth < FX_MOBILE_WIDTH ? FX_PARTICLE_CAP_MOBILE : FX_PARTICLE_CAP;
}

export type FxDirectorOptions = {
  surface: FxSurface | null; // null: canvas cues (burst, projectile, shot, crack, ring) are dropped
  domRoot: HTMLElement; // DOM cues mount here via mountDomEffect (S10)
  now: () => number;
  frames: FxFrameSource;
  visibility: FxVisibility;
  measure: (anchor: FxAnchor) => FxBox | null;
  shakeSink: FxShakeSink;
  seed: number;
  capacity: number;
  /** Stage-cue target lookup; defaults to a `document` query. */
  element?: (testid: string) => HTMLElement | null;
  /** Scroll/resize subscription for tracking parked stand-ins; defaults to window events. */
  viewport?: FxViewportEvents;
  /** R4493001: the device the layer budget reads, at each frame that fires a takeover; absent, no budget (the board's layer passes `readDevice`). */
  device?: () => FxDevice;
  /** R5390000: the timer that opens a steady-state window on a quiet board (the board's layer passes `defaultTimers()`); absent, no steady sampling. */
  timers?: FxTimers;
};

export type FxViewportEvents = { subscribe(listener: () => void): () => void };

export type FxDirector = {
  /** Schedules cues for their first due frame; drops them while hidden. */
  play(cues: readonly FxCue[]): void;
  /** Removes all effects and resets the shake sink. */
  clear(): void;
  /**
   * R2785000: a skipped set piece cuts to its end. Its stage cues still waiting land now, so the board
   * stands as the entry would leave it, and every other effect goes at once, the shake with them; the
   * stand-ins and concealment stay until the board shows the next view, as ever (R200).
   */
  cut(): void;
  /** Removes a pending or active turn banner and its rays once the player acts. */
  dismissBanner(): void;
  /** Clears stand-ins, concealment and lunges for a newer board view (B46–B48), but the lunges of the attackers in `homing` (R10440001). */
  release(homing?: readonly string[]): void;
  /** Freezes visual time without changing the animation queue or game clock. */
  pause(): void;
  /** Resumes a hit-stop, shifting visual deadlines by the frozen span. */
  resume(): void;
  active(): number;
  particles(): number;
  capacity(): number;
  /**
   * R5390000: the shed stage the adaptive cap has reached: 0 full, 1 loops capped, 2 loops still,
   * 3 motes, 4 far auras, 5 the moving faces past the pointer's own. The effects layer reads it
   * through `shed.ts`. Every viewport's director publishes stages past full on slow windows
   * (R3606000), a quiet board's steady-state windows included.
   */
  shedLevel(): number;
  dispose(): void;
};

type PendingCue = { cue: FxCue; due: number };
/** A cue that is not the stage's: the canvas's, the shake and the DOM effects. */
type FxEffectCue = Exclude<FxCue, FxStageCue>;
/** The boxes an effect cue lands on, measured before its frame mounts anything (#3633). */
type Landing = { at?: FxBox; from?: FxBox; to?: FxBox };
/** R4493001: `screens`, the layers it holds (layers.ts `cueScreens`). */
type MountedEffect = { effect: DomEffect; expiresAt: number; kind: FxDomCue["kind"]; screens: number; tone?: string; key?: string };
/** `lunger`: the attacker a lunge aims. */
type StagedEffect = { undo(): void; track?: () => void; expiresAt: number; lunger?: string };

function defaultViewport(): FxViewportEvents {
  return {
    subscribe(listener) {
      if (typeof window === "undefined") return () => undefined;
      const options = { capture: true, passive: true } as const;
      window.addEventListener("scroll", listener, options);
      window.addEventListener("resize", listener, options);
      return () => {
        window.removeEventListener("scroll", listener, options);
        window.removeEventListener("resize", listener, options);
      };
    },
  };
}

/** R5390000: the window's `setTimeout`/`clearTimeout`, for the board's layer to pass the director. */
export function defaultTimers(): FxTimers {
  return {
    set: (callback, ms) => window.setTimeout(callback, ms),
    clear: (handle) => window.clearTimeout(handle),
  };
}

const sameBox = (a: FxBox, b: FxBox): boolean =>
  a.x === b.x && a.y === b.y && a.width === b.width && a.height === b.height;

/** Mirror a hidden source card's animation onto its stand-in; `cardPlayed` remains on the source. */
function mirrorAnimating(source: Element, copy: Element): () => void {
  const sync = (): void => {
    const value = source.getAttribute("data-animating");
    if (value !== null && value !== "cardPlayed") copy.setAttribute("data-animating", value);
    else copy.removeAttribute("data-animating");
  };
  sync();
  if (typeof MutationObserver === "undefined") return () => undefined;
  const observer = new MutationObserver(sync);
  observer.observe(source, { attributes: true, attributeFilter: ["data-animating"] });
  return () => observer.disconnect();
}

function isStageCue(cue: FxCue): cue is FxStageCue {
  return cue.kind === "hold" || cue.kind === "conceal" || cue.kind === "lunge" || cue.kind === "pull";
}

function defaultElement(testid: string): HTMLElement | null {
  if (typeof document === "undefined") return null;
  return document.querySelector<HTMLElement>(`[data-testid="${testid.replace(/["\\]/g, "\\$&")}"]`);
}

function cardIn(element: HTMLElement | null): HTMLElement | null {
  if (element === null) return null;
  if (element.classList.contains("card")) return element;
  const cards = element.querySelectorAll<HTMLElement>(".card");
  return cards.length > 0 ? (cards[cards.length - 1] ?? null) : null;
}

function boxOfElement(element: Element): FxBox | null {
  const rect = element.getBoundingClientRect();
  if (rect.width === 0 && rect.height === 0) return null;
  return { x: rect.left, y: rect.top, width: rect.width, height: rect.height };
}

function isCanvasCue(cue: FxCue): boolean {
  return (
    cue.kind === "burst" || cue.kind === "projectile" || cue.kind === "shot" || cue.kind === "crack" || cue.kind === "ring"
  );
}

/** R4493001: a cue `mountDomEffect` mounts: neither the stage's, nor the canvas's, nor the shake. */
function isDomCue(cue: FxCue): cue is FxDomCue {
  return !isStageCue(cue) && !isCanvasCue(cue) && cue.kind !== "shake";
}

export function createFxDirector(options: FxDirectorOptions): FxDirector {
  const { surface, domRoot, now, frames, visibility, shakeSink, seed } = options;
  const element = options.element ?? defaultElement;

  // Effects aimed at a carried card must target its stand-in, not the concealed source.
  const carried = new Map<string, HTMLElement>();
  /** R10184000: the ghost of the hand card `testid` a drop played, drawn where it was let go while its slot stands empty; else null. */
  const landedCard = (testid: string): HTMLElement | null => {
    if (!testid.startsWith("hand-card-")) return null;
    const ghost = element(LANDING_CARD_TESTID);
    return ghost !== null && testid === `hand-card-${ghost.getAttribute("data-instance-id")}` ? ghost : null;
  };
  const measure = (anchor: FxAnchor): FxBox | null => {
    if (anchor.kind === "testid") {
      const standIn = carried.get(anchor.testid);
      // R3334000: a share of a carried card's art is one of its stand-in's.
      if (standIn !== undefined) return (anchor.art === undefined ? boxOfElement(standIn) : artBoxOf(standIn, anchor.art)) ?? options.measure(anchor);
      // R10184000: what plays at a dropped card plays where the player sees it, not at its empty slot.
      const ghost = landedCard(anchor.testid);
      if (ghost !== null) return boxOfElement(ghost) ?? options.measure(anchor);
    }
    return options.measure(anchor);
  };

  let cap = options.capacity;
  const particles = createParticleSystem({ capacity: cap, rng: createRng(seed) });
  const canvasFx = createCanvasFx({ particles, rng: createRng(seed + 1) });
  const shake = createShake({ seed });

  let pending: PendingCue[] = [];
  let mounted: MountedEffect[] = [];
  let staged: StagedEffect[] = [];
  let shaking = false;
  let disposed = false;
  let painted = false;
  let layoutDirty = false;
  let pausedAt: number | null = null;

  // B34: compare each raw-frame window with learned display refresh so 30 Hz is not mistaken for load.
  // Check accumulated time every frame so a stall lowers capacity promptly.
  const initialCap = cap;
  let displayMs = Number.POSITIVE_INFINITY;
  let windowCount = 0;
  let windowSum = 0;
  let healthyWindows = 0;
  // R3674000: a moment's run, FX_ADAPT_MOMENT_WINDOW frames at a time from the start of each window.
  let momentCount = 0;
  let momentSum = 0;
  // R5390000: the steady-state sampling's timer (null while none is armed: test a handle against null, never by
  // truthiness, as 0 is a handle) and whether a window it opened is still running.
  const timers = options.timers;
  let steadyTimer: number | null = null;
  let steadyOpen = false;

  const resetWindow = (): void => {
    windowCount = 0;
    windowSum = 0;
    momentCount = 0;
    momentSum = 0;
    // A window ends when it completes or trips, so a steady window's loop stops with it.
    steadyOpen = false;
  };

  const setCap = (next: number): void => {
    if (next === cap) return;
    cap = next;
    particles.setCapacity(cap);
  };

  const adapt = (frame: FxFrame): void => {
    // A wake-to-first-frame interval reveals no display refresh.
    if (frame.first) return;
    const raw = Math.max(0, frame.raw);
    if (raw >= FX_ADAPT_MIN_INTERVAL_MS) displayMs = Math.min(displayMs, raw);
    const refresh = Math.min(displayMs, FX_ADAPT_DISPLAY_MAX_MS);
    const slowMs = Math.max(FX_ADAPT_SLOW_MS, refresh * FX_ADAPT_SLOW_FACTOR);
    windowCount += 1;
    windowSum += raw;
    // R3674000: a run of FX_ADAPT_MOMENT_WINDOW frames whose mean passes the phone budget sheds one
    // stage deeper within the moment, on every viewport, in R3351000's order (a window of 30 against a
    // refresh capped at 34 ms let a throttled phone play a second of 50–70 ms frames first); the
    // particle cap is the slow window's alone, and a set piece's beats still never shed.
    momentCount += 1;
    momentSum += raw;
    let momentShed = false;
    if (momentCount >= FX_ADAPT_MOMENT_WINDOW) {
      momentShed = momentSum > FX_ADAPT_MOMENT_WINDOW * FX_PHONE_FRAME_BUDGET_MS;
      momentCount = 0;
      momentSum = 0;
      if (momentShed) {
        setShedLevel(shedStage() + 1);
        healthyWindows = 0;
      }
    }
    if (windowSum > FX_ADAPT_WINDOW * slowMs) {
      setCap(Math.max(FX_PARTICLE_CAP_MIN, Math.floor(cap / 2)));
      // R3606000: a slow window sheds one stage deeper — R5390000: the looping decorations capped, then
      // still, then motes, far auras and faces — on the same trip that lowers the cap, and a set piece's
      // beats never shed (they are DOM cues with no particle counts, so emission scaling cannot touch
      // them). R3674000: one stage a frame, so not again when a moment's run shed on this one.
      if (!momentShed) setShedLevel(shedStage() + 1);
      healthyWindows = 0;
      resetWindow();
      return;
    }
    if (windowCount < FX_ADAPT_WINDOW) return;
    resetWindow();
    healthyWindows += 1;
    if (healthyWindows >= FX_ADAPT_RECOVER_WINDOWS && (cap < initialCap || shedStage() > 0)) {
      setCap(Math.min(initialCap, cap * 2));
      setShedLevel(shedStage() - 1);
      healthyWindows = 0;
    }
  };

  /**
   * The boxes a DOM cue lands on: `at`, or `from` and `to`; none for a viewport effect. Null when it
   * lands nowhere: an anchor gone, or a life that ran out in a stalled tab.
   */
  const domBoxes = (cue: FxDomCue, due: number, at: number): Landing | null => {
    // Do not mount an effect whose lifetime passed in a stalled tab.
    if (due + cue.durationMs <= at) return null;
    switch (cue.kind) {
      case "splat":
      case "causeTag":
      case "rays":
      case "sheen":
      case "arrows":
      case "fracture":
      case "walls":
      case "brand":
      case "shield":
      case "callout":
      case "takeover":
      case "setPiece":
      case "launch":
      case "ship":
      case "rift":
      case "anomalyTitle":
      case "radar":
      case "weld":
      case "cinematic":
      case "doctrine":
      case "wreck":
      case "scorch":
      case "figure":
      case "spellExit":
      case "zone": {
        const box = measure(cue.at);
        return box === null ? null : { at: box };
      }
      case "ghost":
      case "fog":
      case "link":
      case "module": {
        const from = measure(cue.from);
        if (from === null) return null;
        const to = measure(cue.to);
        return to === null ? null : { from, to };
      }
      // Viewport effects need no anchor.
      default:
        return {};
    }
  };

  const mountDom = (cue: FxDomCue, boxes: Landing, due: number): void => {
    const expiresAt = due + cue.durationMs;
    // Never overlap fading banners.
    if (cue.kind === "banner") {
      mounted = mounted.filter((item) => {
        if (item.kind !== "banner") return true;
        item.effect.remove();
        return false;
      });
    }
    // R2789000: one callout of a keyword over a unit at a time: a repeat (Cleave's second neighbour) takes the first's place.
    const key = cue.kind === "callout" ? `${cue.keyword}@${cue.at.kind === "testid" ? cue.at.testid : cue.at.kind}` : undefined;
    if (key !== undefined) {
      mounted = mounted.filter((item) => {
        if (item.key !== key) return true;
        item.effect.remove();
        return false;
      });
    }
    // R10184000: a dropped card rests where it was let go, so its exit does not rise with a hand card's lift.
    const dropped = cue.kind === "spellExit" && cue.at.kind === "testid" && landedCard(cue.at.testid) !== null;
    const effect = mountDomEffect(domRoot, dropped ? { ...cue, form: "drop" } : cue, boxes);
    if (effect !== null) {
      mounted.push({
        effect,
        expiresAt,
        kind: cue.kind,
        screens: cueScreens(cue),
        ...(cue.kind === "rays" ? { tone: cue.tone } : {}),
        ...(key === undefined ? {} : { key }),
      });
    }
  };

  const stage = (cue: FxStageCue, due: number, at: number): void => {
    const expiresAt = due + cue.durationMs;
    if (expiresAt <= at) return;
    switch (cue.kind) {
      case "hold": {
        const zone = measure(cue.to);
        if (zone === null) return;
        const source = cue.from !== null && cue.from.kind === "testid" ? cardIn(element(cue.from.testid)) : null;
        const sourceBox = source !== null ? boxOfElement(source) : null;
        const copied = sourceBox !== null ? source : null;
        // R502: an empty `from` still supplies the stand-in's origin.
        const measured = sourceBox ?? (source === null && cue.from !== null ? measure(cue.from) : null);
        // #3347: a card dropped from a drag flies on from where the pointer let go, not from its place in the fan.
        const dropPoint = cue.from !== null && cue.from.kind === "testid" ? dropPointOfTestid(cue.from.testid) : null;
        const from =
          dropPoint !== null && measured !== null
            ? { x: dropPoint.x - measured.width / 2, y: dropPoint.y - measured.height / 2, width: measured.width, height: measured.height }
            : measured;
        const parent = copied?.parentElement ?? null;
        const font = parent !== null ? (parent.ownerDocument.defaultView?.getComputedStyle(parent).fontSize ?? null) : null;
        // Track only board movement; translate same-size stand-ins without layout.
        let placed = landingBox(zone, sourceBox);
        let shown = placed;
        const hold = mountHold(domRoot, cue, { source: copied, from, land: placed, font });
        const carriedId = copied !== null && cue.from !== null && cue.from.kind === "testid" && copied === element(cue.from.testid)
          ? cue.from.testid
          : null;
        if (carriedId !== null) carried.set(carriedId, hold.el);
        const copy = hold.el.firstElementChild;
        const unmirror = carriedId !== null && copied !== null && copy !== null ? mirrorAnimating(copied, copy) : () => undefined;
        staged.push({
          undo: () => {
            unmirror();
            if (carriedId !== null && carried.get(carriedId) === hold.el) carried.delete(carriedId);
            hold.remove();
          },
          track: () => {
            const next = measure(cue.to);
            if (next === null) return;
            const land = landingBox(next, sourceBox);
            if (sameBox(land, shown)) return;
            shown = land;
            if (land.width !== placed.width || land.height !== placed.height) {
              placed = land;
              hold.place(land);
              hold.shift(0, 0);
            } else {
              hold.shift(land.x - placed.x, land.y - placed.y);
            }
          },
          expiresAt,
        });
        return;
      }
      case "conceal": {
        const targets = [element(cue.testid)];
        // R10184000: a dropped Spell's ghost steps under the layer and goes at the burst, as its hand card does. "after"
        // waits on the hand card's own motion, which a ghost has none of, so that ghost stays until the next view.
        if (cue.mode !== "after" && landedCard(cue.testid) !== null) targets.push(element(LANDING_TESTID));
        for (const target of targets) {
          if (target === null) continue;
          target.setAttribute("data-fx-concealed", cue.mode);
          staged.push({
            undo: () => {
              if (target.getAttribute("data-fx-concealed") === cue.mode) target.removeAttribute("data-fx-concealed");
            },
            expiresAt,
          });
        }
        return;
      }
      case "lunge": {
        const attacker = element(cue.attacker);
        const target = element(cue.target);
        if (attacker === null || target === null) return;
        const aim = (x: string, y: string, turnDeg?: number): void => {
          attacker.style.setProperty("--fx-lunge-x", x);
          attacker.style.setProperty("--fx-lunge-y", y);
          // R2789000: a Flying attacker's lunge arcs over the lane, lifted toward the viewer.
          if (cue.arc === true) attacker.style.setProperty("--fx-lunge-lift", String(FX_FLYING_LUNGE_LIFT));
          // R3334002: an unarmed Starship rams prow first, turned toward its target.
          if (turnDeg !== undefined) attacker.style.setProperty("--fx-lunge-turn", `${turnDeg}deg`);
          staged.push({
            undo: () => {
              attacker.style.removeProperty("--fx-lunge-x");
              attacker.style.removeProperty("--fx-lunge-y");
              attacker.style.removeProperty("--fx-lunge-lift");
              attacker.style.removeProperty("--fx-lunge-turn");
            },
            expiresAt,
            lunger: cue.attacker,
          });
        };
        // #1442: a Ranged attacker rears and flashes where it stands, its shot doing the traveling.
        if (cue.still === true) {
          aim("0px", "0px");
          return;
        }
        const a = boxOfElement(attacker);
        const b = boxOfElement(target);
        if (a === null || b === null) return;
        const dx = b.x + b.width / 2 - (a.x + a.width / 2);
        const dy = b.y + b.height / 2 - (a.y + a.height / 2);
        const distance = Math.hypot(dx, dy);
        if (!(distance > 0)) return;
        // Stop at the target's near edge.
        const ux = Math.abs(dx) / distance;
        const uy = Math.abs(dy) / distance;
        const extents = (ux * (a.width + b.width) + uy * (a.height + b.height)) / 2;
        const reach = Math.min(FX_LUNGE_MAX_PX, Math.max(FX_LUNGE_MIN_PX, distance - extents * FX_LUNGE_STANDOFF));
        // Its prow faces right, so a target above turns it counterclockwise.
        const turn = cue.ram === true ? (dy < 0 ? -FX_STARSHIP_RAM_TURN_DEG : FX_STARSHIP_RAM_TURN_DEG) : undefined;
        aim(`${((dx / distance) * reach).toFixed(1)}px`, `${((dy / distance) * reach).toFixed(1)}px`, turn);
        return;
      }
      case "pull": {
        // R2800000: a card a set piece swallows is drawn toward its centre (or sinks where it stands); board.css moves it.
        const card = element(cue.testid);
        if (card === null) return;
        const from = boxOfElement(card);
        const to = measure(cue.to);
        const dx = from === null || to === null ? 0 : to.x + to.width / 2 - (from.x + from.width / 2);
        const dy = from === null || to === null ? 0 : to.y + to.height / 2 - (from.y + from.height / 2);
        card.setAttribute("data-fx-pulled", "true");
        card.style.setProperty("--fx-pull-x", `${dx.toFixed(1)}px`);
        card.style.setProperty("--fx-pull-y", `${dy.toFixed(1)}px`);
        // R3338000: a card drawn in its turn waits for it, and takes its share of the hold to get there.
        if (cue.staggerMs !== undefined) card.style.setProperty("--fx-pull-delay", `${String(Math.max(0, cue.staggerMs))}ms`);
        if (cue.travelMs !== undefined) card.style.setProperty("--fx-pull-ms", `${String(Math.max(0, cue.travelMs))}ms`);
        staged.push({
          undo: () => {
            card.removeAttribute("data-fx-pulled");
            card.style.removeProperty("--fx-pull-x");
            card.style.removeProperty("--fx-pull-y");
            card.style.removeProperty("--fx-pull-delay");
            card.style.removeProperty("--fx-pull-ms");
          },
          expiresAt,
        });
        return;
      }
    }
  };

  const releaseStaged = (homing: readonly string[] = []): void => {
    const kept: StagedEffect[] = [];
    const undone: StagedEffect[] = [];
    for (const item of staged) (item.lunger !== undefined && homing.includes(item.lunger) ? kept : undone).push(item);
    staged = kept;
    for (const item of undone) item.undo();
  };

  /** R200 safety expiry for staged effects. */
  const expireStaged = (at: number): void => {
    if (staged.length === 0) return;
    const kept: StagedEffect[] = [];
    for (const item of staged) {
      if (item.expiresAt <= at) item.undo();
      else kept.push(item);
    }
    staged = kept;
  };

  /** The boxes an effect cue lands on, null when it lands nowhere (#3633: read before its frame writes). */
  const measureCue = (cue: FxEffectCue, due: number, at: number): Landing | null => {
    switch (cue.kind) {
      case "burst":
      case "crack":
      case "ring": {
        const box = measure(cue.at);
        return box === null ? null : { at: box };
      }
      case "projectile":
      case "shot": {
        const from = measure(cue.from);
        if (from === null) return null;
        const to = measure(cue.to);
        return to === null ? null : { from, to };
      }
      case "shake":
        return {};
      default:
        return domBoxes(cue, due, at);
    }
  };

  /** Fires an effect cue at the boxes `measureCue` read for it. */
  const apply = (cue: FxEffectCue, boxes: Landing, due: number): void => {
    switch (cue.kind) {
      case "burst": {
        const box = boxes.at;
        if (box === undefined) return;
        const origin = pointIn(box, atOf(cue.at));
        // R3351000: past shed stage 0 the burst throws half its motes, but at least one, so every
        // burst still reads. A set piece's beats are DOM cues with no particle counts, so they never
        // shed here.
        const scale = shedEmissionScale();
        const count = scale === 1 ? cue.count : Math.max(1, Math.floor(cue.count * scale));
        particles.emit(cue.preset, origin.x, origin.y, {
          count,
          spread: cue.spread,
          box,
          power: cue.power,
          ...(cue.scale === undefined ? {} : { scale: cue.scale }),
          ...(cue.colors === undefined ? {} : { colors: cue.colors }),
        });
        canvasFx.flash(cue.preset, origin, box, count, cue.colors);
        return;
      }
      case "projectile": {
        const { from, to } = boxes;
        if (from === undefined || to === undefined) return;
        // R3351000: past shed stage 0 the trail and the arrival burst thin to the emission scale.
        canvasFx.projectile(cue.preset, pointIn(from, atOf(cue.from)), pointIn(to, atOf(cue.to)), cue.flightMs, cue.density * shedEmissionScale());
        return;
      }
      case "shot": {
        const { from, to } = boxes;
        if (from === undefined || to === undefined) return;
        canvasFx.shot(
          cue.shot,
          cue.colors,
          cue.preset,
          pointIn(from, atOf(cue.from)),
          pointIn(to, atOf(cue.to)),
          cue.flightMs,
          cue.density * shedEmissionScale(),
        );
        return;
      }
      case "crack": {
        if (boxes.at === undefined) return;
        canvasFx.crack(boxes.at, cue.durationMs);
        return;
      }
      case "ring": {
        if (boxes.at === undefined) return;
        canvasFx.ring(cue.preset, boxes.at, cue.durationMs);
        return;
      }
      case "shake":
        shake.add(cue.trauma);
        return;
      default:
        mountDom(cue, boxes, due);
        return;
    }
  };

  /**
   * #3633: fires a frame's due cues in their order, but reads every box a run of effect cues lands
   * on before it mounts any of them. A mount dirties the page's style, so with a read after each,
   * every cue of a beat forced a restyle and a layout of its own, up to a hundred milliseconds apiece
   * on a throttled phone (R3351000). A stage cue moves what the cues after it measure (its
   * stand-in, a pulled or lunging card), so it ends the run before it and fires in its place.
   */
  const fireDue = (due: readonly PendingCue[], at: number): void => {
    const run: { cue: FxEffectCue; due: number; boxes: Landing | null }[] = [];
    const flush = (): void => {
      for (const item of run) if (item.boxes !== null) apply(item.cue, item.boxes, item.due);
      run.length = 0;
    };
    for (const item of due) {
      const { cue } = item;
      if (isStageCue(cue)) {
        flush();
        stage(cue, item.due, at);
      } else {
        run.push({ cue, due: item.due, boxes: measureCue(cue, item.due, at) });
      }
    }
    flush();
  };

  /**
   * R4493001: a frame's due cues with each takeover in the form the device's layer budget holds (layers.ts
   * `budgetTakeover`), in their order: what it holds besides is every mounted effect still up, this frame's other DOM
   * cues (an earlier takeover in its chosen form) and the pending ones due before it ends, a later takeover at the least
   * it will mount (its dark and its sweep), since it takes its own form when it fires. A frame with no takeover, or a
   * device with no budget, fires as it is; every other cue, a set piece's main beats among them, is never touched.
   */
  const budgetDue = (due: readonly PendingCue[], at: number): readonly PendingCue[] => {
    if (!due.some((item) => item.cue.kind === "takeover")) return due;
    const device = options.device?.();
    if (device === undefined || !hasLayerBudget(device)) return due;
    const up = mounted.reduce((sum, item) => (item.expiresAt > at ? sum + item.screens : sum), 0);
    const screensOf = (cue: FxCue): number => (isDomCue(cue) ? cueScreens(cue) : 0);
    const leastOf = (cue: FxCue): number => (cue.kind === "takeover" ? cueScreens(takeoverForm(cue, TAKEOVER_DARK)) : screensOf(cue));
    const out: PendingCue[] = [];
    due.forEach((item, index) => {
      const { cue } = item;
      if (cue.kind !== "takeover") {
        out.push(item);
        return;
      }
      const ends = item.due + cue.durationMs;
      const before = out.reduce((sum, earlier) => sum + screensOf(earlier.cue), 0);
      const after = due.slice(index + 1).reduce((sum, later) => sum + leastOf(later.cue), 0);
      const coming = pending.reduce((sum, later) => (later.due < ends ? sum + leastOf(later.cue) : sum), 0);
      const form = budgetTakeover(cue, up + before + after + coming, device);
      out.push(form === cue ? item : { cue: form, due: item.due });
    });
    return out;
  };

  // R3351000: a shed stage keeps the loop alive, so healthy windows drain a stranded level back to full on
  // an idle board instead of freezing faces for the rest of the session. R5390000: only for a director with
  // no steady timers (the pack opening's, the stat showcase's, the dev page's); a board's steady windows drain
  // it one window of frames at a time, so its loop stops between windows.
  const hasWork = (): boolean =>
    pending.length > 0 ||
    mounted.length > 0 ||
    layoutDirty ||
    particles.alive() > 0 ||
    canvasFx.alive() > 0 ||
    shake.active() ||
    (timers === undefined && shedStage() > 0);

  const onFrame = (frame: FxFrame): boolean => {
    if (pausedAt !== null) {
      // A paused director judges no frame, so a steady window it had open is over.
      steadyOpen = false;
      return false;
    }
    const at = frame.now;

    if (pending.length > 0) {
      const due: PendingCue[] = [];
      const later: PendingCue[] = [];
      for (const item of pending) (item.due <= at ? due : later).push(item);
      pending = later;
      fireDue(budgetDue(due, at), at);
    }

    const age = Math.max(0, frame.raw);
    particles.step(frame.dt, age);
    canvasFx.step(frame.dt, age);
    shake.step(age);

    // A final shake clear also moves the board back for stand-in tracking.
    const boardMoved = shake.active() || shaking;
    if (shake.active()) {
      shakeSink.apply(shake.sample(at));
      shaking = true;
    } else if (shaking) {
      shakeSink.clear();
      shaking = false;
    }

    if (surface !== null) {
      const live = particles.alive() > 0 || canvasFx.alive() > 0;
      if (live || painted) {
        surface.clear();
        particles.draw(surface.ctx, surface.dpr());
        canvasFx.draw(surface.ctx);
        painted = live;
      }
    }

    if (mounted.length > 0) {
      const kept: MountedEffect[] = [];
      for (const item of mounted) {
        if (item.expiresAt <= at) item.effect.remove();
        else kept.push(item);
      }
      mounted = kept;
    }
    expireStaged(at);
    if (boardMoved || layoutDirty) for (const item of staged) item.track?.();
    layoutDirty = false;

    adapt(frame);

    return hasWork() || steadyOpen;
  };

  /** Drops every effect but the stage's: the pending cues, the mounted ones, the canvas and the shake. */
  const dropEffects = (): void => {
    pending = [];
    for (const item of mounted) item.effect.remove();
    mounted = [];
    particles.clear();
    canvasFx.clear();
    shake.reset();
    shaking = false;
    shakeSink.clear();
    surface?.clear();
    painted = false;
  };

  const clear = (): void => {
    dropEffects();
    releaseStaged();
  };

  const loop = createFrameLoop({
    frames,
    visibility,
    now,
    onFrame,
    // Drop stale hidden-tab cues rather than replay a visual backlog. R5390000: a window a hidden page cut short is over,
    // and the quiet board is sampled again from now.
    onResume: () => {
      steadyOpen = false;
      clear();
      armSteady();
    },
  });

  // R5390000: one timer at a time opens a steady window of frames on a quiet board and re-arms itself, so
  // between windows nothing is requested. The loop already samples while it runs, and a paused director's
  // frames judge nothing, so those windows are not opened. A timer that fires while the page is hidden opens
  // nothing and does not re-arm: the loop's resume does, so the director holds the one visibility subscription.
  function armSteady(): void {
    if (timers === undefined || disposed || steadyTimer !== null || visibility.hidden()) return;
    steadyTimer = timers.set(sampleSteady, FX_STEADY_INTERVAL_MS);
  }
  function sampleSteady(): void {
    steadyTimer = null;
    if (disposed) return;
    if (visibility.hidden()) {
      steadyOpen = false;
      return;
    }
    if (!loop.running() && pausedAt === null && !steadyOpen) {
      resetWindow();
      steadyOpen = true;
      loop.wake();
    }
    armSteady();
  }
  const cancelSteady = (): void => {
    steadyOpen = false;
    if (timers !== undefined && steadyTimer !== null) timers.clear(steadyTimer);
    steadyTimer = null;
  };
  armSteady();

  const unsubscribeViewport = (options.viewport ?? defaultViewport()).subscribe(() => {
    if (disposed || staged.length === 0) return;
    layoutDirty = true;
    loop.wake();
  });

  return {
    play(cues: readonly FxCue[]): void {
      if (disposed || cues.length === 0) return;
      if (visibility.hidden()) return;
      const playTime = now();
      expireStaged(playTime);
      let added = 0;
      for (const cue of cues) {
        if (surface === null && isCanvasCue(cue)) continue;
        // Due-now stage cues must see this task's board state.
        if (isStageCue(cue) && cue.delayMs <= 0) stage(cue, playTime, playTime);
        else pending.push({ cue, due: playTime + cue.delayMs });
        added += 1;
      }
      if (added > 0) loop.wake();
    },
    clear,
    cut(): void {
      if (disposed) return;
      const at = now();
      const landing = pending.flatMap((item) => (isStageCue(item.cue) ? [item.cue] : []));
      dropEffects();
      for (const cue of landing) stage(cue, at, at);
      if (hasWork()) loop.wake();
    },
    dismissBanner(): void {
      pending = pending.filter((item) => item.cue.kind !== "banner");
      if (!mounted.some((item) => item.kind === "banner")) return;
      // Only turn-banner rays share its `victory` tone.
      mounted = mounted.filter((item) => {
        const goes = item.kind === "banner" || (item.kind === "rays" && item.tone === "victory");
        if (goes) item.effect.remove();
        return !goes;
      });
    },
    release: releaseStaged,
    pause(): void {
      if (disposed || pausedAt !== null) return;
      pausedAt = now();
    },
    resume(): void {
      if (disposed || pausedAt === null) return;
      const elapsed = Math.max(0, now() - pausedAt);
      pausedAt = null;
      for (const item of pending) item.due += elapsed;
      for (const item of mounted) item.expiresAt += elapsed;
      for (const item of staged) item.expiresAt += elapsed;
      if (hasWork()) loop.wake();
    },
    active(): number {
      return pending.length + mounted.length + staged.length + canvasFx.alive() + (shake.active() ? 1 : 0);
    },
    particles(): number {
      return particles.alive();
    },
    capacity(): number {
      return cap;
    },
    shedLevel(): number {
      return shedStage();
    },
    dispose(): void {
      if (disposed) return;
      clear();
      // R3351000: the shed level is one module-wide shared stage, so a disposed director leaves it
      // full — otherwise every decoration and face stays held for the rest of the session (R5390000).
      setShedLevel(SHED_FULL);
      disposed = true;
      cancelSteady();
      unsubscribeViewport();
      loop.dispose();
    },
  };
}
