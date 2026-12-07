// The anthem family's card intros (R1352, R5834004): a brass band and a snare, a stadium's. It calls with a
// referee's whistle over a snare pickup, plays its own phrase over an oom-pah tuba, brass chicks on the
// off-beats and a kick-and-snare terrace chant, and ends on the full-time whistle with one unison brass
// stab and a kick, then silence. A Mythic restates its phrase a step higher each bar with a piccolo
// doubling it an octave up.

import { DR, DRUMS, GM, KIT, bass, comp, createSong, drums, instrument, line, note, section } from "../../../compose.mjs";
import { key, pitch, rng, seedOf } from "../../../theory.mjs";
import { mythicBars, octaveFor, pickup } from "../../gestures.mjs";

/** The whistle-call's length and full-time's, in beats: together one bar, so the music ends on a bar line. */
const OPEN_BEATS = 1;
const END_BEATS = 3;
/** The contours, rhythms and anchors an anthem's phrase takes: up the scale to the sixth and home. */
const CONTOURS = [[0, 2, 4, 5, 4, 2], [0, 1, 2, 4, 2, 1]];
const RHYTHMS = [[0.5, 0.5, 1, 0.5, 0.5, 1], [1, 1, 0.5, 0.5, 0.5, 0.5]];
const ANCHORS = [2, 4, 0];
/** The closing bar: a ringing climb to the tonic's octave, held. */
const ANSWER = [[4, 0.5], [5, 0.5], [6, 1], [7, 2]];
/** A Mythic's bars climb through these chords, a step higher in the phrase each bar. */
const CLIMB = ["I", "IV", "V", "I"];
/** The terrace chant: kick on one and three, snare on two and four. */
const CHANT = [[0, DR.kick, 88], [1, DR.snare, 72], [2, DR.kick, 82], [3, DR.snare, 74]];
/** A Mythic's snare doubles up between the same beats. */
const CHANT_FULL = [...CHANT, [1.5, DR.snare, 46], [3.5, DR.snare, 50], [0.5, DR.tamb, 44], [2.5, DR.tamb, 44]];

/** The card's own phrase: a bar of its contour and rhythm, then the answer. */
function phrase(s) {
  const r = rng(seedOf(`intro:${s.card.card}:anthem`));
  const contour = r.pick(CONTOURS);
  const rhythm = r.pick(RHYTHMS);
  const anchor = r.pick(ANCHORS);
  const motif = contour.map((step, i) => [anchor + step, rhythm[i]]);
  return { motif, notes: [...motif, ...ANSWER] };
}

export function anthemIntro(s) {
  if (s.bpb !== 4 || s.bars !== 2) throw new Error(`intro ${s.card.card}: the anthem family plays two bars of 4/4`);
  const song = createSong({ id: s.track, bpm: s.bpm, beatsPerBar: 4, key: key(s.tonic, s.mode) });
  song.reverb = { room: 0.55, damp: 0.45, width: 0.9, level: 0.5 };
  const { motif, notes } = phrase(s);
  const octave = octaveFor(song.key, notes, s.palette.center);
  instrument(song, 0, s.palette.lead, { volume: 100, pan: 62, reverb: 40 });
  instrument(song, 1, s.palette.second, { volume: 82, pan: 48, reverb: 45 });
  instrument(song, 2, s.palette.bass, { volume: 90, pan: 64, reverb: 25 });
  instrument(song, 3, s.palette.color, { volume: 70, pan: 84, reverb: 50 });
  instrument(song, 4, GM.whistle, { volume: 78, pan: 76, reverb: 40 });
  instrument(song, DRUMS, KIT.standard, { volume: 88, reverb: 30 });

  // Whistle-call: the whistle's two short blasts and a long one over a snare pickup, no cymbal.
  const call = pickup(song, OPEN_BEATS, "V");
  const blast = pitch(call.k, 4, 1);
  note(call, 4, 0, 0.2, blast, 94, { exact: true });
  note(call, 4, 0.25, 0.2, blast, 94, { exact: true });
  note(call, 4, 0.5, 0.45, pitch(call.k, 0, 1), 96, { exact: true });
  note(call, DRUMS, 0.5, 0.25, DR.snare, 62);
  note(call, DRUMS, 0.75, 0.25, DR.snare, 84);

  if (s.mythic) {
    const bars = mythicBars(s, OPEN_BEATS, END_BEATS);
    const sec = section(song, "intro", bars, CLIMB);
    const climbing = [];
    for (let bar = 0; bar < bars; bar += 1) for (const [degree, beats] of motif) climbing.push([degree + (bar % CLIMB.length), beats]);
    line(sec, { ch: 0, notes: climbing, octave, vel: 98 });
    line(sec, { ch: 3, notes: climbing, octave: octave + 1, vel: 64 });
    terrace(sec);
    drums(sec, { pattern: CHANT_FULL });
  }

  // The terrace chant: the phrase over an oom-pah tuba and brass chicks, kick and snare.
  const body = section(song, "intro", s.bars, s.prog);
  line(body, { ch: 0, notes, octave, vel: 92 });
  terrace(body);
  drums(body, { pattern: CHANT });

  // Full-time: the whistle, one unison brass stab with the lead, the tuba and a kick, then silence.
  const stab = pickup(song, END_BEATS, "I");
  note(stab, 4, 0, 1.5, pitch(stab.k, 0, 1), 98, { exact: true });
  comp(stab, { ch: 1, hits: [[0, 0.6, 1]], center: 60, vel: 84 });
  note(stab, 0, 0, 0.6, pitch(stab.k, 0, octave), 96, { exact: true });
  note(stab, 2, 0, 0.6, pitch(stab.k, 0, -2), 90, { exact: true });
  note(stab, DRUMS, 0, 0.25, DR.kick, 96);

  return { song };
}

/** The band's body: oom on the tuba (root, then fifth), pah on the brass on two and four. */
function terrace(sec) {
  bass(sec, { ch: 2, pattern: [[0, "R", 0.8, 1], [2, "5", 0.8, 0.9]], vel: 78, octave: -2 });
  comp(sec, { ch: 1, hits: [[1, 0.4, 1], [3, 0.4, 0.9]], center: 62, vel: 60 });
}

export const FAMILY = {
  id: "anthem",
  palette: { lead: GM.trumpet, second: GM.brass, bass: GM.tuba, color: GM.piccolo, style: "terrace-chant", modes: ["major", "mixolydian"], feel: "mid", center: 69 },
  descriptors: { opening: "whistle-call", ending: "full-time", accompaniment: "terrace-chant", meters: [4], forces: "brass band and snare" },
  build: anthemIntro,
};
