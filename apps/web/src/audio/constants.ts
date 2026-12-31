// Every audio number another module or a test reads (CLAUDE.md rule 9). The frequencies and envelope
// times inside one SFX recipe are that recipe's data and stay local to `sfx.ts`.

import type { Rarity } from "@jackioh/shared";

import type { CardHook, CardKind, SfxId } from "./types.ts";

/**
 * R655: the hooks a card's sounds play on, in `card-audio.json5`'s order, each with the kinds of card
 * that may carry it. The parser accepts a hook name only from here, so a new hook is a row here.
 */
export const CARD_HOOKS = {
  /** A Unit played, or put onto the field by an effect (R204). */
  play: { kinds: ["unit"] },
  /** A Unit of the viewer's picked up to attack: a drag lifted, or a click chose it. */
  attack: { kinds: ["unit"] },
  /** A Unit destroyed (R204). */
  death: { kinds: ["unit"] },
  /** A Spell or Field Spell cast, a Trap or Field Trap firing (R204). */
  cast: { kinds: ["spell", "trap"] },
  /** R1088: a card whose effect summons — one of its lines plays for the summon it caused. */
  trigger: { kinds: ["spell", "trap", "unit"] },
  /** R5188000: a start-of-turn hook of the card begins to resolve, on either seat's turn (`hookResolving`, R2783000). */
  startOfTurn: { kinds: ["unit", "spell", "trap"] },
  /** R5188000: an end-of-turn hook of the card begins to resolve (`hookResolving`). */
  endOfTurn: { kinds: ["unit", "spell", "trap"] },
  /** R5188000: one of the card's Whenever triggers runs, its condition held (`hookResolving`). */
  whenever: { kinds: ["unit", "spell", "trap"] },
  /** R5188000: one of the card's Activate abilities runs (`hookResolving`). */
  activate: { kinds: ["unit", "spell", "trap"] },
  /** R5188000: the Unit takes damage and is still on the field when that action ends (`damage` on it, no `destroyed`). */
  hurt: { kinds: ["unit"] },
  /** R5188000: damage the card is the source of lands: its Spell's, its effect's or its attack's (`damage`'s `sourceId`). */
  hit: { kinds: ["unit", "spell", "trap"] },
  /** R5189001: the card's `onPlayHook` answers a card's play (`hookResolving`, R5189000). */
  onPlayHook: { kinds: ["unit", "spell", "trap"] },
  /** R5189001: the Unit's "When this attacks" begins, as the attack happens, for both seats (not `attack`, the pick-up). */
  whenAttacks: { kinds: ["unit"] },
  /** R5189001: the Unit's "After this attacks" begins, once its combat is over. */
  afterAttack: { kinds: ["unit"] },
  /** R5189001: the Unit's "After this is attacked" begins, once the combat it was attacked in is over. */
  afterAttacked: { kinds: ["unit"] },
  /** R5189001: the card's "When one of your Units is attacked" begins. */
  allyAttacked: { kinds: ["unit", "spell", "trap"] },
  /** R5189001: the card's "After one of your Units attacks" begins. */
  allyAttack: { kinds: ["unit", "spell", "trap"] },
  /** R5189001: the card's start-of-game clause begins, at the start of the game or as the card arrives. */
  startOfGame: { kinds: ["unit", "spell", "trap"] },
  /** R5189001: the card's "When this enters your hand" begins. */
  entersHand: { kinds: ["unit", "spell", "trap"] },
  /** R5189001: one of the card's delayed effects resolves, at the start or end of a turn. */
  delayed: { kinds: ["unit", "spell", "trap"] },
} as const satisfies Record<string, { kinds: readonly CardKind[] }>;
export const CARD_HOOK_NAMES = Object.keys(CARD_HOOKS) as readonly CardHook[];
/**
 * R5188000: the hooks that can fire every turn, or many times in one action. Each play sounds their
 * effect; their line speaks the first time the hook fires in a game, then at most once a turn per card
 * by TRIGGER_LINE_CHANCE, at VOICE_PRIORITY.recurring. R5189001: and the nine R5189000 marks.
 */
