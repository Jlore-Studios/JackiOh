// Haptics (R669) for the viewer's own plays and turns, plus damage, from public events only (rule 7).
// R3348000, R3348001: a touch press buzzes on its own gap, so a tile never swallows the game's drop.
// R3346000: a heavy play buzzes by its cost, whichever seat plays it.

import type { GameEvent, PlayerView } from "@jackioh/shared";

import { HIDDEN_DEF_ID } from "../audio/constants.ts";
import { reducedMotionNow } from "../settings/motion.ts";
import { playTier } from "../game/damageFeel.ts";
import { readHapticsSettings } from "./settings.ts";

export type HapticMoment =
  | "drop"
  | "hit"
  | "turn"
  | "rope"
  | "touch"
  | "pickup"
  | "tile"
  | "tileLegal"
  | "corner"
  | "cornerBig"
  | "cornerRare"
  | "playHeavy"
  | "playMassive"
  | "packTearTick"
  | "packTearCommit"
  // R5573000: a held pack card's charge, by rarity, and its flip.
  | "packChargeEpic"
  | "packChargeLegendary"
  | "packChargeMythic"
  | "packFlipHeavy";

export const HAPTIC_PATTERNS: { readonly [K in HapticMoment]: readonly number[] } = {
  drop: [12],
  hit: [24],
  turn: [16, 70, 16],
  /** #6125: the viewer's own turn clock's last seconds. */
  rope: [18],
  touch: [8],
  /** #3347: lighter than the drop that ends the drag. */
  pickup: [8],
  // A legal tile answers harder; a rare corner prop more.
  tile: [6],
  tileLegal: [12],
  corner: [8],
  cornerBig: [14, 40, 14],
  cornerRare: [10, 30, 10, 30, 24],
  // R3346000: cost 6 to 8 thumps twice, 9 or more rolls on.
  playHeavy: [20, 30, 20],
  playMassive: [30, 40, 30, 40, 60],
  // R5568000: a light grain while the top crimp tracks, then one firm spend point.
  packTearTick: [4],
  packTearCommit: [18],
  // R5573000: stronger the rarer the card.
  packChargeEpic: [10],
  packChargeLegendary: [14, 40, 14],
  packChargeMythic: [20, 40, 20, 40, 30],
  packFlipHeavy: [24],
};

export const HAPTIC_MIN_GAP_MS = 120;

export function hapticFor(event: GameEvent, view: PlayerView): HapticMoment | null {
  switch (event.type) {
    case "cardPlayed": {
      // R3346000: only a play the viewer can read (R203) that is no set (`formerId`) is weighed.
      const tier = event.defId === HIDDEN_DEF_ID || event.formerId !== undefined ? "light" : playTier(event.costPaid);
      if (tier === "massive") return "playMassive";
      if (tier === "heavy") return "playHeavy";
      return event.player === view.viewer ? "drop" : null;
    }
    case "damage":
      return event.amount > 0 ? "hit" : null;
    case "turnStarted":
      return event.player === view.viewer ? "turn" : null;
    default:
      return null;
  }
}

export type HapticsOptions = {
  vibrate?: ((pattern: number[]) => boolean) | null;
  now?: () => number;
  reducedMotion?: () => boolean;
};

export type Haptics = {
  onEvent(event: GameEvent, view: PlayerView): void;
  /** R3342000: a tile aura's buzz, on a gap of its own. */
  touch(): void;
  /** #3347: the player's own input, through the same gates as an event's. */
  moment(moment: HapticMoment): void;
  /** R3348000: a press's own buzz, on its own gap. */
  buzz(moment: HapticMoment): void;
};

export function vibrationSupported(): boolean {
  try {
    const nav = typeof navigator === "undefined" ? undefined : navigator;
    return typeof nav?.vibrate === "function";
  } catch {
    return false;
  }
}

function browserVibrate(): ((pattern: number[]) => boolean) | null {
  try {
    return vibrationSupported() ? (pattern) => navigator.vibrate(pattern) : null;
  } catch {
    return null;
  }
}

export function createHaptics(options: HapticsOptions = {}): Haptics {
  const vibrate = options.vibrate === undefined ? browserVibrate() : options.vibrate;
  const now = options.now ?? (() => performance.now());
  const reduced = options.reducedMotion ?? (() => reducedMotionNow());
  const eventGap: { at: number | null } = { at: null };
  const pressGap: { at: number | null } = { at: null };
  // One tap on an aura tile fires `touch` and then the tile's own buzz (R3348000), so neither may hold back the other.
  const auraGap: { at: number | null } = { at: null };
  function fire(moment: HapticMoment, slot: { at: number | null }): void {
    try {
      if (vibrate === null) return;
      if (!readHapticsSettings().vibration || reduced()) return;
      const t = now();
      if (slot.at !== null && t - slot.at < HAPTIC_MIN_GAP_MS) return;
      slot.at = t;
      vibrate([...HAPTIC_PATTERNS[moment]]);
    } catch {
      // Must not interrupt the game.
    }
  }
  function play(moment: HapticMoment): void {
    fire(moment, eventGap);
  }
  function buzz(moment: HapticMoment): void {
    fire(moment, pressGap);
  }
  return {
    buzz,
    onEvent(event, view) {
      try {
        const moment = hapticFor(event, view);
        if (moment !== null) play(moment);
      } catch {
        // Must not interrupt the game.
      }
    },
    touch() {
      fire("touch", auraGap);
    },
    moment: play,
  };
}

let shared: Haptics | null = null;

export function touchHaptic(): void {
  sharedHaptics().touch();
}

/**
 * #3347: the page's one player, so events and the pick-up share a gap clock. R3348000: a press's `buzz` comes
 * from it too, on its own gap (`pressGap`).
 */
export function sharedHaptics(): Haptics {
  // The vibrate hook looks `navigator.vibrate` up at each buzz, as a device may gain it after this is made.
  shared ??= createHaptics({
    vibrate: (pattern) => {
      const nav = typeof navigator === "undefined" ? undefined : navigator;
      return typeof nav?.vibrate === "function" ? nav.vibrate(pattern) : false;
    },
  });
  return shared;
}

export function resetSharedHapticsForTests(): void {
  shared = null;
}

/** R3348000: a touch press's buzz. */
export function tapHaptic(moment: HapticMoment): void {
  sharedHaptics().buzz(moment);
}

/** R3348000: for tests. */
export function resetTapHapticsForTests(): void {
  resetSharedHapticsForTests();
}
