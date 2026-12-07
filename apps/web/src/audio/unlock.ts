// The autoplay unlock (docs/polish/2-sound.md, "unlock.ts"; B2). iOS wants a resume and a sound inside a
// gesture; activation events are keydown, mousedown, pointerdown (mouse), pointerup (non-mouse) and
// touchend, so touch pointerdown alone fails. Listeners stay: iOS can suspend again after a call.

import type { AudioEngine } from "./types.ts";

export const UNLOCK_EVENTS = ["pointerdown", "pointerup", "touchend", "click", "keydown"] as const;

export function installAudioUnlock(engine: Pick<AudioEngine, "unlock" | "state">): () => void {
  const onGesture = (): void => {
    try {
      const state = engine.state();
      if (state !== "running" && state !== "unsupported") engine.unlock();
    } catch {
      // Sound must never break input handling.
    }
  };

  for (const type of UNLOCK_EVENTS) window.addEventListener(type, onGesture, { capture: true, passive: true });
  return () => {
    for (const type of UNLOCK_EVENTS) window.removeEventListener(type, onGesture, { capture: true });
  };
}
