// The cue planner (https://github.com/Jlore-Studios/JackiOh/blob/41a9e93012f74da140de19a0da2d1a7af53e49d4/docs/polish/1-animations.md S6, S7): pure, it turns one animation entry into the
// effects that decorate it, reading only its arguments, never the DOM.
// R200: effects pace nothing. Every delay and duration derives from the entry's `durationMs` (D): an
// effect starts inside the entry (0 <= delay <= D), a projectile lands inside it (delay + flight <= D)
// and any tail is gone within FX_MAX_TAIL_MS of its end.
// R202: effects draw from the redacted stream only (the event, the entry's view, `env.card`). A
// "hidden" id or defId is never looked up, so a hidden card plans the same cues whatever it hides,
// gets no rarity entrance, and no cue carries a defId or a card name.
// CLAUDE.md rule 9: particle counts live in `TUNING`, game-over timings in `RESULT_TUNING`, the rest
// in `constants.ts`.

import type { GameEvent, PlayerView } from "@jackioh/shared";

import { GLITCH_WORDS } from "../cards/glitch.ts";
import { animationRow, animTestid, hitTestid, landingOf, locateInstance, pileTestid, slamFor, targetFor, type AnimationEntry, type EntrySlam } from "../game/animations.ts";
import { defIdOfInstance, sideOf, testid, type Side } from "../game/contract.ts";
import { armorTookHalf, damageFeel, damageTier, playTier, UNIT_SLAM, UNIT_SPLASH_TIERS, type PlayTier } from "../game/damageFeel.ts";
import { seatOutcome } from "../game/outcome.ts";
import { brandCues } from "./brand.ts";
import { castOnDrawCues, planCardFx, planCardMotif, planSignatureSweep, planSignatureZone } from "./cardFx.ts";
import { chaosCues } from "./chaos.ts";
import { optionCues } from "./option.ts";
import { rollCues } from "./rolls.ts";
import { planSystemMoment, transmuteCues } from "./systemMoments.ts";
import { flavorEntranceCues } from "./entrances.ts";
import { flavorExitCues } from "./exits.ts";
import { attackerOf, flavorLookOf, flavorSourceOf } from "./flavorSource.ts";
import { FLAVOR_LOOKS, flavorLook } from "./flavors.ts";
import { bannerCue as banner, frac, ghostCue as ghost, raysCue as rays, ringCue as ring, tid as anchor, tunedBurst, viewportCenter } from "./build.ts";
import { MOTIF_TUNING } from "./motifs/build.ts";
import { lookOf, TONE_LOOKS, ZONE_DEFAULT, ZONE_LOOKS, type ZoneLook } from "./looks.ts";
import type { MotifSpec } from "./motifs/build.ts";
import { planMotif } from "./motifs/index.ts";
import { shieldCues } from "./shield.ts";
import { planBeats } from "./motifs/beats.ts";
import { planAnomaly } from "./anomaly.ts";
import { planSetPiece } from "./setPieces.ts";
import { planBattleship } from "./battleship.ts";
import { planTerminus, planTerminusFollow } from "./terminus/index.ts";
import { planWin } from "./wins/index.ts";
import { shiftCues } from "./terminus/build.ts";
import { causeOf, linkOf, sourceAnchor } from "./source.ts";
import { spellExitCues, spellExitOf } from "./spellExit.ts";
import { planStarship } from "./starship.ts";
import { shotCue } from "./stage.ts";
import { entranceCues, entranceEchoMs, entranceLandMs } from "./takeover.ts";
import {
  FX_ARMOR_TRAUMA,
  FX_BURN_AT,
  FX_CAST_SCALE_MAX,
  FX_CAST_SCALE_STEP,
  FX_CAST_TRAUMA,
  FX_COUNTER_TRAUMA,
  FX_CRACK_TAIL_MS,
  FX_DEATH_EMBER_AT,
  FX_DEATH_SMOKE_AT,
  FX_FATIGUE_FLIGHT_FRACTION,
  FX_FATIGUE_STREAK_AT,
  FX_FLAVOR_LIVE,
  FX_FLAVOR_VOLLEY_MAX,
  FX_FLICKER_RETURN_AT,
  FX_FOG_HIT_AT,
  FX_FOG_TAIL_MS,
  FX_HANDOVER_BANNER_MS,
  FX_HEAL_SPLAT_AT,
  FX_LEGENDARY_TRAUMA,
  FX_LETHAL_LEAD_MAX_MS,
  FX_MIND_CONTROL_FLIGHT_FRACTION,
  FX_MOTIF_PHASES,
  FX_OVERFLOW_FIZZLE_AT,
  FX_PLAY_HEAVY_TRAUMA,
  FX_PLAY_MASSIVE_TRAUMA,
  FX_PROJECTILE_FLIGHT_FRACTION,
  FX_RADIANT_BURST_AT,
  FX_REDIRECT_FLIGHT_FRACTION,
  FX_EXECUTION_LEAD_MS,
  FX_RESULT_MS,
  FX_RESULT_TRAUMA,
  FX_REWIND_TRAUMA,
  FX_SHAKE_MAX_PX,
  FX_LUNGE_STRIKE_AT,
  FX_SPELL_SHOT_LAUNCH_AT,
  FX_SLAM_MAX_TRAUMA,
  FX_SLAM_STATS_MIN,
  FX_SLAM_TRAUMA_PER_STAT,
  FX_SPLAT_HOLD_MS,
  FX_TEXT,
  FX_ZONE_COUNT_AT,
  FX_ZONE_TAIL_MS,
} from "./constants.ts";
import type {
  FxAnchor,
  FxBurstCue,
  FxCardFacts,
  FxCrackCue,
  FxCue,
  FxOutcome,
  FxPlanEnv,
  FxPoint,
  FxPreset,
  FxProjectileCue,
  FxRaysCue,
  FxRecipe,
  FxShakeCue,
  FxSplatCue,
  FxSplatLink,
  FxSplatTone,
  FxSpread,
} from "./types.ts";

/* Tuning tables (rule 9) */

/** Each burst's particle count at intensity "normal" and its power. Every count is at least 6, so "low" plans fewer. */
const TUNING = {
  cast: { count: 24, power: 1 },
  castOpponent: { count: 12, power: 0.8 },
  summonDust: { count: 30, power: 1.1 },
  // #185: the dust under a landing Unit, by its tier.
  slamGrains: { count: 8, power: 0.5 },
  slamCloud: { count: 48, power: 1.3 },
  slamHeavy: { count: 64, power: 1.6 },
  summonGold: { count: 40, power: 1.3 },
  summonPrismatic: { count: 44, power: 1.3 },
  impactSpark: { count: 24, power: 1.2 },
  impactHeavy: { count: 44, power: 1.45 },
  impactDust: { count: 22, power: 0.9 },
  impactPoison: { count: 20, power: 0.8 },
  drainVoid: { count: 16, power: 0.8 },
  healHoly: { count: 26, power: 0.9 },
  shieldShard: { count: 28, power: 1.3 },
  deathEmber: { count: 36, power: 0.9 },
  deathSmoke: { count: 16, power: 0.7 },
  pileSmoke: { count: 8, power: 0.6 },
  exileVoid: { count: 18, power: 0.9 },
  bounceSmoke: { count: 12, power: 0.7 },
  burnFire: { count: 32, power: 1 },
  burnEmber: { count: 18, power: 0.9 },
  burnGraveEmber: { count: 8, power: 0.6 },
  fatigueDust: { count: 16, power: 0.8 },
  fatigueSmoke: { count: 8, power: 0.6 },
  fatigueVoid: { count: 12, power: 0.8 },
  overflowSmoke: { count: 12, power: 0.7 },
  overflowEmber: { count: 8, power: 0.6 },
  discardEmber: { count: 8, power: 0.6 },
  handSparkle: { count: 10, power: 0.7 },
  shuffleArcane: { count: 8, power: 0.6 },
  counterPoison: { count: 12, power: 0.7 },
  counterSparkle: { count: 8, power: 0.7 },
  glintArcane: { count: 8, power: 0.6 },
  radiantGold: { count: 34, power: 1.1 },
  transformSmoke: { count: 10, power: 0.6 },
  transformArcane: { count: 10, power: 0.9 },
  fuseSmoke: { count: 12, power: 0.7 },
  fuseArcane: { count: 20, power: 1 },
  controlArcane: { count: 18, power: 1 },
  lungeDust: { count: 12, power: 0.8 },
  fizzleSmoke: { count: 10, power: 0.7 },
  // docs/classic-sets.md B3, B5's events.
  announceSparkle: { count: 10, power: 0.6 },
  animateArcane: { count: 12, power: 0.8 },
  crumbleShard: { count: 26, power: 1.1 },
  crumbleDust: { count: 14, power: 0.8 },
  counterShard: { count: 22, power: 1.2 },
  counterVoid: { count: 16, power: 0.9 },
  flickerArcane: { count: 14, power: 0.9 },
  healthSetHoly: { count: 18, power: 0.9 },
  rewindArcane: { count: 40, power: 1.2 },
  resultConfetti: { count: 90, power: 1.4 },
  resultShard: { count: 36, power: 1.5 },
  resultSmoke: { count: 24, power: 0.9 },
  resultEmber: { count: 30, power: 1 },
  resultDust: { count: 16, power: 0.8 },
  // Issue #124: family looks (looks.ts) and the runner's new shapes.
  castAccent: { count: 14, power: 0.9 },
  summonAccent: { count: 16, power: 1 },
  impactAccent: { count: 12, power: 1 },
  multicastFlare: { count: 28, power: 1.2 },
  multicastMotes: { count: 12, power: 0.7 },
  zoneWave: { count: 22, power: 0.9 },
  zoneMotes: { count: 10, power: 0.6 },
  fogHit: { count: 10, power: 0.8 },
} as const;

