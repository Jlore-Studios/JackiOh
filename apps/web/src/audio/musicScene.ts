// Which music plays (SPEC §10.11 "Music", R631): the menu theme without a board, else the newest board's.
// Intros (R1350) are the newest board's alone; a leaving board cuts its intro (R1351) and sting (R3332002).
// R9953000: a mode with music of its own (Battlegrounds) stands over its boards, whose intros play as stings.

import { getMusicPlayer, type MusicRequest } from "./music.ts";
import type { MusicSink } from "./musicDirector.ts";
import { MENU_TRACK } from "./musicData.ts";

type Claim = { request: MusicRequest | null; intro: boolean; sting: boolean };

let menuHolders = 0;
const claims: Claim[] = [];
type ModeClaim = { request: MusicRequest | null };
const modes: ModeClaim[] = [];
let applyQueued = false;

function apply(): void {
  try {
    const player = getMusicPlayer();
    const mode = modes.at(-1);
    if (mode !== undefined) {
      if (mode.request !== null) player.request(mode.request);
      return;
    }
    const game = claims[claims.length - 1];
    if (game !== undefined) {
      // A board that has not asked for anything yet leaves the music as it is.
      if (game.request !== null) player.request(game.request);
      return;
    }
    player.request(menuHolders > 0 ? { track: MENU_TRACK, opponentTurn: false } : { track: null });
  } catch {
    // Music is never worth an error.
  }
}

/** R4606000: the hand-back waits a microtask, so an unmount and remount in one commit skip the menu theme. */
function scheduleApply(): void {
  if (applyQueued) return;
  applyQueued = true;
  queueMicrotask(() => {
    applyQueued = false;
    apply();
  });
}

/** The menu theme plays while anything holds this and no board is mounted. Returns the release. */
export function holdMenuMusic(): () => void {
  menuHolders += 1;
  apply();
  let released = false;
  return () => {
    if (released) return;
    released = true;
    menuHolders -= 1;
    apply();
  };
}

export type ModeMusic = {
  request(request: MusicRequest): void;
  prepare(ids: readonly string[]): void;
  /** A new game: every tune from its start. */
  resetResume(): void;
  leave(): void;
};

/** R9953000: a mode's own music, over every board mounted in it until `leave()`. */
export function enterModeMusic(): ModeMusic {
  const claim: ModeClaim = { request: null };
  modes.push(claim);
  const holds = (): boolean => modes.at(-1) === claim;
  return {
    request(request) {
      claim.request = request;
      if (holds()) apply();
    },
    prepare(ids) {
      if (holds()) getMusicPlayer().prepare(ids);
    },
    resetResume() {
      if (holds()) getMusicPlayer().resetResume();
    },
    leave() {
      const at = modes.indexOf(claim);
      if (at < 0) return;
      modes.splice(at, 1);
      scheduleApply();
    },
  };
}

/** A mounted board's way to the music; `leave()` hands it back. */
export function enterGameMusic(): MusicSink & { leave(): void } {
  const claim: Claim = { request: null, intro: false, sting: false };
  claims.push(claim);
  const holds = (): boolean => claims[claims.length - 1] === claim;
  return {
    request(request) {
      claim.request = request;
      if (holds()) apply();
    },
    playIntro(id) {
      if (!holds()) return;
      if (modes.length > 0) {
        claim.sting = true;
        getMusicPlayer().playSting(id);
        return;
      }
      claim.intro = true;
      getMusicPlayer().playIntro(id);
    },
    playSting(id) {
      // R3332002: an older board stings no more than it plays intros.
      if (!holds()) return;
      claim.sting = true;
      getMusicPlayer().playSting(id);
    },
    stopSting() {
      if (!holds() || !claim.sting) return;
      claim.sting = false;
      getMusicPlayer().stopSting();
    },
    stopIntro() {
      if (!holds() || !claim.intro) return;
      claim.intro = false;
      getMusicPlayer().stopIntro();
    },
    preloadIntros(ids) {
      if (holds()) getMusicPlayer().preloadIntros(ids);
    },
    resetResume() {
      if (modes.length === 0) getMusicPlayer().resetResume();
    },
    preload(ids) {
      if (modes.length === 0) getMusicPlayer().preload(ids);
    },
    leave() {
      const at = claims.indexOf(claim);
      if (at < 0) return;
      if (holds()) {
        if (claim.intro) getMusicPlayer().stopIntro();
        if (claim.sting) getMusicPlayer().stopSting();
      }
      claims.splice(at, 1);
      scheduleApply();
    },
  };
}

/** How many boards hold the music (tests). */
export function gameMusicClaims(): number {
  return claims.length;
}