export const RECURRING_HOOKS: ReadonlySet<CardHook> = new Set<CardHook>([
  "startOfTurn",
  "endOfTurn",
  "whenever",
  "activate",
  "hurt",
  "hit",
  "onPlayHook",
  "whenAttacks",
  "afterAttack",
  "afterAttacked",
  "allyAttacked",
  "allyAttack",
  "startOfGame",
  "entersHand",
  "delayed",
]);
/** R5188000: the chance a recurring hook's line speaks after its first, at most once a turn per card (the cosmetic rng's draw). */
export const TRIGGER_LINE_CHANCE = 1 / 3;
/**
 * R5188000: in a hook's effect list (a wind-up, the release, a tail), each effect starts this long after
 * the one before it ends.
 */
export const EFFECT_SEQUENCE_GAP_MS = 60;

export const AUDIO_SETTINGS_KEY = "jackioh.audio.v1";
export const LOG_LIMIT = 100;
export const SFX_MAX_VOICES = 12;        // concurrent sfx cues still sounding
export const SFX_RETRIGGER_MS = 40;      // same SfxId again within this window is refused
export const VOICE_LATE_MS = 600;        // a line not ready this long after it takes the channel is dropped
/**
 * A line's claim on the one voice channel: a higher number cuts in, an equal or lower one queues. A
 * "react" line (a death, a firing trap) is stale a second later; "summon" speaks only into silence; a
 * "pickup" (R655) answers the viewer's own hand, so it cuts in on any line, a pick-up's included.
 */
export const VOICE_PRIORITY = {
  /** R5188000: R204's lowest: a recurring hook's line never cuts in, waits briefly and is dropped if it waits too long. */
  recurring: 0,
  summon: 0,
  play: 1,
  react: 2,
  pickup: 3,
} as const;
export const VOICE_QUEUE_MAX = 2;        // lines waiting behind the one speaking
export const VOICE_QUEUE_WAIT_MS = 1500; // a waiting line older than this when the channel frees is dropped
export const VOICE_FADE_S = 0.04;        // how fast a line that is cut in on fades out
/** A rendered line's audible span: samples at or under this magnitude at either end are silence. */
export const VOICE_TRIM_THRESHOLD = 0.005;
export const VOICE_TRIM_LEAD_S = 0.02;   // kept before the first audible sample
export const VOICE_TRIM_TAIL_S = 0.08;   // kept after the last audible sample, for the decay
/** The voice volume slider's sample line: #8 Mr. Vanilla, "Hello. I am very normal." */
export const VOICE_PREVIEW_DEF_ID = "core-008";
export const VOICE_DECODED_MAX = 32;     // decoded lines kept in memory, least recently used evicted
export const VOICE_PREFETCH_DELAY_MS = 2000; // after the first running preload, the background sweep starts (R9521000)
export const VOICE_PREFETCH_CONCURRENCY = 2;
/**
 * R9521000: the most the sweep downloads, a page, for cards no view has shown, by the manifest's `bytes`.
 * A shown card's lines do not count against it.
 */
export const VOICE_PREFETCH_MAX_BYTES = 4_000_000;
/**
 * #7680, R9520000: a voice or music fetch silent for this long aborts, so a stalled download cannot
 * plug the prefetch queue; one still arriving finishes. The engine module's own waits live beside its
 * fetch (`wasm/index.ts`).
 */
export const AUDIO_FETCH_TIMEOUT_MS = 10_000;
export const VOICE_SPEECH_MAX_MS = 4000; // speech fallback holds the voice channel at most this long
export const VOICE_PRELOAD_MAX = 24;     // new keys fetched per preloadVoices call
export const IMPACT_AMOUNT_CAP = 10;
/**
 * #57: the tiered impact's level scale: its noise and thump peak together, so without it a Big hit
 * renders just over full scale (B15); with it it stays under 1, within B57's band of a voice line.
 * The limiter catches a GIGA hit.
 */