type TuningKey = keyof typeof TUNING;

/** The game-over sequence's own timings (S7 `planResult`), all inside FX_RESULT_MS. */
const RESULT_TUNING = {
  crackMs: 900,
  impactDelayMs: 200,
  smokeDelayMs: 300,
} as const;

/**
 * R9269003: a solved puzzle's execution. Each hit leaves the viewer's hero at its `atMs`, flies `flightMs` and lands harder than
 * the one before; the last lands as the enemy hero shatters, `FX_EXECUTION_LEAD_MS` in.
 */
const EXECUTION_TUNING = {
  flightMs: 260,
  ringMs: 420,
  hits: [
    { atMs: 0, preset: "spark", trauma: 0.2 },
    { atMs: 180, preset: "ember", trauma: 0.3 },
    { atMs: 340, preset: "fire", trauma: 0.4 },
    { atMs: FX_EXECUTION_LEAD_MS - 260, preset: "prismatic", trauma: 0 },
  ],
} as const;

/** The bottom center of a box: where a landing unit kicks up dust. */
const FOOT: FxPoint = { x: 0.5, y: 1 };

const HIDDEN_ID = "hidden";

const SIDES: readonly Side[] = ["you", "opponent"];

/* Anchors */

const isCard = (tgt: string): boolean => tgt.startsWith("card-");
const isHandCard = (tgt: string): boolean => tgt.startsWith("hand-card-");
/* Cue builders */

function burst(
  intensity: number,
  preset: FxPreset,
  at: FxAnchor,
  spread: FxSpread,
  delayMs: number,
  key: TuningKey,
  scale?: number,
  colors?: readonly string[],
): FxBurstCue {
  const tuning = TUNING[key];
  return {
    kind: "burst",
    preset,
    at,
    delayMs,
    count: Math.max(1, Math.round(tuning.count * intensity)),
    spread,
    power: tuning.power,
    ...(scale === undefined || scale === 1 ? {} : { scale }),
    ...(colors === undefined ? {} : { colors }),
  };
}

function projectile(intensity: number, preset: FxPreset, from: FxAnchor, to: FxAnchor, flightMs: number): FxProjectileCue {
  return { kind: "projectile", preset, from, to, delayMs: 0, flightMs, density: intensity };
}

function splat(D: number, tone: FxSplatTone, amount: number, at: FxAnchor, delayMs: number, crit = false, link?: FxSplatLink): FxSplatCue {
  const cue: FxSplatCue = { kind: "splat", tone, amount, at, delayMs, durationMs: D - delayMs + FX_SPLAT_HOLD_MS };
  const marked = crit ? { ...cue, crit: true as const } : cue;
  return link === undefined ? marked : { ...marked, link };
}

/**
 * Issue #9800: the damage splat's cause-to-target edge, or undefined when either end is unreadable.
 * The cause is the same mapping the cue already uses (`sourceAnchor`: a unit, backrow or hand card,
 * a remembered trap's zone, or a remembered caster's hero); a hidden source stamps nothing (R202).
 */
function splatLink(sourceId: string | null, p: Plan): FxSplatLink | undefined {
  const cause = causeOf(sourceId, p.view, p.env.memory);
  return linkOf(cause.anchor, anchor(p.tgt), cause.play);
}

/** R5865550: a critical strike's hit (`damage.crit`), whose splat prints a "!". */
function critOf(event: GameEvent): boolean {
  return event.type === "damage" && event.crit === true;
}

function crack(D: number, at: FxAnchor, delayMs: number): FxCrackCue {
  return { kind: "crack", at, delayMs, durationMs: D - delayMs + FX_CRACK_TAIL_MS };
}

/** The trauma for a peak shake of `px`: offset is FX_SHAKE_MAX_PX × trauma² (shake.ts) (#57, #185). */
export function traumaForShakePx(px: number): number {
  return px <= 0 ? 0 : Math.min(1, Math.sqrt(px / FX_SHAKE_MAX_PX));
}

function pushShake(cues: FxCue[], intensity: number, base: number, delayMs: number): void {
  const trauma = Math.min(1, base * intensity);
  if (trauma > 0) {
    const cue: FxShakeCue = { kind: "shake", trauma, delayMs };
    cues.push(cue);
  }
}

/* R2784000: the generic rows drawn as motifs (https://github.com/Jlore-Studios/JackiOh/blob/cefa23e20e843ca685cb4bf4b9cce979b3aa0046/docs/polish/9-card-animations.md) */

/** The default look each delegated row draws its motif in: its old preset's flavor, else Holy or Dark. */
const MOTIF_ROW_LOOK = {
  bless: FLAVOR_LOOKS.Holy,
  curse: FLAVOR_LOOKS.Dark,
  flight: FLAVOR_LOOKS.Spirit,
  mana: FLAVOR_LOOKS.Holy,
  snap: FLAVOR_LOOKS.Dark,
  bind: FLAVOR_LOOKS.Dark,
};

/** A generic row as its motif with default parameters: the default look, the intensity for scale. */
function motifRow(motif: keyof typeof MOTIF_ROW_LOOK, p: Plan): FxCue[] {
  const spec: MotifSpec = { motif, look: MOTIF_ROW_LOOK[motif], scale: p.env.intensity, row: "replace" };
  return planMotif(spec, p.entry, p.view, p.env);
}

/* Recipes: one per FxRecipe (S7) */

type Plan = {
  entry: AnimationEntry;
  view: PlayerView;
  env: FxPlanEnv;
  /** The duration the runner gave this entry. */
  D: number;
  /** `targetFor(event, view)`, never null here. */
  tgt: string;
};

type Recipe = (event: GameEvent, p: Plan) => FxCue[];

const cast: Recipe = (event, p) => {
  // B5 E1: an announced play glows where it hangs; B3.2: an ability flares on its card.
  if (event.type === "cardAnnounced") {
    const at = anchor(p.tgt);
    const cues: FxCue[] = [ring(p.D, "arcane", at, 0), burst(p.env.intensity, "sparkle", at, "ring", 0, "announceSparkle")];
    if (isCard(p.tgt) || isHandCard(p.tgt)) cues.push({ kind: "sheen", at, delayMs: 0, durationMs: p.D });
    return cues;
  }
  if (event.type === "activated") {
    const at = anchor(p.tgt);
    return [ring(p.D, "arcane", at, 0), burst(p.env.intensity, "arcane", at, "point", 0, "cast")];
  }
  if (event.type !== "cardPlayed") return [];
  // R502: a card cast as it was drawn never was in a hand; it bursts out of the Deck pile instead.
  if (p.env.memory.castOnDraw(event)) return castOnDrawCues(event, p);
  const paired = p.entry.events.some((e) => e.type === "summoned" && e.instanceId === event.instanceId);
  if (paired) return [];
  // R10184000: a Spell leaving the hand has an exit of its own (spellExit.ts), its burst and accent at its own beat.
  if (spellExitOf(p.entry, event, p.view, p.env) !== null) return [];
  const at = anchor(p.tgt);
  // R2722001: a Mythic's play bursts once its takeover's hold is over, as its card moves (a set piece's, R2785000).
  const wait = p.entry.setPiece?.holdMs ?? 0;
  // Issue #124: a card the viewer reads flares in its family's look as well; R2722002: never as it is
  // set face-down, which keys nothing on the card.
  const look = event.formerId === undefined ? lookOf(factsOf(event.defId, p.env)) : undefined;
  const accent = look === undefined ? [] : [burst(p.env.intensity, look.preset, at, "ring", wait, "castAccent")];
  // #1444: a readable face-up play bursts in its flavor particle; a face-down or hidden one bursts arcane.
  const flavor = FX_FLAVOR_LIVE && event.formerId === undefined ? flavorLookOf(event.defId, event.instanceId, p.view) : null;
  const base = flavor?.particle ?? "arcane";
  if (isCard(p.tgt) || isHandCard(p.tgt)) {
    return [burst(p.env.intensity, base, at, "area", wait, "cast"), ring(p.D, "arcane", at, wait), ...accent];
  }
  return [burst(p.env.intensity, base, at, "point", wait, "castOpponent"), ...accent];
};

/** #185: when a Unit hits the table, after the slam's anticipation and a set piece's hold (R2722001, R2785000). */
export function slamLandMs(entry: Pick<AnimationEntry, "slam" | "setPiece" | "charge">, D: number): number {
  return entranceLandMs(entry, D);
}

/**
 * R10183000: the dust a landing throws into the neighboring lanes beside it, only the lanes that
 * exist, at the landing beat: Large and up wash over the Units beside them, played or summoned.
 * Tiny to Medium stay where they are.
 */
function neighborCues(slam: EntrySlam, i: number, at: number, view: PlayerView, lane: number): FxCue[] {
  if (!UNIT_SPLASH_TIERS.has(slam.tier)) return [];
  const lanes = (slam.side === "you" ? view.you.units : view.opponent.units).length;
  return [lane - 1, lane + 1]
    .filter((n) => n >= 1 && n <= lanes)
    .map((n) => burst(i, "dust", anchor(testid.zone(slam.side, "units", n), FOOT), "ring", at, "slamCloud"));
}

