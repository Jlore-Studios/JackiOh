// Shared audio types (https://github.com/Jlore-Studios/JackiOh/blob/85d009a5d0428b477008b26f3477a0ed647e2488/docs/polish/2-sound.md, Surface). Every audio module and test reads these, so
// they are a cross-slice boundary: do not rename or reshape them.

import type { VoiceEmoteId } from "@jackioh/shared";

import type { AnomalyCode } from "../cards/anomalies.ts";
import type { PlayTier, PlayType } from "../game/damageFeel.ts";

import type { CARD_HOOKS } from "./constants.ts";

export type SfxId =
  | "draw" | "play" | "summon" | "attack" | "impact" | "shieldShatter" | "heal" | "buff" | "debuff"
  | "death" | "burn" | "trapSet" | "trapSting" | "spell" | "mana" | "turnStart" | "victory"
  | "defeat" | "uiClick" | "uiHover" | "whoosh" | "radiant" | "lock" | "poof" | "sand" | "endTurn" | "notify" | "drain"
  | "cancel" | "entrance" | "fatigue" | "refuse"
  // R506: card moments, Call to Chaos's roll (R436), a mark (R437), the turn clock (R439).
  | "manaCrack" | "bloodDrain" | "goldBurst" | "castOnDraw" | "chaosRoll" | "brand" | "heartbeat" | "clockTick"
  // R644: the five emoji emotes (issue §4), synthesized on the effects channel.
  | "emoteSob" | "emoteYawn" | "emoteLaugh" | "emoteAngry" | "emoteWahWah"
  // #259, R669: the play sting of a card below Legendary.
  | "sting"
  // MN05: Armor's clank and ring (R1363), and the niche moments (R1364–R1366).
  | "armorClank" | "armorRing" | "overkill" | "crumble" | "unlock" | "steal" | "give" | "counterspell" | "bleat" | "fuse"
  | "degrade" | "upgrade"
  // MN03, #545, R1345: the fourteen new emoji emotes, synthesized like the five.
  | "emoteWave" | "emoteClap" | "emoteThumbsUp" | "emoteFacepalm" | "emoteShrug" | "emoteThinking" | "emoteHeart"
  | "emoteFire" | "emoteSkull" | "emoteSweat" | "emoteCool" | "emoteGasp" | "emoteSalute" | "emoteParty"
  // #1954: the field's taps on every playmat but sand's (game/SandSurface.tsx TAP_SFX).
  | "tapWood" | "tapFelt" | "tapStone" | "tapNeon" | "tapParchment" | "tapAstral"
  // #3347: cards that move like cards (game/drag/cues.ts, game/Game.tsx's opening, audio/director.ts's riffle).
  | "pickUp" | "dragOver" | "drop" | "returnToHand" | "deal" | "riffle"
  // R3336000: the Drone Battleship's horn, dome flare, bay door, reactor pulse and deck shear.
  | "horn" | "domeFlare" | "bayDoor" | "reactorPulse" | "deckShear"
  // R3338000: the organ each Terminus set piece's bed opens with (R1883000's Terminus family).
  | "organ"
  // R3337003: a Stinkyscape Anomaly laid, one sting per board (`SfxParams.anomaly`).
  | "anomaly"
  // R3346000: a play's impact by the mana it cost, and a firing trap's snap.
  | "playImpact" | "trapSnap"
  // R3342000: the tile aura touch bell.
  | "auraTouch"
  // R3334000–R3334003: the Starship's moments: a module docking, the launch's ignition and roar, a
  // broadside's weapons by kind, an unarmed ship's ram and its wreck.
  | "starshipDock" | "starshipIgnite" | "starshipRoar" | "starshipBeam" | "starshipRepeater" | "starshipCannon"
  | "starshipFlak" | "starshipLauncher" | "starshipRam" | "starshipWreck"
  // R3400001: Meditative+'s and Training Grounds' signature Legendaries and Mythics, one each (signatureCues.ts).
  | "inkSummit" | "plowHeave" | "cursorTear" | "seanceChant" | "slateRap" | "diceGong" | "timberLash" | "pencilArpeggio"
  // R3402001: ten Core Legendaries' and Mythics' signatures, one each (signatureCues.ts).
  | "silasScratch" | "crucibleChoir" | "hatchWeld" | "pocketZip" | "stadiumCheer" | "jackpotReels" | "pawnWaltz"
  | "wishWind" | "heroicFanfare" | "forgeAnvil"
  // R3407001: Stinkyscape's signature cards, one each (signatureCues.ts).
  | "ballotBeep" | "lullabySigh" | "compactTut" | "glitchDrop" | "harpGliss" | "markerThunder" | "stampTrill" | "tillRattle"
  | "gavelSlam" | "dockingChime" | "keyboardPing" | "synthSnap" | "blobDrum" | "warpSparkle" | "tearChoir" | "cackleThunder"
  | "kazooRatchet" | "thrusterSniff" | "marbleGong" | "sanctumBell" | "cashWhistle" | "whisperClink" | "crystalRise"
  // R3405001: Meditative's signature Legendaries and Mythics, one each (signatureCues.ts).
  | "bowlBreath" | "peakFlute" | "ticketHorn" | "forgeQuench" | "brushGuzheng" | "wellGush" | "minePick" | "jadeZither"
  | "windChime" | "marketGong" | "chalkHush" | "porcelainRoar" | "bronzeGulp" | "modemGuqin" | "serverChoir" | "dialupStutter"
  | "holoBow" | "synthPops" | "skullMutter" | "keyJangle" | "caneCrack" | "caneThunder" | "rootCreak" | "chalkGasp"
  | "frostPages" | "coinCheer" | "totemDrums" | "templeDie" | "golemStomp" | "klaxonSlam" | "cellSlam" | "hangarRev"
  // R3395000: Stinkyscape 001 to 090's signature Legendaries and Mythics, one each (signatureCues.ts).
  | "vaultHiss" | "safeChirp" | "stoneChime" | "magiChord" | "lectureRumble" | "pressStamp" | "corvetteRoar" | "popGasp"
  | "geigerHum" | "wireRatchet" | "beamWhine" | "rattleSteam" | "breechBoom" | "flakWind" | "crunchJackpot" | "choirHulls"
  | "hornEcho" | "jetSnap" | "whiteRing" | "hullDrills" | "klaxonSputter" | "moltenSnarl" | "shutterPurr" | "venomDrip"
  // R5569000: a sealed Legendary or Mythic pack back's low rising hum under the pointer.
  | "packHum"
  // R5573000: a held pack card's rising riser grain, its pitch following the hold's progress.
  | "packCharge"
  // R5571000: a new card's stamp slam.
  | "packStamp"
  // #5190: the spell verbs' recipes (card-audio.json5's verb table).
  | "elementWindUp" | "elementBolt" | "elementTail" | "windUp" | "sparkleTail" | "hush" | "shatter" | "morph" | "revealGlint";

