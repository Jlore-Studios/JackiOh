// The cn family's card intros (R1352, R5827000, R5833001): pentatonic heterophony over
// opera percussion. One line in three voices, an erhu sliding in, a dizi gracing behind
// it and a koto doubling an octave below the beat, over a pipa tremolo, a bell drone and
// woodblocks rushing into cymbals. No timpani, cymbal-roll riser, brass, choir, orchestra
// hit or trombone anywhere, and no crash2: the cymbals are crash and splash.

import { DR, DRUMS, GM, KIT, bend, createSong, instrument, melodic, note, section } from "../../compose.mjs";
import { octaveFor } from "../gestures.mjs";
import { key, pitch, rng, seedOf } from "../../theory.mjs";
import { mythicBars, pickup } from "../gestures.mjs";

/** R5833001: the opening this family declares, woodblocks rushing into cymbals. */
export const CN_OPENING = "cn-percussion-accelerando";
/** R5833001: the ending this family declares, the erhu sliding down into a gong stroke. */
export const CN_ENDING = "cn-erhu-slide-gong";
/** R5833001: the accompaniment this family declares, one pentatonic line in several voices. */
export const CN_ACCOMPANIMENT = "cn-pentatonic-heterophony";

/**
 * R5833001: the accelerando's and the slide-and-gong's lengths in seconds (CLAUDE.md rule 9);
 * the gong then rings on to the next bar line (heldToBar, R631).
 */
export const CN_OPEN_S = 1.2;
export const CN_END_S = 1.2;

/** R5833001: the channels, one voice each. */
export const CN_CH = { erhu: 0, dizi: 1, koto: 2, pipa: 3, suona: 4, gong: 5 };

/**
 * R5833001: the General MIDI programs compose.mjs's table does not name (0-based), kept
 * local so the parallel parts need not touch that shared table: the koto for the glissando
 * voice and the shamisen standing in for the pipa.
 */
const KOTO = 107;
const SHAMISEN = 106;

/** R5833001: the pentatonic's degrees in a major key, and its five modes' final tones. */
const PENTA = [0, 1, 2, 4, 5];
const PENTA_MODES = ["gong", "shang", "jiao", "zhi", "yu"];
/** R5833001: the melody's rhythm templates, each one bar of 4/4 twice over. */
const RHYTHMS = [
  [1, 1, 1, 1, 1, 1, 1, 1],
  [2, 1, 1, 2, 1, 1],
  [1, 2, 1, 1, 1, 2],
  [1.5, 0.5, 1, 1, 2, 2],
];
/** R5833001: the erhu's slide into each note, in bend units over beats. */
const SLIDE_BEND = -2048;
const SLIDE_BEATS = 0.1;
/** R5833001: the dizi's lag behind the erhu and its grace note, in beats. */
const DIZI_LAG_BEATS = 0.125;
/** R5833001: the koto's lag behind the erhu, in beats. */
const KOTO_LAG_BEATS = 0.25;
/** R5833001: the pipa's tremolo step and the shortest note it tremolos on, in beats. */
const TREMOLO_STEP = 0.125;
const TREMOLO_MIN_BEATS = 1.5;
/** R5833001: the accelerando's first gap and shrink factor, and its smallest gap, in beats. */
const ACCEL_FIRST_GAP = 0.5;
const ACCEL_SHRINK = 0.75;
const ACCEL_MIN_GAP = 0.125;

/** R5833001: the seconds of the opening and the ending, in beats of the card's tempo. */
const beatsFor = (seconds, bpm) => Math.max(1, Math.round((seconds * bpm) / 60));

/** R5833001: a whole file's seconds, its ending `end` beats and a Mythic's preface counted, ring-out included. */
const fileSeconds = (s, open, end) =>
  ((open + (s.mythic ? mythicBars(s, open, end) * s.bpb : 0) + s.bars * s.bpb + end) * 60) / s.bpm + s.limits.tailS;

/**
 * R5833001, R631: the ending's length in beats, its `natural` beats held to the next bar line so
 * the music hands off on one, or cut back to the bar line before when holding would push the
 * file past its cap (a Legendary's INTRO_LEGENDARY_MAX_S, a Mythic's INTRO_MAX_S, its preface
 * counted for the ending it closes).
 */
function heldToBar(s, open, natural) {
  const up = natural + ((s.bpb - ((open + natural) % s.bpb)) % s.bpb);
  const cap = s.mythic ? s.limits.maxS : s.limits.legendaryMaxS;
  return up - s.bpb >= 1 && fileSeconds(s, open, up) > cap + 1e-9 ? up - s.bpb : up;
}

/** R5833001: the pentatonic's degree at index j, up and down the octaves. */
const ep = (j) => PENTA[((j % 5) + 5) % 5] + 7 * Math.floor(j / 5);

/**
 * R5833001: the family's own melody, a walk of -2 to +2 steps along the extended
 * pentatonic over one of four rhythm templates, forced onto the mode's final tone at the
 * close. Every degree stays in the pentatonic, so the erhu never leaves it.
 */
