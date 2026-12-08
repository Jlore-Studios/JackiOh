// The fruit family's card intros (R1352, R5827000, R5832003).
// ../README.md says who owns this file.
//
// A calypso, not a fanfare (R5832003): a marimba roll over the sunrise for the opening, a
// kalimba off-beat with a syncopated bass and hand drums under the lead, and a sunset
// ring with a kalimba third for the ending. No timpani, cymbal riser, crash, brass,
// choir or orchestra hit anywhere, and the motif is never played: the lead sways in
// thirds and repeated notes, so it steps out none of INTRO_CONTOURS.

import { DR, DRUMS, GM, KIT, bass, chordAt, createSong, drums, instrument, line, melodic, note, section } from "../../compose.mjs";
import { key, pitch } from "../../theory.mjs";
import { glintRun, holdCadence, lastBarOf, mythicBars, octaveFor, pickup } from "../gestures.mjs";

/** R5832003: the opening this family declares, a marimba roll over the sunrise. */
export const FRUIT_OPENING = "marimba-roll-in";
/** R5832003: the ending this family declares, the tonic rung out like a sunset. */
export const FRUIT_ENDING = "sunset-ring";
/** R5832003: the accompaniment this family declares, a kalimba calypso with hand drums. */
export const FRUIT_ACCOMPANIMENT = "calypso";
/** R5832003: the sunrise roll's length in beats (the opening, before the body). */
export const FRUIT_OPEN_BEATS = 2;
/** R5832003: the meter every fruit intro plays in (the calypso is written in four). */
export const FRUIT_BEATS_PER_BAR = 4;
/**
 * R5832003: the sunset ring's length in beats (the ending, after the body or a Mythic's
 * restatement): what the sunrise roll left of its bar, so the music hands off on a bar line
 * (R631); its gesture is struck where it always was and the rest of the bar held.
 */
export const FRUIT_END_BEATS = FRUIT_BEATS_PER_BAR - (FRUIT_OPEN_BEATS % FRUIT_BEATS_PER_BAR) || FRUIT_BEATS_PER_BAR;
/** R5832003: the channels, past the drums. */
export const FRUIT_CH = { lead: 0, kalimba: 1, bass: 2, vibes: 3, glint: 6 };

/** R5832003: the sunrise roll: repeated tonics, eighth notes, struck exact. */
const FRUIT_ROLL_STEP = 0.25;
const FRUIT_ROLL_NOTES = 8;
/** R5832003: the kalimba's off-beats, in beats, and the degrees above the chord's root it sways on. */
const FRUIT_OFFBEATS = [1, 3];
const FRUIT_SWAY = [4, 2];
/** R5832003: the set's glint into the cadence: its notes, and where its sweep starts in the last bar. */
const FRUIT_GLINT_NOTES = 5;
const FRUIT_GLINT_LEAD_BEATS = 0.625;
const FRUIT_GLINT_CENTER = 70;
/** R5832003: the sunset's kalimba third, degrees above the held tonic and beats, struck exact. */
const FRUIT_TAG = [[0, 0.5], [2, 0.5]];
const FRUIT_TAG_AT = 1;

/** R5832003: the opening: the marimba's repeated-tonic roll over shaker and conga. */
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

/** R5832003: the calypso under the lead: kalimba off-beats, a syncopated bass, hand drums. */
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

/** R5832003: the set's glint, swept up the chord the cadence leaves, five notes of `s.glint`. */
function fruitGlint(sec) {
  glintRun(sec, FRUIT_CH.glint, lastBarOf(sec) - FRUIT_GLINT_LEAD_BEATS, { count: FRUIT_GLINT_NOTES, center: FRUIT_GLINT_CENTER, vel: 46 });
}

/** The first `beats` beats of a melody, cycled from its start, for a Mythic's restatement. */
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
 * R5832003: a Mythic's growth: it rings again. As many extra bars as hold its file to the
 * limits' Mythic minimum, the lead restating the tune with the vibraphone doubling it in
 * unison over the same calypso. Bigger by ringing longer, not an orchestra.
 */
function fruitRestatement(song, s, bars) {
  const sec = section(song, "intro", bars, s.prog);
  const notes = restateMelody(s.melody, bars * s.bpb);
  line(sec, { ch: FRUIT_CH.lead, notes, octave: s.leadOctave, vel: 96 });
  line(sec, { ch: FRUIT_CH.vibes, notes, octave: s.leadOctave, vel: 58 });
  calypsoBody(sec);
}

/** R5832003: the ending: the marimba and the vibes ringing the tonic, the kalimba's third over them. */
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

/** A fruit intro: the sunrise roll, the calypso under the lead, a Mythic's ringing restatement, the sunset (R5832003). */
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
