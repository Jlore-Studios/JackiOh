/* ------------------------------------------------------------------------------------------- *
 * Card intros (R1352; docs/meditative-set.md M8, MN04; R5827000)
 *
 * Every Legendary and Mythic card, and every token printed Legendary or Mythic, opens its play with a
 * few bars of its own, after Hearthstone's legendary music: src/audio/music-cards.json's `intro`
 * names each card's track, and the client plays it once over the board's music (R1350, R1351).
 *
 * An intro is derived from its card, so that no two sound alike:
 *   - its id seeds every choice the card does not make for itself: the key, the tempo, the meter,
 *     the motif's variant and the answer it gets, the progression, and a family's alternates;
 *   - its family picks the instruments, the accompaniment and the modes it may take: the row names
 *     it in its `family` field, and each family owns its opening, its body, its ending and its
 *     Mythic's growth (R5827000; README.md says which part owns which family's files);
 *   - its set lends a glint of its own into the cadence (Core a harp, Classic a dulcimer, Classic+ a
 *     celesta, Meditative a kalimba, Meditative+ a music box, Stinkyscape a crystal, Training Grounds
 *     a xylophone, Stinkyscape+ a glockenspiel, the Infinite Assault a digital bell, Felinors vs
 *     Humans a vibraphone), and a Mythic
 *     adds a prismatic shimmer over a soft choir.
 * The melody is the JackiOh motif (MOTIF_CELL's contour, varied) and an answer that cadences on the
 * tonic: two bars of 4/4 or three of 3/4, whose music runs INTRO_SPAN_S.
 *
 * R2722000 makes each a fanfare around that melody, in this order:
 *   - a riser into the first downbeat: a timpani roll and a cymbal roll swelling on the dominant, and
 *     tremolo strings swelling under them (INTRO_LEGENDARY_RISER_BEATS, a Mythic's INTRO_MYTHIC_RISER_S);
 *   - a Mythic's own motif (MYTHIC_MOTIF_CONTOURS, picked by its id), stated by the brass and the choir
 *     in octaves over timpani, a step higher each bar, for as many bars as hold it past every Legendary;
 *   - the melody under the full ensemble: brass doubling the tune, the choir and the tremolo strings
 *     holding the chords, a trombone doubling the bass, an orchestra hit and a crash on the downbeat;
 *   - an ending, the tonic struck by everything with a second crash, held to the next bar line, and a
 *     timpani roll-off, so the music still ends on a bar line;
 * then it rings out for INTRO_TAIL_S, the last INTRO_FADE_S of it faded (gen-music.mjs's `tail` and
 * `post.fadeOutS`). A Legendary's file runs at most INTRO_LEGENDARY_MAX_S, a Mythic's from
 * INTRO_MYTHIC_MIN_S to INTRO_MAX_S, so every Mythic's runs longer than every Legendary's.
 *
 * The Mythics are hand-tuned from the themes they had until R822000 retired them (each theme's key,
 * tempo and forces, and the motif as the theme quoted it), and so are the best-known Legendaries:
 * `tune` holds what a card sets for itself, and the derivation fills in the rest. A card's facts are
 * written down here as the catalog printed them when its intro was composed, so a later change to a
 * card's tags moves no rendered file without a new render.
 * ------------------------------------------------------------------------------------------- */