/**
 * A card's sound family, from its public tags and type (cues.ts `timbreFor`): the summon thud gains
 * the family's accent and the spell shimmer its chimes. Absent: the plain recipe, which is all a card
 * the viewer cannot name ever gets (R203).
 */
export type SfxTimbre =
  | "human" | "felinor" | "ky" | "cn" | "fruit" | "chaos" | "quickdraw" | "token" | "field"
  | "book" | "pancake" | "ai";

/** #5190: a damage's element, as its card's tags and art show it (elementWindUp, elementBolt, elementTail). */
export type SfxElement = "fire" | "frost" | "lightning" | "arcane" | "shadow" | "poison" | "holy" | "physical";

export type SfxParams = {
  /**
   * damage / heal / health-loss amount, or the mana gained; recipes clamp to [1, IMPACT_AMOUNT_CAP].
   * clockTick: how far into the last ten seconds (1 at ten left, 10 at one left). chaosRoll: how
   * many effects the roll names, one ding each, clamped to [0, CHAOS_REVEAL_MAX] (default 1).
   * reactorPulse: how close the Battleship's Meltdown layer is to its blast, 1 (a tick) to 10 (the blast).
   * organ (R3338000): which Terminus set piece's root, 1 to 9, clamped (default 1). starshipDock (R3334000):
   * the ship's pieces once the module has docked, its hum a step higher for each, clamped (default 1).
   */
  amount?: number;
  /** true when the event is the viewer's own (turnStart, mana): a brighter variant. */
  mine?: boolean;
  /** summon and spell: the card's family (see SfxTimbre). */
  timbre?: SfxTimbre;
  /** elementWindUp, elementBolt, elementTail: the damage's element. Absent: physical. */
  element?: SfxElement;
  /** entrance: a Mythic's prismatic sting rather than a Legendary's brass. */
  mythic?: boolean;
  /** notify: a notice awaiting the viewer's answer (a draw offer): a doorbell, not two blips, in the same durationMs. */
  urgent?: boolean;
  /** brand: the mark lifting from its card, a soft release, rather than the brand landing (R437). */
  release?: boolean;
  /** sting: the played card's rarity below Legendary (R669). Absent: Common. */
  tier?: StingTier;
  /**
   * R669: where on the board the sound comes from, -1 (the leftmost lane) to 1 (the rightmost).
   * Absent: centered. The engine pans; no recipe reads it.
   */
  pan?: number;
  /** #185: a landing Unit's size tier; the summon thud is weighed by it rather than by `amount`. */
  slamTier?: "tiny" | "small" | "medium" | "large" | "huge" | "massive";
  /** Match-feel impact and sand variations. The caller supplies a sample from 0 through 1. */
  variation?: number;
  /** The public damage tier that selected this impact recipe. */
  impactTier?: "tiny" | "normal" | "moderate" | "big" | "giga";
  /** A field tap's rolling four-way texture (sand's grain, every playmat's voice) and the amount built up by sustained tapping. */
  sandVariant?: number;
  sandBuild?: number;
  /**
   * R3337003: anomaly: the code of the Anomaly laid (`boardReplaced.anomaly`), which picks its sting.
   * Absent, or a code this build does not know: the plain whoosh.
   */
  anomaly?: AnomalyCode;
  /** auraTouch: the aura's hue, 0-360. */
  hue?: number;
  /** A cue turned down to QUIET_SFX_GAIN: the arena's corner props answer this softly while the animation queue drains (R3348001). The engine scales; no recipe reads it. */
  quiet?: boolean;
  /** playImpact (R3346000): how heavy the play was, by the mana it cost (game/damageFeel.ts `playTier`). Absent: light. */
  playTier?: PlayTier;
  /** playImpact (R3346000): the played card's colour, a Unit's body, a Spell's charge or a Field Spell's ground. Absent: unit. */
  playType?: PlayType;
  /** A cue's own trim, 0..1 (R3346000: the other seat's play impact and snap). The engine scales; no recipe reads it. */
  gain?: number;
};