function ownMelody(s) {
  const tune = s.tune ?? {};
  const r = rng(seedOf(`cn:${s.card.card}:melody`));
  const penta = tune.penta ?? r.int(0, PENTA_MODES.length - 1);
  const final = PENTA[penta];
  const rhythm = r.pick(RHYTHMS);
  const notes = [];
  let j = 5 + penta;
  rhythm.forEach((beats, i) => {
    const last = i === rhythm.length - 1;
    const deg = last ? final + 7 * Math.round((ep(j) - final) / 7) : ep(j);
    notes.push([deg, beats]);
    j = Math.max(0, Math.min(13, j + r.int(-2, 2)));
  });
  return { melody: notes, penta, final };
}

/** R5833001: one erhu note, sliding in from below the pitch. */
function erhuNote(sec, t, beats, deg, octave, vel) {
  bend(sec, CN_CH.erhu, t, SLIDE_BEND);
  bend(sec, CN_CH.erhu, t + SLIDE_BEATS, 0);
  note(sec, CN_CH.erhu, t, beats * 0.95, melodic(sec, deg, t, octave), vel);
}

/**
 * R5833001: the body, one pentatonic line in three voices with a tremolo, a drone and
 * opera percussion. The dizi plays the line late with a grace note before long notes,
 * the koto later still with an octave doubling and a glissando bridging the bars, the
 * pipa tremolos on the long notes, and the gong bells drone the final tone with its fifth.
 */
function cnBody(sec, s, melody, final, octave, mythic) {
  melody.forEach(([deg, beats], i) => {
    const t = melody.slice(0, i).reduce((sum, [, b]) => sum + b, 0);
    erhuNote(sec, t, beats, deg, octave, 90);
    if (mythic) note(sec, CN_CH.suona, t, beats * 0.9, melodic(sec, deg, t, octave), 66);
    if (beats >= 1) note(sec, CN_CH.dizi, t, DIZI_LAG_BEATS, melodic(sec, deg + 1, t, octave), 70);
    note(sec, CN_CH.dizi, t + DIZI_LAG_BEATS, beats * 0.9, melodic(sec, deg, t + DIZI_LAG_BEATS, octave), 76);
    note(sec, CN_CH.koto, t + KOTO_LAG_BEATS, beats * 0.85, melodic(sec, deg, t + KOTO_LAG_BEATS, octave), 64);
    note(sec, CN_CH.koto, t + KOTO_LAG_BEATS, beats * 0.85, melodic(sec, deg, t + KOTO_LAG_BEATS, octave + 1), 56);
    if (beats >= TREMOLO_MIN_BEATS) {
      for (let u = 0; u < beats - 1e-9; u += TREMOLO_STEP) {
        note(sec, CN_CH.pipa, t + u, TREMOLO_STEP * 0.8, melodic(sec, deg, t, octave), 58);
      }
    }
  });
  // The glissando bridging the bars: four sixteenths running up the pentatonic.
  const j0 = 5 + PENTA.indexOf(((melody[0][0] % 7) + 7) % 7);
  for (let i = 1; i <= 4; i += 1) {
    note(sec, CN_CH.koto, s.bpb - 1 + (i - 1) * 0.25, 0.2, melodic(sec, ep(j0 + i), s.bpb - 1, octave), 56);
  }
  for (let bar = 0; bar < sec.bars; bar += 1) {
    note(sec, CN_CH.gong, bar * s.bpb, s.bpb - 0.1, pitch(sec.k, final, -1), 56);
    note(sec, CN_CH.gong, bar * s.bpb, s.bpb - 0.1, pitch(sec.k, final + 4, -1), 50);
  }
  note(sec, DRUMS, 0, 0.25, DR.crash, 60, { exact: true });
  for (let b = 0; b < sec.beats - 1e-9; b += 1) note(sec, DRUMS, b, 0.2, DR.blockHi, 44, { exact: true });
  note(sec, DRUMS, (sec.bars - 1) * s.bpb, 0.25, DR.splash, 50, { exact: true });
}

/** R5833001: the opening, a woodblock-and-cymbal accelerando with shrinking gaps. */
function cnAccelerando(song, openBeats) {
  const sec = pickup(song, openBeats, "V");
  let t = 0;
  let gap = ACCEL_FIRST_GAP;
  let i = 0;
  while (t < openBeats - 0.01) {
    note(sec, DRUMS, t, 0.2, i % 4 === 3 ? DR.crash : DR.blockHi, 56 + Math.min(24, i * 2), { exact: true });
    t += gap;
    gap = Math.max(ACCEL_MIN_GAP, gap * ACCEL_SHRINK);
    i += 1;
  }
}

/**
 * R5833001: a Mythic's preface of as many bars as hold its file past every Legendary's:
 * a gong roll swelling under the erhu sliding up the pentatonic.
 */