import { MOTIF_CELL } from "../compose.mjs";
import { TONIC, rng, seedOf } from "../theory.mjs";
import { INTRO_SET_GLINT } from "./gestures.mjs";
import { FAMILY as humanFamily } from "./families/human.mjs";
import { FAMILY as felinorFamily } from "./families/felinor.mjs";
import { FAMILY as kyFamily } from "./families/ky.mjs";
import { FAMILY as cnFamily } from "./families/cn.mjs";
import { FAMILY as bookFamily } from "./families/book.mjs";
import { FAMILY as chaosFamily } from "./families/chaos.mjs";
import { FAMILY as aiFamily } from "./families/ai.mjs";
import { FAMILY as pancakeFamily } from "./families/pancake.mjs";
import { FAMILY as fruitFamily } from "./families/fruit.mjs";
import { FAMILY as quickdrawFamily } from "./families/quickdraw.mjs";
import { FAMILY as jlockeedFamily } from "./families/jlockeed.mjs";
import { FAMILY as acclaimedFamily } from "./families/acclaimed.mjs";
import { FAMILY as droneFamily } from "./families/drone.mjs";
import { FAMILY as weaponFamily } from "./families/weapon.mjs";
import { FAMILY as doctrineFamily } from "./families/doctrine.mjs";
import { FAMILY as terminusFamily } from "./families/terminus.mjs";
import { FAMILY as starshipFamily } from "./families/starship.mjs";
import { FAMILY as mindustrialFamily } from "./families/mindustrial.mjs";
import { FAMILY as tavernFamily } from "./families/tavern.mjs";
import { FAMILY as edmFamily } from "./families/edm.mjs";
import { FAMILY as lofiFamily } from "./families/lofi.mjs";
import { FAMILY as epicFamily } from "./families/epic.mjs";
import { FAMILY as unitFamily } from "./families/unit.mjs";
import { FAMILY as spellFamily } from "./families/spell.mjs";
import { FAMILY as fieldSpellFamily } from "./families/field-spell.mjs";
import { FAMILY as trapFamily } from "./families/trap.mjs";
import { FAMILY as fieldTrapFamily } from "./families/field-trap.mjs";
import { FAMILY as plagiarizedFamily } from "./families/plagiarized.mjs";
// R5835000–R5835007: the eight families of the Spells, Field Spells and Traps no family claimed.
import { FAMILY as heistFamily } from "./families/spells/heist.mjs";
import { FAMILY as hymnFamily } from "./families/spells/hymn.mjs";
import { FAMILY as workshopFamily } from "./families/spells/workshop.mjs";
import { FAMILY as cosmosFamily } from "./families/spells/cosmos.mjs";
import { FAMILY as sanctumFamily } from "./families/spells/sanctum.mjs";
import { FAMILY as racketFamily } from "./families/spells/racket.mjs";
import { FAMILY as snareFamily } from "./families/spells/snare.mjs";
import { FAMILY as tripwireFamily } from "./families/spells/tripwire.mjs";
import { CARDS as humanCards } from "./cards/human.mjs";
import { CARDS as felinorCards } from "./cards/felinor.mjs";
import { CARDS as kyCards } from "./cards/ky.mjs";
import { CARDS as cnCards } from "./cards/cn.mjs";
import { CARDS as chaosCards } from "./cards/chaos.mjs";
import { CARDS as aiCards } from "./cards/ai.mjs";
import { CARDS as pancakeCards } from "./cards/pancake.mjs";
import { CARDS as fruitCards } from "./cards/fruit.mjs";
import { CARDS as quickdrawCards } from "./cards/quickdraw.mjs";
import { CARDS as jlockeedCards } from "./cards/jlockeed.mjs";
import { CARDS as acclaimedCards } from "./cards/acclaimed.mjs";
import { CARDS as droneCards } from "./cards/drone.mjs";
import { CARDS as weaponCards } from "./cards/weapon.mjs";
import { CARDS as doctrineCards } from "./cards/doctrine.mjs";
import { CARDS as terminusCards } from "./cards/terminus.mjs";
import { CARDS as starshipCards } from "./cards/starship.mjs";
import { CARDS as mindustrialCards } from "./cards/mindustrial.mjs";
import { CARDS as epicCards } from "./cards/epic.mjs";
import { CARDS as unitCards } from "./cards/unit.mjs";
import { CARDS as spellCards } from "./cards/spell.mjs";
import { CARDS as fieldSpellCards } from "./cards/field-spell.mjs";
import { CARDS as trapCards } from "./cards/trap.mjs";
import { CARDS as fieldTrapCards } from "./cards/field-trap.mjs";
import { CARDS as plagiarizedCards } from "./cards/plagiarized.mjs";

/**
 * R1352, R2722000: seconds of ring-out kept after an intro's last bar line, the last INTRO_FADE_S of
 * them faded (raised from 1 s and 0.6 s for the ending's held chord and its hall).
 */
export const INTRO_TAIL_S = 1.2;
export const INTRO_FADE_S = 0.8;
/**
 * R1352: how long an intro's melody runs, in seconds (MUSIC_INTRO_MIN_S in src/audio/constants.ts
 * holds every file's music to its low end at least).
 */
export const INTRO_SPAN_S = [3, 5];

/** R2722000: a Legendary's whole file, ring-out included, runs at most this (MUSIC_INTRO_LEGENDARY_MAX_S). */
export const INTRO_LEGENDARY_MAX_S = 9;
/** R2722000: a Mythic's whole file runs at least this, so it outlasts every Legendary's, and at most INTRO_MAX_S. */
export const INTRO_MYTHIC_MIN_S = 9.25;
/** R2722000: no intro's file runs longer than this (MUSIC_INTRO_MAX_S). */
export const INTRO_MAX_S = 12;

