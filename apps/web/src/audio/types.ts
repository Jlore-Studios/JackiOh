// Shared audio types (docs/polish/2-sound.md, Surface): a cross-slice boundary, do not rename or reshape.

import type { SetName, VoiceEmoteId } from "@jackioh/shared";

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
  // R10041003: the collected emotes, synthesized like the rest.
  | "emotePopcorn" | "emoteCoffee" | "emoteDice" | "emoteMindBlown" | "emoteClover" | "emoteMelting"
  | "emoteSnail" | "emoteVanillaNod" | "emoteGaryWink" | "emoteTimmyDash" | "emoteDfenderBlock" | "emoteShredderBeep"
  | "emoteCrown" | "emoteTreasure" | "emoteFelinorsPurr" | "emoteSilasJuggle" | "emoteFienderPounce" | "emoteWagtoggleRoar"
  | "emoteBigMaxBoom" | "emoteTyrantGlare" | "emoteStarshipLaunch" | "emoteDoomsayerDoom" | "emoteVoidStare" | "emoteYilegptThink"
  // #1954: the field's taps on every playmat but sand's (game/SandSurface.tsx TAP_SFX).
  | "tapWood" | "tapFelt" | "tapStone" | "tapNeon" | "tapParchment" | "tapAstral"
  // #3347: cards that move like cards (game/drag/cues.ts, game/Game.tsx's opening, audio/director.ts's riffle).
  | "pickUp" | "dragOver" | "drop" | "returnToHand" | "deal" | "riffle"
  // R3336000: the Drone Battleship.
  | "horn" | "domeFlare" | "bayDoor" | "reactorPulse" | "deckShear"
  // R3338000: the Terminus set pieces' organ (R1883000).
  | "organ"
  // R3337003: a Stinkyscape Anomaly laid, one sting per board (`SfxParams.anomaly`).
  | "anomaly"
  // R3346000: a play's impact by the mana it cost, and a firing trap's snap.
  | "playImpact" | "trapSnap"
  // R3342000: the tile aura touch bell.
  | "auraTouch"
  // R3334000–R3334003: the Starship's moments.
  | "starshipDock" | "starshipIgnite" | "starshipRoar" | "starshipBeam" | "starshipRepeater" | "starshipCannon"
  | "starshipFlak" | "starshipLauncher" | "starshipRam" | "starshipWreck"
  // R3400001: Meditative+'s and Training Grounds' signatures (signatureCues.ts).
  | "inkSummit" | "plowHeave" | "cursorTear" | "seanceChant" | "slateRap" | "diceGong" | "timberLash" | "pencilArpeggio"
  // R3402001: ten Core signatures.
  | "silasScratch" | "crucibleChoir" | "hatchWeld" | "pocketZip" | "stadiumCheer" | "jackpotReels" | "pawnWaltz"
  | "wishWind" | "heroicFanfare" | "forgeAnvil"
  // R3407001: Stinkyscape's signatures.
  | "ballotBeep" | "lullabySigh" | "compactTut" | "glitchDrop" | "levelUpArp" | "markerThunder" | "stampTrill" | "tillRattle"
  | "gavelSlam" | "dockingChime" | "keyboardPing" | "synthSnap" | "blobDrum" | "warpSparkle" | "tearChoir" | "cackleThunder"
  | "kazooRatchet" | "thrusterSniff" | "marbleGong" | "sanctumBell" | "cashWhistle" | "whisperClink" | "crystalRise"
  // R3405001: Meditative's signatures.
  | "bowlBreath" | "peakFlute" | "ticketHorn" | "forgeQuench" | "brushGuzheng" | "wellGush" | "minePick" | "jadeZither"
  | "windChime" | "marketGong" | "chalkHush" | "porcelainRoar" | "bronzeGulp" | "modemGuqin" | "serverChoir" | "dialupStutter"
  | "holoBow" | "synthPops" | "skullMutter" | "keyJangle" | "caneCrack" | "caneThunder" | "rootCreak" | "chalkGasp"
  | "frostPages" | "coinCheer" | "totemDrums" | "templeDie" | "golemStomp" | "klaxonSlam" | "cellSlam" | "hangarRev"
  // R3395000: Stinkyscape 001 to 090's signatures.
  | "vaultHiss" | "safeChirp" | "stoneChime" | "magiChord" | "lectureRumble" | "pressStamp" | "corvetteRoar" | "popGasp"
  | "geigerHum" | "wireRatchet" | "beamWhine" | "rattleSteam" | "breechBoom" | "flakWind" | "crunchJackpot" | "choirHulls"
  | "hornEcho" | "jetSnap" | "whiteRing" | "hullDrills" | "klaxonSputter" | "moltenSnarl" | "shutterPurr" | "venomDrip"
  // R5569000: a sealed Legendary or Mythic pack back's hover hum.
  | "packHum"
  // R5573000: a held pack card's riser grain.
  | "packCharge"
  // R5571000: a new card's stamp slam.
  | "packStamp"
  // R9967004: gold changing hands in the Battlegrounds shop.
  | "coin"
  // #5190: the spell verbs' recipes (card-audio.json5's verb table).
  | "elementWindUp" | "elementBolt" | "elementTail" | "windUp" | "sparkleTail" | "hush" | "shatter" | "morph" | "revealGlint";

