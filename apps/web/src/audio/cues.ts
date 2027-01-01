// The sound table (SPEC §10.11): one row per `GameEventType` naming its headline sound or why the event
// is silent; a total map, so a new event type does not compile until it has a row here. No rule lives
// here (CLAUDE.md rule 7): a row reads the event and the viewer's `PlayerView` alone, so it says no more
// than the screen (R203). R204 fixes which moments speak, each at its VOICE_PRIORITY: a death or a firing
// trap takes the channel from a play or cast line; a summoned unit speaks into silence.
//
// A readable card colors its sounds by its family, the card art's theme (§5.1, cards/art/themes.ts), and
// R202's rarity entrance rings beside the light rays. R655 makes card moments hooks in `card-audio.json5`
// (the `attack` hook is the board's, `usePickupSound`). R5188000 adds the recurring hooks: a turn hook's,
// a Whenever's and an Activate's on `hookResolving`, `hurt` and `hit` on `damage`, their lines held to the
// director's `lineGate`. MN05: Armor and the niche moments, R1363 to R1366.
// R2722002: a hidden card makes its rarity's entrance as it reveals, at the first firing the seat reads,
// never as it is set (`revealSting`, game/entrance.ts). R3332002: a Legendary's or Mythic's own intro is
// its sting (`entranceSting`), so the shared entrance sting rings only for one with no intro. R3336000:
// the Drone Battleship's layers and drones add their own sounds after the row's (`battleshipCues`, unpanned).
// R3400001, R3405001: so do Meditative+'s, Training Grounds' and Meditative's signature cards (`signatureCues`, unpanned).
// R3402001: so do Core's ten Legendaries and Mythics, a Trap's at its firing.
// R3334002, R3334003: a launched Starship's attack and a Starship's death leave their row's sound to the
// Starship's own (starshipSounds.ts), but only when the director has sent it (`starshipSounded`): one
// voiced with no entry started (Reduce Motion) swings and dies with the row's sound.

import type {
  CardType,
  GameEvent,
  GameEventType,
  PlayerId,
  PlayerView,
  PrintedRarity,
  Rarity,
  Tag,
  UnitView,
} from "@jackioh/shared";

import { isAnomalyCode } from "../cards/anomalies.ts";
import { themeFor } from "../cards/art/themes.ts";
import { seatOutcome } from "../game/outcome.ts";
import { armorTookHalf, damageTier, playTier, UNIT_SLAM, type PlayTier, type PlayType } from "../game/damageFeel.ts";
import { defIdOfInstance } from "../game/contract.ts";
import { slamStatsOf, slamTier } from "../game/unitSlam.ts";
import {
  BLEAT_DELAY_MS,
  BLOOD_BEAN_DEF_ID,
  CARD_EFFECT_DELAY_MS,
  CHAOS_REVEAL_MAX,
  DEATH_VOICE_DELAY_MS,
  GOLD_BURST_DELAY_MS,
  HIDDEN_DEF_ID,
  HINDER_DEF_ID,
  LANE_PAN_MAX,
  NEXT_REFRESH_MODIFIER_ID,
  OVERKILL_DELAY_MS,
  OVERKILL_MIN_EXCESS,
  PLAY_IMPACT_DELAY_MS,
  PLAY_IMPACT_OPPONENT_GAIN,
  RECURRING_HOOKS,
  SHEEP_DEF_IDS,
  STING_DELAY_MS,
  VOICE_DELAY_MS,
  VOICE_PRIORITY,
} from "./constants.ts";
import { soundTablesNow } from "./soundTablesLoader.ts";
import type {
  CardAudioTable,
  CardHook,
  PlayableLineKind,
  SfxId,
  SfxParams,
  SfxTimbre,
  SoundCue,
  StingTier,
  VoicePriority,
} from "./types.ts";
import { entryFor, hookFor, pickLine } from "./voiceData.ts";
import { battleshipCues } from "./battleshipCues.ts";
import { signatureCues } from "./signatureCues.ts";

/** The public catalog facts a cue may color itself with (§5.1): never looked up for "hidden". */
export type CueCard = {
  type: CardType;
  tags: readonly Tag[];
  rarity?: Rarity;
  printedRarity?: PrintedRarity;
  /** The base face's rules text: a landing Unit's printed Tribute (#185, unitSlam.ts). */
  text?: string;
};

/** R506: a play in progress, `cardPlayed` to `cardResolved`; a sentinel `defId` matches no card moment. */
export type PlayFrame = { defId: string; instanceId: string; player: PlayerId; castOnDraw: boolean };

export type CueContext = {
  /** The view the batch was planned against (pre-batch): `viewer` and seat orientation come from here. */
  view: PlayerView;
  /** The card sound table (R655): every card's hooks, with the voices and effects they name. */
  lines: CardAudioTable;
  /** Current mana this player had before this event, as the director tracks it. */
  manaBefore: (player: PlayerId) => number;
  /** True when this instance's own `cardPlayed` has sounded, so its `summoned` has spoken already. */
  wasPlayed?: (instanceId: string) => boolean;
  /** R669: the newest view the director has, for where a unit that has just arrived stands. Absent: none. */
  newestView?: () => PlayerView | null;
  /** The unit as the newest view shows it (its size and Radiance), or null. Absent: unknown. */
  unitNow?: (instanceId: string) => UnitView | null;
  /** The public catalog, by a defId the viewer can read. Absent (or undefined): the plain sounds. */
  card?: (defId: string) => CueCard | undefined;
  /** R506: the innermost play this event happens inside, or null. Absent: every row's plain sound. */
  playing?: () => PlayFrame | null;
  /** R506: true when this `cardPlayed` is the card a readable `drawn` has just drawn, cast as drawn. */
  castOnDraw?: (instanceId: string) => boolean;
  /**
   * R1088: the client's own cosmetic rng (0 through 1) for picking one trigger line: the match's own
   * randomness is never spent on a sound.
   */
  random?: () => number;
  /**
   * R3334002, R3334003: true when the director has sent the Starship's own sound for this very event (a
   * broadside's or a ram's `attackDeclared`, a wreck's `destroyed`; starshipSounds.ts), in place of its
   * row's. Absent: never, so every row keeps its sound.
   */
  starshipSounded?: (event: GameEvent) => boolean;
  /**
   * R5188000: whether a recurring hook's line (RECURRING_HOOKS) speaks this time: the first time the
   * card's hook fires in a game, then at most once a turn per card by TRIGGER_LINE_CHANCE. `card` is the
   * card's instance id where the event names one. Its effect plays either way. Absent: every time.
   */
  lineGate?: (card: string, hook: CardHook) => boolean;
  /**
   * R5188000: false when this `damage`'s target is gone from the field once its action ends, so it
   * plays no `hurt`. Absent: it survives.
   */
  survives?: (event: GameEvent) => boolean;
  /**
   * R5188000: the defId this seat's own events last named an instance by this turn (its `cardPlayed`,
   * `summoned`, `trapFired` or `hookResolving`), for a `hit` by a card no view holds any more. Never the
   * sentinel. Absent: none.
   */
  named?: (instanceId: string) => string | undefined;
  /** #9967: what a mode adds as this readable Unit's attack starts. Absent: nothing (R655). */
  attackLine?: (event: GameEvent, attacker: string) => readonly SoundCue[];
};