/** R669: the play sting's sizes, by the card's rarity (Common, Rare, Epic). */
export type StingTier = "common" | "rare" | "epic";

/** A card's sound family in `card-audio.json5`, from its catalog type: which hooks it may carry. */
export type CardKind = "unit" | "spell" | "trap";
/** R655: when a card's sounds play (constants.ts CARD_HOOKS, the one list of them). */
export type CardHook = keyof typeof CARD_HOOKS;
export type VoiceLineKind = CardHook;
/**
 * What `playVoice` accepts: a card's line, or R644's portrait emote line (`emote-<portrait>-<id>` files).
 * A numbered line is one of a pool's: a trigger's n-th (R1088, `trigger1` its first), any other hook's
 * second and later (R5188000, `play2`; its first keeps the bare hook's name and key).
 */
export type PlayableLineKind = VoiceLineKind | VoiceEmoteId | `${CardHook}${number}`;
/** "<defId>-<line>", e.g. "core-004-play", "core-051-1-cast", "emote-gary-thanks". Parse from the END: defIds contain "-". */
export type VoiceKey = `${string}-${PlayableLineKind}`;

type PersonaCommon = {
  /** For the speechSynthesis fallback: SpeechSynthesisUtterance pitch (0–2) and rate (0.1–10). */
  web: { pitch: number; rate: number };
  /** Output trim applied at runtime to this persona's files, 0–2. Default 1. */
  gain?: number;
};

