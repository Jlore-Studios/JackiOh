// The fruit family's card intros (R1352, R5827000, R5832003): a calypso. ../README.md says who owns this file.

import { DR, DRUMS, GM, KIT, bass, chordAt, createSong, drums, instrument, line, melodic, note, section } from "../../compose.mjs";
import { key, pitch } from "../../theory.mjs";
import { glintRun, holdCadence, lastBarOf, mythicBars, octaveFor, pickup } from "../gestures.mjs";

/** R5832003: the opening. */
export const FRUIT_OPENING = "marimba-roll-in";
/** R5832003: the ending. */
export const FRUIT_ENDING = "sunset-ring";
/** R5832003: the accompaniment. */
export const FRUIT_ACCOMPANIMENT = "calypso";
/** R5832003: the sunrise roll's length in beats. */
export const FRUIT_OPEN_BEATS = 2;
/** R5832003: the meter. */
export const FRUIT_BEATS_PER_BAR = 4;
/** R5832003, R631: the sunset ring's length in beats, filling the bar. */
export const FRUIT_END_BEATS = FRUIT_BEATS_PER_BAR - (FRUIT_OPEN_BEATS % FRUIT_BEATS_PER_BAR) || FRUIT_BEATS_PER_BAR;
/** R5832003: the channels. */
export const FRUIT_CH = { lead: 0, kalimba: 1, bass: 2, vibes: 3, glint: 6 };

/** R5832003: the sunrise roll. */
const FRUIT_ROLL_STEP = 0.25;
const FRUIT_ROLL_NOTES = 8;
/** R5832003: the kalimba's off-beats and degrees. */
const FRUIT_OFFBEATS = [1, 3];
const FRUIT_SWAY = [4, 2];
/** R5832003: the set's glint. */
const FRUIT_GLINT_NOTES = 5;
const FRUIT_GLINT_LEAD_BEATS = 0.625;
const FRUIT_GLINT_CENTER = 70;
/** R5832003: the sunset's kalimba third. */
const FRUIT_TAG = [[0, 0.5], [2, 0.5]];
const FRUIT_TAG_AT = 1;

/** The opening: a marimba roll over shaker and conga. */
function sunriseRoll(song, s) {
  const sec = pickup(song, FRUIT_OPEN_BEATS, "V");
  for (let i = 0; i < FRUIT_ROLL_NOTES; i += 1) {
    note(sec, FRUIT_CH.lead, i * FRUIT_ROLL_STEP, FRUIT_ROLL_STEP * 0.8, pitch(sec.k, 0, s.leadOctave), 56, { exact: true });
  }
  note(sec, DRUMS, 0, 0.25, DR.shaker, 36, { exact: true });
  note(sec, DRUMS, 0.5, 0.25, DR.congaHi, 44, { exact: true });
  note(sec, DRUMS, 1, 0.25, DR.shaker, 36, { exact: true });
  note(sec, DRUMS, 1.5, 0.25, DR.congaMute, 42, { exact: true });
}

/** The calypso under the lead. */
function calypsoBody(sec) {
  const last = lastBarOf(sec);
  for (let bar = 0; bar < sec.bars; bar += 1) {
    FRUIT_OFFBEATS.forEach((beat, i) => {
      const t = bar * sec.song.beatsPerBar + beat;
      if (t >= last - 1e-9) return;
      note(sec, FRUIT_CH.kalimba, t, 0.4, melodic(sec, chordAt(sec, t).root + FRUIT_SWAY[(bar + i) % FRUIT_SWAY.length], t, 0), 50);
    });
  }
  holdCadence(sec, FRUIT_CH.kalimba, 64, 44);
  bass(sec, { ch: FRUIT_CH.bass, pattern: [[0, "R", 0.45, 1], [0.75, "5", 0.4, 0.8], [1.5, "R", 0.45, 0.9], [2.5, "5", 0.4, 0.8], [3, "R", 0.45, 0.85]], vel: 70 });
  drums(sec, {
    pattern: [[0, DR.bongoLo, 58], [0.5, DR.shaker, 32], [1, DR.congaHi, 48], [1.5, DR.shaker, 30], [2, DR.bongoLo, 56], [2.5, DR.congaMute, 40], [3, DR.congaHi, 48], [3.5, DR.shaker, 32]],
  });
}