/** R5827000: the length limits every intro is held to, which cardIntro enforces. */
export const INTRO_LIMITS = Object.freeze({
  tailS: INTRO_TAIL_S,
  fadeS: INTRO_FADE_S,
  spanS: INTRO_SPAN_S,
  legendaryMaxS: INTRO_LEGENDARY_MAX_S,
  mythicMinS: INTRO_MYTHIC_MIN_S,
  maxS: INTRO_MAX_S,
});
/** R5827000: at most this share of all intros may use the orchestral wrapper. */
export const INTRO_ORCHESTRAL_MAX_SHARE = 1 / 4;
/** R5827000: at most this share of all intros may quote MOTIF_CELL. */
export const INTRO_MOTIF_MAX_SHARE = 1 / 4;

/** Where in INTRO_SPAN_S a derived intro's tempo lands, by its family's feel. */
const INTRO_FEELS = { slow: [4.2, 4.95], mid: [3.7, 4.6], fast: [3.2, 4.1] };
const INTRO_TONICS = Object.keys(TONIC);
const INTRO_SETS = ["Core", "Classic", "Classic+", "Meditative", "Meditative+", "Stinkyscape", "Training Grounds", "Stinkyscape+", "Infinite Assault", "Felinors vs Humans"];

/** The catalog and manifest order: every intro's set, in the order the manifest lists them in. */
const INTRO_CARD_SETS = ["Core", "Classic", "Classic+", "Meditative", "Meditative+", "Stinkyscape", "Training Grounds", "Stinkyscape+", "Felinors vs Humans", "Infinite Assault"];

/** The motif's contour as MOTIF_CELL steps it (rise 0–1–3, fall back by step), and its variants. */
export const INTRO_CONTOURS = [
  MOTIF_CELL.map(([step]) => step),
  [0, -1, -3, -2, -1, 0],
  [0, 2, 4, 3, 2, 0],
  [0, 1, 4, 3, 1, 0],
  [0, 1, 3, 4, 3, 2],
];
/** Rhythms for the motif's six notes: a bar of 4/4, or a bar of 3/4. */
const INTRO_CELLS = {
  4: [MOTIF_CELL.map(([, beats]) => beats), [0.75, 0.25, 1.5, 0.5, 0.5, 0.5], [0.5, 0.5, 1, 0.5, 0.5, 1], [0.25, 0.25, 2, 0.5, 0.5, 0.5]],
  3: [[0.5, 0.5, 1, 0.5, 0.25, 0.25], [0.25, 0.25, 1.5, 0.5, 0.25, 0.25], [0.5, 0.25, 0.25, 1, 0.5, 0.5]],
};
/** The answer, a closing bar that lands on the tonic (or its octave), in degrees of the key. */
const INTRO_ANSWERS = {
  4: [
    [[4, 0.5], [3, 0.5], [2, 0.5], [1, 0.5], [0, 2]],
    [[2, 1], [1, 0.5], [-1, 0.5], [0, 2]],
    [[5, 0.5], [4, 0.5], [1, 1], [0, 2]],
    [[4, 1], [6, 0.5], [7, 2.5]],
    [[3, 0.5], [2, 0.5], [1, 0.5], [-1, 0.5], [0, 2]],
    [[6, 0.5], [4, 0.5], [6, 1], [7, 2]],
  ],
  3: [
    [[1, 0.5], [-1, 0.5], [0, 2]],
    [[2, 1], [1, 0.5], [0, 1.5]],
    [[4, 0.5], [6, 0.5], [7, 2]],
  ],
};
/** Cadencing progressions, one entry per bar, by mode and meter. Harmonic minor's V is major already. */
const INTRO_PROGRESSIONS = {
  major: { 4: ["I", ["V", "I"]], alt4: [[["I", "IV"], ["V", "I"]], [["I", "vi"], ["IV", "I"]], [["vi", "IV"], ["V", "I"]]], 3: [["I", "IV", ["V", "I"]], ["I", "vi", ["V", "I"]], ["I", "V", "I"]] },
  minor: { 4: ["i", ["V+", "i"]], alt4: [[["i", "VI"], ["V+", "i"]], [["i", "iv"], ["V+", "i"]], [["VI", "iv"], ["V+", "i"]]], 3: [["i", "iv", ["V+", "i"]], ["i", "VI", ["V+", "i"]], ["i", "VII", "i"]] },
  harmonic: { 4: ["i", ["V", "i"]], alt4: [[["i", "iv"], ["V", "i"]], [["i", "VI"], ["V", "i"]], [["iv", "VI"], ["V", "i"]]], 3: [["i", "iv", ["V", "i"]], ["i", "V", "i"], ["i", "VI", ["V", "i"]]] },
  dorian: { 4: ["i", ["IV", "i"]], alt4: [[["i", "VII"], ["IV", "i"]], [["i", "III"], ["IV", "i"]]], 3: [["i", "IV", "i"], ["i", "VII", ["IV", "i"]]] },
  mixolydian: { 4: ["I", ["VII", "I"]], alt4: [[["I", "IV"], ["VII", "I"]], [["I", "v"], ["IV", "I"]]], 3: [["I", "VII", "I"], ["I", "IV", ["VII", "I"]]] },
  lydian: { 4: ["I", ["II", "I"]], alt4: [[["I", "V"], ["II", "I"]], [["I", "vi"], ["II", "I"]]], 3: [["I", "II", "I"], ["I", "vi", ["II", "I"]]] },
  phrygian: { 4: ["i", ["II", "i"]], alt4: [[["i", "vii"], ["II", "i"]], [["i", "iv"], ["II", "i"]]], 3: [["i", "II", "i"], ["i", "iv", ["II", "i"]]] },
};
/** The styles that may take a waltz's three bars of 3/4, and how often a derived intro does. */
const INTRO_WALTZ_STYLES = new Set(["pizz", "carnival", "sparkle", "swell", "baroque", "bounce", "chime"]);
const INTRO_WALTZ_CHANCE = 0.3;