/** #185: what the board throws up under a landing Unit, by its tier (UNIT_SLAM's `board`). */
function slamCues(slam: EntrySlam, i: number, D: number, tgt: string, at: number, view: PlayerView, lane: number, echo = false): FxCue[] {
  const feel = UNIT_SLAM[slam.tier];
  const zone = anchor(tgt);
  const foot = anchor(tgt, FOOT);
  const cues: FxCue[] = [];
  switch (feel.board) {
    case "none":
      break;
    case "grains":
      cues.push(burst(i, "dust", foot, "ring", at, "slamGrains"));
      break;
    case "puff":
      cues.push(burst(i, "dust", foot, "ring", at, "summonDust"));
      break;
    case "cloud":
      cues.push(ring(D, "dust", zone, at), burst(i, "dust", foot, "ring", at, "slamCloud"));
      break;
    case "cracks":
    case "crater":
      cues.push(ring(D, "dust", zone, at), burst(i, "dust", foot, "ring", at, "slamCloud"), burst(i, "dust", foot, "area", at, "slamHeavy"));
      break;
  }
  // R10186000: another copy of a wave throws up its own zone's dust alone; the wave shakes the board once.
  if (echo) return cues;
  cues.push(...neighborCues(slam, i, at, view, lane));
  if (feel.shockwave) cues.push(ring(D, "dust", viewportCenter(), at));
  pushShake(cues, i, traumaForShakePx(slam.shakePx), at);
  return cues;
}

const summon: Recipe = (event, p) => {
  // #185: the entry's slam, when it is this event's Unit landing (`slamEntries`).
  const landing = landingOf(event);
  const slam = landing === null ? undefined : slamFor(p.entry, landing);
  // R10186000: a wave's copies all land on one beat, and only its first shakes the board.
  const echo = p.entry.wave !== undefined && p.entry.events.find((e) => landingOf(e) !== null) !== event;
  const landAt = slamLandMs(p.entry, p.D);
  // B3.1: an Animated card lifts off its backrow zone into its unit zone.
  if (event.type === "animated") {
    const home = anchor(testid.zone(sideOf(p.view, event.player), "backrow", event.backrowLane));
    const lift = [ghost(p.D, home, anchor(p.tgt)), burst(p.env.intensity, "arcane", home, "point", 0, "animateArcane")];
    // #1445: an Animated card takes its flavor's entrance too; a hidden one keeps the lift alone.
    const flavor = flavorEntranceCues({ defId: event.defId, instanceId: event.instanceId, view: p.view, D: p.D, tgt: p.tgt, intensity: p.env.intensity, landAt });
    if (slam !== undefined) return [...lift, ...slamCues(slam, p.env.intensity, p.D, p.tgt, landAt, p.view, event.unitLane), ...flavor];
    return [...lift, ring(p.D, "dust", anchor(p.tgt), landAt), burst(p.env.intensity, "dust", anchor(p.tgt, FOOT), "ring", landAt, "summonDust"), ...flavor];
  }
  if (event.type !== "summoned") return [];
  const i = p.env.intensity;
  const facts = event.row === "units" && event.defId !== HIDDEN_ID ? p.env.card(event.defId) : undefined;
  // #1445: a face-up summon takes its flavor's entrance; a backrow set keeps today's dust burst.
  const flavor = event.row === "units" ? flavorEntranceCues({ defId: event.defId, instanceId: event.instanceId, view: p.view, D: p.D, tgt: p.tgt, intensity: i, landAt }) : [];
  if (facts === undefined) return [burst(i, "dust", anchor(p.tgt, FOOT), "ring", landAt, "summonDust"), ...flavor];

  const at = anchor(p.tgt);
  const cues: FxCue[] =
    slam === undefined
      ? [ring(p.D, "dust", at, landAt), burst(i, "dust", anchor(p.tgt, FOOT), "ring", landAt, "summonDust")]
      : slamCues(slam, i, p.D, p.tgt, landAt, p.view, event.lane, echo);
  cues.push(...flavor);
  if (echo) return cues;
  let entrance = 0;
  // R2722001: a Legendary's or a Mythic's entrance is bigger than the rays alone: a ring of its light
  // bursts out where it lands, and the shake is FX_LEGENDARY_TRAUMA's (a Mythic's takeover is takeover.ts's).
  // R2803000: the Legendary's ring carries its echo, the same wave behind as the takeover's second
  // shockwave, so a summoned Legendary lands in the shared entrance's language.
  if (facts.rarity === "Legendary") {
    cues.push(
      rays(p.D, "legendary", at, 0),
      burst(i, "gold", at, "area", landAt, "summonGold"),
      ring(p.D, "gold", at, landAt),
      ring(p.D, "gold", at, entranceEchoMs(p.D, landAt)),
    );
    entrance = FX_LEGENDARY_TRAUMA;
  } else if (facts.rarity === "Mythic") {
    cues.push(rays(p.D, "mythic", at, 0), burst(i, "prismatic", at, "area", landAt, "summonPrismatic"), ring(p.D, "prismatic", at, landAt));
    entrance = FX_LEGENDARY_TRAUMA;
  }
  if (slam !== undefined) {
    // The slam's own shake is in slamCues; a Legendary's entrance still lands on top of it.
    pushShake(cues, i, entrance, landAt);
    return cues;
  }
  const stats = (facts.attack ?? 0) + (facts.health ?? 0);
  const slamTrauma =
    stats >= FX_SLAM_STATS_MIN
      ? Math.min(FX_SLAM_MAX_TRAUMA, (stats - FX_SLAM_STATS_MIN + 1) * FX_SLAM_TRAUMA_PER_STAT)
      : 0;
  // A shake is at most 1 before the intensity scales it (B9), however its parts add up.
  pushShake(cues, i, Math.min(1, slamTrauma + entrance), landAt);
  return cues;
};

type DamageEvent = Extract<GameEvent, { type: "damage" }>;

/**
 * #1443: every impact at `hit`. `flavorParticle` is the accent of a flavor shot that flew instead of
 * the projectile; without one the accent is looked up.
 */
function impactTail(event: DamageEvent, p: Plan, hit: number, flavorParticle?: FxPreset): FxCue[] {
  const i = p.env.intensity;
  const feel = damageFeel(event.amount);
  const tier = damageTier(event.amount);
  const particleIntensity = i * feel.particleScale;
  const at = anchor(p.tgt);
  const cues: FxCue[] = [];
  cues.push(burst(particleIntensity, "spark", at, "point", hit, tier === "big" || tier === "giga" ? "impactHeavy" : "impactSpark"));
  if (event.amount > 0) cues.push(splat(p.D, "damage", event.amount, at, hit, critOf(event), splatLink(event.sourceId, p)));
  // Issue #124: a spell's or a card's hit lands in its family's look as well.
  if (!event.combat) {
    const accent = flavorParticle ?? lookOf(sourceFacts(event.sourceId, p.view, p.env))?.preset;
    if (accent !== undefined) cues.push(burst(particleIntensity, accent, at, "area", hit, "impactAccent"));
  }
  if (tier === "moderate" || tier === "big" || tier === "giga") {
    cues.push(burst(particleIntensity, "dust", anchor(p.tgt, FOOT), "area", hit, "impactDust"));
  }
  if (tier === "giga") cues.push(ring(p.D, "dust", viewportCenter(), hit));
  // R1363: the Armor took half or more of the hit.
  if (armorTookHalf(event.absorbed, event.amount)) cues.push(...shieldCues("small", at, p.D, hit, i));
  // B35: the board shakes here, by the tier's shakePx (#57's DAMAGE_FEEL); a Normal hit stays still.
  pushShake(cues, i, traumaForShakePx(feel.shakePx), hit);
  return cues;
}

/** The remembered projectile when one flies, then every impact at its landing. */
function impactCues(event: DamageEvent, p: Plan): FxCue[] {
  const i = p.env.intensity;
  const at = anchor(p.tgt);
  const cues: FxCue[] = [];
  let hit = 0;
  if (!event.combat) {
    const src = sourceAnchor(event.sourceId, p.view, p.env.memory);
    if (src !== null && src.anchor.kind === "testid" && src.anchor.testid !== p.tgt) {
      const flight = frac(FX_PROJECTILE_FLIGHT_FRACTION, p.D);
      const preset: FxPreset = src.kind === "hand" || src.kind === "hero" ? "fire" : "arcane";
      cues.push(projectile(i, preset, src.anchor, at, flight));
      hit = flight;
    }
  }
  return [...cues, ...impactTail(event, p, hit)];
}

const impact: Recipe = (event, p) => {
  if (event.type !== "damage") return [];
  if (!FX_FLAVOR_LIVE || event.combat || event.sourceId === null) return impactCues(event, p);
  const src = flavorSourceOf(event.sourceId, p.view);
  if (src === null || (src.anchor.kind === "testid" && src.anchor.testid === p.tgt)) return impactCues(event, p);
  // #1443: the source card's flavor flies at the target and every impact waits for the landing.
  // Chaos picks one look per source, so a volley of one Chaos card is uniform.
  const look = flavorLook(src.flavor, event.sourceId);
  let index = 0;
  for (const other of p.entry.events) {
    if (other === event) break;
    if (other.type === "damage" && !other.combat && other.sourceId === event.sourceId) index += 1;
  }
  const cues: FxCue[] = [];
  if (index < FX_FLAVOR_VOLLEY_MAX) {
    const launch = frac(FX_SPELL_SHOT_LAUNCH_AT, p.D);
    cues.push(shotCue(look, src.anchor, anchor(p.tgt), launch, p.D - launch, p.env.intensity));
  }
  return [...cues, ...impactTail(event, p, p.D, look.particle)];
};

/**
 * R1363: the Armor took the whole hit (`damageAbsorbed`). R2803000 folds `ward` into the rows: the full shield in Holy, landing with the hit.
 * R3857000: a hero's kept Armor gain (`armorGained`) blooms the same shield over the hero, with no shake.
 */
