// The effects layer's contract (https://github.com/Jlore-Studios/JackiOh/blob/41a9e93012f74da140de19a0da2d1a7af53e49d4/docs/polish/1-animations.md, Surface S1).

import type { CardType, GameEvent, KeywordKind, PlayerId, PlayerView, Rarity, Row, Tag } from "@jackioh/shared";
import type { ArtPlane } from "../cards/art/pictures.ts";
import type { SignatureFace } from "../cards/signatureFaces.ts";
import type { Side } from "../game/contract.ts";
import type { FxFigure } from "./figures.ts";
import type { FxCardHook } from "./motifs/names.ts";
import type { FxBigMoments } from "./settings.ts";

/** A point in fractions of a box's width and height. */
export type FxPoint = { x: number; y: number };

export type FxVec = { x: number; y: number };

export type FxBox = { x: number; y: number; width: number; height: number };

/**
 * R3334000: which box of a card a testid anchor's `at` is a share of: its art's frame (`.cf-art`), or
 * `picture`, the square its cover-fit picture fills (a Starship's hardpoints, in its picture's units).
 */
export type FxArtBox = "frame" | "picture";

/** Where a cue plays. `handCard` uses a counter, never an event's hidden card (R202). */
export type FxAnchor =
  | { kind: "testid"; testid: string; at?: FxPoint; art?: FxArtBox }
  | { kind: "crystal"; side: Side; index: number }
  | { kind: "handCard"; side: Side; pick: number }
  | { kind: "viewport"; at: FxPoint };

export type FxPreset =
  | "fire"
  | "ember"
  | "holy"
  | "sparkle"
  | "arcane"
  | "poison"
  | "smoke"
  | "dust"
  | "shard"
  | "spark"
  | "gold"
  | "prismatic"
  | "void"
  | "confetti"
  | "blood"
  | "frost"
  | "leaf"
  | "circuit"
  | "crumb"
  | "star"
  | "exhaust";

export type FxSpread = "point" | "area" | "ring";
/** Issue #2790: `absorb` is Armor's grey splat of the amount it took whole (R1361). */
export type FxSplatTone = "damage" | "heal" | "loss" | "absorb";
export type FxRayTone = "legendary" | "mythic" | "radiant" | "holy" | "victory";
export type FxBannerTone = "you" | "opponent" | "muted";
export type FxOutcome = "victory" | "defeat" | "draw";

/** `scale` multiplies particle size as `power` does speed (absent: 1). `colors` (#1447, hot first) replace the preset's palette. */
export type FxBurstCue = {
  kind: "burst";
  preset: FxPreset;
  at: FxAnchor;
  delayMs: number;
  count: number;
  spread: FxSpread;
  power: number;
  scale?: number;
  colors?: readonly string[];
};
/** `density` scales the trail and the arrival burst, as `count` does a burst's. */
export type FxProjectileCue = { kind: "projectile"; preset: FxPreset; from: FxAnchor; to: FxAnchor; delayMs: number; flightMs: number; density: number };
/** #1442: what a flavor's shot throws; `shots.ts` draws each with paths, never an image (B27). */
export type FxShotSprite = "arrow" | "boulder" | "book" | "seed" | "goo" | "snack" | "coin" | "bill" | "heart" | "emoji" | "token" | "fruit" | "jade";
/** #1442: a flavor's projectile: a lobbed `arc` of sprites, a glowing straight `bolt`, an instant `beam` or a claw-slash `swipe`. */
export type FxShot =
  | {
      motion: "arc";
      sprites: readonly FxShotSprite[];
      turn: "point" | "spin" | "float";
      count: number;
      trail?: FxPreset;
      scatter?: true;
      shake?: true;
    }
  | { motion: "bolt"; trail: FxPreset; wave?: true }
  | { motion: "beam" }
  | { motion: "swipe" };