export type CueRow<K extends GameEventType> = {
  /** The row's headline SFX, or null for an explicit silence. */
  sfx: SfxId | null;
  /** Required and non-empty exactly when sfx is null. */
  silentBecause?: string;
  cues: (event: Extract<GameEvent, { type: K }>, ctx: CueContext) => readonly SoundCue[];
};

/**
 * The newer tags' families (R506): until `themeFor` (cards/art/themes.ts) names their theme, `timbreFor`
 * reads the tag itself, after every tag the art already knows and before Token and the type.
 */
const NEW_TAG_TIMBRES: readonly (readonly [Tag, SfxTimbre])[] = [
  ["Book", "book"],
  ["Pancake", "pancake"],
  ["AI", "ai"],
];

/** A card's sound family: the card art's theme, where the recipes know it; a plain Unit, Spell or Trap has none. */
export function timbreFor(card: CueCard): SfxTimbre | undefined {
  // Widened on purpose: the art's theme ids may grow the new families' ids before or after this.
  const theme: string = themeFor(card.tags, card.type);
  switch (theme) {
    case "human":
    case "felinor":
    case "ky":
    case "cn":
    case "fruit":
    case "chaos":
    case "quickdraw":
    case "book":
    case "pancake":
    case "ai":
      return theme;
    default:
      break;
  }
  for (const [tag, timbre] of NEW_TAG_TIMBRES) if (card.tags.includes(tag)) return timbre;
  if (theme === "token") return "token";
  if (theme === "field-spell") return "field";
  return undefined;
}

/** The catalog facts for a card the viewer can name, else undefined (R203). */
function readable(ctx: CueContext, defId: string): CueCard | undefined {
  return defId === HIDDEN_DEF_ID ? undefined : ctx.card?.(defId);
}

/** A spell's shimmer lands just after the card whoosh, under its cast line (the cast beat). */
const SPELL_SHIMMER_DELAY_MS = 60;
/** A Radiant unit's golden glint lands on top of its summon thud. */
const RADIANT_GLINT_DELAY_MS = 90;

const NONE: readonly SoundCue[] = [];

function sfx(id: SfxId, params?: SfxParams, delayMs = 0): SoundCue {
  return params === undefined ? { kind: "sfx", id, delayMs } : { kind: "sfx", id, params, delayMs };
}

function voice(defId: string, line: PlayableLineKind, delayMs: number, priority: VoicePriority): SoundCue {
  return { kind: "voice", defId, line, delayMs, priority };
}

/**
 * R655: a readable card's sounds for one hook: its effect at `delayMs` and its line then, or
 * CARD_EFFECT_DELAY_MS later when the effect leads it, so the sound reads as the act and the line as the
 * reaction. R5188000: a pool's line is picked by the cosmetic rng, and a recurring hook's line speaks
 * only when `ctx.lineGate` lets `card` (its instance, else `defId`) speak.
 */
export function hookCues(
  ctx: CueContext,
  defId: string,
  hook: CardHook,
  delayMs: number,
  priority: VoicePriority,
  card?: string,
): readonly SoundCue[] {
  const assignment = hookFor(ctx.lines, defId, hook);
  if (assignment === null) return NONE;
  const cues: SoundCue[] = [];
  if (assignment.effect !== undefined) cues.push({ kind: "effect", defId, hook, delayMs, priority });
  if (assignment.voice === undefined) return cues;
  if (RECURRING_HOOKS.has(hook) && ctx.lineGate?.(card ?? defId, hook) === false) return cues;
  const line = pickLine(ctx.lines, defId, hook, ctx.random ?? Math.random);
  if (line !== null) {
    cues.push(voice(defId, line, assignment.effect === undefined ? delayMs : delayMs + CARD_EFFECT_DELAY_MS, priority));
  }
  return cues;
}

/** R2783000's marked hooks (`hookResolving.hook`). */
type HookKind = Extract<GameEvent, { type: "hookResolving" }>["hook"];

/**
 * R5188000: the card hook each marked hook plays. A Cry and a Death have none: `play`, `cast` and
 * `death` already sound at R204's moments (`cardPlayed`, `trapFired`, `destroyed`). R5189001: each hook
 * R5189000 marks plays the card hook of its own name.
 */
const MARKED_HOOKS: Readonly<Record<HookKind, CardHook | null>> = {
  cry: null,
  death: null,
  startOfTurn: "startOfTurn",
  endOfTurn: "endOfTurn",
  whenever: "whenever",
  activate: "activate",
  onPlayHook: "onPlayHook",
  whenAttacks: "whenAttacks",
  afterAttack: "afterAttack",
  afterAttacked: "afterAttacked",
  allyAttacked: "allyAttacked",
  allyAttack: "allyAttack",
  startOfGame: "startOfGame",
  entersHand: "entersHand",
  delayed: "delayed",
};

/**
 * R5188000: the defId of an instance this seat can read: where the view it was planned against or the
 * newest view shows it, else as its own events last named it (`ctx.named`). Never the sentinel's
 * stand-in for a card it cannot read (R203).
 */
function readableDefOf(ctx: CueContext, instanceId: string): string | undefined {
  const newest = ctx.newestView?.() ?? null;
  const defId =
    defIdOfInstance(ctx.view, instanceId) ??
    (newest === null ? undefined : defIdOfInstance(newest, instanceId)) ??
    ctx.named?.(instanceId);
  return defId === HIDDEN_DEF_ID ? undefined : defId;
}

