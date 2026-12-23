// The art in a card's window (https://github.com/Jlore-Studios/JackiOh/blob/6d2a8ce687c8b72771ce77d1dd2c4516ea3f955f/docs/polish/6-cards.md, Surface A, B6).
// It is aria-hidden and names nothing, so a face-down card cannot leak (CLAUDE.md rule 7).
// R503: read the motif from the printed name or closest catalog (`useDefResolver`), keeping a
// card's art consistent across zones.
// R2715001: given a full-art card's motion (motion.ts), the procedural picture moves its own layers
// (`data-art-moving`); the face decides when (CardFace, `useArtMotion`). A delivered file, a
// Starship's art and a Legacy card's (R2724000) never move.
// R2940001: given Alt art's picture ("alt", pictures.ts), the procedural, Stinkyscape and Training Grounds painters
// draw the card's subject in a picture seeded apart from its normal one (`data-art-picture`); a Starship's art and a
// Legacy card's keep their one picture. The Sketch ("sketch") pencils whatever picture the window draws, a
// Starship's and a Legacy card's too. A delivered file is the normal picture's, so Alt art and the Sketch draw the
// painter's. R3015002: every level of a variant gives its first level's picture here (versions.ts `artPictureOf`).
// R2942001: Pixel ("pixel") and Comic ("comic") restyle the window's picture as the Sketch does (pictures.ts
// `restyleOf`), a Starship's and a Legacy card's too, and draw the painter's in place of a delivered file.
// R2943001: a Set showcase restyle ("showcase-…") does the same. Given a `part` other than "whole" (Out of frame's),
// the procedural, Stinkyscape and Training Grounds painters draw the picture's backdrop or its subject alone
// (`data-art-part`), and a delivered file, which has no parts, gives way to the painter.
// R3017002: a repaint (Night's, Watercolor's, Stained-glass window's, Tarot card's: pictures.ts `isRepaint`) draws a
// picture of its own, seeded apart as Alt art's is, under its treatment; a Starship's art and a Legacy card's keep their
// one picture under it. Woodcut ("woodcut") and Neon sign ("neon") restyle the window's picture as Pixel does. Each draws
// the painter's in place of a delivered file.
// R3336000: a Drone Battleship layer on the board (`ship`, stinkyscape.ts `shipArtOf`) draws the decks of its ship still
// standing, `data-art-decks`; its printed card draws its own deck large with the other two faint.
// R3045000: a fused definition holding a Miner or a Weapon draws the art of the card it was fused onto
// (fusedArt.ts), its id, name and tags standing for the fusion's wherever the art reads them.
// R3338001: a procedural picture draws the card's own composition where it has one (themes.ts `compositionOf`:
// Ceaseless Void's giant-shaped hole), else its type's.
// R3333000: a Starship's art is drawn from the pieces its view lists, oldest first, and its launch, in the hull design
// of the name it launched under (the face's, `name`), a Dormant one in its shipyard (`data-art-design`). R3335000: a
// launched one wears the Starship look its face gives (`look`), a hull pick's design in place of its name's.
// R3340000: a board face given `live` draws its moving picture in three layers, the backdrop on the window itself and the
// subject (`.cf-art-subject`) and the motes (`.cf-art-motes`) over it (`data-art-live`), which artLive.css turns toward the
// pointer, presses and swings; where the picture has no parts (a delivered file, a restyle, a Starship's, a Legacy card's, a
// Battleship's) it is one image. Given `wear`, its glow and frost sit over the picture whatever draws it (ArtWear.tsx).
// R3337001: an Anomaly Found! in play holding a board (`FaceModel.anomaly`) wears that board's picture
// (`data-art-anomaly`), one picture as a Starship's is; a code that is none of the ten draws the card's own.
// R3350000: given `diorama`, a Mythic's normal picture with a diorama (dioramas/) draws one slice of it (`data-art-slice`),
// moving by its own loop when the face says so and by the card's moving art when given `motion`, or every slice ("all", a
// board face's), the farthest on the window itself and the rest over it (`.cf-art-slice`); a restyle, Alt art, a Starship,
// an Anomaly's board, a Legacy card and a Battleship's decks draw as before.
// #3674 (R3351000): a board face's slice over the farthest whose motion is one chain of loops (dioramas/lift.ts) draws its still
// picture on layers of its own that artLive.css moves on the compositor (`liftChain`, `data-art-lifted`); every other slice
// draws as before.
// R8876000: a delivered picture that comes in layers (manifest.ts `artLayers`, LayeredArt.tsx) has the parts and planes a
// painter's has, so a window given a `part`, a `motion` or `live` draws its layers; its flat file is drawn everywhere else.