/** #1442: a flavor's shot in `colors` (hot first), bursting `preset` where it lands; `density` as the projectile's. */
export type FxShotCue = {
  kind: "shot";
  shot: FxShot;
  colors: readonly string[];
  preset: FxPreset;
  from: FxAnchor;
  to: FxAnchor;
  delayMs: number;
  flightMs: number;
  density: number;
};
export type FxCrackCue = { kind: "crack"; at: FxAnchor; delayMs: number; durationMs: number };
export type FxRingCue = { kind: "ring"; preset: FxPreset; at: FxAnchor; delayMs: number; durationMs: number };
export type FxShakeCue = { kind: "shake"; trauma: number; delayMs: number };
/**
 * `amount` is the event's positive amount; the tone gives the sign ("−" for damage, loss and absorb, "+" for heal).
 * R5865550: `crit` marks a critical strike's damage (`damage.crit`), its number followed by a "!" and popped harder.
 * Issue #9800: `link` is the cause-to-target edge a damage splat draws for the legibility reader
 * (`e2e/support/legibility.ts`): the cause's and the target's testids, from redacted view data alone
 * (CLAUDE.md rule 7, R202). The DOM writes them as `data-link-from`/`data-link-to`.
 */
/** Issue #10110: `play` is the source's instance where `from` is only its caster's hero; the showcase holding that play takes `from`'s place as the link mounts (dom.ts). */
export type FxSplatLink = { from: string; to: string; play?: string };
export type FxSplatCue = { kind: "splat"; tone: FxSplatTone; amount: number; at: FxAnchor; delayMs: number; durationMs: number; crit?: true; link?: FxSplatLink };
/** R8519001: the line from a cause to what it reached, `link`'s two testids, a pulse travelling along it (fx/motifs/causeLink.ts). */
export type FxLinkCue = { kind: "link"; link: FxSplatLink; from: FxAnchor; to: FxAnchor; delayMs: number; durationMs: number };
export type FxRaysCue = { kind: "rays"; tone: FxRayTone; at: FxAnchor; delayMs: number; durationMs: number };
export type FxSheenCue = { kind: "sheen"; at: FxAnchor; delayMs: number; durationMs: number };
/** A card BACK flying between two anchors. It never carries a card identity (R202). R3337003: `spin` tumbles it as it flies (an asteroid out of a rift). */
export type FxGhostCue = { kind: "ghost"; from: FxAnchor; to: FxAnchor; delayMs: number; durationMs: number; spin?: true };
/**
 * R2789000: a combat keyword's icon popping over `at` for `durationMs` (the shared callout of the keyword
 * beats, fx/motifs/callout.ts). `still` draws it as a static icon, for reduced motion.
 */
export type FxCalloutCue = { kind: "callout"; keyword: KeywordKind; at: FxAnchor; delayMs: number; durationMs: number; still?: true };
export type FxArrowsCue = { kind: "arrows"; direction: "up" | "down"; at: FxAnchor; delayMs: number; durationMs: number };
export type FxBannerCue = { kind: "banner"; text: string; tone: FxBannerTone; delayMs: number; durationMs: number };
export type FxResultCue = { kind: "result"; outcome: FxOutcome; text: string; delayMs: number; durationMs: number };
/** R10110000: a plate on a card a board wipe takes, printing the name of the card that destroyed it, `link`ed to that card. */
export type FxCauseTagCue = { kind: "causeTag"; text: string; at: FxAnchor; link: FxSplatLink; delayMs: number; durationMs: number };
/** R502: a mana crystal cracking under #21 Hinder's refresh loss; the lasting mark is `manaMarks.ts`'s. */
export type FxFractureCue = { kind: "fracture"; at: FxAnchor; delayMs: number; durationMs: number };
/** Classic+ #24 Crushing Walls: walls close in from `at`'s left and right edges, each `reach` of its width deep. */
export type FxWallsCue = { kind: "walls"; at: FxAnchor; reach: number; delayMs: number; durationMs: number };
export type FxTint = { rim: string; core: string; glow: string };
/** R437: a mark's sigil branded onto a card (brand.ts). */
export type FxBrandCue = { kind: "brand"; at: FxAnchor; tint: FxTint; delayMs: number; durationMs: number };
/** R1363 (MN05): Armor taking a hit: `small` for half or more of a hit that still landed, `full` for the whole hit. */
export type FxShieldCue = { kind: "shield"; size: "small" | "full"; at: FxAnchor; delayMs: number; durationMs: number };
export type FxChaosLine = { text: string; reel: readonly string[]; landMs: number };
/** R436: the slot-machine reveal of what a Call to Chaos rolled (chaos.ts). */
export type FxChaosCue = { kind: "chaos"; title: string; lines: readonly FxChaosLine[]; delayMs: number; durationMs: number };
/**
 * R2652001: one coin or die of a batch. `faces` is every face it drew, `kept` the index of the one it
 * kept (Lucky's extra draws are the others), `tumble` the faces its reel shows before it lands on the
 * kept one (that face last), each as the words it shows, and `landMs` when it lands inside the entry.
 */
