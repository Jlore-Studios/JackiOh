// The chaos family's card intros (R1352, R5827000, R5832004).
// ../README.md says who owns this file.
//
// An out-of-tune 5/4 calliope, not a fanfare (R5832004): a xylophone tuning up against
// itself for the opening, a wobbly march a beat short of steady under the lead (the
// fourth beat of every other bar gone, the xylophone doubling the tune a breath sharp),
// and an ending that falls apart. No timpani, cymbal riser, brass, choir or orchestra
// hit anywhere, and the motif is never played: the lead lurches in fifths and wrong
// notes, so it steps out none of INTRO_CONTOURS.

import { DR, DRUMS, GM, KIT, bass, bend, createSong, drums, instrument, line, melodic, note, section } from "../../compose.mjs";
import { key, pitch } from "../../theory.mjs";
import { glintRun, lastBarOf, mythicBars, octaveFor, pickup } from "../gestures.mjs";

/** R5832004: the opening this family declares, the calliope tuning up against itself. */
export const CHAOS_OPENING = "calliope-tune-up";
/** R5832004: the ending this family declares, the band falling apart on the tonic. */
export const CHAOS_ENDING = "fall-apart";
/** R5832004: the accompaniment this family declares, a wobbly march missing its fourth beat. */
export const CHAOS_ACCOMPANIMENT = "wobbly-march";
/** R5832004: the tune-up's length in beats (the opening, before the body). */
export const CHAOS_OPEN_BEATS = 2;
/** R5832004: the fall-apart's length in beats (the ending, after the body or a Mythic's march). */
export const CHAOS_END_BEATS = 3;
/** R5832004: the meter every chaos intro plays in (the wobble is written in five). */
export const CHAOS_BEATS_PER_BAR = 5;
/** R5832004: the channels, past the drums. */
export const CHAOS_CH = { lead: 0, xylophone: 1, bass: 2, glock: 3, glint: 6 };

/** R5832004: how sharp the xylophone doubles the lead, in bend units (about thirty cents). */
const CHAOS_SHARP_BEND = 1200;
/** R5832004: the tuba's wobble: beat, tone, beats and scale, the fourth beat of the bar gone. */
const CHAOS_TUBA = [[0, "R", 0.9, 1], [2, "5", 0.9, 0.8], [3, "R", 0.45, 0.9], [4, "5", 0.45, 0.8]];
/** R5832004: the set's glint into the cadence: its notes, and where its sweep starts in the last bar. */
const CHAOS_GLINT_NOTES = 5;
const CHAOS_GLINT_LEAD_BEATS = 0.625;
const CHAOS_GLINT_CENTER = 70;
/** R5832004: the fall-apart's held beats, its descending bend's steps, and the wrong note's degree. */
const CHAOS_HOLD_BEATS = 2;
const CHAOS_DROOP_STEPS = 8;
const CHAOS_WRONG_DEGREE = 1;

/** R5832004: the opening: the xylophone's tonic, its semitone up, its tonic, over a snare drag. */
function tuneUp(song) {
  const sec = pickup(song, CHAOS_OPEN_BEATS, "V");
  const tonic = pitch(sec.k, 0, 0);
  note(sec, CHAOS_CH.xylophone, 0, 0.2, tonic, 64, { exact: true });
  note(sec, CHAOS_CH.xylophone, 0.25, 0.2, tonic + 1, 64, { exact: true });
  note(sec, CHAOS_CH.xylophone, 0.5, 0.2, tonic, 64, { exact: true });
  for (let t = 0; t < CHAOS_OPEN_BEATS - 1e-9; t += 0.25) {
    note(sec, DRUMS, t, 0.2, DR.snare, 40 + (30 * t) / CHAOS_OPEN_BEATS, { exact: true });
  }
}

/** R5832004: the wobble under the lead: the tuba's lurch, the xylophone doubling sharp, kick and snare. */
function wobbleMarch(sec, s) {
  bass(sec, { ch: CHAOS_CH.bass, pattern: CHAOS_TUBA, vel: 78 });
  let t = 0;
  for (const [degree, length] of s.melody) {
    if (degree !== null) {
      note(sec, CHAOS_CH.xylophone, t, length * 0.9, melodic(sec, degree, t, s.leadOctave), 52);
      bend(sec, CHAOS_CH.xylophone, t, CHAOS_SHARP_BEND);
    }
    t += length;
  }
  bend(sec, CHAOS_CH.xylophone, sec.beats, 0);
  drums(sec, { pattern: [[0, DR.kick, 88], [2, DR.snare, 72], [3, DR.kick, 84]] });
}

/** R5832004: the set's glint, swept up the chord the cadence leaves, five notes of `s.glint`. */
function chaosGlint(sec) {
  glintRun(sec, CHAOS_CH.glint, lastBarOf(sec) - CHAOS_GLINT_LEAD_BEATS, { count: CHAOS_GLINT_NOTES, center: CHAOS_GLINT_CENTER, vel: 46 });
}