/**
 * A unit arriving: a thud sized by the unit with its family's accent, a Legendary or Mythic sting (one
 * with no intro of its own, R3332002), a golden glint when Radiant, and, when no play of it has sounded
 * (a token, a Recruit, a Reborn, a copy), its play line at the lowest priority. Only a unit colors its thud: the backrow holds face-down Traps,
 * whose arrival must sound alike (R203).
 */
function summonCues(event: Extract<GameEvent, { type: "summoned" }>, ctx: CueContext): readonly SoundCue[] {
  const unit = ctx.unitNow?.(event.instanceId) ?? null;
  const card = event.row === "units" ? readable(ctx, event.defId) : undefined;
  const timbre = card === undefined ? undefined : timbreFor(card);
  const params: SfxParams = {};
  if (unit !== null) params.amount = unit.attack + unit.health;
  if (timbre !== undefined) params.timbre = timbre;
  const cues: SoundCue[] = [...slamSound(unit, card, params)];
  // B2.5: a token's printed rarity is the one it enters with; its `rarity` stays "Token".
  if (card !== undefined) cues.push(...entranceSting(event.defId, card.printedRarity ?? card.rarity, 0));
  if (unit?.radiant === true) cues.push(sfx("radiant", undefined, RADIANT_GLINT_DELAY_MS));
  const played = ctx.wasPlayed?.(event.instanceId) ?? false;
  // R1088: a summon its source card caused speaks one of the source's trigger lines instead of its own.
  if (!played && event.sourceId !== undefined && event.sourceId !== null) {
    const sourceDef = defIdOfInstance(ctx.view, event.sourceId);
    const trigger = sourceDef === undefined ? null : hookFor(ctx.lines, sourceDef, "trigger");
    if (sourceDef !== undefined && trigger !== null && "lines" in trigger) {
      const n = trigger.lines.length;
      const rng = ctx.random ?? Math.random;
      const i = Math.min(n - 1, Math.floor(rng() * n));
      cues.push(voice(sourceDef, `trigger${i + 1}`, VOICE_DELAY_MS, VOICE_PRIORITY.play));
      return cues;
    }
  }
  if (!played && entryFor(ctx.lines, event.defId)?.kind === "unit") {
    cues.push(...hookCues(ctx, event.defId, "play", VOICE_DELAY_MS, VOICE_PRIORITY.summon));
  }
  return cues;
}

/**
 * #185: a Unit the viewer can read lands with its tier's weight, a Huge or MASSIVE one with an impact
 * under it. A Unit behind the sentinel, or one already gone from the newest view, keeps the plain thud
 * sized by its stats (R203).
 */
function slamSound(unit: UnitView | null, card: CueCard | undefined, base: SfxParams): readonly SoundCue[] {
  if (unit === null || card === undefined) return [sfx("summon", Object.keys(base).length === 0 ? undefined : base)];
  const tier = slamTier(slamStatsOf(unit, card.text));
  const variation = Math.random();
  const cues: SoundCue[] = [sfx("summon", { ...base, slamTier: tier, variation })];
  const impact = UNIT_SLAM[tier].impact;
  if (impact !== "none") cues.push(sfx("impact", { impactTier: impact, variation }));
  return cues;
}

/** R506: the readable play this event happens inside is `defId`'s (never true for the sentinel). */
function inPlayOf(ctx: CueContext, defId: string): boolean {
  return defId !== HIDDEN_DEF_ID && ctx.playing?.()?.defId === defId;
}

/**
 * R669 (#259): the sting of a readable card as it is played, by its rarity, or none: a Trap's play is its
 * set (R203) and a card cast as it is drawn has its own sting. A Legendary or Mythic Unit's is its entrance
 * (`summonCues`); a Legendary or Mythic Spell's is `entranceSting`'s.
 */
function playSting(event: Extract<GameEvent, { type: "cardPlayed" }>, ctx: CueContext): readonly SoundCue[] {
  const card = readable(ctx, event.defId);
  if (card === undefined || card.type === "Trap" || card.type === "Field Trap") return NONE;
  if (ctx.castOnDraw?.(event.instanceId) === true) return NONE;
  const rarity = card.printedRarity ?? card.rarity;
  const tier = STING_TIERS[rarity ?? "Token"];
  if (tier !== undefined) return [sfx("sting", tier === "common" ? undefined : { tier }, STING_DELAY_MS)];
  if (card.type === "Unit") return NONE;
  return entranceSting(event.defId, rarity, STING_DELAY_MS);
}

/**
 * R3346000: a play's impact under its whoosh, sized by the mana it cost and coloured by the card's type.
 * The other seat's play is heard a step quieter (PLAY_IMPACT_OPPONENT_GAIN).
 */
export function playImpactCue(tier: PlayTier, type: PlayType, mine: boolean): Extract<SoundCue, { kind: "sfx" }> {
  const params: SfxParams = { playTier: tier, playType: type };
  if (!mine) params.gain = PLAY_IMPACT_OPPONENT_GAIN;
  return { kind: "sfx", id: "playImpact", params, delayMs: PLAY_IMPACT_DELAY_MS };
}

/**
 * R3346000 (#3346): the cost impact of a readable Unit, Spell or Field Spell as it is played, or none. A
 * hidden card is the sentinel, which names no type (R203); a Trap's play is its set click, and a card cast
 * as it is drawn has its own sting. `costPaid` is public on the wire.
 */
function playImpact(event: Extract<GameEvent, { type: "cardPlayed" }>, ctx: CueContext): readonly SoundCue[] {
  const card = readable(ctx, event.defId);
  if (card === undefined || card.type === "Trap" || card.type === "Field Trap") return NONE;
  if (ctx.castOnDraw?.(event.instanceId) === true) return NONE;
  const type: PlayType = card.type === "Field Spell" ? "field" : card.type === "Unit" ? "unit" : "spell";
  return [playImpactCue(playTier(event.costPaid), type, event.player === ctx.view.viewer)];
}

/**
 * R3332002: a readable Legendary's or Mythic's shared entrance sting, or none. A card with an intro of
 * its own (music-cards.json) takes none: its intro is its sting, played whole or cut to its opening by
 * the music director (musicDirector.ts), so the shared one would double it. Only a Legendary or Mythic
 * with no intro keeps the shared brass, or a Mythic's prismatic, sting.
 */
