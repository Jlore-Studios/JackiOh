// The acclaimed family's card intro: a red-carpet award-show sting (R5831001).
//
// The one place besides the wrapper that opens with the timpani-and-cymbal riser:
// a trumpet lead with brass in parallel thirds, contrabass, harp and applause. The
// Mythic version restates the call over a snare roll as the applause comes in early.

import {
  DR, DRUMS, GM, KIT,
  arp, cc, comp, createSong, instrument, line, melodic, note, section,
} from "../../compose.mjs";
import { key, rng, seedOf } from "../../theory.mjs";
import {
  RISER_OPENING, glintRun, introRiser, mythicBars, octaveFor, pickup,
} from "../gestures.mjs";

/** General MIDI 126: applause. */
export const APPLAUSE = 126;

const OPEN_BEATS = 1;
const END_BEATS = 3;

const CALLS = [
  [[0, 0.5], [4, 0.5], [7, 1], [9, 0.5], [7, 0.5], [11, 1], [14, 4]],
  [[7, 0.75], [7, 0.25], [9, 1], [11, 1], [9, 1], [7, 0.5], [9, 0.5], [11, 0.5], [14, 0.5], [14, 2]],
];

/** The tune's first bar, the material the Mythic version grows from. */
function firstBar(melody, bpb) {
  const out = [];
  let t = 0;
  for (const [d, b] of melody) {
    if (t >= bpb - 1e-9) break;
    out.push([d, Math.min(b, bpb - t)]);
    t += b;
  }
  return out;
}

function callNotes(s) {
  return s.tune.melody ?? rng(seedOf(`acclaimed:${s.card.card}`)).pick(CALLS);
}

function setup(song, s) {
  instrument(song, 0, s.palette.lead, { volume: 100, pan: 62, reverb: 55 });
  instrument(song, 1, s.palette.second, { volume: 82, pan: 50, reverb: 60 });
  instrument(song, 2, s.palette.bass, { volume: 86, pan: 64, reverb: 35 });
  instrument(song, 3, s.palette.color, { volume: 76, pan: 84, reverb: 65 });
  instrument(song, 4, GM.timpani, { volume: 88, pan: 64, reverb: 60 });
  instrument(song, 7, s.palette.extra ?? GM.warmPad, { volume: 74, pan: 76, reverb: 60 });
  instrument(song, 8, APPLAUSE, { volume: 70, pan: 64, reverb: 40 });
  instrument(song, 13, GM.tremolo, { volume: 78, pan: 44, reverb: 65 });
  instrument(song, DRUMS, KIT.orchestra, { volume: 84, reverb: 45 });
}

function accompany(sec) {
  const last = (sec.bars - 1) * sec.song.beatsPerBar;
  arp(sec, { ch: 3, step: 0.5, pattern: [0, 1, 2, 3, 2, 1, 2, 3], center: 67, vel: 48, until: last });
  comp(sec, { ch: 1, hits: [[0, 0.4, 1], [2, 0.4, 0.85]], center: 62, vel: 60, until: last });
  comp(sec, { ch: 1, hits: [[0, 1.9, 1]], center: 62, vel: 62, from: last });
  // A snare roll through beat 4 of bar 1.
  for (let t = 7; t < 8 - 1e-9; t += 0.125) {
    note(sec, DRUMS, t, 0.2, DR.snare, 40 + (50 * (t - 7)), { exact: true });
  }
}

function grow(sec, s) {
  // The call's first bar restated by trumpet and brass over a snare roll, applause entering.
  const first = firstBar(callNotes(s), sec.song.beatsPerBar);
  const bpb = sec.song.beatsPerBar;
  for (let bar = 0; bar < sec.bars; bar += 1) {
    line(sec, { ch: 0, notes: first, octave: s.leadOctave, vel: 84, at: bar * bpb });
    line(sec, { ch: 1, notes: first.map(([d, b]) => [d - 2, b]), octave: s.leadOctave, vel: 78, at: bar * bpb });
  }
  for (let bar = 0; bar < sec.bars; bar += 1) {
    for (let i = 0; i < 16; i += 1) {
      note(sec, DRUMS, bar * bpb + i * 0.25, 0.2, DR.snare, 44 + (40 * i) / 15, { exact: true });
    }
    note(sec, 8, bar * bpb, 3.5, 60, 58, { exact: true });
  }
  const steps = 16;
  for (let i = 0; i <= steps; i += 1) cc(sec, 8, (sec.beats * i) / steps, 11, 30 + (97 * i) / steps);
}

function close(sec, s) {
  note(sec, 0, 0, 2.95, melodic(sec, 0, 0, s.leadOctave), 92, { exact: true });
  glintRun(sec, 3, 0, { count: 8, step: 0.25, down: true });
  note(sec, 8, 0, 2.9, 60, 64, { exact: true });
  const steps = 12;
  for (let i = 0; i <= steps; i += 1) cc(sec, 8, (3 * i) / steps, 11, 30 + (97 * i) / steps);
}

function build(s) {
  if (s.bpb !== 4 || s.bars !== 2) throw new Error(`intro ${s.card.card}: this style plays two bars of 4/4`);
  const song = createSong({ id: s.track, bpm: s.bpm, beatsPerBar: 4, key: key(s.tonic, s.mode) });
  setup(song, s);
  const melody = callNotes(s);
  s.leadOctave = octaveFor(song.key, melody, s.palette.center);
  introRiser(song, s, OPEN_BEATS, 84);
  if (s.mythic) {
    const n = mythicBars(s, OPEN_BEATS, END_BEATS);
    grow(section(song, "intro", n, Array(n).fill("i")), s);
  }
  const sec = section(song, "intro", s.bars, s.prog);
  line(sec, { ch: 0, notes: melody, octave: s.leadOctave, vel: 90 });
  accompany(sec, s);
  s.extra?.(sec, s);
  close(pickup(song, END_BEATS, "i"), s);
  return { song };
}

export const FAMILY = {
  id: "acclaimed",
  palette: {
    lead: GM.trumpet, second: GM.brass, bass: GM.contrabass, color: GM.harp,
    style: "red-carpet", modes: ["major"], feel: "mid", center: 67,
  },
  descriptors: {
    opening: RISER_OPENING,
    ending: "applause-flourish",
    accompaniment: "red-carpet fanfare",
    meters: [4],
    forces: "orchestral",
  },
  build,
};