/** A card's sound family from public tags and type (cues.ts `timbreFor`); absent for a card the viewer cannot name (R203). */
export type SfxTimbre =
  | "human" | "felinor" | "ky" | "cn" | "fruit" | "chaos" | "quickdraw" | "token" | "field"
  | "book" | "pancake" | "ai";

/** #5190: a damage's element, as its card's tags and art show it (elementWindUp, elementBolt, elementTail). */
export type SfxElement = "fire" | "frost" | "lightning" | "arcane" | "shadow" | "poison" | "holy" | "physical";

export type SfxParams = {
  /**
   * Damage/heal/loss or mana gained, clamped to [1, IMPACT_AMOUNT_CAP]. clockTick: 1 at ten left to 10
   * at one. chaosRoll: effects named, [0, CHAOS_REVEAL_MAX] (default 1). reactorPulse: 1 to 10 (the
   * blast). organ (R3338000): set piece 1 to 9. starshipDock (R3334000): pieces docked (default 1).
   */
  amount?: number;
  /** true when the event is the viewer's own (turnStart, mana): a brighter variant. coin: gold coming to them. */
  mine?: boolean;
  /** summon and spell: the card's family (see SfxTimbre). */
  timbre?: SfxTimbre;
  /** elementWindUp, elementBolt, elementTail: the damage's element. Absent: physical. */
  element?: SfxElement;
  /** entrance: a Mythic's prismatic sting rather than a Legendary's brass. */
  mythic?: boolean;
  /** notify: a notice awaiting the viewer's answer: a doorbell, in the same durationMs. */
  urgent?: boolean;
  /** brand: the mark lifting from its card, a soft release, rather than the brand landing (R437). */
  release?: boolean;
  /** sting: the played card's rarity below Legendary (R669). Absent: Common. */
  tier?: StingTier;
  /** R669: pan, -1 (leftmost lane) to 1; absent is centered. The engine pans; no recipe reads it. */
  pan?: number;
  /** #185: a landing Unit's size tier; the summon thud is weighed by it rather than by `amount`. */
  slamTier?: "tiny" | "small" | "medium" | "large" | "huge" | "massive";
  /** Impact and sand variation, a sample in [0, 1]. */
  variation?: number;
  /** The public damage tier that selected this impact recipe. */
  impactTier?: "tiny" | "normal" | "moderate" | "big" | "giga";
  /** A field tap's four-way texture and the build-up from sustained tapping. */
  sandVariant?: number;
  sandBuild?: number;
  /** R3337003: the Anomaly's code (`boardReplaced.anomaly`); absent or unknown plays the plain whoosh. */
  anomaly?: AnomalyCode;
  /** auraTouch: the aura's hue, 0-360. */
  hue?: number;
  /** Scale to QUIET_SFX_GAIN: corner props answer softly while the animation queue drains (R3348001). Engine-only. */
  quiet?: boolean;
  /** playImpact (R3346000): weight by mana cost (damageFeel.ts `playTier`). Absent: light. */
  playTier?: PlayTier;
  /** playImpact (R3346000): the played card's type colour. Absent: unit. */
  playType?: PlayType;
  /** A cue's trim, 0..1 (R3346000: the other seat's impact and snap). Engine-only. */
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
 * What `playVoice` accepts: a card's line or R644's emote line (`emote-<portrait>-<id>`). Numbered lines
 * are a pool's: a trigger's n-th (R1088, `trigger1` first), another hook's second on (R5188000, `play2`).
 */
export type PlayableLineKind = VoiceLineKind | VoiceEmoteId | `${CardHook}${number}` | GuestLine;
/** A line recorded outside the voice manifest and handed over by `addVoices`: a Battlegrounds bartender's (R9954003). */
export type GuestLine = `bar-${string}`;
/** "<defId>-<line>", e.g. "core-004-play", "core-051-1-cast", "emote-gary-thanks", "dot-bar-open1". Parse from the END: defIds contain "-". */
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

/** A Kokoro-82M persona shaped by ffmpeg (gen-voice.mjs's backend for every shipped line): a blend of 2+ packs. */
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

/** R655: an effects-bank entry: a recipe shifted by `pitch` (a frequency ratio), trimmed by `gain`, with its params. */
export type CardEffect = { sfx: SfxId; pitch: number; gain: number; params?: SfxParams };

/** R655: a hook's effect name, or (R5188000) a list played EFFECT_SEQUENCE_GAP_MS apart. */
export type HookEffect = string | string[];

/** R655: one hook's line, effect or both (never neither); R5188000: a `lines` pool may replace `text`, as R1088's. */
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
  /** Keyed by VoiceKey: `hash` = voiceHash(...), `bytes` on disk, `ms` from the MP4 header (gen-voice.mjs). */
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
 * "dropped": never started (preempted, or sound turned off). "suspended": accepted while the context was
 * not running, so nothing was scheduled (else a resume would release every queued sound at once).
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
  /** Keep music playing while hidden or unfocused (default off). Older settings invert `pauseMusicOnBlur`. */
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
  /** R9953001: the loops in the file that play in step, for a track made of several. */
  stems?: readonly MusicStem[];
};