/** The set's glint into the cadence. */
function fruitGlint(sec) {
  glintRun(sec, FRUIT_CH.glint, lastBarOf(sec) - FRUIT_GLINT_LEAD_BEATS, { count: FRUIT_GLINT_NOTES, center: FRUIT_GLINT_CENTER, vel: 46 });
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

/** A Mythic's growth: extra bars restating the tune, vibes doubling it. */
function fruitRestatement(song, s, bars) {
  const sec = section(song, "intro", bars, s.prog);
  const notes = restateMelody(s.melody, bars * s.bpb);
  line(sec, { ch: FRUIT_CH.lead, notes, octave: s.leadOctave, vel: 96 });
  line(sec, { ch: FRUIT_CH.vibes, notes, octave: s.leadOctave, vel: 58 });
  calypsoBody(sec);
}

/** The ending: the tonic rung, the kalimba's third over it. */
function sunsetRing(song, s) {
  const sec = pickup(song, FRUIT_END_BEATS, "I");
  const hold = FRUIT_END_BEATS - 0.05;
  note(sec, FRUIT_CH.lead, 0, hold, pitch(sec.k, s.melody[s.melody.length - 1][0], s.leadOctave), 92, { exact: true });
  note(sec, FRUIT_CH.vibes, 0, hold, pitch(sec.k, s.melody[s.melody.length - 1][0], s.leadOctave), 70, { exact: true });
  let t = FRUIT_TAG_AT;
  for (const [degree, length] of FRUIT_TAG) {
    note(sec, FRUIT_CH.kalimba, t, length * 0.9, pitch(sec.k, degree, 1), 58, { exact: true });
    t += length;
  }
}

/** R5832003: builds a fruit intro. */
export function fruitBuild(s) {
  if (s.bpb !== FRUIT_BEATS_PER_BAR) throw new Error(`intro ${s.card.card}: the fruit family plays in ${FRUIT_BEATS_PER_BAR}, not ${s.bpb}`);
  const song = createSong({ id: s.track, bpm: s.bpm, beatsPerBar: s.bpb, key: key(s.tonic, s.mode) });
  song.reverb = { room: 0.72, damp: 0.38, width: 1, level: 0.58 };
  s.leadOctave = octaveFor(song.key, s.melody, s.palette.center);
  instrument(song, FRUIT_CH.lead, s.palette.lead, { volume: 100, pan: 62, reverb: 55 });
  instrument(song, FRUIT_CH.kalimba, s.palette.second, { volume: 80, pan: 50, reverb: 60 });
  instrument(song, FRUIT_CH.bass, s.palette.bass, { volume: 86, pan: 64, reverb: 35 });
  instrument(song, FRUIT_CH.vibes, s.palette.color, { volume: 76, pan: 84, reverb: 65 });
  instrument(song, FRUIT_CH.glint, s.glint, { volume: 66, pan: 30, reverb: 70 });
  instrument(song, DRUMS, KIT.room, { volume: 84, reverb: 45 });

  sunriseRoll(song, s);
  const sec = section(song, "intro", s.bars, s.prog);
  line(sec, { ch: FRUIT_CH.lead, notes: s.melody, octave: s.leadOctave, vel: 90 });
  calypsoBody(sec);
  fruitGlint(sec);
  if (s.mythic) fruitRestatement(song, s, mythicBars(s, FRUIT_OPEN_BEATS, FRUIT_END_BEATS));
  sunsetRing(song, s);
  return { song };
}

export const FAMILY = {
  id: "fruit",
  palette: { lead: GM.marimba, second: GM.kalimba, bass: GM.acBass, color: GM.vibes, style: "calypso", modes: ["major", "mixolydian"], feel: "fast", center: 69 },
  descriptors: { opening: FRUIT_OPENING, ending: FRUIT_ENDING, accompaniment: FRUIT_ACCOMPANIMENT, meters: [FRUIT_BEATS_PER_BAR], forces: "marimba and kalimba calypso" },
  build: fruitBuild,
};