const armor: Recipe = (event, p) => {
  if (event.type !== "damageAbsorbed" && event.type !== "armorGained") return [];
  const at = anchor(p.tgt);
  const land = frac(FX_MOTIF_PHASES.land, p.D);
  const cues: FxCue[] = [];
  for (const cue of shieldCues("full", at, p.D, land, p.env.intensity)) {
    cues.push(cue.kind === "burst" ? { ...cue, colors: FLAVOR_LOOKS.Holy.colors } : cue);
  }
  if (event.type === "damageAbsorbed") pushShake(cues, p.env.intensity, FX_ARMOR_TRAUMA, land);
  return cues;
};

/**
 * R5045000: a damage pool nullified part of a hit (`damageNullified`). A cool ring pulses from the
 * pool's card (S+ #42 Force Projector, S+ #123 Oct), a mote carries the soak to the hit's target, and
 * there a small shield blooms with the nullified number in the absorb tone, landing with the mote, so
 * a hit that seemed to do nothing shows where it went. No shake: nothing got through.
 */
const nullify: Recipe = (event, p) => {
  if (event.type !== "damageNullified") return [];
  const land = frac(FX_MOTIF_PHASES.land, p.D);
  const struck = hitTestid(p.view, event.targetId);
  const pool = locateInstance(p.view, event.instanceId);
  const cues: FxCue[] = [];
  if (pool !== null) {
    cues.push(ring(p.D, "arcane", anchor(pool), 0));
    if (struck !== null && struck !== pool) cues.push(projectile(p.env.intensity, "arcane", anchor(pool), anchor(struck), land));
  }
  if (struck === null) return cues;
  const at = anchor(struck);
  return [...cues, ...shieldCues("small", at, p.D, land, p.env.intensity), splat(p.D, "absorb", event.amount, at, land)];
};

const drain: Recipe = (event, p) => {
  if (event.type === "healthSet") return healthSetCues(event, p);
  if (event.type !== "healthLost") return [];
  const at = anchor(p.tgt);
  return [burst(p.env.intensity, "void", at, "area", 0, "drainVoid"), splat(p.D, "loss", event.amount, at, 0)];
};

const heal: Recipe = (event, p) => {
  if (event.type !== "healed") return [];
  const at = anchor(p.tgt);
  return [
    rays(p.D, "holy", at, 0),
    burst(p.env.intensity, "holy", at, "area", 0, "healHoly"),
    splat(p.D, "heal", event.amount, at, frac(FX_HEAL_SPLAT_AT, p.D)),
  ];
};

/** A Divine Shield breaking. R2803000 folds `ward` into the rows: the gold ring and Holy shards, landing with the break. */
const shieldBreak: Recipe = (event, p) => {
  if (event.type !== "divineShieldLost") return [];
  const at = anchor(p.tgt);
  const land = frac(FX_MOTIF_PHASES.land, p.D);
  const cues: FxCue[] = [
    ring(p.D, "gold", at, 0),
    { ...tunedBurst(p.env.intensity, "shard", at, "ring", land, MOTIF_TUNING.small), colors: FLAVOR_LOOKS.Holy.colors },
  ];
  pushShake(cues, p.env.intensity, FX_ARMOR_TRAUMA, land);
  return cues;
};

const death: Recipe = (event, p) => {
  if (event.type !== "destroyed" && event.type !== "crumbled") return [];
  const i = p.env.intensity;
  const at = anchor(p.tgt);
  if (event.type === "crumbled") {
    // B3.3: Brittle runs out and the card shatters like glass (a pile stands in).
    if (!isCard(p.tgt) && !isHandCard(p.tgt)) return [burst(i, "shard", at, "point", 0, "crumbleShard")];
    return [
      crack(p.D, at, 0),
      burst(i, "shard", at, "ring", frac(FX_DEATH_EMBER_AT, p.D), "crumbleShard"),
      burst(i, "dust", at, "area", frac(FX_DEATH_SMOKE_AT, p.D), "crumbleDust"),
    ];
  }
  if (!isCard(p.tgt)) return [burst(i, "smoke", at, "point", 0, "pileSmoke")];
  // #1446: a card the view showed face-up adds its flavor's exit (exits.ts); a face-down one, the
  // viewer's own unrevealed Trap, keeps today's death alone (CLAUDE.md rule 7).
  const exit = flavorExitCues({
    defId: event.defId,
    instanceId: event.instanceId,
    view: p.view,
    D: p.D,
    tgt: p.tgt,
    intensity: i,
    pile: animTestid.graveyard(sideOf(p.view, event.owner)),
  });
  return [
    crack(p.D, at, 0),
    // R2789000: the poison a Poisonous kill leaves is the death's own, keyed on the event's `via`.
    ...(event.via === "Poisonous" ? [burst(i, "poison", at, "area", 0, "impactPoison")] : []),
    burst(i, "ember", at, "area", frac(FX_DEATH_EMBER_AT, p.D), "deathEmber"),
    burst(i, "smoke", at, "area", frac(FX_DEATH_SMOKE_AT, p.D), "deathSmoke"),
    ...exit,
  ];
};

const exile: Recipe = (event, p) => {
  // B5 E22: a flicker blinks the card through the void and back into its zone.
  if (event.type !== "exiled" && event.type !== "flickered") return [];
  const at = anchor(p.tgt);
  const out: FxCue[] = [ring(p.D, "void", at, 0), burst(p.env.intensity, "void", at, "area", 0, "exileVoid")];
  if (event.type === "flickered") {
    const back = frac(FX_FLICKER_RETURN_AT, p.D);
    out.push(ring(p.D, "arcane", at, back), burst(p.env.intensity, "arcane", at, "ring", back, "flickerArcane"));
  }
  return out;
};

const bounce: Recipe = (event, p) => {
  if (event.type !== "bounced") return [];
  const at = anchor(p.tgt);
  const cues: FxCue[] = [burst(p.env.intensity, "smoke", at, "area", 0, "bounceSmoke")];
  if (isCard(p.tgt)) cues.push(ghost(p.D, at, anchor(animTestid.hand(sideOf(p.view, event.owner)))));
  return cues;
};

/**
 * R318: the card a full hand cannot take burns, its ashes reaching the graveyard as the entry ends.
 * The card itself is the board's `burn-notice` (face or back by R97); this only lights it.
 */
const burn: Recipe = (event, p) => {
  if (event.type !== "burned") return [];
  const at = anchor(p.tgt);
  const delay = frac(FX_BURN_AT, p.D);
  return [
    burst(p.env.intensity, "fire", at, "area", delay, "burnFire"),
    burst(p.env.intensity, "ember", at, "area", delay, "burnEmber"),
    burst(p.env.intensity, "ember", anchor(animTestid.graveyard(sideOf(p.view, event.owner))), "point", p.D, "burnGraveEmber"),
  ];
};

const discard: Recipe = (event, p) => {
  if (event.type !== "discarded") return [];
  const graveyard = animTestid.graveyard(sideOf(p.view, event.owner));
  return [
    ghost(p.D, anchor(p.tgt), anchor(graveyard)),
    burst(p.env.intensity, "ember", anchor(graveyard), "point", p.D, "discardEmber"),
  ];
};

const draw: Recipe = (event, p) => {
  if (event.type !== "drawn") return [];
  return motifRow("flight", p);
};

const handGlint: Recipe = (event, p) => {
  if (event.type !== "addedToHand") return [];
  const side = sideOf(p.view, event.player);
  return [burst(p.env.intensity, "sparkle", anchor(animTestid.hand(side)), "area", 0, "handSparkle")];
};

const shuffle: Recipe = (event, p) => {
  // R1838001: a Trade: a card back from the trader's hand into their deck, whichever seat watches.
  if (event.type === "traded") {
    const side = sideOf(p.view, event.player);
    const library = animTestid.library(side);
    return [
      ghost(p.D, anchor(animTestid.hand(side)), anchor(library)),
      burst(p.env.intensity, "arcane", anchor(library), "point", p.D, "shuffleArcane"),
    ];
  }
  if (event.type !== "shuffledIn") return [];
  const side = sideOf(p.view, event.player);
  const library = animTestid.library(side);
  // #3347: a mulligan's returned cards fly into the deck from their hand (a back, whichever seat watches).
  const from = p.view.phase === "mulligan" ? anchor(animTestid.hand(side)) : viewportCenter();
  return [
    ghost(p.D, from, anchor(library)),
    burst(p.env.intensity, "arcane", anchor(library), "point", p.D, "shuffleArcane"),
  ];
};

/** B3.4: a buff's arrows fly as `bless` when it nets up, as `curse` when it nets down. */
const buff: Recipe = (event, p) => {
  // R2784000: the transform family plans through one shared transmute, never bless/curse.
  if (event.type === "upgraded" || event.type === "degraded") return transmuteCues(p.entry, p.view, p.env);
  if (event.type !== "buffed") return [];
  const net = event.attack + event.health;
  if (net === 0) return [];
  return motifRow(net > 0 ? "bless" : "curse", p);
};

const keyword: Recipe = (event, p) => {
  if (event.type !== "keywordGranted") return [];
  // #1598: a keyword the unit loses (R46) reads as a curse does, whatever the keyword.
  return motifRow(event.lost === true ? "curse" : "bless", p);
};

const counter: Recipe = (event, p) => {
  // R2784000: a quest's count ticks as `tally` (systemMoments.ts), never as a counter.
  if (event.type !== "counterChanged") return [];
  const at = anchor(p.tgt);
  if (event.counter === "plague") return [burst(p.env.intensity, "poison", at, "area", 0, "counterPoison")];
  return [burst(p.env.intensity, "sparkle", at, "point", 0, "counterSparkle")];
};

