// The pancake family's card intros (R1352, R5827000, R5832002): a diner swing. ../README.md says who owns this file.

import { DR, DRUMS, GM, KIT, bass, comp, createSong, drums, instrument, line, note, section } from "../../compose.mjs";
import { key, pitch } from "../../theory.mjs";
import { glintRun, holdCadence, lastBarOf, mythicBars, octaveFor, pickup } from "../gestures.mjs";

/** R5832002: the opening. */
export const PANCAKE_OPENING = "brass-diner-hit";
/** R5832002: the ending. */
export const PANCAKE_ENDING = "shout-hold";
/** R5832002: the accompaniment. */
export const PANCAKE_ACCOMPANIMENT = "diner-swing";
/** R5832002: the diner hit's length in beats. */
export const PANCAKE_OPEN_BEATS = 1;
/** R5832002: the meter. */
export const PANCAKE_BEATS_PER_BAR = 4;
/** R5832002, R631: the shout hold's length in beats, filling the bar. */
export const PANCAKE_END_BEATS = PANCAKE_BEATS_PER_BAR - (PANCAKE_OPEN_BEATS % PANCAKE_BEATS_PER_BAR) || PANCAKE_BEATS_PER_BAR;
/** R5832002: the channels. */
export const PANCAKE_CH = { lead: 0, brass: 1, bass: 2, glock: 3, glint: 6 };

/** R5832002: the snare shake. */
const PANCAKE_SHAKE = [0, 0.25, 0.5, 0.75];
/** R5832002: the set's glint. */
const PANCAKE_GLINT_NOTES = 5;
const PANCAKE_GLINT_LEAD_BEATS = 0.625;
const PANCAKE_GLINT_CENTER = 70;
/** R5832002: the shout's scale tag. */
const PANCAKE_TAG = [0, 1, 2, 3, 4];
const PANCAKE_TAG_STEP = 0.5;
const PANCAKE_TAG_AT = 0.5;

/** The opening: a brass stab, a snare shake and a crash. */
function dinerHit(song) {
  const sec = pickup(song, PANCAKE_OPEN_BEATS, "V");
  comp(sec, { ch: PANCAKE_CH.brass, hits: [[0, 0.5, 1]], center: 60, vel: 80 });
  PANCAKE_SHAKE.forEach((t, i) => note(sec, DRUMS, t, 0.2, DR.snare, 70 + i * 5, { exact: true }));
  note(sec, DRUMS, 0, 0.25, DR.crash, 70, { exact: true });
}

/** The swing under the lead. */
function dinerSwing(sec, s) {
  const last = lastBarOf(sec);
  comp(sec, { ch: PANCAKE_CH.brass, hits: [[0, 0.3, 1], [0.75, 0.25, 0.6], [1.5, 0.3, 0.8]], center: 62, vel: 60, until: last });
  holdCadence(sec, PANCAKE_CH.brass, 62, 64);
  bass(sec, { ch: PANCAKE_CH.bass, pattern: [[0, "R", 0.9, 1], [2, "5", 0.9, 0.85]], vel: 76 });
  drums(sec, { pattern: [[0, DR.ride, 52], [1, DR.ride, 46], [1.5, DR.ride, 44], [2, DR.ride, 52], [3, DR.ride, 46]] });
  line(sec, { ch: PANCAKE_CH.glock, notes: s.melody, octave: s.leadOctave + 1, vel: 44 });
}