export const IMPACT_HEADROOM = 0.9;
export const GAIN_SMOOTHING_S = 0.015;   // setTargetAtTime time constant for bus changes
export const VOICE_DELAY_MS = 150;       // play/cast line after the card whoosh
export const DEATH_VOICE_DELAY_MS = 120;
export const PAIR_OFFSET_MS = 220;       // cues of the 2nd event of a collapsed cardPlayed+summoned entry
/**
 * The idle flush's cap on distinct sfx ids (reduced motion plays no animation, so a burst is voiced
 * condensed). R3346000 raised it from 4 to 5 for the cost impact: a Mythic Unit's whoosh, impact,
 * entrance sting, thud and slam impact would otherwise lose its entrance to the cap.
 */
export const FLUSH_MAX_SFX = 5;
export const FLUSH_GAP_MS = 90;
export const UI_HOVER_THROTTLE_MS = 80;
/**
 * R501: §10.11's cap on the pre-rendered voice set, counted in 4 KiB blocks (R1448, R1884000, R3596000).
 * R5188001 raised it from 24 MiB for the card parts' hook lines, and R5222002 from 32 MiB for the Felinors
 * vs Humans set's 515 lines (4.96 MiB) beside them.
 */
export const VOICE_BUDGET_BYTES = 37 * 1024 * 1024;
export const VOICE_FILE_MAX_MS = 4000;   // longest rendered line (gen-voice.mjs MAX_SECONDS; B35)
/**
 * R5526000: a Kokoro voice is a blend of at least this many of Kokoro-82M's voice packs, never one alone,
 * by whole weights summing to KOKORO_BLEND_TOTAL (gen-voice.mjs holds the same numbers).
 */
export const KOKORO_MIN_PACKS = 2;
export const KOKORO_BLEND_TOTAL = 100;
/** R5526000: the voice packs no Kokoro voice may use. */
export const KOKORO_EXCLUDED_PACKS: readonly string[] = ["af_sky"];
/**
 * An attack line can repeat while the player fiddles with the Unit (R655), so it is the shortest; so can
 * a recurring hook's (R5188000, R5189001).
 */
export const VOICE_MAX_WORDS = {
  play: 8,
  attack: 4,
  death: 6,
  cast: 8,
  trigger: 8,
  startOfTurn: 4,
  endOfTurn: 4,
  whenever: 4,
  activate: 4,
  hurt: 4,
  hit: 4,
  onPlayHook: 4,
  whenAttacks: 4,
  afterAttack: 4,
  afterAttacked: 4,
  allyAttacked: 4,
  allyAttack: 4,
  startOfGame: 4,
  entersHand: 4,
  delayed: 4,
} as const satisfies Record<CardHook, number>;
/**
 * R5188001: a line added since census-baseline.json, on any hook (a pool's added line on an old hook
 * included), is this many words at most.
 */
export const VOICE_NEW_LINE_MAX_WORDS = 4;
/**
 * R5188001: the sound tables (`card-audio.json5`, `voice-text.json`, `voice-manifest.json`), each gzipped
 * at Node `zlib`'s defaults and summed, stay within this. They measured 90,954 bytes on `41323abeda`
 * (92,801 once #5190's spell-verb effects landed), and about 142,000 in a simulation of the card parts' growth: 3,000 hook entries and 1,331 four-word
 * lines with their manifest entries. The cap leaves room for that and little more. R5663000: 165,415 bytes
 * once every shipped line was rendered with its length in the manifest (R5526000), so 21 × 8,192.
 * R5677001: 22 × 8,192 for the Stinkyscape++ set's entries, which take the tables to 172,204.
 * R7758001: 23 × 8,192 for the Vainglorious complete list's entries and lines, which take them to 183,151.
 * R8144001: 24 × 8,192 for the manifest entries of the lines its release renders, which take them to 192,843.
 * R9663170: 25 × 8,192 for the Vainglorious+ set's entries, and the manifest entries its lines take once rendered.
 * R10371000: 26 × 8,192 for the Jlore Jlards cards from the document, which take them to 205,525.
 */