/** A persona rendered by macOS `say` (gen-voice.mjs's default backend). */
export type SayPersona = PersonaCommon & {
  backend?: "say";
  /** A `say -v` voice name, verbatim, e.g. "Reed (English (US))". */
  say: string;
  /** `[[rate]]` words per minute, 90–360. */
  rate: number;
  /** `[[pbas]]` pitch base, 0–127. */
  pbas: number;
  /** `[[pmod]]` pitch modulation, 0–127. */
  pmod: number;
};

/** R501: a persona rendered by Windows SAPI and shaped by ffmpeg (gen-voice.mjs's second backend). */
export type SapiPersona = PersonaCommon & {
  backend: "sapi";
  /** An installed SAPI voice name, e.g. "Microsoft Zira Desktop". */
  voice: string;
  /** SSML prosody rate in percent, -50 to 100. */
  rate: number;
  /** ffmpeg pitch shift in semitones, -12 to 12, tempo kept. */
  semitones: number;
  /** An ffmpeg audio filter chain that colors the voice ("" for none). */
  filter: string;
};

/**
 * A persona rendered by Kokoro-82M and shaped by ffmpeg (gen-voice.mjs's third backend, the one every
 * shipped line uses): a blend of two or more of Kokoro's English voice packs, never one alone.
 */
export type KokoroPersona = PersonaCommon & {
  backend: "kokoro";
  /** Voice pack → whole weight, at least KOKORO_MIN_PACKS packs, the weights summing to KOKORO_BLEND_TOTAL. */
  blend: Record<string, number>;
  /** The phonemizer its lines are read with: American or British English. */
  accent: "us" | "uk";
  /** Kokoro's speed, a multiplier of its own pace, 0.5–2. */
  speed: number;
  /** ffmpeg pitch shift in semitones, -12 to 12, tempo kept. */
  semitones: number;
  /** An ffmpeg audio filter chain that colors the voice ("" for none). */
  filter: string;
};

export type Persona = SayPersona | SapiPersona | KokoroPersona;

/**
 * R655: a sound effect in the effects bank: one of the procedural recipes, shifted by `pitch` (a
 * frequency ratio, 1 as the recipe is written), trimmed by `gain` and given the recipe's own params.
 */
export type CardEffect = { sfx: SfxId; pitch: number; gain: number; params?: SfxParams };

/**
 * R655: a hook's effect: one name from the effects bank, or (R5188000) a list of them played in order,
 * each EFFECT_SEQUENCE_GAP_MS after the one before ends.
 */
export type HookEffect = string | string[];

/**
 * R655: one hook's sounds, as the file writes them: a voice line, an effect, or both (never neither).
 * R5188000: any hook may give a pool of lines (`lines`) in place of its one `text`, as a trigger does (R1088).
 */
export type HookAssignment =
  | { voice: string; text: string; effect?: HookEffect }
  | { voice: string; lines: string[]; effect?: HookEffect }
  | { effect: HookEffect; voice?: undefined; text?: undefined };

/** A card's hooks, with the kind its catalog type gives it (the file never states it). */
export type CardAudioEntry = { kind: CardKind } & { [H in CardHook]?: HookAssignment };

type Overrides = { rate?: number; pbas?: number; pmod?: number };

/** R644: one portrait's five issue-§3 lines. Keyed by portrait id in `CardAudioTable.emotes`. */
export type EmoteLineEntry = {
  persona: string;
  greetings: string;
  wellPlayed: string;
  oops: string;
  thanks: string;
  threaten: string;
} & Overrides;

/** `card-audio.json5`, its words joined in from `voice-text.json` (#2498), as `voiceData.ts` parses it (R655). */
export type CardAudioTable = {
  /** The voices bank: what each voice's lines are rendered and spoken with. */
  voices: Record<string, Persona>;
  /** The effects bank, by the name a hook gives. */
  effects: Record<string, CardEffect>;
  /** Keyed by catalog id: exactly the ids of crates/cards/catalog.json, tokens included. */
  cards: Record<string, CardAudioEntry>;
  /** Keyed by portrait id (shared `PORTRAIT_IDS`): the six portraits' emote lines. */
  emotes: Record<string, EmoteLineEntry>;
};

