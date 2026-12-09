// The felinor family's card intros (R1352, R5827000, R5832001): a sneaking pizzicato. ../README.md says who owns this file.

import { DR, DRUMS, GM, KIT, bass, comp, createSong, drums, instrument, line, note, section } from "../../compose.mjs";
import { key, pitch } from "../../theory.mjs";
import { glintRun, holdCadence, lastBarOf, mythicBars, octaveFor, pickup } from "../gestures.mjs";

/** R5832001: the opening. */
export const FELINOR_OPENING = "pizz-sneak-in";
/** R5832001: the ending. */
export const FELINOR_ENDING = "cheeky-tag";
/** R5832001: the accompaniment. */
export const FELINOR_ACCOMPANIMENT = "sneak-and-pounce";
/** R5832001: the sneak-in's length in beats. */
export const FELINOR_OPEN_BEATS = 1;
/** R5832001: the meter. */
export const FELINOR_BEATS_PER_BAR = 4;
/** R5832001, R631: the tag's length in beats, filling the bar. */
export const FELINOR_END_BEATS = FELINOR_BEATS_PER_BAR - (FELINOR_OPEN_BEATS % FELINOR_BEATS_PER_BAR) || FELINOR_BEATS_PER_BAR;
/** R5832001: the channels. */
export const FELINOR_CH = { lead: 0, violin: 1, bass: 2, glock: 3, glint: 6 };

/** R5832001: the sneak-in, as [degree, beats]. */
const FELINOR_SNEAK = [[4, 0.25], [2, 0.25], [0, 0.5]];
/** R5832001: the set's glint. */
const FELINOR_GLINT_NOTES = 5;
const FELINOR_GLINT_LEAD_BEATS = 0.625;
const FELINOR_GLINT_CENTER = 70;
/** R5832001: the cheeky tag. */
const FELINOR_TAG = [[0, 0.5], [2, 0.5]];
const FELINOR_TAG_AT = 0.5;

/** The opening: a pizzicato fragment and a triangle. */
function sneakIn(song, s) {
  const sec = pickup(song, FELINOR_OPEN_BEATS, "V");
  line(sec, { ch: FELINOR_CH.lead, notes: FELINOR_SNEAK, octave: s.leadOctave, vel: 70 });
  note(sec, DRUMS, 0, 0.25, DR.triOpen, 46, { exact: true });
}

/** The sneak under the lead. */
function sneakBody(sec) {
  const last = lastBarOf(sec);
  comp(sec, { ch: FELINOR_CH.violin, hits: [[1, 0.3, 0.8], [3, 0.3, 0.7]], center: 62, vel: 50, until: last });
  holdCadence(sec, FELINOR_CH.violin, 62, 46);
  bass(sec, {
    ch: FELINOR_CH.bass,
    pattern: [[0, "R", 0.45, 1], [0.5, "5", 0.45, 0.8], [1, "8", 0.45, 0.85], [1.5, "5", 0.45, 0.8], [2, "R", 0.45, 0.95], [2.5, "5", 0.45, 0.8], [3, "8", 0.45, 0.85], [3.5, "5", 0.45, 0.75]],
    vel: 70,
  });
  drums(sec, { pattern: [[0.5, DR.claves, 26], [1.5, DR.claves, 22], [2.5, DR.claves, 26], [3.5, DR.claves, 22]] });
}

/** The set's glint into the cadence. */
function felinorGlint(sec) {
  glintRun(sec, FELINOR_CH.glint, lastBarOf(sec) - FELINOR_GLINT_LEAD_BEATS, { count: FELINOR_GLINT_NOTES, center: FELINOR_GLINT_CENTER, vel: 46 });
}

/** A melody's first `beats` beats, cycled. */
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

/** A Mythic's growth: extra bars restating the tune a third higher. */
function felinorRestatement(song, s, bars) {
  const sec = section(song, "intro", bars, s.prog);
  const notes = restateMelody(s.melody, bars * s.bpb).map(([degree, length]) => [degree + 3, length]);
  note(sec, FELINOR_CH.lead, 0, 0.2, pitch(sec.k, notes[0][0], s.leadOctave + 1), 72, { exact: true });
  line(sec, { ch: FELINOR_CH.lead, notes, octave: s.leadOctave, vel: 96 });
  line(sec, { ch: FELINOR_CH.glock, notes, octave: s.leadOctave + 1, vel: 56 });
  sneakBody(sec);
}

/** The ending: the tonic held under a glockenspiel tag. */
function cheekyTag(song, s) {
  const sec = pickup(song, FELINOR_END_BEATS, "I");
  const hold = FELINOR_END_BEATS - 0.05;
  note(sec, FELINOR_CH.lead, 0, hold, pitch(sec.k, s.melody[s.melody.length - 1][0], s.leadOctave), 90, { exact: true });
  let t = FELINOR_TAG_AT;
  for (const [degree, length] of FELINOR_TAG) {
    note(sec, FELINOR_CH.glock, t, length * 0.9, pitch(sec.k, degree, 1), 60, { exact: true });
    t += length;
  }
}

/** R5832001: builds a felinor intro. */
export function felinorBuild(s) {
  if (s.bpb !== FELINOR_BEATS_PER_BAR) throw new Error(`intro ${s.card.card}: the felinor family plays in ${FELINOR_BEATS_PER_BAR}, not ${s.bpb}`);
  const song = createSong({ id: s.track, bpm: s.bpm, beatsPerBar: s.bpb, key: key(s.tonic, s.mode) });
  song.reverb = { room: 0.72, damp: 0.38, width: 1, level: 0.58 };
  s.leadOctave = octaveFor(song.key, s.melody, s.palette.center);
  instrument(song, FELINOR_CH.lead, s.palette.lead, { volume: 100, pan: 62, reverb: 55 });
  instrument(song, FELINOR_CH.violin, s.palette.second, { volume: 80, pan: 50, reverb: 60 });
  instrument(song, FELINOR_CH.bass, s.palette.bass, { volume: 86, pan: 64, reverb: 35 });
  instrument(song, FELINOR_CH.glock, s.palette.color, { volume: 76, pan: 84, reverb: 65 });
  instrument(song, FELINOR_CH.glint, s.glint, { volume: 66, pan: 30, reverb: 70 });
  instrument(song, DRUMS, KIT.brush, { volume: 84, reverb: 45 });

  sneakIn(song, s);
  const sec = section(song, "intro", s.bars, s.prog);
  line(sec, { ch: FELINOR_CH.lead, notes: s.melody, octave: s.leadOctave, vel: 90 });
  sneakBody(sec);
  felinorGlint(sec);
  if (s.mythic) felinorRestatement(song, s, mythicBars(s, FELINOR_OPEN_BEATS, FELINOR_END_BEATS));
  cheekyTag(song, s);
  return { song };
}

export const FAMILY = {
  id: "felinor",
  palette: { lead: GM.pizz, second: GM.violin, bass: GM.pizz, color: GM.glock, style: "sneak", modes: ["dorian", "major", "harmonic"], feel: "fast", center: 69 },
  descriptors: { opening: FELINOR_OPENING, ending: FELINOR_ENDING, accompaniment: FELINOR_ACCOMPANIMENT, meters: [FELINOR_BEATS_PER_BAR], forces: "pizzicato strings" },
  build: felinorBuild,
};
