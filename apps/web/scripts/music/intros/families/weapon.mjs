// The weapon family's card intros: a trailer-style hybrid hit risen by a gun-cock
// or a sword-draw (R5831004). Each row names its riser in its `riser` field; the
// Mythic version stacks the riser, bar by bar, under taiko rolls.

import {
  DR, DRUMS, GM, KIT,
  bend, cc, comp, createSong, instrument, line, melodic, note, pad, pulse, section,
} from "../../compose.mjs";
import { key, pitch, rng, seedOf } from "../../theory.mjs";
import { mythicBars, octaveFor, pickup } from "../gestures.mjs";

/** The sound effects: a fret scrape, a reverse cymbal and a gunshot. */
export const SFX = { fretNoise: 120, reverseCymbal: 119, gunshot: 127 };

const OPEN_BEATS = 2;
const END_BEATS = 2;

const CALLS = [
  [[0, 0.5], [0, 0.5], [0, 0.5], [0, 0.5], [0, 1], [2, 1], [3, 0.5], [4, 0.5], [3, 0.5], [2, 0.5], [0, 2]],
  [[0, 1], [0, 0.5], [0, 0.5], [2, 1], [3, 1], [4, 1], [3, 0.5], [2, 0.5], [1, 0.5], [0, 0.5], [0, 1]],
  [[0, 0.25], [0, 0.25], [0, 0.5], [0, 1], [4, 0.5], [3, 0.5], [2, 0.5], [0, 0.5], [0, 0.25], [0, 0.25], [0, 0.5], [7, 1], [4, 1], [0, 1]],
];

function callNotes(s) {
  return s.tune.melody ?? rng(seedOf(`weapon:${s.card.card}`)).pick(CALLS);
}

function setup(song, s) {
  instrument(song, 0, s.palette.lead, { volume: 100, pan: 62, reverb: 50 });
  instrument(song, 1, s.palette.second, { volume: 80, pan: 50, reverb: 60 });
  instrument(song, 2, s.palette.bass, { volume: 86, pan: 64, reverb: 35 });
  instrument(song, 3, s.palette.color, { volume: 88, pan: 84, reverb: 55 });
  instrument(song, 5, SFX.fretNoise, { volume: 70, pan: 44, reverb: 60 });
  instrument(song, 7, s.palette.extra ?? SFX.reverseCymbal, { volume: 72, pan: 76, reverb: 60 });
  instrument(song, 8, SFX.gunshot, { volume: 84, pan: 64, reverb: 40 });
  instrument(song, DRUMS, KIT.standard, { volume: 86, reverb: 40 });
}

function open(sec, s) {
  // The sweep pad swells on the dominant under either riser.
  pad(sec, { ch: 1, center: 58, vel: 60 });
  for (let i = 0; i <= 8; i += 1) cc(sec, 1, (2 * i) / 8, 11, 40 + (87 * i) / 8);
  if (s.card.riser === "cock") {
    note(sec, DRUMS, 0, 0.25, DR.stick, 78, { exact: true });
    note(sec, DRUMS, 0.25, 0.25, DR.claves, 70, { exact: true });
  } else {
    note(sec, 5, 0, 1.5, 60, 56, { exact: true });
    for (let i = 0; i <= 6; i += 1) bend(sec, 5, (1.5 * i) / 6, -4096 + (4096 * i) / 6);
    note(sec, DRUMS, 0, 0.25, DR.triOpen, 58, { exact: true });
  }
  note(sec, 7, 1, 1, 60, 60, { exact: true });
}

