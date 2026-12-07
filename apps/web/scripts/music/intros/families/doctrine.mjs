// The doctrine family's card intros: a snare-drum cadence with a bugle call (R5831003).
//
// A bugle triad over a drum corps: snare ruffs open, a dense cadence drives, and a
// rim-shot cuts the ending off. Each domain lends its own color to the bugle's held
// note. The Mythic version runs toms into every bar line with the fife an octave up.

import {
  DR, DRUMS, GM, KIT,
  bass, createSong, drums, instrument, line, melodic, note, section,
} from "../../compose.mjs";
import { key, rng, seedOf } from "../../theory.mjs";
import { mythicBars, octaveFor, pickup } from "../gestures.mjs";

const OPEN_BEATS = 2;
const END_BEATS = 2;

const CALLS = [
  [[4, 0.75], [4, 0.25], [7, 1], [4, 1], [2, 1], [4, 0.75], [4, 0.25], [7, 3]],
  [[0, 1], [2, 0.5], [4, 0.5], [7, 1], [4, 1], [7, 0.5], [9, 0.5], [7, 1], [4, 1], [7, 1]],
  [[7, 0.5], [4, 0.5], [2, 0.5], [0, 0.5], [2, 1], [4, 1], [4, 0.5], [2, 0.5], [0, 1], [0, 2]],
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
  return s.tune.melody ?? rng(seedOf(`doctrine:${s.card.card}`)).pick(CALLS);
}

function setup(song, s) {
  instrument(song, 0, s.palette.lead, { volume: 100, pan: 62, reverb: 50 });
  instrument(song, 1, s.palette.second, { volume: 78, pan: 50, reverb: 60 });
  instrument(song, 2, s.palette.bass, { volume: 86, pan: 64, reverb: 40 });
  instrument(song, 3, s.palette.color, { volume: 76, pan: 84, reverb: 60 });
  instrument(song, 7, s.palette.extra ?? GM.warmPad, { volume: 70, pan: 76, reverb: 60 });
  instrument(song, DRUMS, KIT.standard, { volume: 86, reverb: 40 });
}

function open(sec) {
  // Four snare ruffs with rising accents, kicks on the strong beats.
  for (let i = 0; i < 4; i += 1) {
    const t = i * 0.5;
    const tap = 62 + 10 * i;
    note(sec, DRUMS, t, 0.1, DR.snare, tap - 22, { exact: true });
    note(sec, DRUMS, t + 0.0625, 0.1, DR.snare, tap - 14, { exact: true });
    note(sec, DRUMS, t + 0.125, 0.2, DR.snare, tap, { exact: true });
  }
  note(sec, DRUMS, 0, 0.25, DR.kick, 84, { exact: true });
  note(sec, DRUMS, 1, 0.25, DR.kick, 84, { exact: true });
}

function accompany(sec, s) {
  const bar = [];
  for (let i = 0; i < 16; i += 1) bar.push([i * 0.25, DR.snare, i % 4 === 0 ? 62 : 46]);
  drums(sec, { pattern: bar, fill: [[0, DR.snare, 70], [1, DR.snare, 50], [2, DR.snare, 62], [3, DR.snare, 50]] });
  drums(sec, { pattern: [[0, DR.kick, 80], [2, DR.kick, 76]] });
  bass(sec, { ch: 2, pattern: [[0, "R", 0.9, 1], [1, "5", 0.4, 0.8], [2, "R", 0.9, 0.9], [3, "5", 0.4, 0.8]], vel: 74 });
  // The domain's color holds the bugle's last note an octave up.
  const call = callNotes(s);
  note(sec, 3, 0, 7.95, melodic(sec, call[call.length - 1][0], 0, s.leadOctave + 1), 44, { exact: true });
}

function grow(sec, s) {
  // Tom runs into every bar line, the fife on the call an octave up.
  const first = firstBar(callNotes(s), sec.song.beatsPerBar);
  const bpb = sec.song.beatsPerBar;
  for (let bar = 0; bar < sec.bars; bar += 1) {
    line(sec, { ch: 1, notes: first, octave: s.leadOctave + 1, vel: 72, at: bar * bpb });
    const base = bar * bpb + 3;
    note(sec, DRUMS, base, 0.2, DR.tomHi, 66, { exact: true });
    note(sec, DRUMS, base + 0.25, 0.2, DR.tomHi, 70, { exact: true });
    note(sec, DRUMS, base + 0.5, 0.2, DR.tomMid, 74, { exact: true });
    note(sec, DRUMS, base + 0.75, 0.2, DR.floorTom, 78, { exact: true });
  }
}

function close(sec, s) {
  note(sec, 0, 0, 1.5, melodic(sec, 0, 0, s.leadOctave), 90, { exact: true });
  note(sec, DRUMS, 0, 0.25, DR.snare, 82, { exact: true });
  note(sec, DRUMS, 0, 0.25, DR.kick, 84, { exact: true });
  note(sec, DRUMS, 1.75, 0.25, DR.stick, 72, { exact: true });
}

function build(s) {
  if (s.bpb !== 4 || s.bars !== 2) throw new Error(`intro ${s.card.card}: this style plays two bars of 4/4`);
  const song = createSong({ id: s.track, bpm: s.bpm, beatsPerBar: 4, key: key(s.tonic, s.mode) });
  setup(song, s);
  const melody = callNotes(s);
  s.leadOctave = octaveFor(song.key, melody, s.palette.center);
  open(pickup(song, OPEN_BEATS, "i"), s);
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
  id: "doctrine",
  palette: {
    lead: GM.trumpet, second: GM.piccolo, bass: GM.tuba, color: GM.bells,
    style: "doctrine", modes: ["dorian", "minor"], feel: "mid", center: 64,
  },
  descriptors: {
    opening: "snare ruffs",
    ending: "rim-shot cut-off",
    accompaniment: "drum-corps cadence and bugle",
    meters: [4],
    forces: "bugle and drum corps",
  },
  build,
};