export const SOUND_TABLES_GZIP_BUDGET_BYTES = 26 * 8192;
/**
 * R5188001: the census (sound-space.test.ts): a card in a listed range has at least this many sounds
 * added since census-baseline.json (lines and effects, each line of a pool and, R5192000, each effect of
 * a list counted), by its rarity.
 */
export const CENSUS_SOUND_FLOOR: Readonly<Record<Rarity, number>> = {
  Token: 1,
  Common: 2,
  Rare: 3,
  Epic: 4,
  Legendary: 5,
  Mythic: 6,
};
/** R5188001: and at most this many of them are voice lines, by its rarity. */
export const CENSUS_VOICE_CEILING: Readonly<Record<Rarity, number>> = {
  Token: 0,
  Common: 1,
  Rare: 1,
  Epic: 2,
  Legendary: 3,
  Mythic: 4,
};
/** R655: a hook with an effect and a line starts the effect first, and the line this much later. */
export const CARD_EFFECT_DELAY_MS = 200;
/** R655: each play of a card's effect shifts its pitch by up to this share either way, so repeats differ. */
export const EFFECT_PITCH_JITTER = 0.03;
/** R655: a pick-up this soon after the last one accepted plays nothing, so quick fiddling never stacks. */
export const PICKUP_MIN_GAP_MS = 300;
/** R97's sentinel as a redacted event carries it (crates/engine/src/view_for.rs HIDDEN_ID). */
export const HIDDEN_DEF_ID = "hidden";
/** Rules vocabulary a line may not use (whole word, case-insensitive): lines are flavour, not text. */
export const BANNED_RULES_WORDS: readonly string[] = [
  "Taunt", "Divine Shield", "Reborn", "Lifesteal", "Poisonous", "First Strike", "Trample", "Cleave", "Pierce",
  "Immutable", "Indestructible", "Stack", "Echo", "Combo", "Discover", "Recruit", "Tribute",
  "Embiggen", "Radiant", "Armor", "Rush", "Charge", "Cry", "Deathrattle", "Battlecry", "mana",
  "damage", "summon", "exile", "fatigue", "backrow", "graveyard",
  // R1175000: an embiggen card's text labels its dearer version Embiggened.
  "Embiggened",
  // docs/classic-sets.md B3, B5; Degrade and Upgrade read as Nerf and Buff (R1320).
  "Animated", "Activate", "Brittle", "Nerf", "Buff", "Spell Damage", "Immune to Spells", "Counter",
  "Flicker", "Plague Counter",
];

/** B34: the share of voice lines that may use `BANNED_RULES_WORDS`: the odd one may stand (issue #115). */
export const BANNED_WORDS_MAX_SHARE = 0.02;

// Card moments, Call to Chaos, marks and the turn clock (R506)
/** #21 Hinder: its rider on the victim's next refresh is heard as a mana crack (cues.ts, R506). */
export const HINDER_DEF_ID = "core-021";
/** #27 Blood Ridden Glowy Jelly Bean: each card it turns Radiant is a blood drain and a gold burst. */
export const BLOOD_BEAN_DEF_ID = "core-027";
/**
 * The next refresh's rider's id in `modifierChanged` (crates/engine/src/mana.rs NEXT_REFRESH_MODIFIER_ID,
 * R169): the web reaches no engine module for a string, as HIDDEN_DEF_ID.
 */
export const NEXT_REFRESH_MODIFIER_ID = "nextTurnMana";
/** On #27's `radiantSet`, the gold burst lands this long after the blood drain begins. */
export const GOLD_BURST_DELAY_MS = 280;
/** Call to Chaos's roll dings once per effect it names (R436), at most this many: the Radiant face's three. */
export const CHAOS_REVEAL_MAX = 3;
/** Plays the director keeps open at once (a cast inside a play); the oldest is forgotten past it. */
export const PLAY_STACK_MAX = 8;
/** R439, R4562000: the clock alarm beats through the last this-many ms of the viewer's own turn or prompt clock. */
export const CLOCK_ALARM_FROM_MS = 30_000;
/** Within the last this-many ms each beat is a sharper tick (clockTick), sharper every second. */
export const CLOCK_ALARM_SHARP_FROM_MS = 10_000;
/** One beat each time the clock crosses a whole multiple of this. */
export const CLOCK_ALARM_BEAT_MS = 1_000;
/** A beat is scheduled once its moment is at most this far ahead (the Clock repaints every 200 ms). */
export const CLOCK_ALARM_LOOKAHEAD_MS = 400;
/** A beat whose moment passed at most this long ago still plays, at once; an older one is skipped. */
export const CLOCK_ALARM_LATE_MS = 250;
/**
 * R506: a hidden tab repaints at most once a second, so a hidden reading schedules beats this far
 * ahead; with CLOCK_ALARM_LATE_MS this covers one full CLOCK_ALARM_BEAT_MS.
 */