export type VoiceManifest = {
  version: 1;
  /** Informative: "m4af aac@22050 mono 32000". */
  format: string;
  /**
   * Keyed by VoiceKey. `hash` = voiceHash(...) below; `bytes` = the file's size on disk; `ms` = its
   * length, from its MP4 header (gen-voice.mjs writes it for every file it renders or keeps).
   */
  files: Record<string, { hash: string; bytes: number; ms?: number }>;
};

/** How much a line matters when another is already speaking (constants.ts VOICE_PRIORITY). */
export type VoicePriority = number;

export type SoundCue =
  | { kind: "sfx"; id: SfxId; params?: SfxParams; delayMs: number }
  | { kind: "voice"; defId: string; line: PlayableLineKind; delayMs: number; priority: VoicePriority }
  /** R655: a card's effect for a hook, at the moment the hook's line would speak. */
  | { kind: "effect"; defId: string; hook: CardHook; delayMs: number; priority: VoicePriority };

export type AudioState = "unsupported" | "locked" | "running" | "suspended" | "closed";

/**
 * "dropped": it never started (a more important line took its place, or sound or voice lines were
 * turned off first). "suspended": accepted while the context was not running, so nothing was scheduled
 * (a suspended context would otherwise release every queued sound at once on resume).
 */
export type VoiceOutcome = "pending" | "file" | "speech" | "late" | "failed" | "dropped" | "suspended";
export type PlayedCue =
  | {
      kind: "sfx";
      id: SfxId;
      params?: SfxParams;
      delayMs: number;
      atMs: number;
      suspended?: true;
    }
  | {
      kind: "voice";
      defId: string;
      line: PlayableLineKind;
      delayMs: number;
      atMs: number;
      outcome: VoiceOutcome;
      priority: VoicePriority;
    }
  | {
      kind: "effect";
      defId: string;
      hook: CardHook;
      /** The effects bank's name for what played. */
      effect: string;
      delayMs: number;
      atMs: number;
      suspended?: true;
    };

/** A music station: the overall flavour of the in-game music (SPEC §10.11 "Music", R631). */
export type MusicStation = "tavern" | "edm" | "lofi" | "epic";

export type AudioSettings = {
  master: number; // 0..1
  sfx: number; // 0..1
  /** The crowd's reactions to big hits and heavy landings, 0..1. */
  crowd: number;
  voice: number; // 0..1
  muted: boolean;
  voiceOn: boolean;
  /** #51's music (R631): the music bus, 0..1. */
  music: number;
  /** The station a match starts on. A card may switch it for the rest of that match. */
  station: MusicStation;
  /** Off: the station's in-game track loops, and nothing in the game changes the music. */
  dynamicMusic: boolean;
  /** The music dips under voice lines and the important effects (MUSIC_DUCK_SFX). */
  duckMusic: boolean;
  /**
   * The music keeps playing while the page is hidden or unfocused; off (the default), it fades out.
   * Settings saved before this key read the old `pauseMusicOnBlur` inverted (`parseAudioSettings`).
   */
  playMusicInBackground: boolean;
};

/** One rendered track (scripts/gen-music.mjs writes these into music-manifest.json). */
export type MusicTrack = {
  hash: string;
  bytes: number;
  bpm: number;
  beatsPerBar: number;
  /** false: a sting that plays once. */
  loop: boolean;
  /** Seconds of intro before the loop's music begins (a result's or a Mythic's sting); a sting's whole length. */
  intro: number;
  duration: number;
  /** Where the loop starts and ends in the file, in seconds; null for a sting. */
  loopStart: number | null;
  loopEnd: number | null;
  /** A sting's last bar line, where the track it leads into starts; null for a loop. */
  handoff: number | null;
};

export type MusicManifest = {
  version: 1;
  /** Informative: "aac-lc 44100 stereo 80k". */
  format: string;
  /** Keyed by track id, e.g. "menu", "tavern-1", "tavern-danger", "intro-core-097". */
  files: Record<string, MusicTrack>;
};

