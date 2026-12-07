// The sanctum family's card intros (R5835004): the Field Spells that are a place to be safe in, scored as
// a refuge. A flute over a harp's slow arpeggios, a cello and a soft choir; a gate swings open on a harp
// glissando and the doors close on a warm hold. No drums, no timpani, no tutti.
// ../../README.md says who owns this file.

import { GM, arp, bass, cc, line, note, pad, section } from "../../../compose.mjs";
import { pitch } from "../../../theory.mjs";
import { glintRun, lastBarOf, mythicBars, pickup, setGlint } from "../../gestures.mjs";
import { barOf, endingBeats, setup, strike } from "./_craft.mjs";

/** R5835004: the opening this family declares, a harp glissando swinging up into the downbeat. */
export const SANCTUM_OPENING = "gate-swing";
/** R5835004: the ending this family declares, the tonic chord held warm and fading. */
export const SANCTUM_ENDING = "doors-close";
/** R5835004: the accompaniment this family declares, the refuge: slow harp arpeggios, a cello's long bow, a soft choir. */
export const SANCTUM_ACCOMPANIMENT = "refuge";
/** The gate's length in beats and its glissando's notes. */
const SANCTUM_PICKUP_BEATS = 1;
const SANCTUM_GLISS_NOTES = 8;
const SANCTUM_GLISS_STEP = 0.1;
/** The doors' fade: its steps and the expression it falls to (CC11). */
const SANCTUM_FADE_STEPS = 8;
const SANCTUM_FADE_TO = 36;

export const FAMILY = {
  id: "sanctum",
  palette: { lead: GM.flute, second: GM.harp, bass: GM.cello, color: GM.choir, style: "refuge", modes: ["major", "dorian", "lydian"], feel: "slow", center: 72 },
  descriptors: { opening: SANCTUM_OPENING, ending: SANCTUM_ENDING, accompaniment: SANCTUM_ACCOMPANIMENT, meters: [4], forces: "flute, harp and cello" },
  build(s) {
    const song = setup(s, {
      room: 0.8, damp: 0.4, level: 0.55,
      voices: { 0: [s.palette.lead, 92, 62, 65], 1: [s.palette.second, 78, 46, 65], 2: [s.palette.bass, 80, 64, 40], 3: [s.palette.color, 54, 84, 75], 6: [s.glint, 56, 30, 75] },
    });
    // The gate swings: a harp's run up the dominant chord into the first downbeat.
    const open = pickup(song, SANCTUM_PICKUP_BEATS, "V");
    glintRun(open, 1, 0, { count: SANCTUM_GLISS_NOTES, step: SANCTUM_GLISS_STEP, center: 55, vel: 62 });
    const ending = endingBeats(s, SANCTUM_PICKUP_BEATS);

    // A Mythic's preface: the flute sings the melody's answer over the cello an octave below, the harp climbing the whole way up.
    if (s.mythic) {
      const n = mythicBars(s, SANCTUM_PICKUP_BEATS, ending);
      const sec = section(song, "intro", n, s.prog);
      for (let bar = 0; bar < n; bar += 1) {
        const phrase = barOf(s.melody, s.bars - 1, s.bpb);
        line(sec, { ch: 0, notes: phrase, octave: s.leadOctave, vel: 78 + 4 * bar, at: bar * s.bpb, legato: 1 });
        line(sec, { ch: 2, notes: phrase, octave: s.leadOctave - 2, vel: 60, at: bar * s.bpb, legato: 1 });
        glintRun(sec, 1, bar * s.bpb, { count: 8, step: s.bpb / 8, center: 48 + 5 * bar, vel: 50 });
      }
      pad(sec, { ch: 3, center: 60, vel: 36 });
    }

    const sec = section(song, "intro", s.bars, s.prog);
    const last = lastBarOf(sec);
    line(sec, { ch: 0, notes: s.melody, octave: s.leadOctave, vel: 86, legato: 1 });
    arp(sec, { ch: 1, step: 0.5, pattern: [0, 1, 2, 3, 2, 1, 2, 1], center: 55, vel: 44, gate: 2, until: last });
    bass(sec, { ch: 2, pattern: [[0, "R", s.bpb - 0.1, 1]], vel: 64 });
    pad(sec, { ch: 3, center: 62, vel: 34 });
    setGlint(sec);

    // The doors close: the choir and harp hold the tonic chord, the flute's last note and the cello under, all fading.
    const doors = pickup(song, ending, "I");
    strike(doors, 3, "I", { dur: ending - 0.05, center: 62, vel: 60 });
    strike(doors, 1, "I", { dur: ending - 0.05, center: 55, vel: 50 });
    note(doors, 0, 0, ending - 0.05, pitch(doors.k, s.melody[s.melody.length - 1][0], s.leadOctave), 70, { exact: true });
    note(doors, 2, 0, ending - 0.05, pitch(doors.k, 0, -2), 66, { exact: true });
    for (let i = 0; i <= SANCTUM_FADE_STEPS; i += 1) for (const ch of [0, 1, 2, 3]) cc(doors, ch, (ending * i) / SANCTUM_FADE_STEPS, 11, 127 - ((127 - SANCTUM_FADE_TO) * i) / SANCTUM_FADE_STEPS);
    return { song };
  },
};
