// Page-wide sound (SPEC §10.11; B52): gesture unlock, UI ticks and the menu theme (R631), installed while
// held. `main.tsx` and every `Game` hold it, so the first tap unlocks. Listeners read `getAudioEngine()`
// per event, so a swapped test singleton is heard.

import { getAudioEngine } from "./engine.ts";
import { holdMenuMusic } from "./musicScene.ts";
import type { PlaySfxOptions, SfxId, SfxParams } from "./types.ts";
import { installUiSounds } from "./uiSounds.ts";
import { installAudioUnlock } from "./unlock.ts";

let holders = 0;
let remove: (() => void) | null = null;

function install(): () => void {
  const removeUnlock = installAudioUnlock({
    unlock: () => getAudioEngine().unlock(),
    state: () => getAudioEngine().state(),
  });
  const removeTicks = installUiSounds(
    // #4682: forward the alarm flag only when present, keeping the tick's call shape.
    { playSfx: (id: SfxId, params?: SfxParams, delayMs?: number, options?: PlaySfxOptions) =>
      options === undefined
        ? getAudioEngine().playSfx(id, params, delayMs)
        : getAudioEngine().playSfx(id, params, delayMs, options) },
    document,
  );
  const releaseMenu = holdMenuMusic();
  return () => {
    removeUnlock();
    removeTicks();
    releaseMenu();
  };
}

/** Holds the page-wide listeners, installing them for the first holder; returns the release. */
export function retainAppAudio(): () => void {
  holders += 1;
  remove ??= install();
  let released = false;
  return () => {
    if (released) return;
    released = true;
    holders -= 1;
    if (holders === 0 && remove !== null) {
      remove();
      remove = null;
    }
  };
}

/** How many holders there are (tests). */
export function appAudioHolders(): number {
  return holders;
}