const glint: Recipe = (event, p) => {
  if (event.type === "costChanged") return [burst(p.env.intensity, "arcane", anchor(p.tgt), "point", 0, "glintArcane")];
  if (event.type === "modifierChanged" && event.added) {
    return [burst(p.env.intensity, "arcane", anchor(p.tgt), "point", 0, "glintArcane")];
  }
  if (event.type === "deanimated") {
    // B3.1: the Unit settles back into its backrow zone.
    const from = anchor(testid.zone(sideOf(p.view, event.player), "units", event.unitLane));
    return [ghost(p.D, from, anchor(p.tgt)), burst(p.env.intensity, "arcane", anchor(p.tgt), "point", p.D, "glintArcane")];
  }
  if (event.type === "numberChanged") {
    // Classic+ #41: a number set outright shimmers on the card.
    const at = anchor(p.tgt);
    return [{ kind: "sheen", at, delayMs: 0, durationMs: p.D }, burst(p.env.intensity, "arcane", at, "point", 0, "glintArcane")];
  }
  return [];
};

const radiant: Recipe = (event, p) => {
  if (event.type !== "radiantSet" && event.type !== "questCompleted") return [];
  const at = anchor(p.tgt);
  const cues: FxCue[] = [
    { kind: "sheen", at, delayMs: 0, durationMs: p.D },
    burst(p.env.intensity, "gold", at, "area", frac(FX_RADIANT_BURST_AT, p.D), "radiantGold"),
  ];
  if (isCard(p.tgt)) cues.push(rays(p.D, "radiant", at, 0));
  return cues;
};

const smoke: Recipe = (event, p) => {
  // R2784000: `transformed` plans through one shared transmute, never its own smoke.
  if (event.type !== "transformed") return [];
  return transmuteCues(p.entry, p.view, p.env);
};

const fuse: Recipe = (event, p) => {
  // R2784000: `fused` plans through one shared transmute, never its own projectiles.
  if (event.type !== "fused") return [];
  return transmuteCues(p.entry, p.view, p.env);
};

const mindControl: Recipe = (event, p) => {
  if (event.type === "stolen") return stolenCues(event, p);
  if (event.type !== "controlChanged") return [];
  const i = p.env.intensity;
  const at = anchor(p.tgt);
  const from = event.instanceId === HIDDEN_ID ? null : locateInstance(p.view, event.instanceId);
  if (from === null) return [burst(i, "arcane", at, "area", 0, "controlArcane")];
  const flight = frac(FX_MIND_CONTROL_FLIGHT_FRACTION, p.D);
  return [projectile(i, "arcane", anchor(from), at, flight), burst(i, "arcane", at, "area", flight, "controlArcane")];
};

const lock: Recipe = (event, p) => {
  if (event.type !== "locked" && event.type !== "unlocked") return [];
  // B5 E20: an unlock snaps the chains in gold shards.
  return motifRow("bind", p);
};

const trap: Recipe = (event, p) => {
  if (event.type !== "trapFired") return [];
  return motifRow("snap", p);
};

const lunge: Recipe = (event, p) => {
  if (event.type === "redirected") return redirectedCues(event, p);
  if (event.type !== "attackDeclared") return [];
  // #1444: a non-Ranged attacker's contact burst is its flavor particles; Ranged keeps dust.
  let preset: FxPreset = "dust";
  if (FX_FLAVOR_LIVE) {
    const attacker = attackerOf(event.attackerId, p.view);
    if (attacker !== null && !attacker.ranged) {
      preset = flavorLookOf(attacker.defId, event.attackerId, p.view)?.particle ?? "dust";
    }
  }
  // R10182000: the dust is kicked up as the strike pushes off, not as the attacker rises.
  return [burst(p.env.intensity, preset, anchor(p.tgt, FOOT), "point", frac(FX_LUNGE_STRIKE_AT, p.D), "lungeDust")];
};

const fizzle: Recipe = (event, p) => {
  // B5 E3: a draw the limit stopped puffs from the deck; R800: a discard a guard stopped fizzles over the hand.
  if (event.type !== "attackCancelled" && event.type !== "countered" && event.type !== "drawLimited" && event.type !== "discardPrevented") return [];
  if (event.type === "countered") return counteredCues(p);
  return [burst(p.env.intensity, "smoke", anchor(p.tgt), "point", 0, "fizzleSmoke")];
};

const mana: Recipe = (event, p) => {
  if (event.type !== "manaChanged") return [];
  return motifRow("mana", p);
};

const turnBanner: Recipe = (event, p) => {
  if (event.type === "turnAutoEnded") return [banner(p.D, FX_TEXT.autoEnded, "muted")];
  // B5 E10: an effect cut the turn short.
  if (event.type === "turnCutShort") return [banner(p.D, FX_TEXT.turnCutShort, "muted")];
  // R3925000: a loop reached the loop cap and stopped.
  if (event.type === "loopCapped") return [banner(p.D, FX_TEXT.loopCapped, "muted")];
  // R1183002: the AI plays the rest of the turn.
  if (event.type === "autopilotEngaged") return [banner(p.D, FX_TEXT.autopilot, "muted")];
  // R1843000, R1843002: a player voted out, and an escape, in that player's colors.
  if (event.type === "votedOut") return [banner(p.D, FX_TEXT.votedOut, sideOf(p.view, event.player))];
  if (event.type === "fled") return [banner(p.D, FX_TEXT.escaped, sideOf(p.view, event.player))];
  // R676: a Glitch's banner is its own corrupted name (cards/glitch.ts), whatever it did.
  if (event.type === "glitched") return [banner(p.D, GLITCH_WORDS.name, "muted")];
  // R983: a Feng Shui judgement is 吉 or 凶 on the turn banner.
  if (event.type === "fengShui")
    return [banner(p.D, event.outcome === "positive" ? FX_TEXT.auspicious : FX_TEXT.inauspicious, "muted")];
  if (event.type !== "turnStarted") return [];
  // R845: an extra turn's banner says so.
  if (event.extra === true) {
    if (event.player === p.view.viewer) {
      return [banner(p.D, FX_TEXT.yourExtraTurn, "you"), rays(p.D, "victory", viewportCenter(), 0)];
    }
    return [banner(p.D, FX_TEXT.opponentExtraTurn, "opponent")];
  }
  if (event.player === p.view.viewer) {
    return [banner(p.D, FX_TEXT.yourTurn, "you"), rays(p.D, "victory", viewportCenter(), 0)];
  }
  return [banner(p.D, FX_TEXT.opponentTurn, "opponent")];
};

/**
 * R315, R318: a draw finds the library empty. Void wisps streak from the pile to its owner's hero, landing
 * just inside the entry (R200), where the `damage` entry after it pops the number and shakes by the amount.
 */
const fatigue: Recipe = (event, p) => {
  if (event.type !== "fatigue") return [];
  const i = p.env.intensity;
  const at = anchor(p.tgt);
  const hero = anchor(testid.hero(sideOf(p.view, event.player)));
  const leave = frac(FX_FATIGUE_STREAK_AT, p.D);
  const flight = frac(FX_FATIGUE_FLIGHT_FRACTION, p.D);
  const streak: FxProjectileCue = { kind: "projectile", preset: "void", from: at, to: hero, delayMs: leave, flightMs: flight, density: i };
  return [
    burst(i, "dust", at, "area", 0, "fatigueDust"),
    burst(i, "smoke", at, "point", 0, "fatigueSmoke"),
    streak,
    burst(i, "void", hero, "point", leave + flight, "fatigueVoid"),
  ];
};

/**
 * R316, R318: a full library turns a card away. One sent to the graveyard flies there as a card back (R202:
 * a ghost never names a card); its face, when the viewer may read it, is the board's `overflow-card`.
 */
const overflow: Recipe = (event, p) => {
  if (event.type !== "libraryOverflow") return [];
  const i = p.env.intensity;
  const at = anchor(p.tgt);
  const cues: FxCue[] = [ring(p.D, "fire", at, 0)];
  if (event.outcome === "graveyard") {
    const graveyard = anchor(animTestid.graveyard(sideOf(p.view, event.player)));
    cues.push(ghost(p.D, at, graveyard), burst(i, "ember", graveyard, "point", p.D, "overflowEmber"));
    return cues;
  }
  cues.push(burst(i, "smoke", at, "point", frac(FX_OVERFLOW_FIZZLE_AT, p.D), "overflowSmoke"));
  return cues;
};

/* docs/classic-sets.md B3, B5's events: their own looks, inside R200's bounds */

/** The engine writes a hero target as `hero-<playerId>` (as `damage` does). */
const HERO_ID = /^hero-(p1|p2)$/;

/** Where an instance or hero id is drawn in `view`, or null. */
function idAnchor(view: PlayerView, id: string): FxAnchor | null {
  if (id === HIDDEN_ID) return null;
  const hero = HERO_ID.exec(id)?.[1];
  if (hero !== undefined) return anchor(testid.hero(sideOf(view, hero as "p1" | "p2")));
  const at = locateInstance(view, id);
  return at === null ? null : anchor(at);
}

/** B5 E1: a countered card shatters where it hung; a pile stands in for it. */
function counteredCues(p: Plan): FxCue[] {
  const i = p.env.intensity;
  const at = anchor(p.tgt);
  if (!isCard(p.tgt) && !isHandCard(p.tgt)) {
    return [burst(i, "void", at, "point", 0, "counterVoid"), burst(i, "smoke", at, "point", 0, "fizzleSmoke")];
  }
  const cues: FxCue[] = [
    crack(p.D, at, 0),
    burst(i, "shard", at, "ring", 0, "counterShard"),
    burst(i, "void", at, "area", 0, "counterVoid"),
  ];
  pushShake(cues, i, FX_COUNTER_TRAUMA, 0);
  return cues;
}