export type FxRollItem = { faces: readonly string[]; kept: number; tumble: readonly string[]; landMs: number };
/** R2652001: one panel over the board for a batch of coin flips or die rolls, every item at once. */
export type FxRollCue = {
  kind: "roll";
  title: string;
  die: "coin" | "die";
  items: readonly FxRollItem[];
  delayMs: number;
  durationMs: number;
  /** R3338000: Dice of Doom's d100, a big die tumbling across the board into the panel's place. */
  look?: "doom";
};
/** A small glyph a DOM cue draws (an emblem of `cards/art/emblems.ts`): SVG path data in a 24×24 box. */
export type FxIcon = { d: string; rule: "nonzero" | "evenodd" };
export type FxFogCue = {
  kind: "fog";
  tone: "damage" | "heal";
  from: FxAnchor;
  to: FxAnchor;
  tint: FxTint;
  icon: FxIcon | null;
  delayMs: number;
  durationMs: number;
};
/**
 * R2722001: a Mythic's takeover, its look a marquee card's own or the shared prismatic one. The board
 * darkens, a card-shaped silhouette (never a face, R202) sweeps across it into `at`, light rays turn
 * and a shockwave crosses both sides when it lands at `landMs`, all inside the entry and gone within
 * the effects' tail (R200). R3400000: "summit", "canvas" and "napkin" draw art of their own over the dark
 * (takeoverArt.ts), the same art Reduce Motion's still shows (game/TakeoverStill.tsx). R3405000: Meditative's
 * Mythics' twelve, from "ascent" to "fortress", each with art of its own. R3399002: Classic+'s four Mythics'
 * looks, "zealot", "portal", "stair" and "vineyard", each draw a picture of their own (takeoverArt.ts).
 * R3395001: Stinkyscape's "vault", "rod", "wire", "whiteDwarf" and "forge" have art of their own too.
 * R3402000: Core's Heroic Power's "rotunda" and Craft a Card's "crystalForge" join them, and My Pawn's
 * "pawn" and Zephrys's "genie" draw a drawing of their own too.
 */
export type TakeoverLook =
  | "prismatic"
  | "void"
  | "pawn"
  | "genie"
  | "rotunda"
  | "crystalForge"
  | "ai" | "abyss" | "freshJack" | "ikwzki" | "shockwave" | "alteran" | "edge" | "redNarcor" | "summit"
  | "canvas"
  | "napkin"
  | "ascent"
  | "workshop"
  | "brush"
  | "mine"
  | "quarry"
  | "pavilion"
  | "virus"
  | "dojo"
  | "studyHall"
  | "caneRack"
  | "warRoom"
  | "fortress"
  | "zealot"
  | "portal"
  | "stair"
  | "vineyard"
  | "vault"
  | "rod"
  | "wire"
  | "whiteDwarf"
  | "forge";