/** The first `beats` beats of a melody, cycled from its start, for a Mythic's march. */
function restateMelody(melody, beats) {
  const out = [];
  let total = 0;
  while (total < beats - 1e-9) {
    for (const [degree, length] of melody) {
      if (total >= beats - 1e-9) break;
      const take = Math.min(length, beats - total);
      out.push([degree, take]);
      total += take;
    }
  }
  return out;
}

/**
 * R5832004: a Mythic's growth: it marches twice more. As many extra bars as hold its file
 * to the limits' Mythic minimum, the tuba's wobble under the lead again, the second pass
 * quieter, before the same fall-apart. Bigger by collapsing twice, not an orchestra.
 */
function chaosMarch(song, s, bars) {
  const sec = section(song, "intro", bars, s.prog);
  const notes = restateMelody(s.melody, bars * s.bpb);
  line(sec, { ch: CHAOS_CH.lead, notes, octave: s.leadOctave, vel: 92 });
  let t = 0;
  for (const [degree, length] of notes) {
    if (degree !== null) {
      note(sec, CHAOS_CH.xylophone, t, length * 0.9, melodic(sec, degree, t, s.leadOctave), 44);
      bend(sec, CHAOS_CH.xylophone, t, CHAOS_SHARP_BEND);
    }
    t += length;
  }
  bend(sec, CHAOS_CH.xylophone, sec.beats, 0);
  bass(sec, { ch: CHAOS_CH.bass, pattern: CHAOS_TUBA, vel: 70 });
  drums(sec, { pattern: [[0, DR.kick, 80], [2, DR.snare, 64], [3, DR.kick, 76]] });
}

/** R5832004: the ending: the tonic held and sagging flat, the tuba's low fifth, one soft wrong note. */
function fallApart(song, s) {
  const sec = pickup(song, CHAOS_END_BEATS, "I");
  const hold = CHAOS_HOLD_BEATS - 0.05;
  note(sec, CHAOS_CH.lead, 0, hold, pitch(sec.k, s.melody[s.melody.length - 1][0], s.leadOctave), 88, { exact: true });
  for (let i = 0; i <= CHAOS_DROOP_STEPS; i += 1) {
    bend(sec, CHAOS_CH.lead, (hold * i) / CHAOS_DROOP_STEPS, (-4096 * i) / CHAOS_DROOP_STEPS);
  }
  bend(sec, CHAOS_CH.lead, CHAOS_END_BEATS, 0);
  note(sec, CHAOS_CH.bass, CHAOS_HOLD_BEATS, 0.9, pitch(sec.k, 4, -2), 70, { exact: true });
  note(sec, CHAOS_CH.glock, CHAOS_HOLD_BEATS, 0.7, pitch(sec.k, CHAOS_WRONG_DEGREE, 1), 44, { exact: true });
}

/** A chaos intro: the tune-up, the wobbly march under the lead, a Mythic's double collapse, the fall-apart (R5832004). */
export function chaosBuild(s) {
  if (s.bpb !== CHAOS_BEATS_PER_BAR) throw new Error(`intro ${s.card.card}: the chaos family plays in ${CHAOS_BEATS_PER_BAR}, not ${s.bpb}`);
  const song = createSong({ id: s.track, bpm: s.bpm, beatsPerBar: s.bpb, key: key(s.tonic, s.mode) });
  song.reverb = { room: 0.72, damp: 0.38, width: 1, level: 0.58 };
  s.leadOctave = octaveFor(song.key, s.melody, s.palette.center);
  instrument(song, CHAOS_CH.lead, s.palette.lead, { volume: 100, pan: 62, reverb: 55 });
  instrument(song, CHAOS_CH.xylophone, s.palette.second, { volume: 80, pan: 50, reverb: 60 });
  instrument(song, CHAOS_CH.bass, s.palette.bass, { volume: 86, pan: 64, reverb: 35 });
  instrument(song, CHAOS_CH.glock, s.palette.color, { volume: 76, pan: 84, reverb: 65 });
  instrument(song, CHAOS_CH.glint, s.glint, { volume: 66, pan: 30, reverb: 70 });
  instrument(song, DRUMS, KIT.standard, { volume: 84, reverb: 45 });

  tuneUp(song);
  const sec = section(song, "intro", s.bars, s.prog);
  line(sec, { ch: CHAOS_CH.lead, notes: s.melody, octave: s.leadOctave, vel: 90 });
  wobbleMarch(sec, s);
  chaosGlint(sec);
  if (s.mythic) chaosMarch(song, s, mythicBars(s, CHAOS_OPEN_BEATS, CHAOS_END_BEATS));
  fallApart(song, s);
  return { song };
}

export const FAMILY = {
  id: "chaos",
  palette: { lead: GM.calliope, second: GM.xylophone, bass: GM.tuba, color: GM.glock, style: "wobble", modes: ["harmonic", "mixolydian"], feel: "fast", center: 74 },
  descriptors: { opening: CHAOS_OPENING, ending: CHAOS_ENDING, accompaniment: CHAOS_ACCOMPANIMENT, meters: [CHAOS_BEATS_PER_BAR], forces: "out-of-tune fairground" },
  build: chaosBuild,
};