export const introTrack = (card) => `intro-${card}`;

/** The motif's bar and its answer (two bars of 4/4), or the motif, its sequence a step up and a close (3/4). */
function introMelody(r, bpb) {
  const anchor = r.pick([4, 4, 0, 2]);
  const contour = r.pick(INTRO_CONTOURS);
  const cell = r.pick(INTRO_CELLS[bpb]);
  const motif = contour.map((step, i) => [anchor + step, cell[i]]);
  const answer = r.pick(INTRO_ANSWERS[bpb]);
  if (bpb === 4) return [...motif, ...answer];
  const lift = r.pick([1, 2, -1]);
  const again = r.pick(INTRO_CELLS[3]);
  return [...motif, ...contour.map((step, i) => [anchor + lift + step, again[i]]), ...answer];
}

/** The beats of the voices in a melody, which must fill its bars exactly. */
const beatsOf = (notes) => notes.reduce((sum, [, beats]) => sum + beats, 0);

/** Every family of card intros, in INTRO_PALETTES order with plagiarized last (R5827000). */
export const INTRO_FAMILIES = Object.fromEntries(
  [humanFamily, felinorFamily, kyFamily, cnFamily, bookFamily, chaosFamily, aiFamily, pancakeFamily, fruitFamily, quickdrawFamily, jlockeedFamily, acclaimedFamily, droneFamily, weaponFamily, doctrineFamily, terminusFamily, starshipFamily, mindustrialFamily, tavernFamily, edmFamily, lofiFamily, epicFamily, unitFamily, spellFamily, fieldSpellFamily, trapFamily, fieldTrapFamily, ...[heistFamily, hymnFamily, workshopFamily, cosmosFamily, sanctumFamily, racketFamily, snareFamily, tripwireFamily], plagiarizedFamily].map((f) => [f.id, f]),
);

/** Everything an intro is built from: the derivation, with the card's own `tune` laid over it. */
export function introSpec(card) {
  const family = INTRO_FAMILIES[card.family];
  if (family === undefined) throw new Error(`intro ${card.card}: no family ${card.family}`);
  const seed = seedOf(`intro:${card.card}`);
  const r = rng(seed);
  const tune = card.tune ?? {};
  const base = family.paletteOf?.(card) ?? family.palette;
  const palette = { ...base };
  for (const [part, options] of Object.entries(base.alts ?? {})) palette[part] = r.pick(options);
  Object.assign(palette, tune.palette ?? {});
  const tonic = tune.tonic ?? r.pick(INTRO_TONICS);
  const setAt = Math.max(0, INTRO_SETS.indexOf(card.set));
  const preferred = palette.modes[setAt % palette.modes.length];
  const mode = tune.mode ?? (r.chance(0.65) ? preferred : r.pick(palette.modes));
  // A card that sets its own tempo sets its meter with it (4/4 unless it says otherwise).
  const waltz = INTRO_WALTZ_STYLES.has(palette.style) && r.chance(INTRO_WALTZ_CHANCE) && tune.bpm === undefined;
  const bpb = tune.beatsPerBar ?? (waltz ? 3 : 4);
  const bars = tune.bars ?? (bpb === 3 ? 3 : 2);
  const [lo, hi] = INTRO_FEELS[palette.feel];
  const span = lo + r.next() * (hi - lo);
  const bpm = tune.bpm ?? Math.round((bars * bpb * 60) / span);
  const derived = bpb === 4 || bpb === 3 ? introMelody(r, bpb) : null;
  const melodyNotes = tune.melody ?? derived;
  const progs = INTRO_PROGRESSIONS[mode];
  const prog = tune.prog ?? (bpb === 3 ? r.pick(progs[3]) : r.chance(0.4) ? progs[4] : r.pick(progs.alt4));
  const spec = {
    card, family: card.family, track: introTrack(card.card), seed, tune, limits: INTRO_LIMITS,
    palette, tonic, mode, bpm, bpb, bars, prog, melody: melodyNotes,
    mythic: card.rarity === "Mythic", glint: INTRO_SET_GLINT[card.set] ?? INTRO_SET_GLINT["Classic+"], extra: tune.extra ?? null,
  };
  const seconds = (bars * bpb * 60) / bpm;
  if (melodyNotes === null || Math.abs(beatsOf(melodyNotes) - bars * bpb) > 1e-9) throw new Error(`intro ${card.card}: its melody does not fill its ${bars} bars`);
  if (prog.length !== bars) throw new Error(`intro ${card.card}: its progression has ${prog.length} bars, not ${bars}`);
  if (seconds < INTRO_SPAN_S[0] - 1e-9 || seconds > INTRO_SPAN_S[1] + 1e-9) throw new Error(`intro ${card.card}: ${seconds.toFixed(2)} s is outside ${INTRO_SPAN_S.join("–")} s`);
  return spec;
}