/**
 * R3345000: what a takeover's set piece shows of the card: its own picture, one CSS `background-image` per depth plane
 * (`ART_PLANES` order, far to nearest), its name and the hand it signs in (R2715002). It is the picture and the
 * name, never the definition, so the cue names no card (R202; a takeover plans only for a readable play). R3350000: a
 * Mythic with a diorama shows its slices instead (`slices`, far to near), its planes none. R8876000: `tinted` for a Radiant picture
 * delivered in the base colors, which the stage paints gold (fx.css).
 */
export type FxTakeoverStage = { planes: readonly string[]; name: string; face: SignatureFace; slices?: readonly FxTakeoverSlice[]; tinted?: true };
/**
 * R3350000: one slice of a Mythic's diorama on a takeover's stage: its picture (a CSS `background-image`), the plane it
 * stands in and its depth, 0 the farthest to 1 the nearest, which the camera flies toward and the nearest past (fx.css).
 */
export type FxTakeoverSlice = { image: string; plane: ArtPlane; depth: number };
/**
 * R3407000: `art`, a look of its own that draws its card's picture over the dark (`TAKEOVER_ART_LOOKS`), the
 * picture's URI: only ever a card the seat's own event names (R202).
 */
export type FxTakeoverCue = {
  kind: "takeover";
  /** R3345000: the card's art that takes the window while the entry holds a set piece; null without one (Big moments off, the cap): only the board's darkening and the sweep play. */
  stage: FxTakeoverStage | null;
  look: TakeoverLook;
  tint: FxTint;
  at: FxAnchor;
  landMs: number;
  delayMs: number;
  durationMs: number;
  art?: string;
  /** R4493001: the layer budget dropped the look's own art (takeoverArt.ts's parts or drawing) and its picture (`art`). */
  artless?: true;
  /** R4493001: the layer budget left it its dark and its sweep alone: no rays and no wave (nor a stage or art). */
  sweepOnly?: true;
};
/**
 * R2800000: a board clear's set piece over the whole layer, centred on `at`: a `vortex` (the board
 * twisting into a spiral that swallows what the wipe takes) or a `fold` (its edges folding inward into
 * black, the light coming back at `at`). `holdMs` is when the cards are swallowed, `spin` which way the
 * spiral turns, and `side` the one side it darkens (null: both). It names no card (R202).
 */
export type SetPieceShape =
  | "vortex"
  | "fold"
  | "rift"
  | "lamp"
  | "chalk"
  | "bend"
  | "freeze"
  | "abyss"
  | "crunch"
  | "doom"
  // R7053000: each game-winning card's win piece (fx/wins/), one shape a card.
  | WinShape;
/** R7053000: the win pieces' shapes, one per winning card (fx/wins/). */
export type WinShape = "summit" | "seal" | "expanse" | "shatter" | "tearOpen" | "tide" | "nova" | "spirit" | "photocopy" | "coda" | "horizon" | "infusion" | "unboxing";
/**
 * R3338000: the Terminus cards' shapes join them, each its card's own (fx/terminus/): `beats` are the
 * moments inside the cue its parts mark one by one (ms from its start: a star lighting, a lane chaining
 * shut), and `still` is the one frame Reduce Motion shows, holding nothing.
 */
export type FxSetPieceCue = {
  kind: "setPiece";
  shape: SetPieceShape;
  tint: FxTint;
  spin: 1 | -1;
  side: "you" | "opponent" | null;
  at: FxAnchor;
  holdMs: number;
  delayMs: number;
  durationMs: number;
  beats?: readonly number[];
  still?: true;
};
/**
 * R2801000: a Starship's launch over it, `at`: a 3-2-1 countdown, each count popping in at its
 * `countsMs` (none for a launch the queue does not hold), its engines igniting at `igniteMs`, and a
 * flame and a contrail as big as `size` says. `still` draws one still frame of it, for reduced motion.
 * It names no card (R202).
 */