/** The set's glint into the cadence. */
function pancakeGlint(sec) {
  glintRun(sec, PANCAKE_CH.glint, lastBarOf(sec) - PANCAKE_GLINT_LEAD_BEATS, { count: PANCAKE_GLINT_NOTES, center: PANCAKE_GLINT_CENTER, vel: 46 });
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

/** A Mythic's growth: extra bars restating the tune louder. */
function pancakeChorus(song, s, bars) {
  const sec = section(song, "intro", bars, s.prog);
  const notes = restateMelody(s.melody, bars * s.bpb);
  line(sec, { ch: PANCAKE_CH.lead, notes, octave: s.leadOctave, vel: 98 });
  comp(sec, { ch: PANCAKE_CH.brass, hits: [[0, 0.4, 1], [1, 0.3, 0.8], [2, 0.4, 0.9], [3, 0.3, 0.8]], center: 62, vel: 68 });
  holdCadence(sec, PANCAKE_CH.brass, 62, 68);
  bass(sec, { ch: PANCAKE_CH.bass, pattern: [[0, "R", 0.9, 1], [2, "5", 0.9, 0.85]], vel: 80 });
  line(sec, { ch: PANCAKE_CH.glock, notes, octave: s.leadOctave + 1, vel: 52 });
}

/** The ending: the band on the tonic, a glock scale tag. */
function shoutHold(song, s) {
  const sec = pickup(song, PANCAKE_END_BEATS, "I");
  const hold = PANCAKE_END_BEATS - 0.05;
  note(sec, PANCAKE_CH.lead, 0, hold, pitch(sec.k, s.melody[s.melody.length - 1][0], s.leadOctave), 96, { exact: true });
  comp(sec, { ch: PANCAKE_CH.brass, hits: [[0, hold, 1]], center: 60, vel: 76 });
  bass(sec, { ch: PANCAKE_CH.bass, pattern: [[0, "R", hold, 1]], vel: 82 });
  PANCAKE_TAG.forEach((degree, i) => note(sec, PANCAKE_CH.glock, PANCAKE_TAG_AT + i * PANCAKE_TAG_STEP, PANCAKE_TAG_STEP * 0.8, pitch(sec.k, degree, 1), 62, { exact: true }));
}

/** R5832002: builds a pancake intro. */
export function pancakeBuild(s) {
  if (s.bpb !== PANCAKE_BEATS_PER_BAR) throw new Error(`intro ${s.card.card}: the pancake family plays in ${PANCAKE_BEATS_PER_BAR}, not ${s.bpb}`);
  const song = createSong({ id: s.track, bpm: s.bpm, beatsPerBar: s.bpb, key: key(s.tonic, s.mode), swing: 0.06 });
  song.reverb = { room: 0.72, damp: 0.38, width: 1, level: 0.58 };
  s.leadOctave = octaveFor(song.key, s.melody, s.palette.center);
  instrument(song, PANCAKE_CH.lead, s.palette.lead, { volume: 100, pan: 62, reverb: 55 });
  instrument(song, PANCAKE_CH.brass, s.palette.second, { volume: 80, pan: 50, reverb: 60 });
  instrument(song, PANCAKE_CH.bass, s.palette.bass, { volume: 86, pan: 64, reverb: 35 });
  instrument(song, PANCAKE_CH.glock, s.palette.color, { volume: 76, pan: 84, reverb: 65 });
  instrument(song, PANCAKE_CH.glint, s.glint, { volume: 66, pan: 30, reverb: 70 });
  instrument(song, DRUMS, KIT.jazz, { volume: 84, reverb: 45 });

  dinerHit(song);
  const sec = section(song, "intro", s.bars, s.prog);
  line(sec, { ch: PANCAKE_CH.lead, notes: s.melody, octave: s.leadOctave, vel: 90 });
  dinerSwing(sec, s);
  pancakeGlint(sec);
  if (s.mythic) pancakeChorus(song, s, mythicBars(s, PANCAKE_OPEN_BEATS, PANCAKE_END_BEATS));
  shoutHold(song, s);
  return { song };
}

export const FAMILY = {
  id: "pancake",
  palette: {
    lead: GM.trumpet, second: GM.brass, bass: GM.tuba, color: GM.glock, style: "diner", modes: ["major", "lydian", "mixolydian"], feel: "mid", center: 70,
  },
  descriptors: { opening: PANCAKE_OPENING, ending: PANCAKE_ENDING, accompaniment: PANCAKE_ACCOMPANIMENT, meters: [PANCAKE_BEATS_PER_BAR], forces: "brass band" },
  build: pancakeBuild,
};