/** An intro's score and ring-out: the family's build, held to the length limits (R5827000). */
export function cardIntro(card) {
  const s = introSpec(card);
  const { song } = INTRO_FAMILIES[card.family].build(s);
  if (song.id !== s.track) throw new Error(`intro ${card.card}: its build changed its id to ${song.id}`);
  if (song.parts.body.beats !== 0) throw new Error(`intro ${card.card}: its build left ${song.parts.body.beats} body beats`);
  song.post.fadeOutS = INTRO_FADE_S;
  song.post.loudnessOverFile = true;
  const seconds = (song.parts.intro.beats * 60) / song.bpm + INTRO_TAIL_S;
  if (!s.mythic && seconds > INTRO_LEGENDARY_MAX_S + 1e-9) throw new Error(`intro ${card.card}: ${seconds.toFixed(2)} s is over a Legendary's ${INTRO_LEGENDARY_MAX_S} s`);
  if (s.mythic && (seconds < INTRO_MYTHIC_MIN_S - 1e-9 || seconds > INTRO_MAX_S + 1e-9)) throw new Error(`intro ${card.card}: ${seconds.toFixed(2)} s is outside a Mythic's ${INTRO_MYTHIC_MIN_S}–${INTRO_MAX_S} s`);
  return { song, tail: INTRO_TAIL_S };
}

/** Catalog order: the set's place in the manifest, then the card id (INTRO_CARD_SETS). */
function byCatalogOrder(a, b) {
  const set = INTRO_CARD_SETS.indexOf(a.set) - INTRO_CARD_SETS.indexOf(b.set);
  if (set !== 0) return set;
  const x = a.card.split("-");
  const y = b.card.split("-");
  for (let i = 0; i < Math.max(x.length, y.length); i += 1) {
    if (i >= x.length) return -1;
    if (i >= y.length) return 1;
    if (x[i] === y[i]) continue;
    const nx = Number(x[i]);
    const ny = Number(y[i]);
    if (Number.isNaN(nx) && Number.isNaN(ny)) return 0;
    if (Number.isNaN(nx)) return 1;
    if (Number.isNaN(ny)) return -1;
    return nx - ny;
  }
  return 0;
}

/** Every card intro's row, filed under the family it names, in catalog order (R5827000). */
export const INTRO_CARDS = [humanCards, felinorCards, kyCards, cnCards, chaosCards, aiCards, pancakeCards, fruitCards, quickdrawCards, jlockeedCards, acclaimedCards, droneCards, weaponCards, doctrineCards, terminusCards, starshipCards, mindustrialCards, epicCards, unitCards, spellCards, fieldSpellCards, trapCards, fieldTrapCards, plagiarizedCards].flat().sort(byCatalogOrder);
for (const card of INTRO_CARDS) {
  if (!INTRO_CARD_SETS.includes(card.set)) throw new Error(`intro ${card.card}: no set ${card.set}`);
  if (INTRO_FAMILIES[card.family] === undefined) throw new Error(`intro ${card.card}: no family ${card.family}`);
}

/** Every card intro's track, in catalog order (R5827000). */
export const INTRO_TRACKS = INTRO_CARDS.map((card) => ({ id: introTrack(card.card), loop: false, build: () => cardIntro(card) }));