function entranceSting(defId: string, rarity: Rarity | PrintedRarity | undefined, delayMs: number): readonly SoundCue[] {
  if (rarity !== "Legendary" && rarity !== "Mythic") return NONE;
  if (soundTablesNow()?.musicCards?.[defId]?.intro !== undefined) return NONE;
  return [sfx("entrance", rarity === "Mythic" ? { mythic: true } : undefined, delayMs)];
}

/**
 * R2722002: a hidden card's sting as it reveals, on a seat that can read the card: a Legendary's or a
 * Mythic's the entrance its normal play gets (R3332002: none when its own intro is its sting), and a
 * Cloaked card of a lower rarity (one that is no Trap) its rarity's play sting. A lower-rarity Trap
 * keeps the trap sting every Trap shares (R203).
 */
function revealSting(defId: string, ctx: CueContext): readonly SoundCue[] {
  const card = readable(ctx, defId);
  if (card === undefined) return NONE;
  const rarity = card.printedRarity ?? card.rarity;
  if (rarity === "Legendary" || rarity === "Mythic") return entranceSting(defId, rarity, STING_DELAY_MS);
  if (card.type === "Trap" || card.type === "Field Trap") return NONE;
  const tier = STING_TIERS[rarity ?? "Token"];
  return tier === undefined ? NONE : [sfx("sting", tier === "common" ? undefined : { tier }, STING_DELAY_MS)];
}

/** R669: the rarities a play sting sizes itself by; Legendary and Mythic enter instead, a Token has none. */
const STING_TIERS: Readonly<Partial<Record<Rarity | PrintedRarity, StingTier>>> = {
  Common: "common",
  Rare: "rare",
  Epic: "epic",
};

/**
 * R506: a card cast as it is drawn arrives with the cast-on-draw sting in place of the play whoosh;
 * never a Trap, whose set sounds like every Trap's (R203).
 */
function arrival(event: Extract<GameEvent, { type: "cardPlayed" }>, ctx: CueContext): SoundCue {
  if (event.defId === HIDDEN_DEF_ID || ctx.castOnDraw?.(event.instanceId) !== true) return sfx("play");
  const type = readable(ctx, event.defId)?.type;
  return type === "Trap" || type === "Field Trap" ? sfx("play") : sfx("castOnDraw");
}

/** R436: the slot machine's spin and a ding for each effect the roll names (both seats read them). */
export function chaosRollCues(event: Extract<GameEvent, { type: "chaosRolled" }>): readonly SoundCue[] {
  return [sfx("chaosRoll", { amount: Math.min(CHAOS_REVEAL_MAX, event.effects.length) })];
}

/** R437: the same whatever the mark, its color or the card (maybe the sentinel): no more than the event. */
export function markCues(event: Extract<GameEvent, { type: "marked" }>): readonly SoundCue[] {
  return [event.added ? sfx("brand") : sfx("brand", { release: true })];
}

function silent(because: string): { sfx: null; silentBecause: string; cues: () => readonly SoundCue[] } {
  return { sfx: null, silentBecause: because, cues: () => NONE };
}

/** B5 E7: the difference from the health the view showed, as a heal or a drain; no change is a notice. */
function healthSetCues(event: Extract<GameEvent, { type: "healthSet" }>, ctx: CueContext): readonly SoundCue[] {
  const side = event.player === ctx.view.viewer ? ctx.view.you : ctx.view.opponent;
  const change = event.health - side.hero.health;
  if (change > 0) return [sfx("heal", { amount: change })];
  if (change < 0) return [sfx("drain", { amount: -change })];
  return [sfx("notify")];
}

/** Each impact gets an independent ±5% pitch sample, including repeated hits on the same target. */
function impactVariation(_event: Extract<GameEvent, { type: "damage" }>): number {
  return Math.random();
}

/**
 * R1364: the health a hit's target had before it, as the planned-against view shows it (a hero's or a
 * unit's on the field: public on both seats), else null.
 */
export function healthBefore(view: PlayerView, targetId: string): number | null {
  for (const side of [view.you, view.opponent]) {
    if (targetId === `hero-${side.player}`) return side.hero.health;
    const unit = side.units.find((u) => u !== null && u.instanceId === targetId);
    if (unit !== undefined && unit !== null) return unit.health;
  }
  return null;
}

/**
 * R1364: overkill, a hit that does far more than the health left: what it does beyond that health is
 * at least OVERKILL_MIN_EXCESS and at least the health itself.
 */
export function isOverkill(amount: number, health: number | null): boolean {
  if (health === null || health <= 0) return false;
  const beyond = amount - health;
  return beyond >= Math.max(OVERKILL_MIN_EXCESS, health);
}

/**
 * The hit's impact, with R1363's clank when Armor took half or more and R1364's crunch when it overkills.
 * R5188000: then the Unit hit plays its `hurt` while it outlives the action (`ctx.survives`), and a
 * readable card that dealt it its `hit`.
 */
function damageCues(event: Extract<GameEvent, { type: "damage" }>, ctx: CueContext): readonly SoundCue[] {
  if (event.amount <= 0) return NONE;
  const cues: SoundCue[] = [
    sfx("impact", { amount: event.amount, impactTier: damageTier(event.amount), variation: impactVariation(event) }),
  ];
  if (armorTookHalf(event.absorbed, event.amount)) cues.push(sfx("armorClank"));
  if (isOverkill(event.amount, healthBefore(ctx.view, event.targetId))) cues.push(sfx("overkill", undefined, OVERKILL_DELAY_MS));
  const hurt = ctx.unitNow?.(event.targetId)?.defId ?? defIdOfInstance(ctx.view, event.targetId);
  if (hurt !== undefined && ctx.survives?.(event) !== false) {
    cues.push(...hookCues(ctx, hurt, "hurt", 0, VOICE_PRIORITY.recurring, event.targetId));
  }
  const source = event.sourceId === null ? undefined : readableDefOf(ctx, event.sourceId);
  if (source !== undefined && event.sourceId !== null) {
    cues.push(...hookCues(ctx, source, "hit", 0, VOICE_PRIORITY.recurring, event.sourceId));
  }
  return cues;
}

/**
 * R1366: a card taken is a steal and one handed over a give (R1423); a board move (a swap, a rotation,
 * a rollback) is the plain whoosh. The field says which way the move went, never which card moved (R203).
 */