export const CLOCK_ALARM_HIDDEN_LOOKAHEAD_MS = 1_000;

// #51's music (SPEC §10.11 "Music", R631)
/** The stations, in the order the picker lists them. */
export const MUSIC_STATIONS = ["tavern", "edm", "lofi", "epic"] as const;
/** The match counter that rotates each station's in-game tracks, kept per device. */
export const MUSIC_ROTATION_KEY = "jackioh.music.rotation.v1";
/** A crossfade between two tracks. */
export const MUSIC_FADE_S = 1.5;
/** A change waits for the playing track's next bar line, unless that is further off than this. */
export const MUSIC_BAR_WAIT_MAX_S = 3;
/** Scheduling lead: nothing starts sooner than this after it is asked for. */
export const MUSIC_LEAD_S = 0.05;
/** The track a sting hands off to fades in over this, under the sting's tail. */
export const MUSIC_HANDOFF_FADE_S = 0.05;
/** R9953000: a change asked for on the beat (into a fight, out of one) fades the old track out over this. */
export const MUSIC_JOIN_FADE_S = 0.5;
/** R9953001: a stem opens over this, full on the beat, and closes over the longer one, from the beat. */
export const MUSIC_STEM_IN_S = 0.06;
export const MUSIC_STEM_OUT_S = 0.6;
/** The opponent's turn: the default track through a low-pass at this cutoff, at this gain. */
export const MUSIC_OPPONENT_LOWPASS_HZ = 1400;
export const MUSIC_OPPONENT_GAIN = 0.75;
/** The low-pass's cutoff on the viewer's own turn: open. */
export const MUSIC_OPEN_LOWPASS_HZ = 20000;
/** setTargetAtTime time constant for the turn mix (about three of these to settle). */
export const MUSIC_TURN_TC_S = 0.3;
/** Ducking: the music's gain under an important sound, and how fast it dips and recovers. */
export const MUSIC_DUCK_GAIN = 0.6;
export const MUSIC_DUCK_ATTACK_TC_S = 0.03;
export const MUSIC_DUCK_RELEASE_TC_S = 0.25;
/**
 * The effects the music ducks under, besides every voice line. R2722000 took the `entrance` sting
 * out: it plays beside a Legendary's or a Mythic's intro, which the duck would dip under it.
 */
export const MUSIC_DUCK_SFX: readonly SfxId[] = ["trapSting", "victory", "defeat"];
/** The field's taps (game/SandSurface.tsx TAP_SFX, #1954): every press sounds, past SFX_RETRIGGER_MS and SFX_MAX_VOICES. */
export const RAPID_SFX: ReadonlySet<SfxId> = new Set<SfxId>(["sand", "tapWood", "tapFelt", "tapStone", "tapNeon", "tapParchment", "tapAstral"]);
/**
 * R3334000: the sounds a run sends at once, each delayed to its own beat (a fuse run's docks,
 * starshipSounds.ts): their retrigger guard reads when each sounds, not when it was sent, so two
 * docks a beat apart both sound and two at one beat do not.
 */
export const SCHEDULED_SFX: ReadonlySet<SfxId> = new Set<SfxId>(["starshipDock"]);
/**
 * #3347: a deck's riffle sounds this long after the shuffle it follows begins, the length of the pile's
 * `shuffledIn` or `traded` motion (game/animations.ts), so the sound lands with the leaves.
 */
