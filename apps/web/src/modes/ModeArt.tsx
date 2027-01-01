// The art of the ways to play: one rendered scene each, the game's own cards staged as real ones around the mode's
// prop. `scripts/mode-art/` makes the files. A picture says nothing a screen reader needs: the words beside it do.

import type { ReactElement } from "react";

import type { PlayCardId } from "../routes/playModes.ts";
import assault from "./art/assault.webp";
import battlegrounds from "./art/battlegrounds.webp";
import bo1 from "./art/bo1.webp";
import bo3 from "./art/bo3.webp";
import casual from "./art/casual.webp";
import challenge from "./art/challenge.webp";
import daily from "./art/daily.webp";
import dungeon from "./art/dungeon.webp";
import jlards from "./art/jlards.webp";
import lobby from "./art/lobby.webp";
import practice from "./art/practice.webp";
import puzzles from "./art/puzzles.webp";
import random from "./art/random.webp";
import tutorial from "./art/tutorial.webp";
import "./mode-art.css";

const MODE_ART: Readonly<Record<PlayCardId, string>> = {
  casual,
  bo1,
  bo3,
  random,
  battlegrounds,
  jlards,
  daily,
  lobby,
  challenge,
  practice,
  dungeon,
  assault,
  puzzles,
  tutorial,
};

/** Every file's own size, which holds the picture's place while it loads. */
const ART_WIDTH = 1200;
const ART_HEIGHT = 900;

/** One mode's picture, filling its window. Keyed by mode, so a pick plays its entrance. */
export function ModeArt({ mode }: { mode: PlayCardId }): ReactElement {
  return (
    <span key={mode} className="mode-art" data-mode-art={mode} aria-hidden="true">
      <img className="mode-art__image" src={MODE_ART[mode]} alt="" width={ART_WIDTH} height={ART_HEIGHT} decoding="async" draggable={false} />
    </span>
  );
}

/** The scene behind a mode's own screen (`scenes.ts` says which). */
export function ModeScene({ mode }: { mode: PlayCardId }): ReactElement {
  return (
    <div className="mode-scene" data-testid="mode-scene" aria-hidden="true">
      <ModeArt mode={mode} />
    </div>
  );
}