function accompany(sec) {
  const bpb = sec.song.beatsPerBar;
  // The hit on bar 1 beat 0: taiko, kick, crash, gunshot and a low lead note.
  note(sec, 3, 0, 1, pitch(sec.k, 0, -2), 96, { exact: true });
  note(sec, DRUMS, 0, 0.25, DR.kick, 96, { exact: true });
  note(sec, DRUMS, 0, 0.25, DR.crash, 80, { exact: true });
  note(sec, 8, 0, 0.5, 60, 88, { exact: true });
  note(sec, 0, 0, 0.5, pitch(sec.k, 0, -2), 88, { exact: true });
  pulse(sec, { ch: 2, step: 0.5, octave: -2, vel: 66, accent: [1, 0.6] });
  for (let bar = 0; bar < sec.bars; bar += 1) {
    note(sec, 3, bar * bpb + 1, 0.4, pitch(sec.k, 0, -2), 80, { exact: true });
    note(sec, 3, bar * bpb + 3, 0.4, pitch(sec.k, 0, -2), 84, { exact: true });
    note(sec, 3, bar * bpb + 3.5, 0.4, pitch(sec.k, 0, -2), 88, { exact: true });
  }
}

function grow(sec) {
  // The riser stacked: bar k repeats the swell with k + 1 clicks, taiko rolls,
  // and the pulse in sixteenths.
  pad(sec, { ch: 1, center: 58, vel: 58 });
  const steps = 16;
  for (let i = 0; i <= steps; i += 1) cc(sec, 1, (sec.beats * i) / steps, 11, 40 + (87 * i) / steps);
  const bpb = sec.song.beatsPerBar;
  for (let bar = 0; bar < sec.bars; bar += 1) {
    for (let k = 0; k <= bar; k += 1) note(sec, DRUMS, bar * bpb + k, 0.2, DR.stick, 70, { exact: true });
    for (let i = 0; i < 16; i += 1) {
      note(sec, 3, bar * bpb + i * 0.25, 0.2, pitch(sec.k, 0, -2), 60 + (28 * i) / 15, { exact: true });
    }
  }
  pulse(sec, { ch: 2, step: 0.25, octave: -2, vel: 64, accent: [1, 0.6] });
}

function close(sec, s) {
  // A tonic chord struck with taiko, kick and crash, silent from beat 1 but the echo.
  note(sec, 0, 0, 1, melodic(sec, 0, 0, s.leadOctave), 92, { exact: true });
  comp(sec, { ch: 1, hits: [[0, 1, 1]], center: 58, vel: 64 });
  note(sec, 3, 0, 0.8, pitch(sec.k, 0, -2), 92, { exact: true });
  note(sec, DRUMS, 0, 0.25, DR.kick, 92, { exact: true });
  note(sec, DRUMS, 0, 0.25, DR.crash, 78, { exact: true });
  note(sec, 8, 1.5, 0.5, 60, 88, { exact: true });
}

function build(s) {
  if (s.card.riser !== "cock" && s.card.riser !== "draw") {
    throw new Error(`intro ${s.card.card}: no weapon riser ${s.card.riser}`);
  }
  if (s.bpb !== 4 || s.bars !== 2) throw new Error(`intro ${s.card.card}: this style plays two bars of 4/4`);
  const song = createSong({ id: s.track, bpm: s.bpm, beatsPerBar: 4, key: key(s.tonic, s.mode) });
  setup(song, s);
  const melody = callNotes(s);
  s.leadOctave = octaveFor(song.key, melody, s.palette.center);
  open(pickup(song, OPEN_BEATS, "i"), s);
  if (s.mythic) {
    const n = mythicBars(s, OPEN_BEATS, END_BEATS);
    grow(section(song, "intro", n, Array(n).fill("i")));
  }
  const sec = section(song, "intro", s.bars, s.prog);
  line(sec, { ch: 0, notes: melody, octave: s.leadOctave, vel: 90 });
  accompany(sec, s);
  s.extra?.(sec, s);
  close(pickup(song, END_BEATS, "i"), s);
  return { song };
}

export const FAMILY = {
  id: "weapon",
  palette: {
    lead: GM.synthBrass, second: GM.sweepPad, bass: GM.synthBass2, color: GM.taiko,
    style: "trailer-hit", modes: ["minor", "harmonic"], feel: "mid", center: 55,
  },
  descriptors: {
    opening: "gun-cock or sword-draw riser",
    ending: "hard cut and gunshot echo",
    accompaniment: "trailer hybrid hit",
    meters: [4],
    forces: "synth, taiko and sound effects",
  },
  build,
};