import { useEffect, useRef, useState, type CSSProperties, type ReactElement } from "react";

import type { CardType, Tag } from "@jackioh/shared";

import { isAnomalyCode, type AnomalyCode } from "../anomalies.ts";
import type { StarshipPieceRef } from "../../wire/generated/StarshipPieceRef.ts";
import { useDefResolver } from "../refContext.tsx";
import { artSubjectOf } from "./fusedArt.ts";
import { ArtWear } from "./ArtWear.tsx";
import { LayeredArt, useLayersFailed } from "./LayeredArt.tsx";
import { ART_MANIFEST, artLayers, artUrl, type ArtManifest } from "./manifest.ts";
import type { ArtMotion } from "./motion.ts";
import { canWatchArt, whenNear } from "./near.ts";
import { motifFor } from "./motifs.ts";
import { artSeedOf, isRepaint, partHolds, restyleOf, type ArtPart, type ArtPicture } from "./pictures.ts";
import { starshipArtOf } from "./starshipHulls.ts";
import type { StarshipLook } from "./starshipLooks.ts";
import { isStinkyscapeArt, shipDecksOf, stinkySubject, type ShipArt } from "./stinkyscape.ts";
import { isStinkyscapePlusArt, STINKYSCAPE_PLUS_FAMILY } from "./stinkyscapeplus.ts";
import { anomalyArtUri, legacyArtUri, particleLayerUri, proceduralArtUri, starshipArtUri, stinkyscapeArtUri, stinkyscapePlusArtUri, trainingGroundsArtUri } from "./svg.ts";
import { isTrainingGroundsArt, LEGACY_PREFIX, snapshotArtOf, yardSubject } from "./traininggrounds.ts";
import { compositionOf, themeFor, THEME_PALETTES, type ArtThemeId } from "./themes.ts";
import { dioramaOf, dioramaSliceUri } from "./dioramas/index.ts";
import { liftedSlice, type SliceLift } from "./dioramas/lift.ts";
import { fmt } from "./hash.ts";

import "./art.css";
import "./artLive.css";

export type ArtShape = "portrait" | "window" | "arch" | "notched" | "oval" | "strip" | "full" | "frame" | "plane";