export const RIFFLE_SOUND_DELAY_MS = 300;
/** R3348001: how much of its gain a quiet cue (`SfxParams.quiet`) keeps. */
export const QUIET_SFX_GAIN = 0.35;
/** Focus: how fast the music fades out when the page is hidden or blurred, and back. */
export const MUSIC_FOCUS_TC_S = 0.15;
/** Low health: the viewer's hero at or under this fraction of HERO_HEALTH plays the urgency track. */
export const MUSIC_LOW_HEALTH_FRACTION = 0.25;
/** Decoded tracks kept in memory (a two-minute track decodes to about 45 MB), least recently used evicted. */
export const MUSIC_DECODED_MAX = 3;
/** Fetched files kept, compressed, least recently used evicted. */
export const MUSIC_BYTES_MAX = 8;
/**
 * R9098000: the timed tries a failed download of the wanted track gets, each wait double the last from
 * the first, which is longer than AUDIO_FETCH_TIMEOUT_MS so a silent line gets a rest.
 */
export const MUSIC_RETRY_MAX = 3;
export const MUSIC_RETRY_FIRST_MS = 15_000;
/**
 * §10.11's cap on the rendered music, counted in whole disk blocks (gen-music.mjs BUDGET_BYTES).
 * R1352 raised it from 24 MiB for the card intros: the shipped sets' 58 take about 3.1 MB, and the
 * Meditative set's 22 come with its release, at the same encoding. Raised again from 28 MiB when the
 * owner's auditions gave each station three to seven in-game tracks (about 40.5 MiB on disk), with
 * room left for the card intros later sets bring, and by R2722000 from 42 MiB for the intros'
 * fanfares, about half as long again, and by R3572000 from 49 MiB for the Stinkyscape+ set's 59, by
 * R4596000 from 51 MiB for the Infinite Assault set's 44 (about 2.7 MB), and by R5222001 from 54 MiB for
 * the Felinors vs Humans set's 63 (about 5.3 MB), and by R5677002 from 60 MiB for the Stinkyscape++
 * set's 11, by R8012000 from 61 MiB for the Vainglorious set's first 12, by R8017000 from 62 MiB
 * for Vainglorious #209 to #215's 13, by R8011000 from 63 MiB for #4 to #44's 13, by R8015000
 * from 64 MiB for #97 to #159's 12, by R8014000 from 65 for #81 to #96's 12, by R8016000 from 66
 * for #162 to #196's 12 (about 0.9 MB), and by R9663172 from 67 for the Vainglorious+ set's 13 (about 1.1 MB),
 * by R9953002 from 68 for Battlegrounds' own music (about 8.4 MB, which only the mode loads), and by R9997000 from 77
 * for the 16 tokens newly printed Legendary or Mythic and the ten Terminus Starships re-rendered as Mythics (about 2 MB).
 */
export const MUSIC_BUDGET_BYTES = 79 * 1024 * 1024;

// ---- Patch v0.2.X sound polish (#259, R669): stings, the mix's panning, ducking and reverb ----
/** A played card's rarity sting starts this long after the card whoosh, so the two read as one. */
export const STING_DELAY_MS = 40;
/**
 * R3346000 (#3346): a play's cost impact starts with the card whoosh. The rarity sting follows at
 * STING_DELAY_MS and the voice line at VOICE_DELAY_MS, so the three are heard as three starts.
 */
export const PLAY_IMPACT_DELAY_MS = 0;
/** R3346000: the other seat's play impact (and a trap's snap) plays at this share of the viewer's own. */
export const PLAY_IMPACT_OPPONENT_GAIN = 0.6;
/** The pan of a sound about a unit in the outermost lane; the middle lane is centered. */
export const LANE_PAN_MAX = 0.6;
/** The effects' gain under a voice line, and how fast they dip and recover. */
export const SFX_VOICE_DUCK_GAIN = 0.7;
export const SFX_DUCK_ATTACK_TC_S = 0.03;
export const SFX_DUCK_RELEASE_TC_S = 0.2;
/** The shared reverb: a small room's impulse, this long, its noise falling off by this power. */
export const REVERB_SECONDS = 1.1;
export const REVERB_DECAY_POWER = 3;
/** The impulse is stereo: each channel its own noise, so the room is wide around a centered sound. */
export const REVERB_CHANNELS = 2;
/** How much of each bus the reverb hears: the effects a little, the voice lines less. */
export const REVERB_SFX_SEND = 0.3;
export const REVERB_VOICE_SEND = 0.3;
/** The impulse's noise is filled from this seed, so every run of the mix is identical. */
export const REVERB_SEED = 0x52564242; // "RVBB"