export type StarshipSize = "small" | "medium" | "large";
export type FxLaunchCue = {
  kind: "launch";
  at: FxAnchor;
  tint: FxTint;
  size: StarshipSize;
  countsMs: readonly number[];
  igniteMs: number;
  delayMs: number;
  durationMs: number;
  still?: true;
};
/**
 * R3334000: one Starship module (its picture without its plate, `uri`) flying `from` → `to`: `dock`, a
 * fused piece's module mounting on its hardpoint; `recoil`, a cannon's kick back where it stands (`from`
 * = `to`); `blowOff`, a module torn off a wrecked hull, tumbling `spin` turns away. It names no card (R202).
 */
export type FxModuleMotion = "dock" | "recoil" | "blowOff";
export type FxModuleCue = {
  kind: "module";
  uri: string;
  motion: FxModuleMotion;
  from: FxAnchor;
  to: FxAnchor;
  /** How wide it is drawn, as a share of `to`'s box (its ship's picture). */
  share: number;
  /** When, ms into the cue, its flight (or its kick) ends: a docked module then holds on its hardpoint. */
  landMs: number;
  spin: number;
  delayMs: number;
  durationMs: number;
};
/** R3334000: a docked module's clamps closing and its weld flash at `at`, its hum `hum` (0–1) of full. */
export type FxWeldCue = { kind: "weld"; at: FxAnchor; hum: number; delayMs: number; durationMs: number };
/** R3334001: the lettering a Starship's name stamps across its hull in, its design's own. */
export type StarshipLettering = {
  font: "display" | "text" | "mono" | "signature" | "brush" | "copperplate" | "marker";
  weight: number;
  tracking: number;
  italic: boolean;
};
/** R3334001: a point of the cinematic's picture (shares of it, 0–1) and when, ms into the cue, it is reached. */
export type FxTimedPoint = { x: number; y: number; atMs: number };
/**
 * R3334001: a Starship's launch as a cinematic over the whole layer: the board dims, the ship's own
 * picture (`art`) fills the screen and the camera pans `cameraFrom` → `cameraTo` along its hull, past each
 * module (`stops`), its engines light in turn (`engines`, each throwing `sparks`), its public name stamps
 * across the hull at `stampMs` in its design's `lettering`, and at `climbMs` it climbs out of frame toward
 * its tile, `at`. `still` is the title card (the picture and the name, nothing moving), for reduced motion
 * and Big moments short or off.
 */
export type FxCinematicCue = {
  kind: "cinematic";
  art: string;
  name: string;
  lettering: StarshipLettering;
  /** The name's fill and edge, the design's livery (its windows and its hull). */
  letters: { fill: string; edge: string };
  size: StarshipSize;
  tint: FxTint;
  at: FxAnchor;
  cameraFrom: FxPoint;
  cameraTo: FxPoint;
  /** When the camera's pan starts and ends, ms into the cue; it then pulls back to the whole ship by `stampMs`. */
  panAtMs: number;
  panEndMs: number;
  zoom: number;
  stops: readonly FxTimedPoint[];
  engines: readonly FxTimedPoint[];
  sparks: number;
  stampMs: number;
  climbMs: number;
  delayMs: number;
  durationMs: number;
  still?: true;
};
/** R3334001: Stinkyscape's four War Doctrines (`stinkyscape-137-1` … `-4`). */
export type WarDoctrine = "land" | "sea" | "air" | "space";
/** R3334001: a War Doctrine announced over the Starship that cast it (`at`), in its own look; `text` its public card name. */
export type FxDoctrineCue = { kind: "doctrine"; doctrine: WarDoctrine; text: string; tint: FxTint; at: FxAnchor; delayMs: number; durationMs: number };
/** R3334003: a wrecked Starship's hull (`art`, its picture) breaking in two at `breakMs`, each half turning `turn` degrees away. */
export type FxWreckCue = { kind: "wreck"; art: string; at: FxAnchor; breakMs: number; turn: number; delayMs: number; durationMs: number };
/** R3334003: a brief scorch over the zone a Starship fell in. */
export type FxScorchCue = { kind: "scorch"; at: FxAnchor; delayMs: number; durationMs: number };
/**
 * R3336000: a Drone Battleship's layer over it, `at`: its armor plates glowing down as the Shield took a hit
 * ("plates", `count` of them, the first `lit` bright), or a bay of the Propagation layer opening ("bay": two
 * doors sliding apart, `count` lights staying on while drones remain). It names no card (R202).
 */