export type CardArtProps = {
  defId: string;
  radiant: boolean;
  tags: readonly Tag[];
  type: CardType;
  shape: ArtShape;
  name?: string;
  manifest?: ArtManifest;
  className?: string;
  /** Avoid parsing art for grid cards scrolled past (near.ts); use the theme sky until near. */
  lazy?: boolean;
  /**
   * #7458: an in-play face's delivered file loads with the board (`loading="eager"`) instead of as the
   * window scrolls near. Off by default, so a grid, dialog, preview, sheet or log face keeps today's
   * `loading="lazy"` without touching it.
   */
  eagerArt?: boolean;
  /** #7458: the fetch priority of the delivered file, alongside `loading="eager"`; absent by default. */
  fetchPriority?: "high" | "low" | "auto";
  /**
   * R2249000: a Starship in play (`FaceModel.starship`) wears its own art, never its fused definition's; R3333000: drawn
   * from the pieces it lists, oldest first.
   */
  starship?: { launched: boolean; list: readonly StarshipPieceRef[] } | null;
  /**
   * R3337001: the board an Anomaly Found! in play holds (`FaceModel.anomaly`), whose picture it wears; null, or a code
   * that is none of the ten, draws its own. A Starship's art comes first.
   */
  anomaly?: string | null;
  /** R2715001: the card's moving art, which its procedural picture draws in place of the still one; null holds it still. */
  motion?: ArtMotion | null;
  /** R2940001, R2942001: which of the card's pictures its painter draws (pictures.ts); "normal" by default. */
  picture?: ArtPicture;
  /** R2943001: which part of the picture the window draws (pictures.ts `ArtPart`); "whole" by default. */
  part?: ArtPart;
  /** R3336000: a Drone Battleship layer on the board (`shipArtOf`) draws the decks of its ship still standing; null draws its printed picture. */
  ship?: ShipArt | null;
  /** R3340000: a board face whose art moves answers the player: its picture is drawn in layers (backdrop, subject, motes) that artLive.css moves. */
  live?: boolean;
  /** R3340000: what the unit's art wears: whether it is buffed or frozen. Null or absent: nothing. */
  wear?: ArtWearState | null;
  /** R3335000: the Starship look a launched Starship wears (cosmetics.ts `useStarshipLook`); null draws it in none. */
  look?: StarshipLook | null;
  /**
   * R3350000: which slice of the card's diorama the window draws (its index, or "all" of them stacked), and whether its loop
   * runs; null or absent, or a picture with no diorama, draws the picture as before.
   */
  diorama?: { slice: number | "all"; moving: boolean } | null;
};

/** R3340000: the marks a unit's art wears (`ArtWear`): a glow and frost. */
export type ArtWearState = { buffed: boolean; frozen: boolean };

/**
 * R2943001: whether a window draws a card's picture in parts (`ArtPart`): its painter's own, which a Starship in play
 * and a Legacy card do not have, their painters drawing one picture; nor (R3337001) an Anomaly Found! holding a board.
 */
export function hasArtParts(defId: string, starship: CardArtProps["starship"], anomaly: CardArtProps["anomaly"] = null): boolean {
  return starship == null && heldAnomaly(anomaly) === null && snapshotArtOf(defId) === null;
}

/** R3340000: a buffed unit's glow takes its card's theme colour (themes.ts `glow`), read by artLive.css as `--art-glow`. */
function wearStyle(wear: ArtWearState | null, theme: ArtThemeId): CSSProperties {
  return wear?.buffed === true ? ({ "--art-glow": THEME_PALETTES[theme].glow } as CSSProperties) : {};
}
/** R3337001: the board whose picture a window draws: the held code, if it is one of the ten. */
function heldAnomaly(anomaly: CardArtProps["anomaly"]): AnomalyCode | null {
  return isAnomalyCode(anomaly) ? anomaly : null;
}

/**
 * R3344000: whether a window can draw a card's picture as depth planes (pictures.ts `ArtPlane`): it has parts, no restyle
 * paints over its layers (a filter over one plane would not be one over the stack), and the painter draws it (Alt art's
 * picture always; the normal picture where no delivered file stands in for it). R8876000: or a delivered picture comes in
 * layers, which any card's may, a Legacy card's too.
 */
export function hasArtPlanes(
  defId: string,
  starship: CardArtProps["starship"],
  picture: ArtPicture,
  radiant: boolean,
  manifest: ArtManifest = ART_MANIFEST,
): boolean {
  if (starship != null || restyleOf(picture) !== null) return false;
  if (picture !== "alt" && artUrl(defId, radiant, manifest) !== null) return artLayers(defId, radiant, "whole", manifest) !== null;
  return hasArtParts(defId, starship);
}

function classes(shape: ArtShape, className: string | undefined): string {
  const base = `cf-art cf-art--${shape}`;
  return className === undefined || className === "" ? base : `${base} ${className}`;
}