function controlCues(event: Extract<GameEvent, { type: "controlChanged" }>): readonly SoundCue[] {
  if (event.how === "steal") return [sfx("steal")];
  if (event.how === "give") return [sfx("give")];
  return [sfx("whoosh")];
}

/** R1365: a transform puffs; into a Sheep the viewer can read, the Sheep bleats as it comes out (R203). */
function transformCues(event: Extract<GameEvent, { type: "transformed" }>): readonly SoundCue[] {
  if (event.toDefId === HIDDEN_DEF_ID || !SHEEP_DEF_IDS.includes(event.toDefId)) return [sfx("poof")];
  return [sfx("poof"), sfx("bleat", undefined, BLEAT_DELAY_MS)];
}

export const SOUND_CUES: { readonly [K in GameEventType]: CueRow<K> } = {
  // R204: a unit's play line and a spell's cast line ride its `cardPlayed`, casts included. R203:
  // the viewer's own trap set makes the set sound and says nothing; a hidden card is a plain whoosh.
  cardPlayed: {
    sfx: "play",
    cues: (event, ctx) => {
      const kind = entryFor(ctx.lines, event.defId)?.kind;
      // ME-ALTPLAY (R1040, R203): your own set Unit took a fresh id, so it sets like a Trap.
      if (kind === "trap" || event.formerId !== undefined) return [sfx("trapSet")];
      const arrive = arrival(event, ctx);
      if (kind === "unit") {
        return [
          arrive,
          ...playImpact(event, ctx),
          ...playSting(event, ctx),
          ...hookCues(ctx, event.defId, "play", VOICE_DELAY_MS, VOICE_PRIORITY.play),
        ];
      }
      if (kind === "spell") {
        const card = readable(ctx, event.defId);
        const timbre = card === undefined ? undefined : timbreFor(card);
        return [
          arrive,
          ...playImpact(event, ctx),
          ...playSting(event, ctx),
          sfx("spell", timbre === undefined ? undefined : { timbre }, SPELL_SHIMMER_DELAY_MS),
          ...hookCues(ctx, event.defId, "cast", VOICE_DELAY_MS, VOICE_PRIORITY.play),
        ];
      }
      return [arrive];
    },
  },
  cardResolved: silent("the effects a card resolves into carry their own events"),
  // R204: a unit an effect puts onto the field without playing it speaks its play line here.
  summoned: { sfx: "summon", cues: summonCues },
  damage: { sfx: "impact", cues: damageCues },
  healthLost: {
    sfx: "drain",
    cues: (event) => (event.amount > 0 ? [sfx("drain", { amount: event.amount })] : NONE),
  },
  healed: {
    sfx: "heal",
    cues: (event) => (event.amount > 0 ? [sfx("heal", { amount: event.amount })] : NONE),
  },
  divineShieldLost: { sfx: "shieldShatter", cues: () => [sfx("shieldShatter")] },
  // R204: a death line on `destroyed` (R89 carries the defId), tokens included; never on a bounce,
  // an exile or a transform. R3334003: a Starship's wreck groans as its hull breaks (starshipSounds.ts),
  // in its death sting's place once the director has sent the groan; its line and effect stay.
  destroyed: {
    sfx: "death",
    cues: (event, ctx) => {
      const sting = ctx.starshipSounded?.(event) === true ? NONE : [sfx("death")];
      return entryFor(ctx.lines, event.defId)?.kind === "unit"
        ? [...sting, ...hookCues(ctx, event.defId, "death", DEATH_VOICE_DELAY_MS, VOICE_PRIORITY.react)]
        : sting;
    },
  },
  enteredGraveyard: silent("the destroy, discard or resolve that sent it there already sounded"),
  exiled: { sfx: "poof", cues: () => [sfx("poof")] },
  bounced: { sfx: "whoosh", cues: () => [sfx("whoosh")] },
  // R319: the three overflows (§2.4) each have their own sound, none varying with the card (R203) and
  // none a moment that speaks (R204); the hit after a `fatigue` sounds its own impact.
  burned: { sfx: "burn", cues: () => [sfx("burn")] },
  fatigue: { sfx: "fatigue", cues: () => [sfx("fatigue")] },
  libraryOverflow: { sfx: "refuse", cues: () => [sfx("refuse")] },
  discarded: { sfx: "draw", cues: () => [sfx("draw")] },
  drawn: { sfx: "draw", cues: () => [sfx("draw")] },
  addedToHand: { sfx: "draw", cues: () => [sfx("draw")] },
  shuffledIn: { sfx: "whoosh", cues: () => [sfx("whoosh")] },
  buffed: {
    sfx: "buff",
    cues: (event) => (event.attack + event.health >= 0 ? [sfx("buff")] : [sfx("debuff")]),
  },
  // #1598: a keyword the unit loses (R46) sounds as `buffed`'s negative case does.
  keywordGranted: { sfx: "buff", cues: (event) => (event.lost === true ? [sfx("debuff")] : [sfx("buff")]) },
  counterChanged: { sfx: "uiClick", cues: () => [sfx("uiClick")] },
  costChanged: silent("the gem ticks visually, and a cost recomputed on every read (#100) would chatter"),
  // R506: #21 Hinder's rider landing on the victim's next refresh cracks the crystal it takes; every
  // other change notifies as it appears.
  modifierChanged: {
    sfx: "notify",
    cues: (event, ctx) => {
      if (event.modifierId === NEXT_REFRESH_MODIFIER_ID && inPlayOf(ctx, HINDER_DEF_ID)) return [sfx("manaCrack")];
      return event.added ? [sfx("notify")] : NONE;
    },
  },
  // R506: a card #27 turns Radiant is paid for in blood, then bursts gold; the other seat hears the same
  // off the public cast alone (R203).
  radiantSet: {
    sfx: "radiant",
    cues: (_event, ctx) =>
      inPlayOf(ctx, BLOOD_BEAN_DEF_ID)
        ? [sfx("bloodDrain"), sfx("goldBurst", undefined, GOLD_BURST_DELAY_MS)]
        : [sfx("radiant")],
  },
  // MD-D6: De-Radiant takes the glow away with a soft cancel.
  deradianted: { sfx: "cancel", cues: () => [sfx("cancel")] },
  transformed: { sfx: "poof", cues: transformCues },
  fused: { sfx: "fuse", cues: () => [sfx("fuse")] },
  positionSwitched: { sfx: "whoosh", cues: () => [sfx("whoosh")] },
  controlChanged: { sfx: "whoosh", cues: controlCues },
  rotated: { sfx: "whoosh", cues: () => [sfx("whoosh")] },
  swapped: { sfx: "whoosh", cues: () => [sfx("whoosh")] },
  locked: { sfx: "lock", cues: () => [sfx("lock")] },
  // R203 + R2734000: each seat whose view names the trap hears its cast line; the sentinel gets the
  // sting alone. R17's play-reactive traps fire on the very play they answer, so the line cuts in on
  // that play's line.
  // R2657001: a face-up Field Trap firing again reveals nothing, so it gives an activation's shimmer,
  // with no sting and no line (it spoke when it revealed). R2722002: a first firing the seat can read
  // is the hidden card's reveal, and makes its entrance (`revealSting`); the sentinel makes none.
  trapFired: {
    sfx: "trapSting",
    cues: (event, ctx) =>
      event.again === true
        ? [sfx("spell")]
        : [
            sfx("trapSnap", event.controller === ctx.view.viewer ? undefined : { gain: PLAY_IMPACT_OPPONENT_GAIN }),
            sfx("trapSting"),
            ...revealSting(event.defId, ctx),
            ...hookCues(ctx, event.defId, "cast", VOICE_DELAY_MS, VOICE_PRIORITY.react),
          ],
  },
  // R3334002: a launched Starship's broadside sounds its weapons, or its ram (starshipSounds.ts), in the
  // swing's place once the director has sent them.
  attackDeclared: {
    sfx: "attack",
    cues: (event, ctx) => {
      const sounds = ctx.starshipSounded?.(event) === true ? NONE : [sfx("attack")];
      const attacker = ctx.attackLine === undefined ? undefined : readableDefOf(ctx, event.attackerId);
      return attacker === undefined ? sounds : [...sounds, ...(ctx.attackLine?.(event, attacker) ?? NONE)];
    },
  },
  attackCancelled: { sfx: "cancel", cues: () => [sfx("cancel")] },
  manaChanged: {
    sfx: "mana",
    cues: (event, ctx) => {
      const before = ctx.manaBefore(event.player);
      if (event.current <= before) return NONE;
      return [sfx("mana", { mine: event.player === ctx.view.viewer, amount: event.current - before })];
    },
  },
  manaSpent: silent("manaChanged sounds it"),
  turnStarted: {
    sfx: "turnStart",
    cues: (event, ctx) => [sfx("turnStart", { mine: event.player === ctx.view.viewer })],
  },
  turnEnded: silent("the end-turn click has its UI tick and the next turnStarted announces the change"),
  turnAutoEnded: { sfx: "notify", cues: () => [sfx("notify")] },
  promptOpened: {
    sfx: "notify",
    cues: (event, ctx) => (event.player === ctx.view.viewer ? [sfx("notify")] : NONE),
  },
  promptAnswered: silent("the answering click already ticked"),
  // §2.5, R36: the offer is a question for the other seat, so only that seat hears it, rung as the
  // urgent notify rather than a routine notice.
  drawOffered: {
    sfx: "notify",
    cues: (event, ctx) => (event.player !== ctx.view.viewer ? [sfx("notify", { urgent: true })] : NONE),
  },
  // The reply is the offerer's news: a decline falls away like a called-off attack; an accepted one is
  // silent, as the `gameOver` right behind it sounds the draw.
  drawAnswered: {
    sfx: "cancel",
    cues: (event, ctx) => (event.player === ctx.view.viewer || event.accept ? NONE : [sfx("cancel")]),
  },
  emoted: silent("the emote layer sounds it (R644)"),
  gameOver: {
    sfx: "victory",
    cues: (event, ctx) => {
      // R1843004: the other player's `fled` is this seat's draw, so it sounds as one.
      const outcome = seatOutcome(event.winner, event.reason, ctx.view.viewer);
      if (outcome === "draw") return [sfx("notify")];
      return outcome === "win" ? [sfx("victory")] : [sfx("defeat")];
    },
  },

  // docs/classic-sets.md B3, B5
  // B5 E1: the announce is the play's own moment; its `cardPlayed` sounds and speaks once it lands.
  cardAnnounced: silent("the play it announces sounds on its cardPlayed; a countered one sounds on countered"),
  // B5 E1, R1365: a Counter slams the play shut and it fizzles out.
  countered: { sfx: "counterspell", cues: () => [sfx("counterspell")] },
  // B5 E2, E16, R1366: the card is snatched across the table.
  stolen: { sfx: "steal", cues: () => [sfx("steal")] },
  // R1365: the latch springs open, where `locked` clanked shut.
  unlocked: { sfx: "unlock", cues: () => [sfx("unlock")] },
  // B3.2: an ability is a small cast; the effects it resolves into carry their own sounds.
  activated: {
    sfx: "spell",
    cues: (event, ctx) => {
      const card = readable(ctx, event.defId);
      const timbre = card === undefined ? undefined : timbreFor(card);
      return [sfx("spell", timbre === undefined ? undefined : { timbre })];
    },
  },
  // B3.1: a summon's thud sized by the Unit it now is, with no family accent: an Animated Trap must
  // arrive like every Trap (R203).
  animated: {
    sfx: "summon",
    cues: (event, ctx) => {
      const unit = ctx.unitNow?.(event.instanceId) ?? null;
      const card = readable(ctx, event.defId);
      return slamSound(unit, card, unit === null ? {} : { amount: unit.attack + unit.health });
    },
  },
  deanimated: { sfx: "whoosh", cues: () => [sfx("whoosh")] },
  // B3.3, R1365: a crumbling card cracks dry and falls apart: no death line, since nothing killed it.
  crumbled: { sfx: "crumble", cues: () => [sfx("crumble")] },
  // R1365, R440: a Nerf goes out of tune and a Buff tunes up, whatever the one change was.
  degraded: { sfx: "degrade", cues: () => [sfx("degrade")] },
  upgraded: { sfx: "upgrade", cues: () => [sfx("upgrade")] },
  numberChanged: { sfx: "uiClick", cues: () => [sfx("uiClick")] },
  redirected: { sfx: "whoosh", cues: () => [sfx("whoosh")] },
  healthSet: { sfx: "drain", cues: healthSetCues },
  questProgressed: { sfx: "uiClick", cues: () => [sfx("uiClick")] },
  questCompleted: { sfx: "radiant", cues: () => [sfx("radiant"), sfx("notify")] },
  rolledBack: { sfx: "whoosh", cues: () => [sfx("whoosh")] },
  chaosRolled: { sfx: "chaosRoll", cues: chaosRollCues },
  flickered: { sfx: "poof", cues: () => [sfx("poof")] },
  // B5 E3: the draw is called off, like an attack; R319 keeps the refusal sound the full library's own.
  drawLimited: { sfx: "cancel", cues: () => [sfx("cancel")] },
  turnCutShort: { sfx: "notify", cues: () => [sfx("notify", { urgent: true })] },
  // R3925000: the loop cap stopped a loop: the same urgent notice.
  loopCapped: { sfx: "notify", cues: () => [sfx("notify", { urgent: true })] },
  // R437: a mark brands its card as it lands (#50's pending steal) and lets go softly as it lifts.
  marked: { sfx: "brand", cues: markCues },
  // R676: a Glitch tears the match: the rollback's rush with a shattering glass over it.
  glitched: { sfx: "whoosh", cues: () => [sfx("whoosh"), sfx("shieldShatter")] },
  // R983: a Feng Shui judgement sings auspicious or stings inauspicious.
  fengShui: { sfx: "radiant", cues: (event) => [sfx(event.outcome === "positive" ? "radiant" : "sting")] },
  translated: silent("a translation changes only the language a card is shown in (R1301)"),

  // R800: a discard a discard guard stopped: nothing moved, so a soft cancel.
  discardPrevented: { sfx: "cancel", cues: () => [sfx("cancel")] },

  // docs/meditative-set.md M8, MN05
  // R1363: the Armor took the whole hit: a bright ring from the unit's lane (a hero's is centered).
  damageAbsorbed: { sfx: "armorRing", cues: () => [sfx("armorRing")] },
  // R5045000: a damage pool nullified part of a hit: the soft cancel of a thing stopped, from the hit's
  // lane. The ring stays Armor's own (R1363, R1365).
  damageNullified: { sfx: "cancel", cues: () => [sfx("cancel")] },
  // R3857000: a hero kept Armor: the sweep of a stat gained, as a Buff and a gained keyword play it,
  // centered (a hero's). The ring stays Armor's own for a hit it took whole (R1363, R1365).
  armorGained: { sfx: "buff", cues: () => [sfx("buff")] },
  // R5183000: a hit wore a hero's Armor down by 1.
  armorWorn: silent("the hit that wore it already sounded, its damage or the Armor's ring"),
  // R961: a Jade Counter rose; the badge ticks, the same click as every counter badge.
  jadeChanged: { sfx: "uiClick", cues: () => [sfx("uiClick")] },

  // Meditative MB05 (ME-SECRET, R860–R864)
  // A secret is kept like a trap is set; its reveal stings like a trap's; a judgement notifies.
  secretChosen: { sfx: "trapSet", cues: () => [sfx("trapSet")] },
  secretRevealed: { sfx: "trapSting", cues: () => [sfx("trapSting")] },
  predicted: { sfx: "notify", cues: () => [sfx("notify")] },
  // R831003: KY's Papaya's curve sweeps across the board.
  curveDrawn: { sfx: "whoosh", cues: () => [sfx("whoosh")] },
  // R3554005: the line runs to its tile.
  lineDrawn: { sfx: "whoosh", cues: () => [sfx("whoosh")] },
  // R1183002: the AI takes the rest of the turn.
  autopilotEngaged: { sfx: "notify", cues: () => [sfx("notify")] },
  // R1839002: a Dormant card awakens.
  awakened: { sfx: "radiant", cues: () => [sfx("radiant")] },
  // R3536005: a card evolves.
  evolved: { sfx: "radiant", cues: () => [sfx("radiant")] },
  // R1838001: a Trade sends a card into the deck with a shuffle-in's whoosh, naming no card (R203).
  traded: { sfx: "whoosh", cues: () => [sfx("whoosh")] },
  // R7760020: a Disenchant sounds as a discard does (it is none, R7760021).
  disenchanted: { sfx: "draw", cues: () => [sfx("draw")] },
  // R1840005: the Credits count ticks, as the Jade Counter's does.
  marketCreditsChanged: { sfx: "uiClick", cues: () => [sfx("uiClick")] },
  // R1853003: a card bought arrives as a card drawn does and a Resource sold clicks as a counter does;
  // neither names a card (R203).
  marketBought: { sfx: "draw", cues: () => [sfx("draw")] },
  marketSold: { sfx: "uiClick", cues: () => [sfx("uiClick")] },
  // R1852000: a dead piece's copy docks into its owner's Dormant Starship, which grows by it (the
  // `fused` before it plays the fuse itself).
  starshipFused: { sfx: "buff", cues: () => [sfx("buff")] },
  // R1852003: a Starship launches, with the entrance a big arrival makes.
  starshipLaunched: { sfx: "entrance", cues: () => [sfx("entrance")] },

  // Issue #1843: voted out and fled (R1843000–R1843002)
  // A vote drops like a counter's tick; the agreement that removes a player stings; the escape
  // whooshes away, and the `gameOver` behind both sounds the result.
  voteCast: { sfx: "uiClick", cues: () => [sfx("uiClick")] },
  votedOut: { sfx: "trapSting", cues: () => [sfx("trapSting")] },
  fled: { sfx: "whoosh", cues: () => [sfx("whoosh")] },

  // R1847001: a starscape travel sweeps one node on.
  starscapeTravelled: { sfx: "whoosh", cues: () => [sfx("whoosh")] },
  // R1850003: a permanent held beneath a card leaves the board as an exiled card does.
  held: { sfx: "poof", cues: () => [sfx("poof")] },

  // Issue #1855: Anomalies, the board swap (R1855000)
  // The old board whooshes away; the `exiled` and `summoned` behind it sound the cards going and coming.
  // R3337003: a Stinkyscape Anomaly's lay (R3337000's `anomaly`, public as the board is) sounds its own
  // sting instead; any other replacement, or a code this build does not know, keeps the whoosh.
  boardReplaced: {
    sfx: "whoosh",
    cues: (event) => (isAnomalyCode(event.anomaly) ? [sfx("anomaly", { anomaly: event.anomaly })] : [sfx("whoosh")]),
  },

  // ---- Issue #2652: coin flips and die rolls (R2652001) ----
  // The batch spins as the slot machine's reel does, before the outcome sounds its own result.
  rolled: { sfx: "chaosRoll", cues: () => [sfx("chaosRoll")] },

  // ---- Issue #2783: the event stream says why (R2783000) ----
  // R5188000: a turn hook's, a Whenever's or an Activate's card plays that hook's sounds as the hook
  // begins, and R5189001: so does each hook R5189000 marks (an attack's, an ally's, a play's, an
  // arrival's, a delayed effect's); the seat never sees the marker of a card it could not read
  // (R2783000), and a sentinel plays nothing (R203).
  hookResolving: {
    sfx: null,
    silentBecause:
      "a marker with no sound of its own: its card's hook of the same name sounds (R5188000, R5189001); a Cry and a Death at R204's moments",
    cues: (event, ctx) => {
      // Widened: a kind this build has never seen (issue #769) has no row, so it sounds nothing.
      const hook = (MARKED_HOOKS as Partial<Record<string, CardHook | null>>)[event.hook] ?? null;
      // Stryker disable next-line ConditionalExpression: a null hook reads the entry at "null", which no CardAudioTable entry has (soundTables.ts parseCard refuses a key that is not a hook), so hookCues answers NONE all the same
      return hook === null
        ? NONE
        : hookCues(ctx, event.defId, hook, 0, VOICE_PRIORITY.recurring, event.sourceId === "" ? event.defId : event.sourceId);
    },
  },
  // R5865403, R5865402: markers; the option's effects and the roll already sound.
  heroicOption: silent("R10019000's pop-up is silent: the option's own effects sound"),
  optionTaken: silent("a reveal: the option's own effects sound"),
  unlucky: silent("a marker: the roll that missed already sounded"),
  critRolled: silent("a marker: the hit sounds its crit"),
  outcomeRolled: silent("a marker for the game record: no client is sent one"),
  // R5865990: a moved pile whooshes.
  unitMoved: { sfx: "whoosh", cues: () => [sfx("whoosh")] },
  // §19: Jlore Jlards.
  bought: { sfx: "draw", cues: () => [sfx("draw")] },
  // R10743000: taken copies arrive like bought ones.
  pileTaken: { sfx: "draw", cues: () => [sfx("draw")] },
  valorChanged: { sfx: "uiClick", cues: () => [sfx("uiClick")] },
  prophetChanged: { sfx: "uiClick", cues: () => [sfx("uiClick")] },
  buysChanged: silent("a marker: the count in the view shows it"),
  gloryReached: { sfx: "radiant", cues: () => [sfx("radiant")] },
  pileLocked: { sfx: "uiClick", cues: () => [sfx("uiClick")] },
  libraryRecycled: { sfx: "whoosh", cues: () => [sfx("whoosh")] },
  handCleared: { sfx: "whoosh", cues: () => [sfx("whoosh")] },
  // R7769005: a marker; the count's own event already sounds.
  resourceGained: silent("a marker: the count's own event sounds"),
};