// Armor and the niche moments (docs/meditative-set.md M8, MN05)
/** R1364: a hit is overkill when what it does beyond the health left is at least this, and at least that health. */
export const OVERKILL_MIN_EXCESS = 3;
/** R1364: the overkill crunch lands this long after the hit's impact, so the two read as one blow. */
export const OVERKILL_DELAY_MS = 30;
/** R1365: the Sheep a card may be transformed into (`transformed.toDefId`), which bleats as it appears. */
export const SHEEP_DEF_IDS: readonly string[] = ["core-t-sheep"];
/** R1365: the bleat starts this long into the transform's puff, as the Sheep comes out of it. */
export const BLEAT_DELAY_MS = 120;

// A Legendary's or a Mythic's intro (MN04)
/**
 * R1350, R2722000: the bed (every other track the music plays) under a card's intro, for the intro's
 * span: low enough that the other music drops away (0.35 until R2722000).
 */
export const MUSIC_INTRO_DUCK_GAIN = 0.12;
/** R2722000: an intro's own gain on the music bus, so it sits above the sound effects around it. */
export const MUSIC_INTRO_GAIN = 1.4;
/** R1350: how fast the bed dips as an intro starts, and comes back as its music ends (about three of these). */
export const MUSIC_INTRO_DUCK_ATTACK_TC_S = 0.04;
export const MUSIC_INTRO_DUCK_RELEASE_TC_S = 0.15;
/** R1351: an intro cut short (by another, the game's end, the board leaving) fades out over this. */
export const MUSIC_INTRO_CUT_FADE_S = 0.15;
/** R1351: an intro whose file is not ready this long after its card's moment is dropped, never played late. */
export const MUSIC_INTRO_LATE_S = 1;
/** R1350: fetched intro files kept, compressed, and decoded intros kept, least recently used evicted. */
export const MUSIC_INTRO_BYTES_MAX = 12;
export const MUSIC_INTRO_DECODED_MAX = 4;
/**
 * R1352: an intro's music runs at least this long to its last bar line, and its whole file at most
 * MUSIC_INTRO_MAX_S (scripts/music/intros/index.mjs INTRO_SPAN_S; R2722000 raised it from 6 s, INTRO_MAX_S).
 */
export const MUSIC_INTRO_MIN_S = 3;
export const MUSIC_INTRO_MAX_S = 12;
/**
 * R3332002: a Legendary's or a Mythic's play sting is the opening of its own intro, cut to this span
 * (the shared `entrance` sting's) when the intro itself will not play: dynamic music off, or the music
 * at zero. It plays on the effects bus, ducking nothing.
 */
export const MUSIC_STING_S = 1.4;
/** R3332002: the sting's last this-many seconds fade it out, so the cut never clicks. */
export const MUSIC_STING_FADE_S = 0.3;
/** R3332002: the sting's gain on the effects bus, level with the effects around it (an intro sits above them). */
export const MUSIC_STING_GAIN = 0.6;
/**
 * R2722000: a Legendary's whole file runs at most this, and every Mythic's longer (intros/index.mjs
 * INTRO_LEGENDARY_MAX_S), so a Mythic's entrance always outlasts a Legendary's.
 */
export const MUSIC_INTRO_LEGENDARY_MAX_S = 9;
/**
 * R5633000: how fast a leaving board's voice lines and booked cues fade out. Long enough to avoid a
 * click, short enough to be inaudible; matches MUSIC_INTRO_CUT_FADE_S.
 */
export const SCOPE_CLOSE_FADE_S = 0.15;