/**
 * B5 E2, E16: a stolen card flies from where it was to its thief's hand. The ghost is a card back
 * (R202): which card it is shows only where the view names it.
 */
function stolenCues(event: Extract<GameEvent, { type: "stolen" }>, p: Plan): FxCue[] {
  const from = sideOf(p.view, event.from);
  const source: FxAnchor =
    event.zone === "hand"
      ? anchor(animTestid.hand(from))
      : event.zone === "library"
        ? anchor(animTestid.library(from))
        : event.zone === "graveyard"
          ? anchor(animTestid.graveyard(from))
          : event.zone === "exile"
            ? anchor(animTestid.exile(from))
            : event.zone === "field"
              ? (idAnchor(p.view, event.instanceId) ?? viewportCenter())
              : viewportCenter();
  const flight = frac(FX_MIND_CONTROL_FLIGHT_FRACTION, p.D);
  return [
    ghost(p.D, source, anchor(p.tgt)),
    burst(p.env.intensity, "arcane", source, "point", 0, "controlArcane"),
    burst(p.env.intensity, "arcane", anchor(p.tgt), "area", flight, "controlArcane"),
  ];
}

/** B5 E9: the hit, attack or pick flies off its old target onto the new one. */
function redirectedCues(event: Extract<GameEvent, { type: "redirected" }>, p: Plan): FxCue[] {
  const i = p.env.intensity;
  const at = anchor(p.tgt);
  const from = idAnchor(p.view, event.fromId);
  if (from === null) return [ring(p.D, "arcane", at, 0), burst(i, "spark", at, "point", 0, "impactSpark")];
  const flight = frac(FX_REDIRECT_FLIGHT_FRACTION, p.D);
  return [ring(p.D, "arcane", from, 0), projectile(i, "arcane", from, at, flight), burst(i, "spark", at, "point", flight, "impactSpark")];
}

/**
 * B5 E7: a hero's health set outright. Not damage and not a heal (R18's lose health is the nearest
 * rule), so it reads as either by the way it went.
 */
function healthSetCues(event: Extract<GameEvent, { type: "healthSet" }>, p: Plan): FxCue[] {
  const i = p.env.intensity;
  const at = anchor(p.tgt);
  const before = (sideOf(p.view, event.player) === "you" ? p.view.you : p.view.opponent).hero.health;
  const change = event.health - before;
  if (change > 0) return [rays(p.D, "holy", at, 0), burst(i, "holy", at, "area", 0, "healthSetHoly"), splat(p.D, "heal", change, at, 0)];
  if (change < 0) return [burst(i, "void", at, "area", 0, "drainVoid"), splat(p.D, "loss", -change, at, 0)];
  return [ring(p.D, "arcane", at, 0)];
}

/** Classic+ #35 Rollback: the whole board rewinds. */
const rewind: Recipe = (event, p) => {
  if (event.type !== "rolledBack") return [];
  const cues: FxCue[] = [
    { kind: "sheen", at: anchor(p.tgt), delayMs: 0, durationMs: p.D },
    burst(p.env.intensity, "arcane", viewportCenter(), "ring", 0, "rewindArcane"),
  ];
  pushShake(cues, p.env.intensity, FX_REWIND_TRAUMA, 0);
  return cues;
};

/** C+ #62 KY's Papaya (R831003): the curve drawn across the board, cell to cell in lane order. */
const curve: Recipe = (event, p) => {
  if (event.type !== "curveDrawn") return [];
  const cells = event.cells.map((cell) => anchor(testid.zone(sideOf(p.view, cell.player), cell.row, cell.lane)));
  const step = Math.floor(p.D / Math.max(1, cells.length));
  const cues: FxCue[] = cells.map((cell, i) => ring(p.D, "arcane", cell, i * step));
  for (let i = 1; i < cells.length; i += 1) {
    const from = cells[i - 1];
    const to = cells[i];
    if (from === undefined || to === undefined) continue;
    cues.push({ ...projectile(p.env.intensity, "arcane", from, to, step), delayMs: (i - 1) * step });
  }
  return cues;
};

/** S+ #109 Lancer, #126 Vela, #127 Corvus (R3554005): the line drawn to its tile — a ring at each
 * cell after the first and one beam from the first cell to the last, fire for a laser. */
const line: Recipe = (event, p) => {
  if (event.type !== "lineDrawn") return [];
  const cells = event.cells.map((cell) => anchor(testid.zone(sideOf(p.view, cell.player), cell.row, cell.lane)));
  if (cells.length < 2) return [];
  const preset = event.laser === true ? "fire" : "arcane";
  const step = Math.floor(p.D / Math.max(1, cells.length - 1));
  const cues: FxCue[] = cells.slice(1).map((cell, i) => ring(p.D, preset, cell, (i + 1) * step));
  const from = cells[0];
  const to = cells[cells.length - 1];
  if (from !== undefined && to !== undefined) {
    cues.push({ ...projectile(p.env.intensity, preset, from, to, p.D), delayMs: 0 });
  }
  return cues;
};

/* Issue #124: the runner's new entry shapes (game/runs.ts), each planned as one */

/** The public facts of a readable defId; undefined for R97's sentinel or an unknown id (R202). */
function factsOf(defId: string, env: FxPlanEnv): FxCardFacts | undefined {
  return defId === HIDDEN_ID ? undefined : env.card(defId);
}

/** The public facts of the card a non-combat hit's source instance is (R202: undefined when hidden). */
function sourceFacts(sourceId: string | null, view: PlayerView, env: FxPlanEnv): FxCardFacts | undefined {
  if (sourceId === null || sourceId === HIDDEN_ID) return undefined;
  const defId = defIdOfInstance(view, sourceId);
  return defId === undefined ? undefined : factsOf(defId, env);
}

/** A card another card cast flares at its caster's hero, in its family look (arcane when the view hides it). */
function castCues(entry: AnimationEntry, view: PlayerView, env: FxPlanEnv): FxCue[] {
  const cast = entry.cast;
  const played = entry.events.find((event) => event.type === "cardPlayed");
  if (cast === undefined || played === undefined || played.type !== "cardPlayed") return [];
  const at = anchor(testid.hero(sideOf(view, played.player)));
  const look = lookOf(factsOf(cast.by, env)) ?? TONE_LOOKS.cast;
  const scale = Math.min(FX_CAST_SCALE_MAX, 1 + (cast.ordinal - 1) * FX_CAST_SCALE_STEP);
  const cues: FxCue[] = [
    burst(env.intensity, look.preset, at, "area", 0, "multicastFlare", scale),
    burst(env.intensity, look.preset, at, "ring", 0, "multicastMotes", scale),
    ring(entry.durationMs, look.ring, at, 0),
  ];
  pushShake(cues, env.intensity, FX_CAST_TRAUMA, 0);
  return cues;
}

/** A run that reached every card of one pile: one wave over the pile, instead of one flash per card. */
function zoneCues(entry: AnimationEntry, view: PlayerView, env: FxPlanEnv): FxCue[] {
  const zone = entry.zone;
  if (zone === undefined) return [];
  const D = entry.durationMs;
  const at = anchor(pileTestid(zone));
  const first = entry.events[0];
  const zl: ZoneLook = (first === undefined ? undefined : ZONE_LOOKS[first.type]) ?? ZONE_DEFAULT;
  const pop = frac(FX_ZONE_COUNT_AT, D);
  return [
    {
      kind: "zone",
      at,
      tint: zl.look.tint,
      text: `×${String(zone.count)}`,
      direction: zl.direction,
      delayMs: 0,
      durationMs: D + FX_ZONE_TAIL_MS,
    },
    burst(env.intensity, zl.look.preset, at, "area", pop, "zoneWave"),
    burst(env.intensity, zl.look.preset, at, "ring", pop, "zoneMotes"),
  ];
}

/** The instance ids of `side`'s units `entry` reached, in lane order, then its hero when reached too. */
function sweepOrder(entry: AnimationEntry, view: PlayerView, side: Side): string[] {
  const sv = side === "you" ? view.you : view.opponent;
  const reached = new Set<string>();
  for (const event of entry.events) {
    if (event.type === "damage" || event.type === "healed" || event.type === "damageAbsorbed") reached.add(event.targetId);
    else if (event.type === "divineShieldLost") reached.add(event.instanceId);
  }
  const ids: string[] = [];
  for (const unit of sv.units) {
    if (unit !== null && reached.has(unit.instanceId)) ids.push(unit.instanceId);
  }
  const hero = `hero-${sv.player}`;
  if (reached.has(hero)) ids.push(hero);
  return ids;
}

/**
 * A run of hits or heals that swept a side: one fog rolling over each swept side's row, in the look of
 * what cast it, with every hit and number landing on one beat under it (R10184000).
 */