export type FxShipCue = {
  kind: "ship";
  move: "plates" | "bay";
  at: FxAnchor;
  tint: FxTint;
  count: number;
  lit: number;
  delayMs: number;
  durationMs: number;
};
/**
 * R3400001: one of a signature's drawn figures (figures.ts) covering `at`'s box in `tint`: a scroll, a
 * snowplow, a chalkboard, a die. `side` mirrors it for the other seat's play; `small` draws it at a second
 * card's size. A figure is a shape, never a card face (R202).
 */
export type FxFigureCue = {
  kind: "figure";
  figure: FxFigure;
  at: FxAnchor;
  tint: FxTint;
  delayMs: number;
  durationMs: number;
  side?: "you" | "opponent";
  size?: "small";
};
/**
 * R3337003: an Anomaly's rift down the middle of `side`'s half of the field, centred on `at`: it tears
 * open at `tearMs`, every card it takes is drawn into it (the stage's `pull`), and it flares white at
 * `flareMs`. It names no card (R202).
 */
export type FxRiftCue = {
  kind: "rift";
  at: FxAnchor;
  side: "you" | "opponent";
  tint: FxTint;
  tearMs: number;
  flareMs: number;
  delayMs: number;
  durationMs: number;
};
/**
 * R3337003: an Anomaly's title card stamped across the screen at `at`: its name (`text`, the board's own,
 * which is public) over its picture (`picture`, the SVG markup of `cards/art` `anomalyMarkup`, which the
 * layer draws in place, no image: B27). `still` draws it without motion, for reduced motion.
 */
export type FxAnomalyTitleCue = {
  kind: "anomalyTitle";
  at: FxAnchor;
  text: string;
  picture: string;
  tint: FxTint;
  delayMs: number;
  durationMs: number;
  still?: true;
};
/** R3337002: a Scanning Probe's radar sweep across the board from `at`, the hand of `side`: one wedge turning. It names no card (R202). */
export type FxRadarCue = { kind: "radar"; at: FxAnchor; side: "you" | "opponent"; tint: FxTint; delayMs: number; durationMs: number };
export type FxZoneCue = {
  kind: "zone";
  at: FxAnchor;
  tint: FxTint;
  text: string;
  direction: "up" | "down" | "none";
  delayMs: number;
  durationMs: number;
};

/**
 * R2800000: a card on the board drawn toward `to` (the card itself: it sinks where it stands) as a set
 * piece swallows it; a `conceal` hides it at the swallow. The stage undoes it at `durationMs`, or when
 * the board shows its next view.
 */
/**
 * R3338000: `staggerMs`, how long into the hold this card waits before it is drawn in (one after another),
 * and `travelMs`, how long it takes to get there.
 */
export type FxPullCue = { kind: "pull"; testid: string; to: FxAnchor; delayMs: number; durationMs: number; staggerMs?: number; travelMs?: number };

/** B46–B48 stage cues come from `stage.ts`, not the S7 recipe table. `hold` waits for board catch-up (BUILD M5-T4); `durationMs` is a safety cap (R200). */
export type FxHoldCue = {
  kind: "hold";
  from: FxAnchor | null;
  to: FxAnchor;
  delayMs: number;
  landMs: number;
  durationMs: number;
  /**
   * R10183000: a played Unit's charge ahead of its flight: the stand-in swells and lights up for
   * this long before the flight starts, then lands on `landMs` as it would without it.
   */
  chargeMs?: number;
  /** #2111, R2111000: it lands in a backrow zone, so it is laid down as a set, not slammed. */
  set?: true;
};
/**
 * B47: the card at `testid` is hidden: "now", or "after" its own motion. R10184000: "under" leaves it drawn but below the
 * effects layer (a card mid-play stands above it), so a Spell's exit can draw over it.
 */