function cnPreface(song, s, bars, penta, octave) {
  const sec = section(song, "intro", bars, Array.from({ length: bars }, () => "I"));
  for (let b = 0; b < bars * s.bpb - 1e-9; b += 0.5) {
    note(sec, DRUMS, b, 0.2, DR.crash, 50 + (40 * b) / (bars * s.bpb), { exact: true });
  }
  note(sec, CN_CH.gong, 0, bars * s.bpb - 0.1, pitch(sec.k, PENTA[penta], -2), 60);
  for (let i = 0; i < bars * s.bpb; i += 1) {
    bend(sec, CN_CH.erhu, i, SLIDE_BEND);
    bend(sec, CN_CH.erhu, i + SLIDE_BEATS, 0);
    note(sec, CN_CH.erhu, i, 0.9, pitch(sec.k, ep(penta + i), octave - 1), 84);
  }
}

/**
 * R5833001: the ending, the erhu sliding down into the final tone, then a gong stroke
 * that is the only attack. A Mythic's gong is doubled. The slide keeps CN_END_S's timing
 * and the gong rings on to the bar line `held` beats in (R631).
 */
function cnEnding(song, s, penta, final, octave, held) {
  const e = Math.min(beatsFor(CN_END_S, song.bpm), held);
  const sec = pickup(song, held, "I");
  const upper = ep(5 + penta + 1);
  const home = final + 7 * Math.round((upper - final) / 7);
  note(sec, CN_CH.erhu, 0, e * 0.2, pitch(sec.k, upper, octave), 84);
  bend(sec, CN_CH.erhu, 0, 0);
  bend(sec, CN_CH.erhu, e * 0.2, SLIDE_BEND);
  note(sec, CN_CH.erhu, e * 0.2, e * 0.15, pitch(sec.k, home, octave), 88);
  bend(sec, CN_CH.erhu, e * 0.2, SLIDE_BEND);
  bend(sec, CN_CH.erhu, e * 0.2 + 0.15, 0);
  const gongAt = e * 0.35;
  note(sec, DRUMS, gongAt, 0.25, DR.crash, 92, { exact: true });
  note(sec, CN_CH.gong, gongAt, held - gongAt - 0.05, pitch(sec.k, final, -2), 80);
  if (s.mythic) {
    note(sec, DRUMS, gongAt + 0.25, 0.25, DR.splash, 80, { exact: true });
    note(sec, CN_CH.gong, gongAt + 0.25, held - gongAt - 0.3, pitch(sec.k, final + 4, -2), 70);
  }
}

/** R5833001: a CN intro, one pentatonic line in several voices over opera percussion. */
export function cnBuild(s) {
  if (s.bpb !== 4) throw new Error(`intro ${s.card.card}: the cn family plays in 4, not ${s.bpb}`);
  const song = createSong({ id: s.track, bpm: s.bpm, beatsPerBar: s.bpb, key: key(s.tonic, "major") });
  song.reverb = s.mythic ? { room: 0.7, damp: 0.4, width: 1, level: 0.55 } : { room: 0.62, damp: 0.45, width: 1, level: 0.45 };
  instrument(song, CN_CH.erhu, s.palette.lead, { volume: 96, pan: 62, reverb: 45 });
  instrument(song, CN_CH.dizi, s.palette.second, { volume: 78, pan: 44, reverb: 50 });
  instrument(song, CN_CH.koto, KOTO, { volume: 72, pan: 80, reverb: 55 });
  instrument(song, CN_CH.pipa, SHAMISEN, { volume: 66, pan: 56, reverb: 40 });
  if (s.mythic) instrument(song, CN_CH.suona, GM.oboe, { volume: 70, pan: 70, reverb: 45 });
  instrument(song, CN_CH.gong, s.palette.bass, { volume: 80, pan: 64, reverb: 60 });
  instrument(song, DRUMS, KIT.standard, { volume: 78, reverb: 35 });

  const openBeats = beatsFor(CN_OPEN_S, s.bpm);
  const endBeats = heldToBar(s, openBeats, beatsFor(CN_END_S, s.bpm));
  cnAccelerando(song, openBeats);
  const { melody, penta, final } = s.tune.melody !== undefined
    ? { melody: s.tune.melody, penta: s.tune.penta ?? 2, final: PENTA[s.tune.penta ?? 2] }
    : ownMelody(s);
  const octave = octaveFor(song.key, melody, s.palette.center);
  if (s.mythic) cnPreface(song, s, mythicBars(s, openBeats, endBeats), penta, octave);
  const sec = section(song, "intro", s.bars, Array.from({ length: s.bars }, () => "I"));
  cnBody(sec, s, melody, final, octave, s.mythic);
  cnEnding(song, s, penta, final, octave, endBeats);
  return { song };
}

export const FAMILY = {
  id: "cn",
  palette: { lead: GM.violin, second: GM.flute, bass: GM.bells, color: SHAMISEN, style: "cn-hetero", modes: ["major"], feel: "mid", center: 72 },
  descriptors: { opening: CN_OPENING, ending: CN_ENDING, accompaniment: CN_ACCOMPANIMENT, meters: [4], forces: "erhu, dizi, koto, pipa and opera percussion" },
  build: cnBuild,
};