/** A row's `cues` widened to any event, so the lookup can take a type this build does not know. */
type AnyCueRow = { cues: (event: GameEvent, ctx: CueContext) => readonly SoundCue[] };

/**
 * The table's row for `type`, or `undefined` for a type this build has never seen, as a tab left open
 * on an older bundle can receive (issue #769). The widening cast lives here and nowhere else.
 */
export function soundRow(type: string): AnyCueRow | undefined {
  return (SOUND_CUES as unknown as Partial<Record<string, AnyCueRow>>)[type];
}

/** R669: the unit an event is about, for its pan; one about a hero, a hand or a player stays centered. */
function unitOf(event: GameEvent): string | null {
  switch (event.type) {
    case "summoned":
      return event.row === "units" ? event.instanceId : null;
    case "damage":
    case "damageAbsorbed":
    case "damageNullified":
    case "healed":
      return event.targetId;
    case "fused":
      return event.resultInstanceId;
    // R1852000, R1852003: the Starship docked into or launched.
    case "starshipFused":
    case "starshipLaunched":
      return event.instanceId;
    case "attackDeclared":
      return event.attackerId;
    case "divineShieldLost":
    case "destroyed":
    case "buffed":
    case "keywordGranted":
    case "radiantSet":
    case "transformed":
    case "animated":
    case "crumbled":
    case "degraded":
    case "upgraded":
    case "controlChanged":
      return event.instanceId;
    default:
      return null;
  }
}