/**
 * What a card does to the music when it is cast (music-cards.json, keyed by catalog id): a station it
 * switches its caster to, and (R1350) the intro it opens its play with, a non-looping track of its own.
 * No card plays a theme (R822000).
 */
export type MusicCardEntry = { station?: MusicStation; intro?: string };

/**
 * #4682: caller-scoped carve-out for the clock alarm. Only clockAlarm.ts `stepClockAlarm` passes
 * `{ alarm: true }`, so a hidden tab still sounds the viewer's own turn/prompt/mulligan beats;
 * every other caller (director beds included) leaves it absent and stays silent while hidden.
 */
export type PlaySfxOptions = { alarm?: boolean };

/**
 * R5633000: one board's voice/effects handle. A scope records which voice lines (speaking, waiting
 * or delayed) and which effect cues it started; `close()` fades the speaking line, drops the rest
 * as `dropped`, and ramps its booked cues to silence. `state()` delegates so `stepClockAlarm`
 * needs no signature change.
 */
export type AudioScope = SoundSink & {
  state(): AudioState;
  close(): void;
  /** R655 through this board's scope (R5633000): its effect and line cut when the board leaves. */
  playPickup(defId: string): boolean;
};

/** What the director and the UI need from an engine. */
export type SoundSink = {
  /** true when accepted (and logged); false when refused. Never throws. */
  playSfx(id: SfxId, params?: SfxParams, delayMs?: number, options?: PlaySfxOptions): boolean;
  /** `priority` defaults to VOICE_PRIORITY.play. `defId` may be an `emote-<portrait>` id (R644). */
  playVoice(defId: string, line: PlayableLineKind, delayMs?: number, priority?: VoicePriority): boolean;
  /** R655: the card's effect for `hook`, on the effects bus. false when it has none or it is refused. */
  playEffect(defId: string, hook: CardHook, delayMs?: number): boolean;
};

export type AudioEngine = SoundSink & {
  /**
   * R655: the viewer picked up their own Unit to attack: its `attack` hook, effect then line, at once.
   * Refused within PICKUP_MIN_GAP_MS of the last one accepted; else it cuts off the last pick-up.
   */
  playPickup(defId: string): boolean;
  state(): AudioState;
  /** Call synchronously inside a user gesture. Idempotent. */
  unlock(): void;
  /** Held while busy (the newest call only) and skipped while muted or with voice lines off. */
  preloadVoices(keys: readonly VoiceKey[]): void;
  /**
   * true while the board animates (useGameAudio). Background voice work (the prefetch and preloads)
   * waits until it is false again; a line asked to play never does (B58).
   */
  setBusy(busy: boolean): void;
  /** Accepted cues, oldest first, at most LOG_LIMIT. */
  log(): readonly PlayedCue[];
  clearLog(): void;
  /** How many AudioContexts this engine has constructed (grows when a closed one is rebuilt). */
  contextsCreated(): number;
  /**
   * true while a voice line holds the one voice channel (loading its file included). Practice holds
   * the AI's next step on it through the page's `data-speaking` mark (SPEC §9.9, `useVoiceSpeaking`).
   */
  speaking(): boolean;
  /** Called after every change of `speaking()`, never for a non-change. Returns the unsubscribe. */
  subscribeSpeaking(listener: () => void): () => void;
  /**
   * R5633000: one board's voice/effects handle. Lines and cues sent through it stop when the board
   * leaves (`close()`); lines and cues sent straight to the engine are untouched (menu clicks,
   * the Collection's voice preview, the settings' voice test).
   */
  scope(): AudioScope;
  /** R631: the context and the music bus the music plays into, once the first unlock made them; else null. */
  musicOutput(): { context: AudioContext; input: AudioNode } | null;
  /** R3332002: the context and the effects bus a card's sting plays into, once the first unlock made them; else null, and null too while the page is hidden. */
  sfxOutput(): { context: AudioContext; input: AudioNode } | null;
  /** Called when the context is made and each time a resume settles. Returns the unsubscribe. */
  subscribeState(listener: () => void): () => void;
  dispose(): void;
};
