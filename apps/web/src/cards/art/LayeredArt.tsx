// R8876000: a delivered picture's layers (manifest.ts `artLayers`), stacked in a card's window. Each is an <img>, and while
// the face gives its card's motion it runs the loop its plane's role has in the recipe (motion.ts) on the lift layers a
// diorama's slices use (artLive.css `.cf-art-lift`), so the page's reduced-motion gate stills it. The recipe's particles
// are drawn over the nearest plane, as over a painter's picture. Presentation only (CLAUDE.md rule 7).

import { useSyncExternalStore, type CSSProperties, type ReactElement } from "react";

import { fmt } from "./hash.ts";
import type { ArtLayer } from "./manifest.ts";
import type { ArtBeat, ArtMotion, ArtMove } from "./motion.ts";
import type { ArtPlane } from "./pictures.ts";
import { particleLayerUri } from "./svg.ts";

/**
 * The moves a whole layer can make without showing an edge or reading as a mistake. A recipe also spins, flares and
 * flutters small drawn pieces: a layer whose role does that floats instead.
 */
const LAYER_MOVES: ReadonlySet<ArtMove> = new Set<ArtMove>(["bob", "breathe", "sway", "hop", "drift", "swell", "pulse", "float"]);

/** What the backdrop may do: the moves drawn no smaller than the window, since any other would pull its edge into view. */
const BACKDROP_MOVES: ReadonlySet<ArtMove> = new Set<ArtMove>(["drift", "swell", "breathe"]);

/** The recipe's beat for each plane's role (pictures.ts `PLANE_OF_ROLE`), the moves it may make and the one it makes otherwise. */
function planeBeat(plane: ArtPlane, motion: ArtMotion): { beat: ArtBeat | undefined; moves: ReadonlySet<ArtMove>; otherwise: ArtMove } {
  switch (plane) {
    case "far":
      return { beat: motion.back, moves: BACKDROP_MOVES, otherwise: "drift" };
    case "middle":
      return { beat: motion.props, moves: LAYER_MOVES, otherwise: "float" };
    case "near":
      return { beat: motion.subject, moves: LAYER_MOVES, otherwise: "float" };
    case "nearest":
      return { beat: motion.over ?? motion.light, moves: LAYER_MOVES, otherwise: "float" };
  }
}

/** The loop `plane` runs in a card's recipe, or null where the recipe holds its role still. */
export function layerBeat(plane: ArtPlane, motion: ArtMotion): ArtBeat | null {
  const { beat, moves, otherwise } = planeBeat(plane, motion);
  if (beat === undefined) return null;
  return moves.has(beat.move) ? beat : { move: otherwise, seconds: beat.seconds };
}

// A face draws a layered picture in several windows (CardFace's planes), so one layer that fails to load must send them
// all back together: a part to the painter's picture, the whole to the flat file. Held until the page reloads.
const failed = new Set<string>();
const watchers = new Set<() => void>();

function watch(onChange: () => void): () => void {
  watchers.add(onChange);
  return () => {
    watchers.delete(onChange);
  };
}

function markLayersFailed(defId: string): void {
  failed.add(defId);
  watchers.forEach((onChange) => {
    onChange();
  });
}

/** Whether a layer of `defId`'s delivered picture failed to load, so none of them are drawn. */
export function useLayersFailed(defId: string): boolean {
  return useSyncExternalStore(watch, () => failed.has(defId));
}

export type LayeredArtProps = {
  defId: string;
  layers: readonly ArtLayer[];
  /** The card's moving art; null holds the layers still. */
  motion: ArtMotion | null;
  /** Whether this window draws the particles: it holds the nearest plane. */
  particles: boolean;
  /** R3340000: a board face that answers the pointer: its subject and what lies over it on layers artLive.css moves. */
  live: boolean;
  eagerArt: boolean;
  fetchPriority: "high" | "low" | "auto" | undefined;
};

export function LayeredArt({ defId, layers, motion, particles, live, eagerArt, fetchPriority }: LayeredArtProps): ReactElement {
  const draw = ({ plane, src }: ArtLayer): ReactElement => {
    const beat = motion === null ? null : layerBeat(plane, motion);
    const img = (
      <img
        key={plane}
        className="cf-art-img"
        data-plane={plane}
        src={src}
        alt=""
        loading={eagerArt ? "eager" : "lazy"}
        fetchPriority={fetchPriority}
        decoding="async"
        draggable={false}
        onError={() => {
          markLayersFailed(defId);
        }}
      />
    );
    return beat === null ? (
      img
    ) : (
      <span key={plane} className="cf-art-lift" data-lift-move={beat.move} style={{ "--lift-seconds": `${fmt(beat.seconds)}s` } as CSSProperties}>
        {img}
      </span>
    );
  };
  const on = (...planes: ArtPlane[]) => layers.filter((layer) => planes.includes(layer.plane)).map(draw);
  const motes = motion !== null && particles ? <span className="cf-art-layer" style={{ backgroundImage: `url("${particleLayerUri(motion, defId)}")` }} /> : null;
  if (!live) {
    return (
      <>
        {layers.map(draw)}
        {motes}
      </>
    );
  }
  return (
    <>
      {on("far", "middle")}
      <span className="cf-art-layer cf-art-subject">{on("near")}</span>
      <span className="cf-art-layer cf-art-motes">
        {on("nearest")}
        {motes}
      </span>
    </>
  );
}