/**
 * R669: the pan of lane `index` (0-based) of `lanes`, the outer ones LANE_PAN_MAX either way. Both rows
 * run in the same lane order on both seats' screens, so the opponent's lane 1 sits above the viewer's.
 */
export function lanePan(index: number, lanes: number): number {
  if (lanes <= 1) return 0;
  const half = (lanes - 1) / 2;
  return ((index - half) / half) * LANE_PAN_MAX;
}

/** R669: where the unit stands in the view, as a pan, or null when it is on no units row. */
function panOf(view: PlayerView, instanceId: string): number | null {
  for (const side of [view.you, view.opponent]) {
    const index = side.units.findIndex((u) => u !== null && u.instanceId === instanceId);
    if (index >= 0) return lanePan(index, side.units.length);
  }
  return null;
}

/** R669: every effect about a unit on the field, panned to its lane; a centered one is left as it was. */
function panned(event: GameEvent, ctx: CueContext, cues: readonly SoundCue[]): readonly SoundCue[] {
  const id = unitOf(event);
  if (id === null || id === HIDDEN_DEF_ID) return cues;
  // The view the event was planned against holds a unit that leaves (a death); an arrival is only
  // in the newest one, which `unitNow` reads.
  let pan = panOf(ctx.view, id);
  if (pan === null) {
    const newest = ctx.newestView?.() ?? null;
    if (newest !== null) pan = panOf(newest, id);
  }
  if (pan === null || pan === 0) return cues;
  const at = pan;
  return cues.map((cue) => (cue.kind === "sfx" ? { ...cue, params: { ...cue.params, pan: at } } : cue));
}

/** The cues for one event, panned (R669); an unknown type sounds nothing (issue #769). */
export function cuesFor(event: GameEvent, ctx: CueContext): readonly SoundCue[] {
  const row = soundRow(event.type);
  if (row === undefined) return NONE;
  return [...panned(event, ctx, row.cues(event, ctx)), ...battleshipCues(event, ctx), ...signatureCues(event)];
}