function sweepCues(entry: AnimationEntry, view: PlayerView, env: FxPlanEnv): FxCue[] {
  const sweep = entry.sweep;
  if (sweep === undefined) return [];
  const D = entry.durationMs;
  const i = env.intensity;
  const look = lookOf(sourceFacts(sweep.sourceId, view, env)) ?? TONE_LOOKS[sweep.tone];
  // #1443: one volley of the source's flavor, each shot landing on its target's fog hit.
  const flavorFrom = FX_FLAVOR_LIVE && sweep.sourceId !== null ? flavorSourceOf(sweep.sourceId, view) : null;
  const flavorShot = flavorFrom !== null && sweep.sourceId !== null ? flavorLook(flavorFrom.flavor, sweep.sourceId) : null;
  let shots = 0;
  const cues: FxCue[] = [];
  // Issue #9800: the sweep's damage splats stamp the sweep source's edge, as the row's own do.
  const sweepCause = causeOf(sweep.sourceId, view, env.memory);
  // R10184000: one beat for every hit of the sweep, so it reads as one wave.
  const hit = Math.round(D * FX_FOG_HIT_AT);
  for (const side of sweep.sides) {
    const order = sweepOrder(entry, view, side);
    if (order.length === 0) continue;
    const first = order[0];
    const last = order[order.length - 1];
    if (first === undefined || last === undefined) continue;
    cues.push({
      kind: "fog",
      tone: sweep.tone,
      from: idAnchor(view, first) ?? viewportCenter(),
      to: idAnchor(view, last) ?? viewportCenter(),
      tint: look.tint,
      icon: look.icon,
      delayMs: 0,
      durationMs: D + FX_FOG_TAIL_MS,
    });
  }
  for (const event of entry.events) {
    if (event.type !== "damage" && event.type !== "healed" && event.type !== "divineShieldLost" && event.type !== "damageAbsorbed") {
      continue;
    }
    const target = event.type === "divineShieldLost" ? event.instanceId : event.targetId;
    const at = idAnchor(view, target);
    if (at === null) continue;
    if (event.type === "divineShieldLost") {
      cues.push(ring(D, "gold", at, hit), burst(i, "shard", at, "ring", hit, "shieldShard"));
    } else if (event.type === "damageAbsorbed") {
      cues.push(...shieldCues("full", at, D, hit, i));
    } else {
      if (event.type === "damage" && flavorFrom !== null && flavorShot !== null && shots < FX_FLAVOR_VOLLEY_MAX) {
        const from = flavorFrom.anchor;
        if (!(from.kind === "testid" && at.kind === "testid" && from.testid === at.testid)) {
          cues.push(shotCue(flavorShot, from, at, 0, hit, i));
          shots += 1;
        }
      }
      cues.push(burst(i, look.preset, at, "area", hit, "fogHit"));
      if (event.amount > 0) {
        const link = event.type === "damage" ? linkOf(sweepCause.anchor, at, sweepCause.play) : undefined;
        cues.push(splat(D, event.type === "damage" ? "damage" : "heal", event.amount, at, hit, critOf(event), link));
      }
      if (event.type === "damage" && armorTookHalf(event.absorbed, event.amount)) cues.push(...shieldCues("small", at, D, hit, i));
    }
  }
  return cues;
}

const RECIPES: { readonly [R in FxRecipe]: Recipe } = {
  cast,
  summon,
  impact,
  drain,
  heal,
  shieldBreak,
  death,
  void: exile,
  bounce,
  burn,
  discard,
  draw,
  handGlint,
  shuffle,
  buff,
  keyword,
  counter,
  glint,
  radiant,
  smoke,
  fuse,
  mindControl,
  lock,
  trap,
  lunge,
  fizzle,
  mana,
  banner: turnBanner,
  fatigue,
  overflow,
  // R436 (chaos.ts) and R437 (brand.ts).
  chaos: (event, p) => chaosCues(event, p.D, p.env.intensity),
  // R8389003: the option a card took, chosen or rolled, on Call to Chaos's panel (option.ts).
  option: (event, p) => optionCues(event, p.D, p.env.intensity),
  // R2652001: a batch of coin flips or die rolls, every one landing at once in one panel (rolls.ts).
  roll: (event, p) => rollCues(event, p.D, p.env.intensity),
  brand: (event, p) => brandCues(event, anchor(p.tgt), p.D, p.env.intensity),
  rewind,
  armor,
  nullify,
  curve,
  line,
};

/* Public planners (S6) */

/** R10186000: a wave shakes the board once, by its strongest shake, though each copy's own entrance may bring one. */
function oneShake(cues: readonly FxCue[]): FxCue[] {
  const shakes = cues.filter((cue) => cue.kind === "shake");
  const strongest = shakes.reduce<FxShakeCue | null>((most, cue) => (most === null || cue.trauma > most.trauma ? cue : most), null);
  return cues.filter((cue) => cue.kind !== "shake" || cue === strongest);
}

/**
 * Each event's row recipe, in event order. R502: while a card with a bespoke recipe (its `{ bespoke }`
 * entry in its set's effects table, cardFx.ts) resolves, that recipe may claim an event of its own
 * resolution first, adding to the row's cues or replacing them. R2784000: a card whose entry names a
 * motif plays it first, over this entry's events it reads, and those it replaces draw no row recipe.
 */
export function planFx(entry: AnimationEntry, view: PlayerView, env: FxPlanEnv): FxCue[] {
  if (!(env.intensity > 0)) return [];
  // Jlore Jlards' end-of-turn draw is drawn by its own layer (jlards/HandDeal.tsx).
  if (entry.deal !== undefined) return [];
  const motif = planCardMotif(entry, view, env);
  // R2800000: a board clear's set piece draws its wipe's removals in place of their own rows.
  const setPiece = planSetPiece(entry, view, env);
  // R3338000: a Terminus card's signature draws its run in place of their own rows, as its planner says.
  const terminus = planTerminus(entry, view, env);
  // R2801000: so does the Starship, its fuse run's fusions and its launch.
  const starship = planStarship(entry, view, env);
  // R3336000: and the Drone Battleship's layers, the Shield's redirect and absorbed hits.
  const battleship = planBattleship(entry, view, env);
  // R3337003: and an Anomaly's rift, its side's cards going and its board's coming.
  const anomaly = planAnomaly(entry, view, env);
  // R7053000: and a winning card's win piece, its `gameOver`.
  const win = planWin(entry, view, env);
  const replaced = (event: GameEvent): boolean =>
    win?.replaces.has(event) === true ||
    motif?.replaces.has(event) === true ||
    setPiece?.replaces.has(event) === true ||
    terminus?.replaces.has(event) === true ||
    starship?.replaces.has(event) === true ||
    battleship?.replaces.has(event) === true ||
    anomaly?.replaces.has(event) === true;
  const cues: FxCue[] = [
    ...(motif?.cues ?? []),
    ...(setPiece?.cues ?? []),
    ...(terminus?.cues ?? []),
    ...(starship?.cues ?? []),
    ...(battleship?.cues ?? []),
    ...(anomaly?.cues ?? []),
    ...(win?.cues ?? []),
  ];
  if (entry.sweep !== undefined) {
    // R3405000: a signature's recipe draws its own play's or hook's events in the sweep, out of the fog.
    const own = planSignatureSweep(entry, view, env);
    cues.push(...own.cues);
    const kept = (event: GameEvent): boolean => !(motif !== null && replaced(event)) && !own.replaces.has(event);
    cues.push(...sweepCues(motif === null && own.replaces.size === 0 ? entry : { ...entry, events: entry.events.filter(kept) }, view, env));
    return cues;
  }
  // R3389000: a signature's recipe draws beside a whole pile's one wave (Second Wind's deck blown away).
  if (entry.zone !== undefined) return [...zoneCues(entry, view, env), ...planSignatureZone(entry, view, env)];
  if (entry.cast !== undefined) {
    // R3338000: a cast a Terminus card's signature holds (The Big Crunch's first) flares once the hold is over.
    const wait = entry.signature === undefined ? 0 : (entry.setPiece?.holdMs ?? 0);
    cues.push(...shiftCues(castCues({ ...entry, durationMs: entry.durationMs - wait }, view, env), wait));
  }
  // R2789000: a combat keyword's beat decorates its entry, and draws a hit's row in its place where it says so.
  const beats = planBeats(entry, view, env);
  cues.push(...beats.cues);
  // R2784000: each set's mechanics as a Signature in the motif language (systemMoments.ts), over the
  // entry minus what a card motif, a set piece or a beat already draws, holding nothing.
  // R3395001: a card's own beat (cardFx.ts) that says `moment: "replace"` draws its event in place of the
  // event's system moment too (Tylannt's dial for the quest's); every other beat draws beside the moment.
  const signatures = new Map(entry.events.map((event) => [event, planCardFx(event, { entry, view, env, D: entry.durationMs })] as const));
  const ownMoments = [...signatures].flatMap(([event, result]) => (result?.moment === "replace" ? [event] : []));
  const systemSkip = new Set<GameEvent>([
    ...ownMoments,
    ...(motif?.replaces ?? []),
    ...(setPiece?.replaces ?? []),
    ...(terminus?.replaces ?? []),
    ...(starship?.replaces ?? []),
    ...(battleship?.replaces ?? []),
    ...(anomaly?.replaces ?? []),
    ...(win?.replaces ?? []),
    ...beats.replaces,
  ]);
  const system = planSystemMoment(entry, view, env, systemSkip);
  cues.push(...system.cues);
  const systemReplaced = (event: GameEvent): boolean =>
    replaced(event) || beats.replaces.has(event) || system.replaces.has(event);
  for (const event of entry.events) {
    const signature = signatures.get(event) ?? null;
    if (signature !== null) {
      cues.push(...signature.cues);
      if (signature.row === "replace") continue;
    }
    if (systemReplaced(event)) continue;
    const recipe = animationRow(event.type)?.fx?.recipe;
    if (recipe === undefined) continue;
    const tgt = targetFor(event, view);
    if (tgt === null) continue;
    cues.push(...RECIPES[recipe](event, { entry, view, env, D: entry.durationMs, tgt }));
  }
  // R3338000: the turn a Terminus card owed opening, and The Big Crunch's point over its play.
  cues.push(...planTerminusFollow(entry, view, env));
  // R10184000: a Spell's exit from the hand, outside the row and the card's own recipe, which may replace it.
  cues.push(...spellExitCues(entry, view, env));
  // R3346000: a heavy or massive play shakes the board by the mana it cost.
  cues.push(...playWeightCues(entry, env));
  // R2722001: a Legendary's or a Mythic's entrance, and a Mythic's takeover of the board (takeover.ts).
  cues.push(...entranceCues(entry, env, entry.durationMs));
  return entry.wave === undefined ? cues : oneShake(cues);
}

