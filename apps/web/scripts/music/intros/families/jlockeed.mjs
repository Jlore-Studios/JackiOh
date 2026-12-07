// The jlockeed family's card intros: a corporate military-industrial march on
// synth brass (R5831002). A sonic-logo chime opens, an approval stamp closes, and
// the Mythic version grows a second synth-brass voice a fifth below.

import {
  DR, DRUMS, GM, KIT,
  arp, comp, createSong, drums, instrument, line, note, pulse, section,
} from "../../compose.mjs";
import { key, pitch, rng, seedOf } from "../../theory.mjs";
import { mythicBars, octaveFor, pickup } from "../gestures.mjs";

const OPEN_BEATS = 2;
const END_BEATS = 2;

const CALLS = [
  [[0, 0.5], [0, 0.5], [2, 1], [4, 1], [2, 1], [0, 0.5], [0, 0.5], [2, 1], [1, 1], [0, 1]],
  [[4, 1], [4, 0.5], [5, 0.5], [4, 1], [2, 1], [3, 1], [2, 0.5], [1, 0.5], [0, 2]],
  [[0, 0.75], [0, 0.25], [4, 1], [0, 1], [2, 1], [4, 1], [5, 0.5], [4, 0.5], [0, 2]],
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
  return s.tune.melody ?? rng(seedOf(`jlockeed:${s.card.card}`)).pick(CALLS);
}

function setup(song, s) {
  instrument(song, 0, s.palette.lead, { volume: 100, pan: 62, reverb: 50 });
  instrument(song, 1, s.palette.second, { volume: 80, pan: 50, reverb: 60 });
  instrument(song, 2, s.palette.bass, { volume: 86, pan: 64, reverb: 35 });
  instrument(song, 3, s.palette.color, { volume: 76, pan: 84, reverb: 65 });
  instrument(song, 5, s.palette.lead, { volume: 70, pan: 44, reverb: 55 });
  instrument(song, 7, s.palette.extra ?? GM.brightness, { volume: 66, pan: 92, reverb: 60 });
  instrument(song, DRUMS, KIT.electronic, { volume: 84, reverb: 40 });
}

function open(sec) {
  // A sonic logo: three rising color notes under a held synth-brass fifth.
  line(sec, { ch: 3, notes: [[0, 0.5], [2, 0.5], [4, 1]], octave: 1, vel: 80 });
  for (const t of [0, 0.5, 1]) note(sec, DRUMS, t, 0.2, DR.hat, t === 1 ? 66 : 60, { exact: true });
  note(sec, 0, 0, 1.95, pitch(sec.k, 0, 0), 72, { exact: true });
  note(sec, 0, 0, 1.95, pitch(sec.k, 4, 0), 70, { exact: true });
}

function accompany(sec) {
  const last = (sec.bars - 1) * sec.song.beatsPerBar;
  drums(sec, { pattern: [[0, DR.kick, 84], [1, DR.kick, 78], [2, DR.kick, 84], [3, DR.kick, 78]] });
  drums(sec, { pattern: [[1, DR.clap, 58], [3, DR.clap, 58]] });
  drums(sec, {
    pattern: [
      [0, DR.hat, 40], [0.5, DR.hat, 34], [1, DR.hat, 40], [1.5, DR.hat, 34],
      [2, DR.hat, 40], [2.5, DR.hat, 34], [3, DR.hat, 40], [3.5, DR.hat, 34],
    ],
  });
  pulse(sec, { ch: 2, step: 0.5, octave: -2, vel: 66, accent: [1, 0.7] });
  comp(sec, { ch: 1, hits: [[0, 0.3, 1], [1, 0.3, 0.8], [2, 0.3, 0.9], [3, 0.3, 0.8]], center: 60, vel: 56, until: last });
  comp(sec, { ch: 1, hits: [[0, 1.9, 1]], center: 60, vel: 58, from: last });
  arp(sec, { ch: 7, step: 0.25, pattern: [0, 0, 1, 0], center: 72, vel: 36, gate: 0.5, until: last });
}

function grow(sec, s) {
  // A second synth-brass voice a fifth below, and the ticker an octave up.
  const first = firstBar(callNotes(s), sec.song.beatsPerBar);
  const oct = s.leadOctave ?? octaveFor(sec.k, first, s.palette.center);
  const bpb = sec.song.beatsPerBar;
  for (let bar = 0; bar < sec.bars; bar += 1) {
    line(sec, { ch: 5, notes: first.map(([d, b]) => [d - 4, b]), octave: oct, vel: 76, at: bar * bpb });
  }
  arp(sec, { ch: 7, step: 0.25, pattern: [0, 0, 1, 0], center: 84, vel: 36, gate: 0.5 });
  drums(sec, { pattern: [[0, DR.kick, 80], [1, DR.kick, 76], [2, DR.kick, 80], [3, DR.kick, 76]] });
}

function close(sec) {
  note(sec, 0, 0, 1.95, pitch(sec.k, 0, -2), 82, { exact: true });
  note(sec, DRUMS, 0, 0.25, DR.clap, 70, { exact: true });
  note(sec, DRUMS, 0, 0.25, DR.kick, 84, { exact: true });
  line(sec, { ch: 3, notes: [[0, 1]], octave: 1, vel: 78, at: 1 });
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
  id: "jlockeed",
  palette: {
    lead: GM.synthBrass, second: GM.polysynth, bass: GM.synthBass2, color: GM.vibes,
    style: "corporate-march", modes: ["minor", "dorian"], feel: "mid", center: 65,
  },
  descriptors: {
    opening: "sonic-logo chime",
    ending: "approval stamp",
    accompaniment: "corporate synth-brass march",
    meters: [4],
    forces: "synth brass and machines",
  },
  build,
};