export type FxConcealCue = { kind: "conceal"; testid: string; mode: "now" | "after" | "under"; delayMs: number; durationMs: number };
export type FxLungeCue = {
  kind: "lunge";
  attacker: string;
  target: string;
  delayMs: number;
  durationMs: number;
  /** #1442: a Ranged attacker fires from where it stands. */
  still?: true;
  /** R2789000: a Flying attacker's lunge arcs over the lane. */
  arc?: true;
  /** R3334002: a launched Starship with no weapons rams, turned prow first (`FX_STARSHIP_RAM_TURN_DEG`). */
  ram?: true;
};

/**
 * R10184000: a Spell leaving the hand, over `at` until it bursts: its outline drawn, then filled with light in its
 * flavor's colors (`tint`). `card` covers the hand card's box; `hand` is card-sized at the other seat's hand, whose
 * cards it never shows. `drop` is the director's alone: a `card` whose drag let it go on the board, covered where it rests.
 */
export type FxSpellExitCue = { kind: "spellExit"; at: FxAnchor; form: "card" | "hand" | "drop"; tint: FxTint; delayMs: number; durationMs: number };

export type FxCanvasCue = FxBurstCue | FxProjectileCue | FxShotCue | FxCrackCue | FxRingCue;
export type FxDomCue =
  | FxSplatCue
  | FxCauseTagCue
  | FxRaysCue
  | FxSheenCue
  | FxGhostCue
  | FxCalloutCue
  | FxArrowsCue
  | FxBannerCue
  | FxResultCue
  | FxFractureCue
  | FxWallsCue
  | FxBrandCue
  | FxShieldCue
  | FxChaosCue
  | FxRollCue
  | FxFogCue
  | FxZoneCue
  | FxTakeoverCue
  | FxSetPieceCue
  | FxLaunchCue
  | FxShipCue
  | FxRiftCue
  | FxAnomalyTitleCue
  | FxRadarCue
  | FxModuleCue
  | FxWeldCue
  | FxCinematicCue
  | FxDoctrineCue
  | FxWreckCue
  | FxScorchCue
  | FxFigureCue
  | FxLinkCue
  | FxSpellExitCue;
export type FxStageCue = FxHoldCue | FxConcealCue | FxLungeCue | FxPullCue;
export type FxCue = FxCanvasCue | FxShakeCue | FxDomCue | FxStageCue;

export type FxRecipe =
  | "cast"
  | "summon"
  | "impact"
  | "drain"
  | "heal"
  | "shieldBreak"
  | "death"
  | "void"
  | "bounce"
  | "burn"
  | "discard"
  | "draw"
  | "handGlint"
  | "shuffle"
  | "buff"
  | "keyword"
  | "counter"
  | "glint"
  | "radiant"
  | "smoke"
  | "fuse"
  | "mindControl"
  | "lock"
  | "trap"
  | "lunge"
  | "fizzle"
  | "mana"
  | "banner"
  | "fatigue"
  | "overflow"
  | "chaos"
  | "option"
  | "roll"
  | "brand"
  | "rewind"
  | "armor"
  | "nullify"
  | "curve"
  | "line";

export type FxDescriptor = { readonly recipe: FxRecipe };

/** Public catalog facts of a readable defId (base face); `undefined` for "hidden" or unknown. `type` and `tags` pick its look (`looks.ts`). */
export type FxCardFacts = { rarity?: Rarity; attack?: number; health?: number; type?: CardType; tags?: readonly Tag[] };

export type FxTrapZone = { player: PlayerId; row: Row; lane: number };