/** Where a stem's own start (its intro) lies in the file, and its loop's end from there. Each loops from the track's `loopStart`. */
export type MusicStem = { name: string; at: number; loopEnd: number };

export type MusicManifest = {
  version: 1;
  /** Informative: "aac-lc 44100 stereo 80k". */
  format: string;
  /** Keyed by track id, e.g. "menu", "tavern-1", "tavern-danger", "intro-core-097". */
  files: Record<string, MusicTrack>;
};

/** A card's music on cast (music-cards.json): a station switch and (R1350) a one-shot intro. No themes (R822000). */
export type MusicCardEntry = { station?: MusicStation; intro?: string };

/** #4682: only `stepClockAlarm` passes `{ alarm: true }`, so a hidden tab still sounds the viewer's clock; all else stays silent. */
export type PlaySfxOptions = {
  alarm?: boolean;
  /** R2800000: a set-piece bed's step, guarded against a repeat at the time it sounds, not the time it is sent. */
  guardWhenSounding?: boolean;
};

/**
 * R5633000: one board's voice/effects handle. `close()` fades its speaking line, drops the rest as
 * `dropped` and silences its booked cues. `state()` delegates so `stepClockAlarm` keeps its signature.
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

/** R9521000: what a view tells the background sweep (voiceData.ts `shownCardsOfView`). */
export type ShownCards = {
  shown: readonly string[];
  next: readonly string[];
  sets: readonly SetName[];
  /** false: the sweep fetches no unseen card's lines, in a mode that knows which cards may come (R9967003). */
  unseen?: boolean;
};

export type AudioEngine = SoundSink & {
  /** R655: the viewer's Unit picked up to attack: its `attack` hook. Refused within PICKUP_MIN_GAP_MS; else cuts the last. */
  playPickup(defId: string): boolean;
  state(): AudioState;
  /** Call synchronously inside a user gesture. Idempotent. */
  unlock(): void;
  /** Held while busy (the newest call only) and skipped while muted or with voice lines off. */
  preloadVoices(keys: readonly VoiceKey[]): void;
  /** Recordings the voice manifest does not hold, by key and address: they play as its own do, and no sweep fetches one. */
  addVoices(files: ReadonlyMap<VoiceKey, string>): void;
  /**
   * R9521000: the cards a view names, the next ones a library holds and the sets in play, for the sweep.
   * Always recorded (locked, muted and busy too); the sweep fetches them when it may run.
   */
  showCards(cards: ShownCards): void;
  /** true while the board animates; background voice prefetch waits, a line to play never does (B58). */
  setBusy(busy: boolean): void;
  /** Accepted cues, oldest first, at most LOG_LIMIT. */
  log(): readonly PlayedCue[];
  clearLog(): void;
  /** How many AudioContexts this engine has constructed (grows when a closed one is rebuilt). */
  contextsCreated(): number;
  /** true while a line holds the voice channel (loading included); Practice's AI waits on it (SPEC §9.9). */
  speaking(): boolean;
  /** Called after every change of `speaking()`, never for a non-change. Returns the unsubscribe. */
  subscribeSpeaking(listener: () => void): () => void;
  /** R5633000: a board's handle; its lines and cues stop on `close()`, the engine's direct ones do not. */
  scope(): AudioScope;
  /** R631: the context and the music bus the music plays into, once the first unlock made them; else null. */
  musicOutput(): { context: AudioContext; input: AudioNode } | null;
  /** R3332002: the context and effects bus for a card's sting after the first unlock; null before or while hidden. */
  sfxOutput(): { context: AudioContext; input: AudioNode } | null;
  /** Called when the context is made and each time a resume settles. Returns the unsubscribe. */
  subscribeState(listener: () => void): () => void;
  dispose(): void;
};