/** R3346000: the shake under a play of this tier, before the intensity scales it: only a heavy or massive play shakes. */
export function playTrauma(tier: PlayTier): number {
  if (tier === "massive") return FX_PLAY_MASSIVE_TRAUMA;
  return tier === "heavy" ? FX_PLAY_HEAVY_TRAUMA : 0;
}

/**
 * R3346000 (#3346): the board answers a heavy play with a brief shake and a massive one with a hard one, by
 * the mana it cost. Only a play the viewer can read as a Unit, Spell or Field Spell shakes it: a hidden
 * card, a Trap's set and a card cast as it is drawn do not (R203, R502), and `costPaid` is public.
 */
function playWeightCues(entry: AnimationEntry, env: FxPlanEnv): FxCue[] {
  const cues: FxCue[] = [];
  for (const event of entry.events) {
    if (event.type !== "cardPlayed" || event.formerId !== undefined || event.defId === HIDDEN_ID) continue;
    const type = env.card(event.defId)?.type;
    if (type === undefined || type === "Trap" || type === "Field Trap") continue;
    if (env.memory.castOnDraw(event)) continue;
    // R10183000: the shake waits for the charge, landing with the Unit's weight.
    pushShake(cues, env.intensity, playTrauma(playTier(event.costPaid)), entry.charge?.ms ?? 0);
  }
  return cues;
}

/** The game-over sequence for a view with a result. */
export function planResult(view: PlayerView, env: Pick<FxPlanEnv, "intensity">): FxCue[] {
  const i = env.intensity;
  // R8352001: a submitted puzzle has no winner; its goal, not the board, says how it went.
  if (!(i > 0) || view.result === null || view.result.reason === "puzzle-submitted") return [];
  const you = anchor(testid.hero("you"));
  const opponent = anchor(testid.hero("opponent"));
  // R1843004: as the game ended for this seat, so the other player's `fled` plays as a draw.
  const outcome = seatOutcome(view.result.winner, view.result.reason, view.viewer);

  if (outcome === "draw") {
    return [
      resultCue("draw", FX_TEXT.draw),
      burst(i, "dust", you, "area", 0, "resultDust"),
      burst(i, "dust", opponent, "area", 0, "resultDust"),
    ];
  }

  const cues: FxCue[] = [];
  if (outcome === "win") {
    const rayCue: FxRaysCue = { kind: "rays", tone: "victory", at: viewportCenter(), delayMs: 0, durationMs: FX_RESULT_MS };
    cues.push(
      resultCue("victory", FX_TEXT.victory),
      rayCue,
      burst(i, "confetti", viewportCenter(), "area", 0, "resultConfetti"),
      { kind: "crack", at: opponent, delayMs: 0, durationMs: RESULT_TUNING.crackMs },
      burst(i, "shard", opponent, "ring", RESULT_TUNING.impactDelayMs, "resultShard"),
      burst(i, "smoke", opponent, "area", RESULT_TUNING.smokeDelayMs, "resultSmoke"),
    );
  } else {
    cues.push(
      resultCue("defeat", FX_TEXT.defeat),
      { kind: "crack", at: you, delayMs: 0, durationMs: RESULT_TUNING.crackMs },
      burst(i, "shard", you, "ring", RESULT_TUNING.impactDelayMs, "resultShard"),
      burst(i, "smoke", you, "area", RESULT_TUNING.smokeDelayMs, "resultSmoke"),
      burst(i, "ember", you, "area", RESULT_TUNING.smokeDelayMs, "resultEmber"),
    );
  }
  pushShake(cues, i, FX_RESULT_TRAUMA, RESULT_TUNING.impactDelayMs);
  return cues;
}

/**
 * R9269003: what a solved puzzle plays on its Submit, which names no winner (`planResult`): a volley from the viewer's hero at
 * the enemy's, then that hero shattering under the word. It is the page's to ask for, once the judge says solved.
 */
export function planExecution(env: Pick<FxPlanEnv, "intensity">): FxCue[] {
  const i = env.intensity;
  if (!(i > 0)) return [];
  const you = anchor(testid.hero("you"));
  const opponent = anchor(testid.hero("opponent"));
  const cues: FxCue[] = [];
  for (const hit of EXECUTION_TUNING.hits) {
    const lands = hit.atMs + EXECUTION_TUNING.flightMs;
    cues.push(
      { ...projectile(i, hit.preset, you, opponent, EXECUTION_TUNING.flightMs), delayMs: hit.atMs },
      { kind: "ring", preset: hit.preset, at: opponent, delayMs: lands, durationMs: EXECUTION_TUNING.ringMs },
    );
    pushShake(cues, i, hit.trauma, lands);
  }
  const finish: FxCue[] = [
    resultCue("victory", FX_TEXT.solved),
    { kind: "rays", tone: "victory", at: opponent, delayMs: 0, durationMs: FX_RESULT_MS },
    { kind: "crack", at: opponent, delayMs: 0, durationMs: RESULT_TUNING.crackMs },
    burst(i, "shard", opponent, "ring", 0, "resultShard"),
    burst(i, "fire", opponent, "area", 0, "resultEmber"),
    burst(i, "shard", opponent, "ring", RESULT_TUNING.impactDelayMs, "resultShard"),
    burst(i, "smoke", opponent, "area", RESULT_TUNING.smokeDelayMs, "resultSmoke"),
    burst(i, "confetti", viewportCenter(), "area", RESULT_TUNING.smokeDelayMs, "resultConfetti"),
  ];
  pushShake(finish, i, FX_RESULT_TRAUMA, 0);
  return [...cues, ...delayCues(finish, FX_EXECUTION_LEAD_MS)];
}

/**
 * The killing blow, replayed ahead of the game-over sequence: Game.tsx drains the runner the moment a
 * finished view arrives, so the lethal entry never draws. Replays the last drained entry whose `damage`
 * or `healthLost` lands on a losing hero, capped at FX_LETHAL_LEAD_MAX_MS (`leadMs`, the beat the result
 * waits for). The caller remembers the drained events in `env.memory` first, so a spell's caster is known.
 * Entries planned for another seat (a hot-seat hand-over) never replay: their `hero-you` is the other hero.
 */
export function planLethal(
  entries: readonly AnimationEntry[],
  view: PlayerView,
  env: FxPlanEnv,
): { cues: FxCue[]; leadMs: number } {
  const none = { cues: [], leadMs: 0 };
  if (!(env.intensity > 0) || view.result === null) return none;
  const winner = view.result.winner;
  const losers: readonly Side[] = winner === "draw" ? SIDES : [winner === view.viewer ? "opponent" : "you"];
  const heroes = new Set(losers.map((side) => testid.hero(side)));
  for (let k = entries.length - 1; k >= 0; k -= 1) {
    const entry = entries[k];
    if (entry === undefined || entry.view.viewer !== view.viewer) continue;
    const lethal = entry.events.some((event) => {
      if (event.type !== "damage" && event.type !== "healthLost") return false;
      const tgt = targetFor(event, entry.view);
      return tgt !== null && heroes.has(tgt);
    });
    if (!lethal) continue;
    // R318: a lethal fatigue hit replays with the entry before it (the empty library), sharing the lead, so
    // the killing blow is not a hit from nowhere; the board's "Fatigue N" never mounts under a finished view.
    const before = entries[k - 1];
    const fatigue =
      before !== undefined &&
      before.view.viewer === view.viewer &&
      before.events.some((event) => event.type === "fatigue" && heroes.has(testid.hero(sideOf(before.view, event.player))));
    if (fatigue) {
      const leadMs = Math.min(before.durationMs + entry.durationMs, FX_LETHAL_LEAD_MAX_MS);
      const emptyMs = Math.round((leadMs * before.durationMs) / (before.durationMs + entry.durationMs));
      const hitMs = leadMs - emptyMs;
      return {
        cues: [
          ...planFx({ ...before, durationMs: emptyMs }, before.view, env),
          ...delayCues(planFx({ ...entry, durationMs: hitMs }, entry.view, env), emptyMs),
        ],
        leadMs,
      };
    }
    const leadMs = Math.min(entry.durationMs, FX_LETHAL_LEAD_MAX_MS);
    return { cues: planFx({ ...entry, durationMs: leadMs }, entry.view, env), leadMs };
  }
  return none;
}

export function delayCues(cues: readonly FxCue[], ms: number): FxCue[] {
  return ms > 0 ? cues.map((cue) => ({ ...cue, delayMs: cue.delayMs + ms })) : [...cues];
}

function resultCue(outcome: FxOutcome, text: string): FxCue {
  return { kind: "result", outcome, text, delayMs: 0, durationMs: FX_RESULT_MS };
}

/** The "Your turn" banner on a hot-seat hand-over. */
export function planHandover(view: PlayerView, env: Pick<FxPlanEnv, "intensity">): FxCue[] {
  if (!(env.intensity > 0)) return [];
  if (view.active !== view.viewer || view.phase === "mulligan" || view.result !== null) return [];
  const rayCue: FxRaysCue = {
    kind: "rays",
    tone: "victory",
    at: viewportCenter(),
    delayMs: 0,
    durationMs: FX_HANDOVER_BANNER_MS,
  };
  return [
    { kind: "banner", text: FX_TEXT.yourTurn, tone: "you", delayMs: 0, durationMs: FX_HANDOVER_BANNER_MS },
    rayCue,
  ];
}