/** An unresolved play. `defId` is hidden when unreadable (R97), so recipes cannot key off it (R202). */
export type FxPlay = {
  player: PlayerId;
  instanceId: string;
  defId: string;
  castOnDraw: boolean;
  /** Events since this play's `cardPlayed` (the next is step 1), public on both seats (R202). */
  step: number;
  /** Public event types and counts, including the planned event (R202). */
  seen: Readonly<Partial<Record<GameEvent["type"], number>>>;
  /**
   * R2784000: the public ids its damage, destroyed, exiled and bounced events landed on, oldest first,
   * the planned entry's included (at most FX_MEMORY_HITS); absent before the first. A chain hops on from the last.
   */
  hits?: readonly string[];
  /**
   * R2797000: the card hook this entry is, when it is no play: a Death, a turn hook or Whenever
   * (`trigger`) or an Activate, opened by its `hookResolving` marker, or a Trap's `cast`, opened by its
   * `trapFired`. Absent for a play, from its `cardPlayed` on.
   */
  hook?: FxCardHook;
};

export type FxMemory = {
  /** Ignores hidden ids; tracks event order for cast-on-draw and plays until `cardResolved` or `countered`. */
  remember(events: readonly GameEvent[]): void;
  casterOf(instanceId: string): PlayerId | undefined;
  trapZoneOf(instanceId: string): FxTrapZone | undefined;
  resolving(): FxPlay | undefined;
  /** R3389000: every play and hook entry still open, outermost first (`resolving()` is the last). */
  plays(): readonly FxPlay[];
  /** R502: whether this very `cardPlayed` (the object remembered) was a cast on draw. */
  castOnDraw(event: GameEvent): boolean;
  /** R10184000: whether this very `cardPlayed` (the object remembered) followed its player's payment (made at a cost of 0 too), so was played and not cast. */
  paidPlay(event: GameEvent): boolean;
  /** R2789000: the last FX_MEMORY_RECENT events, the planned entry's last. */
  recent(): readonly GameEvent[];
  /** R2789000: the targets `attackerId` declared attacks on since the last `turnStarted`, oldest first. */
  attacksThisTurn(attackerId: string): readonly string[];
  /**
   * R3338000: the Terminus card whose turn the last `remember` opened (Event Horizon's extra turn, Last
   * Word's last one), when its events started a turn that card owed; else undefined.
   */
  opening(): { defId: string; player: PlayerId } | undefined;
  /** R3338000: the outermost play of `defId` still resolving (The Big Crunch's, around its casts), or undefined. */
  openPlay(defId: string): FxPlay | undefined;
  clear(): void;
};

export type FxPlanEnv = {
  /** `FX_INTENSITY_SCALE[settings.intensity]`; 0 plans nothing. */
  intensity: number;
  card: (defId: string) => FxCardFacts | undefined;
  memory: FxMemory;
  /** Facts no event carries, such as #21 Hinder's refresh loss (R502). */
  next?: PlayerView;
  /** R3334001: the Big moments setting (absent: "full"); a Starship's cinematic plays only at "full". */
  bigMoments?: FxBigMoments;
  /** R3334001: a phone's layer (narrower than `FX_MOBILE_WIDTH`): the Starship's moments throw fewer particles. */
  compact?: boolean;
  /** R4493000: a phone's window either way up (layers.ts `isPhoneViewport`): the Starship's cinematic draws no closer than its phone zoom. */
  phone?: boolean;
};

export type FxFrameSource = { request(callback: (timestampMs: number) => void): number; cancel(handle: number): void };
/** R5390000: the timer the director's steady-state sampling uses (the layer's `setTimeout`/`clearTimeout`); a test's fake fires it by hand. */
export type FxTimers = { set(callback: () => void, ms: number): number; clear(handle: number): void };
export type FxVisibility = { hidden(): boolean; subscribe(listener: () => void): () => void };
export type FxShakeOffset = { x: number; y: number; angle: number };
/** Where the shake goes. The default writes CSS `translate`/`rotate` on the board (S8). */
export type FxShakeSink = { apply(offset: FxShakeOffset): void; clear(): void };