export function CardArt({
  defId: shownId,
  radiant,
  tags: shownTags,
  type,
  shape,
  name: shownName,
  manifest = ART_MANIFEST,
  className,
  lazy = false,
  eagerArt = false,
  fetchPriority,
  starship = null,
  anomaly: held = null,
  motion = null,
  picture = "normal",
  part = "whole",
  ship = null,
  live = false,
  wear = null,
  look = null,
  diorama = null,
}: CardArtProps): ReactElement {
  // Keep failures per source so cards and faces retry independently.
  const [failedSrc, setFailedSrc] = useState<string | null>(null);
  const windowRef = useRef<HTMLSpanElement>(null);
  const [near, setNear] = useState(() => !lazy || !canWatchArt());
  useEffect(() => {
    const element = windowRef.current;
    if (near || element === null) return undefined;
    return whenNear(element, () => {
      setNear(true);
    });
  }, [near]);
  const resolve = useDefResolver();
  // R3045000: a Miner or a Weapon fused onto a card leaves that card's art; its id, name and tags stand for the fusion's.
  const { defId, name, tags } = artSubjectOf({ defId: shownId, name: shownName, tags: shownTags }, resolve);
  const theme = themeFor(tags, type);
  // R2170000, R2202000, R2724000 and R3572001: the Stinkyscape, Stinkyscape+ and Training Grounds sets draw their own
  // families, and a Training Grounds Legacy card its own yard picture with its Core card's subject,
  // read by the Core card's name (its own after "Legacy: ", R2511000); every other card keeps R503's art.
  const coreId = snapshotArtOf(defId);
  const ownName = name ?? resolve?.(defId)?.name;
  const cardName = coreId === null ? ownName : ownName?.replace(LEGACY_PREFIX, "");
  const stinky = isStinkyscapeArt(defId);
  const yard = isTrainingGroundsArt(defId);
  const plus = isStinkyscapePlusArt(defId);
  const motif = stinky || yard || plus ? null : motifFor(cardName, theme);
  const variant = radiant ? "radiant" : "base";
  // R2940001: the Sketch pencils the window's picture, whatever draws it; R2942001: Pixel and Comic restyle it so.
  const restyle = restyleOf(picture);
  // R3337001: the board an Anomaly Found! holds, whose picture it wears unless it is a Starship.
  const anomaly = starship === null ? heldAnomaly(held) : null;
  // R2943001: a part is the painter's, so a delivered file gives way to it, unless (R8876000) it came in layers; a Starship,
  // an Anomaly holding a board and a Legacy card draw the painter's whole.
  const delivers = starship === null && anomaly === null && picture !== "alt" && restyle === null;
  const layersFailed = useLayersFailed(defId);
  const delivered = delivers && !layersFailed ? artLayers(defId, radiant, part, manifest) : null;
  const split = delivered !== null || hasArtParts(defId, starship, anomaly) ? part : "whole";
  const stacked = delivered !== null && (split !== "whole" || motion !== null) ? delivered : null;
  const real = delivers && stacked === null && split === "whole" ? artUrl(defId, radiant, manifest) : null;
  // R2940001: the seed the painter grows this picture from; a Starship, an Anomaly holding a board and a Legacy card
  // draw one picture. R3017002: a repaint's is its own, under its treatment.
  const ownPicture = picture !== "normal" && (restyle === null || isRepaint(picture)) && starship === null && anomaly === null && coreId === null;
  const seedId = ownPicture ? artSeedOf(defId, picture) : defId;

  if (stacked !== null) {
    const answers = live && motion !== null && split === "whole";
    return (
      <span
        className={classes(shape, className)}
        data-art="real"
        data-art-theme={theme}
        data-art-variant={variant}
        data-art-part={split === "whole" ? undefined : split}
        data-art-layers={stacked.layers.map((layer) => layer.plane).join(" ")}
        data-art-tinted={stacked.tint ? "true" : undefined}
        data-art-moving={motion !== null ? "true" : undefined}
        data-art-live={answers ? "true" : undefined}
        data-art-lifted={motion !== null ? "true" : undefined}
        data-art-buffed={wear?.buffed === true ? "true" : undefined}
        data-art-frozen={wear?.frozen === true ? "true" : undefined}
        aria-hidden="true"
        style={wearStyle(wear, theme)}
      >
        <LayeredArt
          defId={defId}
          layers={stacked.layers}
          motion={motion}
          particles={partHolds(split, "nearest")}
          live={answers}
          eagerArt={eagerArt}
          fetchPriority={fetchPriority}
        />
        {wear !== null && <ArtWear buffed={wear.buffed} frozen={wear.frozen} />}
      </span>
    );
  }

  if (real !== null && real.src !== failedSrc) {
    const src = real.src;
    return (
      <span
        className={classes(shape, className)}
        data-art="real"
        data-art-theme={theme}
        data-art-variant={variant}
        data-art-buffed={wear?.buffed === true ? "true" : undefined}
        data-art-frozen={wear?.frozen === true ? "true" : undefined}
        aria-hidden="true"
        style={wearStyle(wear, theme)}
      >
        <img
          className="cf-art-img"
          src={src}
          alt=""
          loading={eagerArt ? "eager" : "lazy"}
          fetchPriority={fetchPriority}
          decoding="async"
          draggable={false}
          onError={() => setFailedSrc(src)}
        />
        {real.tint ? <span className="cf-art-tint" /> : null}
        {wear !== null && <ArtWear buffed={wear.buffed} frozen={wear.frozen} />}
      </span>
    );
  }

  // R3333000: the design a Starship wears is its launched name's, the face's (`artSubjectOf` may stand another for it).
  // R3335000: a launched one in its seat's look, its hull pick's design in place of its name's.
  const starshipArt = starship === null ? null : starshipArtOf(starship.list, starship.launched, shownName, radiant, look);
  // R3340000: the picture as `m` moves it, whole or one part of it (a live face's layers).
  const drawn = (m: ArtMotion | null, p: ArtPart): string =>
    starshipArt !== null
      ? starshipArtUri(starshipArt, restyle)
      : anomaly !== null
        ? anomalyArtUri(anomaly, radiant, restyle)
        : stinky
          ? stinkyscapeArtUri(defId, cardName, tags, type, radiant, m, seedId, restyle, p, ship)
          : plus
            ? stinkyscapePlusArtUri(defId, cardName, tags, type, radiant, m, seedId, restyle, p)
            : yard
              ? trainingGroundsArtUri(defId, cardName, tags, type, radiant, m, seedId, restyle, p)
              : coreId !== null
                ? legacyArtUri(defId, coreId, cardName, tags, type, radiant, restyle)
                : proceduralArtUri(seedId, theme, compositionOf(defId, type), radiant, motif, m, restyle, p);
  // R3350000: a Mythic's normal picture with a diorama draws its slice of it, or all of them, where the painter draws it.
  const sliced =
    diorama !== null &&
    near &&
    starshipArt === null &&
    anomaly === null &&
    coreId === null &&
    restyle === null &&
    picture === "normal" &&
    ship === null &&
    dioramaOf(defId) !== null;
  const sliceIndex = diorama === null || diorama.slice === "all" ? 0 : diorama.slice;
  const overSlices = sliced && diorama?.slice === "all" ? (dioramaOf(defId)?.slices.slice(1) ?? []) : [];
  // #3674 (R3351000): a board face's slices over the farthest whose motion is one chain of loops run it on their own layers
  // (lift.ts). The farthest stays the window's own background: it holds the sky beside other roles in every diorama, so it
  // never lifts (lift.test.ts).
  const lifts = overSlices.map((_, k) => liftedSlice(defId, radiant, k + 1, diorama?.moving === true, motion));
  // R3340000: a live face's picture is in layers where it has parts to lay: a painter's own, whole, with a motion, no Battleship and no Anomaly's board (one picture).
  const layered =
    !sliced && live && motion !== null && near && starshipArt === null && anomaly === null && coreId === null && restyle === null && split === "whole" && ship === null;
  const uri = !near
    ? null
    : sliced
      ? dioramaSliceUri(defId, radiant, sliceIndex, diorama?.moving === true, motion)
      : layered
        ? drawn({ ...motion, detached: true }, "backdrop")
        : drawn(motion, split);
  const family =
    starship !== null
      ? "starship"
      : stinky
        ? stinkySubject(defId, cardName, tags, type).family
        : plus
          ? STINKYSCAPE_PLUS_FAMILY
          : yard
            ? yardSubject(defId, cardName, tags, type).family
            : coreId !== null
              ? "legacy"
              : undefined;
  const [skyTop, skyBottom] = THEME_PALETTES[theme].sky;
  return (
    <span
      ref={windowRef}
      className={classes(shape, className)}
      data-art="procedural"
      data-art-theme={theme}
      data-art-variant={variant}
      data-art-motif={motif ?? undefined}
      data-art-family={family}
      data-art-design={starshipArt?.design}
      data-art-picture={ownPicture || restyle !== null ? picture : undefined}
      data-art-part={split === "whole" ? undefined : split}
      data-art-anomaly={anomaly ?? undefined}
      data-art-decks={stinky ? (shipDecksOf(defId, ship) ?? undefined) : undefined}
      data-art-pending={uri === null ? "true" : undefined}
      data-art-moving={uri !== null && starship === null && anomaly === null && coreId === null && motion !== null ? "true" : undefined}
      data-art-live={layered ? "true" : undefined}
      data-art-slice={sliced ? sliceIndex : undefined}
      data-art-lifted={lifts.some((lift) => lift !== null) ? "true" : undefined}
      data-art-buffed={wear?.buffed === true ? "true" : undefined}
      data-art-frozen={wear?.frozen === true ? "true" : undefined}
      aria-hidden="true"
      style={
        uri === null
          ? ({ "--art-sky-1": skyTop, "--art-sky-2": skyBottom, ...wearStyle(wear, theme) } as CSSProperties)
          : { backgroundImage: `url("${uri}")`, backgroundSize: "cover", ...wearStyle(wear, theme) }
      }
    >
      {layered && motion !== null && (
        <>
          <span className="cf-art-layer cf-art-subject" style={{ backgroundImage: `url("${drawn(motion, "subject")}")` }} />
          <span className="cf-art-layer cf-art-motes" style={{ backgroundImage: `url("${particleLayerUri(motion, seedId)}")` }} />
        </>
      )}
      {overSlices.map((_, k) => {
        const lift = lifts[k] ?? null;
        return lift !== null ? (
          <span key={k + 1} className="cf-art-layer cf-art-slice" data-slice={k + 1}>
            {liftChain(lift)}
          </span>
        ) : (
          <span
            key={k + 1}
            className="cf-art-layer cf-art-slice"
            data-slice={k + 1}
            style={{ backgroundImage: `url("${dioramaSliceUri(defId, radiant, k + 1, diorama?.moving === true, motion)}")` }}
          />
        );
      })}
      {wear !== null && <ArtWear buffed={wear.buffed} frozen={wear.frozen} />}
    </span>
  );
}

/** #3674: a lift's layers, outermost first, each running one of its loops; the innermost draws the still picture. */
function liftChain(lift: SliceLift, at = 0): ReactElement | null {
  const move = lift.moves[at];
  if (move === undefined) return null;
  const last = at === lift.moves.length - 1;
  const style = {
    "--lift-seconds": `${fmt(move.seconds)}s`,
    "--lift-origin": move.origin === null ? "50% 50%" : `${fmt(move.origin[0])}% ${fmt(move.origin[1])}%`,
    ...(last ? { backgroundImage: `url("${lift.uri}")` } : {}),
  } as CSSProperties;
  return (
    <span className="cf-art-lift" data-lift-move={move.move} style={style}>
      {last ? null : liftChain(lift, at + 1)}
    </span>
  );
}
